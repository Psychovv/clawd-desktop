# O bichinho

[← voltar ao início](../../README.md)

## Gatinho 🐱

No painel (aba **Clawd → Aparência**), troque o Clawd por um gatinho. Ele faz tudo o que o Clawd faz
(as 67 animações, as brincadeiras, a batalha e o duelo), com orelhas, bigodes e um rabo que abana,
fica em pé quando ele está feliz, eriça de susto e se enrola quando ele dorme. Pega a **Cor**
escolhida (laranja é gato laranja, claro) e toma leite em vez de café.

![O gatinho brincando de pega-pega e pedra-papel-tesoura com um Clawd azul](../gatinho.gif)

<details>
<summary>Todas as animações do gatinho</summary>

![As 67 animações do gatinho, uma em cada quadro](../gatinho-animacoes.gif)

</details>

<sub>As animações saem da própria simulação do app, num desktop de mentira
(`src/demo.rs` + `tools/demo_gif.py`; a folha do gatinho, `tools/sheet_gif.py`).</sub>

## O painel e o menu rápido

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

![O painel do Clawd, aba Aparência: prévia do Clawd, bichinho, cor, tamanho e as skins](../painel-aparencia.png)

<details>
<summary>As outras abas</summary>

![Aba Comportamento](../painel-comportamento.png)
![Aba Lembretes](../painel-lembretes.png)
![Aba Conquistas](../painel-conquistas.png)
![Aba Online](../painel-online.png)
![Aba Equipe](../painel-equipe.png)
![Aba Duelo](../painel-duelo.png)
![Aba Sistema](../painel-sistema.png)

</details>

O painel é desenhado pelo próprio Clawd (o mesmo código que desenha ele e o ringue): não usa navegador
nem biblioteca de interface, então o `clawd.exe` continua pequeno. A janela só existe enquanto está aberta.

## Mexendo com ele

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

## Humor e cuidado 🍪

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

## Cesta de basquete 🏀

**Cesta de basquete** (painel, aba **Diversão**) põe uma cesta na tela. Arremesse o Clawd lá dentro:
passou pelo aro de cima para baixo, é **cesta**. As cestas seguidas aparecem no placar da tabela;
arremesso que não entra zera a sequência. O recorde fica salvo no painel, junto do total. Arraste a
cesta para onde quiser (ela fica onde você soltar).

## Ele presta atenção em você 👀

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

## Coleção 🪙

De vez em quando (a cada meia hora, mais ou menos, com você no PC) cai uma **coisinha** pela tela,
às vezes em cima de uma janela: moeda, folha, pedrinha, concha, botão, pena, estrela, chave e, bem
raros, o **trevo de 4 folhas** e o **diamante**. Ele vai lá, pega e guarda. O gatinho, se está em cima
da janela, primeiro derruba a coisa lá embaixo. A coleção aparece no painel, aba **Diversão → Coleção**.

## Castelinho 🏰 e passarinho 🐦

**Castelinho** (ligado por padrão; painel, aba **Diversão**): no canto esquerdo da tela, ao longo do
dia ele vai lá de vez em quando e põe **mais um bloco** (são 12, com portão e bandeirinha no fim).
Arremesse o Clawd em cima e o castelo **desaba** ("meu castelo!!! 😭"). Todo dia recomeça do zero.

De vez em quando (a cada meia hora ou uma hora) um **passarinho** vem voando e **pousa na cabeça
dele**, pia de vez em quando e vai embora depois de um tempinho. Se ele pular, for pego ou você clicar
no passarinho, ele voa na hora.

## Modo troll 😈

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

## Invasão 👾

Umas criaturinhas sobem pelas janelas e o Clawd luta com elas. **Clique nelas para ajudar.** Para chamar uma, painel, aba
**Diversão**, botão **Começar**. A chave **Invasões de surpresa** (**desligada por padrão**) sorteia uma a cada 1 ou 2 horas.

![Uma invasão: uma gosma escala a janela, um mascarado foge com uma coisinha da coleção e o Rei Grude cai pulando](../invasao.gif)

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

## Conquistas 🏅

Vinte e quatro medalhas pelas coisas que vocês fazem juntos: primeiro carinho, 100 carinhos, arremessar 10
vezes, 10 recados, 10 visitas, 20 biscoitos, primeiro duelo, 50 vitórias, 15 embaixadinhas, 5 cestas
seguidas, coleção completa, castelinho pronto, campeão de torneio, melhores amigos, 10 pomodoros, guerras vencidas,
os três chefões da Guerra, derrubar o Rei Grude, 9 ondas numa invasão…
Quando ganha uma, ele avisa ("🏅 conquista: 🚀 Lá vai ele!"). Veja todas no painel, aba **Diversão → Conquistas**.

## Sons 🔊

**Desligados por padrão** (painel, aba **Clawd → Comportamento**). Ligados, tocam barulhinhos curtos: cada
toque da embaixadinha (mais agudo a cada toque), cesta, golpe no duelo e na invasão e recorde batido. Os sons são
gerados pelo próprio Clawd, sem arquivos.

## Modo foco 🍅

No painel, aba **Lembretes**, **Começar**: 25 minutos em que ele fica quietinho trabalhando junto (no
computador ou lendo), sem balões nem travessuras. Depois chama para a pausa ("pausa! ☕ 5
minutinhos") e, 5 minutos depois, para voltar. **Parar** desliga quando quiser.

## Datas comemorativas 🎄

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
