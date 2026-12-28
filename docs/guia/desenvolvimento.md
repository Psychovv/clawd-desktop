# Desenvolvimento

[← voltar ao início](../../README.md)

## Compilar

Precisa de Rust (stable).

```bash
cargo test
cargo build --release          # no Windows
cargo build --release --target x86_64-pc-windows-gnu   # do Linux/WSL, com mingw-w64
```

A lógica (cérebro, física, animações, agentes, layout) não depende do Windows e é testada em
qualquer sistema. Só `src/win/` fala com a API do Windows.

| Arquivo | O que faz |
| --- | --- |
| `src/ponto.rs` | Lembrete de bater o ponto e dar play/pause no card |
| `src/saude.rs` | Lembrete de beber água e alongar |
| `src/agenda.rs` | Avisos das reuniões (5 min antes e na hora) |
| `src/teams.rs` | Lê as reuniões do app do Teams: LevelDB, snappy, IndexedDB e valores do V8 |
| `src/behavior.rs` | O que ele faz a seguir, por quanto tempo, o que fala, pulo e queda |
| `src/sim.rs` | O Clawd no desktop: chão, janelas, arrastar, reações aos agentes e a física entre os Clawds |
| `src/battle.rs` | Batalha automática pelas telas: golpes, fuga, perseguição, investida e arremesso |
| `src/play.rs` | Brincadeiras entre Clawds: pega-pega, pedra-papel-tesoura, pula-sela, bolinha, embaixadinha em dupla, esconde-esconde, cabo de guerra, corrida, siga o mestre, conversinha, presente e a torre de três |
| `src/demo.rs`, `src/demo/invasao.rs`, `tools/demo_gif.py`, `tools/duel_gif.py`, `tools/panel_png.py`, `tools/sheet_png.py` | Gera os GIFs deste guia e do README a partir da simulação |
| `src/duel.rs` | Duelo controlado pelo teclado: rounds, combos, especiais por comando, super e defesa |
| `src/duel/fighters.rs`, `src/duel/moves.rs` | Os lutadores (corpo, roupa, frases) e os golpes que só cada um tem |
| `src/duel/minds.rs`, `src/duel/trials.rs` | O computador do treino, e as provas dos golpes com a tabela de equilíbrio (`cargo test --release equilibrio -- --ignored --nocapture`) |
| `src/life.rs` | Fome, sono, alegria, emburrar, personalidade, hora do dia e dia da semana |
| `src/toys.rs` | Brinquedos soltos pela tela: o biscoito, a cesta, as coisinhas da coleção, a bola, o castelinho e o passarinho (física, desenho e o que ele faz com eles) |
| `src/invasion.rs` | A invasão: as ondas, o que foi roubado e devolvido, e o fim |
| `src/invasion/` | As criaturas (`critter`), o chefe (`king`), como o Clawd luta com elas (`hero`), o desenho (`draw`), quando pode ter uma (`when`) e os testes (`tests`) |
| `src/win/app/invasao.rs` | A invasão dentro do app: as janelinhas, os cliques, o biscoito que some e volta e o recorde |
| `src/senses.rs` | O que ele percebe: teclas por segundo, volume e batida da música, vídeo, reunião e o comentário do arquivo |
| `src/memory.rs` | De quem ele lembra: carinhos, arremessos, visitas, saudade e o melhor amigo |
| `src/season.rs` | Datas comemorativas: Páscoa e Carnaval de cada ano, o enfeite e a frase do dia |
| `src/skins.rs` | As skins do duelo: o placar de vitórias, o que libera cada uma e os títulos |
| `src/tourney.rs` | O torneio: chaveamento com colegas e robôs, resultados e campeão |
| `src/achievements.rs` | As conquistas: o que vale cada medalha |
| `src/summary.rs` | O resumo do dia do agente: tempo trabalhando, tarefas e pedidos de permissão |
| `src/sound.rs` | Os sons, gerados na hora (WAV) |
| `src/warsound.rs` | Os sons da guerra e o ouvido que descobre o que tocar |
| `src/win/mixer.rs` | Toca vários sons ao mesmo tempo |
| `src/panel.rs` | O painel de configurações: abas, chaves, skins e onde cada clique cai |
| `src/war.rs` | Guerra de Clawds: o estado da partida, como ela começa e o passo que chama o resto |
| `src/war/` | Cada assunto da guerra no seu arquivo: a tabela das armas (`arms`), a terra e o corpo dos Clawds (`body`), os tiros (`shell`), as explosões e o dano (`blast`), caixas, minas e barris (`things`), mirar e atirar (`trigger`), a passagem da vez (`turns`), o computador (`bot`), os testes (`tests`), a partida (`rules`), as notícias e falas (`news`), corda, furadeira, parede e ventilador (`tools`), as manobras do computador (`stunt`), o caminho que ele faz (`route`), o que cada mapa apronta (`wild`), o mapa do dia (`daily`), o Chefão em Dupla (`boss`, com os golpes em `boss/acts`) e o gravador do replay e do resumo (`reel`) |
| `src/win/app/guerra.rs` | A guerra dentro do app: janelinha, convites, mouse, teclas e fim |
| `src/warmap.rs` | Os oito mapas da guerra: gera o terreno e diz o que muda em cada um |
| `src/warmap/volcano.rs`, `snow.rs`, `moon.rs`, `cheese.rs` | Os mapas grandes, um por arquivo |
| `src/warmap/desk.rs` | O mapa "Sua tela": janelas abertas virando plataformas, só pelo lugar e tamanho |
| `src/warpath.rs` | Aonde dá para chegar andando e pulando em cada mapa, para ninguém nascer preso |
| `src/field.rs` | A janelinha da Guerra de Clawds: câmera, minimapa, cenário, times, explosões e onde cada clique cai |
| `src/field/` | O cenário (`scene`: céu, paisagem, nuvens, água e luz), o peso das coisas (`juice`: fumaça, tremida, lápides e a arma na mão) e o fim (`ending`: resumo, botões e a faixa do replay) |
| `src/warnet.rs` | A guerra pela rede: o que vai em cada pacote e a conferência do que chega |
| `src/ring.rs`, `src/ring/scenes.rs` | O ringue, o placar, os avisos (ROUND, K.O.!), os efeitos do duelo e os cenários |
| `src/net.rs` | Modo online: colegas na rede, visitas, recados, as mensagens do duelo, o placar da equipe e quem assiste |
| `src/netcheck.rs` | O teste de conexão: regras do firewall, os códigos de erro e o relatório |
| `src/sprite.rs` | A pixel art e as 67 animações |
| `src/sprite/cat.rs` | O gatinho: o corpo dele (orelhas, bigodes, rabo) nas mesmas poses do Clawd |
| `src/sprite/gear.rs` | O que cada lutador do duelo usa (arpéu, sabre, machado, jato, garras) e as poses dos golpes deles |
| `tools/boss_gif.py` | Junta os melhores pedaços das lutas de chefão num GIF |
| `tools/abrir_clawd.ps1` | Abre o `clawd.exe` compilado e diz se ele ficou de pé (roda no CI) |
| `src/render.rs` | Monta o quadro: sprite e balão de fala |
| `src/agents.rs` | Eventos dos agentes e o humor do Clawd |
| `src/inbox.rs` | Caixa de entrada dos eventos e o modo gancho |
| `src/store.rs` | Lê e grava arquivos sem perder o que já existe (o `config.json`) |
| `src/crash.rs` | O registro de erro: o que entra nele (e o que não pode entrar), o limite de tamanho e o texto do **Copiar** |
| `src/setup.rs` | Edita os arquivos de configuração dos agentes |
| `src/win/` | Janela, bandeja, menu rápido, a janela do painel, as janelinhas dos brinquedos, monitores, janelas abertas, o teclado e o som (`feel.rs`), WSL e quem percebe uma queda (`crash_win.rs`) |

## Lançar uma versão

Crie uma release pelo GitHub (Releases › Draft a new release, com uma tag maior que a anterior, ex.: `1.5`)
e publique. O CI compila no Windows, grava esse número dentro do exe e anexa o `clawd.exe` na release em
uns minutos.

A cada build o CI também abre o `clawd.exe` no Windows por uns segundos (`tools/abrir_clawd.ps1`), confere se
ele ficou de pé, criou a janela e não gravou registro de erro, e guarda uma foto da tela no artefato
`clawd-aberto`. Se o Clawd cair, o build falha e o exe **não** vai para a release; se o problema for da máquina
do GitHub, sai só um aviso e o exe é anexado do mesmo jeito.
