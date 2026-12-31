//! In-place, checksum-verified updates from the official stable release channel.
use crate::{
    installer::archive,
    network::client::Net,
    plugins::registry::Target,
    storage::state::{self, Store},
};
use anyhow::{Context, Result, ensure};
use semver::Version;
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{self, Read},
    path::Path,
    process::Command,
};

const RELEASES: &str = "https://github.com/fidelee/language-sum-manager/releases";
const EXE: &str = if cfg!(windows) { "lsm.exe" } else { "lsm" };

struct Asset {
    version: Version,
    name: String,
    stem: String,
    target: String,
    sha256: String,
}

fn checksum<'a>(text: &'a str, name: &str) -> Result<&'a str> {
    let mut rows = text
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>())
        .filter(|cols| cols.get(1) == Some(&name));
    let row = rows.next().context("release checksum missing")?;
    ensure!(
        rows.next().is_none()
            && row.len() == 2
            && row[0].len() == 64
            && row[0].bytes().all(|b| b.is_ascii_hexdigit()),
        "ambiguous or invalid SHA-256 for {name}"
    );
    Ok(row[0])
}

fn asset(text: &str, host: Target) -> Result<Asset> {
    let target = host.triple().replace("-msvc", "-gnullvm");
    let extension = if host.os == "windows" {
        ".zip"
    } else {
        ".tar.gz"
    };
    let suffix = format!("-{target}{extension}");
    let mut matches = text
        .lines()
        .filter_map(|l| l.split_whitespace().nth(1))
        .filter(|name| name.starts_with("lsm-") && name.ends_with(&suffix));
    let name = matches.next().context("no package for this OS and CPU")?;
    ensure!(
        matches.next().is_none(),
        "multiple release packages for {target}"
    );
    let number = name
        .trim_start_matches("lsm-")
        .strip_suffix(&suffix)
        .context("bad package name")?;
    let version = Version::parse(number)?;
    ensure!(
        version.pre.is_empty()
            && version.build.is_empty()
            && name == format!("lsm-{version}{suffix}"),
        "expected a stable lsm package"
    );
    Ok(Asset {
        version,
        name: name.into(),
        stem: name.strip_suffix(extension).unwrap().into(),
        target,
        sha256: checksum(text, name)?.to_ascii_lowercase(),
    })
}

fn verify(file: &Path, expected: &str) -> Result<()> {
    ensure!(state::real(file, false)?, "missing {}", file.display());
    let mut hash = Sha256::new();
    io::copy(&mut fs::File::open(file)?, &mut hash)?;
    ensure!(
        hex::encode(hash.finalize()).eq_ignore_ascii_case(expected),
        "lsm executable SHA-256 mismatch"
    );
    Ok(())
}

fn install(release: &Asset, bundle: &Path, hash: &str, destination: &Path) -> Result<()> {
    ensure!(hash == release.sha256, "release archive SHA-256 mismatch");
    let parent = destination
        .parent()
        .context("missing executable directory")?;
    let work = tempfile::Builder::new()
        .prefix(".lsm-update-")
        .tempdir_in(parent)?;
    archive::unpack(bundle, &release.name, EXE, work.path())?;
    let root = work.path().join(&release.stem);
    ensure!(
        state::real(&root, true)?
            && state::real(&root.join("TARGET"), false)?
            && fs::read_to_string(root.join("TARGET"))?.trim() == release.target,
        "wrong package target"
    );
    let new = root.join(EXE);
    let sums = root.join("SHA256SUMS");
    ensure!(state::real(&sums, false)?, "missing inner checksum");
    verify(&new, checksum(&fs::read_to_string(sums)?, EXE)?)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&new, fs::Permissions::from_mode(0o755))?;
    }
    let output = Command::new(&new).arg("--version").output()?;
    ensure!(
        output.status.success()
            && std::str::from_utf8(&output.stdout)?.trim() == format!("lsm {}", release.version),
        "downloaded lsm failed its version check"
    );
    ensure!(
        state::real(destination, false)?,
        "original executable disappeared"
    );
    #[cfg(unix)]
    fs::rename(new, destination)?;
    #[cfg(windows)]
    {
        // Drop the extracted tree before the running image can block directory cleanup.
        let staged = work.path().join("candidate.exe");
        fs::rename(&new, &staged)?;
        fs::remove_dir_all(&root)?;
        // Windows can rename the running image, but may refuse to replace it directly.
        let backup = work.path().join("previous.exe");
        fs::rename(destination, &backup)?;
        if let Err(error) = fs::rename(&staged, destination) {
            if let Err(restore) = fs::rename(&backup, destination) {
                let _ = work.keep();
                anyhow::bail!(
                    "update failed ({error}), restore failed ({restore}), original at {}",
                    backup.display()
                );
            }
            return Err(error.into());
        }
        cleanup_previous(&backup);
    }
    Ok(())
}

#[cfg(windows)]
fn cleanup_previous(backup: &Path) {
    use std::{os::windows::process::CommandExt, process::Stdio};
    // Keep the helper independent of the invoking console. Never recurse into a
    // directory after handing it off, or use a user path as PowerShell source.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const CLEANUP: &str = r#"
$file = $env:LSM_OLD_EXE
for ($i = 0; $i -lt 100; $i++) {
    try {
        [IO.File]::Delete($file)
        [IO.Directory]::Delete([IO.Path]::GetDirectoryName($file), $false)
        exit 0
    } catch { [Threading.Thread]::Sleep(100) }
}
exit 1
"#;
    let helper = Command::new(crate::environment::shell::powershell())
        .args(["-NoProfile", "-NonInteractive", "-Command", CLEANUP])
        .env("LSM_OLD_EXE", backup)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    if let Err(error) = helper {
        eprintln!(
            "lsm: could not schedule cleanup of {}: {error}",
            backup.display()
        );
    }
}

pub fn run(store: &Store, check: bool, force: bool) -> Result<()> {
    let mut net = Net::new(store)?;
    net.config.official_only();
    let mut sums = String::new();
    net.get(&format!("{RELEASES}/latest/download/SHA256SUMS"))?
        .take(65537)
        .read_to_string(&mut sums)?;
    ensure!(sums.len() <= 65536, "release checksum file too large");
    let release = asset(&sums, Target::host())?;
    let current = Version::parse(env!("CARGO_PKG_VERSION"))?;
    println!("lsm v{current}  ·  GitHub Latest v{}", release.version);
    if release.version < current || (!force && release.version == current) {
        println!("无需更新");
        return Ok(());
    }
    if check {
        return Ok(());
    }
    let _guard = store.writer()?;
    let dest = dunce::canonicalize(env::current_exe()?)?;
    ensure!(
        dest.file_name()
            .is_some_and(|s| s.eq_ignore_ascii_case(EXE)),
        "run update from the installed {EXE}"
    );
    let mut bundle = tempfile::NamedTempFile::new()?;
    // Pin the second request to the selected version, even if Latest moves.
    let url = format!("{RELEASES}/download/v{}/{}", release.version, release.name);
    let hash = net.download(&url, &release.name, &mut bundle)?;
    install(&release, bundle.path(), &hash, &dest)?;
    println!("已安装 lsm v{}  {}", release.version, dest.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sums() -> String {
        let mut text = String::new();
        for os in ["macos", "linux", "windows"] {
            for arm in [false, true] {
                let cpu = Target { os, arm }.triple().replace("-msvc", "-gnullvm");
                let ext = if os == "windows" { "zip" } else { "tar.gz" };
                text.push_str(&format!("{}  lsm-12.14.2-{cpu}.{ext}\n", "a".repeat(64)));
            }
        }
        text
    }
    #[test]
    fn picks_unique_stable_package_for_all_six_targets() {
        for os in ["macos", "linux", "windows"] {
            for arm in [false, true] {
                let target = Target { os, arm };
                let file = asset(&sums(), target).unwrap();
                assert_eq!(file.version, Version::new(12, 14, 2));
                assert_eq!(file.target, target.triple().replace("-msvc", "-gnullvm"));
            }
        }
        for data in [
            sums().repeat(2),
            sums().replace("12.14.2", "12.14.2-rc1"),
            sums().replace("12.14.2", "../other"),
            sums().replace("aaaa", "xxxx"),
            String::new(),
        ] {
            assert!(asset(&data, Target::host()).is_err());
        }
    }

    #[test]
    fn bad_archive_cannot_replace_executable() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let dest = tmp.path().join(EXE);
        fs::write(&dest, b"previous")?;
        let file = asset(&sums(), Target::host())?;
        for hash in ["corrupt", file.sha256.as_str()] {
            assert!(install(&file, &dest, hash, &dest).is_err());
            assert_eq!(fs::read(&dest)?, b"previous");
        }
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn verifies_package_and_candidate_before_replacing_installed_program() -> Result<()> {
        use flate2::{Compression, write::GzEncoder};
        let dir = tempfile::tempdir()?;
        let destination = dir.path().join(EXE);
        fs::write(&destination, "previous")?;
        let mut release = asset(&sums(), Target::host())?;
        let bundle = dir.path().join(&release.name);
        for (reported, valid_digest) in [("11.0.0", true), ("12.14.2", false), ("12.14.2", true)] {
            let program = format!("#!/bin/sh\necho lsm {reported}\n");
            let sum = if valid_digest {
                hex::encode(Sha256::digest(program.as_bytes()))
            } else {
                "0".repeat(64)
            };
            let mut archive = tar::Builder::new(GzEncoder::new(
                fs::File::create(&bundle)?,
                Compression::fast(),
            ));
            for (name, data) in [
                (EXE, program.clone()),
                ("TARGET", release.target.clone()),
                ("SHA256SUMS", format!("{sum}  {EXE}\n")),
            ] {
                let mut header = tar::Header::new_gnu();
                header.set_mode(0o644);
                header.set_size(data.len() as u64);
                header.set_cksum();
                archive.append_data(
                    &mut header,
                    format!("{}/{name}", release.stem),
                    data.as_bytes(),
                )?;
            }
            archive.into_inner()?.finish()?;
            release.sha256 = hex::encode(Sha256::digest(fs::read(&bundle)?));
            let result = install(&release, &bundle, &release.sha256, &destination);
            if reported == "12.14.2" && valid_digest {
                result?;
                assert_eq!(fs::read_to_string(&destination)?, program);
            } else {
                assert!(result.is_err());
                assert_eq!(fs::read_to_string(&destination)?, "previous");
            }
        }
        Ok(())
    }
}
