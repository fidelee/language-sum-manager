use super::{LINUX, MAC, WIN, asset};
use crate::{
    installer::conda,
    plugins::{
        github,
        registry::{self, Target},
        sources,
    },
};
use serde_json::json;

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
