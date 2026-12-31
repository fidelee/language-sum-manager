use super::{LINUX, MAC, WIN, asset};
use crate::{
    cli::args::{selection, target},
    installer::conda,
    network::client,
    plugins::{
        github,
        registry::{self, Release, Target},
        sources,
    },
    storage::state,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
#[test]
fn test_all_83_sources() {
    let rows: Vec<Value> =
        serde_json::from_str(include_str!("../../docs/plugin-checks.json")).unwrap();
    let tools = registry::builtin().unwrap();
    let mut checked = BTreeSet::new();
    assert_eq!(83, tools.len());
    assert_eq!(83, rows.len());
    for tool in tools {
        let id = tool.id.as_str();
        let r = rows.iter().find(|r| r["id"] == id).unwrap();
        let t = target(Some(r["platform"].as_str().unwrap().to_string())).unwrap();
        let url = r["url"].as_str().unwrap();
        let file = url.split('/').next_back().unwrap();
        let v = r["version"].as_str().unwrap();
        let mut items = match tool.kind.as_str() {
            "static" => sources::fixed(&tool, t),
            "github" => github::parse(
                &asset(v, &[file, "unrelated-checksums.txt", "source.zip"]),
                id,
                t,
            )
            .unwrap(),
            "pixi" => conda::parse(
                &json!({"files":[{"version":v,"basename":format!("{}/{file}",t.conda()),"attrs":{"subdir":t.conda()},"labels":["main"]}]}),
                t,
            ),
            "builtin" => match id {
                "rustup" | "msys2" | "cygwin" => sources::fixed(&tool, t),
                "kubectl" => vec![sources::kubectl(v, t)],
                "dlang" | "maven" | "groovy" | "sdkmanager" | "miniconda" => {
                    let href = if matches!(id, "dlang" | "maven" | "groovy") {
                        format!("{v}/")
                    } else {
                        url.to_owned()
                    };
                    sources::html(
                        id,
                        &tool.source,
                        &format!("<a href='{href}'>package</a>"),
                        t,
                    )
                    .unwrap()
                }
                _ => {
                    let sample = match id {
                        "cangjie" => asset(v, &[file, "cangjie-sdk-mac-aarch64-ohos-1.tar.gz"]),
                        "jdk" | "gradle" => json!([{"version":v,"downloadUrl":url}]),
                        "vscode" => json!([v]),
                        "pypy" => {
                            json!([{"pypy_version":v,"stable":true,"python_version":"3.12","files":[{"arch":"arm64","platform":"darwin","download_url":url}]}])
                        }
                        "node" => {
                            json!([{"version":format!("v{v}"),"files":["osx-arm64-tar","win-x64-zip"]}])
                        }
                        "go" => {
                            json!([{"version":format!("go{v}"),"files":[{"arch":"arm64","os":"darwin","kind":"archive","filename":file}]}])
                        }
                        "dotnet" => {
                            json!({"releases":[{"sdks":[{"version":v,"files":[{"rid":"osx-arm64","url":url}]}]}]})
                        }
                        "flutter" => {
                            json!({"releases":[{"dart_sdk_arch":"arm64","channel":"stable","version":v,"archive":file}],"base_url":"https://example.org"})
                        }
                        "julia" => {
                            json!({(v):{"files":[{"os":"mac","arch":"aarch64","kind":"archive","url":url,"extension":"tar.gz"}]}})
                        }
                        "moonbit" => {
                            json!({"releases":[{"targets":["aarch64-apple-darwin"],"version":v}]})
                        }
                        "zig" => json!({(v):{"aarch64-macos":{"tarball":url}}}),
                        _ => panic!("untested {id}"),
                    };
                    sources::structured(id, &sample, t).unwrap()
                }
            },
            _ => panic!("unknown {id}"),
        };
        registry::normalize(&mut items);
        let item = items.first().unwrap_or_else(|| panic!("{id}: {file}"));
        assert_eq!(item.version, v, "{id}");
        assert!(item.url.ends_with(file), "{id}: {} != {url}", item.url);
        assert!(checked.insert(tool.id));
    }
    assert_eq!(checked.len(), 83);
}

#[test]
fn target_specific_packages() {
    let tools = registry::builtin().unwrap();
    let rustup = tools.iter().find(|x| x.id == "rustup").unwrap();
    for os in ["macos", "linux", "windows"] {
        for arm in [false, true] {
            let t = Target { os, arm };
            let rows = sources::fixed(rustup, t);
            assert_eq!(rows.len(), 1);
            assert!(rows[0].url.contains(&t.triple()));
            let files = asset(
                "v1",
                &[
                    "fzf-1-darwin_arm64.tar.gz",
                    "fzf-1-darwin_amd64.tar.gz",
                    "fzf-1-linux_amd64.tar.gz",
                    "fzf-1-linux_arm64.tar.gz",
                    "fzf-1-windows_amd64.zip",
                    "fzf-1-windows_arm64.zip",
                ],
            );
            let result = github::parse(&files, "fzf", t).unwrap();
            let expected = format!(
                "{}_{cpu}",
                t.os_name("darwin", "linux", "windows"),
                cpu = t.cpu("amd64", "arm64")
            );
            assert!(result[0].url.contains(&expected));
        }
    }
    let e = asset(
        "v1",
        &[
            "fzf-windows_amd64.zip",
            "fzf-linux_arm64.tar.gz",
            "fzf-darwin_arm64.tar.gz.sha256",
        ],
    );
    assert!(github::parse(&e, "fzf", MAC).unwrap().is_empty());
    assert!(github::parse(&e, "fzf", LINUX).unwrap().is_empty());
    assert_eq!(github::parse(&e, "fzf", WIN).unwrap().len(), 1);
}

#[test]
fn filter_non_cli_assets() {
    let a = asset(
        "v1",
        &[
            "tinymist-aarch64-apple-darwin.tar.gz",
            "typlite-aarch64-apple-darwin.tar.gz",
            "tinymist-viewer-aarch64-apple-darwin.tar.gz",
            "tinymist-darwin-arm64.vsix",
        ],
    );
    let r = github::parse(&a, "tinymist", MAC).unwrap();
    assert!(r[0].url.ends_with("tinymist-aarch64-apple-darwin.tar.gz"));
    assert!(github::parse(&a, "typst-preview", MAC).unwrap().is_empty());
}

#[test]
fn fallback_binds_checksum_to_correct_link() {
    let hash = "b".repeat(64);
    let body = format!(
        r#"<ul><li><a href="/a/b/releases/download/v1/fzf-darwin_arm64.tar.gz">file</a><span>sha256:{hash}</span></li><li><a href="/a/d/releases/download/v1/wrong">test</a></li></ul>"#
    );
    let rows = github::parse(&github::page_assets(&body, "a/b", "v1"), "fzf", MAC).unwrap();
    assert_eq!(rows[0].sha256.as_deref(), Some(hash.as_str()));
}

#[test]
fn stable_numeric_order_and_range() {
    let mut rows = vec![
        Release::new("1.9", "a"),
        Release::new("1.10", "b"),
        Release::new("2.0-rc1", "c"),
        Release::new("1.10", "d"),
    ];
    registry::normalize(&mut rows);
    assert_eq!(rows[0].version, "1.10");
    assert_eq!(rows[1].version, "1.9");
    assert_eq!(selection(&rows, Some("0,1")).unwrap().len(), 2);
    assert_eq!(selection(&rows, Some("1,")).unwrap().len(), 2);
    assert_eq!(selection(&rows, Some(",0")).unwrap().len(), 1);
    assert!(selection(&rows, Some("xyz")).is_err());
}

#[test]
fn malformed_inputs_are_rejected() {
    for s in [
        "",
        "..",
        "/root",
        "c:",
        "x/y",
        "a\\b",
        "abc.",
        "CON.txt",
        "nul",
        "com1",
        "demo;echo",
        "a\nb",
    ] {
        assert!(state::component(s).is_err(), "{s}");
    }
    for url in [
        "http://example.org/",
        "ftp://example.org",
        "file:///tmp/example",
        "https://user@host/",
    ] {
        assert!(client::validate(&url.parse().unwrap()).is_err());
    }
    assert!(client::validate(&"https://example.org".parse().unwrap()).is_ok());
    assert!(client::validate(&"http://127.0.0.1:2333/test".parse().unwrap()).is_ok());
}
