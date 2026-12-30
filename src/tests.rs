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
    let cord = "v/thirdparty/tcc/lib/libcord.la";
    sample("v", cord, "../libcord.la", None).unwrap();
    sample(
        "v",
        cord,
        "../libcord.la",
        Some("v/thirdparty/tcc/libcord.la"),
    )
    .unwrap();
    assert!(sample("v", cord, "../../../../outside", None).is_err());
    assert!(sample("other", cord, "../libcord.la", None).is_err());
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

#[test]
fn matrix_nim_windows_zip_instead_of_empty_conda_channel() {
    let tools = registry::builtin().unwrap();
    let nim = tools.iter().find(|p| p.id == "nim").unwrap();
    assert!(!nim.is_conda(WIN));
    assert!(nim.is_conda(LINUX));
    let tags = json!([{"name":"v2.4.4"},{"name":"v2.4.2"},{"name":"devel"},{"name":"v2.4.0-rc"}]);
    let rows = sources::structured("nim", &tags, WIN).unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows[0].url.ends_with("nim-2.4.4_x64.zip"));
}

#[test]
fn matrix_versioned_rustup_archives() {
    let tags = json!([{"name":"1.29.4"},{"name":"1.29.3"},{"name":"beta"}]);
    for target in [WIN, LINUX] {
        let rows = sources::structured("rustup", &tags, target).unwrap();
        assert_eq!(rows.len(), 2);
        assert!(
            rows[0]
                .url
                .contains(&format!("/archive/1.29.4/{}/rustup-init", target.triple()))
        );
        assert_eq!(rows[0].url.ends_with(".exe"), target.os == "windows");
    }
}

#[test]
fn matrix_windows_installer_versions() {
    let page = r#"
        <a href="setup-2.941.x86_64.exe">win64</a>
        <a href="setup-2.941-uncompressed.x86_64.exe">same version</a>
        <a href="setup-2.940.x86.exe">win32</a>
        <a href="setup-2.940.x86_64.exe.sig">signature</a>
    "#;
    let rows = sources::html("cygwin", "https://cygwin.com/setup/", page, WIN).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].version, "2.941");
    let rows = sources::structured(
        "msys2",
        &asset(
            "2026-12-16",
            &[
                "msys2-base-x86_64-20261216.sfx.exe",
                "msys2-x86_64-20261216.exe",
            ],
        ),
        WIN,
    )
    .unwrap();
    assert_eq!(rows.len(), 1);
    assert!(rows[0].url.ends_with("msys2-x86_64-20261216.exe"));
}

#[test]
fn matrix_platform_sdkmanager_versions() {
    let xml = r#"<remotePackage path="cmdline-tools;24.0"><archives>
        <archive><complete><url>commandlinetools-linux-17093898_latest.zip</url></complete></archive>
        <archive><complete><url>commandlinetools-win-17093898_latest.zip</url></complete></archive>
        <archive><complete><url>commandlinetools-mac_x86_64-17093898_latest.zip</url></complete></archive>
        <archive><complete><url>commandlinetools-mac_arm64-17093898_latest.zip</url></complete></archive>
    </archives></remotePackage><remotePackage path="cmdline-tools;latest"><url>commandlinetools-linux-2_latest.zip</url></remotePackage>"#;
    for (target, file) in [(LINUX, "linux"), (WIN, "win"), (MAC, "mac_arm64")] {
        let rows = sources::html(
            "sdkmanager",
            "https://dl.google.com/android/repository/repository2-3.xml",
            xml,
            target,
        )
        .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].version, "24.0");
        assert!(
            rows[0]
                .url
                .ends_with(&format!("commandlinetools-{file}-17093898_latest.zip"))
        );
    }
}

#[test]
fn matrix_php_windows_release_checksums() {
    let digest = "a".repeat(64);
    let data = json!({"8.5":{"version":"8.5.14","ts-vs17-x64":{"zip":{"path":"php-8.5.14-Win32-vs17-x64.zip","sha256":digest}},
        "nts-vs17-x64":{"zip":{"path":"php-8.5.14-nts-Win32-vs17-x64.zip"}}}});
    let rows = sources::structured("php", &data, WIN).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].sha256.as_deref(), Some(digest.as_str()));
    assert_eq!(
        rows[0].url,
        "https://downloads.php.net/~windows/releases/php-8.5.14-Win32-vs17-x64.zip"
    );
}

#[test]
fn matrix_dmd_windows_archive_format() {
    let releases = sources::html(
        "dlang",
        "https://downloads.dlang.org/releases/2.x/",
        r#"<a href="2.114.0/">2.114.0</a>"#,
        WIN,
    )
    .unwrap();
    assert_eq!(
        releases[0].url,
        "https://downloads.dlang.org/releases/2.x/2.114.0/dmd.2.114.0.windows.7z"
    );
}

#[test]
fn kubectl_skips_announced_patches() {
    let page = "<p>Next patch release is <strong>1.37.5</strong>.</p>
        <table><tr><td>1.37.4</td><td>1.37.6</td></tr>
        <tr><td>1.38.0</td></tr></table>";
    for target in [WIN, LINUX] {
        let releases = sources::kubectl_releases("v1.38.0\n", page, target).unwrap();
        assert_eq!(releases.len(), 2);
        assert_eq!(releases[1].version, "1.37.4");
    }
    assert!(sources::kubectl_releases("<html>", "", WIN).is_err());
}

#[test]
fn dotnet_prefers_the_matching_blob_only_for_checksummed_sdk_files() {
    let hash = "b0".repeat(64);
    let url =
        "https://builds.dotnet.microsoft.com/dotnet/Sdk/10.0.405/dotnet-sdk-10.0.405-win-x64.zip";
    let page = json!({"releases":[{"sdks":[{"version":"10.0.405",
        "files":[{"rid":"win-x64","url":url,"hash":hash}]}]}]});
    let mut releases = sources::structured("dotnet", &page, WIN).unwrap();
    let sdk = &mut releases[0];
    assert_eq!(sdk.sha512.as_deref(), Some(hash.as_str()));
    assert_eq!(sdk.url, url);
    assert_eq!(
        sdk.dotnet_blob().as_deref(),
        Some(
            "https://dotnetcli.blob.core.windows.net/dotnet/Sdk/10.0.405/dotnet-sdk-10.0.405-win-x64.zip"
        )
    );
    sdk.url = url.replace("builds.dotnet.microsoft.com", "example.org");
    assert!(sdk.dotnet_blob().is_none());
    sdk.url = url.into();
    sdk.sha512 = None;
    assert!(sdk.dotnet_blob().is_none());
}

#[test]
fn dotnet_channel_mirrors_are_scoped_to_microsoft_metadata() {
    let official = "https://builds.dotnet.microsoft.com/dotnet/release-metadata/10.0/releases.json";
    assert_eq!(
        sources::dotnet_channel_blob(official).as_deref(),
        Some("https://dotnetcli.blob.core.windows.net/dotnet/release-metadata/10.0/releases.json")
    );
    for url in [
        official.replace("10.0", "../other"),
        official.replace("builds.dotnet.microsoft.com", "example.org"),
        format!("{official}?private=1"),
    ] {
        assert!(sources::dotnet_channel_blob(&url).is_none());
    }
}
