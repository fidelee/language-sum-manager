//! Layouts that need more than extracting a relocatable archive.
use crate::{
    environment::shell,
    storage::state::{self, Store},
};
use anyhow::{Context, Result, bail, ensure};
use sha2::{Digest, Sha256};
use std::{fs, io, path::Path, process::Command};

fn prepare_windows_clojure(root: &Path) -> Result<()> {
    // Recent ZIPs export both commands from a PowerShell module. Import the
    // selected version from its final directory, without installing it globally.
    const MODULE_LAUNCHER: &[u8] = b"$ErrorActionPreference = 'Stop'\r\n\
        Import-Module -Name (Join-Path $PSScriptRoot 'ClojureTools.psd1')\r\n\
        Invoke-Clojure @args\r\n\
        if ($null -ne $LASTEXITCODE) { exit $LASTEXITCODE }\r\n";
    let module = state::real(&root.join("ClojureTools.psd1"), false)?
        && state::real(&root.join("ClojureTools.psm1"), false)?;
    for name in ["clojure", "clj"] {
        let script = root.join(format!("{name}.ps1"));
        let cmd = root.join(format!("{name}.cmd"));
        if !state::real(&script, false)? {
            if !module {
                continue;
            }
            state::write(&script, MODULE_LAUNCHER, false)?;
        }
        if state::real(&cmd, false)? {
            continue;
        }
        let command = format!(
            "@echo off\r\n\
             setlocal DisableDelayedExpansion\r\n\
             for %%I in (pwsh.exe) do set \"_lsm_ps=%%~$PATH:I\"\r\n\
             if not defined _lsm_ps set \"_lsm_ps=%SystemRoot%\\System32\\WindowsPowerShell\\v1.0\\powershell.exe\"\r\n\
             \"%_lsm_ps%\" -NoProfile -File \"%~dp0{name}.ps1\" %*\r\n\
             exit /b %errorlevel%\r\n"
        );
        state::write(&cmd, command.as_bytes(), false)?;
    }
    Ok(())
}

pub fn prepare(payload: &Path, id: &str) -> Result<()> {
    if id != "clojure" {
        return Ok(());
    }
    let root = shell::root(payload, id)?;
    if cfg!(windows) {
        return prepare_windows_clojure(&root);
    }
    let jars = root.join("libexec");
    let bin = root.join("bin");
    fs::create_dir(&jars)?;
    fs::create_dir(&bin)?;
    for entry in fs::read_dir(&root)? {
        let entry = entry?;
        if entry.file_type()?.is_file() && entry.path().extension().is_some_and(|x| x == "jar") {
            fs::rename(entry.path(), jars.join(entry.file_name()))?;
        }
    }
    for (name, from, to) in [
        (
            "clojure",
            "install_dir=PREFIX",
            r#"install_dir="$(CDPATH='' cd -P "$(dirname "$0")/.." && pwd)""#,
        ),
        (
            "clj",
            "bin_dir=BINDIR",
            r#"bin_dir="$(CDPATH='' cd -P "$(dirname "$0")" && pwd)""#,
        ),
    ] {
        let p = root.join(name);
        ensure!(state::real(&p, false)?, "missing {name} launcher");
        let source = fs::read_to_string(&p)?;
        ensure!(source.contains(from), "unexpected Clojure launcher format");
        let dest = bin.join(name);
        state::write(&dest, source.replacen(from, to, 1).as_bytes(), false)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&dest, fs::Permissions::from_mode(0o755))?;
        }
        fs::remove_file(p)?;
    }
    Ok(())
}

// The SFX post-install script starts an MSYS2 shell which can hang under Wine.
// Only use the embedded archive after setup has verified the publisher digest.
fn extract_portable_git(archive: &Path, prefix: &Path) -> Result<()> {
    use io::{Read, Seek, SeekFrom};
    const TAG: &[u8] = b";!@InstallEnd@!\n";
    const MAGIC: &[u8] = b"7z\xbc\xaf\x27\x1c";
    let mut exe = fs::File::open(archive)?;
    let mut header = Vec::new();
    (&mut exe).take(1024 * 1024).read_to_end(&mut header)?;
    let offset = header
        .windows(TAG.len())
        .position(|s| s == TAG)
        .context("unrecognized PortableGit installer")?
        + TAG.len();
    ensure!(
        header.starts_with(b"MZ") && header[offset..].starts_with(MAGIC),
        "missing PortableGit archive"
    );
    let parent = prefix.parent().context("missing runtime parent")?;
    let stage = tempfile::tempdir_in(parent)?;
    let mut data = tempfile::NamedTempFile::new_in(parent)?;
    exe.seek(SeekFrom::Start(offset as u64))?;
    io::copy(&mut exe, &mut data)?;
    super::archive::unpack(data.path(), "PortableGit.7z", "git", stage.path())?;
    let git = stage.path().join("cmd/git.exe");
    ensure!(state::real(&git, false)?, "missing portable git command");
    #[cfg(windows)]
    ensure!(
        Command::new(&git)
            .arg("--version")
            .output()?
            .status
            .success(),
        "portable git failed to start under Wine"
    );
    fs::rename(stage.path(), prefix)?;
    Ok(())
}

/// Run a vendor installer only when the user explicitly calls `lsm setup`.
/// Installation prefixes must stay fixed for Miniconda's embedded paths.
pub fn setup(store: &Store, id: &str) -> Result<()> {
    state::component(id)?;
    let _guard = store.writer()?;
    let selection = store.effective()?;
    let v = selection
        .get(id)
        .context("select a version with lsm use first")?;
    let manifest = store.get(id, v)?.context("selected version is missing")?;
    ensure!(
        manifest.platform == crate::plugins::registry::Target::host().triple() && !manifest.pixi,
        "incompatible installation"
    );
    let payload = store.dir(id, v)?.join("payload");
    if id == "moonbit" {
        let root = shell::root(&payload, id)?;
        let core = root.join("lib/core");
        ensure!(
            core.canonicalize()?.starts_with(payload.canonicalize()?),
            "invalid core path"
        );
        let moon = root
            .join("bin")
            .join(if cfg!(windows) { "moon.exe" } else { "moon" });
        let status = Command::new(moon)
            .args(["bundle", "--all"])
            .env("MOON_HOME", &root)
            .current_dir(core)
            .status()?;
        ensure!(status.success(), "MoonBit bundle failed");
        return Ok(());
    }
    let installer = match id {
        "git-win" if cfg!(windows) => "PortableGit.exe",
        "miniconda" if cfg!(windows) => "Miniconda3.exe",
        "miniconda" => "Miniconda3.sh",
        _ => bail!("setup supports miniconda, git-win (Windows) and moonbit"),
    };
    let archive = payload.join(installer);
    ensure!(
        manifest.verified && state::real(&archive, false)?,
        "setup requires a verified installer"
    );
    let mut digest = Sha256::new();
    io::copy(&mut fs::File::open(&archive)?, &mut digest)?;
    ensure!(
        manifest.sha256.as_deref() == Some(hex::encode(digest.finalize()).as_str()),
        "installer SHA-256 mismatch"
    );
    let prefix = payload.join("runtime");
    ensure!(!state::real(&prefix, true)?, "runtime already exists");
    if id == "git-win" && cfg!(windows) && std::env::var_os("WINEUSERNAME").is_some() {
        extract_portable_git(&archive, &prefix)?;
        return state::write(&payload.join(".ready"), b"1\n", false);
    }
    let mut cmd = if id == "git-win" {
        let mut c = Command::new(&archive);
        c.arg("-y").arg(format!("-o{}", prefix.display()));
        c
    } else if cfg!(windows) {
        let mut c = Command::new(&archive);
        c.args([
            "/InstallationType=JustMe",
            "/RegisterPython=0",
            "/AddToPath=0",
            "/S",
        ])
        .arg(format!("/D={}", prefix.display()));
        c
    } else {
        let mut c = Command::new("/bin/sh");
        c.arg(&archive).args(["-b", "-p"]).arg(&prefix);
        c
    };
    let expected = match id {
        "git-win" => "cmd/git.exe",
        "miniconda" if cfg!(windows) => "Scripts/conda.exe",
        _ => "bin/conda",
    };
    let status = cmd.current_dir(&payload).status()?;
    ensure!(
        status.success() && state::real(&prefix, true)? && prefix.join(expected).is_file(),
        "installer failed. Remove the incomplete version with lsm uninstall {id}@{v} before retrying"
    );
    state::write(&payload.join(".ready"), b"1\n", false)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_sfx_needs_a_bounded_install_header_and_real_archive() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let archive = tmp.path().join("PortableGit.exe");
        let prefix = tmp.path().join("runtime");
        for data in [
            b"7z\xbc\xaf\x27\x1c".as_slice(),
            b"MZ;!@InstallEnd@!\n7z\xbc\xaf\x27\x1c",
        ] {
            fs::write(&archive, data)?;
            assert!(extract_portable_git(&archive, &prefix).is_err());
            assert!(!prefix.exists());
            assert_eq!(fs::read_dir(tmp.path())?.count(), 1);
        }
        Ok(())
    }

    #[test]
    fn windows_clojure_module_launchers() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path().join("ClojureTools");
        fs::create_dir(&root)?;
        fs::write(
            root.join("ClojureTools.psd1"),
            "@{ RootModule = 'ClojureTools.psm1' }",
        )?;
        fs::write(
            root.join("ClojureTools.psm1"),
            "function Invoke-Clojure { $args }",
        )?;
        prepare_windows_clojure(&root)?;
        let dest = temp.path().join("final tools");
        fs::rename(root, &dest)?;
        for name in ["clojure", "clj"] {
            let cmd = dest.join(format!("{name}.cmd"));
            assert!(cmd.is_file(), "missing Windows {name} module launcher");
            let command = fs::read_to_string(cmd)?;
            assert!(command.contains("pwsh.exe") && command.contains("powershell.exe"));
            assert!(command.contains(&format!(r#"-File "%~dp0{name}.ps1" %*"#)));
            assert!(!command.to_lowercase().contains("executionpolicy"));
            let script = fs::read_to_string(dest.join(format!("{name}.ps1")))?;
            assert!(script.contains("$PSScriptRoot") && script.contains("ClojureTools.psd1"));
            assert!(script.contains("Invoke-Clojure @args"));
            assert!(script.contains("exit $LASTEXITCODE"));
        }
        Ok(())
    }

    #[test]
    fn windows_clojure_keeps_legacy_scripts() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let script = temp.path().join("clojure.ps1");
        fs::write(&script, "echo legacy")?;
        prepare_windows_clojure(temp.path())?;
        assert_eq!(fs::read_to_string(script)?, "echo legacy");
        assert!(temp.path().join("clojure.cmd").is_file());
        assert!(!temp.path().join("clj.cmd").exists());
        Ok(())
    }
}
