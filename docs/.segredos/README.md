# Segredos

Você achou. Se o **nome** do pet lembra uma IA conhecida, ele ganha um detalhe discreto no visual,
sempre do tamanho de um pixel do mascote, sem copiar logo: só a cor e o gesto de cada marca.
Troque o nome em **Personalizar** (a prévia mostra o efeito enquanto você digita).

![Todos os segredos](img/todos.png)

Vale maiúscula/minúscula, acento, espaço e hífen. Vale também o nome dentro de uma frase
("meu Grok", "IBM Bob", "Gemini 2"), mas não nomes parecidos ("Bobby", "Groko") nem o nome padrão ("ClaudePet").

| Nome | Também vale | O que ganha |
|---|---|---|
| **Bob** | `IBM Bob` | Vira o **mascote do IBM Bob fundido ao caranguejo**: o robozinho tem capacete de obra azul, olhos grandes, pés azuis e código no peito, então o pet usa **capacete azul o tempo todo**, **pés azuis** e uma **placa de código** (`</>`) no peito. Ao trabalhar não troca de capacete (já está de capacete) e, ao cozinhar, o chapéu de cozinheiro vai por cima dele. Também fala "Pronto para construir alguma coisa?" na saudação do chat. |
| **Codex** | | Crachá escuro com o prompt de terminal (`>_`) e **capacete de obra preto** ao trabalhar. |
| **Grok** | | Crachá grande: um disco preto cortado por uma barra, como o símbolo do Grok. Ao trabalhar, o **capacete vira a própria logo do Grok** na cabeça. |
| **Gemini** | | Crachá com a estrelinha de quatro pontas em azul e roxo. |
| **ChatGPT** | `GPT`, `Chat GPT`, `OpenAI` | Crachá verde com o nó hexagonal. |
| **Cursor** | | Crachá escuro com o cubo. |
| **Perplexity** | | Crachá azul-petróleo com o asterisco. |
| **DeepSeek** | `Deep-Seek` | Vira uma **baleia**: corpo azul, barriga clara, rabo atrás e perninhas curtas. |
| **Copilot** | | Em vez de crachá, **óculos de proteção** (a "máscara" do Copilot) sobre os olhos. |

Os nomes de IA que não aparecem aqui (como "Claude") não mudam nada.

O crachá fica no canto de baixo do corpo, do lado oposto ao da planta baixa, e acompanha o pet nas animações
(dormir, ser arrastado, sentar na cadeira...). Cada imagem abaixo mostra o pet parado, trabalhando e "cooking".

## Como cada um fica

### Bob
![Bob](img/bob.png)

### Codex
![Codex](img/codex.png)

### Grok
![Grok](img/grok.png)

### Gemini
![Gemini](img/gemini.png)

### ChatGPT
![ChatGPT](img/chatgpt.png)

### Cursor
![Cursor](img/cursor.png)

### Perplexity
![Perplexity](img/perplexity.png)

### DeepSeek
![DeepSeek](img/deepseek.png)

### Copilot
![Copilot](img/copilot.png)

---

## Cooking

Este não depende do nome e vale para todos os easter eggs. Às vezes, quando o pet começa a trabalhar (esperando o Claude, no chat ou num terminal),
ele não pega o capacete e a planta: aparece um balão **"Cooking…"**, ele troca o capacete por um **chapéu de cozinheiro**
e anda de um lado para o outro com uma **frigideira pegando fogo**. A chance é de 15% a cada vez que ele começa a
trabalhar e é sorteada de novo a cada 45–90 s de trabalho, então ele pode mudar de ideia no meio. Os chapéus formam uma **pilha**: o escolhido, depois o de trabalho do easter egg (capacete azul do Bob, preto do Codex,
logo do Grok) e, por cima, o de cozinheiro. Sem peça de easter egg, o de cozinheiro ocupa o lugar do capacete.
Em chapéus duros a pilha se equilibra inclinada.

![Cooking](img/cooking.png)

---

Para desligar tudo isso (inclusive o cooking): `easter_eggs = false` no `config.toml`.
Os nomes e desenhos ficam em [`src/easter.rs`](../../src/easter.rs); para adicionar um novo, inclua o apelido em `ALIASES`
e o crachá (pixel art de até 5 linhas) em `Egg::badge`.

As imagens desta pasta são geradas pelo próprio código:
`CLAUDEPET_DOCS=/tmp/img cargo test gerar_imagens_da_documentacao -- --ignored`.
