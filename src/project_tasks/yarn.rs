//! Yarn は起動せず、宣言されたワークスペースをパッケージ名で照合する。

use super::{after_keyword, script_names};
use crate::small_file::read_project_text;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

/// `yarn workspace` に続く文字列。名前の入力前は空文字列になる。
pub(super) fn workspace(query: &str) -> Option<&str> {
    after_keyword(after_keyword(query, "yarn")?, "workspace")
}

pub(super) fn valid_name(name: &str) -> bool {
    let part = |s: &str| {
        !s.is_empty()
            && !s.starts_with(['-', '.'])
            && s.chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
    };
    match name.strip_prefix('@') {
        Some(scoped) => scoped
            .split_once('/')
            .is_some_and(|(scope, name)| part(scope) && part(name)),
        None => part(name),
    }
}

// 入力ごとの探索量を制限する。上限に達したときは名前の一意性を保証できない。
struct Budget {
    entries: usize,
    bytes: usize,
}

impl Budget {
    fn visit(&mut self) -> Option<()> {
        self.entries = self.entries.checked_sub(1)?;
        Some(())
    }

    fn manifest(&mut self, dir: &Path) -> Option<Value> {
        self.visit()?;
        let path = dir.join("package.json");
        match path.symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(Value::Null),
            Ok(meta) if meta.is_file() => (),
            _ => return None,
        }
        let text = read_project_text(&path)?;
        self.bytes = self.bytes.checked_sub(text.len())?;
        serde_json::from_str(&text).ok()
    }

    /// 固定部分は各階層を順に調べ、親ディレクトリやリンクをたどらない。
    fn directory(&mut self, root: &Path, base: &str) -> Option<Option<PathBuf>> {
        if base.is_empty() || base.contains(['*', '?', '[', ']', '{', '}', '!', '(', ')', '\\']) {
            return None;
        }
        let mut dir = root.to_owned();
        for component in Path::new(base).components() {
            self.visit()?;
            match component {
                Component::CurDir => continue,
                Component::Normal(part) => dir.push(part),
                _ => return None,
            }
            match dir.symlink_metadata() {
                Ok(meta) if meta.is_dir() => (),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(None),
                _ => return None,
            }
        }
        Some(Some(dir))
    }

    fn directories(&mut self, root: &Path, patterns: &[Value]) -> Option<HashSet<PathBuf>> {
        let mut dirs = HashSet::new();
        for pattern in patterns {
            self.visit()?;
            let pattern = pattern.as_str()?.trim_end_matches('/');
            let (base, wildcard) = match pattern {
                "*" => (".", true),
                _ => pattern
                    .strip_suffix("/*")
                    .map_or((pattern, false), |dir| (dir, true)),
            };
            let Some(dir) = self.directory(root, base)? else {
                continue;
            };
            if !wildcard {
                if dir != root {
                    dirs.insert(dir);
                }
                continue;
            }
            for entry in fs::read_dir(dir).ok()? {
                self.visit()?;
                let entry = entry.ok()?;
                let name = entry.file_name();
                if name == "node_modules" || name.as_encoded_bytes().starts_with(b".") {
                    continue;
                }
                if entry.file_type().ok()?.is_dir() {
                    dirs.insert(entry.path());
                }
            }
        }
        Some(dirs)
    }
}

/// パッケージ名の列挙と実行先の解決で、探索範囲と上限をそろえる。
fn visit_packages(
    cwd: &Path,
    mut visit: impl FnMut(&Path, &str, &Value) -> Option<()>,
) -> Option<()> {
    let mut budget = Budget {
        entries: 2048,
        bytes: 8 * 1024 * 1024,
    };
    for root in cwd.ancestors() {
        let manifest = budget.manifest(root)?;
        let Some(definition) = manifest.get("workspaces") else {
            if root.join("yarn.lock").try_exists().ok()? {
                break;
            }
            continue;
        };
        let patterns = definition
            .get("packages")
            .unwrap_or(definition)
            .as_array()?;
        let dirs = budget.directories(root, patterns)?;
        let documents = std::iter::once((root, Some(manifest)))
            .chain(dirs.iter().map(|dir| (dir.as_path(), budget.manifest(dir))));
        for (dir, doc) in documents {
            let doc = doc?;
            if let Some(name) = doc["name"].as_str().filter(|s| valid_name(s)) {
                visit(dir, name, &doc["scripts"])?;
            }
        }
        return Some(());
    }
    None
}

fn selected_package<T>(cwd: &Path, selected: &str, take: impl Fn(&Path, &Value) -> T) -> Option<T> {
    let mut result = None;
    visit_packages(cwd, |dir, name, scripts| {
        if name == selected {
            if result.is_some() {
                return None;
            }
            result = Some(take(dir, scripts));
        }
        Some(())
    })?;
    result
}

pub(super) fn candidates(cwd: &Path, selected: &str) -> Option<Vec<String>> {
    if !selected.is_empty() {
        return selected_package(cwd, selected, |_, scripts| script_names(scripts, false));
    }
    let mut unique = BTreeMap::new();
    visit_packages(cwd, |_, name, _| {
        unique
            .entry(name.to_owned())
            .and_modify(|v| *v = false)
            .or_insert(true);
        Some(())
    })?;
    Some(
        unique
            .into_iter()
            .filter_map(|(name, once)| once.then_some(name))
            .collect(),
    )
}

pub(super) fn script_directory(cwd: &Path, selected: &str, script: &str) -> Option<PathBuf> {
    selected_package(cwd, selected, |dir, scripts| {
        scripts.get(script)?.as_str().map(|_| dir.to_owned())
    })?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project_tasks::{candidates_in, list_in};

    fn package(dir: &Path, text: &str) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("package.json"), text).unwrap();
    }

    #[test]
    fn 定義されたパッケージ名で絞り込みスクリプトと入力位置を返す() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        package(
            root,
            r#"{"name":"root","workspaces":{"packages":["packages/*","./packages/ui kit","tools"]},"scripts":{"local":"true"}}"#,
        );
        package(
            &root.join("packages/ui kit"),
            concat!(
                "\u{feff}",
                r#"{"name":"@demo/ui","scripts":{"build:ui":"true","build":"true","bad name":"true","-bad":"true","no":false}}"#
            ),
        );
        package(&root.join("tools"), r#"{"name":"cli"}"#);
        package(&root.join("other"), r#"{"name":"unlisted"}"#);
        let cwd = root.join("tools/src");
        fs::create_dir(&cwd).unwrap();
        let list = list_in("yarn workspace", &cwd, 2, false);
        assert_eq!(list.input, "yarn workspace ");
        assert_eq!(list.total, 3);
        assert_eq!(list.items[0].0, "@demo/ui");
        assert_eq!(list.items[1].0, "cli");
        assert_eq!(
            candidates_in("yarn workspace @demo/", &cwd, 10),
            ["yarn workspace @demo/ui"]
        );
        let list = list_in("yarn  workspace @demo/ui  run", &cwd, 1, false);
        assert_eq!(list.input, "yarn  workspace @demo/ui  run ");
        assert_eq!(list.total, 2);
        assert_eq!(list.items[0].1, "yarn  workspace @demo/ui  run build");
        let query = "yarn workspace @demo/ui run build";
        assert_eq!(
            candidates_in(query, &cwd, 10),
            ["yarn workspace @demo/ui run build:ui"]
        );
        assert_eq!(list_in(query, &cwd, 10, true).items[0].1, query);
        assert_eq!(candidates_in("yarn run", root, 10), ["yarn run local"]);
        for query in [
            "yarn workspace @demo/ui bu",
            "yarn workspace ui run",
            "yarn workspace @demo/ui runner",
            "yarn workspace cli run",
            "yarn workspace @demo/ui run build ",
            "yarn workspace ../ui run",
            "yarn workspaces",
        ] {
            assert!(candidates_in(query, root, 10).is_empty(), "{query}");
        }
        fs::write(cwd.join("yarn.lock"), "").unwrap();
        assert!(candidates_in("yarn workspace", &cwd, 10).is_empty());
    }

    #[test]
    fn 重複した名前や解釈できない指定を別のパッケージに紐付けない() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        for dir in ["a", "b"] {
            package(&root.join(dir), r#"{"name":"ui","scripts":{"dev":"cmd"}}"#);
        }
        for pattern in [
            r#"["*"]"#,
            r#"["a", "!a"]"#,
            r#"["a", "**"]"#,
            r#"["../*"]"#,
            r#"["/tmp/*"]"#,
        ] {
            package(root, &format!(r#"{{"workspaces":{pattern}}}"#));
            assert!(
                candidates_in("yarn workspace ui run", root, 10).is_empty(),
                "{pattern}"
            );
            assert!(
                candidates_in("yarn workspace", root, 10).is_empty(),
                "{pattern}"
            );
        }
        package(root, r#"{"workspaces":["a","b"]}"#);
        package(&root.join("b"), "{");
        assert!(candidates_in("yarn workspace ui run", root, 10).is_empty());
    }

    #[test]
    fn 探索と読み込みの上限を超えたら打ち切る() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        package(root, r#"{"name":"root"}"#);
        let mut budget = Budget {
            entries: 2,
            bytes: 2,
        };
        assert!(budget.manifest(root).is_none());
        assert!(budget.directories(root, &[Value::from("a")]).is_none());
    }

    #[cfg(unix)]
    #[test]
    fn リンク先をワークスペースとして探索しない() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        package(&root.join("real/member"), r#"{"name":"outside"}"#);
        std::os::unix::fs::symlink(root.join("real"), root.join("link")).unwrap();
        package(root, r#"{"workspaces":["link/member"]}"#);
        assert!(candidates_in("yarn workspace", root, 10).is_empty());
    }
}
