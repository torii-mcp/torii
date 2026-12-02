# Arquitetura do código

O entrypoint `src/main.rs` delega a `app`, que separa prompt interno, control plane e servidor MCP.

```text
src/
├── app.rs                  startup e roteamento da CLI de controle
├── help.rs                 textos de help e as formas de pedir ajuda
├── targets.rs              control plane de targets
├── policy.rs               edição humana validada das políticas
├── config_cli/             `torii config`: aparência e preferências de log
├── desktop/                `torii desktop` (Linux): entrada .desktop, extensão GNOME e script KWin
├── completion/             `torii autocomplete` e `torii __complete`: completação com Tab dos shells
├── home_files.rs           arquivos fora da configuração: escrita idempotente e bloco marcado em rc
├── self_upgrade.rs         troca verificada do próprio binário
├── agents/codex.rs         integração Codex e guard compartilhado de shell
├── agents/portable.rs      adapters JSON: Claude, Gemini, Cursor, Antigravity, opencode, Copilot e pi
├── mcp/server.rs           protocolo e tools dinâmicas
├── core/invoke.rs          orquestração de uma chamada
├── target_access.rs         leases temporários de aliases target-aware
├── jasper/                 regras e grants
├── providers/
│   ├── config.rs           schema YAML
│   ├── registry.rs         descoberta de providers/targets
│   ├── packages.rs         manifest, fontes, catálogo e lifecycle de pacotes
│   └── auth/session.rs     lifecycle de sessão
├── runtime/exec.rs         processos filhos
├── control/gui.rs          janelas em subprocesso
├── control/chrome.rs       barra de título própria e janela dobrada
├── control/preview.rs      janela de exemplo do `torii config … test`
├── control/theme/          paletas dark, light e nord, e a cor da barra dobrada
├── config/                 paths, settings, env e aparência
├── audit/                  auditoria: registro, banco SQLite3 Multiple Ciphers, busca e chave no cofre
├── log_cli/                `torii log`: tail, search, show, export e prune
├── console/                tabelas (`Table`, colunas de estado em cor), mensagens (`say`) e estilo só em terminal
└── error.rs                erros públicos seguros
```

## Dependências entre camadas

`mcp` chama `core`; `core` chama Jasper, lease de target, sessão, control e runtime. Jasper permanece puro em relação a processo e autenticação. Runtime não decide política. Providers descrevem mecanismo, não operações permitidas. Depois de deny explícito e antes de grants ou sessão, `core` exige lease válido para aliases target-aware; ele o relê antes de ambiente/autenticação e antes do runner. Depois de allow, um target `kubectl_context` ou `helm_kube_context` pode delegar autenticação ao lifecycle de outro provider não target-aware; o ambiente retornado é composto somente para o processo filho alvo. Um target `aws_profile` usa seu próprio escopo, fixa o profile e confere a conta via STS antes do runner.

## GUI em subprocesso

O servidor usa stdout para MCP, então prompts são abertos por uma nova execução do próprio binário com o subcomando interno `__prompt`. Pedido e resposta usam JSON pelos pipes privados. Durante autenticação, uma thread de background do subprocesso da GUI executa o validator sem bloquear o repaint; somente uma candidata validada retorna ao processo pai para persistência. Stderr do prompt é suprimido. O subprocesso lê o tema e a cor da barra dobrada do `settings.yaml` ao abrir e fixa a paleta para a vida da janela; por isso trocar a aparência não exige reiniciar o servidor.

## Estado compartilhado

`ProviderRegistry` guarda providers e targets em `Arc`, com mutex assíncrono por provider e, quando necessário, por target. Settings, providers e targets são carregados no startup. O campo `provider` de cada target é validado depois que todo o registry é montado. `kubectl_context` e `helm_kube_context` herdam cache e lock do lifecycle indicado; `aws_profile` os mantém no próprio target. Leases ficam em um arquivo por provider, com digest de binding, revisão, arquivo de lock exclusivo do sistema operacional e escrita atômica; o handle do lock é liberado pelo sistema ao término do processo, sem TTL ou limpeza por timeout de lock stale. Eles são relidos durante chamadas. Regras e grants também são lidos durante chamadas.

## Onde adicionar comportamento

- nova semântica de política: `jasper/`, com testes de token boundary;
- nova estratégia de auth comprovada: `providers/auth/`, preservando transação e lock;
- campo público de provider: `providers/config.rs`, registry, exemplos e docs;
- mudança MCP: `mcp/server.rs` e `reference/mcp-api.md`;
- novo controle humano: `app.rs`/`targets.rs`/`control/`, nunca como tool de agente.
- mudança em integração de agente: `agents/`, `guides/agents.md` e `reference/cli.md`.
- atualizar o SQLite3 Multiple Ciphers ou o `libsqlite3-sys`: `vendor/`, seguindo `vendor/README.md`.
