//! Exercise native CLI and Web child-process conversion with a private library.
use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};

fn cli(root: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_narou_rs"));
    command
        .current_dir(root)
        .env("HOME", root)
        .env("USERPROFILE", root)
        .env_remove("NAROU_RS_EPUB_ENGINE")
        .env_remove("NAROU_RS_WEB_DEVICE")
        .env_remove("NAROU_RS_WEB_MODE")
        .env_remove("NAROU_ENV")
        .stdin(Stdio::null())
        .arg("--no-color")
        .args(args);
    command
}

fn library() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join(".narou")).unwrap();
    for arg in ["device=epub", "convert.epub-engine=fumiloom"] {
        let output = cli(root, &["setting", arg]).output().unwrap();
        assert!(output.status.success(), "{output:?}");
    }
    let saved = cli(root, &["setting", "convert.epub-engine"])
        .output()
        .unwrap();
    assert_eq!(String::from_utf8(saved.stdout).unwrap().trim(), "fumiloom");
    dir
}

fn convert(root: &Path) -> Command {
    cli(
        root,
        &["convert", "input.txt", "--no-open", "-o", "book.txt"],
    )
}

const TEXT: &str = "星の便り\n記録係\n\n｜港《みなと》に船が着いた。\n";

#[cfg(unix)]
#[test]
fn failed_fumiloom_preserves_the_previous_book_without_fallback() {
    use std::os::unix::fs::PermissionsExt;
    let dir = library();
    let root = dir.path();
    fs::write(root.join("input.txt"), TEXT).unwrap();
    let previous = root.join("book.epub");
    fs::write(&previous, b"previous").unwrap();
    let tool = root.join("fumiloom");
    for (script, reason) in [
        ("", "PATH"),
        ("echo rejected >&2; exit 3", "rejected"),
        ("printf invalid > book.epub", "不正な EPUB"),
    ] {
        if !script.is_empty() {
            fs::write(&tool, format!("#!/bin/sh\n{script}\n")).unwrap();
            fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let out = convert(root).env("PATH", root).output().unwrap();
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        let log = String::from_utf8_lossy(&out.stdout);
        assert!(log.contains("FumiLoom") && log.contains(reason), "{out:?}");
        assert_eq!(fs::read(&previous).unwrap(), b"previous");
        assert!(!fs::read_dir(root).unwrap().any(|e| {
            e.unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(".fumiloom-")
        }));
    }
    let out = convert(root)
        .env("PATH", root)
        .env("NAROU_RS_EPUB_ENGINE", "native")
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let mut zip = zip::ZipArchive::new(fs::File::open(previous).unwrap()).unwrap();
    assert!(zip.by_name("item/standard.opf").is_ok());
}

#[test]
#[ignore = "requires the FumiLoom CLI on PATH"]
fn real_fumiloom_converts_text_and_web_reader_input() {
    let dir = library();
    let root = dir.path();
    for (web, text) in [
        (false, TEXT),
        (true, "最初の一行。\n次の一行。\n\n本文。\n"),
    ] {
        fs::write(root.join("input.txt"), text).unwrap();
        let mut command = convert(root);
        if web {
            command
                .env("NAROU_RS_WEB_MODE", "1")
                .env("NAROU_RS_WEB_DEVICE", "reader");
        }
        let out = command.output().unwrap();
        assert!(out.status.success(), "{out:?}");
        assert_eq!(fs::read_to_string(root.join("input.txt")).unwrap(), text);
        let mut zip = zip::ZipArchive::new(
            fs::File::open(root.join("book.epub")).unwrap_or_else(|e| panic!("{e}: {out:?}")),
        )
        .unwrap();
        let mut read = |name| {
            let mut text = String::new();
            zip.by_name(name)
                .unwrap()
                .read_to_string(&mut text)
                .unwrap();
            text
        };
        let opf = read("EPUB/book.opf");
        let body = read("EPUB/content.xhtml");
        if web {
            assert!(body.contains("最初の一行。") && body.contains("次の一行。"));
        } else {
            assert!(opf.contains(">星の便り<") && opf.contains(">記録係<"));
            assert!(opf.contains("page-progression-direction=\"rtl\""));
            assert!(body.contains("<rt>みなと</rt>") && !body.contains("記録係"));
        }
    }
}

#[test]
#[ignore = "requires the FumiLoom CLI on PATH"]
fn real_fumiloom_keeps_illustrations_and_chapter_navigation() {
    use base64::{Engine, engine::general_purpose::STANDARD};

    let dir = library();
    let root = dir.path();
    let png = STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=").unwrap();
    fs::create_dir(root.join("挿絵")).unwrap();
    fs::write(root.join("挿絵/1.png"), &png).unwrap();
    fs::write(root.join("cover.png"), &png).unwrap();
    fs::write(
        root.join("input.txt"),
        concat!(
            "絵本\n著者\n\n",
            "［＃３字下げ］［＃大見出し］第一章［＃大見出し終わり］\n",
            "［＃３字下げ］［＃中見出し］第一話［＃中見出し終わり］\n",
            "［＃ここから前書き］\n前置きです。\n［＃ここで前書き終わり］\n",
            "｜港《みなと》へ。［＃ここから後書き］\n結びです。\n［＃ここで後書き終わり］\n",
            "本文\n［＃区切り線］\n［＃挿絵（挿絵/1.png）入る］\n",
        ),
    )
    .unwrap();
    assert!(
        cli(root, &["setting", "force.enable_yokogaki=true"])
            .status()
            .unwrap()
            .success()
    );
    let out = convert(root).output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let mut zip = zip::ZipArchive::new(fs::File::open(root.join("book.epub")).unwrap()).unwrap();
    let mut opf = String::new();
    zip.by_name("EPUB/book.opf")
        .unwrap()
        .read_to_string(&mut opf)
        .unwrap();
    assert!(opf.contains("page-progression-direction=\"ltr\""));
    let mut nav = String::new();
    zip.by_name("EPUB/nav.xhtml")
        .unwrap()
        .read_to_string(&mut nav)
        .unwrap();
    assert!(nav.contains("第一章") && nav.contains("第一話"), "{nav}");
    let mut xhtml = String::new();
    for i in 0..zip.len() {
        let mut item = zip.by_index(i).unwrap();
        if item.name().unwrap().ends_with(".xhtml") {
            item.read_to_string(&mut xhtml).unwrap();
        }
    }
    assert_eq!(xhtml.matches("<img ").count(), 2, "{xhtml}");
    assert_eq!(opf.matches("cover-image").count(), 1, "{opf}");
    assert!(xhtml.contains("<hr") && !xhtml.contains("＊　＊　＊"), "{xhtml}");
    assert!(xhtml.contains(r#"class="preface""#) && xhtml.contains("前置きです。"), "{xhtml}");
    assert!(xhtml.contains(r#"class="afterword""#) && xhtml.contains("結びです。"), "{xhtml}");
    assert!(xhtml.contains("<rt>みなと</rt>") && !xhtml.contains("［＃"), "{xhtml}");
    assert!(
        fs::read_to_string(root.join("book.txt"))
            .unwrap()
            .contains("［＃区切り線］")
    );
}

#[test]
fn convert_reports_partial_failure_and_finishes_the_remaining_work() {
    let dir = library();
    let root = dir.path();
    fs::write(root.join("input.txt"), TEXT).unwrap();
    let out = cli(root, &["convert", "999999", "input.txt", "--no-open", "--no-epub"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stdout).contains("1/2件"), "{out:?}");
}

#[test]
fn failed_device_keeps_the_nonzero_status_after_another_device_succeeds() {
    let dir = library();
    let root = dir.path();
    fs::write(root.join("input.txt"), TEXT).unwrap();
    assert!(cli(root, &["setting", "convert.multi-device=kindle,epub"])
        .output().unwrap().status.success());
    let out = convert(root)
        .env("PATH", root)
        .env("NAROU_RS_EPUB_ENGINE", "native")
        .output().unwrap();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let log = String::from_utf8_lossy(&out.stdout);
    assert!(log.contains("0/1件") && log.contains("1/1件"), "{out:?}");
    assert!(root.join("book.epub").is_file());
}
