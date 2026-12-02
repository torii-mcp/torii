# Torii tab completion for bash. Installed by `torii autocomplete install`.
# It asks `torii` itself for the candidates, so it follows every version.
_torii() {
    local IFS=$'\n'
    COMPREPLY=($(command torii __complete "--cur=${COMP_WORDS[COMP_CWORD]}" "${COMP_WORDS[@]:1:COMP_CWORD-1}" 2>/dev/null))
}
complete -o bashdefault -o default -F _torii torii
