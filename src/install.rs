use crate::{
    archive, conda,
    net::Net,
    registry::{self, Release, Target, Tool},
    state::{self, Installed, Store, Versions},
};
use anyhow::{Context, Result, ensure};
use reqwest::Url;
use std::{fs, io::Read, path::Path};

pub fn resolve(store: &Store, tool: &Tool, version: &str, fresh: bool) -> Result<Release> {
    let target = Target::host();
    let rows = tool.releases(store, fresh, target)?;
    let mut chosen = if version == "latest" {
        rows.into_iter().next()
    } else {
        rows.into_iter().find(|r| r.version == version)
    };
    if chosen.is_none()
        && tool.id == "kubectl"
        && version.split('.').count() == 3
        && version.split('.').all(|s| s.parse::<u32>().is_ok())
    {
        chosen = Some(crate::sources::kubectl(version, target));
    }
    if chosen.is_none() && tool.kind == "github" {
        let net = Net::new()?;
        for prefix in ["v", "", "bun-v"] {
            let url = format!(
                "https://api.github.com/repos/{}/releases/tags/{prefix}{version}",
                tool.source
            );
            if let Ok(row) = net.json(&url) {
                chosen =
                    crate::github::parse(&serde_json::Value::Array(vec![row]), &tool.id, target)?
                        .into_iter()
                        .find(|r| r.version == version);
            } else if let Ok(rows) = crate::github::by_tag(
                &net,
                &tool.source,
                &tool.id,
                &format!("{prefix}{version}"),
                target,
            ) {
                chosen = rows.into_iter().find(|r| r.version == version);
            }
            if chosen.is_some() {
                break;
            }
        }
    }
    chosen.with_context(|| {
        format!(
            "no package for {}@{version} on {}",
            tool.id,
            target.triple()
        )
    })
}

fn expected(net: &Net, id: &str, release: &Release, file: &str) -> Result<Option<String>> {
    if let Some(digest) = &release.sha256 {
        return Ok(Some(digest.clone()));
    }
    if matches!(id, "node" | "fzf") {
        let version = &release.version;
        let sums = net.text(&if id=="node" {
            format!("https://nodejs.org/dist/v{version}/SHASUMS256.txt")
        } else {
            format!("https://github.com/junegunn/fzf/releases/download/v{version}/fzf_{version}_checksums.txt")
        })?;
        let sum = sums
            .lines()
            .find_map(|line| {
                let mut parts = line.split_whitespace();
                let hash = parts.next()?;
                (parts.next()?.trim_start_matches('*') == file).then(|| hash.to_owned())
            })
            .context("missing publisher checksum")?;
        return Ok(Some(sum));
    }
    if matches!(id, "kubectl" | "rustup" | "gradle") {
        let text = net.text(&format!("{}.sha256", release.url))?;
        return Ok(Some(
            text.split_whitespace()
                .next()
                .context("missing checksum")?
                .into(),
        ));
    }
    Ok(None)
}

fn fetch(tool: &Tool, release: &Release, payload: &Path, strict: bool) -> Result<String> {
    let net = Net::new()?;
    let url = Url::parse(&release.url)?;
    let name = release
        .filename
        .as_deref()
        .or_else(|| url.path_segments()?.next_back())
        .context("missing filename")?;
    let checksum = expected(&net, &tool.id, release, name)?;
    if checksum.is_none() {
        ensure!(!strict, "no published SHA-256 for {}", tool.id);
        eprintln!(
            "warning: {}@{} has no verified publisher SHA-256",
            tool.id, release.version
        );
    }
    let mut temp =
        tempfile::NamedTempFile::new_in(payload.parent().context("payload missing parent")?)?;
    let actual = net.download(url.as_str(), &mut temp)?;
    if let Some(sum) = checksum {
        ensure!(
            sum.eq_ignore_ascii_case(&actual),
            "SHA-256 mismatch for {}@{}",
            tool.id,
            release.version
        );
    }
    let mut head = [0u8; 128];
    let len = temp.reopen()?.read(&mut head)?;
    let prefix = String::from_utf8_lossy(&head[..len])
        .trim_start()
        .to_ascii_lowercase();
    ensure!(
        !prefix.starts_with("<html")
            && !prefix.starts_with("<!doctype")
            && !prefix.starts_with("<?xml"),
        "publisher returned a web page"
    );
    archive::unpack(temp.path(), name, tool.exe(), payload)?;
    if let Some(core) = &release.core {
        ensure!(
            tool.id == "moonbit" && !strict,
            "unverified secondary archive"
        );
        let dest = crate::shell::root(payload, "moonbit")?.join("lib/core");
        ensure!(!dest.exists(), "unexpected moonbit core directory");
        fs::create_dir_all(&dest)?;
        let mut bundle =
            tempfile::NamedTempFile::new_in(payload.parent().context("missing parent")?)?;
        net.download(core, &mut bundle)?;
        archive::unpack(bundle.path(), "core.zip", "core", &dest)?;
    }
    Ok(actual)
}

fn provision(
    store: &Store,
    id: &str,
    v: &str,
    pixi: bool,
    strict: bool,
    fresh: bool,
) -> Result<Installed> {
    ensure!(v != "all", "use requires a version or latest");
    if v != "latest"
        && let Some(record) = store.get(id, v)?
    {
        ensure!(
            !pixi || record.pixi,
            "version already installed with a different backend"
        );
        ensure!(
            record.platform == Target::host().triple(),
            "installation belongs to another platform"
        );
        ensure!(
            !strict || record.pixi || record.verified,
            "installed version is unverified"
        );
        return Ok(record);
    }
    let tool = registry::lookup(store, id, pixi)?;
    let release = resolve(store, &tool, v, fresh)?;
    let version = release.version.as_str();
    state::component(version)?;
    ensure!(version != "all", "reserved version");
    if let Some(m) = store.get(id, version)? {
        ensure!(
            m.platform == Target::host().triple() && (!pixi || m.pixi),
            "incompatible installation"
        );
        ensure!(
            !strict || m.pixi || m.verified,
            "installed version is unverified"
        );
        return Ok(m);
    }
    let stage = tempfile::Builder::new()
        .prefix(".install-")
        .tempdir_in(&store.root)?;
    let payload = stage.path().join("payload");
    fs::create_dir(&payload)?;
    let pixi = tool.is_conda(Target::host());
    let sha256 = if pixi {
        conda::install(
            store,
            &tool,
            version,
            &payload,
            &store.dir(id, version)?.join("payload"),
        )?;
        None
    } else {
        Some(fetch(&tool, &release, &payload, strict)?)
    };
    if !pixi {
        crate::layout::prepare(&payload, id)?;
    }
    let manifest = Installed {
        id: id.into(),
        version: version.into(),
        source: if pixi {
            format!("conda-forge/{}", tool.source)
        } else {
            release.url
        },
        sha256,
        pixi,
        verified: pixi
            || release.sha256.is_some()
            || matches!(id, "node" | "fzf" | "rustup" | "kubectl" | "gradle"),
        platform: Target::host().triple(),
    };
    store.commit(stage, &manifest)?;
    Ok(manifest)
}

#[derive(Default)]
pub struct Options {
    pub project: bool,
    pub session: bool,
    pub pixi: bool,
    pub strict: bool,
    pub fresh: bool,
}

pub fn activate(store: &Store, requested: &[String], opt: &Options) -> Result<Versions> {
    let _guard = store.writer()?;
    let path = if opt.project {
        state::project()?
    } else {
        store.active.clone()
    };
    let mut active = state::versions(&path)?;
    let parsed = requested
        .iter()
        .map(|line| {
            let (text, pixi) = if let Some(s) = line.strip_prefix("pixi:") {
                (s, true)
            } else {
                (line.as_str(), opt.pixi)
            };
            let (id, v) = state::spec(text)?;
            Ok((id, v, pixi))
        })
        .collect::<Result<Vec<_>>>()?;
    ensure!(!parsed.is_empty(), "no versions specified");
    let mut changed = Versions::new();
    for (id, v, pixi) in parsed {
        let installed = provision(store, id, v, pixi, opt.strict, opt.fresh)
            .with_context(|| format!("install {id}@{v}"))?;
        changed.insert(id.into(), installed.version);
    }
    if !opt.session {
        active.extend(changed.clone());
        state::save(&path, &active)?;
    }
    Ok(changed)
}

pub fn freeze(store: &Store) -> Result<String> {
    let effective = store.effective()?;
    let mut all = store.all(None)?;
    all.sort_by_key(|m| effective.get(&m.id) == Some(&m.version));
    let mut result = String::new();
    for m in all {
        if m.pixi {
            result.push_str("pixi:");
        }
        result.push_str(&format!("{}@{}\n", m.id, m.version));
    }
    Ok(result)
}
