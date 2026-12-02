# Changelog

Todas as mudanças relevantes deste projeto são registradas aqui. O formato segue
[Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e o versionamento é
[semântico](https://semver.org/lang/pt-BR/).

## [Não publicado]

### Adicionado

- Auditoria de verdade: toda chamada de agente vira um registro com provider, target, o argv
  completo, o motivo do agente, o veredicto, **como** foi decidido (regra, grant, aprovação uma
  vez, por tempo ou permanente, deny, negação na janela ou em headless), cada passo com horário,
  exit code e a saída compactada. Comandos humanos que mudam estado (leases, `reauth`, edição de
  política com as regras que mudaram) também entram. Credenciais, `.env` e clipboard nunca entram.
- O log é um banco SQLite3 Multiple Ciphers, cifrado por inteiro com ChaCha20-Poly1305, com uma
  chave guardada no cofre do sistema: Gerenciador de Credenciais (DPAPI) no Windows, Keychain no
  macOS, Secret Service no Linux, ou um arquivo `600` com aviso quando não há cofre. Uma cópia do
  disco não lê nem as datas. Ele entra por uma cópia do `libsqlite3-sys` em `vendor/`, sem
  OpenSSL e sem DLL: medido contra o SQLCipher nos três sistemas, busca 3 a 4 vezes mais rápido
  que cifrar linha a linha e compila em um décimo do tempo do SQLCipher no Windows.
- `torii log tail [-n] [--follow]`, `search` (provider, target, veredicto, janela de tempo,
  texto), `show <id> [--output]`, `export --format json|md` e `prune [dias]`.
- Em `tail` e `search`, o número do registro fica alinhado à direita numa coluna de ao menos
  7 dígitos, e os últimos dígitos que bastam para achá-lo aparecem em negrito (só num terminal,
  nunca com `NO_COLOR` ou saída redirecionada). `torii log show` aceita esses dígitos finais:
  `show 312` acha o registro que termina em 312, e lista os candidatos quando há mais de um.
- Toda listagem do CLI tem cabeçalho: `log tail`/`search`, `target list`/`status`, `provider
  list`/`search`, `agent list`/`status`, `config list` e as listas de cada preferência. Os nomes
  das colunas vêm em caixa alta, em negrito num terminal, e as colunas são alinhadas por espaços
  em vez de separadas por tab. `target status` mostra a expiração em data e hora local, não em
  epoch.
- Preferências `torii config log-retention` (90 dias), `log-tail` (20 registros) e `log-output`
  (`full`); todo servidor aplica a retenção quando inicia.

- Provider `helm` com o modo de targeting `helm_kube_context`: o mesmo binding do
  `kubectl_context` (um context do kubeconfig autenticado por um provider de identidade), mas
  injetando `--kube-context` e bloqueando as flags de identidade do Helm (`--kubeconfig`,
  `--kube-apiserver`, `--kube-token`, `--kube-as-user` e afins). `target add` confere o context
  com `kubectl config get-contexts`, porque o Helm não lista contexts sem contatar o cluster. O
  pacote proíbe `--post-renderer`, que executa um binário local escolhido pelo argv, e o setup
  `readonly` aceita só `list`, `history` e `get metadata`: values de release costumam carregar
  segredos.
- A janela de autenticação identifica o target: o título traz `provider/target` e uma faixa
  destacada acima do formulário repete para qual target aquelas credenciais vão servir. Vários
  targets podem compartilhar o mesmo provider de identidade, e duas janelas abertas ao mesmo
  tempo eram indistinguíveis — só o nome do provider aparecia.
- As três janelas de prompt desenham a própria barra de título, com um botão que dobra a janela
  até a altura da barra, preservando largura e posição. Dobrada, a barra carrega a ação primária
  da janela: segurar para permitir, substituir ou adicionar o target, ou `Colar` /
  `Colar e validar` as credenciais. Qualquer uma delas desdobra a janela. Os gestos de segurar
  por 1 segundo — permitir a operação e adicionar um target ao conjunto ativo — continuam
  valendo na barra: uma janela estacionada não vira aprovação de um clique. Cada botão traz na
  barra exatamente o rótulo que tem na janela aberta, e dobrada a barra não mostra dicas de
  hover: com uma janela de uma barra de altura, o balão voltaria por cima do próprio botão e
  engoliria o clique. O título começa pelo escopo (`aws/prd · Torii — …`), que é o que precisa
  sobreviver ao truncamento.
- As ações rápidas da barra dobrada só aparecem depois que o botão do mouse que dobrou a janela
  é solto, e todos os botões da barra têm id estável. O egui atribui a pressão ao widget que
  ocupa a posição na hierarquia, então sem isso o clique que dobra a janela poderia ser herdado
  pela ação que aparece no lugar do botão.
- `torii config`, o lugar das preferências do humano. Toda ação é um verbo: cada preferência
  responde `list`, `set <valor>`, `reset` e `test [<valor>]`, e `torii config list` mostra todas
  com o valor atual e o padrão. Cada janela lê as preferências quando abre, então trocar não exige
  reiniciar o servidor MCP.
- Temas para as janelas: `torii config theme set dark|light|nord`. `dark` continua sendo o
  padrão. O tema escolhido vale mesmo que o sistema operacional esteja no modo oposto. Antes, num
  sistema em modo claro, os widgets do egui ficavam claros enquanto os destaques do Torii
  continuavam calibrados para fundo escuro.
- A barra dobrada ganha cor própria, para a janela estacionada ser encontrada sobre qualquer
  página: `torii config folded-bar-color set <cor>` (atalho `fbc`). Aceita um nome de uma lista
  de tons suaves, `theme` para manter a barra do tema ou qualquer `#rrggbb`. O padrão é
  `rosa-antigo`, e `grafite` traz de volta a barra escura de antes. Texto, botões e borda da barra
  são derivados da cor, para continuar legíveis com qualquer valor.
- `torii config theme test [<tema>]` e `torii config fbc test [<cor>]` abrem uma janela de
  autorização de exemplo, para ver um tema ou uma cor antes ou depois de escolher. O pedido é uma
  pizza de abacaxi para a sala de reunião, o motivo do agente diz que é teste de tema e nada roda
  nem é gravado, qualquer que seja a resposta.
- Todo comando aceita `help`, `--help` e `-h` antes ou depois das palavras: `torii help config
  theme`, `torii config help theme`, `torii config theme help` e `torii config theme --help`
  mostram o mesmo texto, e `--help` vale também depois de valores. Um grupo sozinho
  (`torii config`, `torii config theme`, `torii target`) mostra o próprio help. Um teste percorre
  todos os comandos e exige help para cada um, em todas as formas.

- `check` como apelido de `status` (`torii target check`, `torii agent check`) e `apply` como
  apelido de `setup` (`torii provider apply`), para quem prefere o verbo. Os nomes antigos
  continuam valendo.
- `torii desktop install` (Linux): lista de marcar dos desktops encontrados, GNOME e KDE Plasma,
  com os já configurados marcados; marcado instala ou atualiza, desmarcado remove. Instala uma
  extensão do GNOME Shell ou um script do KWin que deixa as janelas do Torii por cima, abre
  centralizadas e mantém o centro ao crescer, como no Windows: no Wayland nenhuma janela consegue
  isso sozinha. `--detected` configura sem perguntar, `torii desktop status` mostra o estado, e o
  `install.sh` chama o comando quando acha GNOME ou KDE. As janelas mantêm os ajudantes já
  instalados em dia com o binário.
- A janela de credenciais ganhou o botão **Colar atribuições do clipboard e validar** também
  aberta, igual à barra dobrada. **Validar e usar** virou **Validar**, e **Cancelar** foi para a
  esquerda.

- `torii autocomplete install`: completação com Tab no bash, zsh, fish e PowerShell, escolhida
  numa lista de marcar dos shells encontrados (desmarcar remove). Completa comandos, flags e
  valores da configuração: providers, aliases de target, temas, cores e agentes. O script de
  cada shell só devolve a linha ao `torii __complete`, então nunca fica desatualizado. Os
  instaladores chamam o comando no fim; `torii autocomplete status` mostra o estado.

### Alterado

- O CLI ganhou cor, na paleta das telas interativas: as colunas de estado das tabelas (veredicto,
  `active`, `installed`, `found`…) e o veredicto do `torii log tail`/`search`, e as mensagens dos
  comandos levam ◆ feito, ● aviso ou ▲ atenção. Só num terminal: em pipe, arquivo, `NO_COLOR`
  ou `TERM=dumb` o texto é o mesmo de antes.
- `torii config-dir` virou `torii config dir show`.
- O `torii.log` em texto deixou de ser escrito; o histórico passa a ficar em `audit.db`.
- Uma chamada negada por falta de janela (`TORII_NO_GUI`) continua respondendo `human-deny` ao
  agente, mas o registro diz que ninguém foi perguntado.
- Uma sessão recusada diz por quê. A janela de autenticação mostra a última linha do stderr do
  validador (por exemplo, `ExpiredToken` ou falha de certificado de um antivírus que intercepta
  TLS) em vez de "Sessão recusada", e o `identity-check-failed` devolve o motivo e nomeia o target,
  não o provider de identidade. Os dois motivos ficam no detalhe dos eventos
  `session-candidate-invalid` e `identity-check-failed`. A janela também passou a validar sem as
  variáveis de `removed_env`, igual ao servidor.
- Uma linha de comando que o CLI não reconhece mostra o uso do comando mais próximo, em vez do
  help geral sob o prefixo `invalid MCP tool arguments`. `torii target activate kubectl` sem o
  nome mostra a sintaxe de `target activate`.
- Os textos de help saíram do `app.rs` para `src/help.rs`.
- A versão do Rust passa a ser fixada em `rust-toolchain.toml` (1.99.0), igual no CI e nas
  máquinas: antes, o CI usava o stable do dia e um lint novo quebrava o build sem aparecer
  localmente. O `AGENTS.md` pede que cada sessão de trabalho avalie atualizá-la.

### Corrigido

- GNOME: uma janela nova do Torii pegava o foco e cancelava o "segure para permitir" de outra
  janela, ou soltava uma tecla segurada no terminal. A extensão agora a abre como janela utilitária,
  que o mutter não foca, e a devolve a normal assim que aparece, mantendo-a no Alt+Tab.
- A auditoria podia **esconder registros** quando vários servidores MCP abriam o log ao mesmo
  tempo: um banco ocupado, ou ainda sendo criado por outro servidor, era tomado por "chave
  errada", movido para `audit-*.unreadable.db` e trocado por um log novo e vazio. Agora a
  abertura espera o banco ocupado e roda um servidor por vez; só um arquivo que de fato não abre
  com a chave da máquina é posto de lado. Um `.unreadable.db` deixado por esse defeito ainda
  abre com a chave da máquina.
- Linux: as janelas não mudavam de tamanho. O winit trava o mínimo e o máximo no tamanho inicial
  de uma janela não redimensionável, o Wayland não informa a posição de que a medida dependia, e
  o GNOME desfazia o pedido com um `configure` próprio. Agora os limites acompanham o tamanho, a
  medida vem da área do egui e o pedido se repete até a janela confirmar.
- Linux: a janela aparecia como "Desconhecido" no Alt+Tab. Ela anuncia o `app_id` `torii` e
  grava `~/.local/share/applications/torii.desktop` com nome e ícone.
- No X11, o "sempre por cima" se perdia porque era pedido antes de a janela aparecer; agora é
  repetido quando ela está na tela.
- A janela de autorização tinha teto fixo de 700 pontos e escondia a fileira da duração quando os
  argumentos ocupavam várias linhas; o teto agora acompanha a altura do monitor.

## [0.4.0] — 2026-09-04

### Adicionado

- `--copy-shared` em `torii policy edit <tool> <target> --create`: começa a política do alias com
  uma cópia da compartilhada em vez do template vazio. As duas formas servem casos opostos e
  ambas continuam disponíveis — vazia para um alias que precisa ser mais restrito que a raiz e
  listar explicitamente o que passa, semeada para um alias que precisa ser mais frouxo e só
  acrescentar. O arquivo gerado carrega no cabeçalho o aviso de que a cópia é um retrato: dali em
  diante um accept novo na compartilhada não chega mais naquele alias;
- **modo de target `credentials`.** Um terceiro `targeting.mode` em que o alias é o balde de
  credencial e nada é injetado no argv: serve a CLIs cuja credencial vem do ambiente, como o
  `aws` com `auth.strategy: environment`, em que cada alias coleta as próprias chaves pela
  janela e ganha lease, camada de política, grants isolados e verificação de identidade pelo
  probe do provider. O alias pode autenticar pela própria tool target-aware, arranjo antes
  permitido só no `aws_profile`. `context`, `identity.profile` e `region` são recusados, porque
  seriam no-ops silenciosos. Como o modo não injeta binding, ele também não traz baseline de
  flags bloqueadas: `targeting.locked_options` precisa travar toda opção que redirecione a
  origem da credencial (`--profile` e `--endpoint-url`, no AWS CLI), ou o agente sai do alias
  pelo argv. `torii target add <tool> <name> [--provider <tool>] [--scope <scope>] [--expect
  <identidade>]` cria o alias;
- **decisão permanente na janela de autorização.** No editor de escopo de uma chamada não
  resolvida, a caixa dos argumentos fixos ganha dois botões de manter pressionado por cinco
  segundos: um grava o prefixo escolhido no `accept` da política e executa a chamada, o outro
  grava no `deny` e a nega. A ordem é o ponto — primeiro o ajuste fino da fronteira, depois a
  permanência — e os cinco segundos existem para dar tempo de pensar antes de mexer na política.
  A regra vem do argv normalizado daquele prefixo, cada fronteira é simulada sobre a política
  resultante antes de a janela abrir (um botão que não funcionaria nasce desabilitado com o
  motivo), a escrita é feita pelo servidor com releitura do disco, preservação de comentários e
  substituição atômica, e cada gravação entra na auditoria como `policy-accept-added` ou
  `policy-deny-added`. As novas origens de decisão são `human-permanent-allow` e
  `human-permanent-deny`;

### Alterado

- **A política de um target deixa de substituir a compartilhada por inteiro.** Os dois vetores
  passam a compor de formas diferentes, porque não significam a mesma coisa: `deny` acumula — os
  denies do `rules.yaml` compartilhado valem em todos os targets e não podem ser removidos pela
  política de um alias — e `accept` continua sendo substituído, porque um target existe para ter
  outra superfície de permissão. Antes, criar `targets/<alias>/rules.yaml` apagava o piso de deny
  do provider naquele alias: o alias mais sensível era justamente o que ganhava o direito de sair
  da política da raiz. **Quebra de compatibilidade:** uma política de target que hoje depende de
  omitir um deny compartilhado para liberar algo passa a ser negada; para um veto que valha só em
  alguns aliases, a regra desce para o `deny` de cada um deles;
- `torii policy show <tool> <target>` imprime as duas camadas e o conjunto efetivo, em vez de um
  arquivo só, e `torii_policy` devolve ao agente o efetivo — `deny` com o piso compartilhado
  seguido do target, `accept` somente do target.

## [0.3.0] — 2026-08-18

### Adicionado

- adapters de agente para Antigravity, opencode, GitHub Copilot no VS Code, GitHub Copilot CLI
  e pi, cada um escrito no formato nativo do cliente (`mcp` com comando em vetor no opencode,
  `servers` no Copilot do VS Code, `mcpServers` com `tools` na CLI do Copilot);
- guard do Antigravity pelo evento `PreToolUse` com matcher em `run_command`, lendo a linha em
  `toolCall.args.CommandLine` e negando com `{"decision":"deny"}`; o Torii mantém um grupo de
  hooks próprio em `~/.gemini/config/hooks.json` e o remove inteiro na desinstalação;
- `--yes` em `agent install` para confirmar o adapter do pi, cujo suporte a MCP depende de uma
  extensão instalada pelo humano; sem terminal interativo a instalação é recusada;
- `torii policy show` e `torii policy edit` no control plane humano: a edição abre uma cópia
  no `$VISUAL`/`$EDITOR`, parseia e compila cada regra antes de substituir o arquivo vivo de
  forma atômica, preserva o rascunho recusado e avisa sobre accepts abaixo de
  `minimum_accept_tokens`; `--create` inicia a política de um target;
- `install.sh` e `install.ps1`: instaladores por `curl | sh` e `irm | iex` que resolvem a última
  release, conferem o SHA-256 publicado antes de extrair, instalam num diretório do usuário sem
  exigir administrador e tratam o PATH — no Linux só com `--add-to-path`, no Windows por padrão;
- `torii self upgrade [--check]`: baixa a release da plataforma, confere o checksum e substitui o
  binário em execução, preservando configuração, políticas, targets, grants e credenciais;
- guias de provider para Azure (`az`) e Snowflake (`snow`).

### Alterado

- **`provider update` passa a ser `provider upgrade`.** O Torii não mantém índice local para
  sincronizar, então trocar a versão instalada chama-se upgrade em todo o produto, e `update`
  deixa de existir. Quem digitar o nome antigo recebe uma mensagem apontando o novo;
- `agent install --hook` é recusado antes de qualquer escrita em clientes sem hook de
  pré-execução, e `agent status` informa `hook not supported` para eles;
- `agent install opencode` recusa editar uma configuração em `opencode.jsonc` em vez de
  reescrever o arquivo e descartar comentários.

### Corrigido

- larguras de traço da janela anotadas como `f32`: o literal ambíguo caía para `f64` e o Rust
  estável atual avisa sobre essa inferência, quebrando a verificação com `-D warnings`;
- checksum do pacote Windows escrito com LF, para `sha256sum -c` funcionar no destino.

## [0.2.0] — 2026-08-17

### Adicionado

- integrações de agente gerenciadas: `torii agent install|status|uninstall` para Codex,
  Claude Code, Gemini CLI e Cursor, com hook opcional que bloqueia chamadas diretas aos
  executáveis dos providers instalados;
- grants temporários com escopo, aprovados na janela humana e isolados por provider/target;
- targets escopados por provider de identidade: `target add --provider`, `--scope` e
  `--expect`, com balde de credencial por alias;
- modo `aws_profile`: aliases humanos que fixam profile, conta esperada e região, com
  conferência STS da conta antes da execução;
- leases humanos temporários por alias target-aware (`target activate`, `target status`,
  `target clear`), verificados depois do deny explícito e antes de grants, ambiente ou
  autenticação;
- autorização por pressionar-e-segurar na janela, com presets de duração alinhados ao
  grant vivo mais antigo;
- regras de política por regex (`/…/flags`) avaliadas sobre o argv inteiro, `forbidden_args`
  e normalização de argv (`ignore_args`) restrita à avaliação da política;
- pacotes de exemplo para Azure CLI (`az`) e Snowflake CLI (`snow`);
- capítulo de referência rápida na documentação oficial;
- workflows de CI (`fmt`, `check`, `test`, `clippy`, build do livro) e publicação da
  documentação no GitHub Pages.

### Alterado

- `policy.grant_rule` passa a ser aceito apenas por compatibilidade e não influencia
  grants novos;
- projeto relicenciado sob AGPL-3.0-only.

### Corrigido

- `torii --version` e `torii -V` imprimem a versão do binário.

### Removido

- `awsgate-para-torii.md`, especificação interna da transformação do AWS Gate; o contrato
  vigente vive em `docs/`.

## [0.1.0] — 2026-07-14

### Adicionado

- servidor MCP local por stdio, com uma tool dinâmica por provider instalado;
- Jasper com default deny, prioridade do deny explícito e matching por prefixo de tokens;
- registry declarativo de providers, pacotes locais/archive/URL e catálogo canônico
  pesquisável, com verificação SHA-256;
- targets Kubernetes que resolvem aliases para contexts sem override pelo agente;
- autenticação `environment` e `inherited`, janela local de aprovação e coleta,
  validação antes da substituição atômica da sessão;
- execução sem shell, captura de stdout/stderr/exit code com limite explícito;
- auditoria local sanitizada;
- migração não destrutiva de `~/.config/.awsgate` para o provider AWS;
- documentação oficial em mdBook.

[0.3.0]: https://github.com/torii-mcp/torii/releases/tag/v0.3.0
[0.2.0]: https://github.com/torii-mcp/torii/releases/tag/v0.2.0
[0.1.0]: https://github.com/torii-mcp/torii/releases/tag/v0.1.0
