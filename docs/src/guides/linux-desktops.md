# Desktops Linux

No Windows a janela de autorização do Torii abre centralizada, fica por cima das outras e continua centralizada quando cresce. No Linux com Wayland nenhuma janela consegue fazer isso sozinha: o protocolo não tem pedido para o app se posicionar nem para ficar por cima. Quem decide é o gerenciador de janelas.

Por isso o Torii instala um ajudante pequeno **dentro** do gerenciador de janelas, que aplica essas regras só às janelas do Torii (as de `app_id` `torii`):

- abre **sem pegar o foco do teclado** (só no GNOME, por enquanto): quem estava segurando o botão de outra janela do Torii, ou uma tecla no terminal, continua sem interrupção;
- fica por cima das outras;
- abre centralizada na área útil do monitor;
- quando o próprio layout a faz crescer ou encolher (por exemplo, ao escolher **Temporariamente**), mantém o centro vertical, sem sair da área útil;
- dobrar para a barra de título, e desdobrar, mantém a borda de cima.

| Desktop | Ajudante | Quando passa a valer |
|---|---|---|
| GNOME (45 ou mais novo) | extensão do GNOME Shell `torii@torii-mcp.github.io`, em `~/.local/share/gnome-shell/extensions/` | no próximo login: o GNOME Shell em Wayland não carrega uma extensão instalada depois que ele subiu |
| KDE Plasma 6 | script do KWin `torii`, em `~/.local/share/kwin/scripts/` | na hora: o Torii liga o script em `kwinrc` e pede ao KWin que recarregue |

Sem o ajudante, as janelas funcionam do mesmo jeito; só ficam onde o desktop as puser.

O script do KWin ainda não impede a janela nova de pegar o foco; no KDE Plasma, uma janela que abre no meio de um "segure para permitir" em outra cancela esse gesto, como acontece sem ajudante.

## Instalar, trocar e remover

```bash
torii desktop install
```

Mostra uma lista de marcar com os desktops encontrados na máquina, instalados, em uso ou não: espaço marca e desmarca, enter aplica, Esc sai sem mudar nada. Os que já estão configurados vêm marcados. Ao aplicar, cada desktop marcado é instalado ou atualizado, e cada um desmarcado que estava configurado é removido (o ajudante é desligado e os arquivos apagados).

Serve tanto para instalar quanto para ajustar depois: quem instalou no GNOME e passou a usar o KDE roda de novo e marca o KDE.

```bash
torii desktop install --detected
```

Não pergunta nada: configura todos os desktops encontrados e não remove nenhum. É o que o `install.sh` usa quando não há terminal.

```bash
torii desktop status
```

```text
DESKTOP     ON THIS MACHINE  HELPER     ENABLED
GNOME       found            installed  yes
KDE Plasma  found            installed  yes
```

O Torii mantém o ajudante em dia sozinho: cada janela, ao abrir, regrava os arquivos dos ajudantes **já instalados** quando o binário mudou (por exemplo, depois de `torii self upgrade`). Ele nunca instala um ajudante que você não escolheu. No GNOME, a versão nova do ajudante vale a partir do próximo login.

## Nome e ícone no Alt+Tab

Não precisam de comando. Ao abrir, a janela grava `~/.local/share/applications/torii.desktop` (escondido dos menus) e o ícone em `~/.local/share/torii/`; o GNOME e o KDE tiram dali o nome e o ícone que mostram no alternador de janelas.

## Outros desktops

O Torii configura sozinho só o GNOME e o KDE Plasma. Em outro compositor Wayland, use as regras de janela dele para as janelas de `app_id` `torii`. No Niri, por exemplo, uma janela flutuante já fica acima das lado a lado:

```kdl
window-rule {
    match app-id="^torii$"
    open-floating true
}
```
