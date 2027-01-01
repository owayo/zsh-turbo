# Configuration

[Back to README](../README.md)

Config file: `${XDG_CONFIG_HOME}/zsh-turbo/config.toml` when `XDG_CONFIG_HOME` is an absolute path; otherwise `~/.config/zsh-turbo/config.toml`. Empty and relative values use the default, following the [XDG Base Directory Specification](https://specifications.freedesktop.org/basedir/latest/).

The home directory must also be absolute. If neither location resolves to an absolute path, shell integration uses defaults without reading local configuration, and `configure` fails before opening the screen. An absolute `XDG_CONFIG_HOME` works even when `HOME` is relative. Font installation also fails if its destination cannot be resolved to an absolute path.

Automatic prompt and completion commands use absolute executable paths. If a command is found through an empty or relative PATH entry, it is not executed. Syntax highlighting still recognizes these entries because it checks file metadata and permissions without executing commands.

If the TOML file is invalid, diagnostics show its path and, when available, the line and column. The error omits the source text and values to keep custom commands private.

Configuration saves use atomic replacement and preserve existing file permissions. If the config file is a symlink, its target is updated and the link is kept. Concurrent saves use independent, exclusively created temporary files so one writer cannot overwrite another writer's in-progress data.

Run `zsh-turbo configure` to edit every setting below, or edit the config file directly. The TUI loads your existing configuration; press `S` to save it to the same file.

| Tab | Settings |
| --- | --- |
| Prompt | Style, font level, transient prompt, home symbol, truncation length and symbol, IP interface (empty for automatic), command input position |
| Segments | Left/right placement and ordering of built-in and custom segments |
| Git | Status, ahead/behind, and stash visibility |
| Suggest | Search strategy, highlight color, completion limit, key actions, task usage records |
| Style | Primary, success, error, and muted colors; Rainbow palette |
| Custom | Add/delete segments; edit name, command, icon, foreground, background, and condition |
| Shell | Completion directories, terminal integration, interface language (`auto`, `en`, `ja`), and font setup |
| Completions | Register, enable/disable, remove, and rebuild CLI completions |

Use `Tab` / `Shift` + `Tab` to switch tabs and Up/Down to select fields. `Enter` edits or toggles a field; Left/Right changes choices and numbers. Numbers also support direct entry with `Enter`. While editing, use Left/Right, `Home`, and `End` to move the cursor, `Enter` to confirm, and `Esc` to cancel.

Press `Esc` from the main screen to close. If there are unsaved changes, press `Esc` again to discard them, or another key to return. `q` no longer closes the TUI.

**Shell → Interface Language** is `auto` by default. Auto follows an explicit locale and uses the local time zone for `C.UTF-8` or missing locales; `Asia/Tokyo` and `Japan` select Japanese. Choose `English` or `日本語` to save a fixed language. The choice is stored as `[ui] language = "auto"`, `"en"`, or `"ja"`. **Shell → Terminal Font Setup** starts `zsh-turbo font` after leaving the TUI; save pending changes first. The wizard can edit Ghostty or cmux font and ligature settings, and shows profile instructions for Terminal.app and iTerm2.

The four Style colors, Suggest highlight color, and Custom foreground/background colors include swatches. Press `Enter` to open the 256-color palette, choose with arrows or `h/j/k/l`, confirm with `Enter`, or cancel with `Esc`. Press `e` for direct entry of a name such as `blue`, an index from `0` to `255`, or `#RRGGBB`. Suggest also accepts attributes such as `fg=8,bg=0,bold`; palette selection changes only the foreground color.

Primary controls directory text (the background on the left in Classic); Muted controls time and duration text; Success / Error control the successful/failed prompt symbol. Custom backgrounds apply on the left in Classic. Rainbow uses per-block overrides, then the selected palette on the left; the right prompt uses each segment's foreground color.

The Rainbow palette choices are `default`, `blue`, `green`, `blue_green`, `purple`, `cyan`, `pink`, `red`, `orange`, `ocean`, `forest`, `sunset`, `pastel`, and `grayscale`. Select **Style → Rainbow palette** with Left/Right or Enter. Each palette cycles through six foreground/background pairs. The palettes separate adjacent blocks using hue and lightness, with contrasting text colors. The default alternates dark blue, yellow, green, light purple, dark red, and light blue. Unknown names fall back to it.

In **Style → Rainbow block**, use Left/Right to choose a block placed on the left, then edit **Block foreground** and **Block background** with Enter. The full prompt stays visible above the color picker with the configured block order, colors, and separators. Arrow selections and RGB typing update this preview before confirmation; Enter applies the edit and Esc restores the previous colors. Blocks wrap when they exceed the preview width. The small sample also shows the foreground and background together. The selector includes built-in and custom blocks, even when their display condition is currently false. Individual colors override the palette for that named block and stay attached when blocks are reordered or hidden. Changing the palette preserves them. Choose **Reset block colors** to restore both palette colors; enter an empty value with `e` to restore just one component. These settings apply only to the left Rainbow prompt; status text and the success/error input symbol retain their meaning. Custom block renames also update their color settings.

Set **Prompt → Blank lines between prompts** to add 0–10 blank lines before each new prompt after Enter. Use Left/Right or enter a number with Enter. The default is 0. While this field is selected, the preview shows two prompts with the chosen gap. The `prompt.blank_lines` setting is independent of the command input position and applies to all styles, only on the left. Values above 10 in the config file render as 10. Changes take effect on the next prompt after saving; the same padding also appears at shell startup and after clearing the screen. Transient prompts preserve the spacing too. After upgrading, run `exec zsh` in existing shells to load the updated shell integration.

Set **Prompt → Command input** to **Same line** or **Next line**. This applies to all four styles. `prompt.newline = true` preserves the original two-line layout; `false` puts the input symbol after the left segments. The right prompt stays on the input line, and transient prompts remain compact. Saved palette and layout changes take effect at the next prompt.
blank_lines = 0         # Blank lines before each prompt (0–10)

In Custom, press `n` to add a definition, Left/Right to select one, and Backspace (⌫) twice to remove it and its placements. Renaming updates both prompt lists. Use `Alt` + `Enter` for newlines in commands. Select a custom segment in Available in the Segments tab, then press `L` to add it to the left or `R` to add it to the right. Use `L` / `R` on an existing placement to display it on both sides. Backspace removes a placement; `u` / `d` changes its order. The preview uses sample text and never executes custom commands.

Styles and segments take effect on the next prompt render after saving. Open a new zsh session to apply transient prompt, suggestion, and Shell settings. Configuration variables named `ZSH_TURBO_*` that are set before initialization take precedence over TOML; `ZSH_TURBO_IP_INTERFACE` also overrides `prompt.ip_interface`.

`suggest.max_suggestions` limits the `Ctrl` + `R` history menu, `zsh-turbo complete`, and the rows of the task, subcommand, and file lists shown while typing (default 10; 0 disables candidates; CLI `--max` overrides it for `complete`). Inline suggestions display the best prefix extension in a dim color. The history menu searches the full input, ranking prefix, substring, then fuzzy matches; equally strong matches use frequency, then recency. Up/Down or Tab selects a candidate, Enter inserts it, and a second Enter executes it. Esc / `Ctrl` + `C` restores the original input. Standard Tab completion remains available. `suggest` uses the configured strategy; `complete` defaults to prefix matching. Both accept `--strategy prefix|substring|fuzzy`. History entries containing control characters are excluded. Run `exec zsh` after upgrading to load the new shell integration.

```toml
[prompt]
prompt_style = "classic"  # lean, classic, rainbow, pure
newline = true          # false: input on the same line
font_level = "nerd"       # nerd, powerline, unicode, ascii
left_segments = ["os_icon", "dir", "git", "virtualenv"]
right_segments = ["duration", "status", "time"]
transient = true
ip_interface = ""        # Automatic when empty; e.g. en0 / eth0

[prompt.dir]
truncation_length = 3
truncation_symbol = "…"
home_symbol = "~"

[prompt.git]
show_ahead_behind = true
show_stash = true
show_status = true

[suggest]
strategy = "prefix"      # prefix, substring, fuzzy
highlight_color = "fg=8" # zsh region_highlight style
max_suggestions = 10
record_task_usage = true # false: do not record task usage
record_directory_history = true # false: stop adding directory history
# Note: ghost text is shown only when the candidate extends the current input.
# With substring/fuzzy, mid-string matches are used by `zsh-turbo suggest` /
# `complete` but are not displayed as inline ghost text.

# Custom command segments
[[prompt.custom]]
name = "wifi"
command = "networksetup -getairportnetwork en0 | cut -d: -f2 | xargs"
icon = "📶"
fg = "white"
bg = "24"
when = "always"  # or "env:VAR" or "file:path"

[style]
rainbow_palette = "default" # e.g. blue, green, ocean, sunset, pastel
primary_color = "blue"
success_color = "green"
error_color = "red"
muted_color = "bright_black"

[style.rainbow_overrides.os_icon]
fg = "231"
bg = "24"

[style.rainbow_overrides.dir]
fg = "16"
bg = "#f0c674"

[style.rainbow_overrides.git]
fg = "231"
bg = "88"

[shell]
completion_dirs = ""           # Colon-separated absolute paths; no ~ or $HOME expansion; relative entries are ignored
term_shell_integration = "auto" # auto, 1 (on), 0 (off)
```

Custom segment commands run through the shell with a 500ms timeout. Only stdout is displayed; commands that fail, time out, or write only to stderr are skipped. On macOS and Linux, a timeout terminates the command's process group, including pipelines and child processes.

## Available Segments

| Segment          | Description                          |
| ---------------- | ------------------------------------ |
| `dir`            | Current directory. `prompt.dir.truncation_length` keeps the last 3 levels by default. Set it to `0` to show all levels with the configured home symbol. |
| `git`            | Branch name, including full-width spaces, and counts of staged, modified and untracked files |
| `status`         | Non-zero exit code                   |
| `duration`       | Command execution time (>2s)         |
| `time`           | Current time (HH:MM:SS)             |
| `virtualenv`     | Python venv/conda environment        |
| `kubecontext`    | Kubernetes context                   |
| `aws`            | AWS profile (`AWS_SSO_PROFILE` > `AWS_VAULT` > `AWSUME_PROFILE` > `AWS_PROFILE` > `AWS_DEFAULT_PROFILE`) |
| `gcloud`         | GCP project from active gcloud config (`CLOUDSDK_CONFIG` when non-empty; otherwise `~/.config/gcloud`) |
| `terraform`      | Terraform / OpenTofu workspace (`*.tf`, `*.tf.json`, `*.tofu`, `*.tofu.json`, `.terraform`) |
| `docker_context` | Docker context                       |
| `direnv`         | direnv-loaded directory (`DIRENV_DIR`) |
| `nix_shell`      | Nix shell mode (`pure` / `impure`)   |
| `ssh`            | SSH session (user@host)              |
| `package`        | `name@version` from the nearest `package.json`, including files with a UTF-8 BOM |
| `jobs`           | Background job count                 |
| `os_icon`        | OS icon (macOS/Linux)                |
| `user`           | Username (root/SSH only)             |
| `host`           | Hostname (SSH only)                  |
| `node`           | Node.js version                      |
| `python`         | Python version                       |
| `rust`           | Rust version                         |
| `go`             | Go version                           |
| `ruby`           | Ruby version                         |
| `java`           | Java version                         |
| `php`            | PHP version                          |
| `swift`          | Swift version                        |
| `dotnet`         | .NET version                         |
| `load`           | 1-min load average (warning >70%, critical >90% per CPU) |
| `battery`        | Battery percent + charge state (macOS/Linux) |
| `disk_usage`     | Filesystem usage of CWD (shown only when ≥75%) |
| `ram`            | Memory usage (shown only when ≥75%) |
| `vi_mode`        | vi keymap state (insert/normal/visual via `ZSH_TURBO_VI_MODE`) |
| `proxy`          | "proxy" badge when `HTTP(S)_PROXY` / `ALL_PROXY` is set |
| `cpu_arch`       | CPU architecture (e.g. `arm64`, `x86_64`) |
| `root_indicator` | Shown when `USER=root`; falls back to uid 0 only when `USER` is unset |
| `dir_writable`   | Lock icon when the current directory is not writable |
| `ip`             | Primary IPv4 (`ZSH_TURBO_IP_INTERFACE` to override; macOS: `en0`, Linux: global scope) |
| *(custom)*       | Any command defined in `[[prompt.custom]]` |

### Custom command deadlines

Custom command segments have a 500 ms deadline and a 4 MiB output limit per stream. A timeout terminates the shell and its process group. Descendants that explicitly move to a different process group are outside that termination scope; retained output pipes do not extend the prompt's deadline.

### Git display limits

The Git segment reads branch and file status without running fsmonitor, external content filters, signature verification, or on-demand fetches. It requires a Git version supporting `--no-lazy-fetch`; the segment is hidden when that option is unavailable or required objects are missing. Git configuration and attributes are left unchanged.

Files transformed by external filters, such as Git LFS, may be counted as modified when their stat information changes. Changes to a submodule's commit are counted; uncommitted changes inside submodules are not scanned. A filter key containing characters other than ASCII letters, digits, `.`, `_`, or `-` hides the segment because its command cannot be safely overridden. Run `git status` directly when you need the repository's full filter and submodule behavior.

## Project task completion

Task definitions come from the current directory. `node --run` and `yarn workspace` also look in parent directories.

| Command | Definition |
| --- | --- |
| `make <target>` | First available `GNUmakefile`, `makefile`, or `Makefile`. Includes double-colon rules such as `build::` and skips variable assignments such as `OUT :::= value`. |
| `npm run <script>`, `npm run-script <script>`, `pnpm run <script>`, `bun run <script>`, `yarn run <script>` | `package.json` scripts |
| `yarn workspace <name>`, `yarn workspace <name> run <script>` | Package names from the root and workspace manifests, then the selected package’s `scripts` |
| `node --run <script>` | String entries in the first top-level `scripts` object of the nearest nonempty `package.json` |
| `uv run <script>` | `pyproject.toml` `[project.scripts]` |
| `deno task <name>` | `deno.json` or `deno.jsonc` tasks, plus `package.json` scripts |
| `mise run <task>`, `mise r <task>` | `mise.toml` or `.mise.toml` `[tasks]`, plus executable file tasks in the default task directories (`mise-tasks/`, `.mise-tasks/`, `mise/tasks/`, `.mise/tasks/`, `.config/mise/tasks/`) |
| `just <recipe>` | `justfile`, `Justfile`, or `.justfile` recipes (private recipes excluded) |
| `task <name>` (Go Task) | `Taskfile.yml`/`.yaml`, including `.dist` variants (internal tasks excluded, including inherited `internal: true`) |

`yarn workspace` searches upward for the nearest `package.json` with a `workspaces` declaration, stopping at the first directory with a `yarn.lock`. Both an array and `workspaces.packages` are supported. Use relative paths such as `tools/ui` or a single wildcard at the end such as `packages/*`. The search skips symlinks and omits duplicate package names. Exclusions, recursive patterns such as `**`, invalid manifests, or exceeding the search limits (2,048 traversal steps, 1 MiB per manifest, 8 MiB total) suppress workspace suggestions.

For `yarn workspace <name> run <script> ./`, the inline file list resolves relative paths from the selected package. If the package name is ambiguous or the script is absent from its manifest, the list stays hidden. Redirection targets such as `>logs/` still use the shell’s working directory.

For `node --run`, the search skips missing, permission-denied, and zero-byte files. A malformed file, a file larger than 1 MiB, or a package with no scripts stops the search. Typing `node` alone does not trigger a help lookup unless you register it for completion.

Makefile continuations are joined before extracting targets. A name containing escaped spaces or full-width spaces is skipped as a whole. Other targets on the same line remain available. Deno definitions support comments, trailing commas, and object-form tasks in both `deno.json` and `deno.jsonc`. Mise file tasks use names without the final extension (`mise-tasks/build.sh` becomes `mise run build`). A leading UTF-8 BOM is accepted in task definition files. Names beginning with `-` are excluded because task runners interpret them as options.

`make`, `just`, and `task` show their targets below the input as soon as the command name is typed. For commands with a run subcommand, scripts and tasks appear after that subcommand (`npm run`, `pnpm run`, `bun run`, `yarn run`, `uv run`, `deno task`, `mise run` or `mise r`). Typing only their command name, or a partial second word, lists the subcommands from `<command> --help` (Git uses `git help -a`) with descriptions instead; a word starting with `-` lists options. Choosing a subcommand inserts it with a trailing space, so `run` continues to the script list. The help output is parsed once and cached in `zsh-turbo/subcommands` under `$XDG_CACHE_HOME` (default `~/.cache`); it is read again when the executable changes, after 24 hours, or 5 minutes after a failure. Lines recalled with Up/Down or `Ctrl` + `R` do not show the subcommand list. Further input filters names by prefix; moving the cursor away from the end hides the list. While you type, up to **Suggest → Max Suggestions** rows are shown and `…` marks more; the list holds up to 256 entries, all selectable from the Down menu, and the heading counts every match even beyond that. Malformed or oversized files are ignored, and task managers are not executed while finding candidates. `zsh-turbo complete --project-only -- "make"` lists matching project tasks without history.

In the task list, the task you use most often appears as ghost text, and Down opens the menu with that task selected ([how it is chosen](#task-usage-records)). The list stays in name order. While you type, the entry matching the ghost suggestion is shown in the same bold cyan as the selection in the menu opened with Down (entering the menu adds `>` at the start of the row; Enter before entering the menu does not insert it). When the rows or the terminal height cannot show it, the list scrolls until that entry is on the last row and shows `…` on the hidden side. The menu opened with Down starts from the same position. The ghost suggestion is only the task, such as `make install`, without arguments you added before (such as `PREFIX=...`). In the subcommand list, the ghost text is the continuation from history, or the first entry when history has none, and Down selects the entry matching it (`run` when the ghost is `uv run pytest -x` from history). Tab accepts the ghost suggestion, and Enter before entering the list runs the line as typed, such as `make`. **Suggest → Tab: Default** uses normal zsh completion: scripts are completed after `run` (or `task`), and other words fall back to the existing completion definitions.

You can also type while the Down menu is open. The characters go into the input, and the list is filtered in place while the menu stays open. Multibyte characters such as Japanese, pasted text, and Backspace work the same way, and you can keep typing without waiting for the list to be fetched again. When the input ends right after a command name such as `make`, or after `npm run`, without a space, the separating space is added for you: with `install` selected after `make`, typing `i` changes the input to `make i` and narrows the list to targets starting with `i`. Inside the menu, an entry whose name matches what you typed exactly is also listed and selected. For example, with `fmt` and `fmt-check` defined, typing `fmt` in the menu selects `fmt`, and Enter inserts `make fmt`, not `make fmt-check`. The list shown before you enter the menu does not include an exact match.

Without an exact match, the menu keeps the entry you had selected as long as it remains in the list. Otherwise it selects the task you use most often (in subcommand and file lists, the entry matching the ghost suggestion), or else the first entry. If you press Tab or Enter right after typing, the menu waits up to one second for the new list and inserts the entry selected in it. It never inserts an entry from the old list; if the new list does not arrive in time, the menu closes and keeps what you typed. When nothing matches, the menu closes. Esc cancels only the selection and closes the menu, and `Ctrl` + `C` also closes the list until you edit the input. In each case, the characters you typed stay in the input; if you typed nothing in the menu, the input is the same as when you opened it. Other keys, such as Left and Right, are not accepted and beep.

### Task usage records

The preferred task combines its decaying use count in the current directory with its share of calls in that directory’s history. Counts halve every 30 days; the history share adds a weight of three uses. If neither source has a record, the first task is selected.

Records are saved in `${XDG_STATE_HOME:-~/.local/state}/zsh-turbo/task-usage.json` (`~/.local/state` when `XDG_STATE_HOME` is unset, empty, or a relative path). The file can be read and written only by you (0600), and its directory is created with 0700. Each record holds only the directory, the command name (such as `make` or `npm`), the task name, the decayed use count, and the last use time. The full command line and its arguments are never saved.

A task is recorded when you run a line that starts with a task command, and only if the task is defined in the file used for completion. Usage counts belong to the directory where you ran the command, including when `node --run` finds a parent package. Failed runs count too, since the record counts attempts to run a task. These forms are recorded:

- `make <target>` with a single target. `VAR=value` and options such as `-j8` are allowed, but lines that read another Makefile with `-C`, `-f`, `--directory`, `--file`, or `--makefile` are skipped.
- `just <recipe>` and `task <name>`
- `npm run <script>`, `npm run-script <script>`, `pnpm run <script>`, `bun run <script>`, `yarn run <script>`, and `uv run <script>`
- `yarn workspace <name> run <script>` (counts are separate for each package and for plain `yarn run`)
- `node --run <script>`
- `deno task <name>`, `mise run <task>`, and `mise r <task>`

Commands other than `make` may also take arguments after the task name. Apart from the required `--run` in `node --run`, options before `--` prevent recording. For example, `npm run build --prefix ../other`, `task build -d ../other`, and `pnpm run dev --filter web` can change where the task runs or which task file is read. Arguments after `--` are passed to the task, so `npm run build -- --watch` is recorded as `build`.

Lines containing `;`, `&`, `|`, `<`, `>`, parentheses, quotes, or backslashes, lines with more than one target, and lines starting with a space (the usual way to keep a command out of history) are not recorded. At most 1000 directory and task pairs are kept, and pairs whose weight falls below 0.01 (about 200 days after a single use) are dropped.

To stop recording, turn off **Suggest → Record Task Usage** in `zsh-turbo configure`, or set `record_task_usage = false` under `[suggest]` in `config.toml` (on by default). When it is off, nothing is recorded and existing records are ignored, so only that directory’s history decides. Nothing is recorded either while the config file cannot be read (for example, because of a TOML syntax error). Restart the shell after changing the setting. To delete the records, turn recording off, wait for any recording in progress to finish, and delete `task-usage.json` and `task-usage.lock`. While recording is on, the file is created again.

### Directory history

Ghost suggestions and `Ctrl` + `R` use commands run in the current directory. Parent and child directories are separate; symlinks to the same directory share history. Older shared history cannot be migrated because it has no directory metadata. Regular Up/Down navigation continues to use shared shell history.

Records are stored in `${XDG_STATE_HOME:-~/.local/state}/zsh-turbo/directory-history/` (empty or relative XDG_STATE_HOME values are ignored). Filenames hash the directory path. Full command lines, including arguments, are saved with owner-only permissions (0600). Each directory keeps the latest 1000 executions, up to 1 MiB. Lines starting with whitespace, containing control characters or newlines, or exceeding 4096 bytes are skipped. Unreadable configuration also stops recording.

Shell recording skips both directory history and task usage when history saving is disabled (`HISTFILE` is empty, `SAVEHIST=0`, or a private history context was opened with `fc -p`), when the line matches `HISTORY_IGNORE`, or when its command alias begins with whitespace. If a `zshaddhistory` function or hook array is present, recording is disabled by default: `preexec` cannot determine which lines the hook excluded. Set `ZSH_TURBO_RECORD_WITH_ZSHADDHISTORY=1` only if recording those lines is acceptable. Initialization keeps `HISTSIZE` and `SAVEHIST` values above 50,000.

Turn off **Suggest → Record Directory History**, or set `record_directory_history = false` under `[suggest]` to stop new records. Existing history remains searchable. This setting is independent of task usage recording. Restart the shell after changing it. To remove records, disable recording, wait for recording processes to finish, and delete the `directory-history` directory.

The public `suggest` / `complete` commands use this history by default. An explicit `--history-file <path>` searches that file instead; shell integration always uses directory history.

When neither `XDG_STATE_HOME` nor the home directory provides an absolute storage path, history is unavailable and nothing is saved in the working directory. Task and file lists continue to work. Reading explicit zsh history files restores escaped trailing spaces and non-extended `\:` entries; multiline continuation fragments are excluded even when the line ends in multiple backslashes.

If a malformed zsh escape would consume a line break or create a new one, the affected entry is skipped. Other complete entries remain searchable.

## File list

Typing a word that contains `/` lists the entries of that directory below the input. The part after the last `/` filters names by prefix, ignoring case and Unicode normalization, so names typed with an input method also match the decomposed (NFD) names that macOS often stores. Exact-case matches come first, then directories (shown with a trailing `/`), then the other names in order. Dotfiles appear only when the typed name starts with `.`. A regular file whose name already matches exactly is not listed while you type. The Down menu lists it and selects the file or directory whose name matches what you typed (with `alpha/` and `alpha.txt`, typing `alpha` selects `alpha/`).

The list also follows `--opt=./path`, `VAR=./path`, and redirection targets such as `>./out`. At the start of a command, only executables and directories are listed. `~` and exported variables such as `$HOME` or `${XDG_CONFIG_HOME}` are expanded for the lookup and kept as typed in the input. Words with globs, command substitution, `$'...'`, `~user`, or unexported variables are left to standard completion.

While you type, up to **Suggest → Max Suggestions** rows are shown and `…` marks more; 0 turns the list off. The entry matching the ghost suggestion is shown in the selection's cyan, and the list scrolls until it is visible when it does not fit. Down selects the entry matching the ghost suggestion (or the first entry), Up/Down (or `Shift` + `Tab` to move up) move, and the menu scrolls through up to 256 matches. Typing in the menu continues the input from its end and filters the list in place, as with tasks (see [project task completion](#project-task-completion)). Tab or Enter replaces the partial name with the selected one, escaping special characters or continuing the quote you opened. A directory keeps the quote open and switches the list to its contents; a file closes the quote and is followed by a space. Esc cancels only the selection; `Ctrl` + `C` also closes the list until you edit the input. Either way, the characters you typed stay in the input. When history offers no continuation, the first entry also appears as ghost text for Tab. Lines recalled with Up/Down or `Ctrl` + `R` do not show the list, so Down keeps moving through history. Long names are shortened with `…` to fit the terminal width. A directory read stops after 50,000 entries or 150 ms, and the count is then shown as `N+`.

## CLI completion registration

Help-based completion recognizes indented options from the first line, including help with CRLF line endings. For an option such as `--output FILE1`, Tab offers files for the argument.

Open **Completions** in `zsh-turbo configure`. The first screen lists registered commands. Use Up/Down and Enter to open a command's settings. Press `n` to add a CLI; cancelling the name edit discards the draft. Use Enter to edit settings, Esc to return to the list, Backspace (⌫) or `d` twice to confirm removal, and `s` to save. Press `r` to rebuild changed caches or `Shift` + `R` to force all saved registrations to rebuild. Both actions also appear as selectable rows in the details. Progress and results stay visible while you continue using the TUI. Restart zsh after adding, disabling, or removing registrations. Cache refreshes for existing registrations take effect in running shells.

Git is registered by default. Typing `git`, `git `, or `git cl` lists matching commands, including `clean`, from `git help -a`; Concept guides, configured aliases, and external Git extensions are excluded from this cached list; aliases and extensions use normal zsh Tab completion. Tab uses the existing zsh Git completion. A config without `completions` gets this default; an explicit list is used as-is, and `completions = []` disables all registrations.

- **Existing zsh completion** (`native`): keeps the completion already provided by `fpath` and enables the automatic subcommand list without generating a Tab cache.
- **Help** (default for new registrations): reads `COMMAND --help` and discovered subcommand help, generating option names, subcommands, descriptions, and file/path arguments. Help is read in the C locale even when the command exits with a nonzero status. Command rows with aliases, such as `build, b`, retain the canonical name `build`. Flag names such as `--[no-]color` produce both `--color` and `--no-color`. A flag ending in `...`, such as `-v, --verbose...`, is repeatable: the option list uses its actual name, and Tab still offers either alias after use, including after stacked short flags such as `-vv`. An ellipsis after an argument placeholder (`--include <FILE>...`) does not mark the flag itself as repeatable. The generated completion matches like other completions, ignoring case and falling back to substring matches, including file arguments of commands with subcommands (`tool --config onf` completes `myconfig.toml`). It handles common English help layouts; arbitrary help formats, dynamic values, and inherited global options may require native completions. Scans use at most four workers, four subcommand levels, 128 help pages, five seconds per page, and 120 seconds overall. Unavailable child help and scan limits keep the information already collected; unavailable root help fails generation.
- **Native generator**: enter an executable and its arguments as a JSON array, for example `["tool", "completion", "zsh"]`. No shell expansion or pipelines are applied. Use the CLI's documented generation command. A generator has a ten-second deadline.
- **Completion file**: enter a path to a trusted UTF-8 zsh `#compdef` file of at most 4 MiB. The source must be a regular file or a symlink to one. `~/` is supported. This also works for a CLI not installed yet. An invalid or oversized source preserves the previous cache.

The source is explicit: zsh-turbo does not guess commands that might perform an unrelated action. Generator output and files are executable zsh code, just like existing `fpath` completions.

Background help and generator commands are resolved through absolute PATH entries and executed by that resolved path, preserving symlink names used by shims. They run from `/` so the current project's configuration is not loaded implicitly. An executable found through an empty or relative PATH entry is rejected. The generator executable may also be an absolute path or start with `~/`; completion files and extra watched files must use one of these two forms. Relative paths such as `./generator` or `completions/_tool` are rejected.

```toml
[[completions]]
command = "git"
source = "native"

[[completions]]
command = "tool"
enabled = true
source = "help" # help / generator / file / native
# generator = ["tool", "completion", "zsh"]
# file = "~/completions/_tool"
watch_files = [] # e.g. ["~/bin/tool-core"] for a wrapper's actual executable
```

At shell startup and subsequent prompts (at least 30 seconds between checks), a background worker resolves executable paths and compares file metadata. It calculates SHA-256 only when metadata changes, then rebuilds when content, target path, registration, or extra watched files change. For a wrapper, shim, or plugin-driven CLI, add its actual executable/configuration files to **Extra files to watch**. Changes hidden behind an unchanged wrapper are not detected automatically. File sources watch both the completion file and the CLI executable when installed.

Cache files live in `${XDG_CACHE_HOME:-~/.cache}/zsh-turbo/managed-completions`. Tab uses already loaded functions and checks the cache file with zsh's built-in stat module; the cache layer does not launch a CLI/help/hash process on every keypress or Tab. Native completion scripts can still run their own commands to fetch dynamic candidates. Generation is locked per CLI, syntax-checked, and atomically published. A failure preserves the last working cache and is shown in the TUI. Unchanged failed inputs are retried after five minutes; changed settings/files and `--force` bypass this wait. Updates load on the next Tab after publication; a failed initial generation leaves existing zsh completion available. Missing, empty, or relative XDG cache settings fall back to `~/.cache`. If no absolute cache directory can be determined, managed caches and automatic help lists are disabled; existing zsh completion remains available.

Run `zsh-turbo completion-refresh` for an immediate change check, or add `--force` to rebuild without waiting for metadata to change. These commands report each registration's result.

Completion sources and watched files using `~/` require an absolute home directory. If the home directory is missing or relative, refreshing fails and preserves any existing cache.
