use crate::{
    environment::shell,
    plugins::registry,
    storage::state::{self, Store},
};
use anyhow::{Context, Result, ensure};
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::PathBuf,
};

pub fn doctor(
    store: &Store,
    machine: bool,
    quiet: bool,
    strict: bool,
    choice: Option<String>,
) -> Result<i32> {
    let mut rows = vec![];
    let mut check = |name: &str, ok: bool, detail: String| {
        rows.push(json!({"check":name,"status":if ok{"OK"}else{"WARN"},"detail":detail}));
    };
    let exe = env::current_exe()?.canonicalize()?;
    let visible = env::split_paths(&env::var_os("PATH").unwrap_or_default()).any(|p| {
        p.join(exe.file_name().unwrap_or_default())
            .canonicalize()
            .ok()
            .as_ref()
            == Some(&exe)
    });
    check("PATH", visible, exe.display().to_string());
    check(
        "home",
        !store.root.metadata()?.permissions().readonly(),
        store.root.display().to_string(),
    );
    check("plugins", true, registry::catalog(store)?.len().to_string());
    let shell = choice.unwrap_or_else(shell::default_shell);
    shell::init(&shell)?;
    check(
        "shell",
        env::var("LSM_SHELL").is_ok_and(|s| s == shell),
        format!("lsm init {shell}"),
    );
    let installed = store.all(None)?;
    check("installed", true, installed.len().to_string());
    for (id, v) in store.effective()? {
        check(
            &id,
            store
                .get(&id, &v)?
                .is_some_and(|m| m.platform == registry::Target::host().triple()),
            v,
        );
    }
    let warnings = rows.iter().filter(|r| r["status"] != "OK").count();
    if quiet {
        rows.retain(|r| r["status"] != "OK");
    }
    if machine {
        crate::cli::json(&json!({"checks":rows,"warnings":warnings}))?;
    } else {
        for r in rows {
            println!(
                "[{}] {} {}",
                r["status"].as_str().unwrap_or(""),
                r["check"].as_str().unwrap_or(""),
                r["detail"].as_str().unwrap_or("")
            );
        }
    }
    Ok(i32::from(strict && warnings != 0))
}

pub fn migrate(
    store: &Store,
    map: Option<PathBuf>,
    asdf: bool,
    vfox: bool,
    system: bool,
) -> Result<()> {
    ensure!(asdf || vfox || system, "choose --asdf, --vfox or --system");
    let mut mapping = BTreeMap::from([
        ("nodejs".to_owned(), "node".to_owned()),
        ("golang".into(), "go".into()),
        ("java".into(), "jdk".into()),
    ]);
    if let Some(path) = map {
        for line in fs::read_to_string(path)?
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            let words = line.split_whitespace().collect::<Vec<_>>();
            ensure!(words.len() == 2, "expected two names");
            for word in &words {
                state::component(word)?;
            }
            mapping.insert(words[0].into(), words[1].into());
        }
    }
    let tools = registry::catalog(store)?;
    let home = dirs::home_dir().context("home missing")?;
    for (source, enabled) in [("asdf", asdf), ("vfox", vfox), ("system", system)] {
        if !enabled {
            continue;
        }
        let mut rows = BTreeSet::new();
        if source == "system" {
            // Only inspect names. Never run an arbitrary executable discovered on PATH.
            for path in env::split_paths(&env::var_os("PATH").unwrap_or_default())
                .filter(|p| p.is_absolute())
            {
                for tool in tools.values() {
                    let name = match tool.id.as_str() {
                        "jdk" => "java",
                        "python" if !cfg!(windows) => "python3",
                        "rust" => "rustc",
                        "neovim" => "nvim",
                        "vscode" => "code",
                        _ => tool.exe(),
                    };
                    state::component(name)?;
                    if path
                        .join(format!("{name}{}", env::consts::EXE_SUFFIX))
                        .is_file()
                    {
                        rows.insert(format!("{}@latest", tool.id));
                    }
                }
            }
        } else {
            let base = if source == "asdf" {
                env::var_os("ASDF_DATA_DIR")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| home.join(".asdf"))
                    .join("installs")
            } else {
                env::var_os("VFOX_HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| home.join(".version-fox"))
                    .join("cache")
            };
            for e in fs::read_dir(base)? {
                let e = e?;
                if !e.file_type()?.is_dir() {
                    continue;
                }
                let old = e.file_name().to_string_lossy().into_owned();
                let id = mapping.get(&old).unwrap_or(&old);
                if !tools.contains_key(id) {
                    continue;
                }
                for version in fs::read_dir(e.path())? {
                    let version = version?;
                    if !version.file_type()?.is_dir() {
                        continue;
                    }
                    let name = version.file_name().to_string_lossy().into_owned();
                    let v = name.strip_prefix(&format!("{old}-")).unwrap_or(&name);
                    if state::component(v).is_ok() {
                        rows.insert(format!("{id}@{v}"));
                    }
                }
            }
        }
        let path = PathBuf::from(format!("migration_from_{source}.txt"));
        let text = rows.into_iter().collect::<Vec<_>>().join("\n") + "\n";
        state::write(&path, text.as_bytes(), false)?;
        println!("saved {} (no installation)", path.display());
    }
    Ok(())
}
