# Completar com Tab

O Torii completa com Tab no bash, zsh, fish e PowerShell: comandos e flags, e também valores lidos da sua configuração.

```text
torii des<Tab>                         → torii desktop
torii desktop <Tab>                    → install  status  check
torii reauth <Tab>                     → os providers instalados
torii target activate kubectl <Tab>    → os aliases do kubectl
torii config theme set <Tab>           → dark  light  nord
torii config fbc set sa<Tab>           → salvia
torii log search --provider <Tab>      → os providers instalados
torii agent install <Tab>              → codex  claude  gemini …
```

As flags só aparecem quando você digita `-`, a menos que sejam tudo o que o comando aceita naquele ponto.

## Instalar, trocar e remover

```bash
torii autocomplete install
```

Mostra uma lista de marcar com os shells encontrados na máquina: espaço marca e desmarca, enter aplica, Esc sai sem mudar nada. Os que já estão configurados vêm marcados; desmarcar um remove o que o Torii tinha posto para ele. Abra um shell novo para usar.

```bash
torii autocomplete install --detected   # configura todos os encontrados, sem perguntar
torii autocomplete status               # o que foi encontrado e o que está instalado
```

O `install.sh` e o `install.ps1` chamam `torii autocomplete install` no fim: com um terminal, a lista de marcar; sem um, `--detected`.

| Shell | O que o Torii escreve |
|---|---|
| bash | `~/.local/share/bash-completion/completions/torii`, que o pacote `bash-completion` carrega no primeiro Tab. Sem esse pacote, também um bloco no `~/.bashrc` que carrega o arquivo |
| zsh | a função `_torii` em `~/.local/share/torii/completion/zsh/` e um bloco no `~/.zshrc` (ou `$ZDOTDIR/.zshrc`) que a põe no `fpath` |
| fish | `~/.config/fish/completions/torii.fish`, carregado sob demanda |
| PowerShell 7 e Windows PowerShell | o script `torii.ps1` na pasta de dados do Torii e um bloco no `$PROFILE` que o carrega |

Os blocos ficam entre `# >>> torii autocomplete >>>` e `# <<< torii autocomplete <<<`; remover tira só eles. Um `$PROFILE` que não esteja em UTF-8 (o Windows PowerShell às vezes salva em UTF-16) não é tocado: o Torii avisa e mostra a linha para você colar.

O `sh` puro (dash, POSIX) não tem completação. Terminais como o Ghostty e o Rex usam a completação do shell que rodam, então funcionam sem nada a mais.

## Como funciona

O script de cada shell tem poucas linhas e só devolve a linha digitada ao próprio Torii:

```text
torii __complete --cur=<palavra sendo digitada> <palavras antes dela>
```

O Torii responde um candidato por linha. Os comandos saem da mesma lista que o help (um teste exige help para todo comando), e os valores saem da configuração no momento do Tab. Por isso o script instalado nunca fica desatualizado: um comando novo, um provider instalado ou um alias criado já aparecem no próximo Tab. `__complete` não lê credenciais nem executa provider; uma configuração que não carrega só oferece menos.
