//! Terminal-only progress. Only a cancellable download takes control of stdin.
use super::clip;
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
    sync::mpsc,
    thread,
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
    download: bool,
    wine: bool,
}

impl Display {
    fn enter(download: bool) -> Option<Self> {
        if !io::stdin().is_terminal()
            || !io::stdout().is_terminal()
            || !io::stderr().is_terminal()
            || env::var("TERM").as_deref() == Ok("dumb")
            || env::var_os("LSM_NONINTERACTIVE").is_some()
            || env::var_os("CI").is_some()
        {
            return None;
        }
        if download {
            terminal::enable_raw_mode().ok()?;
        }
        let guard = Self {
            color: env::var_os("NO_COLOR").is_none(),
            drew: false,
            download,
            wine: cfg!(windows) && env::var_os("WINEUSERNAME").is_some(),
        };
        if download && !guard.wine {
            execute!(io::stderr(), Hide).ok()?;
        }
        Some(guard)
    }

    fn draw(&mut self, label: &str, stats: &Transfer, tick: usize, done: bool) -> io::Result<()> {
        let (w, h) = terminal::size().unwrap_or((80, 24));
        let width = usize::from(w.saturating_sub(1));
        if h < 2 || width < 12 {
            return Ok(());
        }
        let mut out = io::stderr().lock();
        let amount = if self.download {
            stats.amount()
        } else if done {
            "已安装".to_string()
        } else {
            "安装中".to_string()
        };
        let amount = if amount.width() + 11 <= width {
            amount.as_str()
        } else {
            ""
        };
        let percent = match stats.total.get().filter(|n| *n > 0) {
            Some(n) if width >= 58 => format!(" {:>3}%", stats.bytes.get().min(n) * 100 / n),
            _ => String::new(),
        };
        let hint = if self.wine && self.download && !done && width >= 44 {
            "  q 取消"
        } else {
            ""
        };
        let available = width - amount.width() - percent.len() - hint.width() - 4;
        let name_width = (available / 2).min(36);
        let clean = clip(label, name_width + 1);
        let name = if clean.width() > name_width {
            format!("{}…", clip(&clean, name_width - 1))
        } else {
            clean
        };
        let size = (available - name.width()).min(36);
        let (start, len) = stats.bar(size, tick, done);
        #[cfg(windows)]
        if self.wine {
            // Wine counts ANSI fragments as cells. Use one line, visible blocks
            // and native console colors so a refresh never scrolls the screen.
            use crossterm::Command;
            let bar = if self.color {
                format!(
                    "{}{}{}",
                    "░".repeat(start),
                    "█".repeat(len),
                    "░".repeat(size - start - len)
                )
            } else {
                format!(
                    "{}{}{}",
                    "-".repeat(start),
                    "#".repeat(len),
                    "-".repeat(size - start - len)
                )
            };
            let tail = format!(" {amount}{percent}{hint}");
            let padding = width.saturating_sub(name.width() + 3 + size + tail.width());
            let mut draw = || -> io::Result<()> {
                if self.color {
                    SetForegroundColor(Color::Cyan).execute_winapi()?;
                }
                write!(out, "\r[{name}] ")?;
                if self.color {
                    SetForegroundColor(Color::DarkGreen).execute_winapi()?;
                }
                write!(out, "{bar}")?;
                if self.color {
                    SetForegroundColor(Color::Green).execute_winapi()?;
                }
                write!(out, "{tail}{}", " ".repeat(padding))?;
                out.flush()
            };
            let result = draw();
            if self.color {
                let _ = ResetColor.execute_winapi();
            }
            self.drew = true;
            return result;
        }
        queue!(out, Print("\r"), Clear(ClearType::CurrentLine))?;
        if self.color {
            queue!(out, SetForegroundColor(Color::Cyan))?;
        }
        queue!(out, Print(format!("[{name}] ")))?;
        for (n, filled) in [(start, false), (len, true), (size - start - len, false)] {
            if n == 0 {
                continue;
            }
            if self.color {
                queue!(
                    out,
                    SetBackgroundColor(Color::AnsiValue(if filled { 29 } else { 235 })),
                    Print(" ".repeat(n))
                )?;
            } else {
                queue!(out, Print(if filled { "#" } else { "-" }.repeat(n)))?;
            }
        }
        if self.color {
            queue!(out, ResetColor, SetForegroundColor(Color::Green))?;
        }
        queue!(out, Print(" "), Print(amount), Print(percent))?;
        if !self.download {
            if self.color {
                queue!(out, ResetColor)?;
            }
            if done {
                queue!(out, Print("\r\n"))?;
            }
            self.drew = !done;
            return out.flush();
        }
        queue!(out, Print("\r\n"), Clear(ClearType::CurrentLine))?;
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
        if self.wine {
            if self.drew {
                let _ = writeln!(out, "\r");
            }
            if self.download {
                let _ = terminal::disable_raw_mode();
            }
            return;
        }
        if !self.download {
            if self.drew {
                let _ = execute!(out, Print("\r"), Clear(ClearType::CurrentLine));
            }
            return;
        }
        if self.drew {
            let _ = execute!(out, Print("\r\n"), Clear(ClearType::CurrentLine));
        }
        let _ = execute!(out, Show);
        let _ = terminal::disable_raw_mode();
    }
}

/// Extraction can take minutes, even for a cached archive. There is no known
/// total, so animate a moving block without taking stdin or promising a percent.
pub fn installing<T>(label: &str, work: impl FnOnce() -> Result<T>) -> Result<T> {
    let Some(mut display) = Display::enter(false) else {
        return work();
    };
    let _ = display.draw(label, &Transfer::default(), 0, false);
    thread::scope(|scope| {
        let (stop, timer) = mpsc::channel::<()>();
        // Dropping the only sender wakes the renderer on errors and unwinding too.
        let _ = thread::Builder::new().spawn_scoped(scope, move || {
            let stats = Transfer::default();
            let mut tick = 0;
            while let Err(mpsc::RecvTimeoutError::Timeout) =
                timer.recv_timeout(Duration::from_millis(80))
            {
                tick += 1;
                if display.draw(label, &stats, tick, false).is_err() {
                    break;
                }
            }
        });
        let result = work();
        drop(stop);
        result
    })
}

/// Only the successful store commit can mark the installation complete.
pub fn installed(label: &str) {
    if let Some(mut display) = Display::enter(false) {
        let _ = display.draw(label, &Transfer::default(), 0, true);
    }
}

pub async fn track<T>(
    label: &str,
    stats: &Transfer,
    work: impl Future<Output = Result<T>>,
) -> Result<T> {
    let Some(mut display) = Display::enter(true) else {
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
