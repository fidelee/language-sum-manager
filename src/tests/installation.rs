use crate::environment::shell;
#[cfg(unix)]
use crate::installer::{archive, layout};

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
