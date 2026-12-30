use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::BTreeMap,
    env,
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
};

pub type Versions = BTreeMap<String, String>;
pub const PROJECT: &str = ".lsm.lock";
const MANIFEST: &str = ".installed.json";

/// Validate before joining an identifier from a CLI argument, cache or lock to a path.
pub fn component(s: &str) -> Result<()> {
    let base = s.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && base.as_bytes()[3].is_ascii_digit());
    ensure!(
        !reserved
            && !s.is_empty()
            && s.len() <= 128
            && s.as_bytes()[0].is_ascii_alphanumeric()
            && !s.ends_with('.')
            && !s.contains("..")
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b".-+_".contains(&c)),
        "unsafe name or version: {s:?}"
    );
    Ok(())
}

pub fn spec(input: &str) -> Result<(&str, &str)> {
    let (id, v) = input.split_once('@').unwrap_or((input, "latest"));
    component(id)?;
    component(v)?;
    ensure!(id == id.to_ascii_lowercase(), "use a lowercase tool id");
    Ok((id, v))
}

pub fn real(path: &Path, dir: bool) -> Result<bool> {
    let meta = match path.symlink_metadata() {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e.into()),
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        ensure!(
            meta.file_attributes() & 0x400 == 0,
            "unexpected reparse point {}",
            path.display()
        );
    }
    ensure!(
        if dir { meta.is_dir() } else { meta.is_file() },
        "unsafe path {}",
        path.display()
    );
    Ok(true)
}

fn directory(p: &Path) -> Result<()> {
    if !real(p, true)? {
        match fs::create_dir(p) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                ensure!(real(p, true)?);
            }
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

pub fn read<T: DeserializeOwned>(path: &Path) -> Result<T> {
    ensure!(real(path, false)?, "missing {}", path.display());
    ensure!(
        path.metadata()?.len() <= 64 << 20,
        "file too large: {}",
        path.display()
    );
    serde_json::from_reader(File::open(path)?)
        .with_context(|| format!("invalid JSON in {}", path.display()))
}

/// Same-directory replacement prevents readers from seeing a partially written document.
pub fn write(path: &Path, bytes: &[u8], replace: bool) -> Result<()> {
    let exists = real(path, false)?;
    ensure!(
        !exists || replace,
        "file already exists: {}",
        path.display()
    );
    let mut file = tempfile::NamedTempFile::new_in(
        path.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    if replace {
        file.persist(path)?;
    } else {
        file.persist_noclobber(path)?;
    }
    Ok(())
}

pub fn save(path: &Path, data: &impl Serialize) -> Result<()> {
    let mut bytes = serde_json::to_vec_pretty(data)?;
    bytes.push(b'\n');
    write(path, &bytes, true)
}

fn checked(values: Versions) -> Result<Versions> {
    for (id, v) in &values {
        spec(&format!("{id}@{v}"))?;
    }
    Ok(values)
}
pub fn versions(path: &Path) -> Result<Versions> {
    if real(path, false)? {
        checked(read(path)?)
    } else {
        Ok(Versions::new())
    }
}

pub fn project() -> Result<PathBuf> {
    let here = env::current_dir()?;
    for parent in here.ancestors() {
        let p = parent.join(PROJECT);
        if real(&p, false)? {
            return Ok(p);
        }
    }
    Ok(here.join(PROJECT))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Installed {
    pub id: String,
    pub version: String,
    pub source: String,
    pub sha256: Option<String>,
    pub pixi: bool,
    #[serde(default)]
    pub verified: bool,
    pub platform: String,
}

pub struct Store {
    pub root: PathBuf,
    pub cache: PathBuf,
    pub plugins: PathBuf,
    pub active: PathBuf,
    installed: PathBuf,
}
impl Store {
    pub fn open() -> Result<Self> {
        let home = match env::var_os("LSM_HOME") {
            Some(p) => PathBuf::from(p),
            None => dirs::home_dir().context("home unavailable")?.join(".lsm"),
        };
        ensure!(
            home.is_absolute() && home.parent().is_some(),
            "LSM_HOME must be an absolute, dedicated directory"
        );
        fs::create_dir_all(&home)?;
        ensure!(real(&home, true)?);
        let root = dunce::canonicalize(home)?;
        let cache = root.join("cache");
        let installed = root.join("installed");
        let plugins = root.join("plugins");
        for dir in [&cache, &installed, &plugins] {
            directory(dir)?;
        }
        Ok(Self {
            active: root.join("active.json"),
            root,
            cache,
            installed,
            plugins,
        })
    }
    pub fn writer(&self) -> Result<File> {
        let path = self.root.join(".write.lock");
        real(&path, false)?;
        let lock = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        lock.lock()?;
        Ok(lock)
    }
    fn parent(&self, id: &str) -> Result<PathBuf> {
        component(id)?;
        let p = self.installed.join(id);
        real(&p, true)?;
        Ok(p)
    }
    pub fn dir(&self, id: &str, v: &str) -> Result<PathBuf> {
        component(v)?;
        Ok(self.parent(id)?.join(v))
    }
    pub fn get(&self, id: &str, v: &str) -> Result<Option<Installed>> {
        let p = self.dir(id, v)?;
        if !real(&p, true)? {
            return Ok(None);
        }
        let data: Installed = read(&p.join(MANIFEST))
            .with_context(|| format!("unmanaged directory {}", p.display()))?;
        ensure!(
            data.id == id && data.version == v && real(&p.join("payload"), true)?,
            "invalid installation: {}",
            p.display()
        );
        Ok(Some(data))
    }
    pub fn commit(&self, stage: tempfile::TempDir, record: &Installed) -> Result<()> {
        directory(&self.parent(&record.id)?)?;
        let dest = self.dir(&record.id, &record.version)?;
        ensure!(!real(&dest, true)?, "destination exists");
        save(&stage.path().join(MANIFEST), record)?;
        fs::rename(stage.path(), dest)?;
        Ok(())
    }
    pub fn all(&self, filter: Option<&str>) -> Result<Vec<Installed>> {
        if let Some(id) = filter {
            component(id)?;
        }
        let mut out = vec![];
        for entry in fs::read_dir(&self.installed)? {
            let entry = entry?;
            let id = entry.file_name().to_string_lossy().into_owned();
            if filter.is_some_and(|s| s != id) {
                continue;
            }
            if !real(&self.parent(&id)?, true)? {
                continue;
            }
            for sub in fs::read_dir(entry.path())? {
                let v = sub?.file_name().to_string_lossy().into_owned();
                if let Some(m) = self.get(&id, &v)? {
                    out.push(m);
                }
            }
        }
        out.sort_by(|a, b| {
            a.id.cmp(&b.id)
                .then_with(|| crate::registry::compare(&b.version, &a.version))
        });
        Ok(out)
    }
    pub fn effective(&self) -> Result<Versions> {
        let mut a = versions(&self.active)?;
        a.extend(versions(&project()?)?);
        if let Ok(session) = env::var("LSM_SESSION") {
            a.extend(checked(serde_json::from_str(&session)?)?);
        }
        Ok(a)
    }
    pub fn remove(&self, id: &str, v: &str) -> Result<Vec<String>> {
        let _guard = self.writer()?;
        let mut list = self.all(Some(id))?;
        list.retain(|m| v == "all" || v == m.version);
        ensure!(!list.is_empty(), "nothing installed for {id}@{v}");
        let mut global = versions(&self.active)?;
        if global
            .get(id)
            .is_some_and(|x| list.iter().any(|m| m.version == *x))
        {
            global.remove(id);
            save(&self.active, &global)?;
        }
        let mut removed = vec![];
        for m in list {
            let p = self.dir(id, &m.version)?;
            let trash = tempfile::Builder::new()
                .prefix(".remove-")
                .tempdir_in(&self.root)?;
            fs::rename(p, trash.path().join("tool"))?;
            trash.close()?;
            removed.push(format!("{}@{}", id, m.version));
        }
        Ok(removed)
    }
}
