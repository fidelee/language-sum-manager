//! Keyboard-driven selector. Installation happens only after the terminal is restored.
mod render;

use crate::{
    registry::{self, Release, Target, Tool},
    state::Store,
};
use anyhow::{Context, Result};
use crossterm::event::{self, Event, KeyCode as Key, KeyEventKind, KeyModifiers};
use std::{
    collections::{HashMap, HashSet},
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::Duration,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scope {
    Global,
    Project,
    Session,
}

pub struct Choice {
    pub spec: String,
    pub scope: Scope,
}

struct Row {
    value: String,
    detail: String,
    search: String,
    installed: bool,
}

impl Row {
    fn plugin(tool: &Tool) -> Self {
        Self {
            value: tool.id.clone(),
            detail: if tool.homepage.is_empty() {
                tool.name.clone()
            } else {
                tool.homepage.clone()
            },
            search: format!("{} {} {}", tool.id, tool.name, tool.exe()).to_lowercase(),
            installed: false,
        }
    }
}

fn installer(tool: &Tool, release: &Release) -> &'static str {
    if tool.is_conda(Target::host()) {
        return "conda-forge";
    }
    if matches!(
        tool.id.as_str(),
        "cygwin" | "msys2" | "git-win" | "miniconda" | "rustup"
    ) {
        return "installer";
    }
    let file = release
        .filename
        .as_deref()
        .unwrap_or_else(|| release.url.split(['?', '#']).next().unwrap_or_default())
        .to_ascii_lowercase();
    if [
        ".zip", ".tar", ".tgz", ".txz", ".gz", ".xz", ".tar.bz2", ".tar.zst",
    ]
    .iter()
    .any(|ext| file.ends_with(ext))
    {
        "unarchiver"
    } else {
        "binary"
    }
}

struct VersionList {
    rows: Vec<Row>,
    incomplete_status: bool,
}

fn versions(tool: &Tool, fresh: bool) -> Result<VersionList> {
    let store = Store::open()?;
    let releases = tool.releases(&store, fresh, Target::host())?;
    let local = store.all(Some(&tool.id));
    let effective = store.effective();
    let incomplete_status = local.is_err() || effective.is_err();
    let installed: HashSet<_> = local
        .unwrap_or_default()
        .into_iter()
        .map(|m| m.version)
        .collect();
    let active = effective.unwrap_or_default();
    let rows = releases
        .into_iter()
        .map(|release| {
            let mut detail = installer(tool, &release).to_owned();
            let value = release.version;
            let installed = installed.contains(&value);
            if installed {
                detail.push_str(if active.get(&tool.id) == Some(&value) {
                    "  ● 当前"
                } else {
                    "  ✓ 已安装"
                });
            }
            if release.prerelease {
                detail.push_str("  预发布");
            }
            Row {
                search: value.to_lowercase(),
                value,
                detail,
                installed,
            }
        })
        .collect();
    Ok(VersionList {
        rows,
        incomplete_status,
    })
}

/// Indices always refer to the filtered view, so an empty search cannot select a stale row.
struct Table {
    rows: Vec<Row>,
    matches: Vec<usize>,
    query: String,
    search_focus: bool,
    pos: usize,
    offset: usize,
}

impl Table {
    fn new(rows: Vec<Row>) -> Self {
        Self {
            matches: (0..rows.len()).collect(),
            rows,
            query: String::new(),
            search_focus: true,
            pos: 0,
            offset: 0,
        }
    }

    fn filter(&mut self) {
        let needle = self.query.trim().to_lowercase();
        self.matches = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row.search.contains(&needle))
            .map(|(i, _)| i)
            .collect();
        self.pos = 0;
        self.offset = 0;
    }

    fn type_text(&mut self, text: &str) {
        if self.search_focus {
            let left = 128usize.saturating_sub(self.query.chars().count());
            self.query
                .extend(text.chars().filter(|c| !c.is_control()).take(left));
            self.filter();
        }
    }

    fn selected(&self) -> Option<&Row> {
        self.matches.get(self.pos).map(|&index| &self.rows[index])
    }

    fn scroll(&mut self, height: usize) {
        self.offset = self
            .offset
            .min(self.pos)
            .max((self.pos + 1).saturating_sub(height))
            .min(self.matches.len().saturating_sub(height));
    }

    /// Returns true if this key was handled without a page or installation action.
    fn navigate(&mut self, key: Key, height: usize) -> bool {
        let last = self.matches.len().saturating_sub(1);
        match key {
            Key::Enter | Key::Tab | Key::BackTab => {
                self.search_focus = !self.search_focus;
                return true;
            }
            Key::Backspace if self.search_focus => {
                self.query.pop();
                self.filter();
                return true;
            }
            Key::Char(c) if self.search_focus => {
                self.type_text(&c.to_string());
                return true;
            }
            Key::Down | Key::Char('j') => self.pos = (self.pos + 1).min(last),
            Key::Up | Key::Char('k') => self.pos = self.pos.saturating_sub(1),
            Key::PageDown => self.pos = (self.pos + height).min(last),
            Key::PageUp => self.pos = self.pos.saturating_sub(height),
            Key::Home | Key::Char('g') => self.pos = 0,
            Key::End | Key::Char('G') => self.pos = last,
            _ => return self.search_focus,
        }
        self.search_focus = false;
        true
    }
}

struct Browser {
    plugins: Table,
    versions: Option<Table>,
    error: Option<String>,
    incomplete_status: bool,
    previous_version: Option<String>,
    // Limit outstanding queries when rapidly backing out of slow upstreams.
    pending: HashMap<String, Receiver<Result<VersionList>>>,
}

impl Browser {
    fn table(&mut self) -> &mut Table {
        self.versions.as_mut().unwrap_or(&mut self.plugins)
    }

    fn open(&mut self, tool: &Tool, refresh: bool) -> Result<()> {
        self.error = None;
        self.incomplete_status = false;
        self.previous_version = None;
        let mut table = Table::new(Vec::new());
        if refresh && let Some(old) = self.versions.take() {
            self.previous_version = old.selected().map(|row| row.value.clone());
            table.query = old.query;
            table.search_focus = false;
        }
        self.versions = Some(table);
        if self.pending.contains_key(&tool.id) {
            return Ok(());
        }
        self.pending
            .retain(|_, rx| matches!(rx.try_recv(), Err(TryRecvError::Empty)));
        if self.pending.len() >= 4 {
            self.error = Some("还有版本查询正在进行，稍后按 r 重试".into());
            return Ok(());
        }
        let (tx, rx) = mpsc::sync_channel(1);
        let tool = tool.clone();
        let id = tool.id.clone();
        thread::Builder::new().spawn(move || {
            let _ = tx.send(versions(&tool, refresh));
        })?;
        self.pending.insert(id, rx);
        Ok(())
    }

    fn update(&mut self) -> bool {
        let Some(table) = self.versions.as_mut() else {
            return false;
        };
        let Some(plugin) = self.plugins.selected() else {
            return false;
        };
        let Some(rx) = self.pending.get(&plugin.value) else {
            return false;
        };
        match rx.try_recv() {
            Err(TryRecvError::Empty) => return true,
            Err(TryRecvError::Disconnected) => self.error = Some("版本查询意外中止".into()),
            Ok(Err(error)) => self.error = Some(format!("{error:#}")),
            Ok(Ok(list)) => {
                table.rows = list.rows;
                self.incomplete_status = list.incomplete_status;
                table.filter();
                if let Some(previous) = self.previous_version.take()
                    && let Some(pos) = table
                        .matches
                        .iter()
                        .position(|&i| table.rows[i].value == previous)
                {
                    table.pos = pos;
                }
            }
        }
        self.pending.remove(&plugin.value);
        false
    }
}

pub fn select(store: &Store) -> Result<Option<Choice>> {
    let catalog = registry::catalog(store)?;
    let mut browser = Browser {
        plugins: Table::new(catalog.values().map(Row::plugin).collect()),
        versions: None,
        error: None,
        incomplete_status: false,
        previous_version: None,
        pending: HashMap::new(),
    };
    let _terminal = render::Terminal::enter()?;
    loop {
        let loading = browser.update();
        let (height, readable) = render::draw(&mut browser, loading)?;
        if loading && !event::poll(Duration::from_millis(120))? {
            continue;
        }
        let key = match event::read()? {
            Event::Key(key) if key.kind != KeyEventKind::Release => key,
            Event::Paste(text) => {
                browser.table().type_text(&text);
                continue;
            }
            _ => continue,
        };
        if key.code == Key::Esc
            || (key.modifiers.contains(KeyModifiers::CONTROL)
                && matches!(key.code, Key::Char('c' | 'C')))
        {
            return Ok(None);
        }
        if key
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
            || browser.table().navigate(key.code, height)
        {
            continue;
        }
        let Some(plugin) = browser.plugins.selected() else {
            continue;
        };
        let tool = catalog.get(&plugin.value).context("unknown plugin")?;
        match (&browser.versions, key.code) {
            (None, Key::Right | Key::Char(' ')) if readable => browser.open(tool, false)?,
            (Some(_), Key::Left | Key::Char('b')) => {
                browser.versions = None;
                browser.error = None;
            }
            (Some(_), Key::Char('r')) if !loading => browser.open(tool, true)?,
            (Some(table), Key::Char(c @ ('i' | 'l' | 's')))
                if readable && key.kind == KeyEventKind::Press =>
            {
                if let Some(row) = table.selected() {
                    let scope = match c {
                        'l' => Scope::Project,
                        's' => Scope::Session,
                        _ => Scope::Global,
                    };
                    return Ok(Some(Choice {
                        spec: format!("{}@{}", tool.id, row.value),
                        scope,
                    }));
                }
            }
            _ => (),
        }
    }
}
