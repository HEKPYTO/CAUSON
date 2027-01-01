_causon_complete() {
    local cur prev first
    COMPREPLY=()
    cur="${COMP_WORDS[COMP_CWORD]}"
    prev="${COMP_WORDS[COMP_CWORD-1]}"
    first="${COMP_WORDS[1]:-}"
    if [[ "${first}" == "help" ]]; then
        if [[ ${COMP_CWORD} -eq 2 ]]; then
            COMPREPLY=( $(compgen -W "analyze" -- "${cur}") )
        fi
        return
    fi
    if [[ "${first}" != "analyze" || ${COMP_CWORD} -lt 2 ]]; then
        COMPREPLY=( $(compgen -W "analyze help -h --help -V --version" -- "${cur}") )
        return
    fi
    case "${prev}" in
        --estimator)
            COMPREPLY=( $(compgen -W "discrete ordinal kernel ksg" -- "${cur}") )
            return
            ;;
        --format)
            COMPREPLY=( $(compgen -W "jsonl table" -- "${cur}") )
            return
            ;;
        --source|--target|--window|--hop|--lags|--surrogates|--alpha|--seed)
            return
            ;;
    esac
    if [[ "${cur}" == -* ]]; then
        COMPREPLY=( $(compgen -W "--source --target --window --hop --estimator --lags --surrogates --alpha --seed --format --verbose -h --help -V --version" -- "${cur}") )
        return
    fi
    COMPREPLY=( $(compgen -f -- "${cur}") )
}
complete -F _causon_complete causon
