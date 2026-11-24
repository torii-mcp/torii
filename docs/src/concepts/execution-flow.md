# Fluxo de uma chamada

Considere a chamada à tool `aws`:

```json
{
  "args": ["ec2", "describe-instances", "--region", "sa-east-1"],
  "description": "projeto rede-core: passo 2 de 5, listar as instâncias da VPC antes de ajustar o security group"
}
```

## 1. Dispatch MCP

O servidor confirma que a tool existe, rejeita campos extras e exige pelo menos um item em `args`. A `description` opcional é reduzida a uma linha sem caracteres de controle e segue apenas até as janelas humanas; ela nunca entra na decisão ou na execução, e fica no registro cifrado da chamada.

Em provider target-aware, exige um alias conhecido, recusa flags bloqueadas e resolve o binding, paths e lock daquele target antes de qualquer leitura de ambiente. `kubectl_context` e `helm_kube_context` resolvem um context; `aws_profile` resolve profile, conta esperada e região opcional sem expor esses valores ao MCP. O alias pode aparecer no schema e ainda estar inativo: configuração e lease são estados diferentes.

## 2. Jasper

O provider é localizado e `rules.yaml` é carregado. Jasper verifica todos os denies antes dos accepts. O resultado é:

- `DeniedExplicit`: encerra sem credenciais ou processo;
- `Allowed`: registra a regra compatível;
- `Unresolved`: procura grant ativo e, se necessário, pede decisão humana.

Em uma tool target-aware, o `DeniedExplicit` retorna antes de qualquer tela de lease. Para os demais caminhos, o dispatcher lê o lease do provider e confere expiração e digest do binding antes de procurar grant ou abrir a aprovação da operação. Se o alias estiver inativo, a janela privada mostra o binding humano solicitado e reúne os aliases já ativos em uma única seção compacta. A duração fica no mesmo card do target solicitado, aceita 1 a 1.440 minutos e começa em `default_target_minutes`. O humano escolhe **Substituir** todos os ativos, **Adicionar** ao conjunto ou **Negar**. Quando **Adicionar** criar múltiplos ativos, um alerta em largura completa aparece imediatamente acima das ações e a confirmação só conclui depois de manter o botão pressionado por 1 segundo, com o progresso visível no próprio botão.

Um lease de target não é grant Jasper: ele libera apenas a passagem para a política e para a autenticação daquele alias. Se mais de um alias ficar ativo, o agente pode escolher qualquer um deles nas operações que a política permitir.

As duas janelas abrem com o motivo que o agente informou em `description`, num quadro marcado como não verificado, para que o humano saiba qual projeto e qual passo do plano estão pedindo a autorização. A janela de uma decisão `Unresolved` mostra os argumentos como tokens e cresce por estados: compacta para uma execução, intermediária para grant `exact` e expandida para edição de prefixo. A largura não muda; o redimensionamento preserva o centro atual da janela. Argumentos longos aparecem com começo, fim e tamanho, e seu conteúdo original pode ser revisado em páginas sem alterar o vetor usado no matcher ou na execução.

Ao escolher uma permissão temporária, o Torii sugere uma fronteira antes do primeiro argumento iniciado por `-`, desde que existam pelo menos dois tokens anteriores. A sugestão é apenas estrutural, vem acompanhada do motivo e pode ser restaurada depois de uma edição; se a fronteira for precoce ou não existir, a invocação exata permanece selecionada. O operador ainda escolhe livremente `exact` ou qualquer prefixo válido.

A duração continua editável no campo em minutos, mas ao lado dele há botões de valores padrão — 5, 10, 15, 20 e 30 minutos — para acertar o valor sem arrastar. Quando já existe grant temporário válido no escopo, um primeiro botão oferece o tempo restante do mais antigo deles, no formato `m:ss`: escolhê-lo faz o novo grant terminar junto com aquele acesso, em vez de sobreviver a ele. Essa é a única duração que pode ter segundos quebrados, e a barra inferior a mostra por extenso.

No editor, os tokens fixos e variáveis ficam em grupos rotulados e um marcador explícito lembra que qualquer prefixo aceita também argumentos futuros. Um resumo destacado acompanha o estado logo acima das ações. **Negar** mostra brevemente o resultado em coral; **Permitir** mostra em verde a autorização única ou sua duração antes de prosseguir. O botão de permissão permanece desabilitado até o operador confirmar que revisou invocação, target e escopo. A janela acompanha a altura do corpo: quando as pílulas de argumento ocupam várias linhas, ela cresce até o limite máximo e, a partir dele, o corpo rola — os controles de escopo e duração nunca ficam sob as ações.

As três janelas — autorização de operação, autorização de target e autenticação — desenham a própria barra de título: arrastar move a janela, o `✕` equivale a negar e o botão de dobrar encolhe a janela até a altura da barra, preservando largura e posição. Dobrada, a barra carrega as ações primárias da janela: o mesmo botão de segurar por 1 segundo para permitir, os botões de substituir e adicionar o target, ou colar e validar as credenciais. Os gestos de segurar não são afrouxados ali — adicionar continua exigindo 1 segundo quando deixaria vários targets ativos: uma janela estacionada não vira aprovação de um clique. Qualquer ação rápida desdobra a janela, e as ações rápidas só aceitam clique depois que o botão do mouse que dobrou a janela é solto. Dobrada, a barra troca para a cor configurada em `torii config fbc` (padrão `rosa-antigo`), para ser encontrada sobre qualquer página; ver [Personalizar as janelas](../guides/appearance.md).

Esse feedback visual não muda a ordem de segurança: deny explícito nunca abre a janela, e autenticação só começa depois que uma decisão não explícita foi permitida.

## 3. Ambiente e sessão

Depois da decisão da operação, o Torii relê o lease. Se ele foi removido por um humano, a chamada para ali; se apenas venceu enquanto a janela da operação estava aberta, o pedido de lease reabre e a chamada só segue se o humano renovar. Somente com o lease válido lê o `.env` compartilhado e, quando houver, o `.env` do target. Em seguida, o lifecycle garante uma sessão válida no escopo. Para `aws_profile`, o Torii aplica o profile fixado, remove overrides AWS herdados e consulta STS; conta divergente encerra antes do comando pedido.

## 4. Runner

O processo é construído conceitualmente assim:

```rust,ignore
Command::new(provider.command)
    .args(provider.args_prefix)
    .args(target.args_prefix)
    .args(request.args)
    .envs(persistent_env)
    .envs(auth_env);
```

Antes do launch, o lease é conferido uma última vez, com a mesma regra: vencido por tempo pede renovação, removido nega. Stdin do filho é nulo. Stdout e stderr são capturados. Um processo encerrado sem exit code recebe o fallback `143`. Um `target clear` posterior não mata esse processo, mas impede launches que ainda não passaram por essa conferência.

## 5. Resultado

Torii devolve provider, target quando aplicável, decisão e, quando houve execução, exit code, stdout, stderr, indicador de truncamento e a codificação em que a saída foi lida. Exit code diferente de zero pertence ao provider e continua visível no resultado.

### Codificação da saída

A saída de todo provider passa pelo mesmo leitor no runtime; nenhum pacote declara encoding e nenhum provider tem código próprio para isso. Cada stream (stdout e stderr) é lida assim:

1. bytes que formam UTF-8 válido são lidos como UTF-8 (`encoding: "utf-8"`);
2. senão, no Windows, são lidos na página de código ANSI do sistema, por exemplo `encoding: "cp1252"`, que é o que um programa escreve num pipe quando não escolhe outra coisa, Python incluído;
3. só bytes que não cabem em nenhuma das duas viram `�`, e o resultado traz `lossy: true`.

Para que o caso 1 seja o comum, o filho recebe `PYTHONUTF8=1` e `PYTHONIOENCODING=utf-8`: a AWS CLI e a Azure CLI passam a escrever UTF-8, que guarda qualquer caractere. É um pedido, não uma garantia. A Snowflake CLI, por exemplo, é lançada pelo pyapp com o Python em modo isolado (`-I`), que ignora essas variáveis; a saída dela chega em cp1252 e é lida pelo caso 2, sem perda para texto em português. Um caractere que a página ANSI não representa já sai perdido do próprio programa (normalmente como `?`), antes de chegar ao Torii.

## Registro

O registro de auditoria da chamada é aberto antes do dispatch, para que até uma chamada recusada por um target desconhecido ou uma flag travada deixe rastro. Cada etapa acima acrescenta um evento: o deny ou accept que casou, o grant, a janela e a resposta, o lease, a sessão e a identidade, o processo. No fim, o registro recebe o veredicto, como ele foi decidido, o exit code e a saída que voltou ao agente. Uma falha da auditoria nunca muda a decisão nem interrompe a chamada. Ver [Auditoria](../reference/audit.md).

## Concorrência

Chamadas que herdam providers diferentes podem validar sessões independentemente. Chamadas concorrentes que usam o mesmo provider de lifecycle compartilham o lock desse provider. O estado de lease usa também um arquivo de lock exclusivo do sistema operacional e revisão persistida, pois `target activate`, `target clear` e servidores MCP podem coexistir; o handle é liberado automaticamente no término do processo, sem TTL ou limpeza por timeout de lock stale.

Aliases `aws_profile` compartilham lock somente consigo mesmos, pois cada target possui seu próprio escopo de autenticação.
