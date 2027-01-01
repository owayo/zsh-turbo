use crate::shell_words::is_blank;
use crate::small_file::read_project_text;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

mod yarn;

/// 入力欄の下の一覧に送るタスクの上限。入力中は候補の最大数の行まで表示し、残りは ↓ のメニューで選ぶ
pub const LIST_LIMIT: usize = 256;

pub fn candidates(query: &str, max: usize) -> Vec<String> {
    labeled_candidates(query, max)
        .into_iter()
        .map(|(_, command)| command)
        .collect()
}

/// タスク名と、採用後のコマンド全体の組を返す (一覧表示用)。
pub fn labeled_candidates(query: &str, max: usize) -> Vec<(String, String)> {
    task_list(query, max, false).items
}

/// 入力欄の下に出すタスクの一覧
#[derive(Debug, Default, PartialEq, Eq)]
pub struct TaskList {
    /// メニューで打った文字を足す位置までの入力。`make` なら区切りの空白を補った `make `
    pub input: String,
    /// (タスク名, 採用後のコマンド全体) を名前順に
    pub items: Vec<(String, String)>,
    /// 上限 (`max`) で切る前の一致件数
    pub total: usize,
}

/// カレントディレクトリのタスクの一覧。`include_exact` なら入力済みの名前と
/// 完全に一致するタスクも含める (メニューで Enter の採用先を示すため)
pub fn task_list(query: &str, max: usize, include_exact: bool) -> TaskList {
    match std::env::current_dir() {
        Ok(cwd) => list_in(query, &cwd, max, include_exact),
        Err(_) => TaskList::default(),
    }
}

#[cfg(test)]
fn labeled_in(query: &str, cwd: &Path, max: usize) -> Vec<(String, String)> {
    list_in(query, cwd, max, false).items
}

#[cfg(test)]
fn candidates_in(query: &str, cwd: &Path, max: usize) -> Vec<String> {
    labeled_in(query, cwd, max)
        .into_iter()
        .map(|(_, command)| command)
        .collect()
}

/// タスクを実行するコマンド。zsh 側は利用記録の前にこの名前で始まる行だけを選ぶ
pub const COMMANDS: &[&str] = &[
    "make", "just", "task", "npm", "pnpm", "bun", "yarn", "uv", "deno", "mise", "node",
];

/// make・just・task はターゲットやレシピを直接引数に取る
fn takes_task_directly(command: &str) -> bool {
    matches!(command, "make" | "just" | "task")
}

/// スクリプト・タスクの前に必要なサブコマンドまたはオプション。
fn run_keywords(command: &str) -> Option<&'static [&'static str]> {
    Some(match command {
        "node" => &["--run"],
        "npm" => &["run", "run-script"],
        "pnpm" | "bun" | "yarn" | "uv" => &["run"],
        "deno" => &["task"],
        "mise" => &["run", "r"],
        _ if yarn::workspace(command).is_some_and(|name| !name.is_empty()) => &["run"],
        _ => return None,
    })
}

/// スクリプト・タスクの前にサブコマンドを取る CLI かどうか。
pub fn runs_tasks_via_subcommand(command: &str) -> bool {
    // オプションだけを使う node では、名前の入力だけで --help を実行しない。
    run_keywords(command).is_some_and(|words| words.iter().any(|word| !word.starts_with('-')))
}

/// `command` がこのディレクトリで実行できるタスク名 (名前順)
fn task_names(command: &str, cwd: &Path) -> Option<Vec<String>> {
    Some(match command {
        "make" => make_targets(cwd),
        "just" => just_recipes(cwd),
        "task" => taskfile_tasks(cwd),
        "node" => node_scripts(cwd),
        "npm" | "bun" | "yarn" => package_scripts(cwd, false),
        "pnpm" => package_scripts(cwd, true),
        "uv" => uv_scripts(cwd),
        "deno" => deno_tasks(cwd),
        "mise" => mise_tasks(cwd),
        _ => yarn::candidates(cwd, yarn::workspace(command)?).unwrap_or_default(),
    })
}

/// カレントディレクトリに `command` のタスク `name` が定義されているか
pub fn defines(command: &str, name: &str, cwd: &Path) -> bool {
    task_names(command, cwd).is_some_and(|names| names.iter().any(|n| n == name))
}

/// 補完と利用記録のキー。Yarn は同名スクリプトを混ぜないようにワークスペース名まで含める。
pub fn command_of(query: &str) -> &str {
    let command = query.split_once(is_blank).map_or(query, |(word, _)| word);
    if command == "yarn"
        && let Some(tail) = yarn::workspace(query)
    {
        let start = query.len() - tail.len();
        if let Some((name, _)) = tail.split_once(is_blank)
            && yarn::valid_name(name)
        {
            return &query[..start + name.len()];
        }
        return query[..start].trim_end_matches(is_blank);
    }
    command
}

/// シェルが展開した相対パスは、スクリプトを実行するパッケージから解決する。
pub(crate) fn argument_path(cwd: &Path, query: &str, path: &Path) -> Option<std::path::PathBuf> {
    let query = query.trim_start_matches(is_blank);
    let run = yarn::workspace(query).and_then(|tail| {
        let (name, rest) = tail.split_once(is_blank)?;
        let args = after_keyword(rest.trim_start_matches(is_blank), "run")?;
        let (script, _) = args.split_once(is_blank)?;
        Some((name, script))
    });
    let Some((name, script)) = run else {
        return Some(cwd.join(path));
    };
    // 別パッケージの共有スクリプトなど、実行先を特定できない場合は候補を出さない。
    if !yarn::valid_name(name) || !safe_name(script) {
        return None;
    }
    Some(yarn::script_directory(cwd, name, script)?.join(path))
}

/// 候補に挿入する空白は保ち、履歴と利用記録を照合するときだけ区切りをそろえる。
pub fn usage_key(command: &str) -> std::borrow::Cow<'_, str> {
    if command.contains("  ") {
        return command
            .split_ascii_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .into();
    }
    command.into()
}

/// 実行した行が単純なタスクの呼び出しなら (コマンド名, タスク名) を返す。
/// 利用記録と履歴の集計で同じ規則を使う。タスク名は定義ファイルに書ける名前だけで、
/// ほかの語 (`VAR=$HOME` など) は照合に使わないため展開を含んでもよい。
/// 語の区切りが変わるクォート・エスケープ、別のコマンドをつなぐ演算子、
/// ディレクトリや定義ファイルを変えるオプション、複数の対象を含む行は、
/// どのタスクか確定できないため対象外にする。
pub fn invocation(line: &str) -> Option<(&str, &str)> {
    const SYNTAX: &[char] = &[';', '&', '|', '<', '>', '(', ')', '`', '\'', '"', '\\'];
    if line.contains(SYNTAX) || line.chars().any(char::is_control) {
        return None;
    }
    let line = line.trim_start_matches(' ');
    let command = command_of(line);
    let mut words = line[command.len()..]
        .split(' ')
        .filter(|word| !word.is_empty());
    let name = if command == "make" {
        let mut target = None;
        for word in words {
            if word.starts_with('-') {
                if changes_makefile(word) {
                    return None;
                }
            } else if !word.contains('=') && target.replace(word).is_some() {
                return None;
            }
        }
        target?
    } else {
        if !takes_task_directly(command) {
            let keyword = words.next()?;
            if !run_keywords(command)?.contains(&keyword) {
                return None;
            }
        }
        // make 以外はオプションの位置を問わず実行先や定義ファイルを変え得るため
        // (`npm run build --prefix ../other`・`task build -d ../other` など)、
        // `--` より前にオプションがある行は記録しない。`--` の後ろはタスクへ渡る引数
        let name = words.next().filter(|word| !word.starts_with('-'))?;
        if words
            .take_while(|word| *word != "--")
            .any(|word| word.starts_with('-'))
        {
            return None;
        }
        name
    };
    safe_name(name).then_some((command, name))
}

/// make の `-C dir`・`-f file` など、読む Makefile を変えるオプション
fn changes_makefile(option: &str) -> bool {
    match option.strip_prefix("--") {
        // GNU make は長いオプションを一意な省略形でも受け付ける (`--dir=sub` は `--directory=sub`)
        Some(long) => {
            let name = long.split('=').next().unwrap_or("");
            !name.is_empty()
                && ["directory", "file", "makefile"]
                    .iter()
                    .any(|full| full.starts_with(name))
        }
        None => option[1..].contains(['C', 'f']),
    }
}

fn list_in(query: &str, cwd: &Path, max: usize, include_exact: bool) -> TaskList {
    if max == 0 || query.chars().any(char::is_control) {
        return TaskList::default();
    }
    let command = command_of(query);
    let rest = query[command.len()..].trim_start_matches(is_blank);
    let (head, prefix) = if takes_task_directly(command) || yarn::workspace(command) == Some("") {
        let head = if query == command {
            format!("{command} ")
        } else {
            query[..query.len() - rest.len()].to_owned()
        };
        (head, rest)
    } else {
        let Some(prefix) = run_keywords(command)
            .into_iter()
            .flatten()
            .find_map(|keyword| after_keyword(rest, keyword))
        else {
            return TaskList::default();
        };
        let head = if prefix.is_empty() && !query.ends_with(is_blank) {
            // `npm run` のように、サブコマンド直後でも候補を表示する
            format!("{query} ")
        } else {
            query[..query.len() - prefix.len()].to_owned()
        };
        (head, prefix)
    };
    let names = matching_names(command, cwd, prefix, include_exact);
    TaskList {
        input: format!("{head}{prefix}"),
        total: names.len(),
        items: names
            .into_iter()
            .take(max)
            .map(|name| {
                let command = format!("{head}{name}");
                (name, command)
            })
            .collect(),
    }
}

fn after_keyword<'a>(rest: &'a str, keyword: &str) -> Option<&'a str> {
    let after = rest.strip_prefix(keyword)?;
    if !after.is_empty() && !after.starts_with(is_blank) {
        return None;
    }
    Some(after.trim_start_matches(is_blank))
}

fn matching_names(command: &str, cwd: &Path, prefix: &str, include_exact: bool) -> Vec<String> {
    if prefix.chars().any(is_blank) || prefix.starts_with('-') {
        return Vec::new();
    }
    let mut names = task_names(command, cwd).unwrap_or_default();
    names.retain(|name| name.starts_with(prefix) && (include_exact || name != prefix));
    names
}

fn safe_name(name: &str) -> bool {
    // `-` 始まりはタスク名の位置でもオプションとして解釈される (`make -t` は touch モード)
    !name.is_empty()
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ':' | '+' | '/'))
}

/// `[`・`{` がこれより多い文書は解析しない。json5 は入れ子の深さに上限がなくスタックを使い切って
/// 異常終了し、YAML のフロー記法は入れ子が深いほど解析が二乗で遅くなる。文字列の中の括弧も数え、
/// 閉じ括弧を文字列に隠して入れ子を浅く見せる文書でも上限を超えないようにする
const MAX_OPENING_BRACKETS: usize = 4096;

fn few_brackets(text: &str) -> bool {
    text.bytes().filter(|b| matches!(b, b'[' | b'{')).count() <= MAX_OPENING_BRACKETS
}

fn ends_with_unpaired_backslash(text: &str) -> bool {
    text.bytes().rev().take_while(|&b| b == b'\\').count() % 2 == 1
}

/// バックスラッシュと改行で続く物理行を、GNU make と同じく 1 つの論理行にまとめる
fn make_logical_lines(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current: Option<String> = None;
    for line in text.lines() {
        let continued = ends_with_unpaired_backslash(line);
        let body = if continued {
            &line[..line.len() - 1]
        } else {
            line
        };
        match current.as_mut() {
            Some(logical) => {
                logical.push(' ');
                logical.push_str(body.trim_ascii_start());
            }
            None => current = Some(body.to_owned()),
        }
        if !continued {
            lines.extend(current.take());
        }
    }
    lines.extend(current);
    lines
}

fn make_targets(cwd: &Path) -> Vec<String> {
    let Some(text) = ["GNUmakefile", "makefile", "Makefile"]
        .into_iter()
        .find_map(|name| read_project_text(&cwd.join(name)))
    else {
        return Vec::new();
    };
    let mut targets = Vec::new();
    // 複数行の変数定義 (`define NAME` … `endef`) の入れ子の深さ。本文はルールではない
    let mut define_depth = 0usize;
    for line in make_logical_lines(&text) {
        let line = line.as_str();
        if line.starts_with('\t') {
            continue;
        }
        let line = line.split('#').next().unwrap_or("").trim_ascii();
        let directive = line
            .split_ascii_whitespace()
            .find(|word| !matches!(*word, "override" | "export" | "private"));
        if directive == Some("define") {
            define_depth += 1;
            continue;
        }
        if define_depth > 0 {
            if directive == Some("endef") {
                define_depth -= 1;
            }
            continue;
        }
        let Some((heads, rest)) = line.split_once(':') else {
            continue;
        };
        let rest = rest.trim_ascii_start();
        if heads.contains(['=', '$', '%'])
            || rest.starts_with('=')
            || rest.starts_with(":=")
            || rest.starts_with("::=")
        {
            continue;
        }
        // 全角空白は名前の一部。エスケープされた空白を含む名前は断片も候補にしない。
        let mut continued = false;
        for name in heads.split_ascii_whitespace() {
            if !continued && !name.starts_with('.') && safe_name(name) {
                targets.push(name.to_owned());
            }
            continued = ends_with_unpaired_backslash(name);
        }
    }
    targets.sort_unstable();
    targets.dedup();
    targets
}

fn package_scripts(cwd: &Path, pnpm: bool) -> Vec<String> {
    let Some(text) = read_project_text(&cwd.join("package.json")) else {
        return Vec::new();
    };
    let Ok(document) = serde_json::from_str::<serde_json::Value>(&text) else {
        return Vec::new();
    };
    script_names(&document["scripts"], pnpm)
}

fn script_names(value: &serde_json::Value, pnpm: bool) -> Vec<String> {
    let Some(scripts) = value.as_object() else {
        return Vec::new();
    };
    let mut names: Vec<String> = scripts
        .iter()
        .filter(|(name, value)| {
            value.is_string() && safe_name(name) && (!pnpm || !name.starts_with('.'))
        })
        .map(|(name, _)| name.clone())
        .collect();
    names.sort_unstable();
    names
}

fn node_scripts(cwd: &Path) -> Vec<String> {
    use std::io::ErrorKind;
    for dir in cwd.ancestors() {
        let path = dir.join("package.json");
        match crate::small_file::try_read_project_text(&path) {
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::PermissionDenied) => {
                continue;
            }
            // BOM だけのファイルは 0 バイトではないため、そこで探索を止める。
            Ok(text) if text.is_empty() && path.metadata().is_ok_and(|m| m.len() == 0) => continue,
            Ok(text) => return parse_node_scripts(&text).unwrap_or_default(),
            Err(_) => break,
        }
    }
    Vec::new()
}

/// Node.js はルートの scripts が重複した場合に最初の値を採る。
/// 文書全体を Value にすると最後の値で上書きされる。
fn parse_node_scripts(text: &str) -> serde_json::Result<Vec<String>> {
    use serde::de::{Deserializer, MapAccess, Visitor};

    struct Scripts;
    impl<'de> Visitor<'de> for Scripts {
        type Value = Vec<String>;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("package.json のオブジェクト")
        }

        fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
            let mut names = None;
            while let Some((key, value)) = map.next_entry::<String, serde_json::Value>()? {
                if key == "scripts" && names.is_none() {
                    names = Some(script_names(&value, false));
                }
            }
            Ok(names.unwrap_or_default())
        }
    }

    let mut parser = serde_json::Deserializer::from_str(text);
    let names = parser.deserialize_map(Scripts)?;
    parser.end()?;
    Ok(names)
}

fn uv_scripts(cwd: &Path) -> Vec<String> {
    let Some(text) = read_project_text(&cwd.join("pyproject.toml")) else {
        return Vec::new();
    };
    let Ok(document) = toml::from_str::<toml::Value>(&text) else {
        return Vec::new();
    };
    let Some(scripts) = document
        .get("project")
        .and_then(|project| project.get("scripts"))
        .and_then(toml::Value::as_table)
    else {
        return Vec::new();
    };
    let mut names: Vec<String> = scripts
        .iter()
        .filter(|(name, value)| value.is_str() && safe_name(name))
        .map(|(name, _)| name.clone())
        .collect();
    names.sort_unstable();
    names
}

fn deno_tasks(cwd: &Path) -> Vec<String> {
    let mut names = package_scripts(cwd, false);
    if let Some(text) = ["deno.json", "deno.jsonc"]
        .into_iter()
        .find_map(|file| read_project_text(&cwd.join(file)))
    {
        // Deno と同じく jsonc-parser の既定の設定で読む (deno.json もコメント・末尾のカンマ・
        // 引用符の無いキーを書ける)
        let document = few_brackets(&text)
            .then(|| jsonc_parser::parse_to_value(&text, &Default::default()).ok())
            .flatten()
            .flatten();
        if let Some(jsonc_parser::JsonValue::Object(mut document)) = document
            && let Some(tasks) = document.take_object("tasks")
        {
            names.extend(
                tasks
                    .into_iter()
                    // Deno 2.1 以降は `{"command": ..., "dependencies": [...]}` の形でも書ける
                    .filter(|(name, value)| {
                        safe_name(name)
                            && matches!(
                                value,
                                jsonc_parser::JsonValue::String(_)
                                    | jsonc_parser::JsonValue::Object(_)
                            )
                    })
                    .map(|(name, _)| name.into_owned()),
            );
        }
    }
    names.sort_unstable();
    names.dedup();
    names
}

fn mise_tasks(cwd: &Path) -> Vec<String> {
    let mut names = Vec::new();
    if let Some(text) = ["mise.toml", ".mise.toml"]
        .into_iter()
        .find_map(|file| read_project_text(&cwd.join(file)))
        && let Ok(document) = toml::from_str::<toml::Value>(&text)
        && let Some(tasks) = document.get("tasks").and_then(toml::Value::as_table)
    {
        names.extend(tasks.keys().filter(|name| safe_name(name)).cloned());
    }
    for dir in [
        "mise-tasks",
        ".mise-tasks",
        "mise/tasks",
        ".mise/tasks",
        ".config/mise/tasks",
    ] {
        collect_mise_file_tasks(&cwd.join(dir), "", 0, &mut names);
    }
    names.sort_unstable();
    names.dedup();
    names
}

fn collect_mise_file_tasks(dir: &Path, prefix: &str, depth: usize, names: &mut Vec<String>) {
    if depth > 5 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten().take(1024) {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if !safe_name(&name) || name.starts_with('.') {
            continue;
        }
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        // mise はファイルタスクの拡張子を除いた名前で呼ぶ (`build.sh` は `mise run build`)
        let name = if kind.is_file() {
            Path::new(&name)
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or(&name)
                .to_owned()
        } else {
            name
        };
        let task_name = if prefix.is_empty() {
            name.clone()
        } else if name == "_default" {
            prefix.to_owned()
        } else {
            format!("{prefix}:{name}")
        };
        if kind.is_dir() {
            collect_mise_file_tasks(&entry.path(), &task_name, depth + 1, names);
        } else if kind.is_file() && mise_file_is_executable(&entry.path()) {
            names.push(task_name);
        }
    }
}

#[cfg(unix)]
fn mise_file_is_executable(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|metadata| metadata.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn mise_file_is_executable(_path: &Path) -> bool {
    true
}

fn just_recipes(cwd: &Path) -> Vec<String> {
    let Some(text) = ["justfile", "Justfile", ".justfile"]
        .into_iter()
        .find_map(|file| read_project_text(&cwd.join(file)))
    else {
        return Vec::new();
    };
    let mut names = Vec::new();
    let mut private = false;
    for line in text.lines() {
        let line = line.trim_end();
        if line.starts_with('[') {
            if let Some(attributes) = line.strip_prefix('[').and_then(|line| line.split_once(']')) {
                private |= attributes
                    .0
                    .split(',')
                    .any(|attribute| attribute.trim() == "private");
            }
            continue;
        }
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with(char::is_whitespace) {
            continue;
        }
        if let Some((head, tail)) = line.split_once(':') {
            let name = head.split_whitespace().next().unwrap_or("");
            // `@name:` は各行の表示を抑えるだけで、呼び出し名は `@` を除いた名前
            let name = name.strip_prefix('@').unwrap_or(name);
            if !tail.starts_with('=') && !private && !name.starts_with('_') && safe_name(name) {
                names.push(name.to_owned());
            }
        }
        private = false;
    }
    names.sort_unstable();
    names.dedup();
    names
}

fn taskfile_tasks(cwd: &Path) -> Vec<String> {
    let Some(text) = [
        "Taskfile.yml",
        "taskfile.yml",
        "Taskfile.yaml",
        "taskfile.yaml",
        "Taskfile.dist.yml",
        "taskfile.dist.yml",
        "Taskfile.dist.yaml",
        "taskfile.dist.yaml",
    ]
    .into_iter()
    .find_map(|file| read_project_text(&cwd.join(file))) else {
        return Vec::new();
    };
    if !few_brackets(&text) {
        return Vec::new();
    }
    let Ok(document) = serde_yaml_ng::from_str::<serde_json::Value>(&text) else {
        return Vec::new();
    };
    let Some(tasks) = document.get("tasks").and_then(serde_json::Value::as_object) else {
        return Vec::new();
    };
    let mut names: Vec<String> = tasks
        .iter()
        .filter(|(name, value)| safe_name(name) && task_internal(value) != Some(true))
        .map(|(name, _)| name.clone())
        .collect();
    names.sort_unstable();
    names
}

fn task_internal(task: &serde_json::Value) -> Option<bool> {
    if let Some(internal) = task.get("internal") {
        return Some(internal.as_bool().unwrap_or(false));
    }
    // 明示値が最優先。マージ列では先に internal を定義した要素を採り、多段の継承も辿る。
    let merged = task.get("<<")?;
    match merged {
        serde_json::Value::Object(_) => task_internal(merged),
        serde_json::Value::Array(sources) => sources.iter().find_map(task_internal),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_directory_task_files_supply_only_matching_commands() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("Makefile"),
            ".PHONY: all\nall: build\nbuild test: deps\n\t@echo ignored: x\nVAR := value\n%.o: %.c\n",
        )
        .unwrap();
        std::fs::write(
            tmp.path().join("package.json"),
            r#"{"scripts":{"dev":"vite","deploy":"ship",".hidden":"helper","bad name":"noop"}}"#,
        )
        .unwrap();
        std::fs::write(
            tmp.path().join("pyproject.toml"),
            "[project.scripts]\nhello = 'pkg:main'\nhello-world = 'pkg:other'\n[tool.hatch.envs.default.scripts]\nnot-a-project-script = 'nope'\n",
        )
        .unwrap();
        std::fs::write(
            tmp.path().join("deno.jsonc"),
            "{ // local tasks\n \"tasks\": {\"check\": \"deno check .\", \"deploy\": \"deno run main.ts\",},\n}",
        )
        .unwrap();
        std::fs::write(
            tmp.path().join("mise.toml"),
            "[tasks]\ncheck = 'cargo check'\n[tasks.deploy]\nrun = 'echo deployed'\n",
        )
        .unwrap();
        std::fs::create_dir_all(tmp.path().join(".mise/tasks/test")).unwrap();
        let file_task = tmp.path().join(".mise/tasks/test/_default");
        std::fs::write(&file_task, "#!/bin/sh\nexit 0\n").unwrap();
        #[cfg(unix)]
        std::fs::set_permissions(&file_task, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(
            tmp.path().join("justfile"),
            "build:\n  echo build\n[private]\nsecret:\n  echo hidden\n[no-cd, private]\nsecond-secret:\n  echo hidden\ncheck arg:\n  echo check\n_hidden:\n  echo hidden\n",
        )
        .unwrap();
        std::fs::write(
            tmp.path().join("Taskfile.yml"),
            "version: '3'\ntasks:\n  build:\n    cmds: ['echo build']\n  deploy:\n    cmds: ['echo deploy']\n  hidden:\n    internal: true\n    cmds: ['echo hidden']\n",
        )
        .unwrap();
        assert_eq!(candidates_in("make bu", tmp.path(), 10), ["make build"]);
        assert_eq!(
            candidates_in("make ", tmp.path(), 10),
            ["make all", "make build", "make test"]
        );
        assert_eq!(
            candidates_in("make", tmp.path(), 10),
            ["make all", "make build", "make test"]
        );
        assert_eq!(
            candidates_in("pnpm run", tmp.path(), 10),
            ["pnpm run deploy", "pnpm run dev"]
        );
        assert_eq!(
            candidates_in("npm run", tmp.path(), 10),
            ["npm run .hidden", "npm run deploy", "npm run dev"]
        );
        assert_eq!(
            candidates_in("uv run", tmp.path(), 10),
            ["uv run hello", "uv run hello-world"]
        );
        assert_eq!(
            candidates_in("deno task", tmp.path(), 10),
            [
                "deno task .hidden",
                "deno task check",
                "deno task deploy",
                "deno task dev"
            ]
        );
        assert_eq!(
            candidates_in("mise run", tmp.path(), 10),
            ["mise run check", "mise run deploy", "mise run test"]
        );
        // `run` 等を要する CLI は名前だけ・2 語目ではタスクを出さない (サブコマンドの一覧に任せる)
        for query in [
            "npm", "pnpm", "bun", "yarn", "uv", "deno", "mise", "pnpm de", "npm i", "uv sy",
        ] {
            assert!(candidates_in(query, tmp.path(), 10).is_empty(), "{query}");
        }
        assert_eq!(
            candidates_in("pnpm run de", tmp.path(), 10),
            ["pnpm run deploy", "pnpm run dev"]
        );
        assert_eq!(
            candidates_in("bun run de", tmp.path(), 10),
            ["bun run deploy", "bun run dev"]
        );
        assert_eq!(
            candidates_in("uv run he", tmp.path(), 10),
            ["uv run hello", "uv run hello-world"]
        );
        assert_eq!(
            candidates_in("npm run de", tmp.path(), 10),
            ["npm run deploy", "npm run dev"]
        );
        assert_eq!(
            candidates_in("yarn run de", tmp.path(), 10),
            ["yarn run deploy", "yarn run dev"]
        );
        assert_eq!(
            candidates_in("deno task ch", tmp.path(), 10),
            ["deno task check"]
        );
        assert_eq!(
            candidates_in("mise run ch", tmp.path(), 10),
            ["mise run check"]
        );
        assert_eq!(candidates_in("mise r te", tmp.path(), 10), ["mise r test"]);
        assert_eq!(candidates_in("just ch", tmp.path(), 10), ["just check"]);
        assert_eq!(candidates_in("task bu", tmp.path(), 10), ["task build"]);
        assert!(candidates_in("just se", tmp.path(), 10).is_empty());
        assert!(candidates_in("just second", tmp.path(), 10).is_empty());
        assert!(candidates_in("task hi", tmp.path(), 10).is_empty());
        assert!(candidates_in("uv he", tmp.path(), 10).is_empty());
        assert!(candidates_in("echo make bu", tmp.path(), 10).is_empty());
        assert!(candidates_in("make -j", tmp.path(), 10).is_empty());
        assert!(candidates_in("make bu other", tmp.path(), 10).is_empty());
        // 一覧にはタスク名を表示し、採用時はサブコマンドを含むコマンド全体に置き換える
        assert_eq!(
            labeled_in("npm run", tmp.path(), 10)[1],
            ("deploy".to_owned(), "npm run deploy".to_owned())
        );
        assert_eq!(
            labeled_in("mise r te", tmp.path(), 10),
            [("test".to_owned(), "mise r test".to_owned())]
        );
    }

    #[test]
    fn nodeは最寄りの空でない定義から安全なスクリプト名だけを読む() {
        let tmp = tempfile::tempdir().unwrap();
        let child = tmp.path().join("src");
        std::fs::create_dir(&child).unwrap();
        std::fs::write(
            tmp.path().join("package.json"),
            r#"{"scripts":{"parent":"true"}}"#,
        )
        .unwrap();
        let manifest = child.join("package.json");
        assert_eq!(
            candidates_in("node --run", &child, 10),
            ["node --run parent"]
        );
        assert!(candidates_in("npm run", &child, 10).is_empty());
        assert!(!runs_tasks_via_subcommand("node"));
        std::fs::write(&manifest, "").unwrap();
        assert!(defines("node", "parent", &child));
        std::fs::write(
            &manifest,
            r#"{"nested":{"scripts":{"inner":"true"}},"scripts":{"test":"true","dev":"true","bad":42,"-x":"true","a;b":"true"},"scripts":{"later":"true"}}"#,
        )
        .unwrap();
        let list = list_in("node --run", &child, 1, false);
        assert_eq!(list.input, "node --run ");
        assert_eq!(list.total, 2);
        assert_eq!(list.items[0].1, "node --run dev");
        assert_eq!(
            candidates_in("node  --run  t", &child, 10),
            ["node  --run  test"]
        );
        for query in [
            "node",
            "node run",
            "node app.js --run ",
            "node -- --run ",
            "node --runner",
            "node --run test",
            "node --run test -- ",
        ] {
            assert!(candidates_in(query, &child, 10).is_empty(), "{query}");
        }
        assert_eq!(invocation("node --run dev -- -x"), Some(("node", "dev")));
        assert_eq!(invocation("node run dev"), None);
        assert_eq!(invocation("node --run dev --run test"), None);
    }

    #[test]
    fn nodeは壊れた定義やスクリプトのない定義を越えて親を探さない() {
        let tmp = tempfile::tempdir().unwrap();
        let child = tmp.path().join("src");
        std::fs::create_dir(&child).unwrap();
        std::fs::write(
            tmp.path().join("package.json"),
            r#"{"scripts":{"parent":"true"}}"#,
        )
        .unwrap();
        let manifest = child.join("package.json");
        for content in [
            "{}",
            "{",
            " ",
            "\u{feff}",
            r#"{"scripts":null}"#,
            r#"{"scripts":null,"scripts":{"later":"true"}}"#,
            r#"{"scripts":{"bad":"true"}}x"#,
        ] {
            std::fs::write(&manifest, content).unwrap();
            assert!(
                candidates_in("node --run ", &child, 10).is_empty(),
                "{content}"
            );
        }
        std::fs::write(&manifest, [0xff]).unwrap();
        assert!(candidates_in("node --run ", &child, 10).is_empty());
        let mut text = String::from("\u{feff}{\"scripts\":{\"local\":\"true\"}}");
        text.push_str(&" ".repeat(crate::small_file::PROJECT_FILE_LIMIT as usize - text.len()));
        std::fs::write(&manifest, &text).unwrap();
        assert!(defines("node", "local", &child));
        text.push(' ');
        std::fs::write(&manifest, text).unwrap();
        assert!(candidates_in("node --run ", &child, 10).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn デバイスへのリンクのタスク定義は読まずに候補なしで返す() {
        let tmp = tempfile::tempdir().unwrap();
        for name in ["Makefile", "package.json"] {
            std::os::unix::fs::symlink("/dev/zero", tmp.path().join(name)).unwrap();
        }
        assert!(candidates_in("make ", tmp.path(), 10).is_empty());
        assert!(candidates_in("npm run ", tmp.path(), 10).is_empty());
    }

    #[test]
    fn makefileのdefineからendefまでの本文はターゲットにしない() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("Makefile"),
            "define HELP_TEXT\nUsage: make <target>\nTargets:\n  build: compile everything\nendef\nexport HELP_TEXT\n\
             override define NESTED\ndefine INNER\nphantom: x\nendef\nalso-phantom: y\nendef\n\
             help:\n\t@echo \"$$HELP_TEXT\"\nbuild:\n\t@echo build\n",
        )
        .unwrap();
        assert_eq!(make_targets(tmp.path()), ["build", "help"]);
    }

    #[test]
    fn makeの複数ターゲット規則は通常の名前をどの位置からも拾う() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("Makefile"),
            ".internal check:\nbuild .stamp:\n.PHONY: check build\n",
        )
        .unwrap();
        assert_eq!(make_targets(tmp.path()), ["build", "check"]);
    }

    #[test]
    fn makeの空白入りターゲットの断片を別の名前として補完しない() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("Makefile"),
            "固有　目標 other:\nfoo\\ bar check:\nfirst two\\ more\\ words last:\n　先頭:\n末尾　:\n\
             a\\\\ second:\nb\\\tjoined ok:\nc\\  joined:\n",
        )
        .unwrap();
        assert_eq!(
            make_targets(tmp.path()),
            ["check", "first", "last", "ok", "other", "second"]
        );
        assert!(!defines("make", "bar", tmp.path()));
    }

    #[test]
    fn makeのコロンを含む代入と二重コロン規則を区別する() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("Makefile"),
            "A := x\nB ::= y\nC :::= $(A)\nD:::=value\nall: build\nbuild:: input\n",
        )
        .unwrap();
        assert_eq!(make_targets(tmp.path()), ["all", "build"]);
    }

    #[test]
    fn justの出力を抑えるレシピは先頭の記号を除いた名前で呼ぶ() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("justfile"),
            "build:\n    cargo build\n\n@deploy:\n    ./deploy.sh\n\n@fmt target:\n    echo {{target}}\n\n@_hidden:\n    echo hidden\n",
        )
        .unwrap();
        assert_eq!(just_recipes(tmp.path()), ["build", "deploy", "fmt"]);
        assert!(defines("just", "deploy", tmp.path()));
    }

    #[test]
    fn no_project_file_does_not_supply_tasks() {
        let tmp = tempfile::tempdir().unwrap();
        for query in [
            "make ",
            "pnpm ",
            "bun ",
            "uv run ",
            "npm run ",
            "yarn ",
            "deno task ",
            "mise run ",
            "just ",
            "task ",
        ] {
            assert!(candidates_in(query, tmp.path(), 10).is_empty());
        }
    }

    #[test]
    fn 単純なタスクの呼び出しだけをコマンド名とタスク名に分ける() {
        for (line, expected) in [
            ("make install", ("make", "install")),
            ("make install PREFIX=~/.local", ("make", "install")),
            ("make CC=$HOME/bin/cc install", ("make", "install")),
            ("make -j8 install", ("make", "install")),
            ("make  install", ("make", "install")),
            (" make install", ("make", "install")),
            ("just build release", ("just", "build")),
            ("task build -- -v", ("task", "build")),
            ("npm run build -- --watch", ("npm", "build")),
            // `--` の後ろはスクリプトへ渡る引数なので実行先は変わらない
            ("npm run build -- --prefix ../other", ("npm", "build")),
            ("npm run-script build", ("npm", "build")),
            ("pnpm run dev", ("pnpm", "dev")),
            ("bun run dev", ("bun", "dev")),
            ("yarn run dev", ("yarn", "dev")),
            ("uv run hello", ("uv", "hello")),
            ("deno task check", ("deno", "check")),
            ("mise run test:unit", ("mise", "test:unit")),
            ("mise r test", ("mise", "test")),
        ] {
            assert_eq!(invocation(line), Some(expected), "{line}");
        }
        for line in [
            "make",
            "make install test",
            "make -C sub install",
            "make -sC sub install",
            "make --directory=sub install",
            "make -f other.mk install",
            "make --makefile other.mk install",
            "make --dir=sub install",
            "make --fi=other.mk install",
            "make --makef other.mk install",
            "make $TARGET",
            "make 'install'",
            "make install && make test",
            "make install > log",
            "make install\nmake test",
            "make\tinstall",
            "cd sub && make install",
            "makefoo install",
            "just --justfile other build",
            "just",
            "npm install",
            "npm run",
            "npm run -s build",
            "npm run build --prefix ../other",
            "pnpm -C sub run dev",
            "pnpm run dev --filter web",
            "yarn run dev --cwd ../other",
            "uv run hello --directory ../other",
            "deno task check --config other.json",
            "task build -d ../other",
            "just build --justfile other",
            "mise run test --cd ../other",
            "mise tasks",
        ] {
            assert_eq!(invocation(line), None, "{line}");
        }
    }

    #[test]
    fn メニューで打った文字を足す位置と打ち切った名前を返す() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("Makefile"), "fmt:\nfmt-check:\ntest:\n").unwrap();
        std::fs::write(
            tmp.path().join("package.json"),
            r#"{"scripts":{"dev":"vite"}}"#,
        )
        .unwrap();
        let names = |list: TaskList| -> Vec<String> {
            list.items.into_iter().map(|(name, _)| name).collect()
        };
        // コマンド名だけなら区切りの空白を補う。入力済みの空白や名前はそのまま
        for (query, input) in [
            ("make", "make "),
            ("make ", "make "),
            ("make  f", "make  f"),
            ("npm run", "npm run "),
            ("npm run d", "npm run d"),
        ] {
            assert_eq!(
                list_in(query, tmp.path(), 10, false).input,
                input,
                "{query}"
            );
        }
        // 打ち切った名前はメニュー用 (include_exact) でだけ含める
        assert_eq!(
            names(list_in("make fmt", tmp.path(), 10, false)),
            ["fmt-check"]
        );
        assert_eq!(
            names(list_in("make fmt", tmp.path(), 10, true)),
            ["fmt", "fmt-check"]
        );
        assert_eq!(names(list_in("npm run dev", tmp.path(), 10, true)), ["dev"]);
        assert!(
            list_in("npm run dev", tmp.path(), 10, false)
                .items
                .is_empty()
        );
    }

    #[test]
    fn 上限で切る前の一致件数を返す() {
        let tmp = tempfile::tempdir().unwrap();
        let makefile: String = (1..=5).map(|n| format!("t{n}:\n")).collect();
        std::fs::write(tmp.path().join("Makefile"), makefile + "other:\n").unwrap();
        let list = list_in("make t", tmp.path(), 3, false);
        assert_eq!((list.items.len(), list.total), (3, 5));
        assert_eq!(list_in("make o", tmp.path(), 3, false).total, 1);
        assert_eq!(list_in("make z", tmp.path(), 3, false).total, 0);
    }

    #[test]
    fn 全角空白はコマンドやrunの区切りとして扱わない() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("Makefile"), "fmt:\n").unwrap();
        std::fs::write(
            tmp.path().join("package.json"),
            r#"{"scripts":{"dev":"vite"}}"#,
        )
        .unwrap();
        for blank in ['\u{3000}', '\u{00a0}', '\u{2003}'] {
            for query in [
                format!("make{blank}f"),
                format!("npm{blank}run d"),
                format!("npm run{blank}d"),
            ] {
                assert!(
                    list_in(&query, tmp.path(), 10, false).items.is_empty(),
                    "{query:?}"
                );
            }
            let query = format!("make{blank}fmt");
            assert_eq!(command_of(&query), query);
        }
        assert_eq!(command_of("make\tfmt"), "make");
    }

    #[test]
    fn 記録対象のコマンドはすべてタスク定義を読める() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("Makefile"), "build:\n").unwrap();
        for command in COMMANDS {
            assert!(task_names(command, tmp.path()).is_some(), "{command}");
        }
        assert!(task_names("cargo", tmp.path()).is_none());
        assert!(defines("make", "build", tmp.path()));
        assert!(!defines("make", "missing", tmp.path()));
        assert!(!defines("just", "build", tmp.path()));
        assert_eq!(command_of("make"), "make");
        assert_eq!(command_of("npm run de"), "npm");
    }

    #[test]
    fn makefileのバックスラッシュで続く行はルールとして読まない() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("Makefile"),
            "PYTHON_IMAGE := \\\n  python:3.12-slim\n\nbuild:\n\tdocker build \\\n        --pull \\\n        -t app:latest .\n# note \\\nphantom: x\ntest:\n\tcargo test\nall \\\nrelease: deps\n",
        )
        .unwrap();
        assert_eq!(
            make_targets(tmp.path()),
            ["all", "build", "release", "test"]
        );
        // `-` 始まりの名前は make のオプションになるため、どの定義ファイルからも出さない
        assert!(!safe_name("-t"));
        assert!(safe_name("fmt-check"));
    }

    #[test]
    fn denoのオブジェクト形式のタスクも読む() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("deno.json"),
            "{\n  // deno.json もコメントと末尾のカンマを書ける\n  \"tasks\": {\"build\": \"echo\", \"serve\": {\"command\": \"echo\", \"dependencies\": [\"build\"]}, \"dev\": {\"dependencies\": [\"serve\"]},},\n}\n",
        )
        .unwrap();
        assert_eq!(
            candidates_in("deno task ", tmp.path(), 10),
            ["deno task build", "deno task dev", "deno task serve"]
        );
        assert!(defines("deno", "serve", tmp.path()));
    }

    #[test]
    fn denoの設定はdenoと同じ構文で読みエスケープの多い文字列も短時間で読む() {
        let tmp = tempfile::tempdir().unwrap();
        // Deno は引用符の無いキーや単一引用符の文字列も受け付ける
        std::fs::write(
            tmp.path().join("deno.jsonc"),
            "{tasks: {dev: 'deno run main.ts', /* 末尾のカンマ */},}",
        )
        .unwrap();
        assert_eq!(
            candidates_in("deno task ", tmp.path(), 10),
            ["deno task dev"]
        );

        // 文字列の中のエスケープごとに先頭から複製すると、1 MiB 近い文書で数秒かかる
        let escapes = "\\n".repeat(400_000);
        std::fs::write(
            tmp.path().join("deno.jsonc"),
            format!("{{\"x\": \"{escapes}\", \"tasks\": {{\"check\": \"deno check\"}}}}"),
        )
        .unwrap();
        let start = std::time::Instant::now();
        assert_eq!(
            candidates_in("deno task ", tmp.path(), 10),
            ["deno task check"]
        );
        assert!(start.elapsed() < std::time::Duration::from_secs(1));
    }

    #[cfg(unix)]
    #[test]
    fn miseのファイルタスクは拡張子を除いた名前で出す() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("mise-tasks/test")).unwrap();
        for file in ["mise-tasks/build.sh", "mise-tasks/test/unit.sh"] {
            let path = tmp.path().join(file);
            std::fs::write(&path, "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        assert_eq!(
            candidates_in("mise run ", tmp.path(), 10),
            ["mise run build", "mise run test:unit"]
        );
        assert!(defines("mise", "build", tmp.path()));
    }

    #[test]
    fn bom付きのpackage_jsonのスクリプトも読む() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("package.json"),
            "\u{feff}{\"scripts\":{\"build\":\"vite build\"}}",
        )
        .unwrap();
        assert_eq!(candidates_in("npm run ", tmp.path(), 10), ["npm run build"]);
    }

    #[test]
    fn 括弧の入れ子が深い定義ファイルは解析せずにすぐ返す() {
        let tmp = tempfile::tempdir().unwrap();
        let depth = 100_000;
        std::fs::write(
            tmp.path().join("deno.jsonc"),
            format!("{{\"tasks\": {}{}}}", "[".repeat(depth), "]".repeat(depth)),
        )
        .unwrap();
        std::fs::write(
            tmp.path().join("Taskfile.yml"),
            format!(
                "x: {}{}\ntasks:\n  build: echo\n",
                "[".repeat(depth),
                "]".repeat(depth)
            ),
        )
        .unwrap();
        let start = std::time::Instant::now();
        assert!(candidates_in("deno task ", tmp.path(), 10).is_empty());
        assert!(candidates_in("task ", tmp.path(), 10).is_empty());
        assert!(start.elapsed() < std::time::Duration::from_secs(1));
    }

    #[test]
    fn taskfileのマージで継承したinternalと明示的な上書きを反映する() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("Taskfile.yml"),
            "version: '3'\nhidden: &hidden\n  internal: true\n  cmds: [echo hidden]\nmid: &mid\n  <<: *hidden\ntasks:\n  hidden:\n    <<: *mid\n  visible:\n    <<: *hidden\n    internal: false\n  first:\n    <<: [{internal: false}, *hidden]\n  last:\n    <<: [*hidden, {internal: false}]\n  001: echo numeric\n",
        )
        .unwrap();
        assert_eq!(
            candidates_in("task ", tmp.path(), 10),
            ["task 001", "task first", "task visible"]
        );
    }

    #[test]
    fn internalを継承しないタスクと不正なマージでも他の名前を失わない() {
        let tmp = tempfile::tempdir().unwrap();
        for merge in ["42", "[42]", "[{}, false]"] {
            std::fs::write(
                tmp.path().join("Taskfile.yml"),
                format!("tasks:\n  visible:\n    <<: {merge}\n  build: echo build\n"),
            )
            .unwrap();
            assert_eq!(
                candidates_in("task ", tmp.path(), 10),
                ["task build", "task visible"],
                "{merge}"
            );
        }
    }
}
