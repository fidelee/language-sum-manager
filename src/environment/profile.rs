//! Shell integration and installation of the running lsm binary.
use crate::{environment::shell, plugins::registry::Target, storage::state};
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::Command,
};

fn home() -> Result<PathBuf> {
    dirs::home_dir().context("home unavailable")
}

fn setup_shell() -> Result<String> {
    if cfg!(target_os = "macos") && profile("zsh")?.is_file() {
        return Ok("zsh".to_owned());
    }
    Ok(shell::default_shell())
}

fn bin_dir() -> Result<PathBuf> {
    let dir = env::var_os("LSM_BIN_DIR")
        .map(PathBuf::from)
        .unwrap_or(home()?.join(".local/bin"));
    ensure!(
        dir.is_absolute() && dir.parent().is_some(),
        "invalid bin directory"
    );
    Ok(dir)
}

fn digest(path: &Path) -> Result<String> {
    let mut hash = Sha256::new();
    io::copy(&mut fs::File::open(path)?, &mut hash)?;
    Ok(hex::encode(hash.finalize()))
}

/// Use the same checksum, staging and profile logic as the offline distribution.
pub fn install() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    let exe = if cfg!(windows) { "lsm.exe" } else { "lsm" };
    let source = env::current_exe()?;
    fs::copy(&source, dir.join(exe))?;
    fs::write(dir.join("TARGET"), Target::host().triple())?;
    fs::write(
        dir.join("SHA256SUMS"),
        format!("{}  {exe}\n", digest(&source)?),
    )?;
    let shell = setup_shell()?;
    let mut cmd = if cfg!(windows) {
        fs::write(
            dir.join("install.ps1"),
            include_bytes!("../../scripts/install.ps1"),
        )?;
        let mut cmd = Command::new(shell::powershell());
        cmd.args(["-NoProfile", "-File"])
            .arg(dir.join("install.ps1"))
            .args(["-Setup", "-BinDir"]);
        cmd
    } else {
        fs::write(
            dir.join("install.sh"),
            include_bytes!("../../scripts/install.sh"),
        )?;
        let mut cmd = Command::new("/bin/sh");
        cmd.arg(dir.join("install.sh"))
            .args(["--setup", &shell, "--bin-dir"]);
        cmd
    };
    ensure!(
        cmd.arg(bin_dir()?).status()?.success(),
        "lsm installation failed"
    );
    Ok(())
}

fn profile(shell: &str) -> Result<PathBuf> {
    let user = home()?;
    let path = match shell {
        "zsh" => env::var_os("ZDOTDIR")
            .map(PathBuf::from)
            .unwrap_or(user)
            .join(".zshrc"),
        "fish" => env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or(user.join(".config"))
            .join("fish/config.fish"),
        "powershell" => {
            let result = Command::new(shell::powershell()).args(["-NoProfile", "-NonInteractive", "-Command",
                "[Console]::OutputEncoding=[Text.Encoding]::UTF8; $PROFILE.CurrentUserCurrentHost"]).output()?;
            ensure!(
                result.status.success(),
                "unable to locate PowerShell profile"
            );
            PathBuf::from(std::str::from_utf8(&result.stdout)?.trim())
        }
        _ => user.join(".bashrc"),
    };
    ensure!(path.is_absolute(), "invalid shell profile");
    Ok(path)
}

fn contents(file: &Path) -> Result<String> {
    if state::real(file, false)? {
        ensure!(
            file.metadata()?.len() <= 4 * 1024 * 1024,
            "profile too large"
        );
        Ok(fs::read_to_string(file)?)
    } else {
        Ok(String::new())
    }
}

pub fn complete() -> Result<()> {
    let shell = setup_shell()?;
    let file = profile(&shell)?;
    let body = match shell.as_str() {
        "fish" => "lsm completion fish | source",
        "powershell" => "Invoke-Expression (& lsm completion powershell | Out-String)",
        "zsh" => {
            "(( $+functions[compdef] )) || { autoload -Uz compinit && compinit; }\nsource <(lsm completion zsh)"
        }
        _ => "source <(lsm completion bash)",
    };
    let marker = "# >>> language-sum-manager completion >>>";
    if !contents(&file)?.lines().any(|s| s == marker) {
        fs::create_dir_all(file.parent().context("profile parent missing")?)?;
        let mut writer = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&file)?;
        writeln!(
            writer,
            "\n{marker}\n{body}\n# <<< language-sum-manager completion <<<"
        )?;
    }
    println!("Restart {shell} to load {}", file.display());
    Ok(())
}

fn remove_blocks(text: &str) -> Result<String> {
    let mut result = String::new();
    let mut end = None;
    for line in text.split_inclusive('\n') {
        let marker = line.trim_end_matches(['\r', '\n']);
        if let Some(expected) = end {
            if marker == expected {
                end = None;
            }
        } else {
            match marker {
                "# >>> language-sum-manager >>>" => end = Some("# <<< language-sum-manager <<<"),
                "# >>> language-sum-manager completion >>>" => {
                    end = Some("# <<< language-sum-manager completion <<<")
                }
                _ => result.push_str(line),
            }
        }
    }
    ensure!(end.is_none(), "incomplete lsm block, profile unchanged");
    Ok(result)
}

pub fn uninstall(keep_data: bool) -> Result<()> {
    let dir = bin_dir()?;
    let exe = dir.join(if cfg!(windows) { "lsm.exe" } else { "lsm" });
    ensure!(
        state::real(&exe, false)? && digest(&exe)? == digest(&env::current_exe()?)?,
        "run uninstall-self with the matching installed binary"
    );
    let file = profile(&setup_shell()?)?;
    let old = contents(&file)?;
    let new = remove_blocks(&old)?;
    if !keep_data {
        let store = state::Store::open()?;
        // Never remove LSM_HOME itself. It can contain configuration or unrelated files.
        let ids = store
            .all(None)?
            .into_iter()
            .map(|m| m.id)
            .collect::<std::collections::BTreeSet<_>>();
        for id in ids {
            store.remove(&id, "all")?;
        }
        store.clear_owned_caches()?;
    }
    if new != old {
        let mut stage =
            tempfile::NamedTempFile::new_in(file.parent().context("profile parent missing")?)?;
        stage.write_all(new.as_bytes())?;
        stage
            .as_file()
            .set_permissions(file.metadata()?.permissions())?;
        stage.persist(&file)?;
    }
    #[cfg(not(windows))]
    fs::remove_file(&exe)?;
    #[cfg(windows)]
    {
        // A running Windows executable cannot unlink itself. Only delete the
        // uniquely renamed image after this process exits, never a replacement.
        let pending = tempfile::Builder::new()
            .prefix(".lsm-remove-")
            .tempfile_in(&dir)?
            .into_temp_path();
        fs::rename(&exe, &pending)?;
        let path = pending.keep()?;
        let status = Command::new(shell::powershell())
            .env("LSM_OLD_BINARY", &path).env("LSM_PARENT_PID", std::process::id().to_string())
            .args(["-NoProfile","-NonInteractive","-Command",
                "Wait-Process -Id $env:LSM_PARENT_PID -ErrorAction SilentlyContinue; Remove-Item -LiteralPath $env:LSM_OLD_BINARY -Force"])
            .spawn();
        if status.is_err() {
            fs::rename(path, &exe)?;
        }
        status?;
    }
    println!("Removed {}. User configuration retained.", exe.display());
    Ok(())
}
