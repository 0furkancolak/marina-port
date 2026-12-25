# Completion for marina-port in bash. It also works with bash 3.2, which comes with macOS.
_marina_port() {
    local current=${COMP_WORDS[COMP_CWORD]}
    local previous=${COMP_WORDS[COMP_CWORD - 1]}
    local command=${COMP_WORDS[1]}
    local list_options="--udp --process --exposed --wide --notes --group --json"
    local words=""

    case $previous in
        --until) words="open free" ;;
        --process | --interval | --from | --timeout) ;;
        *)
            case $command in
                watch) words="--udp --process --exposed --wide --notes --interval" ;;
                kill) words="--udp --force --yes" ;;
                connections) words="--udp --process --json" ;;
                info) words="--udp --json" ;;
                free) words="--from" ;;
                wait) words="--udp --until --timeout" ;;
                completions) words="bash zsh fish" ;;
                open) ;;
                *) words=$list_options ;;
            esac
            ;;
    esac
    if [[ $COMP_CWORD -eq 1 ]]; then
        words="list watch kill connections info free wait open completions"
        if [[ $current == -* ]]; then
            words="$list_options --help --version"
        fi
    fi
    COMPREPLY=($(compgen -W "$words" -- "$current"))
}
complete -F _marina_port marina-port
