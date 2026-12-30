//! Extract into a new, private directory. Never follow a link while writing entries.
use anyhow::{Context, Result, bail, ensure};
use flate2::read::GzDecoder;
use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Component, Path, PathBuf},
};

const MAX_BYTES: u64 = 12 << 30;
const MAX_ENTRIES: usize = 300_000;

fn relative(path: &Path) -> Result<PathBuf> {
    let mut clean = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => continue,
            Component::Normal(x) => {
                let s = x.to_str().context("non-UTF8 archive filename")?;
                ensure!(
                    !s.contains(['\\', ':', '\0', '\r', '\n'])
                        && (!cfg!(windows) || !s.ends_with(['.', ' '])),
                    "unsafe archive filename: {path:?}"
                );
                #[cfg(windows)]
                {
                    let b = s.split('.').next().unwrap_or("").to_ascii_uppercase();
                    ensure!(
                        !matches!(b.as_str(), "NUL" | "CON" | "AUX" | "PRN")
                            && !((b.starts_with("COM") || b.starts_with("LPT")) && b.len() == 4),
                        "reserved Windows filename"
                    );
                }
                clean.push(x);
            }
            _ => bail!("unsafe archive path: {path:?}"),
        }
    }
    Ok(clean)
}

struct Output<'a> {
    base: &'a Path,
    left: u64,
    links: Vec<(PathBuf, PathBuf, bool)>,
    files: usize,
}

impl Output<'_> {
    fn file(&mut self, name: &Path, r: impl Read, mode: u32) -> Result<()> {
        ensure!(!name.as_os_str().is_empty(), "empty filename");
        let dest = self.base.join(name);
        fs::create_dir_all(dest.parent().context("missing parent")?)?;
        let mut f = File::create_new(&dest)
            .with_context(|| format!("duplicate or invalid file {name:?}"))?;
        let size = io::copy(&mut r.take(self.left + 1), &mut f)?;
        self.left = self
            .left
            .checked_sub(size)
            .context("archive exceeds unpacked size limit")?;
        #[cfg(unix)]
        if mode & 0o111 != 0 || name.parent().is_some_and(|p| p.ends_with("bin")) {
            use std::os::unix::fs::PermissionsExt;
            f.set_permissions(fs::Permissions::from_mode(0o755))?;
        }
        #[cfg(not(unix))]
        let _ = mode;
        self.files += 1;
        Ok(())
    }

    fn finish(self) -> Result<()> {
        ensure!(self.files != 0, "empty archive");
        // Resolve against already materialized files. Unresolved targets must remain
        // inside the archive even after another link has been followed.
        for (name, _, _) in &self.links {
            fs::create_dir_all(self.base.join(name).parent().context("invalid link")?)?;
        }
        #[cfg(windows)]
        let mut remaining = self.left;
        for (name, target, hard) in &self.links {
            let p = self.base.join(name);
            ensure!(p.symlink_metadata().is_err(), "duplicate archive link");
            let mut rel = if *hard {
                PathBuf::new()
            } else {
                name.parent().unwrap_or(Path::new("")).to_owned()
            };
            for c in target.components() {
                match c {
                    Component::ParentDir => ensure!(rel.pop(), "link leaves archive"),
                    Component::CurDir => {}
                    Component::Normal(x) => rel.push(relative(Path::new(x))?),
                    _ => bail!("absolute archive link"),
                }
            }
            if *hard {
                let src = self.base.join(&rel);
                ensure!(
                    src.canonicalize()?.starts_with(self.base.canonicalize()?)
                        && src.symlink_metadata()?.is_file(),
                    "invalid hardlink"
                );
                fs::hard_link(src, p)?;
            } else {
                #[cfg(unix)]
                std::os::unix::fs::symlink(target, p)?;
                #[cfg(windows)]
                {
                    // Windows materializes file symlinks as copies. Count them too.
                    let src = self.base.join(rel);
                    let meta = src.symlink_metadata()?;
                    ensure!(meta.is_file(), "invalid link source");
                    remaining = remaining
                        .checked_sub(meta.len())
                        .context("archive exceeds unpacked size limit")?;
                    fs::copy(src, p)?;
                }
            }
        }
        // A chain of links followed by ".." may escape despite lexical checks.
        // No file writes occur through symlinks; verify their resolved paths too.
        for (p, _, _) in &self.links {
            let resolved = self
                .base
                .join(p)
                .canonicalize()
                .with_context(|| format!("broken archive link: {p:?}"))?;
            ensure!(
                resolved.starts_with(self.base.canonicalize()?),
                "link outside installation"
            );
        }
        Ok(())
    }

    fn tar(&mut self, r: impl Read) -> Result<()> {
        let mut archive = tar::Archive::new(r);
        for (i, item) in archive.entries()?.enumerate() {
            ensure!(i < MAX_ENTRIES, "too many archive entries");
            let entry = item?;
            let name = relative(&entry.path()?)?;
            let kind = entry.header().entry_type();
            let mode = entry.header().mode().unwrap_or_default();
            if kind.is_dir() {
                fs::create_dir_all(self.base.join(name))?;
            } else if kind.is_file() {
                self.file(&name, entry, mode)?;
            } else if kind.is_symlink() || kind.is_hard_link() {
                let link = entry.link_name()?.context("invalid tar link")?.into_owned();
                self.links.push((name, link, kind.is_hard_link()));
            } else if !kind.is_pax_global_extensions() && !kind.is_pax_local_extensions() {
                bail!("unsupported tar entry {name:?}");
            }
        }
        Ok(())
    }

    fn zip(&mut self, f: File) -> Result<()> {
        let mut z = zip::ZipArchive::new(f)?;
        ensure!(z.len() <= MAX_ENTRIES, "too many zip entries");
        for i in 0..z.len() {
            let mut e = z.by_index(i)?;
            let name = relative(Path::new(e.name()?.as_ref()))?;
            let mode = e.unix_mode().unwrap_or(0);
            if e.is_dir() {
                fs::create_dir_all(self.base.join(name))?;
            } else if e.is_symlink() {
                ensure!(e.size() < 4096, "oversized link");
                let mut target = String::new();
                (&mut e).take(4096).read_to_string(&mut target)?;
                self.links.push((name, target.into(), false));
            } else {
                self.file(&name, e, mode)?;
            }
        }
        Ok(())
    }
}

pub fn unpack(file: &Path, filename: &str, executable: &str, base: &Path) -> Result<()> {
    let f = File::open(file)?;
    let mut out = Output {
        base,
        left: MAX_BYTES,
        links: vec![],
        files: 0,
    };
    let name = filename.to_ascii_lowercase();
    if name.ends_with(".zip") {
        out.zip(f)?;
    } else if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        out.tar(GzDecoder::new(f))?;
    } else if name.ends_with(".tar.xz") || name.ends_with(".txz") {
        out.tar(xz2::read::XzDecoder::new(f))?;
    } else if name.ends_with(".tar.bz2") {
        out.tar(bzip2::read::BzDecoder::new(f))?;
    } else if name.ends_with(".tar.zst") {
        out.tar(zstd::Decoder::new(f)?)?;
    } else if name.ends_with(".tar") {
        out.tar(f)?;
    } else {
        ensure!(
            !name.ends_with(".7z") && !name.ends_with(".dmg") && !name.ends_with(".pkg"),
            "unsupported format {name}"
        );
        crate::state::component(executable)?;
        let mut dest = executable.to_string();
        if (cfg!(windows) || name.ends_with(".exe")) && !dest.ends_with(".exe") {
            dest.push_str(".exe");
        } else if name.ends_with(".sh") {
            dest.push_str(".sh");
        }
        if name.ends_with(".gz") {
            out.file(Path::new(&dest), GzDecoder::new(f), 0o755)?;
        } else if name.ends_with(".xz") {
            out.file(Path::new(&dest), xz2::read::XzDecoder::new(f), 0o755)?;
        } else {
            out.file(Path::new(&dest), f, 0o755)?;
        }
    }
    #[cfg(target_os = "macos")]
    if executable == "v" {
        // V 0.5.3 includes build-only links to a host library and absent libtool files.
        out.links.retain(|(name, target, hard)| {
            if *hard || name.parent() != Some(Path::new("v/thirdparty/tcc/lib")) {
                return true;
            }
            match name.file_name().and_then(|s| s.to_str()) {
                Some("libc.dylib") => {
                    target != Path::new("/System/DriverKit/usr/lib/libSystem.dylib")
                }
                Some(file @ ("libgc.la" | "libgccpp.la" | "libgctba.la")) => {
                    target != &Path::new("..").join(file)
                        || base.join("v/thirdparty/tcc").join(file).exists()
                }
                _ => true,
            }
        });
    } else if executable == "crystal" {
        // Crystal's macOS tar substituted the package root for the first
        // character of link targets. Only repair known patterns. finish()
        // still requires the resulting targets to exist inside the archive.
        for (name, target, hard) in &mut out.links {
            if *hard {
                continue;
            }
            let Some(root) = name
                .iter()
                .next()
                .and_then(|s| s.to_str())
                .filter(|s| s.starts_with("crystal-"))
            else {
                continue;
            };
            let Some(tail) = target.to_str().and_then(|s| s.strip_prefix(root)) else {
                continue;
            };
            let suffix = name.strip_prefix(root)?;
            if suffix.starts_with("src/lib_c") {
                let initial = match tail {
                    "./../linux" => '.',
                    _ if tail.starts_with("386-linux-") => 'i',
                    _ if tail.starts_with("86_64-") => 'x',
                    "arch64-linux-android" => 'a',
                    _ => continue,
                };
                *target = format!("{initial}{tail}").into();
            } else if suffix.starts_with("embedded/lib")
                && tail.starts_with("ib")
                && tail.ends_with(".dylib")
            {
                *target = format!("l{tail}").into();
            }
        }
    }
    out.finish()
}
