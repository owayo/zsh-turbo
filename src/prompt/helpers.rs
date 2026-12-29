use std::io::Read as _;
#[cfg(unix)]
use std::os::unix::process::CommandExt as _;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const CMD_TIMEOUT: Duration = Duration::from_millis(500);

/// 500ms のタイムアウト付きでコマンドを実行し、成功時の出力を返す。
/// stdout/stderr は別スレッドで並行 drain し、pipe バッファ満杯による
/// 子プロセスの書き込みブロック（デッドロック）を防ぐ。
pub fn run_cmd(cmd: &str, args: &[&str]) -> Option<String> {
    run_cmd_inner(cmd, args, true, CMD_TIMEOUT)
}

/// 500ms のタイムアウト付きでコマンドを実行し、stdout がある場合だけ返す。
pub fn run_cmd_stdout(cmd: &str, args: &[&str]) -> Option<String> {
    run_cmd_inner(cmd, args, false, CMD_TIMEOUT)
}

/// 行頭・行末の空白にも意味のある出力を、標準エラーを混ぜずに返す。
pub(super) fn run_cmd_raw_stdout(cmd: &str, args: &[&str]) -> Option<String> {
    let output = run_cmd_core(cmd, args, &[], None, CMD_TIMEOUT, true)?;
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub(crate) fn run_cmd_inner(
    cmd: &str,
    args: &[&str],
    stderr_fallback: bool,
    timeout: Duration,
) -> Option<String> {
    let output = run_cmd_core(cmd, args, &[], None, timeout, true)?;
    command_text(&output, stderr_fallback).map(|text| text.trim().to_owned())
}

/// プロジェクトの設定を読まない場所。ヘルプや補完の生成は入力しただけ・バックグラウンドで動くため、
/// 信頼できないリポジトリの `.yarnrc.yml` の `yarnPath` などを起動しないよう、カレントディレクトリで実行しない
pub(crate) const NEUTRAL_DIR: &str = "/";

/// 成功したときの stdout だけを返す。補完の生成コマンド向けに、プロジェクトの設定を読まない場所で実行する
pub(crate) fn run_generator(cmd: &str, args: &[&str], timeout: Duration) -> Option<String> {
    let output = run_cmd_core(cmd, args, &[], Some(Path::new(NEUTRAL_DIR)), timeout, true)?;
    command_text(&output, false).map(|text| text.trim().to_owned())
}

/// 終了コードに関わらず出力を返す。`npm --help` のように、使い方を表示して 1 で終わるコマンド向け。
pub(crate) fn run_cmd_any_status(
    cmd: &str,
    args: &[&str],
    env: &[(&str, &str)],
    timeout: Duration,
) -> Option<String> {
    let output = run_cmd_core(cmd, args, env, Some(Path::new(NEUTRAL_DIR)), timeout, false)?;
    // ヘルプの先頭行も字下げでオプションや使用例を判別する。
    command_text(&output, true).map(|text| text.into_owned())
}

fn command_text(
    output: &std::process::Output,
    stderr_fallback: bool,
) -> Option<std::borrow::Cow<'_, str>> {
    let stdout = String::from_utf8_lossy(&output.stdout);
    if !stdout.trim().is_empty() {
        return Some(stdout);
    }
    stderr_fallback.then(|| String::from_utf8_lossy(&output.stderr))
}

fn run_cmd_core(
    cmd: &str,
    args: &[&str],
    env: &[(&str, &str)],
    dir: Option<&Path>,
    timeout: Duration,
    require_success: bool,
) -> Option<std::process::Output> {
    let mut command = Command::new(crate::executable::resolve(cmd).ok()?);
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    command
        .args(args)
        .envs(env.iter().copied())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    command.process_group(0);
    let mut child = command.spawn().ok()?;

    let stdout_pipe = child.stdout.take()?;
    let stderr_pipe = child.stderr.take()?;

    // 別スレッドで pipe を空にし続け、子プロセスのブロックを防ぐ。
    let (done, completions) = mpsc::channel();
    let stdout_done = done.clone();
    let stdout_thread = std::thread::spawn(move || read_pipe(stdout_pipe, stdout_done));
    let stderr_thread = std::thread::spawn(move || read_pipe(stderr_pipe, done));

    let Some(status) = wait_for_output(&mut child, completions, timeout, require_success) else {
        // 別グループへ移った子孫が pipe を保持していても、読み取りの終了は待たない。
        terminate_command(&mut child);
        return None;
    };

    let stdout_buf = stdout_thread.join().unwrap_or_default();
    let stderr_buf = stderr_thread.join().unwrap_or_default();

    if stdout_buf.len() > OUTPUT_LIMIT || stderr_buf.len() > OUTPUT_LIMIT {
        return None;
    }
    Some(std::process::Output {
        status,
        stdout: stdout_buf,
        stderr: stderr_buf,
    })
}

const OUTPUT_LIMIT: usize = 4 * 1024 * 1024;

fn read_pipe(pipe: impl std::io::Read, done: mpsc::Sender<()>) -> Vec<u8> {
    let mut buf = Vec::new();
    let _ = pipe.take(OUTPUT_LIMIT as u64 + 1).read_to_end(&mut buf);
    let _ = done.send(());
    buf
}

fn wait_for_output(
    child: &mut Child,
    completions: mpsc::Receiver<()>,
    timeout: Duration,
    require_success: bool,
) -> Option<ExitStatus> {
    let start = Instant::now();
    let remaining = || timeout.checked_sub(start.elapsed());
    let mut pending = 2;
    let mut delay = Duration::from_micros(250);
    let poll = Duration::from_millis(10);
    let status = loop {
        if let Some(status) = child.try_wait().ok()? {
            break status;
        }
        if pending == 0 {
            // 出力を先に閉じるコマンドでは、終了確認の間隔を徐々に広げる。
            std::thread::sleep(delay.min(remaining()?));
            delay = (delay * 2).min(poll);
            continue;
        }
        // 通常は EOF ですぐ起きる。子孫がパイプを保持していても親の失敗を検出する。
        match completions.recv_timeout(poll.min(remaining()?)) {
            Ok(()) => pending -= 1,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return None,
        }
    };
    if require_success && !status.success() {
        return None;
    }
    for _ in 0..pending {
        completions.recv_timeout(remaining()?).ok()?;
    }
    Some(status)
}

fn terminate_command(child: &mut Child) {
    #[cfg(unix)]
    {
        let killed_group = i32::try_from(child.id())
            .ok()
            .is_some_and(|group| unsafe { kill_process_group(group) } == 0);
        if !killed_group {
            let _ = child.kill();
        }
    }
    #[cfg(not(unix))]
    let _ = child.kill();

    let _ = child.wait();
}

#[cfg(unix)]
unsafe fn kill_process_group(group: i32) -> i32 {
    unsafe extern "C" {
        fn kill(pid: i32, signal: i32) -> i32;
    }

    // 負の PID は、その絶対値をプロセスグループ ID として扱う。
    unsafe { kill(-group, 9) }
}

pub fn truncate_path(path: &str, max_components: usize, symbol: &str) -> String {
    if max_components == 0 {
        return path.to_owned();
    }
    let parts: Vec<&str> = path.split('/').collect();
    if parts.len() <= max_components.saturating_add(1) {
        return path.to_string();
    }
    let first = parts[0];
    let last_parts = &parts[parts.len() - max_components..];
    format!("{first}/{symbol}/{}", last_parts.join("/"))
}

pub fn has_marker_file(dir: &Path, markers: &[&str]) -> bool {
    let suffixes: Vec<_> = markers
        .iter()
        .filter(|marker| marker.contains('*'))
        .map(|marker| marker.trim_start_matches('*'))
        .collect();
    for ancestor in dir.ancestors() {
        if markers
            .iter()
            .filter(|marker| !marker.contains('*'))
            .any(|marker| ancestor.join(marker).exists())
        {
            return true;
        }
        // 接尾辞が複数あっても、各ディレクトリの一覧は一度だけ読む。
        if !suffixes.is_empty()
            && let Ok(mut entries) = std::fs::read_dir(ancestor)
            && entries.any(|entry| {
                entry.is_ok_and(|entry| {
                    let name = entry.file_name();
                    let name = name.to_string_lossy();
                    suffixes.iter().any(|&suffix| name.ends_with(suffix))
                })
            })
        {
            return true;
        }
    }
    false
}

pub fn extract_version(text: &str) -> String {
    let text = text.trim();
    // Java の GA 版 (`openjdk version "25"`) のようにドットの無い版数もあるため、
    // ドット付きが無ければ最初の数字の語を使い、出力全文をそのまま表示しない。
    let mut without_dot = None;
    for word in text.split_whitespace() {
        let Some(start) = word.find(|c: char| c.is_ascii_digit()) else {
            continue;
        };
        let version = word[start..].trim_end_matches(|c: char| {
            !c.is_ascii_alphanumeric() && c != '.' && c != '-' && c != '_'
        });
        if !version.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            continue;
        }
        if version.contains('.') {
            return format!("v{version}");
        }
        without_dot.get_or_insert(version);
    }
    without_dot.map_or_else(|| text.to_string(), |version| format!("v{version}"))
}

pub fn find_up(dir: &Path, filename: &str) -> Option<std::path::PathBuf> {
    let mut current = Some(dir);
    while let Some(d) = current {
        let candidate = d.join(filename);
        if candidate.exists() {
            return Some(candidate);
        }
        current = d.parent();
    }
    None
}

/// package.json のルートにある名前とバージョンをまとめて読む。
pub(super) fn package_label(json: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    Some(format!(
        "{}@{}",
        value.get("name")?.as_str()?,
        value.get("version")?.as_str()?
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── truncate_path のテスト ───────────────────────────────────

    #[test]
    fn truncate_path_long_path() {
        let result = truncate_path("~/a/b/c/d", 2, "\u{2026}");
        assert_eq!(result, "~/\u{2026}/c/d");
    }

    #[test]
    fn truncate_path_short_path_unchanged() {
        // "~/a/b" は 3 要素なので、max_components=2 ならそのまま返る。
        assert_eq!(truncate_path("~/a/b", 2, "\u{2026}"), "~/a/b");
    }

    #[test]
    fn truncate_path_exact_boundary() {
        // "~/a/b/c" は境界ちょうどなので、省略せずに返す。
        assert_eq!(truncate_path("~/a/b/c", 3, "\u{2026}"), "~/a/b/c");
    }

    #[test]
    fn truncate_path_with_max_one() {
        let result = truncate_path("~/a/b/c/d", 1, "...");
        assert_eq!(result, "~/.../d");
    }

    #[test]
    fn truncate_path_single_component() {
        assert_eq!(truncate_path("~", 2, "\u{2026}"), "~");
    }

    #[test]
    fn truncate_path_absolute_path() {
        // 絶対パスは先頭が空文字列のため "/.../c/d" の形式になる
        assert_eq!(truncate_path("/a/b/c/d", 2, "\u{2026}"), "/\u{2026}/c/d");
    }

    #[test]
    fn truncate_path_empty_string() {
        // 空文字列は分割しても 1 要素 (空) なのでそのまま返る
        assert_eq!(truncate_path("", 2, "\u{2026}"), "");
    }

    #[test]
    fn 表示階層数がゼロならルートを含めてパスを省略しない() {
        for path in ["/", "~", "~/work/src", "/usr/local/bin"] {
            assert_eq!(truncate_path(path, 0, "…"), path);
        }
    }

    #[test]
    fn truncate_path_root_path() {
        // "/" は分割すると 2 要素 (空, 空) なので max=2 (境界) より大きくはなく返る
        assert_eq!(truncate_path("/", 2, "\u{2026}"), "/");
    }

    #[test]
    fn truncate_path_最大要素数でもオーバーフローしない() {
        assert_eq!(truncate_path("~/a/b", usize::MAX, "\u{2026}"), "~/a/b");
    }

    #[test]
    fn truncate_path_japanese_path() {
        // マルチバイト文字を含むパスでもパニックしない
        let result = truncate_path("~/プロジェクト/サブ/フォルダ/ファイル", 2, "\u{2026}");
        assert!(result.contains("\u{2026}"));
        assert!(result.contains("ファイル"));
    }

    // ── extract_version のテスト ─────────────────────────────────

    #[test]
    fn extract_version_node() {
        assert_eq!(extract_version("v18.12.0"), "v18.12.0");
    }

    #[test]
    fn extract_version_node_with_prefix() {
        assert_eq!(extract_version("node v18.12.0"), "v18.12.0");
    }

    #[test]
    fn extract_version_rustc() {
        assert_eq!(extract_version("rustc 1.75.0"), "v1.75.0");
    }

    #[test]
    fn extract_version_go() {
        assert_eq!(
            extract_version("go version go1.21.5 darwin/arm64"),
            "v1.21.5"
        );
    }

    #[test]
    fn extract_version_go_plain() {
        assert_eq!(extract_version("1.21.5"), "v1.21.5");
    }

    #[test]
    fn extract_version_java_stderr_output() {
        assert_eq!(
            extract_version("openjdk version \"21.0.2\" 2024-01-16"),
            "v21.0.2"
        );
    }

    #[test]
    fn extract_version_python() {
        assert_eq!(extract_version("Python 3.12.0"), "v3.12.0");
    }

    #[test]
    fn extract_version_no_version_returns_original() {
        assert_eq!(extract_version("hello world"), "hello world");
    }

    #[test]
    fn extract_version_ドットの無いjavaのga版は版数だけを返す() {
        let banner = "openjdk version \"25\" 2025-09-16\n\
                      OpenJDK Runtime Environment Temurin-25+36 (build 25+36)\n\
                      OpenJDK 64-Bit Server VM Temurin-25+36 (build 25+36, mixed mode, sharing)";
        assert_eq!(extract_version(banner), "v25");
    }

    #[test]
    fn extract_version_ドット付きの版数をドットの無い数字より優先する() {
        assert_eq!(extract_version("tool 64 build 1.2.3"), "v1.2.3");
    }

    #[test]
    fn run_cmd_reads_stderr_when_stdout_is_empty() {
        assert_eq!(
            run_cmd("sh", &["-c", "printf 'v21.0.2\\n' >&2"]),
            Some("v21.0.2".to_string())
        );
    }

    #[test]
    fn run_cmd_prefers_stdout_over_stderr() {
        assert_eq!(
            run_cmd("sh", &["-c", "printf 'stdout\\n'; printf 'stderr\\n' >&2"]),
            Some("stdout".to_string())
        );
    }

    #[test]
    fn run_cmd_stdout_標準エラーだけならnone() {
        assert_eq!(
            run_cmd_stdout("sh", &["-c", "printf 'stderr\\n' >&2"]),
            None
        );
    }

    #[test]
    fn パッケージ名とバージョンはルート直下の文字列から取得する() {
        for (json, expected) in [
            (r#"{ "name": "demo", "version": "1.0" }"#, Some("demo@1.0")),
            (
                r#"{"scripts":{"name":"wrong"},"name":"a\"b","version":""}"#,
                Some("a\"b@"),
            ),
            (r#"{"name":"demo"}"#, None),
            (r#"{"nested":{"name":"demo"},"version":"1"}"#, None),
            (r#"{"name":"demo","version":1}"#, None),
            ("{", None),
        ] {
            assert_eq!(package_label(json).as_deref(), expected, "{json}");
        }
    }

    // ── has_marker_file のテスト ────────────────────────────────

    #[test]
    fn has_marker_file_exact_match() {
        // 一時ディレクトリにマーカーファイルを作成して検出を確認する
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Cargo.toml"), "").unwrap();
        assert!(has_marker_file(dir.path(), &["Cargo.toml"]));
    }

    #[test]
    fn has_marker_file_no_match() {
        // マーカーが存在しないディレクトリでは false を返す
        let dir = tempfile::tempdir().unwrap();
        assert!(!has_marker_file(dir.path(), &["nonexistent.txt"]));
    }

    #[test]
    fn has_marker_file_glob_pattern() {
        // ワイルドカード付きマーカー (*.rs) でファイルを検出する
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("main.rs"), "").unwrap();
        assert!(has_marker_file(dir.path(), &["*.rs"]));
    }

    #[test]
    fn has_marker_file_glob_no_match() {
        // ワイルドカードに一致するファイルがない場合は false
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("main.py"), "").unwrap();
        assert!(!has_marker_file(dir.path(), &["*.rs"]));
    }

    #[test]
    fn has_marker_file_traverses_to_parent() {
        // 子ディレクトリから親のマーカーファイルを発見できることを確認する
        let parent = tempfile::tempdir().unwrap();
        let child = parent.path().join("subdir");
        std::fs::create_dir(&child).unwrap();
        std::fs::write(parent.path().join("Cargo.toml"), "").unwrap();
        assert!(has_marker_file(&child, &["Cargo.toml"]));
    }

    #[test]
    fn 親の複数の接尾辞と子の固定名を同じ探索で判定する() {
        let parent = tempfile::tempdir().unwrap();
        let child = parent.path().join("subdir");
        std::fs::create_dir(&child).unwrap();
        std::fs::write(parent.path().join("module.tofu.json"), "{}").unwrap();
        let markers = ["*.tf", "*.tf.json", "*.tofu", "*.tofu.json", ".terraform"];
        assert!(has_marker_file(&child, &markers));
        std::fs::remove_file(parent.path().join("module.tofu.json")).unwrap();
        assert!(!has_marker_file(&child, &markers));
        std::fs::create_dir(child.join(".terraform")).unwrap();
        assert!(has_marker_file(&child, &markers));
    }

    // ── find_up のテスト ────────────────────────────────────────

    #[test]
    fn find_up_in_current_dir() {
        // カレントディレクトリに対象ファイルがある場合
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("target.txt");
        std::fs::write(&target, "").unwrap();
        assert_eq!(find_up(dir.path(), "target.txt"), Some(target));
    }

    #[test]
    fn find_up_in_parent_dir() {
        // 親ディレクトリにある場合、子から探索して発見する
        let parent = tempfile::tempdir().unwrap();
        let child = parent.path().join("child");
        std::fs::create_dir(&child).unwrap();
        let target = parent.path().join("found.txt");
        std::fs::write(&target, "").unwrap();
        assert_eq!(find_up(&child, "found.txt"), Some(target));
    }

    #[test]
    fn find_up_not_found() {
        // どの階層にも存在しないファイルは None を返す
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(find_up(dir.path(), "no_such_file.xyz"), None);
    }

    // ── run_cmd 追加テスト ──────────────────────────────────────

    #[test]
    fn 両方の出力を先に閉じても終了コードと期限を確認する() {
        let script = "printf ok; exec 1>&- 2>&-; sleep 0.02; exit 1";
        assert_eq!(run_cmd_stdout("sh", &["-c", script]), None);
        assert_eq!(
            run_cmd_any_status("sh", &["-c", script], &[], CMD_TIMEOUT).as_deref(),
            Some("ok")
        );
        assert_eq!(
            run_cmd_inner(
                "sh",
                &["-c", "printf ok; exec 1>&- 2>&-; sleep 5"],
                false,
                Duration::from_millis(100),
            ),
            None
        );
    }

    #[test]
    fn run_cmd_timeout_returns_none() {
        // タイムアウト超過で None を返すことを確認する（sleep 10 は 500ms を超える）
        assert_eq!(run_cmd("sleep", &["10"]), None);
    }

    #[cfg(unix)]
    #[test]
    fn run_cmd_timeout_は子孫プロセスも終了する() {
        let tmp = tempfile::tempdir().unwrap();
        let marker = tmp.path().join("survived");
        let marker_arg = marker.to_string_lossy();
        let script = r#"(sleep 1; printf survived > "$1") & wait"#;

        assert_eq!(run_cmd("sh", &["-c", script, "sh", &marker_arg]), None);
        std::thread::sleep(Duration::from_millis(700));
        assert!(
            !marker.exists(),
            "タイムアウト後に子孫プロセスが実行を継続している"
        );
    }

    #[cfg(unix)]
    #[test]
    fn 親が成功終了しても出力パイプを保持する子孫はタイムアウトで終了する() {
        let tmp = tempfile::tempdir().unwrap();
        let marker = tmp.path().join("survived");
        let marker_arg = marker.to_string_lossy();
        // 親は待たずに終了するが、子孫が stdout/stderr を保持している。
        let script = r#"(sleep 1; printf survived > "$1") & exit 0"#;
        assert_eq!(run_cmd("sh", &["-c", script, "sh", &marker_arg]), None);
        std::thread::sleep(Duration::from_millis(700));
        assert!(
            !marker.exists(),
            "出力待ちのタイムアウト後も子孫が動いている"
        );
    }

    #[cfg(unix)]
    #[test]
    fn 別のプロセスグループがパイプを保持しても終了を待たない() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().to_owned();
        let script = root.join("holder.py");
        std::fs::write(&script, "import os, sys, time\nfrom pathlib import Path\nos.setsid()\nroot = Path(sys.argv[1])\n(root / 'ready').touch()\nwhile root.exists() and not (root / 'release').exists():\n    time.sleep(0.01)\n(root / 'done').touch()\n").unwrap();
        let (sender, receiver) = std::sync::mpsc::channel();
        let worker = {
            let root = root.clone();
            std::thread::spawn(move || {
                let result = run_cmd(
                    "sh",
                    &[
                        "-c",
                        r#"python3 "$1" "$2" & while [ ! -f "$2/ready" ]; do sleep 0.01; done; exit 0"#,
                        "sh",
                        script.to_str().unwrap(),
                        root.to_str().unwrap(),
                    ],
                );
                sender.send(result).unwrap();
            })
        };
        let result = receiver.recv_timeout(Duration::from_secs(5));
        // 旧実装でもテストを停止でき、意図的に別グループへ移した子孫を残さないよう解放する。
        std::fs::write(root.join("release"), b"").unwrap();
        let cleanup = Instant::now();
        while !root.join("done").exists() && cleanup.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
        }
        worker.join().unwrap();
        assert!(root.join("done").exists(), "子孫の解放を確認できない");
        assert!(
            root.join("ready").exists(),
            "子孫が別グループへ移る前に終了した"
        );
        assert_eq!(result.unwrap(), None);
    }

    #[test]
    fn 出力上限ちょうどは受け取り超過した出力は採用しない() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("output");
        let limit = 4 * 1024 * 1024;
        let bytes = vec![b'x'; limit + 1];
        for len in [limit, limit + 1] {
            std::fs::write(&path, &bytes[..len]).unwrap();
            for (script, stderr_fallback) in [(r#"cat "$1""#, false), (r#"cat "$1" >&2"#, true)] {
                let output = run_cmd_inner(
                    "sh",
                    &["-c", script, "sh", path.to_str().unwrap()],
                    stderr_fallback,
                    Duration::from_secs(20),
                );
                assert_eq!(
                    output.as_deref().map(str::len),
                    (len == limit).then_some(limit),
                    "{script}: {len} bytes"
                );
            }
        }
    }

    #[test]
    fn run_cmd_failure_returns_none() {
        // 終了コードが非 0 のコマンドは None を返す
        assert_eq!(run_cmd("sh", &["-c", "exit 1"]), None);
    }

    #[test]
    fn run_cmd_handles_large_output_without_deadlock() {
        // pipe バッファ (約 64KB) を超える出力でもデッドロックせず、
        // タイムアウトしないことを確認する。並行 drain の回帰テスト。
        // 256 KB 相当のデータを yes で生成し、head で打ち切る。
        let result = run_cmd("sh", &["-c", "yes 'x' | head -c 262144"]);
        assert!(
            result.is_some(),
            "大量出力でデッドロックまたはタイムアウトしている"
        );
        let out = result.unwrap();
        assert!(
            out.len() > 1024,
            "出力が短すぎる（pipe drain が機能していない可能性）: {} bytes",
            out.len()
        );
    }
}
