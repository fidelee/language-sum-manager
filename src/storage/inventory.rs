//! Portable inventories contain version IDs, never download addresses, scripts or user paths.
use crate::{
    installer::install::{self, Options},
    plugins::registry::{self, Target},
    storage::state::{self, Installed, Store},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fs, path::Path};

const SCHEMA: u8 = 1;
const MAX_FILE: usize = 1024 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Inventory {
    schema: u8,
    tools: Vec<Entry>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    id: String,
    version: String,
    backend: Backend,
    selected: bool,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Backend {
    Plugin,
    Pixi,
    Conda,
}

fn matches_plugin(installed: &Installed, catalog: &registry::Catalog) -> bool {
    match catalog.get(&installed.id) {
        Some(tool) if tool.is_conda(Target::host()) => {
            installed.matches_conda_package(&tool.source)
        }
        _ => !installed.pixi,
    }
}

impl Entry {
    fn check_installation(&self, m: &Installed, catalog: &registry::Catalog) -> Result<()> {
        let compatible = match self.backend {
            Backend::Plugin => matches_plugin(m, catalog),
            Backend::Pixi | Backend::Conda => m.matches_conda_package(&self.id),
        };
        ensure!(
            m.platform == Target::host().triple() && compatible,
            "incompatible installation {}@{}: check platform and package source",
            self.id,
            m.version
        );
        Ok(())
    }
}

impl Inventory {
    fn check(&self) -> Result<()> {
        ensure!(
            self.schema == SCHEMA,
            "unsupported inventory schema {}",
            self.schema
        );
        let mut versions = BTreeSet::new();
        let mut selected = BTreeSet::new();
        for entry in &self.tools {
            let (id, version) = (&entry.id, &entry.version);
            state::component(id)?;
            state::component(version)?;
            ensure!(
                id.to_ascii_lowercase() == *id && version != "all",
                "invalid tool {id}@{version}"
            );
            ensure!(
                versions.insert((id, version)),
                "duplicate version {id}@{version}"
            );
            ensure!(
                !entry.selected || selected.insert(id),
                "multiple selections for {id}"
            );
        }
        Ok(())
    }
}

pub fn export(store: &Store, path: &Path, force: bool) -> Result<()> {
    let _guard = store.writer()?;
    let selected = store.effective()?;
    let catalog = registry::catalog(store)?;
    let mut tools = Vec::new();
    for m in store.all(None)? {
        // A built-in plugin may use a different Conda package name, or offer a
        // native build on another OS. Leave that choice to the target plugin.
        let backend = if m.manual_env {
            Backend::Conda
        } else if m.pixi && !matches_plugin(&m, &catalog) {
            Backend::Pixi
        } else {
            Backend::Plugin
        };
        tools.push(Entry {
            selected: selected.get(&m.id) == Some(&m.version),
            id: m.id,
            version: m.version,
            backend,
        });
    }
    let inventory = Inventory {
        schema: SCHEMA,
        tools,
    };
    inventory.check()?;
    let mut bytes = serde_json::to_vec_pretty(&inventory)?;
    bytes.push(b'\n');
    ensure!(bytes.len() <= MAX_FILE, "inventory exceeds 1 MiB");
    state::write(path, &bytes, force)?;
    println!(
        "已导出 {} 个版本到 {}",
        inventory.tools.len(),
        path.display()
    );
    Ok(())
}

pub fn import(store: &Store, path: &Path, dry_run: bool, strict: bool) -> Result<()> {
    ensure!(
        state::real(path, false)? && fs::metadata(path)?.len() <= MAX_FILE as u64,
        "missing or oversized inventory (limit 1 MiB)"
    );
    let inventory: Inventory = state::read(path)?;
    inventory.check()?;
    let _guard = store.writer()?;
    let original = state::versions(&store.active)?;
    let mut active = original.clone();
    let catalog = registry::catalog(store)?;
    let mut plan = Vec::with_capacity(inventory.tools.len());
    // Validate the whole input and pre-existing installations before any downloads.
    for entry in &inventory.tools {
        let (id, version) = (&entry.id, &entry.version);
        let installed = store.reusable(id, version)?;
        if let Some(m) = &installed {
            entry.check_installation(m, &catalog)?;
            ensure!(
                !strict || m.pixi || m.verified,
                "installed version is unverified: {id}@{version}"
            );
        } else {
            ensure!(
                entry.backend != Backend::Plugin || catalog.contains_key(id),
                "missing plugin {id}, install its definition first"
            );
        }
        // An installed but unselected version must not unset another machine's default.
        if dry_run {
            let action = if installed.is_some() {
                "复用"
            } else {
                "安装"
            };
            let mark = if entry.selected {
                "  → 设为默认"
            } else {
                ""
            };
            println!("{action} {id}@{version}{mark}");
        }
        plan.push((entry, installed));
    }
    if dry_run || inventory.tools.is_empty() {
        println!("清单共 {} 个版本，未更改选择", inventory.tools.len());
        return Ok(());
    }
    let mut changes: Vec<Installed> = Vec::new();
    let mut resolved = BTreeSet::new();
    for (entry, installed) in plan {
        let (id, version) = (&entry.id, &entry.version);
        let manual = entry.backend == Backend::Conda;
        let opts = Options {
            strict,
            manual_env: manual,
            ..Default::default()
        };
        // The writer lock protects this snapshot. A literal "latest" may be an
        // installed installer ID, not a request to resolve a new release.
        let m = match installed {
            Some(record) => record,
            None => {
                // Resolving "latest" can reuse a concrete version absent from the plan.
                let record =
                    install::provision(store, id, version, entry.backend != Backend::Plugin, &opts)
                        .with_context(|| format!("import {id}@{version}"))?;
                entry.check_installation(&record, &catalog)?;
                record
            }
        };
        // latest 可能与清单中的具体版本指向同一安装，提交选择前按实际版本去重。
        ensure!(
            resolved.insert((id, m.version.clone())),
            "duplicate version {id}@{}",
            m.version
        );
        if entry.selected {
            active.insert(id.clone(), m.version.clone());
        }
        if m.pixi && m.manual_env != manual {
            changes.push(m);
        }
    }
    // Defer changes to previously installed tools until all downloads succeeded.
    // Roll back the old PATH modes if any metadata write or the final commit fails.
    let mut applied = 0;
    let commit = (|| -> Result<()> {
        for m in &changes {
            store.set_manual_env(m.clone(), !m.manual_env)?;
            applied += 1;
        }
        if active != original {
            state::save(&store.active, &active)?;
        }
        Ok(())
    })();
    if let Err(error) = commit {
        for m in changes[..applied].iter().rev() {
            if let Err(e) = store.set_manual_env(m.clone(), m.manual_env) {
                eprintln!(
                    "unable to restore environment mode for {}@{}: {e}",
                    m.id, m.version
                );
            }
        }
        return Err(error);
    }
    for entry in inventory.tools.iter().filter(|e| e.selected) {
        println!("selected {}@{}", entry.id, active[&entry.id]);
    }
    println!(
        "已导入 {} 个版本，项目锁和临时会话仍优先生效",
        inventory.tools.len()
    );
    Ok(())
}
