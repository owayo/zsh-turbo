<p align="center">
  <img src="docs/images/app.png" width="128" alt="zsh-turbo">
</p>

<h1 align="center">zsh-turbo</h1>

<p align="center">
  Zsh prompts, autosuggestions, syntax highlighting, and completions in one Rust binary
</p>

<!-- standard:badges:start -->
<h3 align="center">Supported Platforms</h3>

<p align="center">
  <img src="https://img.shields.io/badge/Linux-FCC624?logo=linux&amp;logoColor=black" alt="Linux">
  <img src="https://img.shields.io/badge/macOS-000000?logo=apple&amp;logoColor=white" alt="macOS">
</p>

<p align="center">
  <a href="https://github.com/owayo/zsh-turbo/actions/workflows/ci.yml"><img src="https://github.com/owayo/zsh-turbo/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
  <a href="https://github.com/owayo/zsh-turbo/releases/latest"><img src="https://img.shields.io/github/v/release/owayo/zsh-turbo" alt="Release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/owayo/zsh-turbo" alt="License"></a>
</p>

<p align="center">
  <a href="README.md">English</a> |
  <a href="README.ja.md">日本語</a>
</p>
<!-- standard:badges:end -->

---

A single Rust binary that provides prompt rendering, input suggestions, syntax highlighting, and completion styling for zsh.

![zsh-turbo prompt with command completions](docs/images/screenshot.png)

## Features

- **Prompt Styles**: Lean, Classic (powerline), Rainbow, Pure with four selectable font levels
- **30+ Segments**: dir, git, virtualenv, kubecontext, aws, gcloud, terraform, docker, direnv, nix_shell, ssh, node/python/rust/go/ruby/java/php/swift/dotnet, package, jobs, os_icon, user, host, load, battery, disk_usage, ram, vi_mode, proxy, cpu_arch, root_indicator, dir_writable, ip
- **Custom Command Segments**: Define any segment in the TUI or TOML
- **Parallel Execution**: All segments run concurrently via `std::thread::scope`
- **Async Autosuggestions**: History-based with prefix, substring, and fuzzy strategies
- **Syntax Highlighting**: Commands, assignments, redirections including fd duplication (`2>&1`), paths, glob patterns including numeric ranges (`<1-10>`) with shell escape handling, strings, variables including zsh special parameters, and newline command separators. Full-width spaces and other Unicode spaces remain part of the word, as in zsh. Partially quoted or escaped names suppress alias and reserved-word recognition. Double-quoted escapes and line continuations are decoded when identifying commands.
- **PATH-Aware Highlighting**: Looks up only the command names in the input, including executable files in empty or relative `$PATH` entries. Loaded zsh module builtins are recognized too.
- **Transient Prompt**: Previous prompts simplify after command execution
- **Semantic Prompt Markers**: OSC 133 prompt markers for iTerm2 3.7+ and Warp, including right prompt and secondary prompt (`PS2`) ranges
- **Robust zsh Integration**: Initialization, widgets, and `compinit` tolerate user shell options such as `SH_GLOB` and `NO_UNSET`, preserve existing ZLE hooks and larger history limits, and accept CLI buffer values beginning with `-`. Suggestions and highlighting are limited to command input, excluding `vared` and `select`.
- **Safe Prompt Output**: Segment text escapes zsh prompt expansion and replaces terminal control characters
- **Interactive Configuration TUI**: Edit every setting in tabs (Prompt / Segments / Git / Suggest / Style / Custom / Shell / Completions), with live preview
- **`zsh-turbo install-font`**: Download MesloLGS NF into the OS user font directory
- **`zsh-turbo font`**: Choose a font and Ghostty/cmux ligature settings interactively
- **`zsh-turbo doctor`**: Diagnose terminal, fonts, tools, and config
- **Enhanced Completions**: Case-insensitive, grouped, cached, color-coded, and optional external completion directories

- **Managed CLI Completions**: Git is registered by default; its subcommand list includes `clean` from `git help -a`, while Tab keeps the existing zsh completion. Register any CLI in the Completions tab using help, a native generator, or a completion file. Help parsing recognizes repeatable flags such as `--verbose...` and keeps them available after use. Select a registration and press Backspace (⌫) or `d` twice to remove it. Binary changes trigger background cache rebuilds; Tab uses the cache. Background commands require absolute PATH entries; completion files and watched files use absolute paths or `~/`. Failed rebuilds preserve the working cache and wait five minutes before retrying unchanged inputs. See [configuration](docs/configuration.md#cli-completion-registration).

## Requirements

- **OS**: macOS, Linux
- **Shell**: zsh 5.4+
- **Git segment**: Git with `--no-lazy-fetch` support
- **Rust**: 1.98+ (for building from source, edition 2024; the tested toolchain is pinned in `mise.toml`)

## Terminal Font Setup

The default `unicode` font level and `ascii` do not need a Nerd Font. The `powerline` and `nerd` levels use additional glyphs; select a level under **Prompt → Font level** in `zsh-turbo configure`. Run `zsh-turbo font` (also available from **Shell → Terminal Font Setup**) to choose a font. It offers the terminal default, MesloLGS NF, and installed font families. MesloLGS NF is a reliable choice for Nerd Font icons, but it does not provide programming ligatures. A font with ligatures is a better choice if joined `!=`, `=>`, and `->` glyphs matter to you. `zsh-turbo install-font` installs MesloLGS NF without changing your terminal's selected font.

| Terminal | Font setting for `powerline` or `nerd` |
|---|---|
| [Ghostty 1.2+](https://ghostty.org/docs/config) | Built-in Nerd Font symbols usually suffice. The wizard can set the font and `font-feature = +calt` / `font-feature = +liga` in a chosen Ghostty config file. Reload the configuration afterward. |
| [cmux](https://github.com/manaflow-ai/cmux/issues/3518) | The wizard targets `~/Library/Application Support/com.cmuxterm.app/config.ghostty` for cmux, separate from standalone Ghostty's settings. Restart cmux afterward. |
| [macOS Terminal](https://support.apple.com/guide/terminal/trmltxt/mac) | The wizard shows the selected family. In the active profile, open **Terminal → Settings → Profiles → Text → Font → Change** and select it. |
| [iTerm2](https://iterm2.com/documentation-preferences-profiles-text.html) | The wizard shows the selected family. In the active profile, open **Settings → Profiles → Text** and set **Font**. If **Use Non-ASCII Font** is enabled, set that font too. |

For Ghostty and cmux, the wizard offers default, enabled (`+calt`, `+liga`), and disabled (`-calt`, `-liga`) ligatures. It previews the changes before writing. The wizard recognizes the opening and closing markers only on their own lines, so comments can mention them safely. Before replacing an existing configuration, it saves a backup readable only by the current user. A font must support these features for the flags to affect its appearance.

Open a new terminal window after changing its font. If icons still appear as `?` or boxes, run `zsh-turbo doctor` to inspect sample glyphs.

## Installation

<!-- standard:install:start -->
### Homebrew (macOS/Linux)

```bash
brew install owayo/zsh-turbo/zsh-turbo
```

### Cargo

Requires Rust 1.100 or later.

```bash
cargo install --git https://github.com/owayo/zsh-turbo --locked
```

### From GitHub Releases

Download the archive for your platform from [Releases](https://github.com/owayo/zsh-turbo/releases/latest), extract it, and put `zsh-turbo` on your `PATH`. Each release also includes `SHA256SUMS-<version>.txt` for checking the downloads.

| Platform | Archive |
|---|---|
| Linux (x86_64, GNU) | `zsh-turbo-<version>-x86_64-unknown-linux-gnu.tar.gz` |
| Linux (x86_64, musl) | `zsh-turbo-<version>-x86_64-unknown-linux-musl.tar.gz` |
| Linux (ARM64, GNU) | `zsh-turbo-<version>-aarch64-unknown-linux-gnu.tar.gz` |
| Linux (ARM64, musl) | `zsh-turbo-<version>-aarch64-unknown-linux-musl.tar.gz` |
| macOS (Apple Silicon) | `zsh-turbo-<version>-aarch64-apple-darwin.tar.gz` |

On macOS, if you downloaded the archive with a browser, remove the quarantine attribute before running it: `xattr -d com.apple.quarantine zsh-turbo`.

### From Source

Requires [mise](https://mise.jdx.dev/) (the Rust toolchain is pinned in `mise.toml`).

```bash
git clone https://github.com/owayo/zsh-turbo.git
cd zsh-turbo
make install
```

`make install` installs to `/usr/local/bin`. Set `INSTALL_PATH` to change it (for example `make install INSTALL_PATH="$HOME/.local/bin"`).
<!-- standard:install:end -->



## Usage

```bash
# Interactive configuration TUI
zsh-turbo configure

# Add to ~/.zshrc
eval "$(zsh-turbo init)"
```

For example, to use completion definitions from [zsh-completions](https://github.com/zsh-users/zsh-completions), clone the repository once and add its `src` directory before initializing zsh-turbo. Separate multiple directories with `:` and use absolute paths; relative entries are ignored so that completions in the current directory are never loaded:

```bash
git clone https://github.com/zsh-users/zsh-completions.git "$HOME/.zsh/zsh-completions"
```

Put these lines in `~/.zshrc`:

```bash
export ZSH_TURBO_COMPLETION_DIRS="$HOME/.zsh/zsh-completions/src"
eval "$(zsh-turbo init)"
```

Terminal shell integration is enabled automatically for iTerm2 3.7+ and Warp. It wraps prompts with OSC 133 markers so terminal features that inspect command ranges can exclude left prompt, right prompt, and secondary prompt cells. Set `ZSH_TURBO_TERM_SHELL_INTEGRATION=0` before initialization to disable it, or `1` to force it.

## CLI Help

The main command list in `zsh-turbo --help` shows setup and diagnostics: `init`, `configure`, `font`, `install-font`, and `doctor`. The longer help separately introduces shell integration and maintenance commands; `-h` shows only the short list.

The shell calls `prompt`, `suggest`, `complete`, `highlight`, and `record` automatically. These commands and the maintenance command `completion-refresh` are omitted from the main command list. Use `zsh-turbo <command> --help`, such as `zsh-turbo prompt --help` or `zsh-turbo completion-refresh --help`, for their individual help.

## Prompt Styles

| Style   | Description                                        |
| ------- | -------------------------------------------------- |
| Lean    | No background colors, minimal                      |
| Classic | Powerline separators with background-colored segments |
| Rainbow | Each segment cycles through a color palette        |
| Pure    | Minimal directory + git only                       |

In `zsh-turbo configure`, use **Style → Rainbow palette** to choose from 14 palettes, including blue, green, ocean, sunset, pastel, and grayscale. **Prompt → Command input** switches between the same line and the next line. The palettes now separate neighboring blocks with distinct hues and light/dark backgrounds. Use **Style → Rainbow block** to select OS, directory, Git, or a custom block, then set its foreground and background independently with the 256-color picker or RGB input. Individual colors stay attached to the block when reordered and survive palette changes. The full prompt preview remains visible above the color picker and updates immediately as you choose a color or type RGB values. **Prompt → Blank lines between prompts** sets the spacing after Enter from 0 to 10 blank lines. Press `S` to save and `Esc` to close; press `Esc` again to discard unsaved changes.

Set `truncation_length = 0` under `[prompt.dir]` to show every directory level. The default is three. The Git segment preserves full-width spaces in branch names.

## Key Bindings

| Key         | Action                  |
| ----------- | ----------------------- |
| Right Arrow | Accept one path segment or the next word |
| Alt+F       | Accept one word (emacs keymap) |
| Ctrl+Right  | Accept one word         |
| Up Arrow    | History search (prefix) |
| Down Arrow  | Select from a visible list (tasks, commands, files), starting at the entry matching the ghost suggestion (or the first) and filtering it as you type; otherwise search history (prefix) |
| Ctrl+R      | Ranked history menu (fuzzy search) |
| Tab         | Accept full suggestion; run standard completion when none is shown |

Starting with an empty input, Up browses all history and Down moves back toward newer entries and the empty input. With text entered, Up/Down retain the initial prefix while browsing matching entries. Editing the input starts a new search; asynchronous suggestions and highlighting do not reset it.

Suggestions are displayed and accepted only while the cursor is at the end of the buffer. Moving the cursor into existing text clears the ghost text; returning to the end restores the still-valid suggestion.

For example, if `ls -l` suggests `/path/to/hoge/fuga`, each Right Arrow press accepts `/path/`, then `/path/to/`, then `/path/to/hoge/`. If you have already typed `/path`, one press accepts `/to/` and leaves `/path/to/` in the input. Tab accepts the whole suggestion. You can assign the actions for Tab, Right Arrow, Alt+F, and Ctrl+Right separately in **Suggest** under `zsh-turbo configure`. Restart the shell after changing them.

Equally strong matches are ranked by frequency, then recency. `Ctrl+R` searches history using the current input, or the entire history when the input is empty. Choose with Up/Down or Tab, press Enter to insert, then Enter again to execute. Esc / Ctrl+C restores the original input and cursor. Set the menu limit in **Suggest → Max Suggestions**; the default is 10.

History suggestions prefer a prefix match over substring and fuzzy matches across the entire history file. Substring positions and fuzzy lengths are compared in characters, including Japanese text. Incomplete final entries, fragments of multiline commands, and entries with invalid UTF-8 are excluded. History decoding reuses the read buffer. Only the top candidates are selected, avoiding a full sort of all matches.

Ghost suggestions and Ctrl+R use history recorded in the directory where each command ran. Commands from other directories and older shared history without directory metadata are excluded. Regular Up/Down navigation still uses shared shell history. Suggestions accumulate as you run commands in each directory after enabling this feature. Records live in `${XDG_STATE_HOME:-~/.local/state}/zsh-turbo/directory-history/`; set `[suggest].record_directory_history = false` to stop new records. See [stored content and deletion](docs/configuration.md#directory-history).

Shell recording respects disabled history saving and `HISTORY_IGNORE`. When a `zshaddhistory` hook is present, recording stops by default because its exclusions cannot be identified from `preexec`. See [recording exclusions](docs/configuration.md#directory-history) before opting in. History files also preserve escaped trailing spaces and exclude all multiline continuations.

To search a specific history file from the CLI, pass `--history-file PATH` to `suggest` or `complete`. History paths retain the original filesystem bytes, including paths with non-UTF-8 names on Unix filesystems that support them.

Project tasks in the current directory take priority over history suggestions. Typing `make` shows targets from the Makefile below the input, and `just` and `task` show their recipes and tasks the same way. Commands that run scripts through a subcommand show them after it: `npm run`, `pnpm run`, `bun run`, `yarn run`, `uv run`, `deno task`, and `mise run`. Typing only the name of a registered CLI, such as `brew`, or a supported task runner, such as `uv` or `npm`, lists its subcommands instead (options after `-`). Disabled registrations are excluded. Registered files and generators provide Tab completion; the automatic list reads the CLI help. Candidates and available descriptions are cached from `--help` (`git help -a` for Git). Help that lists usage examples instead of commands is also supported; for example, `brew` and `brew i` show commands such as `install`. Only executables found through absolute PATH entries are queried. Further input filters the list by prefix. Press Down while the list is visible to select the ghost suggestion's task, then use Up/Down (or Shift+Tab to move up) to move through the tasks. The list stays in one column, with the selected task highlighted in cyan. Typing while a task is selected adds the characters to the input and filters the list in place; pasting and Backspace work the same way. For example, with `install` selected after `make`, typing `i` changes the input to `make i` and leaves only the targets starting with `i`. While you are selecting, the list also keeps a task whose name matches what you typed exactly, so with `fmt` and `fmt-check` defined, typing `fmt` and pressing Enter inserts `make fmt`, not `make fmt-check`. Tab or Enter inserts the selected command without running it; before you enter the list, Enter runs the line as typed, such as `make`. The selection ends when nothing matches what you typed. Esc cancels only the selection, and Ctrl+C also closes the list until you edit the input. In each case, the characters you typed stay in the input. Task files are parsed without running the tools. Tab accepts the ghost suggestion before entering the list; **Suggest → Tab: Default** uses normal zsh completion. See [supported commands and task files](docs/configuration.md#project-task-completion).

The list stays in name order, but the task you use most often becomes the ghost suggestion. For example, in a directory where you often run `make install`, typing `make` shows `make install` as ghost text instead of `build`, the first name, and Down selects `install`. While you type, that entry is shown in the same cyan as a selection made with Down (selecting it with Down adds `>` at the start of the row). When the terminal is too short to show it, the list scrolls until that entry is visible and shows `…` on the hidden side. How often you use a task is judged from a record of the tasks you run in each directory, together with how often that directory’s history calls them. The record is stored in `${XDG_STATE_HOME:-~/.local/state}/zsh-turbo/task-usage.json` and holds only directories, command names, task names, use counts, and last use times. Turn it off with **Suggest → Record Task Usage**; nothing is recorded while the config file cannot be read. See [task usage records](docs/configuration.md#task-usage-records) for what is recorded and how to delete it.

Makefile completion skips names beginning with a dot. For a rule such as `.stamp build check:`, it offers both `build` and `check`.

![Makefile targets listed below a make prompt](docs/images/make.png)

Typing a path lists the entries of its directory below the input in the same way. `ls -l ~/Documents/` lists the files in `~/Documents`, and `ls -l ~/Documents/rep` narrows the list to names starting with `rep`. Directories come first and end with `/`. Press Down to select an entry, then Tab or Enter to insert it with any escaping it needs. Choosing a directory switches the list to its contents; a file is followed by a space. See [file list](docs/configuration.md#file-list) for the matching rules.

When no history suggestion is shown, Tab also completes subcommands and options, such as `zsh-turbo conf<Tab>` and `zsh-turbo install-font --fo<Tab>`. Completion is generated from the CLI definition. Other commands use standard zsh completion and your `fpath`. Clearing or accepting the input unregisters pending suggestion handlers and preserves normal command error output. Both sides of the prompt are rendered with one CLI invocation.

If error output has already disappeared in a shell running an older version, use `exec zsh 2>/dev/tty` to restore stderr to the terminal and restart.

## Commands

```bash
zsh-turbo configure                    # Interactive configuration TUI
zsh-turbo init                         # Output zsh init script
zsh-turbo prompt --side left           # Render prompt
zsh-turbo suggest "query"              # Get suggestion (prefix)
zsh-turbo suggest "qry" --strategy fuzzy  # Fuzzy suggestion
zsh-turbo complete "prefix"            # List completions
zsh-turbo highlight "FOO=bar echo 2>&1"  # Syntax highlight buffer
zsh-turbo install-font                 # Install MesloLGS NF (use --force to overwrite)
zsh-turbo font                         # Interactive terminal font setup
zsh-turbo doctor                       # Diagnose environment
```

The configuration TUI defaults to **Shell → Interface Language: Auto**. Auto checks the first non-empty `LC_ALL`, `LC_MESSAGES`, then `LANG`. Plain `C`/`POSIX` locales select English. Otherwise, the first supported language in the colon-separated `LANGUAGE` list takes precedence, followed by an explicit Japanese or other locale. `C.UTF-8`/`POSIX.UTF-8` and missing locales have no language preference: Auto selects Japanese for the local `Asia/Tokyo` or `Japan` time zone and English otherwise. `TZ` takes precedence over the system time zone. Select English or 日本語 in the TUI to save an explicit choice. Configuration keys and values stay the same in both languages.

### Nerd Font Installation

`zsh-turbo install-font` downloads MesloLGS NF into the OS user font directory using `curl`:

- macOS: `~/Library/Fonts/`
- Linux: `~/.local/share/fonts/` (and refreshes `fc-cache` automatically)

The preflight write check uses an exclusively created, unique probe file and never truncates or removes an existing file. Downloads also use independently reserved temporary files, so concurrent installers cannot remove or replace each other's partial downloads.

The font download is pinned to a reviewed upstream revision. Before downloading fonts, the installer saves the upstream copyright notice and full Apache-2.0 license as `MesloLGS NF License.txt` in the same directory. Running the command again also supplies this document when all fonts are already installed; license documents are excluded from the installed/skipped font counts.

After installation, configure the terminal if needed and open a new terminal window. Installing the font does not change a terminal's selected font. See [Terminal Font Setup](#terminal-font-setup) for each terminal's instructions.

## Configuration

Config file: `${XDG_CONFIG_HOME}/zsh-turbo/config.toml` when `XDG_CONFIG_HOME` is an absolute path; otherwise `~/.config/zsh-turbo/config.toml`. Empty and relative values use the default.

If neither the XDG setting nor the home directory provides an absolute path, shell integration uses default settings and `configure` reports an error. Configuration, completion sources, and font installation never fall back to paths relative to the working directory.

Configuration saves use atomic replacement. Concurrent saves use independent, exclusively created temporary files so one writer cannot overwrite another writer's in-progress data.

Completion file registrations accept UTF-8 `#compdef` files up to 4 MiB. An oversized or invalid source leaves the last working completion cache available.

The Git prompt disables fsmonitor, external content filters, and on-demand fetches. It requires Git's `--no-lazy-fetch` option; unsupported Git versions hide this segment. See the [Git display limits](docs/configuration.md#git-display-limits) for filter and submodule behavior.

Run `zsh-turbo configure` to edit every setting below, or edit the config file directly. The TUI loads your existing configuration; press `S` to save it to the same file.

See the [configuration reference](docs/configuration.md) for all settings, TUI controls, colors, and segments.

## Development

<!-- standard:dev:start -->
Requires [mise](https://mise.jdx.dev/). Tool versions are pinned in `mise.toml`.

```bash
make setup   # Install the toolchain (mise) and dependencies
make ci      # Run the same checks as CI (no changes)
```

| Command | Description |
|---|---|
| `make setup` | Install the toolchain (mise) and dependencies |
| `make build` | Build a debug binary |
| `make release` | Build a release binary |
| `make run` | Run the debug binary (arguments via ARGS="...") |
| `make test` | Run the tests |
| `make lint` | Run clippy with warnings as errors |
| `make fmt` | Format the code (rewrites files) |
| `make fmt-check` | Check the formatting (no changes) |
| `make check` | Run fmt-check and lint (no changes) |
| `make ci` | Run the same checks as CI (no changes) |
| `make install` | Install the release binary to INSTALL_PATH (default /usr/local/bin) |
| `make uninstall` | Remove the binary from INSTALL_PATH |
| `make clean` | Remove build artifacts |

Run `make` to list every target. Releases are published from GitHub Actions (**Actions → Release → Run workflow**).
<!-- standard:dev:end -->

See the [development guide](docs/development.md) for distribution archives and license generation and verification.

## License

<!-- standard:license:start -->
[MIT](LICENSE)
<!-- standard:license:end -->

Dependencies retain their own licenses; their copyright notices, full license texts, and version-specific source links are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

The `option-ext` dependency is used unmodified under MPL-2.0. Its source is available under MPL-2.0 at the link in the notices; this does not change zsh-turbo's own MIT license. The separately downloaded MesloLGS NF font has its own [Apache-2.0 notice and terms](licenses/MesloLGS-NF.txt).
