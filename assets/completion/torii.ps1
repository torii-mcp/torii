# Torii tab completion for PowerShell. Installed by `torii autocomplete install`.
# It asks `torii` itself for the candidates, so it follows every version. The
# word being typed goes as --cur=<word>: Windows PowerShell drops empty
# arguments to native commands.
Register-ArgumentCompleter -Native -CommandName torii, torii.exe -ScriptBlock {
    param($wordToComplete, $commandAst, $cursorPosition)
    $before = @($commandAst.CommandElements |
        Select-Object -Skip 1 |
        Where-Object { $_.Extent.EndOffset -lt $cursorPosition } |
        ForEach-Object { $_.ToString() })
    & torii __complete "--cur=$wordToComplete" @before 2>$null | ForEach-Object {
        [System.Management.Automation.CompletionResult]::new($_, $_, 'ParameterValue', $_)
    }
}
