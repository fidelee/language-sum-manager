use crate::{
    plugins::registry,
    storage::state::{self, Store, Versions},
};
use anyhow::{Context, Result, bail, ensure};
use std::{
    collections::BTreeMap,
    env,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::{Command, ExitStatus},
};

pub fn root(payload: &Path, id: &str) -> Result<PathBuf> {
    if matches!(id, "miniconda" | "git-win") && state::real(&payload.join(".ready"), false)? {
        let prepared = payload.join("runtime");
        ensure!(state::real(&prepared, true)?, "missing installed runtime");
        return Ok(prepared);
    }
    let mut p = payload.to_owned();
    for _ in 0..3 {
        let entries = fs::read_dir(&p)?
            .filter_map(|e| e.ok())
            .filter(|e| !matches!(e.file_name().to_str(), Some("__MACOSX" | ".DS_Store")))
            .take(2)
            .collect::<Vec<_>>();
        if entries.len() != 1
            || !entries[0].file_type()?.is_dir()
            || entries[0].file_name() == "bin"
        {
            break;
        }
        p = entries[0].path();
    }
    for sub in [
        "Contents/Home",
        "Contents/Resources/app",
        "Resources/app",
        "Contents",
        "CMake.app/Contents",
        "Visual Studio Code.app/Contents/Resources/app",
    ] {
        if p.join(sub).join("bin").is_dir() {
            return Ok(p.join(sub));
        }
    }
    if id == "dlang" && p.join("dmd2").is_dir() {
        p = p.join("dmd2");
    }
    Ok(p)
}

fn home_key(id: &str) -> Option<&'static str> {
    Some(match id {
        "jdk" => "JAVA_HOME",
        "go" => "GOROOT",
        "maven" => "MAVEN_HOME",
        "gradle" => "GRADLE_HOME",
        "groovy" => "GROOVY_HOME",
        "flutter" => "FLUTTER_ROOT",
        "dotnet" => "DOTNET_ROOT",
        "kotlin" => "KOTLIN_HOME",
        "scala" => "SCALA_HOME",
        "moonbit" => "MOON_HOME",
        "cangjie" => "CANGJIE_HOME",
        "wasmer" => "WASMER_DIR",
        "zig" => "ZIG_HOME",
        "v" => "VROOT",
        "julia" => "JULIA_BINDIR",
        _ => return None,
    })
}

pub struct Environment {
    pub vars: BTreeMap<String, OsString>,
    pub unset: Vec<String>,
}

impl Environment {
    pub fn collect(store: &Store) -> Result<Self> {
        let mut paths = vec![];
        let mut vars = BTreeMap::new();
        let mut keys = Vec::new();
        let mut unset = Vec::new();
        // A suite can include copies of a different SDK. Prefer an explicitly
        // selected runtime over tools bundled by other distributions.
        let mut selections = store.effective()?.into_iter().collect::<Vec<_>>();
        selections.sort_by_key(|(id, _)| match id.as_str() {
            "python" | "node" | "jdk" | "go" | "rust" | "ruby" | "perl" | "php" | "lua" => 0,
            "miniconda" | "msys2" | "cygwin" | "git-win" => 2,
            _ => 1,
        });
        for (id, v) in selections {
            let Some(m) = store.get(&id, &v)? else {
                continue;
            };
            if m.manual_env {
                continue;
            }
            ensure!(
                m.platform == registry::Target::host().triple(),
                "wrong host for {id}@{v}"
            );
            let payload = store.dir(&id, &v)?.join("payload");
            let home = if m.pixi {
                payload.clone()
            } else {
                root(&payload, &id)?
            };
            let windows = if id == "dlang"
                && cfg!(target_arch = "x86_64")
                && home.join("windows/bin64/dmd.exe").is_file()
            {
                "windows/bin64"
            } else {
                "windows/bin"
            };
            let os = registry::Target::host().os_name("osx/bin", "linux/bin64", windows);
            for sub in [
                "bin",
                "sbin",
                "condabin",
                "Scripts",
                "Library/bin",
                "cmd",
                "usr/bin",
                "mingw64/bin",
                "libexec/bin",
                "tools",
                "x64",
                "arm64",
                "net46-AnyCpu",
                os,
                "",
            ] {
                if (sub == "x64" && cfg!(target_arch = "aarch64"))
                    || (sub == "arm64" && !cfg!(target_arch = "aarch64"))
                {
                    continue;
                }
                let p = if sub.is_empty() {
                    home.clone()
                } else {
                    home.join(sub)
                };
                if p.is_dir()
                    && p.canonicalize()?.starts_with(payload.canonicalize()?)
                    && !paths.contains(&p)
                {
                    paths.push(p);
                }
            }
            if let Some(k) = home_key(&id) {
                keys.push(k);
                let value = if id == "julia" {
                    home.join("bin")
                } else {
                    home
                };
                vars.insert(k.to_owned(), value.into_os_string());
            }
        }
        for old in env::var("LSM_KEYS").unwrap_or_default().split(',') {
            if !keys.contains(&old)
                && registry::builtin()?
                    .iter()
                    .any(|t| home_key(&t.id) == Some(old))
            {
                unset.push(old.to_owned());
            }
        }
        vars.insert("LSM_KEYS".into(), keys.join(",").into());
        let managed = store.root.join("installed");
        if let Some(path) = env::var_os("PATH") {
            paths.extend(env::split_paths(&path).filter(|p| !p.starts_with(&managed)));
        }
        vars.insert("PATH".into(), env::join_paths(paths)?);
        Ok(Self { vars, unset })
    }

    fn apply(&self, cmd: &mut Command) {
        for k in &self.unset {
            cmd.env_remove(k);
        }
        cmd.envs(&self.vars);
    }
    pub fn emit(&self, shell: &str) -> Result<String> {
        let mut result = String::new();
        for k in &self.unset {
            result += &match shell {
                "fish" => format!("set -e {k}\n"),
                "powershell" => format!("Remove-Item Env:{k} -ErrorAction SilentlyContinue\n"),
                _ => format!("unset {k}\n"),
            };
        }
        for (k, v) in &self.vars {
            let val = v.to_str().context("non-UTF8 environment")?;
            result += &match shell {
                "bash" | "zsh" => format!("export {k}={}\n", quote(shell, val)),
                "fish" if k == "PATH" => format!(
                    "set -gx PATH {}\n",
                    env::split_paths(v)
                        .map(|p| quote(shell, &p.to_string_lossy()))
                        .collect::<Vec<_>>()
                        .join(" ")
                ),
                "fish" => format!("set -gx {k} {}\n", quote(shell, val)),
                "powershell" => format!("$env:{k} = {}\n", quote(shell, val)),
                _ => bail!("expected bash, zsh, fish or powershell"),
            };
        }
        Ok(result)
    }
}

fn quote(shell: &str, s: &str) -> String {
    let escaped = match shell {
        "powershell" => {
            let mut value = s.replace('\'', "''");
            for c in ['‘', '’', '‚', '‛'] {
                value = value.replace(c, &format!("' + [char]{} + '", u32::from(c)));
            }
            return format!("('{value}')");
        }
        "fish" => s.replace('\\', "\\\\").replace('\'', "\\'"),
        _ => s.replace('\'', "'\\''"),
    };
    format!("'{escaped}'")
}

/// Reuse the PowerShell edition that loaded our integration, including pwsh 7.
pub fn powershell() -> OsString {
    if let Some(path) = env::var_os("LSM_POWERSHELL") {
        let executable = Path::new(&path);
        if executable.is_absolute()
            && executable.is_file()
            && executable.file_name().is_some_and(|name| {
                name.eq_ignore_ascii_case("pwsh.exe") || name.eq_ignore_ascii_case("powershell.exe")
            })
        {
            return path;
        }
    }
    if env::var("SHELL")
        .unwrap_or_default()
        .to_lowercase()
        .contains("pwsh")
    {
        "pwsh".into()
    } else {
        "powershell.exe".into()
    }
}

pub fn default_shell() -> String {
    let path = env::var("LSM_SHELL")
        .or_else(|_| env::var("SHELL"))
        .unwrap_or_default();
    match Path::new(&path).file_stem().and_then(|s| s.to_str()) {
        Some("zsh") => "zsh",
        Some("fish") => "fish",
        Some("pwsh" | "powershell") => "powershell",
        _ if cfg!(windows) => "powershell",
        _ => "bash",
    }
    .to_owned()
}
pub fn init(shell: &str) -> Result<String> {
    let exe = quote(
        shell,
        dunce::canonicalize(env::current_exe()?)?
            .to_str()
            .context("non-UTF8 executable path")?,
    );
    let text = match shell {
        "bash" | "zsh" => {
            let hook = if shell == "zsh" {
                "autoload -Uz add-zsh-hook\nadd-zsh-hook -d chpwd _lsm_refresh 2>/dev/null || true\nadd-zsh-hook chpwd _lsm_refresh"
            } else {
                r#"case ";${PROMPT_COMMAND:-};" in *";_lsm_prompt;"*) ;; *) PROMPT_COMMAND="_lsm_prompt${PROMPT_COMMAND:+;}${PROMPT_COMMAND:-}";; esac"#
            };
            format!(
                r#"export LSM_SHELL={shell}
_lsm_refresh() {{
  local _lsm_values
  _lsm_values="$({exe} env {shell})" || return $?
  eval "$_lsm_values"
  _lsm_pwd="$PWD"
}}
_lsm_prompt() {{ if [ "$PWD" != "${{_lsm_pwd:-}}" ]; then _lsm_refresh; fi; }}
slsm() {{ eval "$({exe} init {shell})"; }}
lsm() {{
  {exe} "$@" || return $?
  case "${{1:-}}" in
    local|l)
      if [ -t 0 ] && [ -t 1 ] && [ -z "${{LSM_NONINTERACTIVE+x}}" ] && [ "${{TERM:-}}" != dumb ]; then
        case " $* " in *" -"*) ;; *) _lsm_refresh ;; esac
      fi ;;
    ''|use|u|h|install|import|uninstall|uni|r|remove|cdhook|setup) _lsm_refresh ;;
  esac
}}
{hook}
_lsm_refresh
"#
            )
        }
        "fish" => format!(
            r#"set -gx LSM_SHELL fish
function __lsm_refresh --on-variable PWD
  {exe} env fish | source
end
function slsm
  {exe} init fish | source
end
function lsm
  {exe} $argv
  or return $status
  if not set -q argv[1]; or contains -- "$argv[1]" use u h install import uninstall uni r remove cdhook setup
    __lsm_refresh
  else if contains -- "$argv[1]" local l; and test -t 0; and test -t 1; \
      and not set -q LSM_NONINTERACTIVE; and test "$TERM" != dumb; and not string match -q -- '-*' $argv
    __lsm_refresh
  end
end
__lsm_refresh
"#
        ),
        "powershell" => format!(
            r#"$env:LSM_SHELL = 'powershell'
$env:LSM_POWERSHELL = [System.Diagnostics.Process]::GetCurrentProcess().MainModule.FileName
function global:Update-LsmEnvironment {{
  $lsmValues = & {exe} env powershell | Out-String
  if ($LASTEXITCODE -eq 0) {{ Invoke-Expression $lsmValues }}
}}
function global:lsm {{
  & {exe} @args
  # PowerShell can redirect a single invocation while the console itself stays attached.
  $localMenu = $args.Count -gt 0 -and $args[0] -in @('local','l') -and -not ($args -like '-*') -and
    $null -eq $env:LSM_NONINTERACTIVE -and $env:TERM -ne 'dumb' -and
    $MyInvocation.PipelineLength -eq 1 -and $MyInvocation.Statement -notmatch '>' -and
    -not [Console]::IsInputRedirected -and -not [Console]::IsOutputRedirected
  if ($LASTEXITCODE -eq 0 -and ($localMenu -or $args.Count -eq 0 -or $args[0] -in @('use','u','h','install','import','uninstall','uni','r','remove','cdhook','setup'))) {{ Update-LsmEnvironment }}
}}
Update-LsmEnvironment
"#
        ),
        _ => bail!("expected bash, zsh, fish or powershell"),
    };
    Ok(text)
}

pub fn execute(store: &Store, args: &[OsString], session: Option<Versions>) -> Result<ExitStatus> {
    let mut cmd = Command::new(args.first().context("command required")?);
    cmd.args(&args[1..]);
    if let Some(mut active) = session {
        if let Ok(prev) = env::var("LSM_SESSION") {
            ensure!(
                store.root.join("nested").is_file(),
                "nested sessions disabled"
            );
            for (k, v) in serde_json::from_str::<Versions>(&prev)? {
                active.entry(k).or_insert(v);
            }
        }
        // Compute the child's environment without modifying the parent process.
        let binary = env::current_exe()?;
        let mut runner = Command::new(binary);
        runner
            .env("LSM_SESSION", serde_json::to_string(&active)?)
            .args(["exec", "--"])
            .args(args);
        return Ok(runner.status()?);
    }
    Environment::collect(store)?.apply(&mut cmd);
    Ok(cmd.status()?)
}
