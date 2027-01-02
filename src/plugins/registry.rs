use super::{github, sources};
use crate::{
    installer::conda,
    network::client::Net,
    storage::state::{self, Store},
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{cmp::Ordering, collections::BTreeMap, fs, path::PathBuf, time::Duration};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tool {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub source: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub homepage: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub executable: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Release {
    pub version: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha512: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filename: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub core: Option<String>,
    #[serde(default)]
    pub prerelease: bool,
}
impl Release {
    pub fn new(v: &str, url: impl Into<String>) -> Self {
        let version = v.trim().to_string();
        let lower = version.to_lowercase();
        let prerelease = [
            "alpha", "beta", "dev", "nightly", "preview", "rc", "snapshot", "weekly", "canary",
            "-m", "-pre",
        ]
        .iter()
        .any(|p| lower.contains(p));
        Self {
            version,
            url: url.into(),
            prerelease,
            ..Self::default()
        }
    }
    pub fn checked(mut self, hash: Option<&str>) -> Self {
        self.sha256 = hash.filter(|s| !s.is_empty()).map(str::to_owned);
        self
    }

    /// Microsoft publishes the same SDK under the release index's Blob origin.
    /// Keep the original URL for a retry if that storage endpoint is unavailable.
    pub fn dotnet_blob(&self) -> Option<String> {
        self.sha512.as_ref()?;
        let file = self
            .url
            .strip_prefix("https://builds.dotnet.microsoft.com/dotnet/Sdk/")?;
        if file.contains(['?', '#', '\\']) || file.contains("..") {
            return None;
        }
        Some(format!(
            "https://dotnetcli.blob.core.windows.net/dotnet/Sdk/{file}"
        ))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub os: &'static str,
    pub arm: bool,
}
impl Target {
    pub fn host() -> Self {
        Self {
            os: std::env::consts::OS,
            arm: cfg!(target_arch = "aarch64"),
        }
    }
    pub fn os_name<'a>(&self, mac: &'a str, linux: &'a str, windows: &'a str) -> &'a str {
        match self.os {
            "macos" => mac,
            "windows" => windows,
            _ => linux,
        }
    }
    pub fn cpu<'a>(&self, x86: &'a str, arm: &'a str) -> &'a str {
        if self.arm { arm } else { x86 }
    }
    pub fn arch(&self) -> &'static str {
        self.cpu("x86_64", "aarch64")
    }
    pub fn short(&self) -> &'static str {
        self.cpu("x64", "arm64")
    }
    pub fn triple(&self) -> String {
        format!(
            "{}-{}",
            self.arch(),
            self.os_name("apple-darwin", "unknown-linux-gnu", "pc-windows-msvc")
        )
    }
    pub fn conda(&self) -> &'static str {
        self.os_name(
            self.cpu("osx-64", "osx-arm64"),
            self.cpu("linux-64", "linux-aarch64"),
            self.cpu("win-64", "win-arm64"),
        )
    }
}

pub fn compare(a: &str, b: &str) -> Ordering {
    fn parts(s: &str) -> impl Iterator<Item = u64> + '_ {
        s.split(|c: char| !c.is_ascii_digit())
            .filter_map(|s| s.parse().ok())
    }
    let base = |s: &str| s.find(['-', '+']).unwrap_or(s.len());
    parts(&a[..base(a)])
        .cmp(parts(&b[..base(b)]))
        .then_with(|| parts(a).cmp(parts(b)))
        .then_with(|| a.cmp(b))
}
pub fn normalize(list: &mut Vec<Release>) {
    list.retain(|r| {
        state::component(&r.version).is_ok() && r.version != "all" && !r.url.is_empty()
    });
    for row in list.iter_mut() {
        row.prerelease |= Release::new(&row.version, "").prerelease;
    }
    list.sort_by(|a, b| {
        a.prerelease
            .cmp(&b.prerelease)
            .then_with(|| compare(&b.version, &a.version))
    });
    let mut seen = std::collections::HashSet::new();
    list.retain(|r| seen.insert(r.version.clone()));
}
pub fn builtin() -> Result<Vec<Tool>> {
    Ok(serde_json::from_str(include_str!("tools.json"))?)
}
pub type Catalog = BTreeMap<String, Tool>;
pub fn catalog(store: &Store) -> Result<Catalog> {
    let mut tools = Catalog::new();
    for t in builtin()? {
        ensure!(tools.insert(t.id.clone(), t).is_none(), "duplicate builtin");
    }
    for file in fs::read_dir(&store.plugins)? {
        let p = file?.path();
        if !p.extension().is_some_and(|x| x == "json") {
            continue;
        }
        let t: Tool = state::read(&p)?;
        state::component(&t.id)?;
        ensure!(
            matches!(
                t.kind.as_str(),
                "github" | "json" | "pixi" | "html" | "static"
            ),
            "unknown plugin kind"
        );
        ensure!(
            t.id == t.id.to_ascii_lowercase()
                && t.extra.is_empty()
                && !t.name.chars().any(char::is_control),
            "invalid custom plugin"
        );
        ensure!(
            tools.insert(t.id.clone(), t).is_none(),
            "duplicate plugin in {}",
            p.display()
        );
    }
    Ok(tools)
}
pub fn template(kind: &str) -> Result<Tool> {
    let source = match kind {
        "github" => "owner/repository",
        "json" => "https://example.org/releases.json",
        "html" => "https://example.org/downloads/",
        "static" => "https://example.org/demo.zip",
        "pixi" => "python",
        _ => bail!("expected github, json, html, static or pixi"),
    };
    Ok(Tool {
        id: "demo".into(),
        name: "Demo".into(),
        kind: kind.into(),
        source: source.into(),
        homepage: String::new(),
        extra: vec![],
        executable: String::new(),
    })
}
pub fn lookup(store: &Store, id: &str, pixi: bool) -> Result<Tool> {
    state::component(id)?;
    if pixi {
        let mut tool = template("pixi")?;
        tool.id = id.into();
        tool.name = id.into();
        tool.source = id.into();
        return Ok(tool);
    }
    catalog(store)?
        .remove(id)
        .with_context(|| format!("unknown tool {id}, try lsm plugins"))
}
impl Tool {
    pub fn exe(&self) -> &str {
        if !self.executable.is_empty() {
            return &self.executable;
        }
        match self.id.as_str() {
            "asciinema" => "acast",
            "rustup" => "rustup-init",
            "github-cli" => "gh",
            "ripgrep" => "rg",
            "cygwin" => "setup-x86_64",
            "msys2" => "msys2-installer",
            "git-win" => "PortableGit",
            "miniconda" => "Miniconda3",
            "served" => "serve-d",
            _ => &self.id,
        }
    }
    pub fn is_conda(&self, target: Target) -> bool {
        self.kind == "pixi" && !(target.os == "windows" && !target.arm && !self.extra.is_empty())
    }
    fn resolve(&self, net: &Net, target: Target) -> Result<Vec<Release>> {
        match self.kind.as_str() {
            "github" => github::fetch(self, net, target),
            "pixi" if self.is_conda(target) => conda::list(self, net, target),
            "pixi" if self.id == "erlang" => github::repo(net, "erlang/otp", &self.id, target),
            "builtin" | "html" | "pixi" => sources::fetch(self, net, target),
            "static" => Ok(sources::fixed(self, target)),
            "json" => Ok(serde_json::from_value(net.json(&self.source)?)?),
            _ => bail!("unsupported source {}", self.kind),
        }
    }
    pub fn cache(&self, store: &Store, target: Target) -> Result<PathBuf> {
        let key = hex::encode(Sha256::digest(serde_json::to_vec(self)?));
        Ok(store.cache.join(format!(
            "{}-{}-v2-{}.json",
            self.id,
            target.triple(),
            &key[..16]
        )))
    }
    pub fn releases(&self, store: &Store, fresh: bool, target: Target) -> Result<Vec<Release>> {
        let path = self.cache(store, target)?;
        self.releases_at(&path, fresh, target, || {
            self.resolve(&Net::new(store)?, target)
        })
    }

    fn releases_at(
        &self,
        path: &std::path::Path,
        fresh: bool,
        target: Target,
        resolve: impl FnOnce() -> Result<Vec<Release>>,
    ) -> Result<Vec<Release>> {
        let mut stale = None;
        if !fresh && state::real(path, false)? {
            let age = path
                .metadata()?
                .modified()?
                .elapsed()
                .unwrap_or(Duration::MAX);
            let valid = age.as_secs() < 86400;
            if (valid || (self.kind == "builtin" && self.id == "jdk"))
                && let Ok(mut rows) = state::read::<Vec<Release>>(path)
                && !rows.is_empty()
            {
                if valid {
                    return Ok(rows);
                }
                normalize(&mut rows);
                rows.retain(super::jdk::usable);
                if !rows.is_empty() {
                    stale = Some(rows);
                }
            }
        }
        let mut rows = match (resolve(), stale) {
            (Ok(rows), _) => rows,
            (Err(error), Some(rows)) => {
                // Do not refresh the timestamp. The next lookup must retry both publishers.
                eprintln!(
                    "warning: {error:#}. Using expired JDK index for {}",
                    target.triple()
                );
                return Ok(rows);
            }
            (Err(error), None) => return Err(error),
        };
        normalize(&mut rows);
        // Keep the official stable bootstrap at the existing first position.
        // Historical rustup tags can precede publication of the signed binary.
        if self.id == "rustup"
            && self.kind == "builtin"
            && !rows.iter().any(|r| r.version == "latest")
        {
            rows.splice(0..0, sources::fixed(self, target));
        }
        ensure!(
            !rows.is_empty(),
            "{}: no published package matched {} (check upstream or platform)",
            self.id,
            target.triple()
        );
        state::save(path, &rows)?;
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    #[test]
    fn jdk_stale_index_is_last_resort_and_never_refreshed_on_failure() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("index.json");
        let target = Target::host();
        let tool = builtin()?.into_iter().find(|t| t.id == "jdk").unwrap();
        let offline = || -> Result<Vec<Release>> { bail!("both sources failed") };
        let expire = || -> Result<_> {
            let file = fs::File::options().write(true).open(&path)?;
            file.set_modified(SystemTime::now() - Duration::from_secs(90000))?;
            Ok(file.metadata()?.modified()?)
        };
        let row = Release::new("21.0.1+1", "https://example.org/jdk.tar.gz");
        state::save(&path, &vec![row.clone()])?;
        assert_eq!(
            tool.releases_at(&path, false, target, || panic!("fresh cache should hit"))?[0].version,
            row.version
        );
        let timestamp = expire()?;
        assert_eq!(
            tool.releases_at(&path, false, target, offline)?[0].version,
            row.version
        );
        assert_eq!(fs::metadata(&path)?.modified()?, timestamp);
        assert!(tool.releases_at(&path, true, target, offline).is_err());
        let mut other = tool.clone();
        other.id = "node".into();
        assert!(other.releases_at(&path, false, target, offline).is_err());
        let updated = Release::new("25.0.1+1", "https://example.org/25.tar.gz");
        assert_eq!(
            tool.releases_at(&path, false, target, || Ok(vec![updated]))?[0].version,
            "25.0.1+1"
        );
        assert_eq!(state::read::<Vec<Release>>(&path)?[0].version, "25.0.1+1");
        for invalid in [
            "broken",
            "[]",
            r#"[{"version":"21","url":"file:///tmp/jdk"}]"#,
        ] {
            fs::write(&path, invalid)?;
            expire()?;
            assert!(tool.releases_at(&path, false, target, offline).is_err());
        }
        Ok(())
    }
}
