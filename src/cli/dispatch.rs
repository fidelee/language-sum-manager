//! Route parsed commands to the corresponding domain modules.
use super::{
    args::{Action, Cli, selection, target},
    json, mcp,
};
use crate::{
    environment::{profile, shell},
    installer::{install, layout},
    manager::{admin, update},
    network::config,
    plugins::registry::{self, Target},
    storage::{
        inventory,
        state::{self, Store},
    },
    tui,
};
use anyhow::{Context, Result, ensure};
use clap::CommandFactory;
use std::{
    env, fs,
    io::{self, IsTerminal},
};

fn plugins(store: &Store, update: bool, machine: bool) -> Result<()> {
    let tools = registry::catalog(store)?.into_values().collect::<Vec<_>>();
    if update {
        let _lock = store.writer()?;
        for t in &tools {
            for os in ["macos", "linux", "windows"] {
                for arm in [false, true] {
                    let path = t.cache(store, Target { os, arm })?;
                    if state::real(&path, false)? {
                        fs::remove_file(path)?;
                    }
                }
            }
        }
    }
    if machine {
        return json(&tools);
    }
    println!("{:18} {:10} NAME", "PLUGIN", "SOURCE");
    for t in &tools {
        println!("{:18} {:10} {}", t.id, t.kind, t.name);
    }
    println!("{} plugins", tools.len());
    Ok(())
}
fn session_shell(store: &Store, selected: state::Versions) -> Result<i32> {
    ensure!(io::stdin().is_terminal(), "session requires a terminal");
    let program = if cfg!(windows) {
        shell::powershell()
    } else {
        env::var_os("SHELL").unwrap_or_else(|| "/bin/sh".into())
    };
    Ok(shell::execute(store, &[program], Some(selected))?
        .code()
        .unwrap_or(1))
}

pub(super) fn run(action: Action) -> Result<i32> {
    match action {
        Action::InstallSelf => return profile::install().map(|()| 0),
        Action::UninstallSelf { keep_data } => return profile::uninstall(keep_data).map(|()| 0),
        Action::AddCompletions => return profile::complete().map(|()| 0),
        Action::IsSessionMode => {
            let mode = if env::var_os("LSM_SESSION").is_some() {
                "session"
            } else {
                "global"
            };
            println!("Current shell is in {mode} mode.");
            return Ok(0);
        }
        Action::SetupHome => {
            state::setup_home()?;
            return Ok(0);
        }
        Action::Version => {
            println!(
                "v{}({})",
                env!("CARGO_PKG_VERSION"),
                option_env!("LSM_GIT_COMMIT").unwrap_or("local")
            );
            return Ok(0);
        }
        Action::Init { shell: s } => {
            print!("{}", shell::init(&s.unwrap_or_else(shell::default_shell))?);
            return Ok(0);
        }
        Action::Completion { shell } => {
            clap_complete::generate(shell, &mut Cli::command(), "lsm", &mut io::stdout());
            return Ok(0);
        }
        Action::Template { kind, dir } => {
            let example = registry::template(&kind)?;
            if let Some(dir) = dir {
                fs::create_dir_all(&dir)?;
                state::write(
                    &dir.join(format!("{kind}.json")),
                    &serde_json::to_vec_pretty(&example)?,
                    false,
                )?;
            } else {
                json(&example)?;
            }
            return Ok(0);
        }
        _ => {}
    }
    let store = Store::open()?;
    match action {
        Action::Update { check, force } => update::run(&store, check, force)?,
        Action::Show => {
            if tui::interactive() {
                return tui::show(&store).map(|()| 0);
            }
            println!("{:20} homepage", "sdkname");
            for t in registry::catalog(&store)?.values() {
                println!("{:20} {}", t.id, tui::clip(&t.homepage, 1024));
            }
        }
        Action::Local {
            sdk,
            current: false,
            json: false,
        } if tui::interactive() => {
            if let Some(tui::Choice::Use { spec, scope, .. }) =
                tui::installed(&store, sdk.as_deref())?
            {
                install::activate(
                    &store,
                    std::slice::from_ref(&spec),
                    &install::Options {
                        installed_only: true,
                        project: scope == tui::Scope::Project,
                        ..Default::default()
                    },
                )?;
                println!("selected {spec}");
            }
        }
        Action::InstalledInfo
        | Action::InstalledSdks
        | Action::Local {
            sdk: None,
            current: false,
            json: false,
        } => {
            let mut entries = std::collections::BTreeMap::<String, Vec<String>>::new();
            for m in store.all(None)? {
                entries.entry(m.id).or_default().push(m.version);
            }
            for (id, versions) in entries {
                if matches!(action, Action::InstalledInfo) {
                    println!("{id}: {}", versions.join(", "));
                } else {
                    println!("{id}");
                }
            }
        }
        Action::SetProxy { url } => config::change(&store, config::Setting::Proxy(url))?,
        Action::SetReverseProxy { url } => config::change(&store, config::Setting::Reverse(url))?,
        Action::SetDownloadThreads { count } => {
            config::change(&store, config::Setting::Threads(count))?
        }
        Action::ToggleCustomedMirrors => config::change(&store, config::Setting::Toggle)?,
        Action::Plugins { update_all, json } => plugins(&store, update_all, json)?,
        Action::Search {
            sdk,
            pixi,
            no_cache,
            range,
            json: machine,
            target: host,
        } => {
            if let Some(id) = sdk {
                let tool = registry::lookup(&store, &id, pixi)?;
                let platform = target(host)?;
                let rows = tool.releases(&store, no_cache, platform)?;
                let slice = selection(&rows, range.as_deref())?;
                if machine {
                    json(&slice)?;
                } else if tui::interactive() {
                    tui::query(&store, &id, Some((&tool, slice, platform)))?;
                } else {
                    println!("{:<24} installer", tool.id);
                    for r in slice {
                        println!("{:<24} {}", r.version, tui::installer(&tool, r, platform));
                    }
                }
            } else {
                plugins(&store, false, machine)?;
            }
        }
        Action::Local {
            sdk,
            current,
            json: machine,
        } => {
            let selected = store.effective()?;
            let mut rows = store.all(sdk.as_deref())?;
            if current {
                rows.retain(|m| selected.get(&m.id) == Some(&m.version));
            }
            if machine {
                json(&rows)?;
            } else {
                if sdk.is_none() {
                    println!("{:16} {:22} STATUS", "TOOL", "VERSION");
                }
                for m in rows {
                    let status = if selected.get(&m.id) == Some(&m.version) {
                        "<current>"
                    } else {
                        ""
                    };
                    if sdk.is_some() && current {
                        println!("{}", m.version);
                    } else if sdk.is_some() {
                        println!("{}{status}", m.version);
                    } else {
                        println!("{:16} {:22} {}", m.id, m.version, status);
                    }
                }
            }
        }
        Action::Use {
            installed_only,
            spec,
            file,
            enable_locked_version,
            session,
            lock,
            manual_conda,
            pixi,
            no_cache,
            require_checksum,
        } => {
            let lock = lock && !session;
            if enable_locked_version {
                let locked = state::versions(&state::project()?)?;
                if locked.is_empty() {
                    return Ok(0);
                }
                for (id, version) in &locked {
                    ensure!(
                        store.reusable(id, version)?.is_some(),
                        "missing {id}@{version}, run lsm cdhook --install first"
                    );
                }
                return session_shell(&store, locked);
            }
            if session {
                ensure!(io::stdin().is_terminal(), "session requires a terminal");
                ensure!(
                    env::var_os("LSM_SESSION").is_none() || store.root.join("nested").is_file(),
                    "nested sessions disabled"
                );
            }
            let requested = if let Some(p) = file {
                ensure!(
                    state::real(&p, false)? && p.metadata()?.len() <= 1024 * 1024,
                    "invalid restore file"
                );
                fs::read_to_string(p)?
                    .lines()
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && !s.starts_with('#'))
                    .map(str::to_owned)
                    .collect()
            } else {
                let spec = spec.context("tool required")?;
                ensure!(
                    spec.contains('@'),
                    "specify tool@version, e.g. lsm use node@latest"
                );
                vec![spec]
            };
            let changed = install::activate(
                &store,
                &requested,
                &install::Options {
                    project: lock,
                    session,
                    pixi: pixi || manual_conda,
                    manual_env: manual_conda,
                    strict: require_checksum,
                    fresh: no_cache,
                    installed_only,
                },
            )?;
            for (id, v) in &changed {
                println!("selected {id}@{v}");
                if manual_conda {
                    let record = store.get(id, v)?.context("selected version is missing")?;
                    println!(
                        "Conda 安装位置 {}，请手动配置环境",
                        store.content_dir(&record)?.display()
                    );
                }
            }
            if session
                || (lock
                    && tui::interactive()
                    && (env::var_os("LSM_SESSION").is_none()
                        || store.root.join("nested").is_file()))
            {
                return session_shell(&store, changed);
            }
        }
        Action::Setup { sdk } => layout::setup(&store, &sdk)?,
        Action::Uninstall { spec } => {
            ensure!(spec.contains('@'), "specify tool@version or tool@all");
            let (id, v) = state::spec(&spec)?;
            for removed in store.remove(id, v)? {
                println!("removed {removed}");
            }
        }
        Action::Export { file, force } => inventory::export(&store, &file, force)?,
        Action::Import {
            file,
            dry_run,
            require_checksum,
        } => {
            inventory::import(&store, &file, dry_run, require_checksum)?;
        }
        Action::Freeze { file, force } => {
            let path = file.unwrap_or_else(|| {
                format!("lsm_{}.txt", jiff::Zoned::now().strftime("%Y%m%d")).into()
            });
            state::write(&path, install::freeze(&store)?.as_bytes(), force)?;
            println!("saved {}", path.display());
        }
        Action::Exec { args } => {
            return Ok(shell::execute(&store, &args, None)?.code().unwrap_or(1));
        }
        Action::Env {
            shell: s,
            json: machine,
        } => {
            let env = shell::Environment::collect(&store)?;
            if machine {
                json(
                    &env.vars
                        .iter()
                        .map(|(k, v)| (k, v.to_string_lossy()))
                        .collect::<std::collections::BTreeMap<_, _>>(),
                )?;
            } else {
                print!("{}", env.emit(&s.unwrap_or_else(shell::default_shell))?);
            }
        }
        Action::Cdhook { install: apply } => {
            let mut pending = vec![];
            for (k, v) in state::versions(&state::project()?)? {
                let exists = store.reusable(&k, &v)?.is_some();
                println!("{k}@{v} {}", if exists { "installed" } else { "missing" });
                if !exists {
                    pending.push(format!("{k}@{v}"));
                }
            }
            if apply && !pending.is_empty() {
                install::activate(
                    &store,
                    &pending,
                    &install::Options {
                        session: true,
                        ..Default::default()
                    },
                )?;
            }
        }
        Action::Nested => {
            let _guard = store.writer()?;
            let path = store.root.join("nested");
            if state::real(&path, false)? {
                fs::remove_file(path)?;
                println!("disabled");
            } else {
                fs::File::create_new(path)?;
                println!("enabled");
            }
        }
        Action::Session => println!(
            "{}",
            env::var("LSM_SESSION").unwrap_or_else(|_| "inactive".into())
        ),
        Action::Migrate {
            map,
            asdf,
            vfox,
            system,
        } => admin::migrate(&store, map, asdf, vfox, system)?,
        Action::Doctor {
            json,
            quiet,
            strict,
            shell,
            ..
        } => return admin::doctor(&store, json, quiet, strict, shell),
        Action::Mcp { allow_write } => mcp::serve(&store, allow_write)?,
        _ => unreachable!(),
    }
    Ok(0)
}
