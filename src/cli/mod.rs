//! Command-line entry point and terminal menu handoff.
pub(crate) mod args;
mod dispatch;
mod guide;
mod mcp;

use crate::{
    storage::state::Store,
    tui::{self, progress},
};
use anyhow::Result;
use args::{Action, Cli};
use clap::Parser;
use dispatch::run;
use std::{io, process::ExitCode};

pub(crate) fn json(value: &impl serde::Serialize) -> Result<()> {
    serde_json::to_writer_pretty(io::stdout().lock(), value)?;
    println!();
    Ok(())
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
    let (spec, scope, installed_only) = match tui::select(&store)? {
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
        Some(tui::Choice::Use {
            spec,
            scope,
            installed_only,
        }) => (spec, scope, installed_only),
    };
    eprintln!("正在安装或切换 {spec}");
    run(Action::Use {
        installed_only,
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
pub(crate) fn entry() -> ExitCode {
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
