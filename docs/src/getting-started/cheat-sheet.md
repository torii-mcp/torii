# Referência rápida

Uma página para consultar durante a operação. Cada item aponta para o capítulo que explica
o porquê. Exemplos em PowerShell; em shells POSIX troque `$env:VAR = "valor"` por
`export VAR=valor`.

## Modelo mental em cinco linhas

```text
agente → MCP stdio → Torii → lease do target → Jasper → sessão isolada → CLI real
```

1. o humano continua usando `aws`, `kubectl` e `az` direto no terminal;
2. o agente recebe **uma tool por provider instalado**, nunca uma tool por operação;
3. tudo começa negado: sem `accept`, grant ou aprovação humana, não passa;
4. um `deny` explícito vence accept, grant e aprovação humana;
5. alias target-aware nasce inativo: precisa de um **lease** humano temporário.

Detalhes em [Modelo mental](../concepts/mental-model.md) e
[Modelo de segurança](../concepts/security-model.md).

## Instalar

Linux x86_64:

```bash
curl -fsSL https://raw.githubusercontent.com/torii-mcp/torii/main/install.sh | sh
# opções pelo pipe: sh -s -- --add-to-path --dir ~/bin --version v0.2.0
```

Windows x86_64:

```powershell
irm https://raw.githubusercontent.com/torii-mcp/torii/main/install.ps1 | iex
# opções: .\install.ps1 -InstallDir D:\tools\torii -NoPathUpdate -Version v0.2.0
```

Os dois conferem o SHA-256 publicado antes de extrair e instalam sem administrador. No
Windows o destino entra no PATH do usuário; no Linux, só com `--add-to-path`. Reabra o
terminal depois.

## Apontar a raiz e trocar de versão

```powershell
torii --version          # confirma o binário
torii init               # cria a raiz e settings.yaml
torii config dir show    # mostra a raiz efetiva
torii self upgrade       # troca o binário pela última release; --check só informa
```

Todo comando tem help em qualquer posição: `torii help target activate`,
`torii target activate --help` ou `torii target activate help`. Um grupo sozinho
(`torii config`, `torii log`) mostra o próprio help.

**Upgrade, não update:** trocar a versão de algo instalado é sempre `upgrade` — do binário
(`self upgrade`) ou de um pacote (`provider upgrade`). Não existe `update` no Torii, porque
não há índice local para sincronizar.

| Variável | Efeito |
|---|---|
| `TORII_CONFIG_DIR` | substitui a raiz inteira (default `~/.config/torii`) |
| `TORII_NO_GUI=1` | headless: chamada não resolvida é negada, coleta é cancelada |
| `TORII_PROVIDER_CATALOG` | usa outro `index.yaml` (local ou HTTPS) no lugar do catálogo oficial |

## Conectar um cliente MCP

```powershell
torii agent list                       # adapters implementados
torii agent install claude --hook      # com hook: codex | claude | gemini | cursor | antigravity
torii agent install opencode           # sem hook: opencode | copilot | copilot-cli | kiro
torii agent install pi --yes           # pi depende de uma extensão MCP instalada por você
torii agent status claude
torii agent uninstall claude --hook    # remove tudo; sem --hook remove só o MCP
```

Reinicie o cliente depois de instalar ou remover. O `--hook` bloqueia chamadas diretas aos
executáveis dos providers instalados: reduz bypass acidental, não substitui sandbox do
sistema operacional. Configuração manual em [Conectar um cliente MCP](mcp-client.md) e
[Integrar agentes](../guides/agents.md).

## Configurar um provider

```powershell
torii provider search              # consulta o catálogo
torii provider search kubernetes
torii provider install aws         # nome do catálogo
torii provider install ./examples/providers/az   # diretório, .zip, .tar.gz ou URL HTTPS
torii provider setup aws readonly  # aplica política de exemplo read-only (ou: provider apply)
torii provider list                # tool, nome, executável, versão e origem
torii provider upgrade aws         # só arquivos do pacote; nunca rules, .env ou estado
```

Todo pacote instala `rules.yaml` **vazio**: nada atravessa até você escrever a política.
`setup` recusa sobrescrever uma política que já tenha accepts ou denies. Ver
[Operar providers e sessões](../guides/control-plane.md) e
[Pacotes e catálogo](../reference/provider-packages.md).

## Ajustar permissões (política)

```powershell
torii policy show aws              # imprime a política ativa e seu caminho
torii policy edit aws             # abre no $EDITOR, valida antes de aplicar
torii policy edit kubectl dev     # política só daquele alias
torii policy edit kubectl dev --create   # cria a política do alias, vazia
torii policy edit kubectl dev --create --copy-shared   # cria semeada com a compartilhada
```

O arquivo é `providers/<provider>/rules.yaml`; um `targets/<alias>/rules.yaml` soma denies ao
piso compartilhado e substitui os accepts compartilhados naquele alias. `policy edit` edita uma cópia: YAML malformado ou regex
inválido nunca chega ao arquivo vivo, e o rascunho recusado é preservado.

```yaml
version: "1"
deny:
  - "ecs execute-command"          # prefixo de tokens
  - "/(?i)\\bdrop\\s+table\\b/i"   # regex sobre o argv inteiro
accept:
  - "ec2 describe-instances"
  - "s3 ls"
```

| Forma | Como casa |
|---|---|
| `"ec2 describe-instances"` | prefixo de tokens; `ec2 describe` **não** casa parcialmente |
| `"/padrão/flags"` | regex em qualquer posição do argv; flags `i`, `m`, `s`, `x` |
| `forbidden_args` | argumento negado em qualquer posição, antes de qualquer regra |
| `ignore_args` | normaliza o argv **só** para avaliar; nunca altera o comando executado |

`ec2 describe-instances --region sa-east-1` casa com o accept acima. Regex inválido falha
fechado (erro, nunca allow silencioso). `rules.yaml` é relido em cada chamada — não precisa
reiniciar o MCP. Ver [Escrever políticas](../guides/policies.md) e
[Schema de provider](../reference/provider-schema.md).

Para uma aprovação pontual, deixe a chamada cair em *unresolved*: a janela local permite
negar, permitir uma vez ou conceder um grant temporário. O agente nunca edita política.

## Targets e leases (tools target-aware)

```powershell
# Kubernetes: alias → context do kubeconfig, autenticado por outro provider
torii target add kubectl dev --context mdb-k8s-dev-ia --provider aws --expect 111122223333

# AWS por profile humano: alias → profile + conta esperada
torii target add aws_profile producao --profile empresa-producao --account-id 111122223333 --region sa-east-1

torii target list kubectl          # aliases e bindings (só no control plane humano)
torii target show kubectl dev
torii target activate kubectl dev --for 30   # concede o lease; substitui os ativos da tool
torii target status kubectl        # leases vivos e expirações (ou: target check)
torii target clear kubectl         # revoga todos os leases da tool
torii target rename kubectl dev billing_dev  # mantém política e sessão; volta inativo
torii target remove kubectl dev --force
```

| Fato | Consequência |
|---|---|
| criar alias não ativa | o alias aparece no schema MCP, mas a chamada exige lease |
| `--for` aceita 1 a 1.440 min | sem `--for`, usa `default_target_minutes` (15) |
| ativação normal substitui | todos os outros aliases ativos daquela tool são desativados |
| `--add` acumula | o agente pode escolher **qualquer** alias ativo em operação permitida |
| `clear` só revoga leases | não apaga target, rules, grants, `.env`, cache nem mata processos |
| mudou `target.yaml` | o digest do binding invalida o lease imediatamente |

Criar ou remover alias muda o enum do schema e exige reiniciar o MCP; ativar, limpar ou
expirar não. Ver [Configurar Kubernetes](../guides/kubernetes.md) e
[AWS por profile e aliases](../guides/aws-profiles.md).

## Autenticar e reautenticar

```powershell
torii reauth aws                # provider simples, autenticação gerenciada
torii reauth kubectl dev        # delega ao provider de identidade, no escopo do target
aws sso login --profile empresa-producao   # aws_profile: fluxo nativo, fora do Torii
```

| Estratégia | Reauth pelo Torii |
|---|---|
| `environment` | sim: janela coleta os campos e valida antes de substituir a sessão |
| `inherited` sem validator | não há material renovável; a sessão do ambiente é usada como está |
| `inherited` com validator (SSO/profile) | não: autentique pelo fluxo nativo e repita a chamada |
| `aws_profile` | não troca sessão: autentique o profile configurado e repita o mesmo alias |

Uma chamada já autorizada abre a janela de autenticação sozinha quando a sessão gerenciada
não está disponível. Não existe tool MCP de reauth. Ver
[Sessões de autenticação](../concepts/authentication.md).

## O que o agente vê

```json
{ "name": "aws",     "arguments": { "args": ["s3", "ls"] } }
{ "name": "kubectl", "arguments": { "target": "dev", "args": ["get", "pods"] } }
{ "name": "torii_policy", "arguments": { "provider": "kubectl", "target": "dev" } }
```

`torii_policy` é somente leitura: devolve `accept`, `deny`, `minimum_accept_tokens` e
`ignored_accept`, sem tocar credenciais, grants ou leases. O agente **não** recebe tools de
reauth, kill, instalação, edição de política ou ativação de target. Ver
[API MCP](../reference/mcp-api.md).

## Ler a decisão e a auditoria

A resposta traz `decision.result`, `decision.source` e, quando executou, `execution` com
`exit_code`, `stdout`, `stderr`, `truncated`, `encoding` e `lossy`. Toda chamada fica registrada, cifrada, em
`<raiz>/audit.db`:

```powershell
torii log tail --follow               # acompanha ao vivo; Ctrl+C sai
torii log search --denied --since 2h  # filtros: --provider --target --text --until …
torii log show 128 --output           # tudo sobre um registro, com a saída
torii log export --format md --file auditoria.md
torii log prune 30                    # mantém só os últimos 30 dias
```

| Evento | Leitura |
|---|---|
| `allowed-by-rules` / `allowed-by-grant` | passou por accept ou por grant vivo |
| `denied-explicit` | casou um `deny`; nada mais foi consultado |
| `override-once` / `override-timed` | humano aprovou na janela, uma vez ou por tempo |
| `policy-accept-added` / `policy-deny-added` | humano gravou regra permanente pela janela |
| `policy-write-failed` | gesto permanente não chegou ao disco; a chamada seguiu só o gesto |
| `target-access-*` | pedido, substituição, adição, revogação ou perda de lease |
| `identity-mismatch` | conta ativa diferente da esperada; comando não executou |
| `session-*` | estado da sessão do escopo de credencial |

Credenciais, `.env` e clipboard nunca entram. A chave fica no cofre do sistema (DPAPI no
Windows), então uma cópia do disco não lê o log. Ver [Auditoria](../reference/audit.md).

## Aparência das janelas

```powershell
torii config list               # preferências, valor atual e padrão
torii config theme list         # dark (padrão), light ou nord
torii config theme test light   # janela de teste no tema, sem gravar
torii config theme set light
torii config fbc set salvia     # cor da barra dobrada: nome, theme ou '#rrggbb'
torii config fbc reset          # volta para rosa-antigo
```

Ver [Personalizar as janelas](../guides/appearance.md).

## Quando reiniciar o servidor MCP

| Mudança | Reiniciar? |
|---|---|
| editar `rules.yaml` | não; só o humano, pelo `policy edit` ou pelos botões permanentes da janela |
| ativar, limpar ou expirar lease | não |
| conceder grant temporário | não |
| instalar, atualizar ou remover provider | sim |
| criar ou remover target | sim |
| alterar `PATH` ou `TORII_CONFIG_DIR` | sim |
| trocar tema ou cor da barra dobrada (`torii config`) | não; vale a partir da próxima janela |

## Diagnóstico rápido

| Sintoma | Primeira verificação |
|---|---|
| `no providers installed` | `torii config dir show` e `torii provider list`; `init` não instala providers |
| `rules file not found` | o provider não tem `rules.yaml`; não existe fallback permissivo |
| `could not find the executable ... in PATH` | `where <cli>` no mesmo terminal e reinicie o cliente MCP |
| negado sem abrir janela | casou um `deny`, ou `TORII_NO_GUI` está setado |
| alias inativo / negado em headless | `torii target status <tool>` e `target activate` |
| muitos aliases ativos | `target status`, depois `target clear` ou ativar sem `--add` |
| conta divergente em `aws_profile` | autentique o profile e confira `torii target show` |
| `execution.truncated: true` | saída acima de `max_output_bytes` em `settings.yaml` |
| `execution.lossy: true` | CLI escreveu fora de UTF-8 e da página ANSI; veja `.env` do provider |

Casos completos em [Solução de problemas](../operations/troubleshooting.md).

## Não faça

- não peça ao agente para trocar context, profile, conta ou região: isso é control plane humano;
- não deixe vários aliases ativos sem necessidade;
- não escreva política permissiva contando com RBAC/IAM, nem o contrário: as duas camadas somam;
- não versione nem sincronize a raiz de configuração; ela contém sessão e credenciais;
- não aceite operações que devolvem segredos, tokens ou credenciais em política read-only;
- não trate o hook de agente como isolamento real de processo.
