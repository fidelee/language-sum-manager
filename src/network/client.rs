use crate::tui::progress::{self, Transfer};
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
    io::{Read, Seek, Write},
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

fn redirect_policy() -> Policy {
    Policy::custom(|r| {
        if r.previous().len() >= 8
            || validate(r.url()).is_err()
            || (r.url().scheme() == "http" && r.previous().iter().any(|u| u.scheme() == "https"))
        {
            r.error("unsafe redirect or too many redirects")
        } else {
            r.follow()
        }
    })
}

fn token(url: &Url) -> Option<String> {
    if url.origin().ascii_serialization() == "https://api.github.com"
        && url.path().starts_with("/repos/")
    {
        return env::var("GITHUB_TOKEN").ok().filter(|s| !s.is_empty());
    }
    None
}

fn check(status: reqwest::StatusCode, url: &Url) -> Result<()> {
    ensure!(
        status.is_success(),
        "HTTP {} from {}{}",
        status,
        url.host_str().unwrap_or(""),
        url.path()
    );
    Ok(())
}

pub struct Net {
    client: Client,
    pub config: super::config::Config,
}
impl Net {
    pub fn new(store: &crate::storage::state::Store) -> Result<Self> {
        let config = super::config::Config::load(store)?;
        let mut client = Client::builder();
        if let Some(proxy) = &config.proxy {
            client = client.proxy(reqwest::Proxy::all(proxy)?);
        }
        let client = client
            .connect_timeout(Duration::from_secs(18))
            .timeout(Duration::from_secs(900))
            .user_agent(concat!("language-sum-manager/", env!("CARGO_PKG_VERSION")))
            .redirect(redirect_policy())
            .build()?;
        Ok(Self { client, config })
    }
    pub fn get(&self, address: &str) -> Result<Response> {
        self.get_with_timeout(address, None)
    }
    fn get_with_timeout(&self, address: &str, timeout: Option<Duration>) -> Result<Response> {
        let url = Url::parse(address)?;
        validate(&url)?;
        let mut req = self.client.get(self.config.route(&url)?);
        if let Some(token) = token(&url) {
            req = req.bearer_auth(token);
        }
        if let Some(limit) = timeout {
            req = req.timeout(limit);
        }
        let r = req.send().map_err(|e| e.without_url())?;
        check(r.status(), &url)?;
        Ok(r)
    }
    pub fn text(&self, url: &str) -> Result<String> {
        Self::metadata(self.get(url)?)
    }
    fn metadata(response: Response) -> Result<String> {
        let mut s = String::new();
        const LIMIT: u64 = 64 * 1024 * 1024;
        response.take(LIMIT + 1).read_to_string(&mut s)?;
        ensure!(s.len() <= LIMIT as usize, "metadata too large");
        Ok(s)
    }
    pub fn json(&self, url: &str) -> Result<Value> {
        serde_json::from_str(&self.text(url)?).context("unexpected JSON from publisher")
    }
    pub fn json_timeout(&self, url: &str, timeout: Duration) -> Result<Value> {
        let body = Self::metadata(self.get_with_timeout(url, Some(timeout))?)?;
        serde_json::from_str(&body).context("unexpected JSON from publisher")
    }
    pub fn download(
        &self,
        address: &str,
        name: &str,
        file: &mut tempfile::NamedTempFile,
    ) -> Result<String> {
        let url = Url::parse(address)?;
        validate(&url)?;
        let stats = Transfer::default();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        runtime.block_on(progress::track(name, &stats, async {
            // A stalled body read must not block terminal input or keep a temporary file open.
            let mut client = reqwest::Client::builder();
            if let Some(proxy) = &self.config.proxy {
                client = client.proxy(reqwest::Proxy::all(proxy)?);
            }
            let client = client
                .connect_timeout(Duration::from_secs(18))
                .timeout(Duration::from_secs(3600))
                .user_agent(concat!("language-sum-manager/", env!("CARGO_PKG_VERSION")))
                .redirect(redirect_policy())
                .build()?;
            let mut req = client.get(self.config.route(&url)?);
            if let Some(token) = token(&url) {
                req = req.bearer_auth(token);
            }
            let file = file.as_file_mut();
            let mut retries = 0;
            loop {
                match download_once(&req, &url, file, &stats, self.config.threads).await {
                    Err(e) if e.is::<IncompleteBody>() && retries < 2 => {}
                    result => return result,
                }
                // A fresh GET may return a different object. Discard the entire previous attempt.
                file.set_len(0)?;
                file.rewind()?;
                stats.bytes.set(0);
                stats.total.set(None);
                retries += 1;
                tokio::time::sleep(Duration::from_millis(250 * retries)).await;
            }
        }))
    }
}

// Only interrupted response bodies are retryable. HTTP, validation and disk errors
// must propagate without another request, even if they occur inside a range task.
#[derive(Debug)]
struct IncompleteBody;

impl std::fmt::Display for IncompleteBody {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("incomplete download")
    }
}

async fn read_body(
    mut response: reqwest::Response,
    expected: Option<u64>,
    mut consume: impl FnMut(&[u8]) -> Result<()>,
) -> Result<()> {
    let mut total = 0u64;
    while let Some(buf) = response
        .chunk()
        .await
        .map_err(|e| e.without_url())
        .context(IncompleteBody)?
    {
        total += buf.len() as u64;
        ensure!(total <= 4 << 30, "download exceeds 4 GiB");
        ensure!(expected.is_none_or(|n| total <= n), "oversized response");
        consume(&buf)?;
    }
    ensure!(expected.is_none_or(|n| total == n), IncompleteBody);
    ensure!(total > 0, "empty download");
    Ok(())
}

// A peer may close a reused connection before returning any headers.
// Retry transport errors only. The caller validates every HTTP response.
async fn send_get(request: &reqwest::RequestBuilder) -> Result<reqwest::Response> {
    let mut retries = 0;
    loop {
        let result = request
            .try_clone()
            .context("cannot clone download request")?
            .send()
            .await;
        match result {
            Err(e) if retries < 3 && !e.is_redirect() && (e.is_request() || e.is_timeout()) => {
                retries += 1;
                tokio::time::sleep(Duration::from_millis(250 * retries)).await;
            }
            other => return Ok(other.map_err(|e| e.without_url())?),
        }
    }
}

async fn download_once(
    request: &reqwest::RequestBuilder,
    url: &Url,
    file: &mut impl Write,
    stats: &Transfer,
    threads: usize,
) -> Result<String> {
    let response = send_get(request).await?;
    check(response.status(), url)?;
    let length = response.content_length();
    stats.total.set(length);
    ensure!(
        length.is_none_or(|n| n <= 4 << 30),
        "download exceeds 4 GiB"
    );
    let mut hash = Sha256::new();
    let mut write = |part: &[u8]| -> Result<()> {
        file.write_all(part)?;
        hash.update(part);
        stats.bytes.set(stats.bytes.get() + part.len() as u64);
        Ok(())
    };
    let validator = response
        .headers()
        .get("etag")
        .filter(|v| {
            let bytes = v.as_bytes();
            bytes.len() >= 2 && bytes.first() == Some(&b'"') && bytes.last() == Some(&b'"')
        })
        .cloned();
    if let (Some(size), Some(tag)) = (length, validator)
        && response
            .headers()
            .get("accept-ranges")
            .is_some_and(|v| v == "bytes")
    {
        if threads <= 1
            || size <= PART_SIZE
            || !ranges(request, &tag, size, threads, &mut write).await?
        {
            resume_body(request, response, &tag, size, &mut write).await?;
        }
    } else {
        read_body(response, length, write).await?;
    }
    file.flush()?;
    Ok(hex::encode(hash.finalize()))
}

fn validate_range(
    response: &reqwest::Response,
    tag: &reqwest::header::HeaderValue,
    start: u64,
    end: u64,
    size: u64,
) -> Result<()> {
    let expected = format!("bytes {start}-{end}/{size}");
    ensure!(
        response.status() == reqwest::StatusCode::PARTIAL_CONTENT
            && response
                .headers()
                .get("content-range")
                .is_some_and(|v| v == expected.as_str())
            && response.headers().get("etag") == Some(tag),
        "unexpected range response"
    );
    Ok(())
}

// Keep the digest and file cursor together. Never append a replacement object.
async fn resume_body(
    request: &reqwest::RequestBuilder,
    mut response: reqwest::Response,
    tag: &reqwest::header::HeaderValue,
    size: u64,
    mut consume: impl FnMut(&[u8]) -> Result<()>,
) -> Result<()> {
    let mut offset = 0;
    let mut end = size;
    let mut interruptions = 0;
    let mut stalled = 0;
    loop {
        let before = offset;
        let result = read_body(response, Some(end - offset), |chunk| {
            consume(chunk)?;
            offset += chunk.len() as u64;
            Ok(())
        })
        .await;
        match result {
            Ok(()) if offset == size => return Ok(()),
            Ok(()) => stalled = 0,
            Err(e) if e.is::<IncompleteBody>() && offset > 0 && offset < size => {
                stalled = if offset == before { stalled + 1 } else { 0 };
                interruptions += 1;
                if stalled > 3 || interruptions > 64 {
                    return Err(e);
                }
                tokio::time::sleep(Duration::from_millis(250)).await;
            }
            Err(e) => return Err(e),
        }
        // Limit each resumed request so a large SDK can survive short-lived connections.
        end = size.min(offset + 16 * 1024 * 1024);
        let range = if end == size {
            format!("bytes={offset}-")
        } else {
            format!("bytes={offset}-{}", end - 1)
        };
        let resume = request
            .try_clone()
            .context("cannot clone download request")?
            .header("Range", range)
            .header("If-Range", tag.clone());
        response = send_get(&resume).await?;
        if response.status() == reqwest::StatusCode::OK {
            // Range ignored or the validator changed. Restart with a clean file.
            return Err(anyhow::anyhow!(IncompleteBody));
        }
        validate_range(&response, tag, offset, end - 1, size)?;
    }
}

const PART_SIZE: u64 = 2 * 1024 * 1024;

/// Bound outstanding memory to threads × 2 MiB. A server that ignores Range
/// on the first batch can still use the original, unmodified full response.
async fn ranges(
    request: &reqwest::RequestBuilder,
    tag: &reqwest::header::HeaderValue,
    size: u64,
    threads: usize,
    mut consume: impl FnMut(&[u8]) -> Result<()>,
) -> Result<bool> {
    let mut offset = 0;
    while offset < size {
        let mut tasks = tokio::task::JoinSet::new();
        for i in 0..threads {
            let start = offset + PART_SIZE * i as u64;
            if start >= size {
                break;
            }
            let end = (start + PART_SIZE).min(size) - 1;
            let part = request
                .try_clone()
                .context("cannot clone range request")?
                .header("Range", format!("bytes={start}-{end}"))
                .header("If-Range", tag.clone());
            let etag = tag.clone();
            tasks.spawn(async move {
                let len = (end - start + 1) as usize;
                let mut data = Vec::with_capacity(len);
                let mut retries = 0;
                loop {
                    let r = send_get(&part).await?;
                    validate_range(&r, &etag, start, end, size)?;
                    let result = read_body(r, Some(len as u64), |chunk| {
                        data.extend_from_slice(chunk);
                        Ok(())
                    })
                    .await;
                    match result {
                        Err(e) if e.is::<IncompleteBody>() && retries < 3 => {
                            retries += 1;
                            data.clear();
                            tokio::time::sleep(Duration::from_millis(250 * retries)).await;
                        }
                        other => {
                            other?;
                            break;
                        }
                    }
                }
                Ok::<_, anyhow::Error>((start, data))
            });
        }
        let mut parts = Vec::new();
        while let Some(result) = tasks.join_next().await {
            match result? {
                Err(_) if offset == 0 => return Ok(false),
                part => parts.push(part?),
            }
        }
        parts.sort_by_key(|(n, _)| *n);
        for (start, bytes) in parts {
            ensure!(start == offset, "non-contiguous download");
            consume(&bytes)?;
            offset += bytes.len() as u64;
        }
    }
    Ok(true)
}
