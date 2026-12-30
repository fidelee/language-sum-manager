use super::*;
use registry::{Release, Target};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const MAC: Target = Target {
    os: "macos",
    arm: true,
};
const WIN: Target = Target {
    os: "windows",
    arm: false,
};
const LINUX: Target = Target {
    os: "linux",
    arm: false,
};

fn asset(tag: &str, files: &[&str]) -> Value {
    let assets = files
        .iter()
        .map(|n| json!({"name":n,"browser_download_url":format!("https://example.org/{n}")}))
        .collect::<Vec<_>>();
    json!([{"tag_name":tag,"assets":assets}])
}

#[test]
fn test_all_83_sources() {
    let rows: Vec<Value> =
        serde_json::from_str(include_str!("../docs/plugin-checks.json")).unwrap();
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
        assert!(net::validate(&url.parse().unwrap()).is_err());
    }
    assert!(net::validate(&"https://example.org".parse().unwrap()).is_ok());
    assert!(net::validate(&"http://127.0.0.1:2333/test".parse().unwrap()).is_ok());
}

#[test]
fn conda_excludes_wrong_os_and_non_main_labels() {
    let data = json!({"files":[
        {"version":"1","basename":"noarch/a.conda","attrs":{"subdir":"noarch"},"labels":["main"]},
        {"version":"2","basename":"linux-64/b.conda","attrs":{"subdir":"linux-64"},"labels":["main"]},
        {"version":"3","basename":"noarch/c.conda","attrs":{"subdir":"noarch"},"labels":["broken"]}
    ]});
    let rows = conda::parse(&data, MAC);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].version, "1");
}

#[test]
fn miniconda_reads_the_digest_only_from_the_matching_row() {
    let digest = "d".repeat(64);
    let body = format!(
        r#"<table><tr><td><a href="Miniconda3-1-MacOSX-arm64.sh">installer</a></td><td>{digest}</td></tr>
        <tr><td><a href="Miniconda3-1-Linux-x86_64.sh">other</a></td><td>bad</td></tr></table>"#
    );
    let rows = sources::html(
        "miniconda",
        "https://repo.anaconda.com/miniconda/",
        &body,
        MAC,
    )
    .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].sha256.as_deref(), Some(digest.as_str()));
}

#[test]
#[cfg(unix)]
fn clojure_launchers_use_their_final_location() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("clojure-tools");
    std::fs::create_dir(&src).unwrap();
    std::fs::write(src.join("clj"), "bin_dir=BINDIR").unwrap();
    std::fs::write(src.join("clojure"), "install_dir=PREFIX").unwrap();
    std::fs::write(src.join("exec.jar"), "test").unwrap();
    layout::prepare(dir.path(), "clojure").unwrap();
    let text = std::fs::read_to_string(src.join("bin/clojure")).unwrap();
    assert!(!text.contains("PREFIX"));
    assert!(src.join("bin/clj").is_file() && src.join("libexec/exec.jar").is_file());
}

#[test]
fn source_mappings_for_windows_php_and_erlang() {
    let page = r#"<a href="php-8.4.0-Win32-vs17-x64.zip">PHP</a><a href="php-8.4.0-nts-Win32-vs17-x64.zip">NTS</a>"#;
    let rows = sources::html(
        "php",
        "https://windows.php.net/downloads/releases/archives/",
        page,
        WIN,
    )
    .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].version, "8.4.0");
    let rows = github::parse(&asset("OTP-28.0", &["otp_win64_28.0.zip"]), "erlang", WIN).unwrap();
    assert_eq!(rows[0].version, "28.0");
}

#[test]
fn vscode_macos_nested_bundle() {
    let tmp = tempfile::tempdir().unwrap();
    let app = tmp.path().join("Visual Studio Code.app/Contents");
    std::fs::create_dir_all(app.join("Resources/app/bin")).unwrap();
    std::fs::create_dir_all(app.join("MacOS")).unwrap();
    assert_eq!(
        shell::root(tmp.path(), "vscode").unwrap(),
        app.join("Resources/app")
    );
}

#[test]
fn pypy_native_downloads_only() {
    let data = json!([{"pypy_version":"8.1.1","stable":true,"python_version":"3.12.15","files":[
        {"arch":"arm64","platform":"darwin","download_url":"https://downloads.python.org/pypy/mac.tar.gz"},
        {"arch":"x64","platform":"win64","download_url":"https://downloads.python.org/pypy/win.zip"},
        {"arch":"aarch64","platform":"linux","download_url":"https://downloads.python.org/pypy/linux.tar.gz"}]}]);
    for (target, suffix) in [
        (MAC, "mac.tar.gz"),
        (WIN, "win.zip"),
        (Target { arm: true, ..LINUX }, "linux.tar.gz"),
    ] {
        let rows = sources::structured("pypy", &data, target).unwrap();
        assert_eq!(rows.len(), 1);
        assert!(rows[0].url.ends_with(suffix));
    }
    assert!(
        sources::structured("pypy", &data, Target { arm: true, ..WIN })
            .unwrap()
            .is_empty()
    );
}

#[cfg(unix)]
#[test]
fn unix_archive_accepts_crystal_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let tar = tmp.path().join("crystal.tar");
    let mut writer = tar::Builder::new(std::fs::File::create(&tar).unwrap());
    let mut h = tar::Header::new_gnu();
    h.set_size(2);
    h.set_mode(0o755);
    h.set_cksum();
    writer
        .append_data(&mut h, "crystal-1.22.3-1./bin/crystal", &b"ok"[..])
        .unwrap();
    writer.finish().unwrap();
    let dest = tmp.path().join("payload");
    archive::unpack(&tar, "crystal.tar", "crystal", &dest).unwrap();
    assert!(dest.join("crystal-1.22.3-1./bin/crystal").is_file());
}

#[cfg(target_os = "macos")]
#[test]
fn repair_only_recognized_sdk_links() {
    fn sample(tool: &str, name: &str, link: &str, expected: Option<&str>) -> anyhow::Result<()> {
        let tmp = tempfile::tempdir()?;
        let archive_file = tmp.path().join("sample.tar");
        let mut ar = tar::Builder::new(std::fs::File::create(&archive_file)?);
        let mut h = tar::Header::new_gnu();
        h.set_size(1);
        h.set_mode(0o644);
        h.set_cksum();
        ar.append_data(&mut h, expected.unwrap_or("dummy"), &b"x"[..])?;
        h.set_size(0);
        h.set_entry_type(tar::EntryType::Symlink);
        ar.append_link(&mut h, name, link)?;
        ar.finish()?;
        let payload = tmp.path().join("payload");
        archive::unpack(&archive_file, "sample.tar", tool, &payload)?;
        let path = payload.join(name);
        if let Some(file) = expected {
            assert_eq!(path.canonicalize()?, payload.join(file).canonicalize()?);
        } else {
            assert!(path.symlink_metadata().is_err());
        }
        Ok(())
    }
    let name = "crystal-1.22.3-1/src/lib_c/i686-linux-gnu";
    sample(
        "crystal",
        name,
        "crystal-1.22.3-1386-linux-gnu",
        Some("crystal-1.22.3-1/src/lib_c/i386-linux-gnu"),
    )
    .unwrap();
    assert!(sample("crystal", name, "../../../../outside", None).is_err());
    sample(
        "v",
        "v/thirdparty/tcc/lib/libgctba.la",
        "../libgctba.la",
        None,
    )
    .unwrap();
    sample(
        "v",
        "v/thirdparty/tcc/lib/libc.dylib",
        "/System/DriverKit/usr/lib/libSystem.dylib",
        None,
    )
    .unwrap();
    assert!(sample("v", "v/thirdparty/tcc/lib/libc.dylib", "/other", None).is_err());
}
