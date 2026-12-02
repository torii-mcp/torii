# AGENTS.md

Este arquivo orienta agentes de código que trabalham no Torii. Ele vale para todo o repositório; arquivos `AGENTS.md` mais específicos podem complementar estas regras em subdiretórios.

## Missão do projeto

Torii é uma interface MCP local de execução controlada para agentes:

```text
agente -> MCP stdio -> Torii -> Jasper -> provider -> executável real
```

O Torii não é um CLI multicloud e não substitui `aws`, `kubectl`, `az` ou `gcloud`. Humanos usam as ferramentas humanas diretamente; agentes atravessam o Torii.

Antes de alterar comportamento, leia:

1. `docs/src/concepts/security-model.md`, os invariantes de segurança;
2. `docs/src/concepts/execution-flow.md`, o contrato de uma chamada;
3. `docs/src/development/architecture.md`, o mapa do código;
4. os testes relacionados à área alterada.

O repositório irmão `../awsgate` é somente referência. Nunca edite, formate, mova, apague ou gere arquivos nele.

## Invariantes que não podem regredir

1. Default deny: o que não foi aceito, concedido temporariamente ou aprovado é negado.
2. Deny explícito sempre vence accept, grant e aprovação humana.
3. Regra permanente entra na política só por gesto humano na janela e só se a simulação sobre aquele argv der o veredicto pretendido; a janela devolve a fronteira escolhida, o servidor reconstrói e grava a regra.
4. Em provider target-aware, política compõe em camadas: `deny` do compartilhado é piso e a política do target só soma; `accept` do target substitui o compartilhado. Criar política de target nunca remove um deny da raiz.
5. Matching é por prefixo de tokens, nunca por `String::starts_with` na linha reconstruída.
6. O MCP recebe `args: string[]` e, em providers target-aware, `target`; preserve `args` como vetor até `Command::args` e resolva o target somente por configuração humana.
7. Nunca monte linha de shell para encaminhar providers (`bash -c`, `sh -c`, `cmd /c`, PowerShell). No Windows, um `command` que resolve para wrapper `.bat`/`.cmd` é carregado pelo `cmd.exe` pelo próprio sistema; os argumentos continuam seguindo como vetor até `Command::args`, e um argumento que a citação de batch não consiga expressar precisa falhar o launch em vez de chegar ambíguo.
8. Política é avaliada antes de ler `.env`, credenciais ou cache de sessão.
9. Credenciais são aplicadas somente ao processo filho; nunca use `std::env::set_var` para sessão.
10. Não registre credenciais, valores de `.env` ou clipboard em lugar nenhum. Argumentos, motivo do agente e saída de uma chamada só entram na auditoria, e cifrados com a chave da máquina; nunca em stderr, mensagem de erro de log ou arquivo em texto.
11. Reautenticação só substitui a sessão anterior após validar a candidata.
12. Uma única renovação por provider simples ou target pode acontecer por vez.
13. Stdout do processo servidor pertence exclusivamente ao transporte MCP. Diagnósticos vão para stderr ou auditoria.
14. Uma tool por provider, nunca uma tool por operação.
15. O agente não recebe tools de `kill`, `reauth`, instalação ou edição de política.
16. Targets começam inativos; alias anunciado não concede acesso. O lease humano temporário é verificado depois do deny explícito e antes de grants, ambiente ou autenticação.
17. Lease de target é vinculado ao binding, relido do disco e atualizado com revisão/lock; uma aprovação aberta antes de `target clear` não pode restaurá-lo.
18. Não crie uma abstração genérica antes de dois providers reais demonstrarem a necessidade.
19. Provider é declaração, não código: nada de comportamento específico de um provider no motor, e nada que todo provider precisa (codificação da saída, limite de saída, execução sem shell) fica a cargo do pacote. A saída de qualquer provider é decodificada pelo runtime de um só jeito: UTF-8 quando válida; senão, no Windows, a página ANSI do sistema; nunca troca calada por `�` (o resultado diz `encoding` e `lossy`).

## Mapa do código

- `src/mcp/`: transporte stdio, descoberta dinâmica e dispatch de tools.
- `src/core/`: orquestra decisão, sessão, execução e resposta.
- `src/jasper/`: regras e grants; não executa processos nem lê credenciais.
- `src/providers/`: schema, registry e lifecycle de autenticação.
- `src/runtime/`: resolução do executável, execução sem shell e limite de saída.
- `src/control/`: interface humana de aprovação e autenticação.
- `src/config/`: paths, settings e arquivos de ambiente.
- `src/audit/`: auditoria em SQLite3 Multiple Ciphers, cifrada por inteiro (registro, banco, busca e chave no cofre do sistema).
- `src/log_cli/`: `torii log` (tail, search, show, export, prune).
- `src/config_cli/`: `torii config` (aparência e preferências de log).
- `src/console/`: o que o CLI imprime para gente ler; toda listagem usa `console::Table`, com cabeçalho, e toda mensagem ao humano usa `console::say` (feito, aviso, atenção). Telas interativas (listas de marcar) usam `cliclack`, com a mesma paleta.
- `vendor/libsqlite3-sys/`: `libsqlite3-sys` compilando SQLite3 Multiple Ciphers; mudanças marcadas `Torii:` e procedimento de atualização em `vendor/README.md`.
- `examples/`: fixtures de pacotes canônicos usadas em testes e no desenvolvimento do catálogo separado.
- `docs/`: documentação oficial em mdBook.

## Fluxo de trabalho

- Preserve alterações existentes do usuário e mantenha o escopo da tarefa.
- Use `rg`/`rg --files` para busca.
- Edite arquivos manualmente com patches; use formatadores para mudanças mecânicas.
- Não edite artefatos em `target/` ou `docs/book/`.
- Mudou configuração pública, resposta MCP, CLI ou invariantes? Atualize o livro na mesma mudança.
- Mudou um pacote em `examples/providers/`? Valide instalação, setup e upgrade local.
- Nunca coloque segredos reais em fixtures, exemplos, snapshots, logs ou mensagens de erro.

## Verificação obrigatória

Execute, nesta ordem:

```text
cargo fmt --all -- --check
cargo check --all-targets
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
mdbook build docs
```

No Windows com toolchain GNU, testes que linkam `eframe` precisam de MinGW-w64 completo (`dlltool.exe` e `as.exe`) no `PATH`. A máquina de referência usa:

```text
%LOCALAPPDATA%\Microsoft\WinGet\Packages\BrechtSanders.WinLibs.POSIX.MSVCRT_Microsoft.Winget.Source_8wekyb3d8bbwe\mingw64\bin
```

Em CI/headless, defina `TORII_NO_GUI=1`. Isso deve negar chamadas não resolvidas e cancelar coleta de autenticação com segurança.

## Toolchain

A versão do Rust é fixada em `rust-toolchain.toml` e vale igual para o CI e para as máquinas com `rustup`. Fixar evita que um lint novo do stable quebre o CI sem aparecer localmente, mas a versão não pode ficar parada.

**No início de toda sessão de trabalho neste repositório, avalie atualizar o toolchain:**

1. compare o `channel` do `rust-toolchain.toml` com o stable atual (`rustup check` ou <https://releases.rs>);
2. se houver versão nova, troque o `channel`, rode a verificação obrigatória com ela e corrija os lints novos;
3. faça um commit só com essa troca, separado do resto do trabalho;
4. se decidir não atualizar, diga ao humano o motivo.

## Critério de conclusão

Uma mudança está pronta quando o comportamento pedido está implementado, os invariantes continuam cobertos por testes, a documentação pública corresponde ao código e todas as verificações relevantes passam. Não declare suporte a uma estratégia ou provider apenas porque o schema aceita seu nome.
