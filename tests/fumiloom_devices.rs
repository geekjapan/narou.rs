#![cfg(unix)]

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};

fn cli(root: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_narou_rs"));
    cmd.current_dir(root)
        .env("PATH", root)
        .env("HOME", root)
        .env("NAROU_RS_EPUB_ENGINE", "fumiloom")
        .env_remove("NAROU_RS_WEB_MODE")
        .env_remove("NAROU_RS_WEB_DEVICE")
        .env_remove("NAROU_ENV")
        .stdin(Stdio::null())
        .arg("--no-color");
    cmd
}

fn convert(root: &Path) -> Command {
    let mut cmd = cli(root);
    cmd.args(["convert", "novel.txt", "--no-open", "-o", "book.txt"]);
    cmd
}

fn tool(root: &Path, name: &str, script: &str) {
    let path = root.join(name);
    fs::write(&path, format!("#!/bin/sh\nset -eu\n{script}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn library() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join(".narou")).unwrap();
    fs::write(
        root.join("novel.txt"),
        "星の便り\n記録係\n\n港に船が着いた。\n",
    )
    .unwrap();
    for (name, text) in [
        ("standard.epub", "港に船が着いた。"),
        (
            "converted.epub",
            r#"<span class="koboSpan" id="kobo.1.1">港に船が着いた。</span>"#,
        ),
    ] {
        let mut zip = zip::ZipWriter::new(fs::File::create(root.join(name)).unwrap());
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (file, body) in [
            ("mimetype", "application/epub+zip"),
            (
                "META-INF/container.xml",
                r#"<container><rootfiles><rootfile full-path="book.opf"/></rootfiles></container>"#,
            ),
            (
                "book.opf",
                r#"<package><metadata><title>星の便り</title></metadata><manifest><item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/><item id="body" href="page.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="body"/></spine></package>"#,
            ),
            ("nav.xhtml", "<html><body><nav/></body></html>"),
        ] {
            zip.start_file(file, options).unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.start_file("page.xhtml", options).unwrap();
        write!(zip, "<html><body><p>{text}</p></body></html>").unwrap();
        zip.finish().unwrap();
    }
    tool(
        root,
        "fumiloom",
        r#"/bin/cp "$HOME/standard.epub" book.epub"#,
    );
    dir
}

#[test]
fn web_device_failures_keep_existing_books() {
    let dir = library();
    let root = dir.path();
    fs::write(root.join("book.epub"), b"previous epub").unwrap();
    for (device, program, filename, invalid) in [
        (
            "kobo",
            "kepubify",
            "book.kepub.epub",
            r#"/bin/cp "$3" "$2""#,
        ),
        ("kindle", "kindlegen", "book.mobi", r#"/bin/cp "$1" "$3""#),
    ] {
        let previous = root.join(filename);
        fs::write(&previous, b"previous device book").unwrap();
        for (script, reason) in [
            ("", "not found"),
            ("echo rejected >&2; exit 2", "rejected"),
            ("exit 0", "生成されませんでした"),
            (invalid, "不正な"),
        ] {
            if !script.is_empty() {
                tool(root, program, script);
            }
            let out = convert(root)
                .env("NAROU_RS_WEB_MODE", "1")
                .env("NAROU_RS_WEB_DEVICE", device)
                .output()
                .unwrap();
            let log = String::from_utf8_lossy(&out.stdout);
            assert!(log.contains(program) && log.contains(reason), "{out:?}");
            assert_eq!(fs::read(&previous).unwrap(), b"previous device book");
            assert_eq!(fs::read(root.join("book.epub")).unwrap(), b"previous epub");
            assert!(!fs::read_dir(root).unwrap().any(|f| {
                f.unwrap()
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".device-")
            }));
        }
    }
}

#[test]
fn multi_device_copies_distinct_books_and_honors_kindle_flags() {
    let dir = library();
    let root = dir.path();
    let copies = root.join("copies");
    fs::create_dir(&copies).unwrap();
    for setting in [
        "convert.multi-device=epub,kobo,kindle",
        "convert.copy-to=copies",
    ] {
        let out = cli(root).args(["setting", setting]).output().unwrap();
        assert!(out.status.success(), "{out:?}");
    }
    tool(
        root,
        "kepubify",
        r#"
test "$1" = "-o"
/usr/bin/cmp "$3" "$HOME/standard.epub"
/bin/cp "$HOME/converted.epub" "$2""#,
    );
    tool(
        root,
        "kindlegen",
        r#"
test "$2" = "-o"
/usr/bin/cmp "$1" "$HOME/standard.epub"
/bin/cp "$HOME/source.mobi" "$3"
exit 1"#,
    );

    let mut mobi = vec![0u8; 512];
    mobi[60..68].copy_from_slice(b"BOOKMOBI");
    mobi[76..78].copy_from_slice(&4u16.to_be_bytes());
    mobi[112 + 8..112 + 10].copy_from_slice(&1u16.to_be_bytes());
    mobi[112 + 16..112 + 20].copy_from_slice(b"MOBI");
    for (at, value) in [
        (78, 112u32),
        (86, 400),
        (94, 440),
        (102, 480),
        (112 + 0x14, 232),
        (112 + 0xe0, 2),
        (112 + 0xe4, 1),
    ] {
        mobi[at..at + 4].copy_from_slice(&value.to_be_bytes());
    }
    mobi[440..444].copy_from_slice(b"SRCS");
    fs::write(root.join("source.mobi"), &mobi).unwrap();
    let out = convert(root).arg("--no-strip").output().unwrap();
    for (book, source) in [
        ("book.epub", "standard.epub"),
        ("book.kepub.epub", "converted.epub"),
        ("book.mobi", "source.mobi"),
    ] {
        let bytes = fs::read(root.join(book)).unwrap_or_else(|_| panic!("{book}: {out:?}"));
        assert_eq!(bytes, fs::read(root.join(source)).unwrap());
        assert_eq!(bytes, fs::read(copies.join(book)).unwrap());
    }
    let out = convert(root).output().unwrap();
    let stripped = fs::read(root.join("book.mobi")).unwrap();
    assert!(!stripped.windows(4).any(|s| s == b"SRCS"), "{out:?}");
    for (limit, flags) in [(68, vec![]), (460, vec!["--no-strip"])] {
        fs::write(root.join("source.mobi"), &mobi[..limit]).unwrap();
        let out = convert(root).args(flags).output().unwrap();
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        assert_eq!(fs::read(root.join("book.mobi")).unwrap(), stripped);
        assert_eq!(fs::read(copies.join("book.mobi")).unwrap(), stripped);
    }
    fs::remove_file(root.join("kindlegen")).unwrap();
    fs::remove_file(root.join("book.epub")).unwrap();
    let out = convert(root)
        .env("NAROU_RS_WEB_DEVICE", "kindle")
        .arg("--no-mobi")
        .output()
        .unwrap();
    assert!(root.join("book.epub").is_file(), "{out:?}");
    assert_eq!(fs::read(root.join("book.mobi")).unwrap(), stripped);
}
