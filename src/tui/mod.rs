//! Keyboard-driven selector. Installation happens only after the terminal is restored.
pub(crate) mod progress;
mod render;
pub(crate) use render::clip;

use crate::{
    plugins::registry::{self, Release, Target, Tool},
    storage::state::Store,
};
use anyhow::{Context, Result, ensure};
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

pub enum Choice {
    Use {
        spec: String,
        scope: Scope,
        installed_only: bool,
    },
    Remove(String),
    Clear {
        id: String,
        version: Option<String>,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Tools,
    Remote,
    Local,
}

pub fn interactive() -> bool {
    use std::io::{self, IsTerminal};
    io::stdin().is_terminal()
        && io::stdout().is_terminal()
        && std::env::var("TERM").as_deref() != Ok("dumb")
        && std::env::var_os("LSM_NONINTERACTIVE").is_none()
}

struct Row {
    value: String,
    detail: String,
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
            installed: false,
        }
    }
}

pub(super) fn installer(tool: &Tool, release: &Release, target: Target) -> &'static str {
    if tool.is_conda(target) {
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
            let mut detail = installer(tool, &release, Target::host()).to_owned();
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
    applied: String,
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
            applied: String::new(),
            search_focus: true,
            pos: 0,
            offset: 0,
        }
    }

    fn filter(&mut self) {
        self.matches = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row.value.starts_with(&self.applied))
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
                if key == Key::Enter && self.search_focus {
                    self.applied.clone_from(&self.query);
                    self.filter();
                }
                self.search_focus = !self.search_focus;
                return true;
            }
            Key::Backspace if self.search_focus => {
                self.query.pop();
                return true;
            }
            Key::Char(c) if self.search_focus => {
                self.type_text(&c.to_string());
                return true;
            }
            Key::Down | Key::Char('j') => self.pos = (self.pos + 1).min(last),
            Key::Up | Key::Char('k') => self.pos = self.pos.saturating_sub(1),
            Key::PageDown | Key::Char('f' | ' ') => self.pos = (self.pos + height).min(last),
            Key::Char('d') => self.pos = (self.pos + (height / 2).max(1)).min(last),
            Key::Char('u') => self.pos = self.pos.saturating_sub((height / 2).max(1)),
            Key::PageUp => self.pos = self.pos.saturating_sub(height),
            Key::Home | Key::Char('g') => self.pos = 0,
            Key::End | Key::Char('G') => self.pos = last,
            _ => return self.search_focus,
        }
        self.search_focus = false;
        true
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Manage,
    Query,
    Installed,
}

struct Browser {
    page: Page,
    view: View,
    installed_only: bool,
    confirm: Option<String>,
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

    fn new(plugins: Table, view: View) -> Self {
        Self {
            plugins,
            view,
            page: Page::Tools,
            installed_only: view == View::Installed,
            confirm: None,
            versions: None,
            error: None,
            incomplete_status: false,
            previous_version: None,
            pending: HashMap::new(),
        }
    }

    fn open(&mut self, tool: &Tool, refresh: bool) -> Result<()> {
        self.page = Page::Remote;
        self.error = None;
        self.incomplete_status = false;
        self.previous_version = None;
        let mut table = Table::new(Vec::new());
        if refresh && let Some(old) = self.versions.take() {
            self.previous_version = old.selected().map(|row| row.value.clone());
            table.query = old.query;
            table.applied = old.applied;
            table.search_focus = false;
        }
        self.versions = Some(table);
        if self.pending.contains_key(&tool.id) {
            return Ok(());
        }
        self.pending
            .retain(|_, rx| matches!(rx.try_recv(), Err(TryRecvError::Empty)));
        if self.pending.len() >= 4 {
            self.error = Some("还有版本查询正在进行，稍后按 R 重试".into());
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
        if self.page != Page::Remote || self.view != View::Manage {
            return false;
        }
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

fn local_table(store: &Store, id: &str, view: View) -> Result<Table> {
    let active = store.effective()?;
    let mut table = Table::new(
        store
            .all(Some(id))?
            .into_iter()
            .map(|m| {
                let detail = if active.get(id) == Some(&m.version) {
                    "<current>"
                } else {
                    "已安装"
                };
                Row {
                    value: m.version,
                    detail: detail.into(),
                    installed: true,
                }
            })
            .collect(),
    );
    table.search_focus = view == View::Manage;
    Ok(table)
}

fn open_homepage(url: &str) -> Result<()> {
    let url = reqwest::Url::parse(url)?;
    ensure!(
        matches!(url.scheme(), "https" | "http")
            && url.username().is_empty()
            && url.password().is_none()
            && url.host_str().is_some(),
        "invalid homepage"
    );
    let mut cmd = if cfg!(windows) {
        let mut c = std::process::Command::new("rundll32.exe");
        c.arg("url.dll,FileProtocolHandler");
        c
    } else {
        std::process::Command::new(if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        })
    };
    let status = cmd
        .arg(url.as_str())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()?;
    ensure!(status.success(), "could not open homepage");
    Ok(())
}

pub fn show(store: &Store) -> Result<()> {
    let catalog = registry::catalog(store)?;
    let browser = Browser::new(
        Table::new(catalog.values().map(Row::plugin).collect()),
        View::Query,
    );
    browse(store, browser, &catalog)?;
    Ok(())
}

/// Use installed records as the source of truth, including unregistered Conda
/// packages and tools whose custom definitions have since been removed.
pub fn installed(store: &Store, id: Option<&str>) -> Result<Option<Choice>> {
    if let Some(id) = id {
        return query(store, id, None);
    }
    let catalog = registry::catalog(store)?;
    let mut entries = store.all(None)?;
    entries.dedup_by(|a, b| a.id == b.id);
    let rows = entries
        .into_iter()
        .map(|entry| Row {
            detail: catalog
                .get(&entry.id)
                .map_or_else(String::new, |tool| tool.homepage.clone()),
            value: entry.id,
            installed: true,
        })
        .collect();
    browse(
        store,
        Browser::new(Table::new(rows), View::Installed),
        &catalog,
    )
}

pub fn query(
    store: &Store,
    id: &str,
    versions: Option<(&Tool, &[Release], Target)>,
) -> Result<Option<Choice>> {
    let mut browser = Browser::new(
        Table::new(vec![Row {
            value: id.to_owned(),
            detail: String::new(),
            installed: false,
        }]),
        View::Query,
    );
    browser.versions = Some(if let Some((tool, rows, target)) = versions {
        browser.page = Page::Remote;
        Table::new(
            rows.iter()
                .map(|r| Row {
                    value: r.version.clone(),
                    detail: installer(tool, r, target).into(),
                    installed: false,
                })
                .collect(),
        )
    } else {
        browser.page = Page::Local;
        local_table(store, id, browser.view)?
    });
    browse(store, browser, &Default::default())
}

pub fn select(store: &Store) -> Result<Option<Choice>> {
    let mut catalog = registry::catalog(store)?;
    // Include tools installed directly by Conda even without a registered plugin.
    let mut ids = HashSet::new();
    for m in store.all(None).unwrap_or_default() {
        if !catalog.contains_key(&m.id) && m.pixi {
            catalog.insert(m.id.clone(), registry::lookup(store, &m.id, true)?);
        }
        ids.insert(m.id);
    }
    let plugins = Table::new(
        catalog
            .values()
            .map(|tool| {
                let mut row = Row::plugin(tool);
                row.installed = ids.contains(&tool.id);
                row
            })
            .collect(),
    );
    browse(store, Browser::new(plugins, View::Manage), &catalog)
}

fn browse(
    store: &Store,
    mut browser: Browser,
    catalog: &registry::Catalog,
) -> Result<Option<Choice>> {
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
                if browser.confirm.take().is_none() {
                    browser.table().type_text(&text);
                }
                continue;
            }
            _ => continue,
        };
        if key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, Key::Char('c' | 'C'))
        {
            return Ok(None);
        }
        if let Some(spec) = browser.confirm.take() {
            if readable
                && key.kind == KeyEventKind::Press
                && key.code == Key::Char('y')
                && key.modifiers.is_empty()
            {
                return Ok(Some(Choice::Remove(spec)));
            }
            continue;
        }
        if key.code == Key::Esc {
            return Ok(None);
        }
        if key.modifiers.contains(KeyModifiers::ALT) {
            continue;
        }
        let focused = !browser.table().search_focus;
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            if focused && matches!(key.code, Key::Char('u' | 'd')) {
                browser.table().navigate(key.code, height);
            }
            continue;
        }
        let local = browser.page == Page::Local;
        let in_tools = browser.page == Page::Tools;
        let manage = browser.view == View::Manage;
        let local_use = local && manage && focused && key.code == Key::Char('u');
        if focused
            && key.code == Key::Char('b')
            && (browser.view == View::Query || in_tools && !browser.installed_only)
        {
            browser.table().navigate(Key::PageUp, height);
            continue;
        }
        if !local_use && browser.table().navigate(key.code, height) {
            continue;
        }
        if !focused || key.kind != KeyEventKind::Press {
            continue;
        }
        if in_tools
            && manage
            && (key.code == Key::Char('w')
                || browser.installed_only && matches!(key.code, Key::Char('b') | Key::Left))
        {
            browser.installed_only = !browser.installed_only;
            let mut rows = Vec::new();
            let installed: HashSet<_> = store.all(None)?.into_iter().map(|m| m.id).collect();
            for tool in catalog.values() {
                let mut row = Row::plugin(tool);
                row.installed = installed.contains(&tool.id);
                if !browser.installed_only || row.installed {
                    rows.push(row);
                }
            }
            browser.plugins = Table::new(rows);
            browser.plugins.search_focus = false;
            continue;
        }
        let Some(plugin) = browser.plugins.selected() else {
            continue;
        };
        if !in_tools
            && browser.view != View::Query
            && matches!(key.code, Key::Left | Key::Char('b'))
        {
            browser.versions = None;
            browser.page = Page::Tools;
            browser.error = None;
            continue;
        }
        if in_tools && browser.view != View::Query && key.code == Key::Char('l') && readable {
            browser.versions = Some(local_table(store, &plugin.value, browser.view)?);
            browser.page = Page::Local;
            browser.incomplete_status = false;
            browser.error = None;
            continue;
        }
        if in_tools && key.code == Key::Char('o') && readable {
            if let Some(tool) = catalog
                .get(&plugin.value)
                .filter(|t| !t.homepage.is_empty())
            {
                open_homepage(&tool.homepage)?;
            }
            continue;
        }
        let selected = browser.versions.as_ref().and_then(Table::selected);
        if readable && let Some(row) = selected {
            let scope = match (browser.page, key.code) {
                (Page::Local, Key::Char('i')) if !manage => Some(Scope::Global),
                (Page::Local, Key::Char('u')) | (Page::Remote, Key::Char('i')) if manage => {
                    Some(Scope::Global)
                }
                (Page::Local, Key::Char('l')) => Some(Scope::Project),
                (Page::Remote, Key::Char('l')) if manage => Some(Scope::Project),
                (_, Key::Char('s')) if manage => Some(Scope::Session),
                _ => None,
            };
            if let Some(scope) = scope {
                return Ok(Some(Choice::Use {
                    spec: format!("{}@{}", plugin.value, row.value),
                    scope,
                    installed_only: local,
                }));
            }
        }
        if !manage {
            continue;
        }
        let tool = catalog.get(&plugin.value).context("unknown plugin")?;
        match (browser.page, key.code) {
            (Page::Tools, Key::Char('s')) if readable => browser.open(tool, false)?,
            (Page::Remote, Key::Char('R') | Key::F(5)) if !loading => browser.open(tool, true)?,
            (Page::Tools | Page::Local, Key::Char(c @ ('r' | 'c'))) if readable => {
                if local && selected.is_none() {
                    continue;
                }
                if c == 'c' {
                    return Ok(Some(Choice::Clear {
                        id: tool.id.clone(),
                        version: selected.map(|r| r.value.clone()),
                    }));
                }
                browser.confirm = Some(format!(
                    "{}@{}",
                    tool.id,
                    selected.map_or("all", |r| r.value.as_str())
                ));
            }
            _ => (),
        }
    }
}
