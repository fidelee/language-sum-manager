mod cli;
mod environment;
mod installer;
mod manager;
mod network;
mod plugins;
mod storage;
mod tui;

#[cfg(test)]
mod tests;

fn main() -> std::process::ExitCode {
    cli::entry()
}
