//! The public command grammar and input parsing shared by all entry points.
use super::guide;
use crate::plugins::registry::Target;
use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use std::{ffi::OsString, path::PathBuf};

#[derive(Parser)]
#[command(
    name = "lsm",
    version,
    override_help = guide::overview(),
    about = "Language Sum Manager · manage developer tools and SDK versions",
    after_help = "Run lsm without arguments to browse plugins and versions interactively."
)]
pub(super) struct Cli {
    #[command(subcommand)]
    pub(super) command: Option<Action>,
}

#[derive(Subcommand)]
pub(super) enum Action {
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
    /// Browse local versions (i: user default, l: project lock). -c shows the effective selection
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
        // 仅由菜单传入，命令行 use 仍允许安装缺失版本。
        #[arg(skip)]
        installed_only: bool,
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

pub(crate) fn target(arg: Option<String>) -> Result<Target> {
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

pub(crate) fn selection<'a, T>(rows: &'a [T], range: Option<&str>) -> Result<&'a [T]> {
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
