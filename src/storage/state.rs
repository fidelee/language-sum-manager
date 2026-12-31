use crate::plugins::registry;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::BTreeMap,
    env,
    fs::{self, File},
    io::{self, IsTerminal, Write},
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

/// Finder 会在各层目录写入 .DS_Store。只略过普通文件，保留读取错误并拒绝同名目录和链接。
fn installation_entries(path: &Path) -> Result<impl Iterator<Item = Result<fs::DirEntry>>> {
    Ok(fs::read_dir(path)?.filter_map(|entry| match entry {
        Ok(entry) if entry.file_name() == ".DS_Store" => match real(&entry.path(), false) {
            Ok(_) => None,
            Err(error) => Some(Err(error)),
        },
        other => Some(other.map_err(Into::into)),
    }))
}

/// 识别单个真实子目录。解包时保留同名清单以便检测冲突，读取安装时忽略管理清单。
pub(crate) fn single_directory(dir: &Path, ignore_manifest: bool) -> Result<Option<PathBuf>> {
    let mut child = None;
    for entry in installation_entries(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        if name == "__MACOSX" || (ignore_manifest && name == MANIFEST) {
            continue;
        }
        if child.is_some() || name == MANIFEST || !entry.file_type()?.is_dir() {
            return Ok(None);
        }
        child = Some(entry.path());
    }
    Ok(child)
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

/// 没有布局字段的历史记录必须仍有 payload，不能把文件丢失当作新安装。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    #[default]
    Payload,
    Flat,
}

impl Layout {
    fn content(self, version_dir: PathBuf) -> PathBuf {
        match self {
            Self::Payload => version_dir.join("payload"),
            Self::Flat => version_dir,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Installed {
    pub id: String,
    pub version: String,
    pub source: String,
    pub sha256: Option<String>,
    pub pixi: bool,
    #[serde(default)]
    pub manual_env: bool,
    #[serde(default)]
    pub verified: bool,
    pub platform: String,
    /// 布局只写入磁盘记录，保持 local --json 和 MCP 的输出格式。
    #[serde(default, skip_serializing)]
    pub layout: Layout,
}

impl Installed {
    fn write_manifest(&self, dir: &Path, replace: bool) -> Result<()> {
        #[derive(Serialize)]
        struct Manifest<'a> {
            #[serde(flatten)]
            tool: &'a Installed,
            #[serde(skip_serializing_if = "Option::is_none")]
            layout: Option<Layout>,
        }
        let mut bytes = serde_json::to_vec_pretty(&Manifest {
            tool: self,
            layout: (self.layout == Layout::Flat).then_some(self.layout),
        })?;
        bytes.push(b'\n');
        write(&dir.join(MANIFEST), &bytes, replace)
    }

    fn check_content(&self, path: &Path) -> Result<()> {
        for entry in installation_entries(path)? {
            let name = entry?.file_name();
            if name != MANIFEST && name != "__MACOSX" {
                return Ok(());
            }
        }
        anyhow::bail!(
            "empty installation {0}@{1}, run `lsm r {0}@{1}` and reinstall",
            self.id,
            self.version
        )
    }

    /// 自定义插件的 ID 可以和实际安装的 conda-forge 包名不同。
    pub fn matches_conda_package(&self, package: &str) -> bool {
        self.pixi && self.source.strip_prefix("conda-forge/") == Some(package)
    }
}

pub struct Store {
    pub root: PathBuf,
    pub cache: PathBuf,
    pub plugins: PathBuf,
    pub active: PathBuf,
    installed: PathBuf,
}

const HOME_FILE: &str = ".lsm-home.json";

fn data_home(user: &Path) -> Result<PathBuf> {
    let config = user.join(HOME_FILE);
    if real(&config, false)? {
        read(&config)
    } else {
        Ok(user.join(".lsm"))
    }
}

/// Store the choice as data, never as shell source. Other shells and direct
/// invocations then see the same directory without editing their profiles.
pub fn setup_home() -> Result<()> {
    if !io::stdin().is_terminal()
        || !io::stdout().is_terminal()
        || env::var_os("LSM_HOME").is_some()
    {
        return Ok(());
    }
    let user = dirs::home_dir().context("home unavailable")?;
    let current = data_home(&user)?;
    loop {
        print!(
            "语言和工具安装及缓存目录 [{}]（回车保留）> ",
            current.display()
        );
        io::stdout().flush()?;
        let mut line = String::new();
        io::stdin().read_line(&mut line)?;
        let input = line.trim();
        if input.is_empty() {
            Store::open_at(current.clone())?;
            println!("使用目录 {}", current.display());
            return Ok(());
        }
        let path = if let Some(suffix) = input.strip_prefix("~/") {
            user.join(suffix)
        } else {
            PathBuf::from(input)
        };
        let choice = (|| -> Result<PathBuf> {
            ensure!(
                !input.chars().any(char::is_control)
                    && !input.contains(if cfg!(windows) { ';' } else { ':' })
                    && path.is_absolute()
                    && path.parent().is_some()
                    && !path
                        .components()
                        .any(|c| c == std::path::Component::ParentDir)
                    && path != user.join(HOME_FILE),
                "请输入独立目录的绝对路径，例如 ~/.lsm"
            );
            fs::create_dir_all(&path)?;
            ensure!(
                dunce::canonicalize(&path)? != dunce::canonicalize(&user)?,
                "请指定用户目录下的子目录"
            );
            let store = Store::open_at(path)?;
            tempfile::NamedTempFile::new_in(&store.root)?;
            Ok(store.root)
        })();
        match choice {
            Ok(dir) => {
                save(&user.join(HOME_FILE), &dir)?;
                println!("使用目录 {}", dir.display());
                return Ok(());
            }
            Err(error) => eprintln!("目录不可用，原设置未改变。{error:#}"),
        }
    }
}

impl Store {
    pub fn open() -> Result<Self> {
        let home = match env::var_os("LSM_HOME") {
            Some(p) => PathBuf::from(p),
            None => data_home(&dirs::home_dir().context("home unavailable")?)?,
        };
        Self::open_at(home)
    }

    fn open_at(home: PathBuf) -> Result<Self> {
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
    /// Own only downloads for this tool. Shared conda dependencies stay intact.
    pub fn download_cache(&self, id: &str, version: &str) -> Result<PathBuf> {
        component(id)?;
        component(version)?;
        let base = self.cache.join("downloads");
        directory(&base)?;
        let tool = base.join(id);
        directory(&tool)?;
        Ok(tool.join(format!("{version}.lsm-download")))
    }

    pub fn clear_cache(&self, id: &str, version: Option<&str>) -> Result<()> {
        let _guard = self.writer()?;
        let path = self.download_cache(id, version.unwrap_or("all"))?;
        if version.is_some() {
            if real(&path, false)? {
                fs::remove_file(path)?;
            }
            return Ok(());
        }
        for entry in fs::read_dir(path.parent().context("cache directory missing")?)? {
            let path = entry?.path();
            let owned = path
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| name.strip_suffix(".lsm-download"))
                .is_some_and(|version| component(version).is_ok());
            if owned && real(&path, false)? {
                fs::remove_file(path)?;
            }
        }
        let tool =
            registry::lookup(self, id, false).or_else(|_| registry::lookup(self, id, true))?;
        for os in ["macos", "linux", "windows"] {
            for arm in [false, true] {
                let path = tool.cache(self, registry::Target { os, arm })?;
                if real(&path, false)? {
                    fs::remove_file(path)?;
                }
            }
        }
        Ok(())
    }
    pub fn clear_owned_caches(&self) -> Result<()> {
        let downloads = self.cache.join("downloads");
        if real(&downloads, true)? {
            for item in fs::read_dir(&downloads)? {
                let item = item?;
                let name = item.file_name();
                let Some(id) = name.to_str() else { continue };
                if component(id).is_ok() && item.file_type()?.is_dir() && real(&item.path(), true)?
                {
                    self.clear_cache(id, None)?;
                    if fs::read_dir(item.path())?.next().is_none() {
                        fs::remove_dir(item.path())?;
                    }
                }
            }
        }
        let _guard = self.writer()?;
        for item in fs::read_dir(&self.cache)? {
            let path = item?.path();
            let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            let known_index = matches!(
                name,
                "noarch.zst"
                    | "linux-64.zst"
                    | "linux-aarch64.zst"
                    | "osx-64.zst"
                    | "osx-arm64.zst"
                    | "win-64.zst"
                    | "win-arm64.zst"
            );
            let version_cache = name
                .strip_suffix(".json")
                .and_then(|name| name.rsplit_once("-v2-"))
                .is_some_and(|(prefix, digest)| {
                    component(prefix).is_ok()
                        && digest.len() == 16
                        && digest.bytes().all(|b| b.is_ascii_hexdigit())
                });
            if (known_index || version_cache) && real(&path, false)? {
                fs::remove_file(path)?;
            }
        }
        let packages = self.cache.join("packages");
        if real(&packages, true)? && real(&packages.join(".lsm-owned"), false)? {
            fs::remove_dir_all(packages)?;
        }
        Ok(())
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

    /// 工具文件的起点。清单读写和整版卸载始终使用外层版本目录。
    pub fn content_dir(&self, record: &Installed) -> Result<PathBuf> {
        Ok(record
            .layout
            .content(self.dir(&record.id, &record.version)?))
    }

    pub fn get(&self, id: &str, v: &str) -> Result<Option<Installed>> {
        let p = self.dir(id, v)?;
        if !real(&p, true)? {
            return Ok(None);
        }
        let data: Installed = read(&p.join(MANIFEST))
            .with_context(|| format!("unmanaged directory {}", p.display()))?;
        ensure!(
            data.id == id && data.version == v && real(&data.layout.content(p.clone()), true)?,
            "invalid installation: {}",
            p.display()
        );
        Ok(Some(data))
    }
    /// 读取可复用的本机安装。仅查看或移除损坏记录时仍可调用 get。
    pub fn reusable(&self, id: &str, v: &str) -> Result<Option<Installed>> {
        let record = self.get(id, v)?;
        if let Some(installed) = &record {
            self.check_activation(installed)?;
        }
        Ok(record)
    }

    /// 激活前检查目标平台和实际内容，避免把空目录或其他平台的文件加入 PATH。
    pub fn check_activation(&self, installed: &Installed) -> Result<()> {
        let (id, v) = (&installed.id, &installed.version);
        ensure!(
            installed.platform == registry::Target::host().triple(),
            "wrong host for {id}@{v}: installation belongs to another platform"
        );
        installed.check_content(&self.content_dir(installed)?)
    }

    pub fn commit(&self, stage: &Path, record: &Installed) -> Result<()> {
        directory(&self.parent(&record.id)?)?;
        let dest = self.dir(&record.id, &record.version)?;
        ensure!(!real(&dest, true)?, "destination exists");
        // 不覆盖软件包中的同名文件或链接。完成校验后一次重命名整个目录。
        record.write_manifest(stage, false)?;
        record.check_content(&record.layout.content(stage.to_path_buf()))?;
        fs::rename(stage, dest)?;
        Ok(())
    }
    fn set_manual_env(&self, mut record: Installed, manual: bool) -> Result<()> {
        record.manual_env = manual;
        record.write_manifest(&self.dir(&record.id, &record.version)?, true)
    }

    /// 持有写锁且所有安装成功后提交环境模式和版本选择。写入失败时依次还原已改的记录。
    pub fn commit_selection(
        &self,
        selection: Option<(&Path, &Versions)>,
        modes: impl IntoIterator<Item = (Installed, bool)>,
    ) -> Result<()> {
        let mut applied = Vec::new();
        let result = (|| -> Result<()> {
            for (record, manual) in modes {
                if record.pixi && record.manual_env != manual {
                    self.set_manual_env(record.clone(), manual)?;
                    applied.push(record);
                }
            }
            if let Some((path, versions)) = selection {
                save(path, versions)?;
            }
            Ok(())
        })();
        if result.is_err() {
            for record in applied.into_iter().rev() {
                if let Err(e) = self.set_manual_env(record.clone(), record.manual_env) {
                    eprintln!(
                        "unable to restore environment mode for {}@{}: {e}",
                        record.id, record.version
                    );
                }
            }
        }
        result
    }

    pub fn all(&self, filter: Option<&str>) -> Result<Vec<Installed>> {
        if let Some(id) = filter {
            component(id)?;
        }
        let mut out = vec![];
        for entry in installation_entries(&self.installed)? {
            let entry = entry?;
            let id = entry.file_name().to_string_lossy().into_owned();
            if filter.is_some_and(|s| s != id) {
                continue;
            }
            if !real(&self.parent(&id)?, true)? {
                continue;
            }
            for sub in installation_entries(&entry.path())? {
                let v = sub?.file_name().to_string_lossy().into_owned();
                if let Some(m) = self.get(&id, &v)? {
                    out.push(m);
                }
            }
        }
        out.sort_by(|a, b| {
            a.id.cmp(&b.id)
                .then_with(|| registry::compare(&b.version, &a.version))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_selection_write_restores_previous_path_modes() -> Result<()> {
        let root = tempfile::tempdir()?;
        let store = Store::open_at(root.path().to_path_buf())?;
        let _guard = store.writer()?;
        let mut modes = Vec::new();
        for (version, manual_env) in [("1", false), ("2", true)] {
            let record = Installed {
                id: "lua".into(),
                version: version.into(),
                source: "conda-forge/lua".into(),
                sha256: None,
                pixi: true,
                manual_env,
                verified: true,
                platform: registry::Target::host().triple(),
                layout: if version == "1" {
                    Layout::Payload
                } else {
                    Layout::Flat
                },
            };
            let stage = tempfile::tempdir_in(&store.root)?;
            fs::create_dir_all(
                record
                    .layout
                    .content(stage.path().to_path_buf())
                    .join("bin"),
            )?;
            store.commit(stage.path(), &record)?;
            modes.push((record, !manual_env));
        }
        // A directory at the destination forces the final write to fail on every OS.
        fs::create_dir(&store.active)?;
        let selection = Versions::from([("lua".into(), "2".into())]);
        let result = store.commit_selection(Some((&store.active, &selection)), modes);
        assert!(result.is_err());
        assert!(!store.get("lua", "1")?.unwrap().manual_env);
        assert!(store.get("lua", "2")?.unwrap().manual_env);
        Ok(())
    }
}
