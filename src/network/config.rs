//! Explicit, per-data-directory overrides. No third-party proxy is enabled by default.
use crate::storage::state::{self, Store};
use anyhow::{Result, ensure};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub enum Setting {
    Proxy(String),
    Reverse(String),
    Threads(usize),
    Toggle,
}

#[derive(Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub proxy: Option<String>,
    reverse_proxy: Option<String>,
    pub threads: usize,
    use_mirrors: bool,
    mirrors: BTreeMap<String, String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            proxy: None,
            reverse_proxy: None,
            threads: 1,
            use_mirrors: false,
            mirrors: BTreeMap::new(),
        }
    }
}

fn endpoint(value: &str, forward: bool) -> Result<()> {
    let url = Url::parse(value)?;
    let scheme_ok = if forward {
        matches!(url.scheme(), "http" | "https" | "socks5" | "socks5h")
            && matches!(url.path(), "/" | "")
    } else {
        url.scheme() == "https"
            || (url.scheme() == "http" && matches!(url.host_str(), Some("127.0.0.1" | "[::1]")))
    };
    ensure!(
        scheme_ok
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none(),
        "invalid proxy or mirror URL, use HTTPS without credentials for download endpoints"
    );
    Ok(())
}

impl Config {
    /// Resolve manager updates on GitHub itself, not through SDK mirrors.
    pub fn official_only(&mut self) {
        self.use_mirrors = false;
        self.reverse_proxy = None;
    }
    pub fn load(store: &Store) -> Result<Self> {
        let path = store.root.join("network.json");
        let config: Self = if state::real(&path, false)? {
            state::read(&path)?
        } else {
            Self::default()
        };
        config.validate()?;
        Ok(config)
    }

    fn validate(&self) -> Result<()> {
        if let Some(p) = &self.proxy {
            endpoint(p, true)?;
        }
        if let Some(p) = &self.reverse_proxy {
            endpoint(p, false)?;
        }
        for (from, to) in &self.mirrors {
            endpoint(from, false)?;
            endpoint(to, false)?;
        }
        ensure!(
            (1..=16).contains(&self.threads),
            "use 1 to 16 parallel downloads"
        );
        Ok(())
    }

    pub fn route(&self, url: &Url) -> Result<Url> {
        // Never forward API credentials, signed URLs or localhost traffic to a mirror.
        if url.query().is_some()
            || url.scheme() != "https"
            || url.host_str() == Some("api.github.com")
            || matches!(
                url.host_str(),
                Some("localhost" | "127.0.0.1" | "[::1]" | "gitee.com")
            )
        {
            return Ok(url.clone());
        }
        if self.use_mirrors
            && let Some((prefix, dest)) = self
                .mirrors
                .iter()
                .filter(|(k, _)| {
                    url.as_str()
                        .strip_prefix(k.trim_end_matches('/'))
                        .is_some_and(|tail| tail.starts_with('/'))
                })
                .max_by_key(|(k, _)| k.len())
        {
            let rest = &url.as_str()[prefix.trim_end_matches('/').len()..];
            return Ok(Url::parse(&format!(
                "{}{rest}",
                dest.trim_end_matches('/')
            ))?);
        }
        if self.proxy.is_none()
            && let Some(base) = &self.reverse_proxy
        {
            return Ok(Url::parse(&format!(
                "{}/{url}",
                base.trim_end_matches('/')
            ))?);
        }
        Ok(url.clone())
    }
}

pub fn change(store: &Store, setting: Setting) -> Result<()> {
    let _lock = store.writer()?;
    let mut config = Config::load(store)?;
    let value = |v: String| (!matches!(v.as_str(), "" | "off")).then_some(v);
    let message = match setting {
        Setting::Proxy(v) => {
            config.proxy = value(v);
            "Proxy updated."
        }
        Setting::Reverse(v) => {
            config.reverse_proxy = value(v);
            "Reverse proxy updated."
        }
        Setting::Threads(n) => {
            config.threads = n.max(1);
            "Download threads updated."
        }
        Setting::Toggle => {
            config.use_mirrors = !config.use_mirrors;
            if config.use_mirrors {
                "Customed mirrors enabled."
            } else {
                "Customed mirrors disabled."
            }
        }
    };
    config.validate()?;
    state::save(&store.root.join("network.json"), &config)?;
    println!("{message}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mirrored_paths_are_bound_to_the_origin() -> Result<()> {
        let mut cfg = Config {
            use_mirrors: true,
            ..Config::default()
        };
        cfg.mirrors.insert(
            "https://example.org".into(),
            "https://files.example.org/cache".into(),
        );
        assert_eq!(
            cfg.route(&Url::parse("https://example.org/a.zip")?)?
                .as_str(),
            "https://files.example.org/cache/a.zip"
        );
        let other = Url::parse("https://example.org.invalid/a.zip")?;
        assert_eq!(cfg.route(&other)?, other);
        cfg.reverse_proxy = Some("https://mirror.invalid".into());
        for value in [
            "https://api.github.com/repos/user/project",
            "https://example.org/secret?signature=x",
            "http://127.0.0.1/download",
        ] {
            let url = Url::parse(value)?;
            assert_eq!(cfg.route(&url)?, url);
        }
        let source = Url::parse("https://other.example.org/release")?;
        assert_eq!(
            cfg.route(&source)?.as_str(),
            "https://mirror.invalid/https://other.example.org/release"
        );
        cfg.proxy = Some("http://127.0.0.1:8080".into());
        assert_eq!(cfg.route(&source)?, source);
        Ok(())
    }
}
