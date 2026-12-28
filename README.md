# Clawd 🎮

Um joguinho em pixel art que mora no desktop do Windows. O Clawd passeia pela barra de tarefas e
pelas janelas, briga com os Clawds dos colegas e acompanha os seus agentes de IA.

![Guerra de Clawds no mapa do vulcão](docs/guerra.gif)

## Como funciona o online

Foi feito para a **rede local** (o Wi-Fi ou o cabo do escritório ou de casa). O jogo não tem servidor
nem conta.

1. Cada um abre o painel → **Online** e liga o **Modo online**. Se o Windows perguntar sobre o
   firewall, clique em **Permitir** (rede privada).
2. Os Clawds se acham sozinhos em alguns segundos. Se não, use **Conectar por IP**.
3. Aí dá para visitar (arremesse o seu Clawd para fora da tela), mandar recado, brigar, chamar para um
   duelo ou uma guerra e assistir aos duelos dos outros.

Os PCs só trocam mensagens pequenas do jogo (porta UDP 47474): nada de arquivos, tela ou controle do
computador. Não conectou? [Testar conexão](docs/guia/online.md#n%C3%A3o-conecta-testar-conex%C3%A3o).

![O Clawd é arremessado no PC 1 e chega no PC 2](docs/online.gif)

É mais legal **local, um do lado do outro**: você joga o Clawd e vê a cara do colega. Mas quem está
longe também dá para juntar [pelo Hamachi](docs/guia/online.md#de-longe-pelo-hamachi).

## Baixar e jogar

1. Baixe o `clawd.exe` em **Assets**, na versão mais nova da página **Releases**, e deixe numa pasta fixa.
2. Abra. O Clawd aparece na barra de tarefas, com um ícone perto do relógio.
3. Clique no ícone para abrir o painel. A aba **Jogar** tem os jogos.

## Os jogos

### 💣 [Guerra de Clawds](docs/guia/guerra.md)

Por turnos, no estilo Worms: mapa que quebra, um monte de armas, contra o robô ou um colega.
Tem até um mapa feito das janelas que você tem abertas.

### 🐲 [Chefão em Dupla](docs/guia/guerra.md#chef%C3%A3o-em-dupla)

Os dois times do mesmo lado contra um bicho enorme.

![Os três chefões: cobra, palhaço do trem e Clawd gigante](docs/guerra-chefao.gif)

### 🥊 [Duelo](docs/guia/duelo.md)

Luta em tempo real pelo teclado, com cinco lutadores, combos, torneio e skins para liberar.

![Duelo](docs/duelo.gif)

### 👾 [Invasão](docs/guia/mascote.md#invas%C3%A3o-)

Criaturas sobem pelas janelas. Clique nelas para ajudar o Clawd.

![Invasão](docs/invasao.gif)

## Fora dos jogos

- **[O bichinho](docs/guia/mascote.md)**: arraste, arremesse, dê biscoito. Tem humor, coleção, conquistas,
  lembretes e também pode ser um gatinho.
- **[Com os colegas](docs/guia/online.md)**: visitas, brincadeiras, recados e batalhas, explicados um a um.
- **[Agentes de IA](docs/guia/agentes.md)**: reage ao Claude Code, Cursor e Codex, no Windows e no WSL.
  Para ligar, painel → **Sistema** → **Conectar**.

![Dois Clawds brigando pelos dois monitores](docs/batalha.gif)

## Desenvolvimento

Feito em Rust, sem Electron: um `.exe` de menos de 1 MB.

```bash
cargo test
cargo build --release
```

Mais em [docs/guia/desenvolvimento.md](docs/guia/desenvolvimento.md).

## Licença

MIT.
