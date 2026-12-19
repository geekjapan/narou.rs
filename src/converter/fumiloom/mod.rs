mod manuscript;

pub(super) use manuscript::has_text_header;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::device::EpubContext;
use crate::error::{NarouError, Result};

pub(super) fn executable() -> Option<PathBuf> {
    executable_on_path("fumiloom")
}

pub(super) fn executable_on_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(format!("{name}{}", std::env::consts::EXE_SUFFIX)))
        .find(|path| {
            let Ok(metadata) = path.metadata() else {
                return false;
            };
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if metadata.permissions().mode() & 0o111 == 0 {
                    return false;
                }
            }
            metadata.is_file()
        })
}

fn stage_images(body: &str, source: &Path, assets: &Path) -> Result<()> {
    let images = regex::Regex::new(r"［＃[^］\n（]*（([^）\n]+)）入る］")?;
    let mut total = 0;
    let mut seen = std::collections::HashSet::new();
    for captures in images.captures_iter(body) {
        let name = captures.get(1).unwrap().as_str();
        if !seen.insert(name) {
            continue;
        }
        let fail = |reason: &str| NarouError::Conversion(format!("FumiLoom: {name}: {reason}"));
        let file = super::epub::safe_asset_path(source, name)
            .filter(|path| path.is_file())
            .ok_or_else(|| fail("画像がないか、作業ディレクトリ外です"))?;
        let ext = Path::new(name)
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        if !matches!(ext.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "png") {
            return Err(fail("PNG または JPEG が必要です"));
        }
        let size = file.metadata()?.len();
        if seen.len() > 128 || size > 8 * 1024 * 1024 || total + size > 32 * 1024 * 1024 {
            return Err(fail("画像上限を超えました (128枚、各8 MiB、合計32 MiB)"));
        }
        total += size;
        let dest = assets.join(name);
        fs::create_dir_all(dest.parent().unwrap())?;
        fs::copy(file, dest).map_err(|e| fail(&e.to_string()))?;
    }
    Ok(())
}

fn diagnostic(line: &str, body: &str) -> String {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else {
        return line.to_owned();
    };
    let span = &value["span"];
    let excerpt = span["start"]
        .as_u64()
        .zip(span["end"].as_u64())
        .and_then(|(a, b)| body.get(a as usize..b as usize))
        .filter(|s| s.starts_with("［＃") && s.ends_with('］') && !s.contains('\n'));
    match excerpt {
        Some(tag) => format!("{}: {tag}", value["code"].as_str().unwrap_or(line)),
        None => line.to_owned(),
    }
}

pub(super) fn convert(
    input: &Path,
    output: &Path,
    header: Option<&EpubContext>,
    include_illust: bool,
    horizontal: bool,
) -> Result<PathBuf> {
    let tool = executable().ok_or_else(|| {
        NarouError::Conversion(
            "FumiLoom CLI が見つかりません。fumiloom を PATH に追加してください".into(),
        )
    })?;
    let text = fs::read_to_string(input)?;
    let book = manuscript::prepare(&text, header.is_some(), include_illust);
    let work = tempfile::Builder::new()
        .prefix(".fumiloom-")
        .tempdir_in(output)?;
    let assets = work.path().join("images");
    fs::create_dir(&assets)?;
    if include_illust {
        stage_images(&book.body, input.parent().unwrap_or(output), &assets)?;
    }
    fs::write(work.path().join("book.txt"), &book.body)?;
    let mut command = Command::new(tool);
    crate::compat::configure_hidden_console_command(&mut command);
    command
        .current_dir(work.path())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .args([
            "convert",
            "book.txt",
            "--from",
            "aozora",
            "--web-novel",
            "--encoding",
            "utf-8",
            "--to",
            "epub",
            "--diagnostics-format",
            "json",
            "--resource-root",
            "images",
            "--writing-mode",
            if horizontal { "horizontal" } else { "vertical" },
            "-o",
            "book.epub",
        ]);
    if let Some(title) = book
        .title
        .as_deref()
        .or_else(|| header.map(|n| n.title.as_str()))
    {
        command.arg("--title").arg(title);
    }
    if let Some(author) = book
        .author
        .as_deref()
        .or_else(|| header.map(|n| n.author.as_str()))
    {
        command.arg("--author").arg(author);
    }
    let result = command
        .output()
        .map_err(|e| NarouError::Conversion(format!("FumiLoom: {e}")))?;
    let messages = String::from_utf8_lossy(&result.stderr)
        .lines()
        .map(|line| diagnostic(line, &book.body))
        .collect::<Vec<_>>()
        .join("\n");
    if !result.status.success() {
        return Err(NarouError::Conversion(format!(
            "FumiLoom ({}): {messages}",
            result.status
        )));
    }
    if !messages.is_empty() {
        eprintln!("[WARNING] FumiLoom: {messages}");
    }
    let staged = work.path().join("book.epub");
    if !staged.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return Err(NarouError::Conversion(
            "FumiLoom: EPUB が生成されませんでした".into(),
        ));
    }
    super::epub_check::validate(&staged)
        .map_err(|e| NarouError::Conversion(format!("FumiLoom: 不正な EPUB: {e}")))?;
    let path = output
        .join(input.file_name().unwrap())
        .with_extension("epub");
    fs::rename(staged, &path)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_failures_name_the_resource() {
        let root = tempfile::tempdir().unwrap();
        let output = root.path().join("images");
        fs::write(root.path().join("test.gif"), b"GIF").unwrap();
        fs::File::create(root.path().join("large.png"))
            .unwrap()
            .set_len(8 * 1024 * 1024 + 1)
            .unwrap();
        for name in ["../outside.png", "missing.jpg", "test.gif", "large.png"] {
            let body = format!("［＃挿絵（{name}）入る］");
            let error = stage_images(&body, root.path(), &output).unwrap_err();
            assert!(error.to_string().contains(name));
        }
        assert!(!output.exists());
    }

    #[test]
    fn image_diagnostic_uses_utf8_byte_span() {
        let tag = "［＃挿絵（挿絵/1.jpg）入る］";
        let body = format!("前\n{tag}");
        let json = serde_json::json!({"code":"image-invalid","span":{"start":4,"end":body.len()}});
        assert_eq!(
            diagnostic(&json.to_string(), &body),
            format!("image-invalid: {tag}")
        );
    }
}
