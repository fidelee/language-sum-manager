//! Terminal-only download display. Cancelling drops the future, including a pending read.
use crate::tui::clip;
use anyhow::Result;
use crossterm::{
    cursor::{Hide, MoveUp, Show},
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute, queue,
    style::{Color, Print, ResetColor, SetBackgroundColor, SetForegroundColor},
    terminal::{self, Clear, ClearType},
};
use std::{
    cell::Cell,
    env, fmt,
    future::Future,
    io::{self, IsTerminal, Write},
    time::Duration,
};
use unicode_width::UnicodeWidthStr;

#[derive(Debug)]
pub struct Cancelled;

impl fmt::Display for Cancelled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("已取消下载")
    }
}

impl std::error::Error for Cancelled {}

#[derive(Default)]
pub struct Transfer {
    pub bytes: Cell<u64>,
    pub total: Cell<Option<u64>>,
}

impl Transfer {
    fn amount(&self) -> String {
        let mb = self.bytes.get() as f64 / 1_000_000.0;
        match self.total.get() {
            Some(n) => format!("[{mb:.2}/{:.2} MB]", n as f64 / 1_000_000.0),
            None if self.bytes.get() == 0 => String::new(),
            None => format!("[{mb:.2} MB]"),
        }
    }

    fn bar(&self, width: usize, tick: usize, done: bool) -> (usize, usize) {
        if done {
            return (0, width);
        }
        match self.total.get().filter(|n| *n > 0) {
            Some(n) => (0, (self.bytes.get().min(n) * width as u64 / n) as usize),
            None => (tick % (width - 2), 3),
        }
    }
}

struct Display {
    color: bool,
    drew: bool,
}

impl Display {
    fn enter() -> Option<Self> {
        if !io::stdin().is_terminal()
            || !io::stdout().is_terminal()
            || !io::stderr().is_terminal()
            || env::var("TERM").as_deref() == Ok("dumb")
            || env::var_os("LSM_NONINTERACTIVE").is_some()
            || env::var_os("CI").is_some()
        {
            return None;
        }
        terminal::enable_raw_mode().ok()?;
        let guard = Self {
            color: env::var_os("NO_COLOR").is_none(),
            drew: false,
        };
        execute!(io::stderr(), Hide).ok()?;
        Some(guard)
    }

    fn draw(&mut self, label: &str, stats: &Transfer, tick: usize, done: bool) -> io::Result<()> {
        let (w, h) = terminal::size().unwrap_or((80, 24));
        let width = usize::from(w.saturating_sub(1));
        if h < 2 || width < 12 {
            return Ok(());
        }
        let mut out = io::stderr().lock();
        let amount = stats.amount();
        let amount = if amount.len() + 11 <= width {
            amount.as_str()
        } else {
            ""
        };
        let percent = match stats.total.get().filter(|n| *n > 0) {
            Some(n) if width >= 58 => format!(" {:>3}%", stats.bytes.get().min(n) * 100 / n),
            _ => String::new(),
        };
        let available = width - amount.len() - percent.len() - 4;
        let name_width = (available / 2).min(36);
        let clean = clip(label, name_width + 1);
        let name = if clean.width() > name_width {
            format!("{}…", clip(&clean, name_width - 1))
        } else {
            clean
        };
        let size = (available - name.width()).min(36);
        let (start, len) = stats.bar(size, tick, done);
        queue!(out, Print("\r"), Clear(ClearType::CurrentLine))?;
        if self.color {
            queue!(out, SetForegroundColor(Color::Cyan))?;
        }
        queue!(out, Print(format!("[{name}] ")))?;
        for (n, filled) in [(start, false), (len, true), (size - start - len, false)] {
            if self.color && filled && n > 0 {
                // A bright leading edge stays visible on both light and dark backgrounds.
                let head = [141, 177, 213, 219, 213, 177][tick % 6];
                queue!(
                    out,
                    SetBackgroundColor(Color::AnsiValue(93)),
                    Print(" ".repeat(n / 2)),
                    SetBackgroundColor(Color::AnsiValue(135)),
                    Print(" ".repeat(n - n / 2 - 1)),
                    SetBackgroundColor(Color::AnsiValue(if done { 135 } else { head })),
                    Print(" ")
                )?;
            } else if self.color {
                queue!(
                    out,
                    SetBackgroundColor(Color::AnsiValue(240)),
                    Print(" ".repeat(n))
                )?;
            } else {
                queue!(out, Print(if filled { "#" } else { "-" }.repeat(n)))?;
            }
        }
        if self.color {
            queue!(out, ResetColor, SetForegroundColor(Color::Green))?;
        }
        queue!(
            out,
            Print(" "),
            Print(amount),
            Print(percent),
            Print("\r\n"),
            Clear(ClearType::CurrentLine)
        )?;
        if self.color {
            queue!(out, SetForegroundColor(Color::AnsiValue(214)))?;
        }
        if !done {
            let mark = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"][tick % 10];
            queue!(out, Print(clip(&format!("{mark}  按 q 取消下载"), width)))?;
        }
        if self.color {
            queue!(out, ResetColor)?;
        }
        queue!(out, Print("\r"), MoveUp(1))?;
        self.drew = true;
        out.flush()
    }
}

impl Drop for Display {
    fn drop(&mut self) {
        let mut out = io::stderr().lock();
        if self.drew {
            let _ = execute!(out, Print("\r\n"), Clear(ClearType::CurrentLine));
        }
        let _ = execute!(out, Show);
        let _ = terminal::disable_raw_mode();
    }
}

pub async fn track<T>(
    label: &str,
    stats: &Transfer,
    work: impl Future<Output = Result<T>>,
) -> Result<T> {
    let Some(mut display) = Display::enter() else {
        return work.await;
    };
    let mut timer = tokio::time::interval(Duration::from_millis(80));
    timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    tokio::pin!(work);
    let mut tick = 0;
    display.draw(label, stats, tick, false)?;
    loop {
        tokio::select! {
            result = &mut work => {
                if result.is_ok() {
                    display.draw(label, stats, tick, true)?;
                }
                return result;
            }
            _ = timer.tick() => {
                for _ in 0..32 {
                    if !event::poll(Duration::ZERO)? { break; }
                    if let Event::Key(k) = event::read()? && k.kind == KeyEventKind::Press
                        && (matches!(k.code, KeyCode::Char('q' | 'Q')) ||
                            k.modifiers.contains(KeyModifiers::CONTROL) && matches!(k.code, KeyCode::Char('c' | 'C'))) {
                        return Err(Cancelled.into());
                    }
                }
                tick += 1;
                display.draw(label, stats, tick, false)?;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown_lengths_never_invent_a_total() {
        let stats = Transfer::default();
        stats.bytes.set(100000);
        assert_eq!(stats.amount(), "[0.10 MB]");
        assert_ne!(stats.bar(10, 0, false), stats.bar(10, 1, false));
        stats.total.set(Some(2_000_000));
        assert_eq!(stats.amount(), "[0.10/2.00 MB]");
        assert_eq!(stats.bar(20, 3, false), (0, 1));
        assert_eq!(stats.bar(20, 3, true), (0, 20));
    }
}
