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

**Gatinho**: no menu **Bichinho**, troque o Clawd por um gatinho. Ele faz tudo o que o Clawd faz
(as 49 animações, as brincadeiras, a batalha e o duelo), com orelhas, bigodes e um rabo que abana,
fica em pé quando ele está feliz, eriça de susto e se enrola quando ele dorme. Pega a cor do menu
**Cor** (laranja é gato laranja, claro) e toma leite em vez de café.

![O gatinho brincando de pega-pega e pedra-papel-tesoura com um Clawd azul](docs/gatinho.gif)

<details>
<summary>Todas as animações do gatinho</summary>

![As 49 animações do gatinho, uma em cada quadro](docs/gatinho-animacoes.gif)

</details>

<sub>As animações saem da própria simulação do app, num desktop de mentira
(`src/demo.rs` + `tools/demo_gif.py`; a folha do gatinho, `tools/sheet_gif.py`).</sub>

## Como usar

1. Na página **Releases**, abra a versão mais nova e baixe o `clawd.exe` em **Assets**
   (os "Source code" são o código-fonte, não o programa). Coloque numa pasta fixa,
   por exemplo `C:\Users\<você>\Apps\Clawd\`.
2. Abra o `clawd.exe`. O Clawd aparece em cima da barra de tarefas e ganha um ícone perto do relógio.
3. No menu do ícone (ou com o botão direito no Clawd), clique em
   **Conectar agentes (Claude Code, Cursor, Codex — Windows e WSL)**.
4. Abra uma sessão nova do agente.

Para ele abrir junto com o Windows, marque **Iniciar com o Windows** no mesmo menu.

### Mexendo com ele

- **Clique** para fazer carinho.
- **Arraste** para levar o Clawd para onde quiser. Solte em cima de uma janela e ele fica lá.
- **Arremesse**: arraste e solte com o mouse ainda em movimento. Quanto mais rápido, mais longe ele voa,
  quicando no chão e nas bordas da tela (de qualquer monitor).
- **Clique no balão** para fechar.
- **Botão direito** abre o menu: pausar, tamanho (até o **Troll**, gigante), cor, bichinho (Clawd ou gatinho), ficar parado, pular entre monitores, silencioso,
  chicote, reagir aos agentes, modo online, conectar e desconectar, sair.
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
- **Avisar reuniões do Teams**: ele lê o calendário da conta do Teams (o da sua empresa, pelo link
  de calendário publicado) e avisa 5 minutos antes e na hora da reunião. Se a reunião tiver link do
  Teams, clique no balão para entrar. Entende reuniões que se repetem, fuso horário, reunião
  remarcada e cancelada. O menu mostra as próximas.
  Para pegar o link: no Outlook na web da conta da empresa (outlook.office.com), Configurações →
  Calendário → Calendários compartilhados → Publicar um calendário ("Pode ver todos os detalhes") →
  copie o link ICS e cole no menu **Avisar reuniões do Teams**.
- **Chicote** (de brincadeira): o cursor vira um chicotinho em cima dele e o clique dá uma chicotada.
  Ele leva um susto, reclama ("ai! vou mais rápido!") e volta ao que fazia bem mais rápido por uns
  12 segundos, com risquinhos de velocidade.

Com mais de um monitor, de vez em quando ele dá um pulão para o monitor do lado. Dá para desligar em
**Pular entre monitores**.

Ele anda e pula mesmo com as animações do Windows desligadas. Se preferir ele quietinho num lugar,
marque **Ficar parado (sem andar nem pular)** no menu.

Quando você abre um terminal ou editor (Windows Terminal, app Claude, VS Code, Cursor…), ele pula para
cima dele, de preferência no que tem "Claude" no título, mesmo antes de conectar os agentes. Janelas maximizadas não têm espaço em
cima; nesse caso ele fica na barra de tarefas.

## Modo online (rede local)

Jogue o seu Clawd para o PC de um colega da mesma rede (Wi-Fi do escritório, casa…).

1. Os dois ligam **Modo online (rede local)** no menu. Na primeira vez o Windows pergunta sobre o
   firewall: clique em **Permitir** (rede privada).
2. Em alguns segundos o menu mostra **Online: nome do colega**.
3. **Arremesse** o seu Clawd com força para fora da borda da tela (a borda de fora, não a entre os seus
   monitores). Ele aparece voando na tela do colega, de outra cor e com o seu nome em cima.
4. Lá o colega pode fazer carinho, arrastar ou dar chicotadas. Depois de 1 a 2 minutos ele pula
   de volta e conta o que aconteceu ("Ana me deu 3 carinhos!").

O seu Clawd aparece para os colegas com a **cor**, o **tamanho** e o **bichinho** que você escolheu no
menu (sim, o Troll chega Troll na tela deles, e o gatinho chega gatinho).

Menu **Colegas**: todo mundo que está online (e os IPs adicionados à mão, mesmo offline). Em cada pessoa:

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
  **vai ver se está tudo bem**.

Jogue o visitante com força contra a borda da tela e ele volta voando para casa.

### Modo batalha ⚔

- **Desafiar para batalha** (menu Colegas → pessoa): o seu Clawd voa até a tela dela, luta contra o Clawd
  de lá e volta contando ("venci a batalha contra a Ana!" ou "perdi… revanche!").
- **Batalhar com o Clawd de… agora**: aparece quando o Clawd da pessoa está na sua tela.
- **Modo batalha** (menu): quando eles se encontram, às vezes brigam em vez de brincar.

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

### Duelo 🎮 (vocês controlam)

Aqui quem luta é você, pelo teclado. Aparece um **ringue em cima da barra de tarefas**, com cordas,
barras de vida, barra do especial e o tempo, e os dois Clawds lutam dentro dele.

- **Treinar luta contra o computador** (menu, funciona até sem rede): você contra um Clawd do
  computador. Bom para pegar o jeito das teclas.
- **Chamar para um duelo** (menu Colegas → pessoa): o colega recebe uma pergunta e, se aceitar, o
  ringue abre **nas duas telas ao mesmo tempo**. Cada um vê o seu Clawd e o do outro e controla só o
  seu. Os dois veem exatamente a mesma luta: o PC de quem convidou roda o jogo e manda para o outro
  umas 60 vezes por segundo (na rede local o atraso é de poucos milissegundos).

| Tecla | O quê |
| --- | --- |
| **A / D** (ou ← →) | andar |
| **W** (ou ↑, espaço) | pular (dá para pular o laser) |
| **S** (ou ↓), segurando | defender: leva só ¼ do dano de frente |
| **J** (ou Z) | soco: rápido, curto |
| **K** (ou X) | voadora: mais forte, alcança um pouco mais |
| **L** (ou C) | laser dos olhos: alcance maior, recarrega em 1,5 s |
| **I** (ou V) | especial (tornado): precisa da barra amarela cheia, que enche batendo e apanhando |
| **U** (ou B) | agarrar e arremessar: passa pela defesa, mas tem que estar colado e o outro no chão (pular escapa) |
| **Esc** | sair do duelo |

Cada um tem 100 de vida e a luta dura até 90 segundos. Acabando o tempo, ganha quem tem mais vida.
Depois do resultado o seu Clawd volta ao normal e conta como foi ("venci o duelo contra a Ana!").

As teclas só vão para o jogo enquanto o ringue está em primeiro plano. Se você clicar em outra janela,
o placar pede **"clique aqui para controlar o seu Clawd"**: clique no placar ou no seu Clawd e pronto.
Os dois PCs precisam estar com a versão nova do Clawd. Na versão antiga o convite não chega, e o seu
Clawd avisa.

**Visitar colegas sozinho** (desligado por padrão): a cada 10 a 20 minutos, se nenhum agente estiver
trabalhando e você não estiver mexendo nele, ele pula para a tela de um colega online sorteado.

Mais coisas:

- Com vários colegas online, a borda da direita manda para o próximo e a da esquerda para o anterior.
- **Chamar meu Clawd de volta** traz ele na hora. Ele também volta sozinho se o colega fechar o app,
  se ninguém receber o arremesso ou se um agente seu precisar de você.
- **Meu nome** muda o nome que aparece para os colegas (começa com o seu usuário do Windows).
- **Conectar por IP**: se o colega não aparecer (algumas redes bloqueiam os avisos), digite o IP dele
  (no PC dele: `ipconfig`, linha "Endereço IPv4" do Wi-Fi ou Ethernet).
- O seu Clawd nunca fica perdido: o PC do colega avisa a cada 2,5 s quais Clawds estão com ele. Se o
  seu sumir de lá (o colega abriu um jogo em tela cheia, fechou o app, o Wi-Fi caiu…), ele volta sozinho
  em poucos segundos. **Chamar meu Clawd de volta** também traz ele em no máximo 6 segundos.
- Usa a porta UDP 47474. Só funciona na mesma rede local, nada passa pela internet. Desligado por padrão.

## Agentes de IA

| Agente | O que o Clawd mostra |
| --- | --- |
| Claude Code | Vai para cima do terminal (ou do app Claude) e trabalha junto: computador para comandos e edições, lupa para leitura, telescópio para pesquisa na web, malabares para subagentes, prancheta para a lista de tarefas. Acena e chama quando o Claude precisa da sua permissão e comemora quando termina. |
| Cursor | Programa no computador enquanto o agente edita arquivos e comemora quando ele termina. |
| Codex | Comemora quando o Codex termina um turno. |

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

Para testar sem agente nenhum, no PowerShell:

```powershell
'{"hook_event_name":"Stop","session_id":"teste"}' | & "$env:LOCALAPPDATA\Clawd\clawd-hook.exe" hook claude
```

## Lançar uma versão

Crie uma release pelo GitHub (Releases › Draft a new release, com uma tag maior que a anterior, ex.: `1.5`)
e publique. O CI compila no Windows, grava esse número dentro do exe e anexa o `clawd.exe` na release em
uns minutos.

## Atualizar

No menu, **Procurar atualização** pergunta ao GitHub qual é a release mais nova. Se tiver uma, ele oferece
**Atualizar**: baixa o `clawd.exe` novo (uns 600 KB), troca o programa no lugar e abre de novo já
atualizado, sem precisar baixar nada pelo navegador. A pasta continua só com o `clawd.exe` (o antigo é
apagado), e se algo der errado no meio ele desfaz e continua na versão atual.

Uma vez por dia ele também confere sozinho e só avisa ("tem versão nova!"). Nunca baixa sem você mandar.
Funciona a partir da versão 1.4.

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
| `src/agenda.rs` | Reuniões do Teams pelo calendário publicado (.ics): repetições, fusos e avisos |
| `src/behavior.rs` | O que ele faz a seguir, por quanto tempo, o que fala, pulo e queda |
| `src/sim.rs` | O Clawd no desktop: chão, janelas, arrastar, reações aos agentes e a física entre os Clawds |
| `src/battle.rs` | Batalha automática pelas telas: golpes, fuga, perseguição, investida e arremesso |
| `src/play.rs` | Brincadeiras entre dois Clawds: pega-pega, pedra-papel-tesoura e pula-sela |
| `src/demo.rs`, `tools/demo_gif.py` | Gera os GIFs deste README a partir da simulação |
| `src/duel.rs` | Duelo controlado pelo teclado: golpes, defesa, vida, especial e o computador do treino |
| `src/ring.rs` | O ringue e o placar do duelo |
| `src/net.rs` | Modo online: colegas na rede, visitas, recados e as mensagens do duelo |
| `src/sprite.rs` | A pixel art e as 49 animações |
| `src/sprite/cat.rs` | O gatinho: o corpo dele (orelhas, bigodes, rabo) nas mesmas poses do Clawd |
| `src/render.rs` | Monta o quadro: sprite e balão de fala |
| `src/agents.rs` | Eventos dos agentes e o humor do Clawd |
| `src/inbox.rs` | Caixa de entrada dos eventos e o modo gancho |
| `src/setup.rs` | Edita os arquivos de configuração dos agentes |
| `src/win/` | Janela, bandeja, monitores, janelas abertas, WSL |

## Licença

MIT.
