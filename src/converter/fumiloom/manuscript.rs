pub(super) struct Manuscript {
    pub(super) title: Option<String>,
    pub(super) author: Option<String>,
    pub(super) body: String,
}

// The regular text converter removes blank lines, including the header separator.
pub(crate) fn has_text_header(text: &str) -> bool {
    let mut lines = text.trim_start_matches('\u{feff}').lines().map(str::trim);
    let Some(title) = lines.next() else {
        return false;
    };
    let Some(author) = lines.next() else {
        return false;
    };
    !title.starts_with("#!fumiloom")
        && [title, author]
            .iter()
            .all(|s| !s.is_empty() && !s.contains("［＃") && !s.ends_with(['。', '！', '？']))
        && lines.next() == Some("")
        && lines.any(|s| !s.is_empty())
}

pub(super) fn prepare(text: &str, header: bool, include_illust: bool) -> Manuscript {
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    let (title, author) = if header {
        (
            lines.next().unwrap_or("").trim(),
            lines.next().unwrap_or("").trim(),
        )
    } else {
        ("", "")
    };
    let mut body = String::with_capacity(text.len());
    let mut page_break = false;
    for line in lines {
        if line.trim() == "［＃改ページ］" {
            page_break = !body.trim_start().is_empty();
            continue;
        }
        if header && line.starts_with("［＃ここから柱］") && line.ends_with("［＃ここで柱終わり］")
        {
            continue;
        }
        let line = line
            .strip_prefix("<a href=\"")
            .and_then(|s| s.split_once("\">"))
            .and_then(|(url, rest)| rest.strip_suffix("</a>").filter(|label| *label == url))
            .unwrap_or(line);
        let start = body.len();
        let mut rest = line;
        while let Some((before, after)) = rest.split_once("［＃") {
            let Some((tag, next)) = after.split_once('］') else {
                break;
            };
            body.push_str(before);
            match tag {
                "三字下げ" => body.push_str("［＃３字下げ］"),
                "区切り線" => body.push_str("＊　＊　＊"),
                "ここから前書き" | "ここから後書き" if !before.is_empty() => {
                    body.push('\n')
                }
                "ページの左右中央"
                | "ここから前書き"
                | "ここで前書き終わり"
                | "ここから後書き"
                | "ここで後書き終わり"
                | "１段階大きな文字"
                | "大きな文字終わり"
                | "ここから２段階小さな文字"
                | "ここで小さな文字終わり"
                | "小書き"
                | "小書き終わり" => {}
                "ここから地付き" if line.ends_with("［＃ここで地付き終わり］") => {
                    body.push_str("［＃地付き］")
                }
                "ここで地付き終わり" if line.starts_with("［＃ここから地付き］") =>
                    {}
                _ if !include_illust && tag.contains('（') && tag.ends_with("）入る") => {}
                _ => body.push_str(&rest[before.len()..rest.len() - next.len()]),
            }
            rest = next;
        }
        body.push_str(rest);
        // FumiLoom only recognizes a page break between two nonempty blocks.
        if page_break && !body[start..].trim().is_empty() {
            body.insert_str(start, "［＃改ページ］\n");
            page_break = false;
        }
        body.push('\n');
    }
    Manuscript {
        title: (!title.is_empty()).then(|| {
            title
                .replace("※［＃始め二重山括弧］", "《")
                .replace("※［＃終わり二重山括弧］", "》")
        }),
        author: (!author.is_empty()).then(|| author.to_owned()),
        body,
    }
}

#[cfg(test)]
mod tests {
    use super::{has_text_header, prepare};

    #[test]
    fn generated_novel_retains_headings_ruby_and_postscript() {
        let book = prepare(
            concat!(
                "星\n作者\n\n［＃区切り線］\n<a href=\"https://example.org/\">https://example.org/</a>\n",
                "［＃改ページ］\n［＃ページの左右中央］\n［＃ここから柱］星［＃ここで柱終わり］\n",
                "［＃３字下げ］［＃大見出し］章［＃大見出し終わり］\n",
                "｜港《みなと》へ［＃ここから後書き］\n続く［＃ここで後書き終わり］\n",
            ),
            true,
            true,
        );
        assert_eq!(book.title.as_deref(), Some("星"));
        assert_eq!(book.author.as_deref(), Some("作者"));
        assert!(book.body.contains("https://example.org/\n"));
        assert!(
            book.body
                .contains("［＃３字下げ］［＃大見出し］章［＃大見出し終わり］")
        );
        assert!(book.body.contains("｜港《みなと》へ\n\n続く"));
        assert!(!book.body.contains('星'));
    }

    #[test]
    fn plain_text_needs_an_unambiguous_header() {
        for text in [
            "一行だけ",
            "一行目\n二行目",
            "旅が始まる。\n風が吹く。\n\n朝",
        ] {
            assert!(!has_text_header(text));
            let book = prepare(text, false, true);
            assert!(book.title.is_none());
            assert_eq!(book.body.trim_end(), text);
        }
        assert!(has_text_header("題\r\n著者\r\n\r\n本文"));
        let text = "　題\r\n　著者\r\n［＃挿絵（cover.jpg）入る］\r\n\r\n前［＃挿絵（挿絵/a.jpg）入る］後［＃未対応］";
        let book = prepare(text, true, false);
        assert_eq!(book.title.as_deref(), Some("題"));
        assert_eq!(book.author.as_deref(), Some("著者"));
        assert_eq!(book.body.trim(), "前後［＃未対応］");
        assert!(prepare(text, true, true).body.contains("cover.jpg"));
    }
}
