use super::Browser;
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
fn clip(text: &str, width: usize) -> String {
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

fn help(versions: bool, search: bool, width: usize, height: usize) -> Vec<&'static str> {
    if width < 48 {
        return vec![match (versions, search) {
            (_, true) => "Enter 列表  Esc 退出",
            (false, _) => "→ 版本  Tab 搜索  Esc 退出",
            (true, _) => "i 安装  b 返回  Tab 搜索",
        }];
    }
    if height < 9 {
        return vec![match (versions, search) {
            (_, true) => "Enter / Tab 列表    ↑ ↓ 移动    Esc 退出",
            (false, _) => "→ / Space 版本    Tab 搜索    Esc 退出",
            (true, _) => "i 用户默认  l 项目  s 会话  b 返回  Tab 搜索  Esc 退出",
        }];
    }
    let mut lines = vec![if search {
        "Enter / Tab  聚焦列表     ↑ ↓  移动     Esc / Ctrl+C  退出"
    } else {
        "Enter / Tab  聚焦搜索     ↑ ↓ / k j  移动     g G  首末行     PgUp PgDn  翻页"
    }];
    lines.push(match (versions, search) {
        (false, true) => "输入插件名过滤，切换到列表后按 → 或 Space 查看版本",
        (false, false) => "→ / Space  查看版本     Esc / Ctrl+C  退出",
        (true, true) => "输入版本号过滤，切换到列表后按 i 安装，按 b 返回",
        (true, false) => "i  安装为用户默认     l  项目锁定     s  临时会话",
    });
    if versions && !search {
        lines.push("b / ←  返回插件     r  刷新版本     Esc / Ctrl+C  退出");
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
        queue!(out, Print(visible), Print(" ".repeat(pad)), ResetColor)
    };

    let versions = browser.versions.is_some();
    let (label, detail) = if versions {
        (
            browser
                .plugins
                .selected()
                .map(|row| row.value.clone())
                .unwrap_or_else(|| "version".into()),
            "installer",
        )
    } else {
        ("sdkname".to_owned(), "homepage")
    };
    let table = browser.versions.as_mut().unwrap_or(&mut browser.plugins);
    let focus = if table.search_focus {
        "搜索"
    } else {
        "列表"
    };
    let mut help = help(versions, table.search_focus, width, height);
    // Never install a version whose distinguishing suffix is off-screen.
    let readable = table
        .selected()
        .is_none_or(|row| row.value.width() + 2 <= width);
    if !readable {
        help[0] = "请加宽终端查看完整名称";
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
            &heading,
            if table.search_focus {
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
                "  在列表按 r 重试，按 b 返回",
                Color::Yellow,
                false,
            )?;
        }
    } else if total == 0 {
        line(first, "  没有匹配项，请修改搜索内容", Color::Yellow, false)?;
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
            "────── 快捷键 ──────",
            Color::Yellow,
            false,
        )?;
        for (i, text) in help.iter().enumerate() {
            line(height - footer + 1 + i, text, Color::AnsiValue(214), false)?;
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
        assert!(help(true, false, 79, 8)[0].contains("i 用户默认"));
    }
    #[test]
    fn clips_by_cell_and_removes_terminal_controls() {
        assert_eq!(clip("a中文", 4), "a中");
        assert_eq!(clip("\x1b]0;a\x07\t\r\n\u{202e}b", 50), "]0;ab");
        assert_eq!(columns("汉字", "ok", 6), "汉字  ok");
    }
}
