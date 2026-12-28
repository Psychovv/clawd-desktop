# Clawd 🎮

Um joguinho em pixel art que mora no desktop do Windows. O Clawd passeia pela barra de tarefas e
pelas janelas, briga com os Clawds dos colegas e acompanha os seus agentes de IA.

![Guerra de Clawds no mapa do vulcão](docs/guerra.gif)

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
- **[Com os colegas](docs/guia/online.md)**: na mesma rede, mande o seu Clawd visitar, levar recado ou brigar.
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
