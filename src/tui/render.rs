use super::{Browser, Page, View};
use crossterm::{
    cursor::{Hide, MoveTo, Show},
    execute, queue,
    style::{Color, Print, ResetColor, SetBackgroundColor, SetForegroundColor},
    terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
};
use std::io::{self, Write};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// Restore the regular screen and input processing even on early return or unwinding.
pub(super) struct Terminal;

impl Terminal {
    pub(super) fn enter() -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        let guard = Self;
        execute!(io::stdout(), EnterAlternateScreen, Hide)?;
        #[cfg(unix)]
        execute!(io::stdout(), crossterm::event::EnableBracketedPaste)?;
        Ok(guard)
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        #[cfg(unix)]
        let _ = execute!(io::stdout(), crossterm::event::DisableBracketedPaste);
        let _ = execute!(io::stdout(), ResetColor, Show, LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
    }
}

// Width is measured in terminal cells, not UTF-8 bytes. Strip terminal control
// characters and bidirectional overrides from remote errors and custom plugins.
pub(crate) fn clip(text: &str, width: usize) -> String {
    let mut left = width;
    text.chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .take_while(|c| {
            let size = c.width().unwrap_or(0);
            if size > left {
                return false;
            }
            left -= size;
            true
        })
        .collect()
}

fn columns(first: &str, second: &str, split: usize) -> String {
    let value = clip(first, split - 1);
    format!("{}{}{}", value, " ".repeat(split - value.width()), second)
}

// Keep action names in a fixed terminal column even when a key contains arrows.
fn help(page: Page, view: View, search: bool, width: usize, height: usize) -> Vec<String> {
    let mut keys = Vec::new();
    if search {
        keys.extend([("enter", "搜索并聚焦列表"), ("tab", "切换到列表")]);
    } else {
        match (page, view) {
            (Page::Tools, View::Manage) => keys.extend([
                ("s", "查询可用版本"),
                ("l", "查看本地版本"),
                ("w", "已安装 / 全部工具"),
                ("o", "打开官网"),
                ("c", "清除工具缓存"),
                ("r", "卸载全部版本"),
            ]),
            (Page::Tools, View::Query) => keys.push(("o", "打开官网")),
            (Page::Tools, View::Installed) => {
                keys.extend([("l", "查看本地版本"), ("o", "打开官网")])
            }
            (Page::Local, View::Installed | View::Query) => {
                keys.extend([("i", "切换用户默认版本"), ("l", "锁定到当前项目")]);
                if view == View::Installed {
                    keys.push(("b / ←", "返回插件列表"));
                }
            }
            (Page::Remote, View::Manage) => keys.extend([
                ("i", "安装为用户默认"),
                ("b / ←", "返回插件列表"),
                ("l", "锁定到当前项目"),
                ("s", "仅在临时会话使用"),
                ("R / F5", "刷新版本"),
            ]),
            (Page::Local, View::Manage) => keys.extend([
                ("u", "切换用户默认版本"),
                ("b / ←", "返回插件列表"),
                ("l", "锁定到当前项目"),
                ("s", "仅在临时会话使用"),
                ("c", "清除此版本缓存"),
                ("r", "卸载此版本"),
            ]),
            _ => (),
        }
        keys.extend([
            ("enter / tab", "切换到搜索框"),
            ("↑ / k", "向上移动"),
            ("↓ / j", "向下移动"),
            ("g / G", "首行 / 末行"),
            ("pgup / pgdn", "向上 / 向下翻页"),
            ("ctrl+u / d", "上移 / 下移半页"),
        ]);
    }
    keys.extend([("esc", "退出"), ("ctrl+c", "退出")]);
    let docs = "See docs: https://github.com/fidelee/language-sum-manager#readme";
    let budget = height.saturating_sub(9).max(1);
    let show_docs = budget > keys.len() && docs.len() <= width;
    if height < 12 || width < 34 {
        let (first, action) = keys[0];
        return vec![match first {
            "i" if page == Page::Local => "i 切换  l 锁定  esc 退出".into(),
            "i" => "i 安装  b 返回  esc 退出".into(),
            "s" => "s 版本  l 本地  esc 退出".into(),
            "u" => "u 切换  b 返回  esc 退出".into(),
            _ => format!("{first} {action}  esc 退出"),
        }];
    }
    let mut lines: Vec<_> = keys
        .into_iter()
        .take(budget)
        .map(|(key, action)| format!("➜ {}", columns(key, action, 14)))
        .collect();
    if show_docs {
        lines.push(docs.to_owned());
    }
    lines
}

pub(super) fn draw(browser: &mut Browser, loading: bool) -> io::Result<(usize, bool)> {
    let (w, h) = terminal::size().unwrap_or((80, 24));
    let width = usize::from(w.saturating_sub(1));
    let height = usize::from(h);
    let mut out = io::stdout().lock();
    let colors = std::env::var_os("NO_COLOR").is_none();
    queue!(out, Clear(ClearType::All))?;
    let mut line = |y: usize, text: &str, color: Color, selected: bool| -> io::Result<()> {
        if y >= height {
            return Ok(());
        }
        queue!(out, MoveTo(0, y as u16))?;
        if colors {
            if selected {
                queue!(out, SetBackgroundColor(Color::AnsiValue(57)))?;
            }
            queue!(out, SetForegroundColor(color))?;
        }
        let visible = clip(text, width);
        let pad = if selected {
            width.saturating_sub(visible.width())
        } else {
            0
        };
        queue!(out, Print(visible), Print(" ".repeat(pad)))?;
        if colors {
            queue!(out, ResetColor)?;
        }
        Ok(())
    };

    let versions = browser.versions.is_some();
    let (label, detail) = if versions {
        (
            browser
                .plugins
                .selected()
                .map(|row| row.value.clone())
                .unwrap_or_else(|| "version".into()),
            if browser.page == Page::Local {
                "installed versions"
            } else {
                "installer"
            },
        )
    } else {
        (
            (if browser.installed_only {
                "installed sdk"
            } else {
                "sdkname"
            })
            .to_owned(),
            "homepage",
        )
    };
    let table = browser.versions.as_mut().unwrap_or(&mut browser.plugins);
    let focus = if table.search_focus {
        "搜索"
    } else {
        "列表"
    };
    let mut help = help(
        browser.page,
        browser.view,
        table.search_focus,
        width,
        height,
    );
    // Never install a version whose distinguishing suffix is off-screen.
    let mut readable = table
        .selected()
        .is_none_or(|row| row.value.width() + 2 <= width);
    if !readable {
        help[0] = "请加宽终端查看完整名称".into();
    }
    let confirm = browser
        .confirm
        .as_ref()
        .map(|spec| format!("确认卸载 {spec}  [y] 确认  其他键取消"));
    if let Some(prompt) = &confirm {
        readable = readable && prompt.width() <= width && height >= 5;
        help = vec![if readable {
            "➜ y             确认卸载".to_owned()
        } else {
            "窗口太窄，已禁用卸载".to_owned()
        }];
    }
    let footer = if height >= 9 {
        help.len() + 1
    } else {
        usize::from(height >= 5)
    };
    let first = if height >= 9 {
        4
    } else if height >= 5 {
        2
    } else {
        usize::from(height >= 2)
    };
    let page = height.saturating_sub(first + footer).max(1);
    table.scroll(page);
    let split = table
        .matches
        .iter()
        .skip(table.offset)
        .take(page)
        .map(|&index| table.rows[index].value.width() + 2)
        .max()
        .unwrap_or_default()
        .max((width / 3).clamp(11, 24));
    let total = table.matches.len();
    let position = if total == 0 { 0 } else { table.pos + 1 };
    let query = if table.query.is_empty() {
        if versions {
            "输入版本号…"
        } else {
            "输入插件名…"
        }
    } else {
        &table.query
    };
    let marker = if table.search_focus { ">" } else { " " };
    let heading = format!("{marker} {focus}  {position}/{total}   {query}");
    if first >= 1 {
        line(
            0,
            confirm.as_deref().unwrap_or(&heading),
            if confirm.is_some() {
                Color::Red
            } else if table.search_focus {
                Color::Cyan
            } else {
                Color::Grey
            },
            false,
        )?;
    }
    if first >= 2 {
        line(
            if first == 2 { 1 } else { 2 },
            &format!("  {}", columns(&label, detail, split)),
            Color::Cyan,
            false,
        )?;
    }
    if first == 4 {
        if versions && browser.incomplete_status {
            line(
                1,
                "  部分本地状态无法读取，请检查项目锁或运行 lsm doctor",
                Color::Yellow,
                false,
            )?;
        }
        line(3, &"─".repeat(width), Color::DarkGrey, false)?;
    }
    if loading {
        line(
            first,
            &format!("  正在查询 {label} 的可用版本…"),
            Color::Yellow,
            false,
        )?;
    } else if let Some(error) = &browser.error {
        line(first, &format!("  {error}"), Color::Red, false)?;
        if page > 1 {
            line(
                first + 1,
                "  在列表按 R 重试，按 b 返回",
                Color::Yellow,
                false,
            )?;
        }
    } else if total == 0 {
        let empty =
            if browser.page == Page::Tools && browser.installed_only && table.rows.is_empty() {
                "  暂无已安装工具，按 Esc 退出"
            } else if browser.page == Page::Local && table.rows.is_empty() {
                "  暂无本地版本，按 Esc 退出"
            } else {
                "  没有匹配项，请修改搜索内容"
            };
        line(first, empty, Color::Yellow, false)?;
    } else {
        for (i, &index) in table
            .matches
            .iter()
            .skip(table.offset)
            .take(page)
            .enumerate()
        {
            let row = &table.rows[index];
            let selected = i + table.offset == table.pos;
            let prefix = if selected { "> " } else { "  " };
            let color = if row.installed {
                Color::Green
            } else if selected {
                Color::White
            } else {
                Color::Grey
            };
            let cells = columns(&row.value, &row.detail, split);
            line(first + i, &format!("{prefix}{cells}"), color, selected)?;
        }
    }
    if footer > 1 {
        line(
            height - footer,
            "-----------key map-----------",
            Color::Yellow,
            false,
        )?;
        for (i, text) in help.iter().enumerate() {
            line(height - footer + 1 + i, text, Color::AnsiValue(208), false)?;
        }
    } else if footer == 1 {
        line(height - 1, help.last().unwrap(), Color::Yellow, false)?;
    }
    out.flush()?;
    Ok((page, readable))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compact_guide_includes_install_key() {
        assert!(help(Page::Remote, View::Manage, false, 79, 8)[0].contains("i 安装"));
        for rows in 12..=30 {
            let lines = help(Page::Remote, View::Manage, false, 79, rows);
            assert!(lines.len() <= rows - 9);
            assert!(lines[0].starts_with("➜ i "));
            assert!(lines.iter().any(|s| s.contains("返回插件")));
        }
        let lines = help(Page::Remote, View::Manage, false, 79, 28);
        assert!(lines[0].starts_with("➜ i             安装"));
        assert!(lines.last().unwrap().contains("github.com/fidelee/"));
    }
    #[test]
    fn clips_by_cell_and_removes_terminal_controls() {
        assert_eq!(clip("a中文", 4), "a中");
        assert_eq!(clip("\x1b]0;a\x07\t\r\n\u{202e}b", 50), "]0;ab");
        assert_eq!(columns("汉字", "ok", 6), "汉字  ok");
    }
}
