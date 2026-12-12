use std::fs;
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

const START: &str = "# >>> zsh-turbo font >>>";
const END: &str = "# <<< zsh-turbo font <<<";
const MESLO_FAMILY: &str = "MesloLGS NF";
static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);
static JAPANESE: OnceLock<bool> = OnceLock::new();

fn tr<'a>(en: &'a str, ja: &'a str) -> &'a str {
    if *JAPANESE.get_or_init(crate::tui::interface_is_japanese) {
        ja
    } else {
        en
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TerminalKind {
    Ghostty,
    Cmux,
    MacTerminal,
    ITerm,
}

impl TerminalKind {
    /// 端末の選択肢に並べる順 (番号は 1 から)
    const ALL: [Self; 4] = [Self::Ghostty, Self::Cmux, Self::MacTerminal, Self::ITerm];

    fn name(self) -> &'static str {
        match self {
            Self::Ghostty => "Ghostty",
            Self::Cmux => "cmux",
            Self::MacTerminal => "Terminal.app",
            Self::ITerm => "iTerm2",
        }
    }

    /// `TERM_PROGRAM` の値から、選択肢の既定にする端末を決める。分からなければ Ghostty
    fn detect(term_program: &str) -> Self {
        match term_program.to_ascii_lowercase().as_str() {
            "cmux" => Self::Cmux,
            "apple_terminal" => Self::MacTerminal,
            "iterm.app" => Self::ITerm,
            _ => Self::Ghostty,
        }
    }
}

pub fn run() -> io::Result<()> {
    if !io::stdin().is_terminal() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            tr(
                "font setup requires an interactive terminal",
                "フォント設定には対話可能な端末が必要です",
            ),
        ));
    }
    println!("{}", tr("Terminal font setup", "端末フォント設定"));
    let terminal = choose_terminal()?;
    let fonts = installed_fonts();
    let family = choose_family(&fonts)?;
    match terminal {
        TerminalKind::MacTerminal | TerminalKind::ITerm => {
            show_manual_instructions(terminal, family.as_deref());
            Ok(())
        }
        TerminalKind::Ghostty | TerminalKind::Cmux => {
            configure_terminal(terminal, family.as_deref())
        }
    }
}

/// 端末を選ぶ。既定は `TERM_PROGRAM` から推定した端末
fn choose_terminal() -> io::Result<TerminalKind> {
    let detected = TerminalKind::detect(&std::env::var("TERM_PROGRAM").unwrap_or_default());
    println!("{}", terminal_menu());
    let default = TerminalKind::ALL
        .iter()
        .position(|&kind| kind == detected)
        .map_or(1, |i| i + 1);
    let number = choose_number(tr("Terminal", "端末"), default, TerminalKind::ALL.len())?;
    Ok(TerminalKind::ALL[number - 1])
}

fn terminal_menu() -> String {
    TerminalKind::ALL
        .iter()
        .enumerate()
        .map(|(i, kind)| format!("{}) {}", i + 1, kind.name()))
        .collect::<Vec<_>>()
        .join("  ")
}

/// フォントを選ぶ。None は端末の既定値のまま変えない
fn choose_family(fonts: &[String]) -> io::Result<Option<String>> {
    println!(
        "{}",
        tr(
            "Font: 1) Keep terminal default  2) MesloLGS NF  3) Choose an installed family",
            "フォント: 1) 端末の既定値  2) MesloLGS NF  3) インストール済みのフォントを選択"
        )
    );
    match choose_number(tr("Font", "フォント"), 1, 3)? {
        1 => Ok(None),
        2 => Ok(Some(MESLO_FAMILY.to_string())),
        _ => choose_installed_family(fonts).map(Some),
    }
}

/// インストール済みのフォントを名前で絞り込み、番号か正確なフォント名で選ぶ
fn choose_installed_family(fonts: &[String]) -> io::Result<String> {
    let query = ask(tr(
        "Filter installed fonts (blank lists first 30)",
        "フォント名で絞り込み（空欄で先頭 30 件）",
    ))?;
    let matches: Vec<&str> = fonts
        .iter()
        .filter(|font| {
            font.to_ascii_lowercase()
                .contains(&query.to_ascii_lowercase())
        })
        .map(String::as_str)
        .take(30)
        .collect();
    for (i, name) in matches.iter().enumerate() {
        println!("{}) {name}", i + 1);
    }
    let selected = ask(tr(
        "Number or exact font family",
        "番号または正確なフォント名",
    ))?;
    let family = pick_family(&matches, &selected)?;
    validate_family(family)?;
    Ok(family.to_string())
}

/// 一覧の番号かフォント名の入力から、使うフォント名を決める。一覧に無い番号 (`0` を含む) は
/// 別のフォントやフォント名 `2` として扱わず、誤りとして返す。
fn pick_family<'a>(matches: &[&'a str], input: &'a str) -> io::Result<&'a str> {
    let input = input.trim();
    match input.parse::<usize>() {
        Ok(number) => number
            .checked_sub(1)
            .and_then(|index| matches.get(index).copied())
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid font number")),
        Err(_) => Ok(input),
    }
}

/// 設定ファイルを書き換えない Terminal.app・iTerm2 では、フォントを選ぶ手順を表示する
fn show_manual_instructions(terminal: TerminalKind, family: Option<&str>) {
    let family = family.unwrap_or(tr("your preferred font", "使用したいフォント"));
    if terminal == TerminalKind::MacTerminal {
        println!(
            "{} {family}",
            tr(
                "Terminal → Settings → Profiles → Text → Font → Change: select",
                "ターミナル → 設定 → プロファイル → テキスト → フォント → 変更 で選択:"
            )
        );
    } else {
        println!(
            "{} {family}",
            tr(
                "iTerm2 → Settings → Profiles → Text → Font: select",
                "iTerm2 → Settings → Profiles → Text → Font で選択:"
            )
        );
        println!(
            "{}",
            tr(
                "If Use Non-ASCII Font is enabled, set its font as well.",
                "Use Non-ASCII Font が有効なら、そちらのフォントも設定してください。"
            )
        );
    }
    println!(
        "{}",
        tr(
            "Set Prompt → Font level in `zsh-turbo configure` to match the font's symbols.",
            "記号に合わせて `zsh-turbo configure` の Prompt → Font level を設定してください。"
        )
    );
}

/// Ghostty・cmux の設定ファイルに、フォントとリガチャの管理ブロックを書き込む。
/// 変更内容を表示して確認を取り、必要なら MesloLGS NF をインストールしてから保存する
fn configure_terminal(terminal: TerminalKind, family: Option<&str>) -> io::Result<()> {
    let ligatures = choose_ligatures(family)?;
    let path = choose_config_path(terminal)?;
    let resolved = resolve_path(&path)?;
    let previous = match fs::read_to_string(&resolved) {
        Ok(value) => value,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let updated = update_config(&previous, family, ligatures)?;
    println!(
        "\n{} {}: {}",
        terminal.name(),
        tr("configuration", "の設定"),
        path.display()
    );
    println!("{}", managed_block(family, ligatures)?);
    if updated == previous {
        println!(
            "{}",
            tr(
                "Already configured; no changes made.",
                "設定済みのため変更はありません。"
            )
        );
        return Ok(());
    }
    if !confirm(tr(
        "Apply these settings? [y/N]",
        "この設定を適用しますか？ [y/N]",
    ))? {
        println!("{}", tr("Cancelled.", "取り消しました。"));
        return Ok(());
    }
    if family == Some(MESLO_FAMILY)
        && confirm(tr(
            "Install MesloLGS NF if needed? [y/N]",
            "必要なら MesloLGS NF をインストールしますか？ [y/N]",
        ))?
    {
        crate::font_install::install_meslo_nerd_font(false, "\n")?;
    }
    write_config(&resolved, &previous, &updated)?;
    println!(
        "{}",
        tr(
            "Saved. Reload Ghostty or restart cmux to apply the font.",
            "保存しました。Ghostty は設定を再読み込み、cmux は再起動してください。"
        )
    );
    Ok(())
}

/// リガチャの設定を選ぶ (1: 端末の既定値、2: calt と liga を有効化、3: 無効化)
fn choose_ligatures(family: Option<&str>) -> io::Result<usize> {
    println!(
        "{}",
        tr(
            "Ligatures: 1) Terminal default  2) Enable calt + liga  3) Disable calt + liga",
            "リガチャ: 1) 端末の既定値  2) calt + liga を有効化  3) calt + liga を無効化"
        )
    );
    let ligatures = choose_number(tr("Ligatures", "リガチャ"), 1, 3)?;
    if family == Some(MESLO_FAMILY) && ligatures == 2 {
        println!(
            "{}",
            tr(
                "MesloLGS NF has no programming ligatures; these flags will not change its appearance.",
                "MesloLGS NF にプログラミング用リガチャはありません。この設定では見た目は変わりません。"
            )
        );
    }
    Ok(ligatures)
}

/// 書き込む設定ファイルを選ぶ。既定は一覧で最後の既存ファイル、なければ先頭
fn choose_config_path(terminal: TerminalKind) -> io::Result<PathBuf> {
    let candidates = config_candidates(terminal)?;
    println!("{}", tr("Configuration files:", "設定ファイル:"));
    for (i, path) in candidates.iter().enumerate() {
        println!(
            "{}) {}{}",
            i + 1,
            path.display(),
            if path.exists() {
                tr(" (exists)", "（既存）")
            } else {
                ""
            }
        );
    }
    let default_path = candidates
        .iter()
        .rposition(|path| path.exists())
        .map_or(1, |i| i + 1);
    let chosen = choose_number(tr("Write to", "書き込み先"), default_path, candidates.len())? - 1;
    if terminal == TerminalKind::Ghostty && chosen < default_path.saturating_sub(1) {
        println!(
            "{}",
            tr(
                "A later configuration file may override this choice.",
                "後で読み込まれる設定ファイルがこの選択を上書きする可能性があります。"
            )
        );
    }
    Ok(candidates[chosen].clone())
}

fn ask(label: &str) -> io::Result<String> {
    print!("{label}: ");
    io::stdout().flush()?;
    let mut input = String::new();
    if io::stdin().read_line(&mut input)? == 0 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            tr("input ended", "入力が終了しました"),
        ));
    }
    Ok(input.trim().to_string())
}

/// `[y/N]` の問い。`y` (大文字も可) だけを肯定とみなす
fn confirm(label: &str) -> io::Result<bool> {
    Ok(ask(label)?.eq_ignore_ascii_case("y"))
}

fn choose_number(label: &str, default: usize, max: usize) -> io::Result<usize> {
    loop {
        let answer = ask(&format!("{label} [{default}]"))?;
        if answer.is_empty() {
            return Ok(default);
        }
        if let Ok(n) = answer.parse::<usize>()
            && (1..=max).contains(&n)
        {
            return Ok(n);
        }
        println!(
            "{} 1–{max}.",
            tr("Choose a number from", "番号を選んでください:")
        );
    }
}

fn installed_fonts() -> Vec<String> {
    let output = Command::new("ghostty")
        .arg("+list-fonts")
        .output()
        .ok()
        .or_else(|| {
            Command::new("/Applications/Ghostty.app/Contents/MacOS/ghostty")
                .arg("+list-fonts")
                .output()
                .ok()
        });
    let mut fonts: Vec<String> = output
        .filter(|o| o.status.success())
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .filter(|line| !line.starts_with(char::is_whitespace) && !line.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    fonts.sort();
    fonts.dedup();
    fonts
}

fn config_candidates(terminal: TerminalKind) -> io::Result<Vec<PathBuf>> {
    let home = dirs::home_dir()
        .filter(|home| home.is_absolute())
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "home directory unavailable"))?;
    if terminal == TerminalKind::Cmux {
        return Ok(vec![home.join(
            "Library/Application Support/com.cmuxterm.app/config.ghostty",
        )]);
    }
    let xdg = crate::config::config_base_from_xdg(std::env::var_os("XDG_CONFIG_HOME"))?;
    let mut choices = vec![xdg.join("ghostty/config.ghostty")];
    let old = xdg.join("ghostty/config");
    if old.exists() {
        choices.push(old);
    }
    let app_support = home.join("Library/Application Support/com.mitchellh.ghostty/config.ghostty");
    if app_support.exists() {
        choices.push(app_support);
    }
    let app_support_old = home.join("Library/Application Support/com.mitchellh.ghostty/config");
    if app_support_old.exists() {
        choices.push(app_support_old);
    }
    Ok(choices)
}

fn validate_family(family: &str) -> io::Result<()> {
    if family.is_empty()
        || family
            .chars()
            .any(|c| c.is_control() || c == '#' || c == '=' || c == '"')
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid font family",
        ));
    }
    Ok(())
}

fn managed_block(family: Option<&str>, ligatures: usize) -> io::Result<String> {
    let mut text = format!("{START}\n");
    if let Some(family) = family {
        validate_family(family)?;
        text.push_str("font-family = \"\"\n");
        text.push_str(&format!("font-family = {family}\n"));
    }
    if ligatures == 2 || ligatures == 3 {
        let sign = if ligatures == 2 { '+' } else { '-' };
        text.push_str(&format!(
            "font-feature = {sign}calt\nfont-feature = {sign}liga\n"
        ));
    }
    text.push_str(END);
    Ok(text)
}

fn update_config(previous: &str, family: Option<&str>, ligatures: usize) -> io::Result<String> {
    let block = managed_block(family, ligatures)?;
    let mut offset = 0;
    let mut markers = previous.split_inclusive('\n').filter_map(|line| {
        let start = offset;
        offset += line.len();
        let content = line.trim_end_matches(['\r', '\n']);
        let marker = content.trim_matches([' ', '\t']);
        matches!(marker, START | END).then_some((marker, start..start + content.len()))
    });
    let newline = if previous.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut result = previous.to_string();
    match (markers.next(), markers.next(), markers.next()) {
        (Some((START, start)), Some((END, end)), None) => {
            result.replace_range(start.start..end.end, &block.replace('\n', newline));
        }
        (None, None, None) => {
            if family.is_some() || ligatures != 1 {
                if !result.is_empty() && !result.ends_with('\n') {
                    result.push_str(newline);
                }
                result.push_str(&block.replace('\n', newline));
                result.push_str(newline);
            }
        }
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "font managed block is incomplete or duplicated",
            ));
        }
    }
    Ok(result)
}

fn resolve_path(path: &Path) -> io::Result<PathBuf> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => fs::canonicalize(path),
        Ok(_) => Ok(path.to_path_buf()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(path.to_path_buf()),
        Err(e) => Err(e),
    }
}

fn write_config(path: &Path, expected: &str, updated: &str) -> io::Result<()> {
    write_config_with_sequence(
        path,
        expected,
        updated,
        NEXT_TEMP.fetch_add(1, Ordering::Relaxed),
    )
}

fn write_config_with_sequence(
    path: &Path,
    expected: &str,
    updated: &str,
    sequence: u64,
) -> io::Result<()> {
    let current = match fs::read_to_string(path) {
        Ok(value) => value,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    if current != expected {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "configuration changed while editing",
        ));
    }
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid config path"))?;
    fs::create_dir_all(parent)?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let temp = parent.join(format!(
        ".{name}.zsh-turbo-{}-{sequence}",
        std::process::id()
    ));
    let mut file = crate::state::private_options()
        .create_new(true)
        .open(&temp)?;
    let result = (|| {
        if let Ok(metadata) = fs::metadata(path) {
            file.set_permissions(metadata.permissions())?;
        }
        file.write_all(updated.as_bytes())?;
        file.sync_all()?;
        if path.exists() {
            let backup = parent.join(format!(
                "{name}.zsh-turbo-backup-{}-{sequence}",
                std::process::id()
            ));
            let mut backup_file = crate::state::private_options()
                .create_new(true)
                .open(&backup)?;
            backup_file.write_all(expected.as_bytes())?;
            backup_file.sync_all()?;
            println!("Backup: {}", backup.display());
        }
        if fs::read_to_string(path).unwrap_or_default() != expected {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "configuration changed while editing",
            ));
        }
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn term_programから既定の端末を決める() {
        for (term_program, expected) in [
            ("ghostty", TerminalKind::Ghostty),
            ("cmux", TerminalKind::Cmux),
            ("Apple_Terminal", TerminalKind::MacTerminal),
            ("iTerm.app", TerminalKind::ITerm),
            ("ITERM.APP", TerminalKind::ITerm),
            ("", TerminalKind::Ghostty),
            ("vscode", TerminalKind::Ghostty),
        ] {
            assert_eq!(
                TerminalKind::detect(term_program),
                expected,
                "{term_program}"
            );
        }
    }

    #[test]
    fn フォントは一覧の番号か名前で選び一覧に無い番号は誤りにする() {
        let matches = ["Menlo", "MesloLGS NF"];
        assert_eq!(pick_family(&matches, "1").unwrap(), "Menlo");
        assert_eq!(pick_family(&matches, " 2 ").unwrap(), "MesloLGS NF");
        assert_eq!(pick_family(&matches, "Monaco").unwrap(), "Monaco");
        for input in ["0", "3", "30"] {
            assert_eq!(
                pick_family(&matches, input).unwrap_err().kind(),
                io::ErrorKind::InvalidInput,
                "{input}"
            );
        }
        assert!(pick_family(&[], "1").is_err());
    }

    #[test]
    fn 端末の選択肢を番号順に並べる() {
        assert_eq!(
            terminal_menu(),
            "1) Ghostty  2) cmux  3) Terminal.app  4) iTerm2"
        );
    }

    #[test]
    fn 一時ファイルの予約に失敗しても既存ファイルを残す() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("config");
        let temp = dir
            .path()
            .join(format!(".config.zsh-turbo-{}-42", std::process::id()));
        fs::write(&config, "theme = dark\n").unwrap();
        fs::write(&temp, "another writer\n").unwrap();
        assert_eq!(
            write_config_with_sequence(&config, "theme = dark\n", "theme = light\n", 42)
                .unwrap_err()
                .kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read_to_string(&config).unwrap(), "theme = dark\n");
        assert_eq!(fs::read_to_string(&temp).unwrap(), "another writer\n");
    }

    #[test]
    fn managed_block_is_idempotent_and_keeps_other_settings() {
        let original = "theme = dark\n";
        let first = update_config(original, Some("MesloLGS NF"), 2).unwrap();
        assert!(first.starts_with(original));
        assert!(first.contains("font-feature = +calt\nfont-feature = +liga"));
        assert_eq!(
            update_config(&first, Some("MesloLGS NF"), 2).unwrap(),
            first
        );
        assert!(
            update_config(&first, Some("JetBrains Mono"), 3)
                .unwrap()
                .contains("font-feature = -liga")
        );
    }

    #[test]
    fn コメント中のマーカーを残して独立した行の管理ブロックだけを更新する() {
        for newline in ["\n", "\r\n"] {
            let notes = [
                format!("# 開始の例: {START}"),
                "theme = light".to_owned(),
                format!("{END} は終了の例"),
            ]
            .join(newline);
            let added = update_config(&notes, Some("Mono"), 2).unwrap();
            assert!(added.starts_with(&format!("{notes}{newline}{START}{newline}")));
            let edited =
                update_config(added.trim_end_matches(['\r', '\n']), Some("Mono"), 3).unwrap();
            assert!(edited.starts_with(&notes));
            assert!(edited.ends_with(&format!("font-feature = -liga{newline}{END}")));
            let indented = format!("before{newline}  {START}\t{newline}\t{END} {newline}after");
            assert_eq!(
                update_config(&indented, None, 1).unwrap(),
                format!("before{newline}{START}{newline}{END}{newline}after")
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn 非公開の端末設定をバックアップしても他の利用者に読み取り権限を与えない() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("config");
        fs::write(&config, "theme = dark\n").unwrap();
        fs::set_permissions(&config, fs::Permissions::from_mode(0o600)).unwrap();
        write_config_with_sequence(&config, "theme = dark\n", "theme = light\n", 42).unwrap();
        let backup = dir
            .path()
            .join(format!("config.zsh-turbo-backup-{}-42", std::process::id()));
        assert_eq!(fs::read_to_string(&backup).unwrap(), "theme = dark\n");
        assert_eq!(
            fs::metadata(&backup).unwrap().permissions().mode() & 0o077,
            0
        );
    }

    #[test]
    fn malformed_markers_are_rejected() {
        for previous in [START, END, &format!("{END}\n{START}")] {
            assert!(update_config(previous, None, 1).is_err());
        }
        assert!(update_config(&format!("{START}\n{END}\n{START}\n{END}"), None, 1).is_err());
        assert!(managed_block(Some("bad\nvalue"), 1).is_err());
    }

    #[test]
    fn default_choices_do_not_create_a_block_and_crlf_is_preserved() {
        assert_eq!(
            update_config("theme = dark\n", None, 1).unwrap(),
            "theme = dark\n"
        );
        let first = update_config("theme = dark\r\n", Some("Fira Code"), 2).unwrap();
        assert!(!first.replace("\r\n", "").contains('\n'));
        assert_eq!(update_config(&first, Some("Fira Code"), 2).unwrap(), first);
    }

    #[test]
    fn symlink_is_preserved_and_concurrent_change_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("target");
        fs::write(&target, "theme = dark\n").unwrap();
        let link = dir.path().join("config");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&target, &link).unwrap();
        #[cfg(unix)]
        {
            let resolved = resolve_path(&link).unwrap();
            let updated = update_config("theme = dark\n", None, 2).unwrap();
            write_config(&resolved, "theme = dark\n", &updated).unwrap();
            assert!(
                fs::symlink_metadata(&link)
                    .unwrap()
                    .file_type()
                    .is_symlink()
            );
            assert!(write_config(&resolved, "theme = dark\n", &updated).is_err());
        }
    }
}
