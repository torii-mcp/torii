# Torii tab completion for fish. Installed by `torii autocomplete install`.
# It asks `torii` itself for the candidates, so it follows every version.
function __torii_complete
    set -l tokens (commandline -opc)
    set -l current (commandline -ct)
    command torii __complete "--cur=$current" $tokens[2..-1] 2>/dev/null
end
complete -c torii -f -a '(__torii_complete)'
