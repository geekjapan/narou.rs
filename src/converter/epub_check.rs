//! Structural checks before publishing an external converter's EPUB.

use std::collections::HashSet;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use roxmltree::Document;
use zip::{CompressionMethod, ZipArchive};

const MIB: u64 = 1024 * 1024;

fn entry(book: &mut ZipArchive<File>, name: &str, limit: u64) -> Result<Vec<u8>, String> {
    let file = book.by_name(name).map_err(|e| format!("{name}: {e}"))?;
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("{name}: {e}"))?;
    if bytes.len() as u64 > limit {
        return Err(format!("EPUB 内の {name} がサイズ上限を超えています"));
    }
    Ok(bytes)
}

fn local_path(name: &str) -> Result<&str, String> {
    if name.contains(['\\', ':']) || name.split('/').any(|part| matches!(part, "" | "." | "..")) {
        return Err(format!("EPUB 内のパスが不正です: {name}"));
    }
    Ok(name)
}

/// Locate the package exactly as a reader would, including for dc:subject updates.
pub fn package(book: &mut ZipArchive<File>) -> Result<(String, String), String> {
    let container = String::from_utf8(entry(book, "META-INF/container.xml", MIB)?)
        .map_err(|e| e.to_string())?;
    let xml = Document::parse(&container).map_err(|e| format!("container.xml: {e}"))?;
    let path = xml
        .root_element()
        .children()
        .find(|n| n.has_tag_name("rootfiles"))
        .and_then(|root| root.children().find(|n| n.has_tag_name("rootfile")))
        .and_then(|node| node.attribute("full-path"))
        .ok_or("container.xml に rootfile がありません")?;
    let content = String::from_utf8(entry(book, local_path(path)?, 64 * MIB)?)
        .map_err(|e| format!("{path}: {e}"))?;
    Ok((path.to_owned(), content))
}

pub fn validate(path: &Path) -> Result<(), String> {
    validate_book(path, None, false)
}

pub fn validate_kepub(path: &Path) -> Result<(), String> {
    validate_book(path, None, true)
}

pub(super) fn validate_aozora(
    path: &Path,
    header: Option<&super::device::EpubContext>,
) -> Result<(), String> {
    validate_book(path, header, false)
}

fn validate_book(
    path: &Path,
    header: Option<&super::device::EpubContext>,
    require_kobo: bool,
) -> Result<(), String> {
    let mut book =
        ZipArchive::new(File::open(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    if book.index_for_name("mimetype") != Some(0)
        || book.by_index(0).map_err(|e| e.to_string())?.compression() != CompressionMethod::Stored
        || entry(&mut book, "mimetype", 20)? != b"application/epub+zip"
    {
        return Err("EPUB の mimetype が不正です".into());
    }

    let (name, content) = package(&mut book)?;
    let base = name.rsplit_once('/').map_or("", |(dir, _)| dir);
    let xml = Document::parse(&content).map_err(|e| format!("{name}: {e}"))?;
    let package = xml.root_element();
    let metadata = package
        .children()
        .find(|n| n.has_tag_name("metadata"))
        .ok_or_else(|| format!("書誌情報がありません: {name}"))?;
    let field = |tag: &str| {
        metadata
            .children()
            .find(|n| n.has_tag_name(tag))
            .and_then(|n| n.text())
            .unwrap_or_default()
            .trim()
    };
    if !package.has_tag_name("package") || field("title").is_empty() {
        return Err(format!("書誌情報がありません: {name}"));
    }
    if let Some(header) = header {
        for (tag, expected) in [("title", &header.title), ("creator", &header.author)] {
            // Ruby and gaiji annotations are rendered as plain text in the OPF.
            if !expected.is_empty()
                && (field(tag).is_empty()
                    || (!expected.contains("［＃")
                        && !expected.contains('《')
                        && field(tag) != expected))
            {
                return Err(format!("書誌情報が一致しません: {name} dc:{tag}"));
            }
        }
    }

    let manifest = package
        .children()
        .find(|n| n.has_tag_name("manifest"))
        .ok_or("manifest がありません")?;
    let mut pages = HashSet::new();
    let mut has_nav = false;
    let mut has_kobo = false;
    let mut remaining = 256 * MIB;
    for item in manifest.children().filter(|n| n.has_tag_name("item")) {
        let href = local_path(item.attribute("href").ok_or("href がありません")?)?;
        let target = if base.is_empty() {
            href.to_owned()
        } else {
            format!("{base}/{href}")
        };
        let bytes = entry(&mut book, &target, remaining.min(64 * MIB))?;
        remaining -= bytes.len() as u64;
        if item.attribute("media-type") == Some("application/xhtml+xml") {
            let text = std::str::from_utf8(&bytes).map_err(|e| format!("{target}: {e}"))?;
            // Java writes an XML declaration before the HTML5 doctype.
            let text = text.trim_start_matches('\u{feff}');
            let text = text
                .strip_prefix("<?xml ")
                .and_then(|s| s.split_once("?>"))
                .map_or(text, |(_, rest)| rest.trim_start());
            let html = Document::parse(text.strip_prefix("<!DOCTYPE html>").unwrap_or(text))
                .map_err(|e| format!("{target}: {e}"))?;
            let body = html
                .root_element()
                .children()
                .find(|n| n.has_tag_name("body"))
                .ok_or_else(|| format!("XHTML が不正です: {target}"))?;
            if !html.root_element().has_tag_name("html") {
                return Err(format!("XHTML が不正です: {target}"));
            }
            if let Some(header) = header
                && (item.attribute("id") == Some("title-page") || href.ends_with("title.xhtml"))
            {
                let visible = body
                    .descendants()
                    .filter(|n| n.is_text())
                    .filter_map(|n| n.text())
                    .collect::<String>();
                if visible.contains("${TITLE}") || visible.contains("${CREATOR}") {
                    return Err(format!("未展開の書誌情報があります: {target}"));
                }
                for value in [&header.title, &header.author] {
                    if !value.contains("［＃")
                        && !value.contains('《')
                        && !visible.contains(value.as_str())
                    {
                        return Err(format!("扉の書誌情報が一致しません: {target}"));
                    }
                }
            }
            if item
                .attribute("properties")
                .is_some_and(|props| props.split_whitespace().any(|p| p == "nav"))
            {
                has_nav = body.descendants().any(|n| n.has_tag_name("nav"));
            } else if require_kobo && !has_kobo {
                has_kobo = body.descendants().any(|n| {
                    n.has_tag_name("span")
                        && n.attribute("class")
                            .is_some_and(|c| c.split_whitespace().any(|name| name == "koboSpan"))
                });
            }
            pages.insert(item.attribute("id").ok_or("XHTML の id がありません")?);
        }
    }
    if !has_nav {
        return Err("目次がありません".into());
    }
    if require_kobo && !has_kobo {
        return Err("Kobo 本文に koboSpan がありません".into());
    }
    let spine = package
        .children()
        .find(|n| n.has_tag_name("spine"))
        .ok_or("spine がありません")?;
    let mut reading_order = spine
        .children()
        .filter(|n| n.has_tag_name("itemref"))
        .peekable();
    if reading_order.peek().is_none()
        || reading_order.any(|n| !n.attribute("idref").is_some_and(|id| pages.contains(id)))
    {
        return Err("spine の参照先が不正です".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::{ZipWriter, write::SimpleFileOptions};

    #[test]
    fn validates_the_container_and_spine_before_publication() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.epub");
        let page = "<!DOCTYPE html>\n<html><body><p>作品</p></body></html>";
        let kobo = r#"<html><body><span class="koboSpan">作品</span></body></html>"#;
        for (root, id, text, valid) in [
            ("EPUB/book.opf", "body", page, true),
            ("EPUB/book.opf", "body", kobo, true),
            ("../book.opf", "body", page, false),
            ("EPUB/book.opf", "missing", page, false),
            ("EPUB/book.opf", "body", "<html><body>", false),
        ] {
            let mut zip = ZipWriter::new(File::create(&path).unwrap());
            let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
            zip.start_file("mimetype", stored).unwrap();
            zip.write_all(b"application/epub+zip").unwrap();
            zip.start_file("META-INF/container.xml", stored).unwrap();
            write!(
                zip,
                r#"<container><rootfiles><rootfile full-path="{root}"/></rootfiles></container>"#
            )
            .unwrap();
            zip.start_file("EPUB/book.opf", stored).unwrap();
            write!(zip, r#"<package><metadata><title>作品</title></metadata><manifest><item id="toc" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/><item id="body" href="page.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="{id}"/></spine></package>"#).unwrap();
            zip.start_file("EPUB/nav.xhtml", stored).unwrap();
            zip.write_all(b"<html><body><nav/></body></html>").unwrap();
            zip.start_file("EPUB/page.xhtml", stored).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
            zip.finish().unwrap();
            assert_eq!(validate(&path).is_ok(), valid, "{root} {id} {text}");
            assert_eq!(validate_kepub(&path).is_ok(), text == kobo);
        }
    }
}
