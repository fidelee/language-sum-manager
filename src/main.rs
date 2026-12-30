mod admin;
mod archive;
mod conda;
mod github;
mod guide;
mod install;
mod inventory;
mod layout;
mod mcp;
mod net;
mod network;
mod profile;
mod progress;
mod registry;
mod shell;
mod sources;
mod state;
#[cfg(test)]
mod tests;
mod tui;
mod update;

use anyhow::{Context, Result, bail, ensure};
use clap::{CommandFactory, Parser, Subcommand};
use registry::Target;
use state::Store;
use std::{
    env,
    ffi::OsString,
    fs,
    io::{self, IsTerminal},
    path::PathBuf,
    process::ExitCode,
};

#[derive(Parser)]
#[command(
    name = "lsm",
    version,
    override_help = guide::overview(),
    about = "Language Sum Manager · manage developer tools and SDK versions",
    after_help = "Run lsm without arguments to browse plugins and versions interactively."
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Action>,
}

#[derive(Subcommand)]
enum Action {
    /// Print the version of lsm
    #[command(visible_alias = "v")]
    Version,
    /// Update lsm from the latest stable GitHub release
    Update {
        /// Print installed and available versions without installing
        #[arg(long, conflicts_with = "force")]
        check: bool,
        /// Reinstall an identical release, never downgrade
        #[arg(long)]
        force: bool,
    },
    /// Interactive data directory prompt invoked by the bundled installers.
    #[command(name = "__setup-home", hide = true)]
    SetupHome,
    /// Install the current binary and enable startup integration
    #[command(visible_aliases = ["i", "is"])]
    InstallSelf,
    /// Remove lsm, managed SDK versions and their download caches
    #[command(visible_alias = "Uins")]
    UninstallSelf {
        /// Leave installed SDKs and cached packages in place
        #[arg(long)]
        keep_data: bool,
    },
    /// Add lsm command completion to the current shell profile
    #[command(visible_alias = "ac")]
    AddCompletions,
    /// Show supported tools and their homepages
    #[command(visible_alias = "S")]
    Show,
    /// List the names of installed tools
    #[command(visible_alias = "in")]
    InstalledSdks,
    /// Show installed tools and their versions
    #[command(visible_aliases = ["ii", "list"])]
    InstalledInfo,
    /// Configure the download proxy, or off
    #[command(visible_alias = "sp")]
    SetProxy { url: String },
    /// Prefix download URLs with an HTTPS reverse proxy, or off
    #[command(visible_aliases = ["sr", "srp"])]
    SetReverseProxy { url: String },
    /// Set the maximum parallel download count
    #[command(visible_aliases = ["sdt", "st"])]
    SetDownloadThreads { count: usize },
    /// Toggle the user-defined mirrors in network.json
    #[command(visible_aliases = ["tcm", "tm"])]
    ToggleCustomedMirrors,
    /// Print integration for bash, zsh, fish or powershell
    Init { shell: Option<String> },
    /// Print environment changes for this directory
    Env {
        shell: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Generate completions for a shell
    Completion { shell: clap_complete::Shell },
    /// Emit a custom plugin manifest (github, json, pixi, html, static)
    Template {
        #[arg(default_value = "github")]
        kind: String,
        #[arg(short, long)]
        dir: Option<PathBuf>,
    },
    /// List built-in and user plugins. -u invalidates the local version cache
    Plugins {
        #[arg(short, long)]
        update_all: bool,
        #[arg(long)]
        json: bool,
    },
    /// Find packages available for the chosen system
    #[command(visible_alias = "s")]
    Search {
        sdk: Option<String>,
        #[arg(
            short = 'c',
            long = "search-by-conda",
            visible_short_alias = 'p',
            visible_alias = "pixi",
            alias = "conda"
        )]
        pixi: bool,
        #[arg(short = 'n', long)]
        no_cache: bool,
        #[arg(long, value_name = "M,N")]
        range: Option<String>,
        #[arg(long)]
        json: bool,
        /// Inspect another host, e.g. linux-arm64, macos-x64 or windows-x64
        #[arg(long)]
        target: Option<String>,
    },
    /// Show installed versions. -c shows only the effective selection
    #[command(visible_alias = "l")]
    Local {
        sdk: Option<String>,
        #[arg(short, long)]
        current: bool,
        #[arg(long)]
        json: bool,
    },
    /// Install or select TOOL@VERSION, or restore a file
    #[command(visible_aliases=["u","h","install"])]
    Use {
        #[arg(required_unless_present_any = ["file", "enable_locked_version"])]
        spec: Option<String>,
        #[arg(short, long, conflicts_with = "spec")]
        file: Option<PathBuf>,
        /// Enter a session with the installed versions from the current project lock
        #[arg(short = 'E', long, conflicts_with_all=["file", "spec", "session", "lock", "pixi", "manual_conda"])]
        enable_locked_version: bool,
        #[arg(short, long = "session-only", visible_alias = "session")]
        session: bool,
        /// Merge the selection into the nearest .lsm.lock
        #[arg(short, long = "lock-version", visible_alias = "lock")]
        lock: bool,
        /// Install via Conda and report the prefix without managing its environment
        #[arg(short = 'c', long = "install-by-conda", conflicts_with = "pixi")]
        manual_conda: bool,
        /// Use conda-forge with automatic PATH integration
        #[arg(short, long, alias = "conda")]
        pixi: bool,
        #[arg(short = 'n', long)]
        no_cache: bool,
        /// Refuse packages without a published SHA-256 or SHA-512 checksum
        #[arg(long)]
        require_checksum: bool,
    },
    /// Run a vendor setup step for the selected miniconda, git-win or moonbit
    Setup { sdk: String },
    /// Run a program with the effective environment, without initializing a shell
    Exec {
        #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<OsString>,
    },
    /// Save installed versions with the active selection last
    #[command(visible_alias = "fz")]
    Freeze {
        file: Option<PathBuf>,
        #[arg(long)]
        force: bool,
    },
    /// Save installed tools and the active versions as portable JSON
    Export {
        #[arg(default_value = "lsm-export.json")]
        file: PathBuf,
        /// Replace an existing export
        #[arg(long)]
        force: bool,
    },
    /// Install missing versions and restore the exported user defaults
    Import {
        #[arg(default_value = "lsm-export.json")]
        file: PathBuf,
        /// Check the manifest and show the plan without downloading
        #[arg(long)]
        dry_run: bool,
        /// Refuse unverified packages
        #[arg(long)]
        require_checksum: bool,
    },
    /// Remove an owned TOOL@VERSION or TOOL@all
    #[command(visible_aliases=["uni","r","remove"])]
    Uninstall { spec: String },
    /// Show the nearest project lock or explicitly install missing entries
    Cdhook {
        #[arg(long)]
        install: bool,
    },
    /// Toggle nested session support
    #[command(name = "nested-sessions", visible_aliases = ["ns", "nested"])]
    Nested,
    /// Show whether this shell is a temporary session
    #[command(visible_aliases = ["ism", "session-mode"])]
    IsSessionMode,
    /// Show session status
    #[command(visible_alias = "se")]
    Session,
    /// Inspect asdf, vfox or system tools and generate a restore file
    Migrate {
        map: Option<PathBuf>,
        #[arg(long)]
        asdf: bool,
        #[arg(long)]
        vfox: bool,
        #[arg(long)]
        system: bool,
    },
    /// Check local installation, environment and PATH
    Doctor {
        #[arg(long)]
        json: bool,
        #[arg(long)]
        quiet: bool,
        #[arg(long)]
        strict: bool,
        #[arg(long)]
        no_emoji: bool,
        #[arg(long)]
        shell: Option<String>,
    },
    /// Serve MCP over stdio. Mutation tools require --allow-write
    Mcp {
        #[arg(long)]
        allow_write: bool,
    },
}

fn target(arg: Option<String>) -> Result<Target> {
    let Some(s) = arg else {
        return Ok(Target::host());
    };
    let (os, cpu) = s.split_once('-').context("expected OS-ARCH")?;
    let os = match os {
        "linux" => "linux",
        "macos" | "darwin" => "macos",
        "windows" => "windows",
        _ => bail!("invalid platform"),
    };
    let arm = match cpu {
        "arm64" | "aarch64" => true,
        "x86_64" | "amd64" | "x64" => false,
        _ => bail!("invalid architecture"),
    };
    Ok(Target { os, arm })
}

fn selection<'a, T>(rows: &'a [T], range: Option<&str>) -> Result<&'a [T]> {
    let Some(s) = range else {
        return Ok(rows);
    };
    let (a, b) = s.split_once(',').unwrap_or((s, ""));
    let start = if a.is_empty() { 0 } else { a.parse::<usize>()? };
    let end = if b.is_empty() {
        rows.len()
    } else {
        b.parse::<usize>()?.saturating_add(1).min(rows.len())
    };
    Ok(rows.get(start..end).unwrap_or_default())
}
fn json(value: &impl serde::Serialize) -> Result<()> {
    serde_json::to_writer_pretty(io::stdout().lock(), value)?;
    println!();
    Ok(())
}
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

fn run(action: Action) -> Result<i32> {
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
            sdk: None,
            current: false,
            json: false,
        } if tui::interactive() => {
            return tui::show(&store).map(|()| 0);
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
        Action::SetProxy { url } => network::change(&store, network::Setting::Proxy(url))?,
        Action::SetReverseProxy { url } => network::change(&store, network::Setting::Reverse(url))?,
        Action::SetDownloadThreads { count } => {
            network::change(&store, network::Setting::Threads(count))?
        }
        Action::ToggleCustomedMirrors => network::change(&store, network::Setting::Toggle)?,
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
            if let Some(id) = sdk.as_deref()
                && !current
                && !machine
                && tui::interactive()
            {
                return tui::query(&store, id, None).map(|()| 0);
            }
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
                        store.get(id, version)?.is_some(),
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
                },
            )?;
            for (id, v) in &changed {
                println!("selected {id}@{v}");
                if manual_conda {
                    println!(
                        "Conda 安装位置 {}，请手动配置环境",
                        store.dir(id, v)?.join("payload").display()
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
                let exists = store.get(&k, &v)?.is_some();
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
fn start() -> Result<i32> {
    if let Some(command) = Cli::parse().command {
        return run(command);
    }
    if !tui::interactive() {
        return run(Action::Plugins {
            update_all: false,
            json: false,
        });
    }
    let store = Store::open()?;
    let (spec, scope) = match tui::select(&store)? {
        None => return Ok(0),
        Some(tui::Choice::Remove(spec)) => return run(Action::Uninstall { spec }),
        Some(tui::Choice::Clear { id, version }) => {
            store.clear_cache(&id, version.as_deref())?;
            println!(
                "已清理 {} 的下载缓存",
                version.map_or_else(|| id.clone(), |v| format!("{id}@{v}"))
            );
            return Ok(0);
        }
        Some(tui::Choice::Use { spec, scope }) => (spec, scope),
    };
    eprintln!("正在安装或切换 {spec}");
    run(Action::Use {
        spec: Some(spec),
        file: None,
        enable_locked_version: false,
        session: scope == tui::Scope::Session,
        lock: scope == tui::Scope::Project,
        manual_conda: false,
        pixi: false,
        no_cache: false,
        require_checksum: false,
    })
}
fn main() -> ExitCode {
    match start() {
        Ok(code) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
        Err(e) if e.is::<progress::Cancelled>() => {
            eprintln!("lsm: 已取消下载");
            ExitCode::from(130)
        }
        Err(e) => {
            eprintln!("lsm: {e:#}");
            ExitCode::FAILURE
        }
    }
}
