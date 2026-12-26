//! リポジトリなど信頼できない場所にある小さな設定ファイルを、上限付きで読む。

use std::io::{self, Read};
use std::path::Path;

/// タスク定義や package.json として読む上限。
pub(crate) const PROJECT_FILE_LIMIT: u64 = 1024 * 1024;

/// 通常ファイルだけを `limit` バイトまで読み、UTF-8 の文字列として返す。
/// デバイスや FIFO は長さが 0 と報告されるため、長さの確認だけでは防げない
/// (`/dev/zero` へのリンクは読み続け、FIFO は書き手が来るまで返らない)。
pub(crate) fn read_to_string(path: &Path, limit: u64) -> Option<String> {
    read_limited(path, limit).ok()
}

fn read_limited(path: &Path, limit: u64) -> io::Result<String> {
    let metadata = path.metadata()?;
    if !metadata.is_file() || metadata.len() > limit {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut text = String::new();
    std::fs::File::open(path)?
        .take(limit.saturating_add(1))
        .read_to_string(&mut text)?;
    // 確認の後に伸びたファイルも上限を超えたら読まなかったことにする
    if text.len() as u64 > limit {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(text)
}

pub(crate) fn read_project_text(path: &Path) -> Option<String> {
    try_read_project_text(path).ok()
}

/// 親を探索する場合は、不在や権限不足をサイズ超過や不正な UTF-8 と区別する。
pub(crate) fn try_read_project_text(path: &Path) -> io::Result<String> {
    let mut text = read_limited(path, PROJECT_FILE_LIMIT)?;
    // npm と同様に、ファイル先頭の UTF-8 BOM を 1 個だけ外す。
    if text.starts_with('\u{feff}') {
        text.remove(0);
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 上限以内の通常ファイルだけを読む() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("Makefile");
        std::fs::write(&path, "build:\n").unwrap();
        assert_eq!(read_to_string(&path, 7).as_deref(), Some("build:\n"));
        assert_eq!(read_to_string(&path, 6), None);
        assert_eq!(read_to_string(&tmp.path().join("missing"), 7), None);
        // ディレクトリは読まない
        assert_eq!(read_to_string(tmp.path(), 7), None);
    }

    #[test]
    fn bomは先頭の一つだけを外し元のバイト数で上限を判定する() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("package.json");
        std::fs::write(&path, "\u{feff}\u{feff}a\u{feff}b").unwrap();
        assert_eq!(
            read_project_text(&path).as_deref(),
            Some("\u{feff}a\u{feff}b")
        );
        let mut text = String::from("\u{feff}");
        text.push_str(&" ".repeat(PROJECT_FILE_LIMIT as usize - text.len()));
        std::fs::write(&path, &text).unwrap();
        assert_eq!(read_project_text(&path).unwrap().len(), text.len() - 3);
        text.push(' ');
        std::fs::write(&path, text).unwrap();
        assert!(read_project_text(&path).is_none());
    }

    #[cfg(unix)]
    #[test]
    fn デバイスやfifoへのリンクは読まずにすぐ返る() {
        use std::os::unix::fs::symlink;
        let tmp = tempfile::tempdir().unwrap();
        let device = tmp.path().join("package.json");
        symlink("/dev/zero", &device).unwrap();
        assert_eq!(read_to_string(&device, PROJECT_FILE_LIMIT), None);
        let fifo = tmp.path().join("Makefile");
        let status = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap();
        assert!(status.success());
        // 書き手のいない FIFO を開くと返らないため、開く前に弾く
        assert_eq!(read_to_string(&fifo, PROJECT_FILE_LIMIT), None);
    }
}
