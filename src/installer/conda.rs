//! conda-forge metadata and dependency-aware installations.
use crate::{
    network::client::Net,
    plugins::registry::{Release, Target, Tool},
    storage::state::{self, Store},
};
use anyhow::{Context, Result, ensure};
use rattler::{install::Installer, package_cache::PackageCache};
use rattler_conda_types::{Channel, MatchSpec, ParseStrictness, RepoData, RepoDataRecord};
use rattler_solve::{SolverImpl, SolverTask, resolvo};
use rattler_virtual_packages::VirtualPackage;
use serde::Deserialize;
use serde_json::{Value, value::RawValue};
use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::Read,
    path::Path,
    time::Duration,
};

const BASE: &str = "https://conda.anaconda.org/conda-forge/";

pub fn parse(data: &Value, t: Target) -> Vec<Release> {
    let mut rows = vec![];
    for f in data["files"].as_array().into_iter().flatten() {
        if f["attrs"]["subdir"] != t.conda() && f["attrs"]["subdir"] != "noarch" {
            continue;
        }
        if let Some(labels) = f["labels"].as_array()
            && !labels.iter().any(|x| x == "main")
        {
            continue;
        }
        if let (Some(v), Some(name)) = (f["version"].as_str(), f["basename"].as_str()) {
            rows.push(Release::new(v, format!("{BASE}{name}")).checked(f["sha256"].as_str()));
        }
    }
    rows
}

pub fn list(tool: &Tool, net: &Net, t: Target) -> Result<Vec<Release>> {
    state::component(&tool.source)?;
    Ok(parse(
        &net.json(&format!(
            "https://api.anaconda.org/package/conda-forge/{}",
            tool.source
        ))?,
        t,
    ))
}

fn index(store: &Store, net: &Net, subdir: &str) -> Result<Vec<u8>> {
    let file = store.cache.join(format!("{subdir}.zst"));
    if !state::real(&file, false)?
        || file
            .metadata()?
            .modified()?
            .elapsed()
            .unwrap_or(Duration::MAX)
            .as_secs()
            >= 86400
    {
        let mut tmp = tempfile::NamedTempFile::new_in(&store.cache)?;
        let name = format!("{subdir}/repodata.json.zst");
        net.download(&format!("{BASE}{name}"), &name, &mut tmp)?;
        tmp.persist(&file)?;
    }
    let mut data = Vec::new();
    let limit = 1536 * 1024 * 1024;
    zstd::Decoder::new(File::open(file)?)?
        .take(limit + 1)
        .read_to_end(&mut data)?;
    ensure!(data.len() <= limit as usize, "conda repodata too large");
    Ok(data)
}

#[derive(Deserialize)]
struct Index<'a> {
    #[serde(borrow)]
    packages: HashMap<&'a str, &'a RawValue>,
    #[serde(borrow, rename = "packages.conda", default)]
    modern: HashMap<&'a str, &'a RawValue>,
    #[serde(default)]
    removed: HashSet<&'a str>,
}

/// Retain borrowed records until the transitive dependency graph needs them.
fn records(name: &str, raw: &[Vec<u8>]) -> Result<Vec<RepoDataRecord>> {
    let mut by_name: HashMap<&str, Vec<_>> = HashMap::new();
    for bytes in raw {
        let index: Index = serde_json::from_slice(bytes)?;
        for (file, value) in index.packages.into_iter().chain(index.modern) {
            if index.removed.contains(file) {
                continue;
            }
            if let Some(pkg) = file.rsplitn(3, '-').nth(2) {
                by_name.entry(pkg).or_default().push((file, value));
            }
        }
    }
    let channel = Channel::from_url(reqwest::Url::parse(BASE)?);
    let mut pending = vec![name.to_string()];
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    while let Some(pkg) = pending.pop() {
        if !seen.insert(pkg.clone()) {
            continue;
        }
        let Some(entries) = by_name.remove(pkg.as_str()) else {
            continue;
        };
        let (modern, legacy): (HashMap<_, _>, HashMap<_, _>) = entries
            .into_iter()
            .partition(|(f, _)| f.ends_with(".conda"));
        let mut selected = HashMap::new();
        selected.insert("packages", legacy);
        selected.insert("packages.conda", modern);
        let repodata: RepoData = serde_json::from_slice(&serde_json::to_vec(&selected)?)?;
        for record in repodata.into_repo_data_records(&channel) {
            for dep in &record.package_record.depends {
                if let Some(d) = dep.split_whitespace().next()
                    && !seen.contains(d)
                {
                    pending.push(d.into());
                }
            }
            out.push(record);
        }
    }
    Ok(out)
}

pub fn install(
    store: &Store,
    tool: &Tool,
    version: &str,
    stage: &Path,
    final_dir: &Path,
) -> Result<()> {
    state::component(&tool.source)?;
    let net = Net::new(store)?;
    let data = [
        index(store, &net, Target::host().conda())?,
        index(store, &net, "noarch")?,
    ];
    let candidates = records(&tool.source, &data)?;
    drop(data);
    let mut task = SolverTask::from_iter([candidates.as_slice()]);
    task.specs = vec![MatchSpec::from_str(
        &format!("{} =={version}", tool.source),
        ParseStrictness::Lenient,
    )?];
    task.virtual_packages = VirtualPackage::detect(&Default::default(), None)?
        .into_iter()
        .map(Into::into)
        .collect();
    let solved = resolvo::Solver
        .solve(task)
        .context("conda dependency resolution")?
        .records;
    ensure!(
        !solved.is_empty()
            && solved
                .iter()
                .all(|r| r.url.as_str().starts_with(BASE) && r.package_record.sha256.is_some()),
        "missing SHA-256 or unexpected conda channel"
    );
    let mut solved = solved;
    for record in &mut solved {
        record.url = net.config.route(&record.url)?;
    }
    let cache = store.cache.join("packages");
    if !state::real(&cache, true)? {
        std::fs::create_dir(&cache)?;
        state::write(&cache.join(".lsm-owned"), b"lsm\n", false)?;
    }
    let runtime = tokio::runtime::Runtime::new()?;
    let label = format!("{}@{} · {} 个包", tool.id, version, solved.len());
    runtime.block_on(crate::tui::progress::track(
        &label,
        &Default::default(),
        async {
            let mut installer = Installer::new().with_max_concurrent_requests(net.config.threads);
            if let Some(proxy) = &net.config.proxy {
                let client = reqwest_conda::Client::builder()
                    .proxy(reqwest_conda::Proxy::all(proxy)?)
                    .build()?;
                installer = installer.with_download_client(client);
            }
            installer
                .with_package_cache(PackageCache::new(cache))
                .with_execute_link_scripts(false)
                .with_alternative_target_prefix(final_dir)
                .install(stage, solved)
                .await?;
            Ok(())
        },
    ))?;
    Ok(())
}
