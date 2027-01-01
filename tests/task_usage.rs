use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn cli(root: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_zsh-turbo"));
    command
        .current_dir(root.join("project"))
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_STATE_HOME", root.join("state"))
        .env("XDG_CACHE_HOME", root.join("cache"))
        .env_remove("HISTFILE");
    command
}

fn setup(makefile: &str, history: &str) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(tmp.path().join("project")).unwrap();
    std::fs::create_dir_all(tmp.path().join("config/zsh-turbo")).unwrap();
    std::fs::write(tmp.path().join("project/Makefile"), makefile).unwrap();
    std::fs::write(tmp.path().join("history"), history).unwrap();
    tmp
}

fn ui_list(root: &Path, buffer: &str) -> String {
    let output = cli(root)
        .args(["suggest", "--ui-list", "--history-file"])
        .arg(root.join("history"))
        .args(["--", buffer])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

fn suggest(root: &Path, buffer: &str) -> String {
    let output = cli(root)
        .args(["suggest", "--history-file"])
        .arg(root.join("history"))
        .args(["--", buffer])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

fn record(root: &Path, line: &str) {
    let mut child = cli(root)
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

fn store(root: &Path) -> String {
    std::fs::read_to_string(root.join("state/zsh-turbo/task-usage.json")).unwrap_or_default()
}

/// 応答から (ghost, select, item の BUFFER の並び) を取り出す
fn parse(response: &str) -> (Option<&str>, Option<&str>, Vec<&str>) {
    let field = |tag: &str| {
        response
            .lines()
            .find_map(|line| line.strip_prefix(tag)?.strip_prefix('\t'))
    };
    let items = response
        .lines()
        .filter_map(|line| line.strip_prefix("item\t")?.split_once('\t'))
        .map(|(_, value)| value)
        .collect();
    (field("ghost"), field("select"), items)
}

#[test]
fn yarnのスクリプト引数だけ選択したワークスペースからパスを補完する() {
    let tmp = setup("", "");
    let root = tmp.path();
    let project = root.join("project");
    let ui = project.join("apps/ui kit");
    std::fs::create_dir_all(ui.join("src")).unwrap();
    std::fs::create_dir(project.join("src")).unwrap();
    std::fs::write(project.join("package.json"), r#"{"workspaces":["apps/*"]}"#).unwrap();
    let manifest = r#"{"name":"@demo/ui","scripts":{"build:ui":"true"}}"#;
    std::fs::write(ui.join("package.json"), manifest).unwrap();
    std::fs::write(ui.join("src/ui file"), "").unwrap();
    std::fs::write(project.join("src/root"), "").unwrap();

    let run = "yarn  workspace @demo/ui  run build:ui";
    for (input, expected) in [
        ("src/", "src/ui\\ file "),
        ("--file=\"src/u", "--file=\"src/ui file\" "),
        ("'a;b' src/", "'a;b' src/ui\\ file "),
        (">src/", ">src/root "),
        ("2>log src/", "2>log src/ui\\ file "),
        ("&& cat src/", "&& cat src/root "),
        ("| cat src/", "| cat src/root "),
    ] {
        let response = ui_list(root, &format!("{run} {input}"));
        assert_eq!(
            parse(&response).2,
            [format!("{run} {expected}")],
            "{response}"
        );
    }
    let chained = format!("echo 前 && {run} src/");
    assert_eq!(
        parse(&ui_list(root, &chained)).2,
        [format!("{chained}ui\\ file ")]
    );
    let absolute = format!("{run} \"{}/src/", project.display());
    assert_eq!(
        parse(&ui_list(root, &absolute)).2,
        [format!("{absolute}root\" ")]
    );
    for input in [
        "yarn workspace missing run build src/",
        "yarn workspace @demo/ui run other src/",
    ] {
        assert!(parse(&ui_list(root, input)).2.is_empty(), "{input}");
    }
    std::fs::create_dir(project.join("apps/other")).unwrap();
    std::fs::write(project.join("apps/other/package.json"), manifest).unwrap();
    assert!(parse(&ui_list(root, &format!("{run} src/"))).2.is_empty());
}

#[test]
fn yarnの履歴と利用記録はワークスペース間で混ぜない() {
    let tmp = setup("", "yarn  workspace  @demo/ui run test\n");
    let root = tmp.path();
    let project = root.join("project");
    std::fs::write(
        project.join("package.json"),
        r#"{"workspaces":["apps/*"],"scripts":{"build":"true","test":"true"}}"#,
    )
    .unwrap();
    for name in ["ui", "api"] {
        let dir = project.join("apps").join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("package.json"),
            format!(r#"{{"name":"@demo/{name}","scripts":{{"build":"true","test":"true"}}}}"#),
        )
        .unwrap();
    }
    let ui = "yarn workspace @demo/ui run";
    let api = "yarn workspace @demo/api run";
    for line in [
        "yarn workspace @demo/ui",
        "yarn workspace @demo/ui run missing",
        "yarn workspace @demo/ui run test --cwd other",
        "yarn workspace @demo/other run test",
    ] {
        record(root, line);
    }
    assert!(store(root).is_empty());
    assert_eq!(parse(&ui_list(root, ui)).1, Some("2"));
    assert_eq!(parse(&ui_list(root, api)).1, Some("1"));
    record(root, "yarn  workspace @demo/api run test");
    assert_eq!(
        suggest(root, api).trim_end(),
        "yarn workspace @demo/api run test"
    );
    assert_eq!(suggest(root, "yarn run").trim_end(), "yarn run build");
}

#[test]
fn nodeの親パッケージのタスクを実行場所の利用記録と履歴で選ぶ() {
    let tmp = setup("", "node --run test -- --watch\n");
    let root = tmp.path();
    std::fs::write(
        root.join("package.json"),
        r#"{"scripts":{"build":"true","test":"true"}}"#,
    )
    .unwrap();
    let response = ui_list(root, "node --run");
    let (ghost, select, items) = parse(&response);
    assert_eq!(items, ["node --run build", "node --run test"]);
    assert_eq!(ghost, Some("node --run test"));
    assert_eq!(select, Some("2"));
    record(root, "node --run missing");
    assert!(store(root).is_empty());
    for _ in 0..4 {
        record(root, "node --run build");
    }
    assert_eq!(suggest(root, "node --run").trim_end(), "node --run build");
    assert_eq!(parse(&ui_list(root, "node --run")).1, Some("1"));
}

#[test]
fn よく使うタスクを初期選択とghostにしディレクトリでの利用が重なると上書きする() {
    let tmp = setup(
        "build:\ncheck:\ninstall:\ntest:\n",
        "make install\nmake install\nmake test\n",
    );
    let root = tmp.path();

    // 履歴全体では install が多いので、名前順の先頭 build ではなく install を選ぶ
    let response = ui_list(root, "make");
    let (ghost, select, items) = parse(&response);
    assert_eq!(
        items,
        ["make build", "make check", "make install", "make test"]
    );
    assert_eq!(
        (ghost, select),
        (Some("make install"), Some("3")),
        "{response}"
    );
    assert_eq!(suggest(root, "make"), "make install");
    // 絞り込み中も同じ規則で選ぶ
    let response = ui_list(root, "make ");
    assert!(response.contains("ghost\tmake install\n"), "{response}");
    let response = ui_list(root, "make t");
    let (ghost, select, _) = parse(&response);
    assert_eq!((ghost, select), (Some("make test"), Some("1")));

    // このディレクトリで test を重ねて使うと上書きする
    for _ in 0..3 {
        record(root, "make test");
    }
    let response = ui_list(root, "make");
    let (ghost, select, _) = parse(&response);
    assert_eq!((ghost, select), (Some("make test"), Some("4")));
    assert_eq!(suggest(root, "make"), "make test");

    // 先頭が空白の行・定義にないタスクは記録しない
    record(root, " make build");
    record(root, "make unknown");
    let saved = store(root);
    assert!(saved.contains(r#""task":"test""#), "{saved}");
    assert!(
        !saved.contains("build") && !saved.contains("unknown"),
        "{saved}"
    );
}

#[test]
fn 記録を無効にすると記録せずここでの利用も使わない() {
    let tmp = setup("build:\ninstall:\ntest:\n", "make install\n");
    let root = tmp.path();
    for _ in 0..5 {
        record(root, "make test");
    }
    assert_eq!(parse(&ui_list(root, "make")).0, Some("make test"));

    std::fs::write(
        root.join("config/zsh-turbo/config.toml"),
        "[suggest]\nrecord_task_usage = false\n",
    )
    .unwrap();
    let before = store(root);
    record(root, "make build");
    assert_eq!(store(root), before);
    // 履歴全体の傾向だけで選ぶ
    assert_eq!(parse(&ui_list(root, "make")).0, Some("make install"));

    // 設定が読めないときも既定 (有効) に戻さず記録しない
    std::fs::write(
        root.join("config/zsh-turbo/config.toml"),
        "[suggest]\nrecord_task_usage = false\n[prompt\n",
    )
    .unwrap();
    record(root, "make build");
    assert_eq!(store(root), before);
}

#[test]
fn 入力中の表示行数を超えるタスクもすべて送り選んだ位置を返す() {
    let makefile: String = (1..=11)
        .map(|n| format!("a{n:02}:\n"))
        .chain(["zeta:\n".to_owned()])
        .collect();
    let tmp = setup(&makefile, "make zeta\n");
    let response = ui_list(tmp.path(), "make");
    // 見出しは 12 件・入力中の表示は既定の 10 行
    assert!(
        response.starts_with("v1\ttasks\t12\tcomplete\t10\t"),
        "{response}"
    );
    let (ghost, select, items) = parse(&response);
    assert_eq!(items.len(), 12);
    assert_eq!((ghost, select), (Some("make zeta"), Some("12")));
}

#[test]
fn 補完はタスクを先に並べ重複しない履歴で上限まで埋める() {
    let tmp = setup(
        "test:\nbuild:\n",
        "make unused\nmake spare\nmake test\nmake build\nmake aa\nmake aa\nmake ab\nmake ab\nmake ab\n",
    );
    let output = cli(tmp.path())
        .args(["complete", "--max", "5", "--history-file"])
        .arg(tmp.path().join("history"))
        .args(["--", "make "])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "make build\nmake test\nmake ab\nmake aa\nmake spare\n"
    );
}

#[test]
fn 旧シェル連携のproject_listはタスクがあれば一覧をなければ履歴の候補を返す() {
    let tmp = setup("build:\ntest:\n", "git status\n");
    let root = tmp.path();
    let project_list = |buffer: &str| {
        let output = cli(root)
            .args(["suggest", "--project-list", "--history-file"])
            .arg(root.join("history"))
            .args(["--", buffer])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    // 旧版の init.zsh が読む形式のため変えない: 1 行目が種類で、続けて候補を 1 行ずつ
    assert_eq!(project_list("make"), "project\nmake build\nmake test\n");
    assert_eq!(project_list("make t"), "project\nmake test\n");
    assert_eq!(project_list("git s"), "history\ngit status");
    assert_eq!(project_list("zzz"), "history\n");
}

#[test]
fn 利用の記録も履歴もなければ先頭のタスクをghostと選択位置にする() {
    let tmp = setup("build:\ninstall:\n", "make busted\n");
    let response = ui_list(tmp.path(), "make");
    let (ghost, select, _) = parse(&response);
    // ghost の項目は入力中の一覧で印を付けるため、先頭でも選択位置として送る
    assert_eq!((ghost, select), (Some("make build"), Some("1")));
}
