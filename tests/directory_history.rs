use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn cli(root: &Path, dir: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_zsh-turbo"));
    command
        .current_dir(root.join(dir))
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_STATE_HOME", root.join("state"))
        .env("XDG_CACHE_HOME", root.join("cache"))
        .env("HISTFILE", root.join("history"));
    command
}

fn setup() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    for dir in ["app", "desktop", "app/child", "config/zsh-turbo"] {
        std::fs::create_dir_all(tmp.path().join(dir)).unwrap();
    }
    std::fs::write(tmp.path().join("history"), "pnpm tauri:build\n").unwrap();
    tmp
}

fn record(root: &Path, dir: &str, line: &str) {
    let mut child = cli(root, dir)
        .arg("record")
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(line.as_bytes())
        .unwrap();
    assert!(child.wait().unwrap().success());
}

fn output(command: &mut Command) -> String {
    let output = command.output().unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
#[cfg(unix)]
fn 名前付きパイプの書き手を待たず通常ファイルへのリンクは検索する() {
    use std::os::unix::fs::symlink;
    use std::time::{Duration, Instant};

    let tmp = setup();
    let root = tmp.path();
    let fifo = root.join("pipe");
    assert!(
        Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success()
    );
    let link = root.join("link");
    symlink(root.join("history"), &link).unwrap();
    for name in ["suggest", "complete"] {
        let search = |path: &Path| {
            let mut cmd = cli(root, "app");
            cmd.args([name, "--history-file"])
                .arg(path)
                .args(["--", "pn"]);
            cmd
        };
        assert_eq!(output(&mut search(&link)).trim_end(), "pnpm tauri:build");
        let mut child = search(&fifo).stdout(Stdio::piped()).spawn().unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        while child.try_wait().unwrap().is_none() {
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("{name} が FIFO で停止した");
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let result = child.wait_with_output().unwrap();
        assert!(
            result.status.success() && result.stdout.is_empty(),
            "{result:?}"
        );
    }
}

#[cfg(unix)]
#[test]
fn 履歴と利用記録の保存先がデバイスへのリンクなら置換しない() {
    use std::fs;
    use std::os::unix::fs::symlink;

    let tmp = setup();
    let root = tmp.path();
    fs::write(root.join("app/Makefile"), "build:\n").unwrap();
    record(root, "app", "make build");
    let state = root.join("state/zsh-turbo");
    let history = fs::read_dir(state.join("directory-history"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.extension().is_some_and(|ext| ext == "history"))
        .unwrap();
    let files = [history, state.join("task-usage.json")];
    for path in &files {
        fs::remove_file(path).unwrap();
        symlink("/dev/null", path).unwrap();
    }
    record(root, "app", "make build");
    for path in files {
        assert_eq!(fs::read_link(path).unwrap(), Path::new("/dev/null"));
    }
}

#[test]
fn 候補とghostと履歴メニューは現在のディレクトリだけを検索する() {
    let tmp = setup();
    let root = tmp.path();
    record(root, "desktop", "pnpm tauri:build");
    assert_eq!(output(cli(root, "app").args(["suggest", "pn"])), "");
    record(root, "app", "pnpm run");
    assert_eq!(output(cli(root, "app").args(["suggest", "pn"])), "pnpm run");
    assert_eq!(
        output(cli(root, "desktop").args(["suggest", "pn"])),
        "pnpm tauri:build"
    );
    assert_eq!(output(cli(root, "app/child").args(["suggest", "pn"])), "");
    // シェルは HISTFILE が明示されてもディレクトリを優先する。
    let response = output(cli(root, "app").args([
        "suggest",
        "--directory-history",
        "--ui-list",
        "--history-file",
        root.join("history").to_str().unwrap(),
        "--",
        "pn",
    ]));
    assert!(response.contains("ghost\tpnpm run\n"), "{response}");
    assert!(!response.contains("tauri"), "{response}");
    assert_eq!(
        output(cli(root, "app").args([
            "complete",
            "--directory-history",
            "--strategy",
            "fuzzy",
            "--",
            "pn",
        ])),
        "pnpm run\n"
    );
    // 明示的な履歴ファイルを検索する公開 CLI の使い方も維持する。
    assert_eq!(
        output(cli(root, "app").args([
            "suggest",
            "--history-file",
            root.join("history").to_str().unwrap(),
            "--",
            "pn",
        ])),
        "pnpm tauri:build"
    );
}

#[test]
fn 空の履歴パスを指定するとディレクトリ別履歴を検索する() {
    let tmp = setup();
    let root = tmp.path();
    record(root, "app", "echo directory-history");

    for (subcommand, expected) in [
        ("suggest", "echo directory-history"),
        ("complete", "echo directory-history\n"),
    ] {
        assert_eq!(
            output(cli(root, "app").args([subcommand, "--history-file", "", "--", "echo dir"])),
            expected
        );
    }
}

#[cfg(unix)]
#[test]
fn ディレクトリ別履歴を選ぶとき明示パスのバイト列に左右されない() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let tmp = setup();
    let root = tmp.path();
    record(root, "app", "echo directory-history");

    let mut command = cli(root, "app");
    command
        .args(["suggest", "--directory-history", "--history-file"])
        .arg(OsStr::from_bytes(b"history-\xff"))
        .args(["--", "echo dir"]);
    assert_eq!(output(&mut command), "echo directory-history");
}

#[cfg(target_os = "linux")]
#[test]
fn utf8でない状態ディレクトリと履歴ファイルのパスを保持する() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let tmp = setup();
    let root = tmp.path().join(OsStr::from_bytes(b"profile-\xff"));
    std::fs::create_dir_all(root.join("app")).unwrap();
    record(&root, "app", "echo directory-history");
    assert_eq!(
        output(cli(&root, "app").args(["suggest", "--", "echo dir"])),
        "echo directory-history"
    );
    assert_eq!(
        output(cli(&root, "app").args(["complete", "--", "echo dir"])),
        "echo directory-history\n"
    );

    let history = root.join("history");
    std::fs::write(&history, "echo explicit-history\n").unwrap();
    let mut command = cli(&root, "app");
    command
        .args(["suggest", "--history-file"])
        .arg(history)
        .args(["--", "echo exp"]);
    assert_eq!(output(&mut command), "echo explicit-history");
}

#[test]
fn 日本語とコロンで始まる通常コマンドを保持し空白や制御文字や長すぎる行は記録しない() {
    let tmp = setup();
    let root = tmp.path();
    for line in [
        " echo secret",
        "echo first\necho second",
        "echo\tsecret",
        "echo\0secret",
    ] {
        record(root, "app", line);
    }
    record(root, "app", &format!("echo {}", "x".repeat(4096)));
    assert_eq!(
        output(cli(root, "app").args(["complete", "--strategy", "fuzzy", "--", ""])),
        ""
    );
    record(root, "app", "echo 日本語");
    record(root, "app", ": 123:0;echo literal");
    record(root, "app", "echo trailing\\");
    assert_eq!(
        output(cli(root, "app").args(["suggest", "echo 日"])),
        "echo 日本語"
    );
    assert_eq!(
        output(cli(root, "app").args(["suggest", ": 123"])),
        ": 123:0;echo literal"
    );
    assert_eq!(
        output(cli(root, "app").args(["suggest", "echo trail"])),
        "echo trailing\\"
    );
}

#[test]
fn 記録を無効にした場合と設定が読めない場合は既存履歴を変更しない() {
    let tmp = setup();
    let root = tmp.path();
    record(root, "app", "pnpm run");
    for config in [
        "[suggest]\nrecord_directory_history = false\n",
        "[suggest\n",
    ] {
        std::fs::write(root.join("config/zsh-turbo/config.toml"), config).unwrap();
        record(root, "app", "pnpm tauri:build");
    }
    std::fs::write(root.join("config/zsh-turbo/config.toml"), "").unwrap();
    assert_eq!(output(cli(root, "app").args(["suggest", "pn"])), "pnpm run");
}

#[cfg(unix)]
#[test]
fn 同じ実体のディレクトリは履歴を共有する() {
    let tmp = setup();
    let root = tmp.path();
    std::os::unix::fs::symlink(root.join("app"), root.join("alias")).unwrap();
    record(root, "alias", "pnpm run");
    assert_eq!(output(cli(root, "app").args(["suggest", "pn"])), "pnpm run");
}

#[cfg(unix)]
#[test]
fn 実際のpreexecは通常コマンドも実行前のディレクトリに記録する() {
    let tmp = setup();
    let root = tmp.path();
    let quote = |text: &str| format!("'{}'", text.replace('\'', "'\\''"));
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("shell/init.zsh");
    // 二つの非同期記録のどちらが先に終わっても、両方が読めるまで待つ。
    let script = format!(
        r#"source {}
ZSH_TURBO_CMD={}
_zsh_turbo_preexec 'echo 日本語'
cd ../desktop
_zsh_turbo_preexec 'pnpm tauri:build'
repeat 100; do
    [[ "$("$ZSH_TURBO_CMD" suggest pn)" == 'pnpm tauri:build' &&
       "$(cd ../app && "$ZSH_TURBO_CMD" suggest echo)" == 'echo 日本語' ]] && break
    sleep 0.05
done
"#,
        quote(source.to_str().unwrap()),
        quote(env!("CARGO_BIN_EXE_zsh-turbo")),
    );
    let result = Command::new("zsh")
        .args(["-dfc", &script])
        .current_dir(root.join("app"))
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_STATE_HOME", root.join("state"))
        .env("XDG_CACHE_HOME", root.join("cache"))
        .env("ZDOTDIR", root)
        .env("ZSH_TURBO_RECORD_DIRECTORY_HISTORY", "1")
        .env("ZSH_TURBO_RECORD_TASK_USAGE", "0")
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert_eq!(
        output(cli(root, "app").args(["suggest", "echo"])),
        "echo 日本語"
    );
    assert_eq!(output(cli(root, "app").args(["suggest", "pn"])), "");
    assert_eq!(
        output(cli(root, "desktop").args(["suggest", "pn"])),
        "pnpm tauri:build"
    );
    use std::os::unix::fs::PermissionsExt;
    let history_dir = root.join("state/zsh-turbo/directory-history");
    assert_eq!(
        std::fs::metadata(&history_dir)
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    for file in std::fs::read_dir(history_dir).unwrap() {
        assert_eq!(
            file.unwrap().metadata().unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
}

#[test]
fn 履歴の保存先が決まらなくても履歴を使わない一覧は返し作業ディレクトリへ書かない() {
    let tmp = setup();
    let root = tmp.path();
    std::fs::write(root.join("app/Makefile"), "build:\n\t@true\n").unwrap();
    std::fs::write(root.join("app/notes.txt"), "").unwrap();
    // 相対パスのホームと未設定の XDG_STATE_HOME では、記録と履歴の保存先を決めない
    let relative_home = |command: &mut Command| {
        command.env("HOME", "home").env_remove("XDG_STATE_HOME");
    };
    let mut list = cli(root, "app");
    relative_home(&mut list);
    let files = output(list.args([
        "suggest",
        "--ui-list",
        "--directory-history",
        "--columns",
        "80",
        "--",
        "cat ./no",
    ]));
    assert!(files.starts_with("v1\tfiles\t1\t"), "{files}");
    assert!(files.contains("\nitem\tnotes.txt\t"), "{files}");
    let mut tasks = cli(root, "app");
    relative_home(&mut tasks);
    assert_eq!(
        output(tasks.args(["complete", "--project-only", "--", "make "])),
        "make build\n"
    );
    let mut child = cli(root, "app");
    relative_home(&mut child);
    let mut child = child.arg("record").stdin(Stdio::piped()).spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"make build")
        .unwrap();
    assert!(child.wait().unwrap().success());
    assert!(!root.join("app/home").exists());
}

#[cfg(unix)]
#[test]
fn zsh自身が保存した履歴から末尾の空白を復元し行継続を除外する() {
    let tmp = setup();
    let root = tmp.path();
    let history = root.join("written-history");
    // 非対話 zsh は履歴をディスクへ保存しないため、対話モードで保存先を指定する
    let script = r#"HISTFILE=$1
setopt EXTENDED_HISTORY
HISTSIZE=100
SAVEHIST=100
print -sr -- 'touch file\ '
print -sr -- 'echo trailing\'
print -sr -- 'echo first \
second-part'
print -sr -- ': colon-command'
fc -W "$HISTFILE"
"#;
    for extended in [true, false] {
        let script = if extended {
            script.to_owned()
        } else {
            script.replace("setopt EXTENDED_HISTORY", "unsetopt EXTENDED_HISTORY")
        };
        let saved = Command::new("zsh")
            .args(["-dfi", "-c", &script, "--"])
            .arg(&history)
            .env("ZDOTDIR", root)
            .env("XDG_STATE_HOME", root.join("state"))
            .output()
            .unwrap();
        assert!(saved.status.success(), "{saved:?}");
        let suggest = |query| {
            output(cli(root, "app").args([
                "suggest",
                "--history-file",
                history.to_str().unwrap(),
                "--",
                query,
            ]))
        };
        assert_eq!(suggest("touch"), "touch file\\ ");
        assert_eq!(suggest("echo trailing"), "echo trailing\\");
        assert_eq!(suggest("second"), "");
        assert_eq!(suggest("echo first"), "");
        assert_eq!(suggest(": colon"), ": colon-command");
    }
}
