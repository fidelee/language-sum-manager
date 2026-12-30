use crate::{
    github,
    net::Net,
    registry::{Release, Target, Tool},
};
use anyhow::{Context, Result, bail};
use regex::Regex;
use reqwest::Url;
use scraper::{Html, Selector};
use serde_json::Value;

pub fn fixed(tool: &Tool, t: Target) -> Vec<Release> {
    if tool.id == "rustup" {
        let triple = t.triple();
        return std::iter::once(&tool.source)
            .chain(&tool.extra)
            .filter(|s| s.contains(&triple))
            .map(|s| Release::new("latest", s))
            .collect();
    }
    if matches!(tool.id.as_str(), "cygwin" | "msys2") && (t.os != "windows" || t.arm) {
        return vec![];
    }
    vec![Release::new("latest", &tool.source)]
}
fn items(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}
fn string(value: &Value) -> &str {
    value.as_str().unwrap_or("")
}

pub fn structured(id: &str, data: &Value, t: Target) -> Result<Vec<Release>> {
    let mut out = vec![];
    let cpu = t.short();
    let arch = t.arch();
    let win = t.os == "windows";
    let ext = if win { "zip" } else { "tar.gz" };
    match id {
        "cangjie" => return github::parse(data, id, t),
        "pypy" => {
            let platform = t.os_name("darwin", "linux", "win64");
            let architecture = t.os_name(cpu, t.cpu("x64", "aarch64"), cpu);
            for r in items(data) {
                if !string(&r["python_version"]).starts_with("3.") || (win && t.arm) {
                    continue;
                }
                for f in items(&r["files"]) {
                    if f["arch"] == architecture && f["platform"] == platform {
                        let mut row =
                            Release::new(string(&r["pypy_version"]), string(&f["download_url"]));
                        row.prerelease |= r["stable"] != true;
                        out.push(row);
                    }
                }
            }
        }
        "node" => {
            for r in items(data) {
                let version = string(&r["version"]);
                let platform = t.os_name("darwin", "linux", "win");
                let required = t.os_name("osx", "linux", "win");
                let suffix = t.os_name("-tar", "", "-zip");
                let file = format!("{required}-{cpu}{suffix}");
                if items(&r["files"]).any(|s| s == &file) {
                    out.push(Release::new(version.trim_start_matches('v'),
                    format!("https://nodejs.org/dist/{version}/node-{version}-{platform}-{cpu}.{ext}")));
                }
            }
        }
        "go" => {
            for r in items(data) {
                for f in items(&r["files"]) {
                    if f["os"] == t.os_name("darwin", "linux", "windows")
                        && f["arch"] == t.cpu("amd64", "arm64")
                        && f["kind"] == "archive"
                    {
                        let filename = string(&f["filename"]);
                        out.push(
                            Release::new(
                                string(&r["version"]).trim_start_matches("go"),
                                format!("https://go.dev/dl/{filename}"),
                            )
                            .checked(f["sha256"].as_str()),
                        );
                    }
                }
            }
        }
        "jdk" | "nik" | "gradle" => {
            for r in items(data) {
                if r["snapshot"] == true || r["broken"] == true || r["nightly"] == true {
                    continue;
                }
                let v = string(&r["version"]);
                let mut release = Release::new(v, string(&r["downloadUrl"])).checked(
                    r["sha256"]
                        .as_str()
                        .or_else(|| r["checksum"].as_str().filter(|s| s.len() == 64)),
                );
                if id == "nik" {
                    release.version = format!("nik-{v}");
                    release.prerelease = true;
                }
                out.push(release);
            }
        }
        "flutter" => {
            for r in items(&data["releases"]) {
                if r["dart_sdk_arch"].as_str().unwrap_or("x64") != cpu {
                    continue;
                }
                let mut release = Release::new(
                    string(&r["version"]),
                    format!("{}/{}", string(&data["base_url"]), string(&r["archive"])),
                )
                .checked(r["sha256"].as_str());
                release.prerelease = r["channel"] != "stable";
                out.push(release);
            }
        }
        "julia" | "zig" => {
            for (v, r) in data.as_object().context("expected version map")? {
                if id == "zig" {
                    let a = &r[format!("{arch}-{}", t.os)];
                    if let Some(url) = a["tarball"].as_str() {
                        out.push(
                            Release::new(r["version"].as_str().unwrap_or(v), url)
                                .checked(a["shasum"].as_str()),
                        );
                    }
                } else {
                    for f in items(&r["files"]) {
                        if f["kind"] == "archive"
                            && f["arch"] == arch
                            && f["os"] == t.os_name("mac", "linux", "winnt")
                            && f["extension"] == ext
                            && !string(&f["triplet"]).contains("musl")
                        {
                            out.push(
                                Release::new(v, string(&f["url"])).checked(f["sha256"].as_str()),
                            );
                        }
                    }
                }
            }
        }
        "dotnet" => {
            for r in items(&data["releases"]) {
                for sdk in items(&r["sdks"]).chain(std::iter::once(&r["sdk"])) {
                    let rid = format!("{}-{cpu}", t.os_name("osx", "linux", "win"));
                    for f in items(&sdk["files"]) {
                        if f["rid"] == rid && string(&f["url"]).ends_with(ext) {
                            out.push(Release::new(string(&sdk["version"]), string(&f["url"])));
                        }
                    }
                }
            }
        }
        "vscode" => {
            for r in items(data) {
                let v = string(r);
                let platform = t.os_name(
                    t.cpu("darwin", "darwin-arm64"),
                    t.cpu("linux-x64", "linux-arm64"),
                    t.cpu("win32-x64-archive", "win32-arm64-archive"),
                );
                let mut release = Release::new(
                    v,
                    format!("https://update.code.visualstudio.com/{v}/{platform}/stable"),
                );
                release.filename = Some(format!("vscode.{}", t.os_name("zip", "tar.gz", "zip")));
                out.push(release);
            }
        }
        "moonbit" => {
            for r in items(&data["releases"]) {
                let platform = t.os_name("apple-darwin", "unknown-linux", "pc-windows");
                let triple = format!("{arch}-{platform}");
                if !items(&r["targets"]).any(|a| a == &triple) {
                    continue;
                }
                let version = string(&r["version"]);
                let tag = format!("v{}", version.replace('+', "%2B"));
                let base = format!(
                    "https://github.com/chawyehsu/moonbit-binaries/releases/download/{tag}"
                );
                let legacy = r["layoutVersion1"] == true;
                let target = if legacy {
                    format!(
                        "{}-{}",
                        t.os_name("darwin", "linux", "win"),
                        if t.arm && t.os == "linux" {
                            "aarch64"
                        } else {
                            cpu
                        }
                    )
                } else {
                    triple
                };
                let mut release =
                    Release::new(version, format!("{base}/moonbit-{tag}-{target}.{ext}"));
                let suffix = if legacy { "" } else { "-universal" };
                release.core = Some(format!("{base}/moonbit-core-{tag}{suffix}.zip"));
                out.push(release);
            }
        }
        _ => bail!("unknown JSON service {id}"),
    }
    Ok(out)
}

fn row_digest(el: scraper::ElementRef<'_>) -> Option<&str> {
    el.ancestors()
        .filter_map(scraper::ElementRef::wrap)
        .find(|a| a.value().name() == "tr")
        .and_then(|tr| {
            tr.text()
                .map(str::trim)
                .find(|s| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit()))
        })
}

pub fn html(id: &str, base: &str, body: &str, t: Target) -> Result<Vec<Release>> {
    let mut rows = vec![];
    let page = Html::parse_document(body);
    let select = Selector::parse("a[href]").expect("constant selector");
    let root = Url::parse(base)?;
    let version = Regex::new(r"(\d+(?:\.\d+)+[0-9A-Za-z_.+-]*)")?;
    let android = Regex::new(
        r"^commandlinetools-(win|linux|mac)(?:_(x86_64|arm64))?(?:-([0-9]+))?_latest\.zip$",
    )?;
    let numeric = Regex::new(r"^\d+(?:\.\d+)+(?:-[a-zA-Z0-9.-]+)?$")?;
    for el in page.select(&select) {
        let Some(href) = el.attr("href") else {
            continue;
        };
        let Ok(url) = root.join(href) else {
            continue;
        };
        let Some(name) = url.path().trim_end_matches('/').rsplit('/').next() else {
            continue;
        };
        match id {
            "maven" | "groovy" | "dlang" if href.ends_with('/') && numeric.is_match(name) => {
                let file = match id {
                    "maven" => format!("binaries/apache-maven-{name}-bin.zip"),
                    "groovy" => format!("distribution/apache-groovy-binary-{name}.zip"),
                    _ => format!(
                        "dmd.{name}.{}",
                        t.os_name("osx.tar.xz", "linux.tar.xz", "windows.zip")
                    ),
                };
                rows.push(Release::new(name, url.join(&file)?.to_string()));
            }
            "php"
                if name.starts_with("php-")
                    && name.ends_with("-x64.zip")
                    && !["-nts-", "-devel-", "-test-", "-debug-"]
                        .iter()
                        .any(|x| name.contains(x)) =>
            {
                if let Some(v) = name.split('-').nth(1) {
                    let digest = row_digest(el);
                    rows.push(Release::new(v, url.as_str()).checked(digest));
                }
            }
            "miniconda" => {
                let os = t.os_name("MacOSX", "Linux", "Windows");
                let arch = t.os_name(t.cpu("x86_64", "arm64"), t.arch(), t.arch());
                let ext = t.os_name("sh", "sh", "exe");
                let suffix = format!("-{os}-{arch}.{ext}");
                if let Some(v) = name
                    .strip_prefix("Miniconda3-")
                    .and_then(|s| s.strip_suffix(&suffix))
                {
                    let digest = row_digest(el);
                    rows.push(Release::new(v, url.as_str()).checked(digest));
                }
            }
            "sdkmanager" => {
                if let Some(c) = android.captures(name)
                    && &c[1] == t.os_name("mac", "linux", "win")
                    && c.get(2)
                        .is_none_or(|a| a.as_str() == t.cpu("x86_64", "arm64"))
                {
                    rows.push(Release::new(
                        c.get(3).map_or("latest", |v| v.as_str()),
                        url.as_str(),
                    ));
                }
            }
            "html"
                if [".tar.gz", ".tar.xz", ".zip", ".tgz"]
                    .iter()
                    .any(|x| name.ends_with(x)) =>
            {
                if let Some(v) = version.find(
                    name.split(".tar")
                        .next()
                        .unwrap_or(name)
                        .trim_end_matches(".zip")
                        .trim_end_matches(".tgz"),
                ) {
                    rows.push(Release::new(v.as_str(), url.as_str()));
                }
            }
            _ => {}
        }
    }
    Ok(rows)
}

pub fn kubectl(v: &str, t: Target) -> Release {
    let os = t.os_name("darwin", "linux", "windows");
    let arch = t.cpu("amd64", "arm64");
    let ext = if t.os == "windows" { ".exe" } else { "" };
    Release::new(
        v,
        format!("https://dl.k8s.io/release/v{v}/bin/{os}/{arch}/kubectl{ext}"),
    )
}

pub fn fetch(tool: &Tool, net: &Net, t: Target) -> Result<Vec<Release>> {
    let s = &tool.source;
    let id = tool.id.as_str();
    if tool.kind == "html" {
        return html("html", s, &net.text(s)?, t);
    }
    match id {
        "pypy" => {
            let mut rows = structured(id, &net.json(s)?, t)?;
            let page = net.text(&tool.extra[0])?;
            let entries = Regex::new(r"(?m)\b([A-Fa-f0-9]{64})[ \t]+\*?([a-zA-Z0-9._+-]+)")?;
            let hashes = entries
                .captures_iter(&page)
                .map(|m| (m[2].to_owned(), m[1].to_owned()))
                .collect::<std::collections::HashMap<_, _>>();
            for row in &mut rows {
                row.sha256 = row
                    .url
                    .rsplit('/')
                    .next()
                    .and_then(|file| hashes.get(file))
                    .cloned();
            }
            Ok(rows)
        }
        "php" => {
            let url = &tool.extra[0];
            html(id, url, &net.text(url)?, t)
        }
        "maven" | "groovy" | "dlang" | "miniconda" | "sdkmanager" => {
            let mut rows = vec![];
            for url in std::iter::once(s).chain(&tool.extra) {
                rows.extend(html(id, url, &net.text(url)?, t)?);
            }
            Ok(rows)
        }
        "kubectl" => {
            let stable = net.text(s)?;
            let stable = stable.trim().trim_start_matches('v');
            let mut rows = vec![kubectl(stable, t)];
            if let Ok(body) = net.text("https://kubernetes.io/releases/patch-releases/") {
                for v in Regex::new(r"\b1\.[0-9]{1,2}\.[0-9]+\b")?.find_iter(&body) {
                    if crate::registry::compare(v.as_str(), stable).is_lt() {
                        rows.push(kubectl(v.as_str(), t));
                    }
                }
            }
            Ok(rows)
        }
        "flutter" => {
            let url = t.os_name(&tool.extra[0], s, &tool.extra[1]);
            structured(id, &net.json(url)?, t)
        }
        "jdk" => {
            let args = format!(
                "?os={}&arch={}&bitness=64&package-type={}",
                t.os,
                t.cpu("x86", "arm"),
                t.os_name("tar.gz", "tar.gz", "zip")
            );
            let mut rows = structured(id, &net.json(&format!("{s}{args}&bundle-type=jdk"))?, t)?;
            if let Ok(data) = net.json(&format!("https://api.bell-sw.com/v1/nik/releases/{args}")) {
                rows.extend(structured("nik", &data, t)?);
            }
            Ok(rows)
        }
        "dotnet" => {
            let data = net.json(s)?;
            let mut rows = vec![];
            for channel in items(&data["releases-index"]) {
                if let Some(url) = channel["releases.json"].as_str()
                    && let Ok(page) = net.json(url)
                {
                    rows.extend(structured(id, &page, t)?);
                }
            }
            Ok(rows)
        }
        _ => structured(id, &net.json(s)?, t),
    }
}
