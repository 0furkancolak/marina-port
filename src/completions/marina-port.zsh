#compdef marina-port
# Completion for marina-port in zsh.
_marina_port() {
    local -a commands list_options options
    commands=(
        'list:List listening ports'
        'watch:Refresh the list on screen'
        'kill:Close the processes that hold ports'
        'info:Show everything known about the processes that hold ports'
        'connections:List connections'
        'free:Print the first free TCP port'
        'wait:Wait until a port is open or free'
        'open:Open a local port in the browser'
        'completions:Print a completion script'
    )
    list_options=(--udp --process --exposed --wide --notes --group --json)

    case $words[CURRENT-1] in
        --until) compadd open free; return ;;
        --process | --interval | --from | --timeout) return 1 ;;
    esac
    if (( CURRENT == 2 )); then
        if [[ $words[CURRENT] == -* ]]; then
            compadd -- $list_options --help --version
        else
            _describe command commands
        fi
        return
    fi
    case $words[2] in
        watch) options=(--udp --process --exposed --wide --notes --interval) ;;
        kill) options=(--udp --force --yes) ;;
        connections) options=(--udp --process --json) ;;
        info) options=(--udp --json) ;;
        free) options=(--from) ;;
        wait) options=(--udp --until --timeout) ;;
        completions) options=(bash zsh fish) ;;
        open) return 1 ;;
        *) options=($list_options) ;;
    esac
    compadd -- $options
}

# Called by the completion system when it is a file in fpath, otherwise it was sourced.
if [[ $zsh_eval_context[-1] == loadautofunc ]]; then
    _marina_port "$@"
else
    compdef _marina_port marina-port
fi
