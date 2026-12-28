# Duelo 🎮

[← voltar ao início](../../README.md)

Aqui quem luta é você, pelo teclado, num mini jogo de luta. Aparece um **ringue em cima da barra de
tarefas**, com cordas, barras de vida, barra de super, rounds e tempo, e os dois Clawds lutam dentro dele.

![Duelo](../duelo.gif)

- **Treinar luta** (menu rápido ou aba **Jogar → Duelo** do painel, funciona até sem rede): você contra um Clawd do
  computador, em **luta única**, **melhor de 3** ou **melhor de 5**. Bom para pegar o jeito.
- **Chamar para um duelo** (menu rápido → Colegas → pessoa, ou o botão **Duelo** nas abas Online e Duelo; escolha
  luta única, melhor de 3 ou melhor de 5): o colega
  recebe o convite já dizendo quantos rounds e, se aceitar, o ringue abre **nas duas telas ao mesmo
  tempo**. Cada um controla só o seu. Os dois veem exatamente a mesma luta: o PC de quem convidou roda o
  jogo e manda para o outro umas 60 vezes por segundo (na rede local o atraso é de poucos milissegundos).

### Lutadores e cenários

Escolha em **Jogar → Duelo → Lutador e cenário**. Todos já vêm liberados, e a escolha não tem nada a ver com
o bichinho nem com a skin do seu Clawd: a cor continua a sua. As teclas são as mesmas para todos; muda o que sai.

![Os cinco lutadores e os golpes de cada um, nos quatro cenários](../duelo-lutadores.png)

| Lutador | Corpo | Golpes só dele |
| --- | --- | --- |
| **Clawd** | equilibrado (100 de vida) | bola de laser, gancho e rasteira, os de sempre |
| **Gatinho** | o mais rápido e o que pula mais alto, mas com 88 de vida e golpes mais fracos | **L** *bote*: pula em cima do outro, de longe (defende em pé). **P** *garras*: três arranhões andando |
| **Pirata** | anda um pouco mais devagar, 94 de vida, alcança um pouco mais | **L** *arpéu*: vai longe e puxa quem pega para perto, na hora de emendar um soco (pule!). **P** *barril*: rola devagar pelo chão, defende agachado. O gancho dele é de sabre |
| **Viking** | o mais lento, 110 de vida, bate mais forte. Rasteira e gancho não derrubam ele, só escorrega | **L** *investida*: corre de cabeça, e golpe ou tiro no caminho não para. **P** *terremoto*: a onda vai pelo chão para os dois lados. **I** *machadada*, com 1 barra: lenta, forte e ninguém interrompe |
| **Astronauta** | flutua: cai devagar e fica muito tempo no ar, 96 de vida | no ar: **W** *jato* (mais um empurrão por pulo), **L** *tiro para baixo* na diagonal e **P** (ou S + chute) *meteoro*: desce pegando fogo e quica em quem acertar. No chão, os de sempre |

O super de cada um tem a cor dele, e o do pirata sai de um canhão. O computador do treino (e os robôs do
torneio) sorteia um lutador e sabe usar os golpes dele. Um combo com golpe próprio derruba no quinto acerto,
para ninguém ficar preso.

Os **cenários** são o ringue de sempre (só as cordas, com a sua tela atrás), o **telhado** à noite, a **praia** e
o **vulcão**, com alguma coisa se mexendo devagar no fundo. Dá para escolher um ou deixar **Sorteado**. Só
muda o fundo, não a luta; contra um colega vale o de quem convidou, e com **Ficar parado** nada se mexe.

![Escolha do lutador e do cenário no painel](../painel-duelo-lutadores.png)

### Teclas e golpes

| Tecla | O quê |
| --- | --- |
| **A / D** (ou ← →) | andar. **Segurar para trás defende** (só quando vem golpe; senão anda para trás) |
| **S** (ou ↓), segurando | agachar. Agachado e para trás defende golpe baixo |
| **W** (ou ↑, espaço) | pular (dá para pular a bola de laser e a rasteira) |
| **J** (ou Z) | soco: rápido, curto. Agachado vira soco baixo |
| **K** (ou X) | chute: mais forte, alcança mais. Agachado vira chute baixo. No ar, os dois pegam por cima |
| **U** (ou B) | agarrar e arremessar: passa pela defesa, mas tem que estar colado |
| **I** (ou V) | com 1 barra: especial (tornado). Com 2 barras: **SUPER LASER** |
| **Esc** | sair do duelo (sair no meio conta como derrota) |

Golpes especiais, por comando (aperte as setas **uma depois da outra**, nada de diagonal) ou pelo
atalho de uma tecla. Estes são os do Clawd; no lugar deles sai o golpe do seu lutador:

| Comando | Atalho | Golpe |
| --- | --- | --- |
| ↓ → J | **L** (ou C) | **bola de laser**: um tiro que atravessa o ringue (uma de cada vez) |
| → ↓ → J | **O** (ou N) | **gancho**: sobe acertando, fica invulnerável no começo e derruba (bom contra quem pula) |
| ↓ ← K | **P** (ou M) | **rasteira**: golpe baixo que derruba, só defende agachado |
| ↓ → ↓ → J | **I** com 2 barras | **SUPER LASER**: a tela escurece e sai um raio gigante |

"Para frente" é para o lado do outro: se você estiver à direita dele, o → vira ←.

- **Combos**: golpe leve emenda no forte e nos especiais (soco → chute → gancho). O contador mostra
  "N HITS!" e cada golpe a mais do combo tira um pouco menos.
- **Peso dos golpes**: cada acerto congela a luta por um instante, sai faísca e o ringue treme. Gancho,
  rasteira, tornado, super e arremesso derrubam: o outro cai e levanta tonto.
- **Defesa**: golpe no meio defende em pé ou agachado; golpe baixo (rasteira, chute baixo) só agachado;
  golpe do ar só em pé. Defendendo, golpe normal não tira nada e especial tira só ¼.
- **Barra de super**: enche batendo e apanhando, tem 2 níveis. 1 barra = especial, 2 = super.
- **Rounds**: cada round vale uma vida inteira (100, no Clawd) e até 90 segundos (60 nos melhor de 3/5). Aparece ROUND 1,
  LUTEM!, K.O.!, PERFEITO! (sem levar dano) ou TEMPO! (ganha quem tem mais vida sobrando na barra). As bolinhas no placar
  mostram quantos rounds cada um ganhou.

Depois do resultado o seu Clawd volta ao normal e conta como foi ("venci o duelo contra a Ana!").

![Momentos do duelo](../duelo-momentos.png)

### Skins 🏆

Vencer duelos e guerras (e fazer embaixadinhas) libera skins para o seu Clawd. Escolha no painel, aba **Clawd → Aparência**: as bloqueadas aparecem
com cadeado e quanto falta ("7 de 10 vitórias"). Os colegas veem a sua skin, na tela deles e no duelo.

| Skin | Como liberar |
| --- | --- |
| Faixa de lutador | vencer 5 treinos contra o computador |
| Óculos escuros | vencer 3 duelos contra colegas |
| Capa de herói | vencer 10 duelos |
| Aura de fogo | vencer 3 duelos seguidos |
| Moicano | fazer 15 embaixadinhas seguidas (veja em [Mexendo com ele](mascote.md#mexendo-com-ele)) |
| Coroa | vencer 25 duelos |
| Dourado | vencer 50 duelos |
| Campeão (louros e medalha) | ganhar um torneio (veja **Equipe e torneio**) |
| Soldado (capacete) | vencer 1 guerra contra o computador |
| Pirata (chapéu e tapa-olho) | vencer 5 guerras contra o computador |
| Minhoca | vencer 10 guerras contra o computador |
| Viking (capacete com chifres) | vencer 1 guerra contra um colega |
| Astronauta | vencer 3 guerras contra colegas |
| General (quepe, ombreiras e medalhas) | vencer 10 guerras contra colegas |

As vitórias contra colegas também dão um título que aparece no placar do duelo: **Novato** (1), **Briguento** (3),
**Lutador** (10), **Faixa preta** (25) e **Lenda** (50). O placar fica salvo junto com as outras
configurações.

As teclas só vão para o jogo enquanto o ringue está em primeiro plano. Se você clicar em outra janela,
o placar pede **"clique aqui para controlar o seu Clawd"**: clique no placar ou no seu Clawd e pronto.
Os dois PCs precisam estar com a versão nova do Clawd (o duelo com lutadores não fala com a versão
antiga). Se o colega estiver numa versão antiga, o seu Clawd avisa que ele precisa atualizar.

## Equipe e torneio 🏆

Com o modo online ligado, a aba **Online → Equipe** mostra o placar de todo mundo na rede: vitórias no duelo,
recorde de embaixadinhas e de cestas seguidas (🏆 para quem já ganhou torneio). Quando um colega bate
o seu recorde de embaixadinhas, o seu Clawd conta ("Ana bateu seu recorde de embaixadinhas: 18!").

**Torneio** (aba **Jogar → Duelo**, 4 ou 8 lutadores): mata-mata com os colegas online, completado com robôs
quando falta gente. As suas lutas são em melhor de 3: contra um colega, ele recebe o convite (se não
aceitar em 30 s, é **W.O.**); contra um robô, é um treino. As lutas entre os outros são sorteadas
(quem tem mais vitórias tem mais chance). Ganhou o torneio: título no placar e a skin **Campeão**.

## Assistir a um duelo 🍿

Se dois colegas estão duelando, aparece **Assistir** ao lado do nome na aba **Online → Equipe**. O ringue
abre na sua tela com a luta ao vivo (vinda do PC de quem convidou) e o seu Clawd pega a pipoca.
**Esc** no ringue ou **Parar de assistir** fecha. Quem está lutando vê "fulano está assistindo! 🍿".
