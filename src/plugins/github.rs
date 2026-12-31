//! Match binary assets by project, OS and CPU. Never use a source archive as a fallback.
use crate::{
    network::client::Net,
    plugins::registry::{Release, Target, Tool},
    storage::state::component,
};
use anyhow::{Result, ensure};
use serde_json::Value;

fn score(id: &str, raw: &str, t: Target) -> Option<i32> {
    let s = raw.to_ascii_lowercase();
    let has = |keys: &[&str]| keys.iter().any(|k| s.contains(k));
    let end = |keys: &[&str]| keys.iter().any(|k| s.ends_with(k));
    if has(&[
        "checksum",
        "sha256",
        "sha512",
        "sbom",
        "-src.",
        "-source.",
        "-debug",
        "-symbols",
        "-docs.",
        "-profile",
        "-sanitizer",
        "-ohos-",
        "-ios-",
        "-android",
        "-c-api",
        "-plugin-",
        "-runtime-only",
        "denort-",
        "-browser",
        "macos10.10",
        "-static.",
        "_static.",
        "-dev.zip",
        "-armv",
        "-i686",
        "-386",
        "-x86-",
    ]) || end(&[
        ".deb",
        ".rpm",
        ".msi",
        ".sig",
        ".asc",
        ".dmg",
        ".pkg",
        ".appimage",
        ".txt",
        ".pdb",
        ".debug",
        ".json",
        ".toml",
        ".md",
        ".wasm",
        ".dwarf",
        ".zsync",
        ".apk",
        ".html",
        ".7z",
        ".vsix",
        ".minisig",
        ".pem",
        ".js",
        ".ts",
        ".bsdiff",
        ".nupkg",
        ".sh",
        ".sigstore",
        ".sha1",
        ".sha",
        ".map",
        ".patch",
        ".crt",
        ".h",
        ".png",
    ]) {
        return None;
    }
    let zipped = s.ends_with(".zip");
    match id {
        "gsudo" => return (t.os == "windows" && s.ends_with("gsudo.portable.zip")).then_some(100),
        "git-win" => {
            return (t.os == "windows"
                && s.starts_with("portablegit-")
                && s.ends_with(".7z.exe")
                && s.contains(t.cpu("-64-bit", "-arm64")))
            .then_some(100);
        }
        "erlang" => {
            return (t.os == "windows" && !t.arm && zipped && s.contains("win64")).then_some(100);
        }
        "clojure" => {
            return (s.starts_with("clojure")
                && if t.os == "windows" {
                    zipped
                } else {
                    s.ends_with(".tar.gz")
                })
            .then_some(100);
        }
        "elixir" => return (s.starts_with("elixir-otp-") && zipped).then_some(100),
        "kotlin"
            if s.strip_prefix("kotlin-compiler-")
                .is_some_and(|rest| rest.as_bytes().first().is_some_and(u8::is_ascii_digit))
                && zipped =>
        {
            return Some(120);
        }
        "scala"
            if (s.starts_with("scala-") || s.starts_with("scala3-"))
                && !has(&["-pc-", "-apple-", "-linux-", "-docs"])
                && if t.os == "windows" {
                    zipped
                } else {
                    end(&[".tgz", ".tar.gz"])
                } =>
        {
            return Some(65);
        }
        "protoc" if !s.starts_with("protoc-") => return None,
        "coursier" if !s.starts_with("cs-") || !s.ends_with("-sdk.zip") => return None,
        "tinymist"
            if !s.starts_with("tinymist-") || has(&["viewer", "docs-tool", "gpu-", "typlite"]) =>
        {
            return None;
        }
        "typst-preview" if !s.starts_with("typst-preview-") => return None,
        "cangjie" if !s.starts_with("cangjie-sdk-") => return None,
        "bazel" if zipped || !s.starts_with("bazel-") => return None,
        "bun" if !s.starts_with("bun-") || !zipped => return None,
        "deno" if !s.starts_with("deno-") || !zipped => return None,
        "wasmedge" if !end(&[".tar.gz", ".zip", ".tar.xz"]) => return None,
        _ => {}
    }
    let mac = has(&["darwin", "apple", "-mac", "_mac", "macos", "osx"]);
    let linux = has(&["linux", "ubuntu"]);
    let windows = !mac
        && !linux
        && (has(&["windows", "-win", "_win", "win64", "mingw64", "msvc"])
            || s.starts_with("win-")
            || (id == "llvm-mingw" && zipped));
    if !match t.os {
        "macos" => mac,
        "windows" => windows,
        _ => linux,
    } {
        return None;
    }
    let arm = has(&["aarch64", "aarch_64", "arm64"]);
    let x86 = has(&["x86_64", "x86-64", "amd64", "x64", "win64", "-64-bit"]);
    let universal =
        has(&["universal"]) || (!x86 && !arm && mac && matches!(id, "ninja" | "neovim"));
    // WasmEdge publishes its Windows x64 runtime ZIPs without a CPU suffix.
    let wasmedge_x64 = id == "wasmedge"
        && s.starts_with("wasmedge-")
        && end(&["-windows.zip", "-windows-msvc.zip"]);
    let implicit_x86 = (wasmedge_x64 || matches!(id, "ninja" | "v" | "neovim" | "served"))
        && !arm
        && !has(&["32-bit", "win32.zip", "armhf"]);
    if !(universal
        || if t.arm {
            arm
        } else {
            !arm && (x86 || implicit_x86)
        })
    {
        return None;
    }
    let mut score = if universal { 70 } else { 85 };
    if s.contains("musl") {
        score -= 5;
    }
    if s.contains("nojdk") || s.ends_with(".tar.gz") {
        score += 3;
    }
    if id == "bun" && s.contains("baseline") {
        score += 1;
    }
    if id == "tree-sitter" && s.ends_with(".gz") {
        score += 4;
    }
    if id == "llvm-mingw" && s.contains("ucrt") {
        score += 1;
    }
    Some(score)
}

pub fn parse(data: &Value, id: &str, t: Target) -> Result<Vec<Release>> {
    let mut rows = vec![];
    let entries = data
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("expected a release array for {id}"))?;
    for r in entries {
        if r["draft"] == true {
            continue;
        }
        let Some(tag) = r["tag_name"].as_str() else {
            continue;
        };
        let version = tag
            .trim_start_matches("bun-")
            .trim_start_matches("OTP-")
            .trim_start_matches("dev-")
            .trim_start_matches('v');
        if let Some((_, a)) = r["assets"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|a| {
                let n = a["name"].as_str()?;
                let url = a["browser_download_url"].as_str()?;
                if !url.starts_with("https://") {
                    return None;
                }
                score(id, n, t).map(|s| (s, a))
            })
            .max_by_key(|(s, _)| *s)
        {
            let mut release =
                Release::new(version, a["browser_download_url"].as_str().unwrap_or(""))
                    .checked(a["digest"].as_str().and_then(|v| v.strip_prefix("sha256:")));
            release.prerelease |= r["prerelease"] == true || tag.starts_with("dev-");
            release.filename = a["name"].as_str().map(str::to_string);
            rows.push(release);
        }
    }
    Ok(rows)
}

pub fn repo(net: &Net, source: &str, id: &str, target: Target) -> Result<Vec<Release>> {
    let tokens = source.split('/').collect::<Vec<_>>();
    ensure!(tokens.len() == 2, "expected owner/repo");
    for part in tokens {
        component(part)?;
    }
    let mut all = vec![];
    let mut pages = std::collections::HashSet::new();
    for page in 1.. {
        let url =
            format!("https://api.github.com/repos/{source}/releases?per_page=100&page={page}");
        let data = match net.json(&url) {
            Ok(v) => v,
            Err(e) if !all.is_empty() => {
                eprintln!("warning: {source} page {page}: {e}");
                break;
            }
            Err(e) => {
                eprintln!("warning: {e}. Checking recent releases on github.com");
                let fallback = recent(net, source, id, target)?;
                if fallback.is_empty() {
                    return Err(e);
                }
                return Ok(fallback);
            }
        };
        // Stop if a proxy returns the same page again instead of advancing.
        if let Some(first) = data[0]["id"].as_u64()
            && !pages.insert(first)
        {
            break;
        }
        all.extend(parse(&data, id, target)?);
        if data.as_array().is_none_or(|v| v.len() < 100) {
            break;
        }
    }
    if all.iter().all(|r| r.prerelease)
        && let Ok(latest) = recent(net, source, id, target)
    {
        all.extend(latest);
    }
    Ok(all)
}

pub fn fetch(tool: &Tool, net: &Net, t: Target) -> Result<Vec<Release>> {
    if t.os != "windows" && matches!(tool.id.as_str(), "git-win" | "gsudo") {
        return Ok(Vec::new());
    }
    let mut all = repo(net, &tool.source, &tool.id, t)?;
    for extra in &tool.extra {
        if tool.id == "coursier" && (!all.is_empty() || !t.arm || t.os != "macos") {
            continue;
        }
        match repo(net, extra, &tool.id, t) {
            Ok(rows) => all.extend(rows),
            Err(e) if !all.is_empty() => eprintln!("warning: {extra}: {e}"),
            Err(e) => return Err(e),
        }
    }
    Ok(all)
}

/// Public release pages are also usable when the JSON API quota is exhausted.
/// Accept links from the exact repository and tag, and bind each digest to its row.
pub fn page_assets(body: &str, repo: &str, tag: &str) -> Value {
    use scraper::{Html, Selector};
    use serde_json::json;
    let tree = Html::parse_fragment(body);
    let links = Selector::parse("a[href]").expect("link selector");
    let rows = Selector::parse("li").expect("row selector");
    let prefix = format!("/{repo}/releases/download/{tag}/");
    let sha = regex::Regex::new(r"sha256:[A-Fa-f0-9]{64}").expect("digest format");
    let mut assets = vec![];
    for row in tree.select(&rows) {
        for link in row.select(&links) {
            let Some(href) = link.attr("href") else {
                continue;
            };
            let Some(name) = href.strip_prefix(&prefix) else {
                continue;
            };
            if name.contains(['/', '?', '#']) {
                continue;
            }
            let text = row.text().collect::<String>();
            let digest = sha.find(&text).map(|m| m.as_str());
            assets.push(json!({"name":name,"browser_download_url":format!("https://github.com{href}"),"digest":digest}));
        }
    }
    json!([{"tag_name":tag,"assets":assets}])
}

pub fn by_tag(net: &Net, repo: &str, id: &str, tag: &str, t: Target) -> Result<Vec<Release>> {
    component(tag)?;
    let page = net.text(&format!(
        "https://github.com/{repo}/releases/expanded_assets/{tag}"
    ))?;
    parse(&page_assets(&page, repo, tag), id, t)
}

fn recent(net: &Net, repo: &str, id: &str, t: Target) -> Result<Vec<Release>> {
    let prefix = format!("/{repo}/releases/tag/");
    let mut rows = Vec::new();
    let mut latest_tag = None;
    if let Ok(latest) = net.get(&format!("https://github.com/{repo}/releases/latest"))
        && let Some(tag) = latest.url().path().strip_prefix(&prefix)
        && let Ok(batch) = by_tag(net, repo, id, tag, t)
        && !batch.is_empty()
    {
        rows = batch;
        latest_tag = Some(tag.to_owned());
    }
    // A single cached release makes the switch menu unusable until the cache expires.
    // Keep the usable latest build even if the feed is temporarily unavailable.
    let feed = match net.text(&format!("https://github.com/{repo}/releases.atom")) {
        Ok(feed) => feed,
        Err(_) if !rows.is_empty() => return Ok(rows),
        Err(error) => return Err(error),
    };
    append_recent(&feed, repo, latest_tag.as_deref(), &mut rows, |tag| {
        by_tag(net, repo, id, tag, t)
    })?;
    Ok(rows)
}

fn append_recent(
    feed: &str,
    repo: &str,
    latest_tag: Option<&str>,
    rows: &mut Vec<Release>,
    mut fetch: impl FnMut(&str) -> Result<Vec<Release>>,
) -> Result<()> {
    let prefix = regex::escape(&format!("https://github.com/{repo}/releases/tag/"));
    let links = regex::Regex::new(&format!(r#"href="{prefix}([a-zA-Z0-9_.+-]+)""#))?;
    let mut seen = std::collections::HashSet::new();
    for cap in links.captures_iter(feed).take(10) {
        let tag = &cap[1];
        if Some(tag) == latest_tag || !seen.insert(tag.to_owned()) {
            continue;
        }
        if let Ok(batch) = fetch(tag) {
            for row in batch {
                // Rolling aliases such as Neovim's "stable" can point at the
                // identical archive as a numbered tag on the same page.
                let duplicate = rows.iter().any(|r| {
                    r.version == row.version || (row.sha256.is_some() && r.sha256 == row.sha256)
                });
                if !duplicate {
                    rows.push(row);
                }
            }
            if rows.iter().filter(|r| !r.prerelease).count() >= 2 {
                break;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rate_limit_fallback_keeps_latest_and_finds_an_older_stable_build() {
        let feed = r#"
            <link href="https://github.com/other/tool/releases/tag/v4"/>
            <link href="https://github.com/a/tool/releases/tag/v3"/>
            <link href="https://github.com/a/tool/releases/tag/stable"/>
            <link href="https://github.com/a/tool/releases/tag/v2-rc1"/>
            <link href="https://github.com/a/tool/releases/tag/v2-rc1"/>
            <link href="https://github.com/a/tool/releases/tag/v2"/>
            <link href="https://github.com/a/tool/releases/tag/v1"/>
            <link href="https://github.com/a/tool/releases/tag/v0"/>"#;
        let mut tags = vec![];
        let digest = "a".repeat(64);
        let mut rows = vec![Release::new("3", "https://example.org/3").checked(Some(&digest))];
        append_recent(feed, "a/tool", Some("v3"), &mut rows, |tag| {
            tags.push(tag.to_string());
            if tag == "stable" {
                return Ok(vec![
                    Release::new(tag, "https://example.org/alias").checked(Some(&digest)),
                ]);
            }
            if tag == "v2" {
                anyhow::bail!("unavailable");
            }
            Ok(vec![Release::new(&tag[1..], "https://example.org/file")])
        })
        .unwrap();
        assert_eq!(tags, ["stable", "v2-rc1", "v2", "v1"]);
        assert_eq!(rows[0].version, "3");
        assert_eq!(rows.last().unwrap().version, "1");
    }

    fn selected(id: &str, os: &'static str, arm: bool, files: &[&str]) -> Option<String> {
        let assets = files
            .iter()
            .map(|name| json!({"name": name, "browser_download_url": format!("https://example.org/{name}")}))
            .collect::<Vec<_>>();
        let data = json!([{"tag_name": "v1", "assets": assets}]);
        parse(&data, id, Target { os, arm })
            .unwrap()
            .into_iter()
            .next()?
            .filename
    }

    #[test]
    fn typst_preview_ignores_linux_debug_symbols() {
        let files = ["typst-preview-linux-x64", "typst-preview-linux-x64.debug"];
        assert_eq!(
            selected("typst-preview", "linux", false, &files).as_deref(),
            Some(files[0])
        );
        assert!(selected("typst-preview", "linux", false, &files[1..]).is_none());
    }

    #[test]
    fn garnet_windows_assets_start_with_win() {
        let files = [
            "win-x64-based-readytorun.zip",
            "win-arm64-based-readytorun.zip",
        ];
        for (arm, expected) in [(false, files[0]), (true, files[1])] {
            assert_eq!(
                selected("garnet", "windows", arm, &files).as_deref(),
                Some(expected)
            );
        }
        assert!(selected("garnet", "linux", false, &files).is_none());
    }

    #[test]
    fn wasmedge_windows_runtime_zips_are_x64_only() {
        for name in [
            "WasmEdge-0.19.0-windows.zip",
            "WasmEdge-0.19.0-windows-msvc.zip",
        ] {
            let files = [
                name,
                "WasmEdge-plugin-wasi_nn-ggml-0.19.0-windows_x86_64.zip",
            ];
            assert_eq!(
                selected("wasmedge", "windows", false, &files).as_deref(),
                Some(name)
            );
            assert!(selected("wasmedge", "windows", true, &files).is_none());
        }
        assert!(
            selected(
                "wasmedge",
                "windows",
                false,
                &["WasmEdge-0.19.0-windows-arm64.zip"]
            )
            .is_none()
        );
    }
}
