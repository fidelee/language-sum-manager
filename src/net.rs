use anyhow::{Context, Result, ensure};
use reqwest::{
    Url,
    blocking::{Client, Response},
    redirect::Policy,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    env,
    io::{Read, Write},
    time::Duration,
};

pub fn validate(url: &Url) -> Result<()> {
    let local = matches!(url.host_str(), Some("127.0.0.1" | "[::1]"));
    ensure!(
        url.username().is_empty()
            && url.password().is_none()
            && (url.scheme() == "https" || (local && url.scheme() == "http")),
        "HTTPS required (except loopback)"
    );
    Ok(())
}

pub struct Net(Client);
impl Net {
    pub fn new() -> Result<Self> {
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(18))
            .timeout(Duration::from_secs(900))
            .user_agent(concat!("language-sum-manager/", env!("CARGO_PKG_VERSION")))
            .redirect(Policy::custom(|r| {
                if r.previous().len() >= 8
                    || validate(r.url()).is_err()
                    || (r.url().scheme() == "http"
                        && r.previous().iter().any(|u| u.scheme() == "https"))
                {
                    r.error("unsafe redirect or too many redirects")
                } else {
                    r.follow()
                }
            }))
            .build()?;
        Ok(Self(client))
    }
    pub fn get(&self, address: &str) -> Result<Response> {
        self.request(address, Duration::from_secs(900))
    }
    fn request(&self, address: &str, timeout: Duration) -> Result<Response> {
        let url = Url::parse(address)?;
        validate(&url)?;
        let mut req = self.0.get(url.clone()).timeout(timeout);
        if url.origin().ascii_serialization() == "https://api.github.com"
            && url.path().starts_with("/repos/")
            && let Ok(token) = env::var("GITHUB_TOKEN")
            && !token.is_empty()
        {
            req = req.bearer_auth(token);
        }
        let r = req.send().map_err(|e| e.without_url())?;
        ensure!(
            r.status().is_success(),
            "HTTP {} from {}{}",
            r.status(),
            url.host_str().unwrap_or(""),
            url.path()
        );
        Ok(r)
    }
    pub fn text(&self, url: &str) -> Result<String> {
        let mut s = String::new();
        const LIMIT: u64 = 64 * 1024 * 1024;
        self.get(url)?.take(LIMIT + 1).read_to_string(&mut s)?;
        ensure!(s.len() <= LIMIT as usize, "metadata too large");
        Ok(s)
    }
    pub fn json(&self, url: &str) -> Result<Value> {
        serde_json::from_str(&self.text(url)?).context("unexpected JSON from publisher")
    }
    pub fn download(&self, url: &str, file: &mut impl Write) -> Result<String> {
        // Large SDK bundles can take more than 15 minutes on a slow connection.
        let mut response = self.request(url, Duration::from_secs(3600))?;
        let expected_length = response.content_length();
        let mut hash = Sha256::new();
        let mut total = 0u64;
        let mut buf = [0; 65536];
        loop {
            let n = response.read(&mut buf)?;
            if n == 0 {
                break;
            }
            total += n as u64;
            ensure!(total <= 4 << 30, "download exceeds 4 GiB");
            hash.update(&buf[..n]);
            file.write_all(&buf[..n])?;
        }
        ensure!(
            total > 0 && expected_length.is_none_or(|n| n == total),
            "empty or incomplete download"
        );
        file.flush()?;
        Ok(hex::encode(hash.finalize()))
    }
}
