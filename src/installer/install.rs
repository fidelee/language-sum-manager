use super::{archive, conda, layout};
use crate::{
    environment::shell,
    network::client::Net,
    plugins::{
        github,
        registry::{self, Release, Target, Tool},
        sources,
    },
    storage::state::{self, Installed, Store, Versions},
    tui::progress,
};
use anyhow::{Context, Result, ensure};
use reqwest::Url;
use sha2::{Digest, Sha512};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

pub fn resolve(store: &Store, tool: &Tool, version: &str, fresh: bool) -> Result<Release> {
    let target = Target::host();
    let rows = tool.releases(store, fresh, target)?;
    let mut chosen = if version == "latest" {
        rows.into_iter().next()
    } else if tool.id == "jdk" && tool.kind == "builtin" {
        crate::plugins::jdk::select(rows, version)
    } else {
        rows.into_iter().find(|r| r.version == version)
    };
    if chosen.is_none()
        && tool.id == "kubectl"
        && version.split('.').count() == 3
        && version.split('.').all(|s| s.parse::<u32>().is_ok())
    {
        chosen = Some(sources::kubectl(version, target));
    }
    if chosen.is_none() && tool.kind == "github" {
        let net = Net::new(store)?;
        for prefix in ["v", "", "bun-v"] {
            let url = format!(
                "https://api.github.com/repos/{}/releases/tags/{prefix}{version}",
                tool.source
            );
            if let Ok(row) = net.json(&url) {
                chosen = github::parse(&serde_json::Value::Array(vec![row]), &tool.id, target)?
                    .into_iter()
                    .find(|r| r.version == version);
            } else if let Ok(rows) = github::by_tag(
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
    if matches!(id, "kubectl" | "rustup" | "gradle" | "nim") {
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

struct Download {
    root: PathBuf,
    source: String,
    sha256: String,
    verified: bool,
}

fn fetch(
    store: &Store,
    tool: &Tool,
    release: &Release,
    payload: &Path,
    strict: bool,
    fresh: bool,
) -> Result<Download> {
    let net = Net::new(store)?;
    let url = Url::parse(&release.url)?;
    let name = release
        .filename
        .as_deref()
        .or_else(|| url.path_segments()?.next_back())
        .context("missing filename")?;
    let checksum = expected(&net, &tool.id, release, name)?;
    if let Some(hash) = &release.sha512 {
        ensure!(
            hash.len() == 128 && hash.bytes().all(|b| b.is_ascii_hexdigit()),
            "invalid SHA-512 for {}",
            tool.id
        );
    }
    let verified = checksum.is_some() || release.sha512.is_some();
    if !verified {
        ensure!(!strict, "no published SHA-256 or SHA-512 for {}", tool.id);
        eprintln!(
            "warning: {}@{} has no verified publisher SHA-256",
            tool.id, release.version
        );
    }
    let parent = payload.parent().context("payload missing parent")?;
    let cache = store.download_cache(&tool.id, &release.version)?;
    let cached = state::real(&cache, false)?;
    let download = |source: &str| -> Result<_> {
        let mut temp = tempfile::NamedTempFile::new_in(parent)?;
        // Only reuse bytes verified against the current publisher digest.
        if cached
            && !fresh
            && let Some(expected) = &checksum
            && cache.metadata()?.len() <= 256 << 20
        {
            let mut hash = sha2::Sha256::new();
            std::io::copy(&mut fs::File::open(&cache)?, &mut temp)?;
            std::io::copy(&mut temp.reopen()?, &mut hash)?;
            let actual = hex::encode(hash.finalize());
            if actual.eq_ignore_ascii_case(expected) {
                return Ok((temp, actual, source.to_owned()));
            }
            temp = tempfile::NamedTempFile::new_in(parent)?;
        }
        let sha256 = net.download(source, name, &mut temp)?;
        Ok((temp, sha256, source.to_owned()))
    };
    let (temp, actual, source) = if tool.id == "dotnet"
        && tool.kind == "builtin"
        && let Some(blob) = release.dotnet_blob()
    {
        match download(&blob) {
            Err(e) if !e.is::<progress::Cancelled>() => download(url.as_str())?,
            result => result?,
        }
    } else {
        download(url.as_str())?
    };
    if let Some(sum) = &checksum {
        ensure!(
            sum.eq_ignore_ascii_case(&actual),
            "SHA-256 mismatch for {}@{}",
            tool.id,
            release.version
        );
    }
    // A failed integrity check must not trigger a retry against a different URL.
    if let Some(sum) = &release.sha512 {
        let mut hash = Sha512::new();
        std::io::copy(&mut temp.reopen()?, &mut hash)?;
        ensure!(
            sum.eq_ignore_ascii_case(&hex::encode(hash.finalize())),
            "SHA-512 mismatch for {}@{}",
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
    let label = format!("{}@{}", tool.id, release.version);
    let root = progress::installing(&label, || {
        archive::unpack_tool(temp.path(), name, tool.exe(), payload)
    })?;
    if let Some(core) = &release.core {
        ensure!(
            tool.id == "moonbit" && !strict,
            "unverified secondary archive"
        );
        let dest = shell::root(&root, "moonbit")?.join("lib/core");
        ensure!(!dest.exists(), "unexpected moonbit core directory");
        fs::create_dir_all(&dest)?;
        let mut bundle =
            tempfile::NamedTempFile::new_in(payload.parent().context("missing parent")?)?;
        net.download(core, "core.zip", &mut bundle)?;
        progress::installing(&label, || {
            archive::unpack(bundle.path(), "core.zip", "core", &dest)
        })?;
    }
    if checksum.is_some() && temp.as_file().metadata()?.len() <= 256 << 20 {
        // Optional cache failures must not invalidate a successfully unpacked SDK.
        if let Err(error) = temp.persist(&cache) {
            eprintln!("warning: unable to save download cache: {}", error.error);
        }
    }
    Ok(Download {
        root,
        source,
        sha256: actual,
        verified,
    })
}

pub(crate) fn provision(
    store: &Store,
    id: &str,
    v: &str,
    pixi: bool,
    options: &Options,
) -> Result<Installed> {
    let (strict, fresh) = (options.strict, options.fresh);
    ensure!(v != "all", "use requires a version or latest");
    // 本地列表里的 latest 也可能是实际安装的版本名，不能解析成远端版本。
    if (options.installed_only || v != "latest")
        && let Some(record) = store.reusable(id, v)?
    {
        ensure!(
            !pixi || record.matches_conda_package(id),
            "version already installed with a different backend or Conda package"
        );
        ensure!(
            !strict || record.pixi || record.verified,
            "installed version is unverified"
        );
        return Ok(record);
    }
    ensure!(!options.installed_only, "{id}@{v} is no longer installed");
    let tool = registry::lookup(store, id, pixi)?;
    let release = resolve(store, &tool, v, fresh)?;
    let version = release.version.as_str();
    state::component(version)?;
    ensure!(version != "all", "reserved version");
    if let Some(m) = store.reusable(id, version)? {
        ensure!(
            !pixi || m.matches_conda_package(id),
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
    let contents = stage.path().join("contents");
    fs::create_dir(&contents)?;
    let pixi = tool.is_conda(Target::host());
    let (root, source, sha256, verified) = if pixi {
        // Rattler 会把最终前缀写入工具文件，不能再移动环境内部的目录。
        conda::install(store, &tool, version, &contents, &store.dir(id, version)?)?;
        (contents, format!("conda-forge/{}", tool.source), None, true)
    } else {
        let file = fetch(store, &tool, &release, &contents, strict, fresh)?;
        layout::prepare(&file.root, id)?;
        (file.root, file.source, Some(file.sha256), file.verified)
    };
    let manifest = Installed {
        id: id.into(),
        version: version.into(),
        source,
        sha256,
        pixi,
        manual_env: options.manual_env,
        verified,
        platform: Target::host().triple(),
        layout: state::Layout::Flat,
    };
    store.commit(&root, &manifest)?;
    progress::installed(&format!("{id}@{version}"));
    Ok(manifest)
}

#[derive(Default)]
pub struct Options {
    /// 在写锁内复查本地记录，选中行已失效时禁止回退到下载安装。
    pub installed_only: bool,
    pub project: bool,
    pub session: bool,
    pub pixi: bool,
    pub manual_env: bool,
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
            let (text, pixi, manual) = if let Some(s) = line.strip_prefix("pixi:") {
                (s, true, false)
            } else if let Some(s) = line.strip_prefix("conda:") {
                (s, true, true)
            } else {
                (line.as_str(), opt.pixi, opt.manual_env)
            };
            let (id, v) = state::spec(text)?;
            Ok((id, v, pixi, manual))
        })
        .collect::<Result<Vec<_>>>()?;
    ensure!(!parsed.is_empty(), "no versions specified");
    let mut changed = Versions::new();
    let mut modes = BTreeMap::new();
    for (id, v, pixi, manual) in parsed {
        let args = Options {
            manual_env: manual,
            ..*opt
        };
        let installed =
            provision(store, id, v, pixi, &args).with_context(|| format!("install {id}@{v}"))?;
        changed.insert(id.into(), installed.version.clone());
        if pixi {
            // 同一版本可通过 latest 和具体版本重复指定，保留最后一次显式设置。
            modes.insert((id, installed.version.clone()), (installed, manual));
        }
    }
    let selection = if opt.session {
        None
    } else {
        active.extend(changed.clone());
        Some((path.as_path(), &active))
    };
    store.commit_selection(selection, modes.into_values())?;
    Ok(changed)
}

pub fn freeze(store: &Store) -> Result<String> {
    let effective = store.effective()?;
    let mut all = store.all(None)?;
    all.sort_by_key(|m| effective.get(&m.id) == Some(&m.version));
    let mut result = String::new();
    for m in all {
        // 显式前缀会直接按 ID 查询同名包。异名插件需保留原插件映射。
        if m.matches_conda_package(&m.id) {
            result.push_str(if m.manual_env { "conda:" } else { "pixi:" });
        }
        result.push_str(&format!("{}@{}\n", m.id, m.version));
    }
    Ok(result)
}

/// Online probe for a single catalog entry. Use a disposable LSM_HOME.
#[test]
#[ignore = "downloads a real publisher artifact"]
fn online_download() -> Result<()> {
    let id = std::env::var("LSM_CHECK_ID")?;
    let target = crate::cli::args::target(Some(std::env::var("LSM_CHECK_TARGET")?))?;
    let store = Store::open()?;
    let tool = registry::lookup(&store, &id, false)?;
    let releases = tool.releases(&store, true, target)?;
    let release = releases.first().context("no release")?;
    let net = Net::new(&store)?;
    let url = Url::parse(&release.url)?;
    let name = release
        .filename
        .as_deref()
        .or_else(|| url.path_segments()?.next_back())
        .context("missing filename")?;
    let checksum = expected(&net, &id, release, name)?;
    let mut file = tempfile::NamedTempFile::new()?;
    let digest = net.download(&release.url, name, &mut file)?;
    if let Some(sum) = &checksum {
        ensure!(sum.eq_ignore_ascii_case(&digest), "SHA-256 mismatch");
    }
    if let Some(sum) = &release.sha512 {
        let mut hash = Sha512::new();
        std::io::copy(&mut file.reopen()?, &mut hash)?;
        ensure!(
            sum.eq_ignore_ascii_case(&hex::encode(hash.finalize())),
            "SHA-512 mismatch"
        );
    }
    let mut head = [0u8; 128];
    let len = file.reopen()?.read(&mut head)?;
    let prefix = String::from_utf8_lossy(&head[..len])
        .trim_start()
        .to_ascii_lowercase();
    ensure!(
        len > 0 && !prefix.starts_with('<'),
        "empty file or web page"
    );
    if let Some(core) = &release.core {
        net.download(core, "core.zip", &mut tempfile::NamedTempFile::new()?)?;
    }
    println!(
        "LSM_RESULT {}",
        serde_json::json!({
            "id": id, "version": release.version, "url": release.url,
            "bytes": file.as_file().metadata()?.len(), "sha256": digest,
            "verified": checksum.is_some() || release.sha512.is_some()
        })
    );
    Ok(())
}
