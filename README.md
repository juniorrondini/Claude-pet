# ClaudePet

O caranguejinho do Claude andando em cima da barra de tarefas do **Windows** ou **Linux** (X11/XWayland). De vez em quando ele mostra
**"Clique em mim para uma dica!"**. Clicando nele, abre um chat onde você pergunta algo sobre a tela.

As respostas vêm da **sua conta Claude (assinatura)** através do Claude Code CLI (`claude -p`), que já está
logado na máquina. Não usa API key: o app remove `ANTHROPIC_API_KEY` e `ANTHROPIC_AUTH_TOKEN` do processo
filho. O uso conta no limite normal da sua assinatura.

> Uso pessoal. O personagem é fan art do mascote do Claude Code.

## Interações
| Ação | O que acontece |
|---|---|
| Clique no pet ou no balão | Abre o chat (já com o print da tela, que você pode desmarcar) |
| Arrastar | Ele fica pendurado, com as perninhas balançando, e cai de volta na barra quando você solta |
| Trabalhando (esperando a resposta do Claude, **no chat ou num terminal**) | Ele põe um **capacete de obra** (por cima do chapéu escolhido, se houver) e anda de um lado para o outro carregando uma **planta baixa**, parando de vez em quando para analisá-la |
| Parado, sem fazer nada | De vez em quando ele **abre uma cadeira de praia** listrada e senta nela por 12–30 s; levanta e fecha a cadeira sozinho. Pegar, chacoalhar, abrir o chat ou mandar uma pergunta também o fazem levantar |
| Chapéus com poderes | **Boné de hélice**: a hélice gira e ele desce planando devagar, pousando sem quicar. **Auréola**: ela flutua e ele cai de leve |
| Arremessar (arrastar e soltar em movimento) | Ele sai voando com a velocidade do seu gesto e **quica** nas laterais (os cantos da tela), no teto e no chão, até parar |
| Chacoalhar (arrastar de um lado para o outro rápido) | Fica **zonzo**: olhos em espiral e estrelinhas girando |
| Botão direito | Menu: Abrir chat · Personalizar · Dormir/Acordar · Fechar ClaudePet |
| Personalizar (menu, bandeja ou botão 🎨 do chat) | Escolhe o **nome** do mascote e um entre **21 chapéus** (cartola, boné, festa, coroa, Natal, bruxo, chef, caubói, pirata, viking, boina, palha, sombrero, policial, marinheiro, gorro de lã, auréola, chifrinhos, orelhas de gato, coroa de flores, boné de hélice), com prévia e miniatura de cada chapéu. O nome aparece no chat e na personalidade do Claude |
| Clique enquanto dorme | Ele acorda |
| Ícone na bandeja (Windows) | Abrir chat · Pausar · Abrir config · Recarregar config · Sair |

No Linux não há ícone na bandeja: o menu do botão direito no pet já traz as mesmas ações (e Pausar/Retomar, Abrir e Recarregar config).

### Chapéus
![Os 21 chapéus disponíveis](docs/img/chapeus.png)

O **boné de hélice** gira e faz ele planar na queda; a **auréola** flutua.

### Trabalhando
Enquanto o Claude responde (no chat ou num terminal) ele põe o capacete e vai e volta com uma planta baixa. Em chapéus duros o capacete fica inclinado, equilibrado numa quina:

![Capacete de obra por cima de vários chapéus](docs/img/trabalhando.png)

### Segredos
[![Tem segredos escondidos por aí](docs/img/segredo.png)](docs/.segredos/README.md)

Dica: nem todo nome é só um nome. Tente batizar o pet com o de uma IA famosa e veja o que acontece.

A janela do pet é uma janela nativa com transparência por pixel: só o mascote aparece, sem nenhum
retângulo, e o mouse atravessa tudo em volta dele. O pet e o chat não aparecem nos prints.

## Baixar e usar (sem compilar)
1. Baixe o `ClaudePet.exe` em [Releases](../../releases/latest).
2. Tenha o [Claude Code](https://claude.com/claude-code) instalado e logado com sua conta Claude.
3. Abra o `ClaudePet.exe`. O caranguejinho aparece em cima da barra de tarefas; para sair, use o
   botão direito nele → **Fechar ClaudePet**.

As sprites já vêm embutidas no `.exe`. Para trocar, coloque `assets/pet.png` e `assets/pet.json` ao lado dele.

## Requisitos (para compilar)
- Rust 1.100+ (`rustup default stable`; no Windows o projeto foi feito com o host `stable-x86_64-pc-windows-gnullvm`)
- Claude Code instalado e logado com a conta claude.ai (`claude auth status` deve mostrar `"authMethod": "claude.ai"`)
- **Windows**: 10 2004+ / 11
- **Linux**: sessão X11 ou Wayland com XWayland (`DISPLAY` definido) e um compositor (GNOME, KDE, etc.). Não precisa de pacotes `-dev`.

### Linux: detalhes
- O pet é uma janela X11 ARGB sem moldura, por cima das outras e sem pegar o foco; o mouse atravessa a parte transparente.
  O chão é a base da área de trabalho (`_NET_WORKAREA`), então ele anda em cima de um dock/painel inferior, se houver.
- **Captura de tela** (para o chat enviar o print): em X11 lê direto da tela; no Wayland usa o portal do desktop e,
  se não der, tenta `grim`, `gnome-screenshot`, `spectacle`, `scrot` ou `import`. No **GNOME/Wayland** instale o
  `gnome-screenshot` (`sudo dnf install gnome-screenshot` / `sudo apt install gnome-screenshot`), porque o GNOME bloqueia
  capturas de apps desconhecidos. O pet e o chat são escondidos por ~0,3 s durante o print (o Linux não tem
  "excluir da captura" como o Windows).
- Escala de tela: lê `Xft.dpi` (padrão 96).
- Configuração em `~/.config/ClaudePet/config.toml`; prints em `~/.local/share/ClaudePet/work/shots`.

## Rodar
```powershell
cargo run --release
```

## Configuração (`%APPDATA%\ClaudePet\config.toml` no Windows, `~/.config/ClaudePet/config.toml` no Linux)
```toml
model = "haiku"            # haiku | sonnet | opus
tip_interval_min = [3, 8]  # minutos entre os balões de dica
walk_speed = 40            # px/s
scale = 3                  # tamanho na tela (32 px lógicos * scale)
easter_eggs = true         # alguns nomes especiais ganham um detalhe no visual (false desliga)
watch_terminal = true      # também trabalha (capacete) quando o Claude Code está ocupado num terminal
capture_default = true     # chat abre com "Enviar print da tela" marcado
pet_name = "ClaudePet"     # nome do mascote (também editável em "Personalizar")
hat = "none"               # none | cartola | bone | festa | coroa | natal | bruxo | chef | cauboi | pirata | viking | boina | palha | sombrero | policial | marinheiro | gorro | aureola | chifres | gato | flores | helice
# claude_path = "C:\\...\\claude.exe"   # Linux: "/caminho/para/claude"
```

### Trabalho no terminal
O pet vigia as sessões do Claude Code (`~/.claude/projects/*/*.jsonl`, ou `$CLAUDE_CONFIG_DIR`): se alguma foi alterada nos últimos 2 min e a última mensagem não é uma resposta final, ele coloca o capacete e anda com a planta. Em chapéus duros (coroa, cartola, viking, policial, festa, bruxo…) o capacete não senta reto: fica **equilibrado numa quina e inclinado**. Não precisa configurar hooks. Desligue com `watch_terminal = false`.

## Sprites (gpt-image via Codex)
`assets/pet.png` foi gerado pelo gpt-image através do Codex, usando o login do ChatGPT (sem API key).
Para gerar de novo:
```powershell
powershell -File tools\gerar_sprites.ps1
```
O script faz quatro coisas:
1. Exporta a referência (o sprite desenhado em código).
2. Pede a sprite sheet ao Codex com [tools/codex_prompt.txt](tools/codex_prompt.txt).
3. Roda [tools/import_sprites.py](tools/import_sprites.py), que remove o fundo magenta, recorta a grade 6×8, alinha os pés e o centro dos quadros, aplica a paleta do mascote e grava `assets/pet.png` e `assets/pet.json`.
4. Gera `assets/preview_x6.png` para conferência.

Depois de importar, `python tools/extend_sprites.py` (a partir de `tools/pet_base.png`, a folha original) dobra os quadros
de cada animação (pulinho no passo, respiração, balanço) e cria animações novas por transformações simples: `look`
(olha para os lados), `hop` (pulinho de alegria ao clicar, acordar e na dica), `land` (agacha ao pousar de um arremesso)
e `wall` (amassa ao bater na parede). O resultado vai para `assets/pet.png` e `assets/pet.json`.

Animações (uma por linha): `walk`, `idle`, `talk`, `think`, `wave`, `held`, `dizzy`, `sleep`, `look`, `hop`, `land`, `wall`.
Sem `assets/pet.png`, o app usa o caranguejinho desenhado em código.

## Depuração
- `cargo run -- --selftest "pergunta"`: tira um print, chama o Claude Code e mostra a resposta, sem interface.
- `cargo run -- --export-sprite arquivo.png`: exporta o sprite desenhado em código.
- `cargo run -- --screenshot captura.png`: testa só a captura de tela.
- `CLAUDEPET_SHOW_IN_CAPTURE=1`: deixa o pet aparecer em prints (Windows).
