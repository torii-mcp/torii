# API MCP

Torii usa MCP por `stdio` e anuncia a capability de tools. Cada provider carregado aparece exatamente uma vez, além da tool fixa e somente de leitura `torii_policy`.

## Consulta de política

Antes de escolher uma operação, o agente pode consultar as regras ativas sem executar provider, ler ambiente, cache ou credenciais:

```json
{
  "name": "torii_policy",
  "arguments": { "provider": "aws" }
}
```

Para uma tool target-aware, informe o alias anunciado:

```json
{
  "name": "torii_policy",
  "arguments": { "provider": "kubectl", "target": "mpce_dev" }
}
```

A resposta contém `accept`, `deny`, `minimum_accept_tokens` e `ignored_accept`. Quando existir `targets/<alias>/rules.yaml`, a resposta é o conjunto **efetivo**: `deny` traz os denies compartilhados seguidos dos do target e `accept` traz somente os do target. `unmatched` explica que comandos fora dessas listas continuam em default deny, salvo aprovação humana ou grant temporário ativo. A consulta não mostra credenciais, ambiente, grants ou leases e não modifica estado; ela funciona mesmo quando o alias está inativo.

## Provider simples

Uma tool como `aws` exige apenas o vetor de argumentos e aceita uma descrição opcional:

```json
{
  "type": "object",
  "required": ["args"],
  "properties": {
    "args": { "type": "array", "items": { "type": "string" }, "minItems": 1, "description": "…" },
    "description": { "type": "string", "maxLength": 500 }
  },
  "additionalProperties": false
}
```

Chamada:

```json
{
  "name": "aws",
  "arguments": {
    "args": ["s3", "ls"],
    "description": "projeto billing-api: passo 1 de 3, listar os buckets antes de criar o de relatórios"
  }
}
```

## Ordem dos argumentos

A descrição de `args` no schema e as instruções do servidor pedem ao agente que ordene o argv do mais genérico para o mais específico: comando e subcomando, depois as flags que definem o modo e o risco da chamada (`--dry-run=server`, `-n`, `--region`, `-o`), e por último o alvo da ação (caminho de `-k`/`-f`, arquivo, nome ou ID do recurso), sempre com cada flag junto do seu valor.

O motivo é o matching por prefixo de tokens. Regras, grants e o editor de escopo da janela olham o argv da esquerda para a direita, então um valor específico no meio corta o prefixo:

| argv | o que o humano consegue aprovar de uma vez |
| --- | --- |
| `apply --dry-run=server -k overlays/prd` | `apply --dry-run=server`: todo dry-run de servidor, de qualquer overlay |
| `apply -k overlays/prd --dry-run=server` | só `apply -k overlays/prd …`, chamada por chamada para cada overlay |

O agente só deve mover uma flag quando a CLI a aceita em qualquer posição com o mesmo significado; argumentos posicionais ficam onde a CLI exige. Isto é orientação ao agente, não validação: o Torii não reordena nem recusa um argv fora dessa ordem.

## Descrição da chamada

`description` é o motivo da chamada nas palavras do agente: qual projeto ela atende, o que ele quer descobrir ou mudar e, quando faz parte de um plano, qual passo é ("passo 1 de 10"). O schema e as instruções do servidor pedem que o agente sempre a preencha. Ela aparece no topo da janela de autorização da operação e da janela de lease de target, num quadro rotulado **Motivo informado pelo agente · não verificado**; sem ela, o quadro diz que o agente não informou o motivo.

A descrição é contexto para o humano, nunca evidência: não participa de deny, accept, grant, lease ou regra permanente, e uma chamada resolvida pela política não abre janela só por tê-la. Antes de chegar à janela, quebras de linha, caracteres de controle e marcas de direção bidirecional viram espaço e espaços repetidos são colapsados, para que o texto não disfarce o que está sendo pedido. Texto em branco equivale a ausente; mais de 500 caracteres é erro de parâmetros. A descrição fica no registro cifrado da auditoria e não volta na resposta.

## Provider target-aware

Uma tool como `kubectl` ou `aws_profile` exige também `target`. O enum é construído com todos os aliases carregados no startup, ativos ou inativos:

```json
{
  "type": "object",
  "required": ["target", "args"],
  "properties": {
    "target": { "type": "string", "enum": ["mpce_dev"] },
    "args": { "type": "array", "items": { "type": "string" }, "minItems": 1, "description": "…" },
    "description": { "type": "string", "maxLength": 500 }
  },
  "additionalProperties": false
}
```

Sem targets cadastrados, o schema torna `target` impossível de satisfazer até o humano criar um alias e reiniciar o servidor. Criar um alias não o ativa; o lease é avaliado pelo dispatcher, não pelo schema.

Chamada:

```json
{
  "name": "kubectl",
  "arguments": {
    "target": "mpce_dev",
    "args": ["get", "pods", "-n", "agente-rm"],
    "description": "projeto agente-rm: conferir se os pods subiram depois do deploy"
  }
}
```

Campos extras, `args` ausente ou vazio, target ausente/desconhecido e itens não string são recusados. Tool desconhecida também é erro de parâmetros.

Para um alias conhecido, mas sem lease válido, o dispatcher mostra ao humano o binding solicitado e os aliases ativos. O humano pode substituir os ativos pelo solicitado, adicioná-lo conscientemente ao conjunto ou negar. Em headless, a decisão é negação. O prompt acontece depois de um deny explícito ser descartado e antes de grants Jasper, ambiente, autenticação ou execução. O agente não recebe uma tool para ativar, limpar ou consultar leases.

Em `aws_profile`, o enum contém apenas aliases humanos. O profile AWS, a conta esperada e a região configurados no alias nunca são campos MCP. Se a identidade do profile estiver indisponível ou pertencer a outra conta, a resposta de erro pede intervenção humana sem revelar esses valores.

## Resposta

```json
{
  "provider": "kubectl",
  "target": "mpce_dev",
  "decision": {
    "result": "allow",
    "source": "rules",
    "rule": "get pods"
  },
  "execution": {
    "exit_code": 0,
    "stdout": "...",
    "stderr": "",
    "truncated": false,
    "encoding": "utf-8",
    "lossy": false
  }
}
```

`target` é omitido para providers simples. `execution` é omitido quando a decisão nega a chamada. Falhas operacionais são devolvidas como tool result estruturado com `isError`; um exit code não zero do CLI continua sendo um resultado normal de execução.

`encoding` diz como `stdout` e `stderr` foram lidos: `utf-8` ou, no Windows, a página ANSI do sistema (`cp1252`) quando o programa não escreveu UTF-8; se as duas streams diferem, vale a que precisou da página ANSI. `lossy: true` indica bytes que não couberam em nenhuma das duas e chegaram trocados por `�` (`�`): o texto original se perdeu e não deve ser usado como cópia exata, por exemplo para gerar backup, template ou patch. Ver [Codificação da saída](../concepts/execution-flow.md#codificação-da-saída).

## Lifecycle

Não há tool de shutdown, reauth, edição, ativação ou limpeza de targets. O cliente controla o processo; o humano usa a CLI de controle fora do MCP. Em uma chamada autorizada cuja sessão gerenciada não está disponível, o Torii solicita a autenticação humana automaticamente. A renovação proativa continua sendo `torii reauth <provider-tool> [target]` somente para autenticação gerenciada. Para `aws_profile`, o agente pede que o humano autentique o profile já configurado pelo fluxo nativo AWS e repete o mesmo alias; ele não pode trocar o profile.
