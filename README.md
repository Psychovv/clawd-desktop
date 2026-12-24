# Clawd

Um mascote em pixel art que passeia pelo desktop do Windows: anda em cima da barra de tarefas,
pula para o topo das janelas, cai quando a janela mexe, fecha ou minimiza, e reage ao que os seus
agentes de IA estão fazendo (Claude Code, Cursor e Codex), inclusive dentro do WSL.

Feito para ser leve: um `.exe` de ~500 KB, em Rust, sem Electron e sem navegador embutido.
Só redesenha quando o quadro muda e some sozinho quando um jogo ou vídeo está em tela cheia.

**Batalha automática**: a briga anda pelos monitores. Quem está perdendo foge (até para cima das
janelas) e o outro vai atrás.

![Dois Clawds brigando pelos dois monitores: investida, especial, fuga e nocaute](docs/batalha.gif)

**Pega-pega** pelas telas:

![Pega-pega: um foge para o outro monitor e para cima das janelas, o outro corre atrás](docs/pega-pega.gif)

<table>
<tr>
<td><b>Física entre eles</b>: carona na cabeça, arremesso, cair tonto e ir tirar satisfação<br><br>
<img src="docs/fisica.gif" alt="Um Clawd cai na cabeça do outro e pega carona; depois é arremessado contra ele, que cai tonto e vai reclamar"></td>
<td><b>Brincadeiras</b>: pedra-papel-tesoura e pula-sela<br><br>
<img src="docs/brincadeiras.gif" alt="Dois Clawds jogam pedra-papel-tesoura e depois brincam de pula-sela"></td>
</tr>
</table>

**Gatinho**: no painel (aba **Clawd → Aparência**), troque o Clawd por um gatinho. Ele faz tudo o que o Clawd faz
(as 67 animações, as brincadeiras, a batalha e o duelo), com orelhas, bigodes e um rabo que abana,
fica em pé quando ele está feliz, eriça de susto e se enrola quando ele dorme. Pega a **Cor**
escolhida (laranja é gato laranja, claro) e toma leite em vez de café.

![O gatinho brincando de pega-pega e pedra-papel-tesoura com um Clawd azul](docs/gatinho.gif)

<details>
<summary>Todas as animações do gatinho</summary>

![As 67 animações do gatinho, uma em cada quadro](docs/gatinho-animacoes.gif)

</details>

<sub>As animações saem da própria simulação do app, num desktop de mentira
(`src/demo.rs` + `tools/demo_gif.py`; a folha do gatinho, `tools/sheet_gif.py`).</sub>

## Como usar

1. Na página **Releases**, abra a versão mais nova e baixe o `clawd.exe` em **Assets**
   (os "Source code" são o código-fonte, não o programa). Coloque numa pasta fixa,
   por exemplo `C:\Users\<você>\Apps\Clawd\`.
2. Abra o `clawd.exe`. O Clawd aparece em cima da barra de tarefas e ganha um ícone perto do relógio.
3. Clique no ícone para abrir o painel e, na aba **Sistema**, clique em **Conectar** (Agentes de IA:
   Claude Code, Cursor e Codex, no Windows e no WSL).
4. Abra uma sessão nova do agente.

Para ele abrir junto com o Windows, ligue **Iniciar com o Windows** na mesma aba.

### O painel e o menu rápido

- **Clique no ícone** do Clawd perto do relógio: abre o **painel**, uma janela escura e minimalista com
  todas as configurações. Arraste pela parte de cima; **Esc** ou o **X** fecha.
  Puxe as **bordas ou os cantos** (ou a alça no canto de baixo) para mudar o tamanho: maior, tudo cresce; só mais larga ou mais
  alta, cabe mais coisa. **Clique duplo** em cima enche o monitor, e arrastar a janela cheia volta ao
  tamanho de antes. Ela nunca passa da tela, e o tamanho fica guardado.
- **Botão direito** no ícone ou no Clawd: o **menu rápido**, só com o que se usa toda hora: abrir o
  painel, pausar, **parar a invasão** (quando tem uma), treinar luta, **Guerra de Clawds**, **Colegas** (com o modo online ligado), chamar o Clawd de volta (quando
  ele está fora), atualizar (quando tem versão nova) e sair. No Windows 10 (versão 1903 em diante) e no
  11 o menu também fica escuro.

| Aba | O que tem |
| --- | --- |
| **Clawd** → Aparência | bichinho (Clawd ou gatinho), cor, tamanho (até o **Troll**, gigante) e as skins, com o Clawd se mexendo na prévia |
| **Clawd** → Comportamento | pausar, ficar parado, pular entre monitores, silencioso, chicote, reagir aos agentes, sons |
| **Diversão** → Brincar | enfeites de datas comemorativas, como ele está (fome, sono, alegria, jeito), dar biscoito, cesta de basquete, a **invasão** (começar uma e as de surpresa) e os recordes |
| **Diversão** → Coleção | as coisinhas que ele achou pela tela |
| **Diversão** → Conquistas | as 24 medalhas, ganhas e por ganhar |
| **Jogar** → Duelo | um cartaz com uma luta rolando, o treino contra o robô, os colegas, o ranking, o torneio e as teclas; em **Lutador e cenário**, com quem você luta e onde |
| **Jogar** → Guerra | uma partida de robôs rolando no mapa escolhido, os mapas, jogar contra o computador ou chamar um colega, o tamanho da janelinha, as regras e o ranking |
| **Online** → Conexão | modo online, seu nome, visitar sozinho, modo batalha, conectar por IP e os colegas, com **Visitar** e **Duelo** |
| **Online** → Equipe | o placar dos colegas (vitórias, embaixadinhas, cestas) e **Assistir** quem está duelando |
| **Lembretes** | ponto e card, água e alongar, reuniões do Teams (com as próximas reuniões) e o modo foco (pomodoro) |
| **Sistema** | conectar e desconectar os agentes, iniciar com o Windows, atualização, fechar o Clawd e o resumo do dia do agente. Se ele fechou sozinho, também o registro de erro |

![O painel do Clawd, aba Aparência: prévia do Clawd, bichinho, cor, tamanho e as skins](docs/painel-aparencia.png)

<details>
<summary>As outras abas</summary>

![Aba Comportamento](docs/painel-comportamento.png)
![Aba Lembretes](docs/painel-lembretes.png)
![Aba Conquistas](docs/painel-conquistas.png)
![Aba Online](docs/painel-online.png)
![Aba Equipe](docs/painel-equipe.png)
![Aba Duelo](docs/painel-duelo.png)
![Aba Sistema](docs/painel-sistema.png)

</details>

O painel é desenhado pelo próprio Clawd (o mesmo código que desenha ele e o ringue): não usa navegador
nem biblioteca de interface, então o `clawd.exe` continua pequeno. A janela só existe enquanto está aberta.

### Mexendo com ele

- **Clique** para fazer carinho.
- **Arraste** para levar o Clawd para onde quiser. Solte em cima de uma janela e ele fica lá.
- **Arremesse**: arraste e solte com o mouse ainda em movimento. Quanto mais rápido, mais longe ele voa,
  quicando no chão e nas bordas da tela (de qualquer monitor).
- **Clique no balão** para fechar.
- **Embaixadinhas**: jogue ele para cima e pegue no ar antes de ele tocar no chão (ou numa janela).
  Cada pegada conta ("1!", "2!", "3! embaixadinha!"); com 5 seguidas saem risquinhos de velocidade e,
  quando ele cai, conta quantas fez. Recorde novo ou 5 seguidas: ele comemora; 10 ou mais: dança. No ar
  ele fica mais fácil de pegar (dá para clicar um pouco em volta dele). O recorde aparece no painel,
  aba **Diversão**, e 15 seguidas liberam a skin **Moicano**.
- **Botão direito** abre o menu rápido (o resto fica no painel, clicando no ícone).
- **Silencioso**: ele para de falar sozinho e de comentar o que os agentes fazem. Ainda responde quando
  você mexe nele e avisa quando o agente precisa de você.
- **Lembrar do ponto e do card** (ligado por padrão): em dia de semana, por volta das 8h05 ele avisa
  para bater o ponto e dar play no card; perto das 11h55, ponto e pause (almoço); umas 13h05, ponto e
  play de novo; e lá pelas 17h, ponto e pause para ir embora. O horário varia uns minutinhos a cada
  dia. Se o PC estava desligado na hora, ele avisa quando você voltar (até uma hora depois). Insiste
  mais duas vezes até você clicar nele ou no balão.
- **Lembrar de beber água e alongar** (ligado por padrão): em dia de semana, mais ou menos de hora em
  hora (9h, 10h, 11h, 14h, 15h e 16h, variando uns minutos), ele toma um gole e lembra da água, ou se
  espreguiça e chama para alongar. Se você está longe do PC, espera você voltar; não insiste.
- **Reuniões do Teams** (ligado por padrão): ele lê as reuniões direto do app do Teams (o novo)
  instalado no PC, sem login e sem configurar nada, e avisa 5 minutos antes e na hora. Se a
  reunião tiver link, clique no balão para entrar. Pula as canceladas e as que você recusou. A
  aba **Lembretes** do painel mostra as próximas. Ele só enxerga o que o Teams já baixou: se
  faltar alguma, abra o calendário no Teams uma vez.
- **Chicote** (de brincadeira): o cursor vira um chicotinho em cima dele e o clique dá uma chicotada.
  Ele leva um susto, reclama ("ai! vou mais rápido!") e volta ao que fazia bem mais rápido por uns
  12 segundos, com risquinhos de velocidade.

### Humor e cuidado 🍪

Ele tem **fome**, **sono** e **alegria**, que mudam ao longo do dia (aparecem no painel, aba
**Diversão**). Nada atrapalha o trabalho: muda só a cara, as falas e o que ele escolhe fazer.

- **Fome**: com o tempo ele fica com fome, põe a mão na barriga e a barriga ronca. **Dar biscoito**
  (menu rápido ou painel) faz cair um biscoito do lado dele: ele corre (ou pula, se caiu em cima de
  uma janela) e come. Dá para **arrastar o biscoito** até a boca dele, ou jogar longe para ele ir buscar.
- **Sono**: vai cansando ao longo do dia (mais rápido à noite) e fica de olhos pesados; cochilar recupera.
- **Alegria**: carinho, arremesso, embaixadinha, cesta e biscoito deixam ele feliz. **Esquecido** por umas
  duas horas com você no PC, ele **emburra**: braços cruzados, de costas, nuvenzinha em cima da cabeça.
  Um carinho resolve ("hmpf… tá bom, te perdoo 💛"). Longe do PC não conta.
- **Jeito**: cada Clawd tem o seu, sorteado na primeira vez: **preguiçoso** (dorme e medita mais),
  **agitado** (pula, dança e malha mais), **curioso** (investiga e olha pelo telescópio) ou **comilão**
  (sente fome antes).
- **Hora do dia**: de manhã toma mais café; depois das 22h usa **touca de dormir** e boceja mais.
- **Dia da semana**: segunda meio desanimado ("bora que bora ☕"), sexta comemorando ("sextou! 🎉").
- **Coisas de bicho**: de vez em quando espirra, soluça ou tropeça.

Fome, sono e alegria ficam salvos: desligou o PC à noite, ele acorda descansado e com fome.

### Cesta de basquete 🏀

**Cesta de basquete** (painel, aba **Diversão**) põe uma cesta na tela. Arremesse o Clawd lá dentro:
passou pelo aro de cima para baixo, é **cesta**. As cestas seguidas aparecem no placar da tabela;
arremesso que não entra zera a sequência. O recorde fica salvo no painel, junto do total. Arraste a
cesta para onde quiser (ela fica onde você soltar).

### Ele presta atenção em você 👀

Ele reage ao que está acontecendo no PC. Tudo fica só no seu computador: do teclado ele **só conta
quantas teclas** você aperta por segundo (nunca quais), do som só o **volume** (o mesmo medidor do
mixer de volume) e das janelas só o **título** da janela da frente.

- **Digitando rápido**: ele senta e digita junto no notebookzinho.
- **Música tocando**: dança, e cada batida mais forte reinicia o passinho (dança no ritmo).
- **Vídeo na janela da frente** (YouTube, Netflix, Twitch, VLC…): senta com um balde de **pipoca**.
- **Reunião** (Teams, Zoom ou Meet aberto, ou uma reunião da sua agenda do Teams acontecendo agora):
  põe uma **gravata** e fica quietinho, sem falar nada, até acabar.
- **Você voltou**: depois de uns 20 minutos longe do PC, ele corre até o cursor comemorando.
- **Cursor**: de vez em quando ele persegue o cursor perto do chão e dá o bote; se o cursor vem muito
  rápido para cima dele, ele foge. O gatinho faz isso mais vezes (é o laser dele) e também corre atrás
  do próprio rabo.
- **Bordas e janelas**: espia da borda da tela (metade para fora), se esconde atrás de uma janela e
  espia por cima dela, sobe pela lateral de uma janela alta até o topo e fica pendurado no canto.
- **Relógio**: às vezes senta em cima do relógio da barra de tarefas e lê a hora ("já são 15:42! ⏰").
- **Sonhos**: dormindo, aparece um balãozinho com o sonho (biscoito, bola ou um colega).
- **Bocejo contagioso**: um Clawd boceja perto do outro, o outro boceja também.
- **Arraste um arquivo até ele**: ele pega a lupa e comenta o nome ("relatorio_final_v3.docx? sei… 🤨").
  Ele não abre nem lê o arquivo, só o nome.
- **Memória dos colegas**: lembra de quem faz carinho e de quem arremessa ele ("a Ana sempre me
  arremessa! 😤"), comemora quando um colega sumido há dias volta e sente saudade de quem sumiu. O
  melhor amigo aparece no painel.

### Coleção 🪙

De vez em quando (a cada meia hora, mais ou menos, com você no PC) cai uma **coisinha** pela tela,
às vezes em cima de uma janela: moeda, folha, pedrinha, concha, botão, pena, estrela, chave e, bem
raros, o **trevo de 4 folhas** e o **diamante**. Ele vai lá, pega e guarda. O gatinho, se está em cima
da janela, primeiro derruba a coisa lá embaixo. A coleção aparece no painel, aba **Diversão → Coleção**.

### Castelinho 🏰 e passarinho 🐦

**Castelinho** (ligado por padrão; painel, aba **Diversão**): no canto esquerdo da tela, ao longo do
dia ele vai lá de vez em quando e põe **mais um bloco** (são 12, com portão e bandeirinha no fim).
Arremesse o Clawd em cima e o castelo **desaba** ("meu castelo!!! 😭"). Todo dia recomeça do zero.

De vez em quando (a cada meia hora ou uma hora) um **passarinho** vem voando e **pousa na cabeça
dele**, pia de vez em quando e vai embora depois de um tempinho. Se ele pular, for pego ou você clicar
no passarinho, ele voa na hora.

### Modo troll 😈

**Desligado por padrão.** Ligue no painel, aba **Diversão**, se quiser umas travessuras de vez em
quando (a cada 5 a 12 minutos):

- **Minimiza uma janela**: pisa forte em cima de uma janela que você não está usando e ela minimiza ("ops 🙊").
- **Senta em cima do X** da janela e não quer sair. Chegou o mouse perto, ele sai ("tá bom, tá bom 😅").
- **Empurra a janela** uns pixels para o lado e disfarça ("não fui eu 😇").
- **Tampa um pedaço do texto**: pendura na borda de cima da janela que você está lendo (só quando
  você não está digitando) e sai correndo quando o mouse vem.
- **Puxa o cursor** bem de leve e olha para o outro lado.

Regras: nunca fecha nada, nunca clica dentro de app, nunca mexe na janela que você está usando (só
tampa um pedaço), nunca em reunião nem com app em tela cheia, nem com botão do mouse apertado.
**Clicar nele desfaz tudo**: as janelas minimizadas voltam e as empurradas voltam para o lugar
(desligar o modo troll também desfaz).

### Invasão 👾

Umas criaturinhas sobem pelas janelas e o Clawd luta com elas. **Clique nelas para ajudar.** Para chamar uma, painel, aba
**Diversão**, botão **Começar**. A chave **Invasões de surpresa** (**desligada por padrão**) sorteia uma a cada 1 ou 2 horas.

![Uma invasão: uma gosma escala a janela, um mascarado foge com uma coisinha da coleção e o Rei Grude cai pulando](docs/invasao.gif)

| Quem | O que faz |
| --- | --- |
| **Grude** | gosma de um olho só: escala a lateral das janelas e pula lá de cima |
| **Zunzum** | morceguinho: ronda no alto e dá um rasante. Se erra, fica tonto pertinho do chão |
| **Corisco** | atravessa a barra de tarefas correndo e atropela. Na freada fica sem fôlego: é a hora de bater |
| **Gatuno** | mascarado: pega um biscoito da tela ou uma coisinha da coleção e foge. **Sempre devolve**, mesmo escapando |
| **Rei Grude** 👑 | o chefe, a cada 3 ondas, com barra de vida. Marca no chão onde vai cair com o pisão e incha antes de cuspir gosma. Com metade da vida fica bravo e chama ajuda |

- O Clawd se vira sozinho: corre, pula nas janelas, soca, dá voadora, solta laser e desvia. Você também pode **arremessar ele** em
  cima delas. Ele não morre: se apanhar muito, cai tonto e elas vão embora rindo.
- Dura de 1 a 2 minutos, em ondas curtas. O **recorde de ondas** fica no painel.
- **Para acabar antes**: o botão vira **Parar**, e o menu rápido ganha **Parar a invasão**.
- **Não atrapalha**: não mexe em janela nenhuma, não rouba o foco nem as teclas, e o clique só vale em cima do corpo delas.
  Enquanto você digita, ninguém novo aparece.
- **Não começa** (e, se já começou, **some na hora**) em reunião, com app em tela cheia, no modo foco, no silencioso, pausado, com
  **Ficar parado**, em duelo, guerra ou torneio, com convite esperando, com lembrete chamando, com um agente esperando você ou
  com o Clawd fora de casa. O painel diz o motivo.

### Conquistas 🏅

Vinte e quatro medalhas pelas coisas que vocês fazem juntos: primeiro carinho, 100 carinhos, arremessar 10
vezes, 10 recados, 10 visitas, 20 biscoitos, primeiro duelo, 50 vitórias, 15 embaixadinhas, 5 cestas
seguidas, coleção completa, castelinho pronto, campeão de torneio, melhores amigos, 10 pomodoros, guerras vencidas,
os três chefões da Guerra, derrubar o Rei Grude, 9 ondas numa invasão…
Quando ganha uma, ele avisa ("🏅 conquista: 🚀 Lá vai ele!"). Veja todas no painel, aba **Diversão → Conquistas**.

### Sons 🔊

**Desligados por padrão** (painel, aba **Clawd → Comportamento**). Ligados, tocam barulhinhos curtos: cada
toque da embaixadinha (mais agudo a cada toque), cesta, golpe no duelo e na invasão e recorde batido. Os sons são
gerados pelo próprio Clawd, sem arquivos.

### Modo foco 🍅

No painel, aba **Lembretes**, **Começar**: 25 minutos em que ele fica quietinho trabalhando junto (no
computador ou lendo), sem balões nem travessuras. Depois chama para a pausa ("pausa! ☕ 5
minutinhos") e, 5 minutos depois, para voltar. **Parar** desliga quando quiser.

### Datas comemorativas 🎄

Ligado por padrão (painel, aba **Diversão**). Ele se enfeita conforme a época:

| Quando | Enfeite |
| --- | --- |
| Dezembro | gorro de Papai Noel e neve caindo de leve em volta dele |
| 31/12 e 1º/1 | chapéu de festa e confete |
| Carnaval (sábado até a Quarta de Cinzas) | plumas e confete |
| Semana da Páscoa | orelhas de coelho |
| Junho | chapéu de palha de festa junina |
| Última semana de outubro | chapéu de bruxa |

Nos dias especiais (véspera de Natal, Natal, Réveillon, Ano Novo, Páscoa, Carnaval, São João, Halloween)
ele fala uma frase quando o dia começa. A coroa e o moicano ficam no lugar do chapéu. Com **Ficar parado**
ligado não cai neve nem confete.

Com mais de um monitor, de vez em quando ele dá um pulão para o monitor do lado. Dá para desligar em
**Pular entre monitores**.

Ele anda e pula mesmo com as animações do Windows desligadas. Se preferir ele quietinho num lugar,
ligue **Ficar parado** no painel (aba **Clawd → Comportamento**).

Quando você abre um terminal ou editor (Windows Terminal, app Claude, VS Code, Cursor…), ele pula para
cima dele, de preferência no que tem "Claude" no título, mesmo antes de conectar os agentes. Janelas maximizadas não têm espaço em
cima; nesse caso ele fica na barra de tarefas.

## Modo online (rede local)

Jogue o seu Clawd para o PC de um colega da mesma rede (Wi-Fi do escritório, casa…).

1. Os dois ligam **Modo online** no painel (aba **Online**). Na primeira vez o Windows pergunta sobre o
   firewall: clique em **Permitir** (rede privada).
2. Em alguns segundos a aba mostra **Online: nome do colega**.
3. **Arremesse** o seu Clawd com força para fora da borda da tela (a borda de fora, não a entre os seus
   monitores). Ele aparece voando na tela do colega, de outra cor e com o seu nome em cima.
4. Lá o colega pode fazer carinho, arrastar ou dar chicotadas. Depois de 1 a 2 minutos ele pula
   de volta e conta o que aconteceu ("Ana me deu 3 carinhos!").

O seu Clawd aparece para os colegas com a **cor**, o **tamanho** e o **bichinho** que você escolheu no
painel (sim, o Troll chega Troll na tela deles, e o gatinho chega gatinho).

Menu rápido → **Colegas** (botão direito no ícone): todo mundo que está online (e os IPs adicionados à
mão, mesmo offline). Na aba **Online** do painel cada colega também tem **Visitar** e **Duelo**. Em cada pessoa:

- **Mandar mensagem…**: o seu Clawd vai voando levar o recado e fala no balão ("Vinicius diz: bora
  almoçar?"). O recado fica uns 10 segundos e aparece mesmo no modo silencioso. Quando ele volta, avisa
  "entreguei o recado!". Se ele já estiver fora, o recado vai direto e o Clawd de lá fala.
- **Mandar meu Clawd visitar**: vai agora para essa pessoa.
- **Devolver o Clawd de…**: aparece quando o Clawd dela está na sua tela.
- **Remover este IP**: para os IPs adicionados em "Conectar por IP".

Quando o seu Clawd e um visitante estão no mesmo chão do mesmo monitor, eles brincam juntos: andam
um até o outro e acenam, dançam, pulam ("toca aqui!"), comemoram ou um faz malabarismo para o outro.
Logo que a visita chega rola um "oi"; depois, a cada meio minuto mais ou menos. Às vezes a brincadeira
é das grandes:

- **Pega-pega**: um conta "3… 2… 1… já!" e corre atrás; o outro foge correndo, pula para o **outro
  monitor** ou para **cima de uma janela**. Pegou, "tá com você!", e trocam. Dura uns 30 segundos.
- **Pedra, papel e tesoura**: as mãos balançam e aparecem juntas; melhor de três.
- **Pula-sela**: um agacha e o outro pula por cima, revezando, andando pelo chão (e voltam quando
  chega na borda da tela).
- **Bolinha** ⚽: chutam uma bola um para o outro, às vezes **de cabeça**, até alguém errar.
- **Embaixadinha em dupla**: a bola vai de um para o outro sem cair, com contador. O recorde da dupla
  fica no painel (aba **Diversão**).
- **Esconde-esconde**: um tapa os olhos e conta; o outro se esconde atrás de uma janela ou na borda
  da tela. Às vezes quem procura olha no lugar errado primeiro ("não tá aqui…").
- **Cabo de guerra** 💪: puxam a corda até um arrastar o outro (quem perde cai de cara).
- **Corrida** 🏁: "3… 2… 1… já!" até a borda da tela. Às vezes quem está na frente tropeça.
- **Siga o mestre**: um faz uma pose, o outro imita (e às vezes erra: "errou! 😂").
- **Conversinha**: 3 ou 4 falas, até fofocando dos donos ("o Vini programou o dia todo hoje").
- **Presente** ☕: um vai até a borda da tela e volta com um café para o outro.
- **Torre** 🗼: com três Clawds na tela, um sobe na cabeça do outro, balança… e desaba.

Cada brincadeira junta sobe a **amizade**: com 5 eles viram amigos, com 15 **melhores amigos** (e
brincam mais vezes). O melhor amigo aparece no painel. E se você faz carinho no visitante, o seu fica
com **ciúmes** ("ei! e eu? 😤").

Eles também têm física entre si, e reagem um ao outro:

- Arremesse um Clawd no outro e ele derruba o outro, que sai voando, **cai tonto** (estrelinhas) e
  depois **vai tirar satisfação** ("ei! isso doeu!"). Quem foi derrubado às vezes pede desculpa, às
  vezes foge.
- Se o outro **vê** ele chegando devagar, pode **pegar no colo** (e depois põe no chão ou **arremessa**
  longe) ou **desviar** (agacha ou pula).
- Caia em cima da cabeça de um e ele quica como num trampolim, ou às vezes **fica de carona** na
  cabeça e anda junto por um tempo.
- Andando um contra o outro, às vezes um **pula por cima** (pula-sela) em vez de esbarrar; senão se
  esbarram em vez de ficar um dentro do outro.
- Perto um do outro, **olham um para o outro**, às vezes passeiam juntos, e se um cai tonto o outro
  **vai lá dar um abraço** ("tudo bem? vem cá 🤗").

Jogue o visitante com força contra a borda da tela e ele volta voando para casa.

### Modo batalha ⚔

- **Desafiar para batalha** (menu Colegas → pessoa): o seu Clawd voa até a tela dela, luta contra o Clawd
  de lá e volta contando ("venci a batalha contra a Ana!" ou "perdi… revanche!").
- **Batalhar com o Clawd de… agora**: aparece quando o Clawd da pessoa está na sua tela.
- **Modo batalha** (painel, aba Online): quando eles se encontram, às vezes brigam em vez de brincar.

Na luta os dois ficam em guarda (sobrancelha brava, punhos erguidos) com uma barra de vida em cima da
cabeça e trocam golpes: **soco**, **voadora**, **laser dos olhos**, o **especial** (um tornado que joga o
outro para o alto) e o **agarrão**, que arremessa o outro longe (às vezes até o outro monitor). Às vezes
o outro **defende** com um escudo. Quem apanha pisca de branco e recua. Às vezes um provoca ("é só
isso?").

A briga **anda pelas telas do PC onde começou**: de longe, um vem de **investida** (encontrão) ou de
laser; quem está perdendo às vezes **foge** ("socorro!") para o outro monitor, para cima de uma janela
ou para o outro lado da tela, e o outro **vai atrás** ("volta aqui!"), correndo ou pulando. Encurralado,
a luta continua ali mesmo. Ninguém sai da tela para outro PC no meio da luta.

No nocaute, o perdedor sai voando, cai achatado com olhos de X e estrelinhas girando, e o vencedor
comemora. **Clique num lutador para torcer**: o próximo golpe dele fica mais forte (até 3 cliques
acumulam).

### Guerra de Clawds 💣 (por turnos)

Inspirada em Worms: dois times de um a cinco Clawds num mapa que quebra, uma vez de cada. Roda numa **janelinha** no canto da
tela, enquanto o seu Clawd continua passeando do lado. Abra o painel, aba **Jogar → Guerra**, escolha o mapa e clique em
**Fácil**, **Normal** ou **Difícil**, ou em **Chamar** ao lado de um colega. O menu rápido também tem **Guerra de Clawds**.
O cartaz da aba é uma partida de verdade, robô contra robô, com o seu Clawd e os nomes do seu time, no mapa e com as
regras que você escolheu. Ela para quando você abre outra janela ou começa a jogar.

![Guerra de Clawds: a câmera segue os tiros pelo mapa do vulcão](docs/guerra.gif)

**A janelinha**

- Arraste pela barra de cima. Puxe qualquer **borda ou canto** para mudar o tamanho na hora: aparece mais mapa.
- **Clique duplo na barra** enche o monitor (de novo, volta). **Ctrl + roda do mouse** aproxima e afasta o mapa.
- Ela lembra o tamanho, o zoom e o lugar. P, M e G, na aba **Jogar → Guerra**, continuam como atalhos.
- **H** (ou o **–**) recolhe numa tirinha que diz de quem é a vez. Clique nela para abrir de novo.
- Clicou em outra janela? Ela fica mais apagada e, contra o robô, o jogo **pausa** até você voltar.
- O mapa é bem maior que a janela: a câmera segue a ação, e o minimapa mostra o resto. Arraste o mapa (ou clique no
  minimapa) para olhar em volta; andou ou mirou, ela volta para o seu Clawd. **Tab** passeia por todos.
- O **alto-falante** na barra de cima muda o volume: mudo, baixo, médio ou alto. Começa mudo se a chave **Sons** do painel
  estiver desligada. Cada arma tem o seu som, e eles falam (ninguém entende nada).
- As **nuvens andam com o vento**: dá para saber a força dele sem olhar a barra.
- Explosão forte treme a tela. Não gosta? **Ficar parado**, no painel, tira a tremida e o clarão.

![A arma na mão, a explosão, a lápide, a mira da corda e a lava](docs/guerra-visual.png)

**Oito mapas**, com terreno novo a cada jogo:

![Os oito mapas: ilhas, caverna, neve, deserto, lua, queijo, escritório e vulcão](docs/guerra-mapas.png)

| Mapa | O que muda |
| --- | --- |
| **Ilhas** | picos com gancho, chapadas, grutas e uma ponte de corda lá no alto. O **barco sobe com a maré**, no canal ou embaixo de um arco, levando quem estiver em cima. Tem um Clawd de pedra: dá para subir nele |
| **Caverna** | tem teto (sem ataque aéreo) e quase não venta. Cada ala sai de um jeito: bolsões, rampa, degraus ou galerias em zigue-zague, com um salão, um monte ou um poço no meio. As **estalactites caem** quando algo explode perto (25 de dano) |
| **Neve** | montanha com uma beirada de neve pendurada (ou dois picos e uma ponte de gelo) de um lado; do outro, uma geleira cheia de fendas, um **mamute congelado** ou uma vila. No meio, um **lago de gelo fino**: furou, é água. O teleférico passa por cima, e dá para ir em cima das cabines. Quem é jogado escorrega longe, explosão no alto do morro vira **avalanche**, e os gêiseres jogam para cima quem pula neles |
| **Deserto** | muito vento, areia movediça embaixo, pirâmide com corredores e **cactos que espetam** (8 de dano) |
| **Lua** | metade da gravidade e nenhum vento. De um lado, uma **base** com estufa e quartos, ou um cânion com jipe e arco de pedra; do outro, um **disco voador** caído (dá para entrar) ou uma gruta de cristal. **Pule no buraco de minhoca** da gruta e saia no alto do asteroide. O **foguete** decola se levar uma explosão, e cai explodindo |
| **Queijo** | um **queijo inteiro** faltando uma fatia, ou um bloco de furos vazados; do outro lado uma fatia gigante, a **casa do rato** ou um ralador que se sobe por dentro. Uma faca serve de ponte por cima do molho, e lá no alto passa um **espeto de azeitonas**. Pule na **ratoeira** e ela joga você longe |
| **Escritório** | mesas, gavetas abertas e estantes, com café embaixo; a cada 3 vezes a **impressora cospe uma folha** que vira degrau |
| **Vulcão** | **o maior de todos**: um cone (ou uma caldeira) com a câmara de magma por dentro, túneis que saem em alturas diferentes e, do outro lado da lava, um templo, uma garra de pedra ou o esqueleto de um bicho enorme. **Pule em cima do vapor** e ele joga você lá no alto, sem machucar na queda. **Entra em erupção** a cada 5 vezes (o jogo avisa antes) e a lava começa a subir no turno 10 (nos outros, é no 16) |

![Erupção, avalanche, estalactite, foguete, folha da impressora e barco](docs/guerra-surpresas.png)

Os mapas grandes, inteiros (cada jogo sorteia as peças de novo, e o lado delas):

![O vulcão com a caldeira e o esqueleto, a neve com a vila, a lua com o disco voador e o cânion, e o queijo com a fatia gigante](docs/guerra-mapas-grandes.png)

**E um nono: a sua tela** 🪟. Escolha **Sua tela** e o mapa nasce das janelas que você tem abertas: cada uma vira uma
plataforma do mesmo formato e no mesmo lugar, com a barra de tarefas embaixo e a tela azul no lugar do mar. A cada 4 vezes
uma delas **para de responder** (o jogo avisa) e fecha no fim da vez, com tudo o que estiver dentro.

![Uma área de trabalho virando campo de batalha](docs/guerra-sua-tela.png)

- **Só o lugar e o tamanho das janelas são usados**, nunca o título nem o que tem dentro: as linhas de texto são de mentira.
  Quando você chama um colega, ele joga nesse mesmo mapa e vê o arranjo das suas janelas.
- Valem as janelas do monitor onde o Clawd está, até 7. As maximizadas entram em cascata, e se tiver poucas abertas ele
  completa com outras.

- Ninguém nasce preso, e os dois times começam mais ou menos na mesma altura.
- Dá para atravessar quase o mapa todo a pé e pulando (no Deserto, nem sempre). Em **Ilhas**, **Caverna**,
  **Neve**, **Lua**, **Queijo** e **Vulcão**, quem cai acha o caminho de volta: todo pico tem um lado por onde se sobe. Nos
  outros, degraus em zigue-zague levam a algumas das prateleiras; para as demais, corda, mochila ou teleporte.
- Neve, Lua e Queijo são bem maiores que os outros, e o Vulcão é o maior de todos: quase o dobro da largura. Em cima de um
  **respiro de vapor, gêiser, ratoeira ou portal** aparece uma seta: é só pular (Enter).

| Tecla | O quê |
| --- | --- |
| **A / D** (ou ← →) | andar |
| **W / S** (ou ↑ ↓) | mirar; com **Shift**, bem devagar |
| **Enter** | pular para a frente |
| **Enter duas vezes** | mortal para trás: o pulo mais alto, para subir paredões de costas |
| **Backspace** | pulo reto, para cima |
| **Espaço** | segurar dá força, soltar atira |
| **botão direito** ou **M** | menu de armas, com o nome e como usar cada uma |
| **1 a 9, 0, -, = e as letras F, V, C, E, G, Z, Q, T, N, B, K, X e L** (ou clique na barra) | trocar de arma |
| **roda do mouse** (ou **2** de novo; na grudenta, **Q**) | com uma granada na mão: pavio de 1 a 5 segundos |
| **Tab** | ver onde está cada Clawd |
| **P** (duas vezes) | passar a vez |
| **H** | recolher |
| **Esc** (duas vezes) | sair |

- Um toque em A ou D só vira o Clawd; segurando, ele pega o passo. Ladeira é mais devagar.
- Encostado num degrau, o pulo guarda o embalo e sobe.
- Caiu de um pulo ou de um mortal, ele leva **meio segundo para se ajeitar** (dá para virar, mirar e atirar). Para ir
  longe depressa, use a corda, o jato ou o teleporte.
- Depois do tiro você tem **3 segundos para fugir** (se ficar parado, a vez passa logo). Quem se machucou não foge.
- Na mira ficam marcados o ângulo e a força do último tiro daquele Clawd, para corrigir em cima dele.

| Arma | Como é |
| --- | --- |
| **1. Bazuca** | explode no que encostar; o vento empurra |
| **2. Granada** | quica e explode quando o pavio acaba (1 a 5 segundos, você escolhe); o vento não mexe. Dá para soltar pendurado na corda ou voando |
| **3. Empurrão** | tira pouca vida, mas joga longe quem está colado (na água, de preferência) |
| **4. Gatinho-bomba** | sai correndo, pula os obstáculos e explode no inimigo, ou quando você apertar Espaço. Só vem em caixa |
| **5. Passarinho** | voa longe sem ligar para o vento; aperte Espaço no ar e ele **mergulha** reto. Começa com 1 |
| **6. Bomba tripla** | explode e solta três pedaços que explodem também. Só a partir da segunda rodada. Começa com 1 |
| **7. Dinamite** | cai no seu pé e explode em 4 segundos: solte e **corra**. Também cai da corda e da mochila. Só a partir da segunda rodada. Começa com 1 |
| **8. Ataque aéreo** | clique no mapa e um aviãozinho de papel solta cinco bombas ali; o vento empurra um pouco. Só vem em caixa |
| **9. Teleporte** | clique num lugar livre e ele aparece lá. Gasta a vez. Só a partir da segunda rodada. Começa com 2 |
| **0. Mochila a jato** | segure W para subir e A/D para os lados, até acabar o combustível; depois ainda dá para atirar. Começa com 2 |
| **-. Estátua** | clique no mapa: um Clawd de concreto cai do céu e atravessa tudo. Só vem em caixa |
| **=. Parede** | clique perto dele: sobe uma parede de pedra, para se esconder ou fazer ponte. A vez continua. Começa com 2 |
| **F. Furadeira** | abre um túnel para onde você mira (W/S fazem a curva, Espaço para). A vez continua. Começa com 2 |
| **V. Ventilador** | segure Espaço para dar força: ele sopra para onde o Clawd olha, e o vento fica assim por 3 vezes. A vez continua. Começa com 1 |
| **C. Corda** | prende onde a mira aponta (o ponto verde mostra onde; vermelho não alcança): A/D balançam, W sobe, S desce, Espaço ou Enter solta. Ela **dobra nas quinas** da terra e desdobra na volta; **encurtar no meio do balanço dá velocidade**, e ele **quica nas paredes** em vez de grudar. Soltou, voa com o embalo que tinha, e no ar dá para mirar e lançar de novo (8 por corda). A vez continua. Começa com 3 |
| **E. Espingarda** | tiro reto, sem vento e sem curva, 25 de dano. São **dois tiros na mesma vez**: dá para andar e mirar entre um e outro. Começa com 1 |
| **G. Guarda-chuva** | até o fim da vez ele desce devagar, sem se machucar, e o vento carrega (A/D manobram; junto com o Ventilador vai longe). Abre no chão ou no meio da queda, e dá para soltar granada e dinamite lá de cima. A vez continua. Começa com 2 |
| **Z. Reverter** | clique perto dele: num círculo, a terra **volta a ser como era** no começo. Tapa buraco, refaz ponte e enterra o vizinho (que sai pulando). A mira mostra o que volta. A vez continua. Só vem em caixa |
| **Q. Granada grudenta** | **gruda onde bater**, até no teto, e explode quando o pavio acaba (1 a 5 segundos). Se a terra dali sumir, ela cai. Também sai da corda. Começa com 1 |
| **T. Toupeira** | onde cair, continua **por baixo da terra** no mesmo rumo, abrindo um túnel, e explode no inimigo ou no fim. Espaço explode antes. Boa contra quem se escondeu. Só a partir da segunda rodada. Começa com 1 |
| **N. Mina de mão** | fica no seu pé, dormindo (luz amarela), e **acorda quando a vez acaba**: aí explode com quem chegar perto. Também cai da corda. Começa com 1 |
| **B. Bomba de fedor** | pega longe e não abre buraco. Machuca pouco na hora, mas **envenena**: tira 8 de vida no começo de cada uma das 3 vezes seguintes do time. Nunca mata (para em 1), e a caixa de vida cura. O vento empurra. Só vem em caixa |
| **K. Pombo-correio** | mire por onde ele sai e clique aonde ele vai: ele **faz a curva** até lá e explode no que estiver no caminho. Só a partir da segunda rodada. Só vem em caixa |
| **X. Panela de pressão** | quica pouco, para, **apita um segundo e meio** e leva tudo em volta. Só a partir da segunda rodada. Só vem em caixa |
| **L. Escolher o Clawd** | **troca quem joga** nesta vez: cada Espaço passa para o próximo. Só antes de sair do lugar. A vez continua. Começa com 1 |

![O menu de armas, a corda, a furadeira, a parede, uma fala e o ventilador](docs/guerra-novidades.png)

![A corda dobrando na quina, a granada grudenta, a toupeira cavando, o pombo-correio, a bomba de fedor e a panela de pressão](docs/guerra-worms.png)

**Regras da partida**: na aba **Jogar → Guerra**, em **Regras e nomes**, você escolhe quantos Clawds por time (1 a 5), a vida, o
tempo da vez, quando a maré começa a subir e as armas (só as que não acabam, o normal ou fartura). Valem contra o robô e
quando é você que chama o colega: o convite já diz as regras.

E tem uma **regra maluca** por partida, se você quiser:

| Regra | O que muda |
| --- | --- |
| **Vampiro** | quem machuca o outro time se cura com 80% do que tirou |
| **Rei** | um Clawd de cada time usa coroa: perdeu ele, perdeu o jogo. Partida curta |
| **Leveza** | gravidade baixa: todo mundo pula mais alto e cai mais devagar |
| **Ventania** | o vento é mais forte e carrega até quem está no ar (na Lua também) |

![Janela que travou, Reverter, guarda-chuva, a regra do Rei, o replay e o resumo](docs/guerra-diferenciais.png)

**Replay, resumo e revanche**: quando acaba, o melhor lance passa de novo em câmera lenta (qualquer tecla pula). Depois vem
o resumo: dano, eliminados, tiros certos, o melhor lance e o pior. **Revanche** (ou **R**) começa outra na hora; contra um
colega, ele vê o pedido no cartão e aceita ali mesmo. **V** repete o replay e **Esc** fecha.

**Nomes e falas**: no mesmo lugar dá para batizar os Clawds do seu time. O jogo conta o que cada um fez ("Ana acertou o
próprio pé") e eles comentam.

![Aba Guerra: regras da partida e nomes do time](docs/painel-guerra-regras.png)

**Mapa do dia** 📅: o último quadradinho da aba Guerra. A data escolhe o terreno, o vento e as caixas, iguais para todo
mundo, sempre contra o robô normal e com as regras normais. Vale 1 ponto por dano causado; quem ganha leva mais 500, o
dobro da vida que sobrou no time e um bônus por acabar rápido. Pode tentar quantas vezes quiser: fica o melhor do dia. O
**Placar de hoje** mostra você e os colegas que apareceram online hoje.

**Chefão em Dupla** 🐲: na aba **Jogar → Guerra**, em **Chefão**, os dois times jogam **do mesmo lado** contra um bicho
enorme. Escolha o chefe, a dificuldade e com quem: o robô (**Jogar com o robô**) ou um colega (**Chamar**).

![Os três chefões: o bote da cobra, o trem do palhaço e o pulão do Clawd gigante](docs/guerra-chefao.gif)

- Joga um time, joga o outro, e aí é a vez do chefe. O que ele vai fazer fica **marcado no mapa** uma rodada antes: quem
  está na marca ainda joga e pode sair dela. A frase embaixo da barra de vida diz o golpe e quando vem.
- Com **35% da vida** (o risquinho na barra) ele fica bravo: marca mais lugares de uma vez e bate mais forte.
- O golpe dele passa pela terra: não adianta se enterrar. E onde ele para, a terra em volta sai: ele não fica preso, e nenhum
  tiro para numa casca.
- **Fogo amigo vale.** Um time pode cair todo que o outro continua; só perde quando não sobra ninguém.

| Chefe | Onde | Golpes | Ponto fraco |
| --- | --- | --- | --- |
| **Cobra gigante** | Selva | **bote** (pega quem está na marca, engole e cospe longe), **mergulho** (sai do chão embaixo de alguém e fica ali), **chuva de veneno** | a cabeça, de boca aberta |
| **Palhaço do trem** | Parque | **trem desgovernado** (atropela quem está no trecho de trilho aceso e muda de lugar), **balões-bomba**, **gargalhada** (empurra quem está perto) | o nariz |
| **Clawd gigante** | Escritório | **pulão** (cai na faixa marcada e o chão treme em volta), **patada** (varre uma faixa reta), **arremesso** de móveis | fica tonto depois do pulão |

- A vida dele depende da dificuldade e de quantos Clawds jogam. No ponto fraco dói **50% a mais**.
- Por maior que ele seja, cada explosão conta uma vez só, e as seguintes da mesma vez valem menos. O **Empurrão** não tira ele
  do lugar, mas **entorta a marca**; o fedor envenena; mina e barril estouram quando ele chega perto.
- Valem as suas regras (time, vida, tempo, maré, armas e a regra maluca, menos a do Rei).
- Se o colega sair ou cair, **o robô assume o time dele** e a luta continua. Não conta vitória nem derrota no ranking.
- O painel guarda quantas vezes cada um caiu e a luta mais rápida.

![Aba Guerra: o Chefão em Dupla](docs/painel-guerra-chefao.png)

**Caixas de paraquedas** 📦 caem quase toda vez: a branca dá 30 de vida, a de madeira dá uma arma. **Gatinho-bomba,
Ataque aéreo, Reverter, Estátua, Bomba de fedor, Pombo-correio e Panela de pressão só vêm nelas**, então vale correr atrás
(o robô corre). Cabem até quatro no mapa ao mesmo tempo. É só encostar.
As **coloridas dão um efeito na hora** para quem pegou:

| Caixa | Efeito |
| --- | --- |
| Vermelha, com raio | **Dano em dobro** no próximo ataque daquele Clawd (o "2x" fica do lado dele até usar) |
| Azul, com escudo | **Escudo**: 40 de vida azul, que acaba antes da outra. Se segurar o golpe todo, nem encerra a vez |
| Dourada, com +1 | **Vez extra**: o time joga outra vez quando esta acabar. É a mais rara |

Se uma explosão pegar a caixa, ela explode junto. Pelo mapa também tem **minas** (apitam e
explodem quando alguém chega perto) e **barris** (explodem com qualquer explosão).

- Cada vez dura 30 segundos e o vento muda sempre. Cair na água ou sair do mapa elimina; cair de muito alto
  machuca. Quem fica sem vida explode, e pode levar os vizinhos junto.
- Do meio da partida em diante **a maré sobe**, cada vez mais depressa. Antes disso aparece uma linha laranja tracejada: é
  até onde a água vai estar quando esse mesmo Clawd jogar de novo. Quem estiver abaixo dela tem que subir.

**Contra um colega**: com o modo online ligado, **Chamar** na aba Guerra, ou menu rápido → **Colegas** → pessoa →
**Chamar para a Guerra de Clawds**. Ele tem 30 segundos para aceitar. Cada um joga na sua janelinha, no mesmo mapa.

- Aqui o jogo **não pausa**: recolhida, a tirinha conta quanto falta da sua vez.
- Sair no meio (Esc duas vezes, pausar o Clawd) conta como derrota e dá a vitória para o outro. Seis segundos sem conexão e a
  guerra acaba sem contar.
- Os dois precisam estar com a mesma versão do Clawd.

**Ranking e skins**: a aba **Jogar → Guerra** mostra as vitórias e derrotas de todo mundo que está online, e as vitórias liberam
[seis skins](#skins-).

![Aba Guerra: os mapas, o robô, os colegas e o ranking](docs/painel-guerra.png)

### Duelo 🎮 (vocês controlam)

Aqui quem luta é você, pelo teclado, num mini jogo de luta. Aparece um **ringue em cima da barra de
tarefas**, com cordas, barras de vida, barra de super, rounds e tempo, e os dois Clawds lutam dentro dele.

![Duelo](docs/duelo.gif)

- **Treinar luta** (menu rápido ou aba **Jogar → Duelo** do painel, funciona até sem rede): você contra um Clawd do
  computador, em **luta única**, **melhor de 3** ou **melhor de 5**. Bom para pegar o jeito.
- **Chamar para um duelo** (menu rápido → Colegas → pessoa, ou o botão **Duelo** nas abas Online e Duelo; escolha
  luta única, melhor de 3 ou melhor de 5): o colega
  recebe o convite já dizendo quantos rounds e, se aceitar, o ringue abre **nas duas telas ao mesmo
  tempo**. Cada um controla só o seu. Os dois veem exatamente a mesma luta: o PC de quem convidou roda o
  jogo e manda para o outro umas 60 vezes por segundo (na rede local o atraso é de poucos milissegundos).

#### Lutadores e cenários

Escolha em **Jogar → Duelo → Lutador e cenário**. Todos já vêm liberados, e a escolha não tem nada a ver com
o bichinho nem com a skin do seu Clawd: a cor continua a sua. As teclas são as mesmas para todos; muda o que sai.

![Os cinco lutadores e os golpes de cada um, nos quatro cenários](docs/duelo-lutadores.png)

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

![Escolha do lutador e do cenário no painel](docs/painel-duelo-lutadores.png)

#### Teclas e golpes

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

![Momentos do duelo](docs/duelo-momentos.png)

#### Skins 🏆

Vencer duelos e guerras (e fazer embaixadinhas) libera skins para o seu Clawd. Escolha no painel, aba **Clawd → Aparência**: as bloqueadas aparecem
com cadeado e quanto falta ("7 de 10 vitórias"). Os colegas veem a sua skin, na tela deles e no duelo.

| Skin | Como liberar |
| --- | --- |
| Faixa de lutador | vencer 5 treinos contra o computador |
| Óculos escuros | vencer 3 duelos contra colegas |
| Capa de herói | vencer 10 duelos |
| Aura de fogo | vencer 3 duelos seguidos |
| Moicano | fazer 15 embaixadinhas seguidas (veja em **Mexendo com ele**) |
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

**Visitar colegas sozinho** (desligado por padrão): a cada 10 a 20 minutos, se nenhum agente estiver
trabalhando e você não estiver mexendo nele, ele pula para a tela de um colega online sorteado.

Mais coisas:

- Com vários colegas online, a borda da direita manda para o próximo e a da esquerda para o anterior.
- **Chamar meu Clawd de volta** traz ele na hora. Ele também volta sozinho se o colega fechar o app,
  se ninguém receber o arremesso ou se um agente seu precisar de você.
- **Meu nome** muda o nome que aparece para os colegas (começa com o seu usuário do Windows).
- **Conectar por IP**: se o colega não aparecer (algumas redes bloqueiam os avisos), digite o IP dele
  (aparece na aba **Online** dele, embaixo do nome). Depois de digitar, o teste de conexão abre sozinho.
- Cada colega mostra o **tempo de resposta** ("14 ms") e quanto se perde no caminho, se perder.
- O seu Clawd nunca fica perdido: o PC do colega avisa a cada 2,5 s quais Clawds estão com ele. Se o
  seu sumir de lá (o colega abriu um jogo em tela cheia, fechou o app, o Wi-Fi caiu…), ele volta sozinho
  em poucos segundos. **Chamar meu Clawd de volta** também traz ele em no máximo 6 segundos.
- Usa a porta UDP 47474. Só funciona na mesma rede local, nada passa pela internet. Desligado por padrão.

### Não conecta? Testar conexão

Na aba **Online** (ou menu rápido → **Colegas** → **Testar conexão…**). Façam o teste **nos dois PCs**: o
problema pode estar em só um deles. Ele procura Clawds em cada IP da rede (acha até quando o roteador não
entrega os avisos gerais; em redes grandes, só nos 254 IPs mais perto), olha o firewall do Windows, dá ping
nos colegas e mostra o que achou com um código:

| Código | O que é | O que fazer |
| --- | --- | --- |
| E01 | A porta UDP 47474 já está em uso | Feche o outro Clawd ou programa, ou reinicie o PC |
| E02 | O Windows não deixou usar a porta | Reinicie o PC; veja o antivírus |
| E03 | O PC está sem rede ou sem IP | Conecte no mesmo Wi-Fi ou cabo do colega |
| E04 | O firewall está bloqueando o Clawd | **Liberar no firewall** |
| E05 | O firewall ainda não liberou o Clawd | **Liberar no firewall** |
| E06 | O Windows bloqueia todas as conexões de entrada | Desligue essa opção em Segurança do Windows → Firewall |
| E07 | A rede está marcada como pública (aviso) | Mude para rede privada, se for de confiança |
| E08 | O IP digitado é o deste PC | Use o IP do colega |
| E09 | O IP parece ser de outra rede | Entrem no mesmo Wi-Fi (rede de convidados, 4G e VPN separam) |
| E10 | Nenhum aparelho respondeu nesse IP | Confira o IP; o roteador pode estar isolando os aparelhos |
| E11 | O PC está lá, mas o Clawd não respondeu | No PC do colega: modo online, atualizar e liberar no firewall |
| E12 | O PC está lá, com o Clawd fechado | O colega precisa abrir o Clawd e ligar o modo online |
| E13 | Ninguém respondeu à busca | Conectem por IP e façam o teste nos dois PCs |
| E14 | O Windows recusou envios (aviso) | Desligue a VPN ou o antivírus por um instante |
| E15 | Conexão ruim com um colega (aviso) | Cheguem mais perto do roteador ou usem o cabo |

**Liberar no firewall** pede permissão de administrador e troca as regras de entrada deste `clawd.exe` por uma
só: UDP 47474, só da rede local. **Copiar** põe o relatório (com os IPs, os nomes e o que aconteceu) na área
de transferência, para mandar para quem for ajudar.

### Equipe e torneio 🏆

Com o modo online ligado, a aba **Online → Equipe** mostra o placar de todo mundo na rede: vitórias no duelo,
recorde de embaixadinhas e de cestas seguidas (🏆 para quem já ganhou torneio). Quando um colega bate
o seu recorde de embaixadinhas, o seu Clawd conta ("Ana bateu seu recorde de embaixadinhas: 18!").

**Torneio** (aba **Jogar → Duelo**, 4 ou 8 lutadores): mata-mata com os colegas online, completado com robôs
quando falta gente. As suas lutas são em melhor de 3: contra um colega, ele recebe o convite (se não
aceitar em 30 s, é **W.O.**); contra um robô, é um treino. As lutas entre os outros são sorteadas
(quem tem mais vitórias tem mais chance). Ganhou o torneio: título no placar e a skin **Campeão**.

### Assistir a um duelo 🍿

Se dois colegas estão duelando, aparece **Assistir** ao lado do nome na aba **Online → Equipe**. O ringue
abre na sua tela com a luta ao vivo (vinda do PC de quem convidou) e o seu Clawd pega a pipoca.
**Esc** no ringue ou **Parar de assistir** fecha. Quem está lutando vê "fulano está assistindo! 🍿".

## Agentes de IA

| Agente | O que o Clawd mostra |
| --- | --- |
| Claude Code | Vai para cima do terminal (ou do app Claude) e trabalha junto: computador para comandos e edições, lupa para leitura, telescópio para pesquisa na web, malabares para subagentes, prancheta para a lista de tarefas. Acena e chama quando o Claude precisa da sua permissão e comemora quando termina. |
| Cursor | Programa no computador enquanto o agente edita arquivos e comemora quando ele termina. |
| Codex | Comemora quando o Codex termina um turno. |

**Resumo do dia**: às 18h ele conta quanto o agente trabalhou hoje ("resumo do dia: o agente trabalhou
3h20, 7 tarefas, pediu permissão 4 vezes 📊"). O resumo também fica na aba **Sistema**.

### O que o "Conectar agentes" faz

- Copia o próprio Clawd para `%LOCALAPPDATA%\Clawd\clawd-hook.exe`, para os ganchos continuarem
  funcionando se você mover o `clawd.exe`.
- **Windows**: adiciona ganchos em `~\.claude\settings.json`, `~\.cursor\hooks.json` e o `notify` em
  `~\.codex\config.toml`, mas só para os agentes que estão instalados.
- **WSL**: em cada distro (menos as do Docker Desktop), cria `~/.clawd/clawd-hook.sh` e faz o mesmo nos
  arquivos de lá.
- Antes de mudar um arquivo, guarda uma cópia com o final `.clawd-backup`. Só mexe nas entradas marcadas
  com `clawd-hook`; o resto continua como estava.
- No Cursor, usa só ganchos que avisam (`afterFileEdit`, `stop`). Não mexe nos ganchos de permissão.
- No Codex, se você já tem um `notify`, ele não troca o seu.

O resumo aparece numa janelinha e fica salvo em `%LOCALAPPDATA%\Clawd\setup-log.txt`.
**Desconectar agentes** tira tudo de volta.

### Como os eventos chegam

Cada gancho grava um arquivo pequeno em `%LOCALAPPDATA%\Clawd\inbox` (no WSL, pelo caminho `/mnt/c/...`)
e sai na hora, em segundo plano, sem atrasar o agente. O Clawd lê e apaga esses arquivos. Não usa rede
nem abre portas, então o firewall e a rede do WSL não atrapalham.

O arquivo leva só o nome do evento, a sessão e a ferramenta: seus prompts, comandos e código não são
gravados. Com o Clawd fechado, o próximo gancho apaga os eventos com mais de uns 2 minutos, para nada acumular.

Para testar sem agente nenhum, no PowerShell:

```powershell
'{"hook_event_name":"Stop","session_id":"teste"}' | & "$env:LOCALAPPDATA\Clawd\clawd-hook.exe" hook claude
```

## Lançar uma versão

Crie uma release pelo GitHub (Releases › Draft a new release, com uma tag maior que a anterior, ex.: `1.5`)
e publique. O CI compila no Windows, grava esse número dentro do exe e anexa o `clawd.exe` na release em
uns minutos.

A cada build o CI também abre o `clawd.exe` no Windows por uns segundos (`tools/abrir_clawd.ps1`), confere se
ele ficou de pé, criou a janela e não gravou registro de erro, e guarda uma foto da tela no artefato
`clawd-aberto`. Se o Clawd cair, o build falha e o exe **não** vai para a release; se o problema for da máquina
do GitHub, sai só um aviso e o exe é anexado do mesmo jeito.

## Atualizar

No painel, aba **Sistema**, **Procurar** pergunta ao GitHub qual é a release mais nova. Se tiver uma, ele oferece
**Atualizar**: baixa o `clawd.exe` novo (uns 600 KB), troca o programa no lugar e abre de novo já
atualizado, sem precisar baixar nada pelo navegador. A pasta continua só com o `clawd.exe` (o antigo é
apagado), e se algo der errado no meio ele desfaz e continua na versão atual.

Uma vez por dia ele também confere sozinho e só avisa ("tem versão nova!"). Nunca baixa sem você mandar.
Antes de trocar, confere o SHA-256 do arquivo com o que o GitHub informa; se não bater, não instala.
Funciona a partir da versão 1.4.

## Fechou sozinho?

Se o Clawd cair por um erro dele, fica um registro pequeno em `%LOCALAPPDATA%\Clawd\erro.txt`. Quando você
abrir de novo, ele conta (uma vez só, e no modo silencioso não fala nada) e a aba **Sistema** mostra quando e onde
foi, com **Copiar**, para mandar para quem mexe no código, e **Limpar**. Sem erro nenhum, nada disso aparece.

O registro tem a data, a versão, a parte do código em que parou e o tipo do erro. **Não leva nada seu**: a
mensagem do erro só entra quando é um texto fixo do programa ou só tem números; nome de janela, recado, nome de
arquivo ou qualquer valor que estivesse na mão dele fica de fora. O arquivo não passa de 8 KB, e nada é enviado
para lugar nenhum. Se o Windows ou outro programa encerrar o Clawd à força, ou se a pilha acabar, pode não ficar
registro.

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
| `src/demo.rs`, `src/demo/invasao.rs`, `tools/demo_gif.py`, `tools/duel_gif.py`, `tools/panel_png.py`, `tools/sheet_png.py` | Gera os GIFs deste README a partir da simulação |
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

## Licença

MIT.
