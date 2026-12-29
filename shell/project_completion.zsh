
function _zsh_turbo_project_completion() {
    emulate -L zsh
    setopt extendedglob ${_comp_options[@]}
    local target="${words[1]:t}" query="" full delegate
    local -a names
    # make・just・task はターゲットを直接取る。ほかは `run` や `--run` 等の後だけスクリプトを補完し、
    # 2 語目 (サブコマンド) は各 CLI 本来の補完に任せる。
    case "$target" in
        make|just|task)
            (( CURRENT == 2 )) && query="$target $PREFIX"
            ;;
        pnpm|bun|yarn|uv|npm|deno|mise|node)
            if [[ "$target:${words[2]}" == yarn:workspace ]]; then
                if (( CURRENT == 3 )); then
                    query="yarn workspace $PREFIX"
                elif (( CURRENT == 5 )) && [[ "${words[4]}" == run && "${words[3]}" != *[[:space:]]* ]]; then
                    query="yarn workspace ${words[3]} run $PREFIX"
                fi
            elif (( CURRENT == 3 )); then
                case "$target:${words[2]}" in
                    pnpm:run|bun:run|yarn:run|uv:run|npm:run|npm:run-script|deno:task|mise:run|mise:r|node:--run)
                        query="$target ${words[2]} $PREFIX"
                        ;;
                esac
            fi
            ;;
    esac
    if [[ -n "$query" ]]; then
        # 候補の最大数は入力中の一覧の行数なので Tab では使わず、一覧の上限まで受け取る。
        # 入力済みの名前と完全に一致するタスクも候補に含め、`fmt` が `fmt-check` に化けないようにする
        while IFS= read -r full; do
            [[ -n "$full" ]] && names+=("${full##* }")
        done < <("$ZSH_TURBO_CMD" complete --project-only --include-exact --max 256 -- "$query" 2>/dev/null)
        if (( ${#names} )); then
            compadd -Q -a names && return 0
        fi
    fi
    delegate="${_ZSH_TURBO_PROJECT_FALLBACK[$target]:-}"
    if [[ -n "$delegate" && "$delegate" != _zsh_turbo_project_completion ]]; then
        "$delegate" "$@"
    else
        _default
    fi
}

typeset -gA _ZSH_TURBO_PROJECT_FALLBACK
() {
    emulate -L zsh
    local target
    for target in "${_ZSH_TURBO_TASK_COMMANDS[@]}"; do
        _ZSH_TURBO_PROJECT_FALLBACK[$target]="${_comps[$target]:-}"
        compdef _zsh_turbo_project_completion "$target"
    done
}
