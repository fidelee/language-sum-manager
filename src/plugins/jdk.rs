//! BellSoft is authoritative. Its GitHub mirror also publishes per-asset digests.
use super::{
    registry::{Release, Target, normalize},
    sources::structured,
};
use crate::storage::state;
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::time::Duration;

const RELEASES: &str = "https://api.github.com/repos/bell-sw/Liberica/releases";
const ASSETS: &str = "https://github.com/bell-sw/Liberica/releases/download/";

/// Match the standard JDK, never a JRE, musl build, lite/full edition or sidecar.
fn github_release(release: &Value, target: Target) -> Option<Release> {
    if release["draft"] == true || release["prerelease"] == true {
        return None;
    }
    let version = release["tag_name"].as_str()?;
    state::component(version).ok()?;
    if !version.as_bytes()[0].is_ascii_digit() {
        return None;
    }
    let cpu = target.cpu("amd64", "aarch64");
    let extension = target.os_name("tar.gz", "tar.gz", "zip");
    let name = format!("bellsoft-jdk{version}-{}-{cpu}.{extension}", target.os);
    let asset = release["assets"]
        .as_array()?
        .iter()
        .find(|a| a["name"] == name)?;
    let url = asset["browser_download_url"].as_str()?;
    let path = url
        .strip_prefix(ASSETS)?
        .replace("%2B", "+")
        .replace("%2b", "+");
    let hash = asset["digest"].as_str()?.strip_prefix("sha256:")?;
    if path != format!("{version}/{name}")
        || hash.len() != 64
        || !hash.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return None;
    }
    let mut row = Release::new(version, url).checked(Some(hash));
    row.filename = Some(name);
    Some(row)
}

pub(super) fn usable(row: &Release) -> bool {
    reqwest::Url::parse(&row.url).is_ok_and(|url| {
        url.scheme() == "https" && url.has_host() && crate::network::client::validate(&url).is_ok()
    })
}

/// The index is sorted newest first. Never turn a pinned build into a major-version request.
pub(crate) fn select(rows: Vec<Release>, version: &str) -> Option<Release> {
    let major = !version.is_empty() && version.bytes().all(|b| b.is_ascii_digit());
    rows.into_iter().find(|row| {
        row.version == version
            || (major
                && !row.prerelease
                && row
                    .version
                    .strip_prefix(version)
                    .is_some_and(|suffix| suffix.starts_with(['.', 'u', '+'])))
    })
}

pub(super) fn fetch(
    source: &str,
    target: Target,
    mut get: impl FnMut(&str, Duration) -> Result<Value>,
) -> Result<Vec<Release>> {
    let args = format!(
        "?os={}&arch={}&bitness=64&package-type={}",
        target.os,
        target.cpu("x86", "arm"),
        target.os_name("tar.gz", "tar.gz", "zip")
    );
    let url = format!("{source}{args}&bundle-type=jdk");
    let primary = get(&url, Duration::from_secs(12)).and_then(|data| {
        let mut rows = structured("jdk", &data, target)?;
        rows.retain(usable);
        normalize(&mut rows);
        ensure!(!rows.is_empty(), "no usable BellSoft JDK releases");
        Ok(rows)
    });
    match primary {
        Ok(mut rows) => {
            // NIK is optional and must not replace a failed JDK lookup.
            let nik = format!("https://api.bell-sw.com/v1/nik/releases/{args}");
            if let Ok(data) = get(&nik, Duration::from_secs(6)) {
                rows.extend(structured("nik", &data, target)?);
            }
            Ok(rows)
        }
        Err(primary_error) => {
            eprintln!(
                "warning: BellSoft JDK index failed ({primary_error:#}), checking GitHub Releases"
            );
            // Each Liberica release contains hundreds of assets. Keep the fallback bounded.
            let url = format!("{RELEASES}?per_page=15");
            get(&url, Duration::from_secs(60))
                .and_then(|data| {
                    let rows: Vec<_> = data
                        .as_array()
                        .context("invalid GitHub release list")?
                        .iter()
                        .filter_map(|r| github_release(r, target))
                        .collect();
                    ensure!(
                        !rows.is_empty(),
                        "no matching GitHub JDK with SHA-256 for {}",
                        target.triple()
                    );
                    Ok(rows)
                })
                .with_context(|| {
                    format!("BellSoft JDK index failed ({primary_error:#}), GitHub fallback failed")
                })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const MAC: Target = Target {
        os: "macos",
        arm: true,
    };
    const SOURCE: &str = "https://api.bell-sw.com/v1/liberica/releases/";

    fn package(tag: &str, suffix: &str) -> Value {
        let name = format!("bellsoft-jdk{tag}-{suffix}");
        let url = format!("https://github.com/bell-sw/Liberica/releases/download/{tag}/{name}");
        json!({"name":name,"browser_download_url":url.replace('+',"%2B"),
               "digest":format!("sha256:{}", "a".repeat(64))})
    }

    #[test]
    fn primary_and_optional_nik_are_preferred() {
        for include_nik in [true, false] {
            let rows = fetch(SOURCE, MAC, |url, _| {
                if url.contains("/nik/") {
                    ensure!(include_nik, "NIK endpoint timeout");
                    return Ok(
                        json!([{"version":"24","downloadUrl":"https://example.org/nik.tar.gz"}]),
                    );
                }
                assert_eq!(
                    url,
                    format!(
                        "{SOURCE}?os=macos&arch=arm&bitness=64&package-type=tar.gz&bundle-type=jdk"
                    )
                );
                Ok(json!([{"version":"21.0.1+1","downloadUrl":"https://example.org/jdk.tar.gz"}]))
            })
            .unwrap();
            assert_eq!(rows[0].version, "21.0.1+1");
            assert_eq!(rows.len(), 1 + usize::from(include_nik));
            if include_nik {
                assert_eq!(rows[1].version, "nik-24");
            }
        }
    }

    #[test]
    fn outage_or_unusable_index_selects_only_matching_verified_jdks() {
        for broken in [
            None,
            Some(json!([])),
            Some(json!({"error":"blocked"})),
            Some(json!([{"version":"21","downloadUrl":"http://example.org/bad"}])),
        ] {
            let mut calls = vec![];
            let rows = fetch(SOURCE, MAC, |url, _| {
                calls.push(url.to_owned());
                if url.starts_with(SOURCE) {
                    return broken.clone().context("HTTP 522");
                }
                assert!(url.starts_with("https://api.github.com/repos/bell-sw/Liberica/releases?"));
                let tags = ["17.0.21.1+5", "21.0.13.1+5", "25.0.5.1+5"];
                Ok(Value::Array(tags.map(|tag| json!({"tag_name":tag,"assets":[
                    package(tag,"macos-amd64.tar.gz"),package(tag,"macos-aarch64-full.tar.gz"),
                    package(tag,"macos-aarch64.tar.gz"),package(tag,"linux-aarch64.tar.gz")
                ]})).to_vec()))
            })
            .unwrap();
            assert_eq!(calls.len(), 2);
            assert_eq!(rows.len(), 3);
            for row in rows {
                assert!(row.url.ends_with("-macos-aarch64.tar.gz"));
                assert_eq!(row.sha256.unwrap(), "a".repeat(64));
            }
        }
    }

    #[test]
    fn exact_platform_and_build_are_required() {
        for (os, arm, suffix) in [
            ("macos", false, "macos-amd64.tar.gz"),
            ("macos", true, "macos-aarch64.tar.gz"),
            ("linux", false, "linux-amd64.tar.gz"),
            ("linux", true, "linux-aarch64.tar.gz"),
            ("windows", false, "windows-amd64.zip"),
            ("windows", true, "windows-aarch64.zip"),
        ] {
            let tag = "21.0.1+4";
            let mut data = json!({"tag_name":tag,"assets":[package(tag,suffix)]});
            let t = Target { os, arm };
            assert_eq!(github_release(&data, t).unwrap().version, tag);
            assert!(github_release(&data, Target { os, arm: !arm }).is_none());
            for flag in ["prerelease", "draft"] {
                data[flag] = json!(true);
                assert!(github_release(&data, t).is_none());
                data[flag] = json!(false);
            }
            for bad in [
                json!(null),
                json!("sha256:abcd"),
                json!(format!("sha256:{}", "x".repeat(64))),
            ] {
                data["assets"][0]["digest"] = bad;
                assert!(github_release(&data, t).is_none());
            }
            data["assets"][0] = package(tag, suffix);
            data["assets"][0]["browser_download_url"] = json!("https://example.org/jdk.tar.gz");
            assert!(github_release(&data, t).is_none());
            data["assets"][0] = package("21.0.1+3", suffix);
            assert!(github_release(&data, t).is_none());
        }
    }

    #[test]
    fn both_errors_remain_visible() {
        let err = fetch(SOURCE, MAC, |url, _| {
            if url.starts_with(SOURCE) {
                anyhow::bail!("HTTP 522")
            }
            anyhow::bail!("HTTP 403")
        })
        .unwrap_err();
        let message = format!("{err:#}");
        assert!(message.contains("522") && message.contains("403"));
    }

    #[test]
    fn major_selection_keeps_pins_and_excludes_other_families() {
        let mut rows: Vec<_> = [
            "21.0.13+5",
            "21.0.14+2",
            "17.0.1+1",
            "25.0.2+2",
            "210.0.1+2",
            "21.0.16-beta",
            "8u514+5",
        ]
        .into_iter()
        .map(|v| Release::new(v, "https://example.org/jdk.tar.gz"))
        .collect();
        normalize(&mut rows);
        for (request, expected) in [
            ("21", "21.0.14+2"),
            ("21.0.13+5", "21.0.13+5"),
            ("17", "17.0.1+1"),
            ("25", "25.0.2+2"),
            ("8", "8u514+5"),
        ] {
            assert_eq!(select(rows.clone(), request).unwrap().version, expected);
        }
        for request in ["2", "21.0", "21.0.13+6", "24"] {
            assert!(select(rows.clone(), request).is_none());
        }
    }
}
