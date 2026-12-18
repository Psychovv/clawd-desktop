//! Brincadeiras entre dois Clawds (quando se encontram no modo online): pega-pega pelas telas,
//! pedra-papel-tesoura, pula-sela, bolinha, embaixadinha em dupla, esconde-esconde, cabo de
//! guerra, corrida, siga o mestre, conversinha e presente. E a torre, com três. Como a batalha, o `Play` comanda os dois enquanto dura;
//! entre um passo e outro eles ficam parados normais (`set_script`).

use crate::behavior::{self, Action};
use crate::rng::Rng;
use crate::sim::{self, Desktop, Sim};

/// Quanto dura o pega-pega.
const TAG_MS: u64 = 30_000;
/// Quem foi pego conta antes de sair correndo atrás.
const COUNT_MS: u64 = 1300;
/// Até quanto tempo esperar os dois ficarem em posição.
const APPROACH_MS: u64 = 7000;
/// Segurança: nenhuma brincadeira passa disso.
const MAX_MS: u64 = 60_000;
const LEAPS: u32 = 6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Game {
    /// Pega-pega: um corre atrás, o outro foge (para outros monitores, para cima das janelas…).
    Tag,
    /// Pedra, papel e tesoura (melhor de três).
    Rps,
    /// Pula-sela: um agacha e o outro pula por cima, revezando, pelo chão afora.
    Leapfrog,
    /// Bolinha: chutam um para o outro, às vezes de cabeça.
    Ball,
    /// Embaixadinha em dupla: a bola não pode cair, com contador.
    Juggle,
    /// Esconde-esconde: um conta e o outro se esconde atrás de uma janela ou na borda da tela.
    Hide,
    /// Cabo de guerra.
    Tug,
    /// Corrida até a borda da tela.
    Race,
    /// Siga o mestre: um faz a pose, o outro imita (e às vezes erra).
    Mimic,
    /// Conversinha de 3 ou 4 falas (até fofocando dos donos).
    Talk,
    /// Presente: um vai buscar um café para o outro.
    Gift,
}

impl Game {
    pub const ALL: [Game; 11] =
        [Game::Tag, Game::Rps, Game::Leapfrog, Game::Ball, Game::Juggle, Game::Hide, Game::Tug, Game::Race, Game::Mimic, Game::Talk, Game::Gift];

    /// Distância de meio a meio que os dois querem antes de começar (em larguras de Clawd).
    fn spacing(self) -> f32 {
        match self {
            Game::Ball => 3.4,
            Game::Juggle => 1.8,
            Game::Tug => 1.3,
            Game::Mimic => 1.6,
            Game::Talk => 1.4,
            Game::Rps => 1.2,
            Game::Race => 0.0,
            _ => 1.1,
        }
    }
}

/// Embaixadinha em dupla e bolinha: a bola fazendo um arco de um até o outro.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Arc {
    from: (f32, f32),
    to: (f32, f32),
    t0: u64,
    ms: u64,
    lift: f32,
}

impl Arc {
    fn at(&self, now: u64) -> (f32, f32) {
        let p = (now.saturating_sub(self.t0) as f32 / self.ms.max(1) as f32).clamp(0.0, 1.0);
        let x = self.from.0 + (self.to.0 - self.from.0) * p;
        let y = self.from.1 + (self.to.1 - self.from.1) * p - self.lift * 4.0 * p * (1.0 - p);
        (x, y)
    }

    fn end(&self) -> u64 {
        self.t0 + self.ms
    }
}

/// Siga o mestre: as poses que dá para imitar.
const POSES: [Action; 8] = [Action::Wave, Action::Jump, Action::Dance, Action::Duck, Action::Celebrate, Action::Workout, Action::Taunt, Action::Meditate];

/// Conversinhas: quem fala (0 = quem chamou) e o quê. `{a}` e `{b}` viram o nome dos donos.
const TALKS: [&[(usize, &str)]; 8] = [
    &[(0, "o {a} programou o dia todo hoje"), (1, "o {b} tomou uns 5 cafés…"), (0, "humanos… 🙄"), (1, "pois é")],
    &[(0, "viu o deploy de ontem?"), (1, "nem me fala 😱"), (0, "o {a} subiu na sexta à tarde"), (1, "clássico!")],
    &[(0, "qual teu lanche favorito?"), (1, "biscoito, claro 🍪"), (0, "sabia!")],
    &[(0, "o {b} faz carinho em você?"), (1, "todo dia! 💛"), (0, "o {a} me arremessa 😤"), (1, "kkkkk")],
    &[(0, "muita reunião hoje, né?"), (1, "podia ser um e-mail"), (0, "exatamente!")],
    &[(0, "bora dar um rolê pelas janelas?"), (1, "depois do almoço!"), (0, "fechado 🤝")],
    &[(0, "o {b} já fechou as 40 abas?"), (1, "fechou nada, abriu mais 10"), (0, "😂")],
    &[(0, "sabia que eu sei pular entre monitores?"), (1, "eu também!"), (0, "…tá bom então"), (1, "hehe")],
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// Indo um até o outro.
    Approach { until: u64 },
    /// Pega-pega: quem está com ele conta.
    Count { until: u64 },
    Chase,
    /// Pedra-papel-tesoura: as mãos balançando, e o resultado.
    Shake { until: u64 },
    /// Uma pausa entre um passo e outro (pula-sela: o pulo em andamento; pedra-papel-tesoura:
    /// antes da próxima rodada).
    Hop { until: u64 },
    /// Acabou: comemoram e liberam.
    Done { until: u64 },
    /// Brincadeiras novas: o próximo passo (`step`) vem em `until`.
    Go { until: u64 },
    /// Bola no ar, indo até quem recebe (`it`).
    Pass,
}

pub struct Play {
    pub game: Game,
    phase: Phase,
    rng: Rng,
    started: u64,
    /// Pega-pega: quem está com ele. Pula-sela: quem pula agora.
    it: usize,
    /// Pedra-papel-tesoura: vitórias de cada um e rodadas jogadas.
    pub score: [u32; 2],
    rounds: u32,
    /// Pula-sela: pulos dados e para que lado vão.
    leaps: u32,
    dir: f32,
    /// Pega-pega: quantas vezes alguém foi pego.
    pub tags: u32,
    /// Pega-pega: quantas vezes alguém fugiu pulando (para outro monitor ou uma janela).
    pub hops: u32,
    next: u64,
    /// Nome (primeiro) dos donos de cada um.
    names: (String, String),
    /// Passo da brincadeira nova.
    step: u32,
    /// Bola: o arco de agora, se ela caiu e se o próximo toque é de cabeça.
    arc: Option<Arc>,
    missed: bool,
    header: bool,
    /// Já começou o chute (ou cabeceio) da bola que está chegando.
    swung: bool,
    /// Bolinha: passes; embaixadinha: toques; siga o mestre: acertos.
    pub count: u32,
    /// Recorde da embaixadinha em dupla (o app põe antes; para a fala).
    pub record: u32,
    /// Até quantos passes (bolinha) ou rodadas.
    goal: u32,
    /// Esconde-esconde: onde o outro está; corrida: a linha de chegada; cabo de guerra: a corda
    /// (-1 a 1, positivo puxando para quem chamou).
    target: f32,
    /// Corrida: quem já chegou, quem vai tropeçar e quem ganhou.
    arrived: [bool; 2],
    trip: Option<usize>,
    pub winner: Option<usize>,
    /// Cabo de guerra: força de cada um. Siga o mestre: a pose da rodada.
    strength: [f32; 2],
    pose: Action,
    /// Esconde-esconde: vai olhar num lugar errado antes.
    fake: bool,
    /// Corrida: de onde saíram.
    from: f32,
}

/// Primeiro nome, curtinho.
fn first(name: &str) -> String {
    let f = name.split_whitespace().next().unwrap_or(name);
    let f: String = f.chars().take(14).collect();
    if f.is_empty() {
        "dono".into()
    } else {
        f
    }
}

fn pair<'a>(a: &'a mut Sim, b: &'a mut Sim, i: usize) -> (&'a mut Sim, &'a mut Sim) {
    if i == 0 {
        (a, b)
    } else {
        (b, a)
    }
}

fn width(a: &Sim, b: &Sim) -> f32 {
    (a.size().0 + b.size().0) / 2.0
}

/// Distância de meio a meio, em larguras de Clawd. Em chãos diferentes: infinita.
fn gap(a: &Sim, b: &Sim, d: &impl Desktop) -> f32 {
    if !sim::same_floor(a, b, d) {
        return f32::INFINITY;
    }
    (a.center() - b.center()).abs() / width(a, b)
}

fn face(a: &mut Sim, b: &mut Sim) {
    let a_left = a.center() <= b.center();
    a.facing = if a_left { 1 } else { -1 };
    b.facing = -a.facing;
}

impl Play {
    /// Começa a brincadeira: `a` é quem chamou.
    pub fn start(game: Game, a: &mut Sim, b: &mut Sim, d: &impl Desktop, names: (&str, &str), seed: u64, now: u64) -> Play {
        for s in [&mut *a, &mut *b] {
            s.set_script(true, Action::Idle, now);
        }
        let mut play = Play {
            game,
            phase: Phase::Approach { until: now + APPROACH_MS },
            rng: Rng::new(seed),
            started: now,
            it: 0,
            score: [0; 2],
            rounds: 0,
            leaps: 0,
            dir: 1.0,
            tags: 0,
            hops: 0,
            next: 0,
            names: (first(names.0), first(names.1)),
            step: 0,
            arc: None,
            missed: false,
            header: false,
            swung: false,
            count: 0,
            record: 0,
            goal: 0,
            target: 0.0,
            arrived: [false; 2],
            trip: None,
            winner: None,
            strength: [1.0; 2],
            pose: Action::Wave,
            fake: false,
            from: 0.0,
        };
        match game {
            Game::Tag => {
                // quem chamou está com ele: o outro sai correndo
                a.chat(&format!("pega-pega! tá comigo, {}!", names.1), now);
                b.chat("não me pega!", now);
                play.hops += b.escape(a, d, now) as u32;
                a.act(Action::Taunt, now);
                play.phase = Phase::Count { until: now + COUNT_MS + 600 };
            }
            Game::Hide | Game::Gift => {
                play.phase = Phase::Go { until: now };
            }
            Game::Race => {
                // os dois na mesma linha, virados para a borda mais longe
                let (w, _) = a.size();
                let work = d.work_area(a.center(), a.feet - 1.0);
                let mid = ((a.center() + b.center()) / 2.0).clamp(work.left + w * 2.0, work.right - w * 2.0);
                let dir: i8 = if work.right - mid >= mid - work.left { 1 } else { -1 };
                play.dir = dir as f32;
                play.target = if dir > 0 { work.right - w } else { work.left };
                a.approach(d, mid - w / 2.0, dir, Action::Idle, Some(format!("aposta corrida, {}? 🏁", names.1)), now);
                b.approach(d, mid - b.size().0 / 2.0, dir, Action::Idle, Some("bora!".into()), now);
            }
            _ => {
                let (w, _) = a.size();
                let mid = (a.center() + b.center()) / 2.0;
                let a_left = a.center() <= b.center();
                let half = w * game.spacing() / 2.0;
                let (ca, cb) = if a_left { (mid - half, mid + half) } else { (mid + half, mid - half) };
                let (fa, fb) = if a_left { (1, -1) } else { (-1, 1) };
                let line = match game {
                    Game::Rps => Some(format!("pedra, papel e tesoura, {}?", names.1)),
                    Game::Leapfrog => Some(format!("pula-sela, {}?", names.1)),
                    Game::Ball => Some(format!("bora bater uma bolinha, {}? ⚽", names.1)),
                    Game::Juggle => Some(format!("embaixadinha em dupla, {}?", names.1)),
                    Game::Tug => Some(format!("cabo de guerra, {}! 💪", names.1)),
                    Game::Mimic => Some(format!("siga o mestre, {}!", names.1)),
                    _ => None,
                };
                let reply = line.as_ref().map(|_| "bora!".to_string());
                a.approach(d, ca - w / 2.0, fa, Action::Idle, line, now);
                b.approach(d, cb - b.size().0 / 2.0, fb, Action::Idle, reply, now);
            }
        }
        play
    }

    /// Onde a bola está agora (meio, em pixels de tela), quando a brincadeira tem bola.
    pub fn ball(&self, now: u64) -> Option<(f32, f32)> {
        self.arc.map(|arc| arc.at(now))
    }

    /// Para (um sumiu, alguém pegou com o mouse, começou uma batalha…).
    pub fn stop(a: &mut Sim, b: &mut Sim, now: u64) {
        a.set_script(false, Action::Idle, now);
        b.set_script(false, Action::Idle, now);
    }

    /// Um quadro. Devolve `true` quando acabou (e os dois já voltaram ao normal).
    pub fn tick(&mut self, a: &mut Sim, b: &mut Sim, d: &impl Desktop, now: u64) -> bool {
        if a.is_away() || b.is_away() || a.dragging() || b.dragging() || now >= self.started + MAX_MS {
            Self::stop(a, b, now);
            return true;
        }
        match self.phase {
            Phase::Done { until } => {
                if now >= until {
                    Self::stop(a, b, now);
                    return true;
                }
            }
            Phase::Approach { until } => {
                let want = self.game.spacing();
                let ready = a.settled() && b.settled() && gap(a, b, d) < want + 0.5;
                if ready || now >= until {
                    if gap(a, b, d) > want + 1.4 {
                        // não deu para chegar perto (chãos diferentes…): fica para outra vez
                        Self::stop(a, b, now);
                        return true;
                    }
                    if self.game != Game::Race {
                        face(a, b);
                    }
                    match self.game {
                        Game::Rps => self.shake(a, b, now),
                        Game::Leapfrog => self.leap_start(a, b, d, now),
                        _ => {
                            self.phase = Phase::Go { until: now };
                        }
                    }
                }
            }
            Phase::Go { until } => {
                if now >= until {
                    self.advance(a, b, d, now);
                }
            }
            Phase::Pass => self.pass(a, b, d, now),
            Phase::Count { until } => {
                if now >= until {
                    let (it, _) = pair(a, b, self.it);
                    it.chat(if self.rng.chance(0.5) { "lá vou eu!" } else { "3… 2… 1… já!" }, now);
                    self.phase = Phase::Chase;
                    self.next = now;
                }
            }
            Phase::Chase => self.chase(a, b, d, now),
            Phase::Shake { until } => {
                if now >= until {
                    self.reveal(a, b, now);
                }
            }
            Phase::Hop { until } => {
                if now >= until && a.settled() && b.settled() {
                    self.leap_next(a, b, d, now);
                }
            }
        }
        false
    }

    fn done(&mut self, now: u64, ms: u64) {
        self.phase = Phase::Done { until: now + ms };
    }

    /* ---------- Pega-pega ---------- */

    fn chase(&mut self, a: &mut Sim, b: &mut Sim, d: &impl Desktop, now: u64) {
        let caught = gap(a, b, d) <= 1.1;
        let (it, run) = pair(a, b, self.it);
        if now >= self.started + TAG_MS && it.settled() && run.settled() {
            it.act(Action::Celebrate, now);
            run.act(Action::Celebrate, now);
            it.chat("cansei! hahaha", now);
            run.chat("foi divertido!", now);
            self.done(now, 2200);
            return;
        }
        if caught && !behavior::airborne(it.action()) && !behavior::airborne(run.action()) {
            // pegou! agora é o outro que corre atrás
            it.chat("tá com você!", now);
            run.act(Action::Taunt, now);
            run.chat(if self.rng.chance(0.5) { "ahh, não!" } else { "agora você vai ver!" }, now);
            self.hops += it.escape(run, d, now) as u32;
            self.it = 1 - self.it;
            self.tags += 1;
            self.phase = Phase::Count { until: now + COUNT_MS };
            return;
        }
        if now < self.next || !it.settled() {
            return;
        }
        // quem foge, parado e com o outro chegando perto, foge de novo
        let near = gap(it, run, d) < 3.0;
        if run.settled() && near && self.rng.chance(0.6) {
            self.hops += run.escape(it, d, now) as u32;
            if self.rng.chance(0.4) {
                run.chat("não me pega!", now);
            }
        }
        it.chase(run, d, now);
        if self.rng.chance(0.25) {
            it.chat("vou te pegar!", now);
        }
        self.next = now + 250;
    }

    /* ---------- Pedra, papel e tesoura ---------- */

    fn shake(&mut self, a: &mut Sim, b: &mut Sim, now: u64) {
        const HANDS: [Action; 3] = [Action::Rock, Action::Paper, Action::Scissors];
        let pick = |rng: &mut Rng| HANDS[((rng.next() * 3.0) as usize).min(2)];
        a.act(pick(&mut self.rng), now);
        b.act(pick(&mut self.rng), now);
        if self.rounds == 0 {
            a.chat("pedra, papel, tesoura!", now);
        } else if self.rng.chance(0.5) {
            b.chat("jo-ken-pô!", now);
        }
        self.rounds += 1;
        // as mãos aparecem depois do balanço; o resultado sai um pouco depois
        self.phase = Phase::Shake { until: now + behavior::RPS_SHAKE_MS + 700 };
    }

    fn reveal(&mut self, a: &mut Sim, b: &mut Sim, now: u64) {
        match behavior::rps_winner(a.action(), b.action()) {
            None => {
                a.chat("empate! de novo!", now);
            }
            Some(first) => {
                let w = if first { 0 } else { 1 };
                self.score[w] += 1;
                let (win, lose) = pair(a, b, w);
                win.chat(if self.score[w] >= 2 { "ganhei!!" } else { "ponto meu!" }, now);
                if self.score[w] >= 2 {
                    win.act(Action::Celebrate, now);
                    lose.act(Action::Look, now);
                    lose.chat("revanche depois!", now);
                    self.done(now, 2200);
                    return;
                }
            }
        }
        if self.rounds >= 5 {
            a.act(Action::Wave, now);
            b.act(Action::Wave, now);
            a.chat("ninguém ganha hoje!", now);
            self.done(now, 1800);
            return;
        }
        self.phase = Phase::Hop { until: now + 900 };
    }

    /* ---------- Pula-sela ---------- */

    /// Vão para o lado com mais espaço; quem está atrás pula primeiro.
    fn leap_start(&mut self, a: &mut Sim, b: &mut Sim, d: &impl Desktop, now: u64) {
        let work = d.work_area(a.center(), a.feet - 1.0);
        let mid = (a.center() + b.center()) / 2.0;
        self.dir = if work.right - mid >= mid - work.left { 1.0 } else { -1.0 };
        // atrás = do lado oposto ao que vão
        self.it = if (a.center() - b.center()) * self.dir < 0.0 { 0 } else { 1 };
        self.leaps = 0;
        self.leap_next(a, b, d, now);
    }

    fn leap_next(&mut self, a: &mut Sim, b: &mut Sim, d: &impl Desktop, now: u64) {
        if self.game == Game::Rps {
            self.shake(a, b, now);
            return;
        }
        if self.leaps >= LEAPS || gap(a, b, d) > 2.0 {
            a.act(Action::Celebrate, now);
            b.act(Action::Celebrate, now);
            a.chat(if self.leaps >= LEAPS { "eeeba!" } else { "ops, cansei" }, now);
            self.done(now, 2000);
            return;
        }
        let (jumper, base) = pair(a, b, self.it);
        let w = width(jumper, base);
        // sem espaço do outro lado: virando para voltar
        let work = d.work_area(base.center(), base.feet - 1.0);
        let land = base.center() + self.dir * w * 0.95;
        if land - w / 2.0 < work.left || land + w / 2.0 > work.right {
            self.dir = -self.dir;
            self.it = 1 - self.it;
            let (jumper, base) = pair(a, b, self.it);
            jumper.chat("volta!", now);
            jumper.facing = self.dir as i8;
            base.facing = self.dir as i8;
            self.phase = Phase::Hop { until: now + 400 };
            return;
        }
        base.facing = self.dir as i8;
        base.act(Action::Duck, now);
        jumper.leapfrog(base, now);
        self.leaps += 1;
        self.it = 1 - self.it;
        self.phase = Phase::Hop { until: now + 650 };
    }
}

/* ---------- Brincadeiras novas ---------- */

impl Play {
    fn wait(&mut self, now: u64, ms: u64) {
        self.phase = Phase::Go { until: now + ms };
    }

    fn line(&self, text: &str) -> String {
        text.replace("{a}", &self.names.0).replace("{b}", &self.names.1)
    }

    /// O próximo passo das brincadeiras novas.
    fn advance(&mut self, a: &mut Sim, b: &mut Sim, d: &impl Desktop, now: u64) {
        let step = self.step;
        self.step += 1;
        match self.game {
            Game::Ball | Game::Juggle => self.kick_off(a, b, now),
            Game::Tug => self.tug(a, b, d, now, step),
            Game::Race => self.race(a, b, d, now, step),
            Game::Mimic => self.mimic(a, b, now, step),
            Game::Talk => self.talk(a, b, now, step),
            Game::Gift => self.gift(a, b, d, now, step),
            Game::Hide => self.hide(a, b, d, now, step),
            _ => self.done(now, 500),
        }
    }

    /* ----- Bolinha e embaixadinha em dupla ----- */

    /// Onde a bola encosta em `s` (no pé, no joelho ou na cabeça).
    fn contact(s: &Sim, header: bool, knee: bool) -> (f32, f32) {
        let (w, h) = s.size();
        let x = s.center() + s.facing as f32 * w * 0.42;
        let y = if header {
            s.feet - h * 0.98
        } else if knee {
            s.feet - h * 0.35
        } else {
            s.feet - h * 0.1
        };
        (x, y)
    }

    fn kick_off(&mut self, a: &mut Sim, b: &mut Sim, now: u64) {
        self.goal = if self.game == Game::Ball { 8 + (self.rng.next() * 7.0) as u32 } else { 40 };
        self.it = 0;
        a.act(Action::Kick, now);
        if self.game == Game::Juggle {
            a.chat("valendo! não deixa cair!", now);
        }
        // o chute sai no meio do golpe
        let from = Self::contact(a, false, self.game == Game::Juggle);
        self.launch(from, b, now + behavior::KICK_MS / 2);
    }

    /// Joga a bola de `from` até quem recebe (`to`); sorteia se ele vai de cabeça.
    fn launch(&mut self, from: (f32, f32), to: &Sim, t0: u64) {
        let (_, h) = to.size();
        let juggle = self.game == Game::Juggle;
        self.header = self.count > 0 && self.rng.chance(if juggle { 0.45 } else { 0.25 });
        let dest = Self::contact(to, self.header, juggle);
        let lift = h * if juggle { 1.3 + self.rng.next() * 0.5 } else if self.header { 0.5 } else { 0.4 + self.rng.next() * 0.8 };
        let dist = (dest.0 - from.0).abs();
        let ms = (700.0 + dist * 1.4 + lift * 1.5).min(2200.0) as u64;
        self.arc = Some(Arc { from, to: dest, t0, ms, lift });
        self.swung = false;
        self.it = 1 - self.it;
        self.phase = Phase::Pass;
    }

    fn pass(&mut self, a: &mut Sim, b: &mut Sim, d: &impl Desktop, now: u64) {
        let Some(arc) = self.arc else {
            self.done(now, 300);
            return;
        };
        if self.missed {
            // caiu: espera rolar até parar e acaba
            if now >= arc.end() {
                self.done(now, 1600);
            }
            return;
        }
        let juggle = self.game == Game::Juggle;
        let miss = if juggle { 0.04 + 0.012 * self.count as f32 } else { 0.06 + 0.02 * self.count.saturating_sub(3) as f32 };
        let it = self.it;
        let header = self.header;
        let count = self.count;
        let (who, other) = pair(a, b, it);
        // começa o movimento um pouquinho antes da bola chegar
        let lead = if header { 250 } else { behavior::KICK_MS / 2 };
        if !self.swung && now + lead >= arc.end() {
            self.swung = true;
            if self.rng.chance(miss.min(0.6)) {
                // errou: a bola passa e cai lá atrás
                self.missed = true;
                let (w, h) = who.size();
                let work = d.work_area(who.center(), who.feet - 1.0);
                let back = (who.center() - who.facing as f32 * w * 2.6).clamp(work.left + 8.0, work.right - 8.0);
                let from = arc.at(arc.end());
                self.arc = Some(Arc { from, to: (back, who.feet - h * 0.08), t0: arc.end(), ms: 700, lift: h * 0.25 });
                who.act(Action::Ouch, now);
                if juggle {
                    if count > self.record && count >= 3 {
                        who.chat(&format!("caiu… mas é recorde da dupla: {count}! 🏆"), now);
                        other.act(Action::Celebrate, now);
                    } else {
                        who.chat(&format!("caiu! {count} na dupla"), now);
                        other.chat(if count >= 10 { "foi bonito!" } else { "de novo depois!" }, now);
                    }
                } else {
                    who.chat("ops! 😅", now);
                    other.chat(if count >= 6 { "quase!" } else { "kkkk" }, now);
                }
                return;
            }
            who.act(if header { Action::Jump } else { Action::Kick }, now);
        }
        if now < arc.end() {
            return;
        }
        self.count += 1;
        let n = self.count;
        let (who, other) = pair(a, b, it);
        if juggle {
            let line = match n {
                5 => "5! 🔥".to_string(),
                10 => "10!! craques!".to_string(),
                20 => "20!!! seleção!".to_string(),
                _ => format!("{n}!"),
            };
            who.chat(&line, now);
        } else if header && self.rng.chance(0.5) {
            who.chat("de cabeça! ⚽", now);
        }
        if n >= self.goal {
            // fim: quem pegou segura a bola e comemoram
            self.arc = None;
            who.act(Action::Celebrate, now);
            other.act(Action::Celebrate, now);
            let line = self.line(if juggle { "{n} sem deixar cair! 🏆" } else { "boa, {b}! ⚽" }).replace("{n}", &n.to_string());
            pair(a, b, 0).0.chat(&line, now);
            self.done(now, 2200);
            return;
        }
        let from = Self::contact(pair(a, b, it).0, header, juggle);
        let (_, other) = pair(a, b, it);
        self.launch(from, other, now);
    }

    /* ----- Cabo de guerra ----- */

    fn tug(&mut self, a: &mut Sim, b: &mut Sim, d: &impl Desktop, now: u64, step: u32) {
        if step == 0 {
            self.strength = [0.7 + self.rng.next() * 0.6, 0.7 + self.rng.next() * 0.6];
            self.target = 0.0;
            a.chat("puxa! 💪", now);
        }
        for s in [&mut *a, &mut *b] {
            if s.action() != Action::Tug {
                s.act(Action::Tug, now);
            }
        }
        // cada um puxa um pouco; a corda anda para quem puxou mais
        let pull = (self.strength[0] * self.rng.next() - self.strength[1] * self.rng.next()) * 0.24;
        self.target += pull;
        let (w, _) = a.size();
        let dx = -(a.facing as f32) * pull * w * 0.3;
        let work = d.work_area(a.center(), a.feet - 1.0);
        let fits = |s: &Sim| s.x + dx >= work.left && s.x + s.size().0 + dx <= work.right;
        if fits(a) && fits(b) {
            a.x += dx;
            b.x += dx;
        }
        if self.rng.chance(0.08) {
            let lines = ["uuuh!", "força!", "não vou soltar!", "segura!"];
            let who = if self.rng.chance(0.5) { &mut *a } else { &mut *b };
            who.chat(lines[((self.rng.next() * 4.0) as usize).min(3)], now);
        }
        if self.target.abs() >= 1.0 {
            let w = if self.target > 0.0 { 0 } else { 1 };
            self.winner = Some(w);
            let (win, lose) = pair(a, b, w);
            win.act(Action::Celebrate, now);
            win.chat("ganhei! 💪", now);
            lose.act(Action::Trip, now);
            lose.chat("revanche!", now);
            self.done(now, 2400);
            return;
        }
        if step > 70 {
            a.act(Action::Dizzy, now);
            b.act(Action::Dizzy, now);
            a.chat("empate… cansei 😮‍💨", now);
            self.done(now, 2000);
            return;
        }
        self.wait(now, 220);
    }

    /* ----- Corrida ----- */

    fn race(&mut self, a: &mut Sim, b: &mut Sim, d: &impl Desktop, now: u64, step: u32) {
        let finish = self.target;
        let dir = self.dir as i8;
        match step {
            0 => {
                self.from = a.x;
                a.facing = dir;
                b.facing = dir;
                a.ghost(now + 30_000);
                b.ghost(now + 30_000);
                a.chat("3…", now);
                self.wait(now, 750);
            }
            1 => {
                a.chat("2…", now);
                self.wait(now, 750);
            }
            2 => {
                a.chat("1…", now);
                self.wait(now, 750);
            }
            3 => {
                // quem sai primeiro: um reage na hora, o outro um pouco depois
                self.it = if self.rng.chance(0.5) { 0 } else { 1 };
                a.chat("já! 🏁", now);
                let (first, _) = pair(a, b, self.it);
                first.run_to(d, finish, dir, Action::Idle, None, now);
                self.trip = self.rng.chance(0.4).then_some(self.it);
                let delay = 100 + (self.rng.next() * 450.0) as u64;
                self.wait(now, delay);
            }
            4 => {
                let (_, second) = pair(a, b, self.it);
                second.run_to(d, finish, dir, Action::Idle, None, now);
                self.wait(now, 80);
            }
            _ => {
                let half = (self.from + finish) / 2.0;
                for i in 0..2 {
                    let (s, _) = pair(a, b, i);
                    if self.arrived[i] {
                        continue;
                    }
                    if (s.x - finish).abs() < 6.0 {
                        self.arrived[i] = true;
                        if self.winner.is_none() {
                            self.winner = Some(i);
                            s.act(Action::Celebrate, now);
                            s.chat("ganhei! 🏁", now);
                        } else {
                            s.chat("quase!", now);
                        }
                        continue;
                    }
                    // tropeção no meio do caminho (só quem está na frente)
                    let passed_mid = (s.x - half) * self.dir > 0.0;
                    if self.trip == Some(i) && passed_mid {
                        self.trip = None;
                        s.act(Action::Trip, now);
                        s.chat("ai! 🤕", now);
                        continue;
                    }
                    if s.settled() && s.action() != Action::Trip {
                        s.run_to(d, finish, dir, Action::Idle, None, now);
                    }
                }
                if self.arrived == [true; 2] || step > 250 {
                    self.done(now, 1600);
                    return;
                }
                self.wait(now, 80);
            }
        }
    }

    /* ----- Siga o mestre ----- */

    fn mimic(&mut self, a: &mut Sim, b: &mut Sim, now: u64, step: u32) {
        let round = step / 3;
        if round >= 5 {
            if self.count >= 4 {
                a.chat("você é bom nisso! 👏", now);
                a.act(Action::Celebrate, now);
                b.act(Action::Celebrate, now);
            } else {
                a.chat("eu sou o mestre! 😎", now);
                a.act(Action::Taunt, now);
                b.act(Action::Wave, now);
            }
            self.done(now, 2000);
            return;
        }
        match step % 3 {
            0 => {
                self.pose = POSES[((self.rng.next() * POSES.len() as f32) as usize).min(POSES.len() - 1)];
                a.act(self.pose, now);
                if round == 0 {
                    a.chat("faz igual!", now);
                }
                self.wait(now, 1100);
            }
            1 => {
                let wrong = self.rng.chance(0.25);
                let pose = if wrong {
                    let others: Vec<Action> = POSES.iter().copied().filter(|p| *p != self.pose).collect();
                    others[((self.rng.next() * others.len() as f32) as usize).min(others.len() - 1)]
                } else {
                    self.pose
                };
                b.act(pose, now);
                self.strength[1] = if wrong { 0.0 } else { 1.0 };
                self.wait(now, 1300);
            }
            _ => {
                if self.strength[1] > 0.5 {
                    self.count += 1;
                    if self.rng.chance(0.6) {
                        a.chat("isso! 👏", now);
                    }
                } else {
                    a.chat("errou! 😂", now);
                    b.chat("ops…", now);
                }
                self.wait(now, 900);
            }
        }
    }

    /* ----- Conversinha ----- */

    fn talk(&mut self, a: &mut Sim, b: &mut Sim, now: u64, step: u32) {
        if step == 0 {
            self.goal = ((self.rng.next() * TALKS.len() as f32) as usize).min(TALKS.len() - 1) as u32;
        }
        let lines = TALKS[self.goal as usize];
        let Some(&(who, text)) = lines.get(step as usize) else {
            self.done(now, 1200);
            return;
        };
        let text = self.line(text);
        let (s, other) = pair(a, b, who);
        s.chat(&text, now);
        s.act(if step == 0 { Action::Wave } else { Action::Idle }, now);
        other.act(Action::Idle, now);
        self.wait(now, 2700);
    }

    /* ----- Presente ----- */

    fn gift(&mut self, a: &mut Sim, b: &mut Sim, d: &impl Desktop, now: u64, step: u32) {
        let (w, _) = a.size();
        match step {
            0 => {
                // vai até a borda buscar
                let work = d.work_area(a.center(), a.feet - 1.0);
                let right = work.right - a.center() < a.center() - work.left;
                let edge = if right { work.right - w } else { work.left };
                let line = format!("já volto, {}!", self.names.1);
                a.run_to(d, edge, if right { 1 } else { -1 }, Action::Idle, Some(line), now);
                self.wait(now, 300);
            }
            1 => {
                if !a.settled() && self.step < 80 {
                    self.step = 1;
                    self.wait(now, 150);
                    return;
                }
                self.wait(now, 1200);
            }
            2 => {
                let left = a.center() < b.center();
                let x = if left { b.x - w * 1.05 } else { b.x + w * 1.05 };
                a.run_to(d, x, if left { 1 } else { -1 }, Action::Gift, Some("trouxe um café pra você ☕".into()), now);
                self.wait(now, 300);
            }
            3 => {
                if a.action() != Action::Gift {
                    if self.step < 120 {
                        self.step = 3;
                        self.wait(now, 150);
                        return;
                    }
                    a.act(Action::Gift, now);
                }
                b.face_toward(a.center());
                self.wait(now, behavior::GIFT_MS * 2 / 3);
            }
            _ => {
                b.act(Action::Coffee, now);
                b.chat("obrigado! 💛", now);
                a.act(Action::Celebrate, now);
                self.done(now, 2600);
            }
        }
    }

    /* ----- Esconde-esconde ----- */

    fn hide(&mut self, a: &mut Sim, b: &mut Sim, d: &impl Desktop, now: u64, step: u32) {
        let (w, _) = a.size();
        match step {
            0 => {
                let Some(spot) = b.hide(d, now) else {
                    a.chat("aqui não tem onde se esconder 😅", now);
                    self.done(now, 1200);
                    return;
                };
                self.target = spot;
                a.act(Action::Count, now);
                a.chat("1… 2… 3… 🙈", now);
                b.chat("vou me esconder!", now);
                self.fake = self.rng.chance(0.55);
                self.wait(now, behavior::COUNT_MS);
            }
            1 => {
                a.chat("pronto ou não, lá vou eu! 👀", now);
                let work = d.work_area(a.center(), a.feet - 1.0);
                if self.fake {
                    // primeiro olha num lugar errado
                    let mut x = work.left + self.rng.next() * (work.width() - w);
                    if (x + w / 2.0 - self.target).abs() < w * 3.0 {
                        x = if self.target > work.left + work.width() / 2.0 { work.left + w } else { work.right - 2.0 * w };
                    }
                    a.approach(d, x, a.facing, Action::Look, None, now);
                }
                self.wait(now, 300);
            }
            _ => {
                if b.action() == Action::Peek {
                    b.extend(1500, now);
                }
                if !a.settled() {
                    if self.step > 400 {
                        self.done(now, 300);
                        return;
                    }
                    self.wait(now, 200);
                    return;
                }
                if self.fake {
                    self.fake = false;
                    a.chat("não tá aqui…", now);
                    self.wait(now, 1200);
                    return;
                }
                let near = (a.center() - self.target).abs() < w * 1.8;
                if !near {
                    let left = a.center() < self.target;
                    let x = if left { self.target - w * 1.6 } else { self.target + w * 0.6 };
                    a.approach(d, x, if left { 1 } else { -1 }, Action::Look, None, now);
                    if self.step > 3 && (a.center() - self.target).abs() < w * 2.6 {
                        // não dá para chegar mais perto (borda da tela): achou daqui mesmo
                    } else {
                        self.wait(now, 300);
                        return;
                    }
                }
                a.act(Action::Celebrate, now);
                a.chat("achei! 😆", now);
                b.act(Action::Wave, now);
                b.chat("ahh, me achou!", now);
                self.done(now, 2200);
            }
        }
    }
}

/* ---------- Torre (três Clawds) ---------- */

/// Com três Clawds na tela: um sobe na cabeça do outro e o de cima na cabeça do do meio…
/// balança e desmorona.
pub struct Tower {
    phase: u8,
    until: u64,
    started: u64,
}

impl Tower {
    /// `a` é a base. Só chame com os três no mesmo chão.
    pub fn start(a: &mut Sim, b: &mut Sim, c: &mut Sim, d: &impl Desktop, now: u64) -> Tower {
        for s in [&mut *a, &mut *b, &mut *c] {
            s.set_script(true, Action::Idle, now);
        }
        let (w, _) = a.size();
        let work = d.work_area(a.center(), a.feet - 1.0);
        let base = a.x.clamp(work.left + w * 1.2, work.right - w * 2.2);
        a.approach(d, base, 1, Action::Idle, Some("torre! 🗼 sobe aí!".into()), now);
        b.approach(d, base + w * 1.1, -1, Action::Idle, None, now);
        c.approach(d, base - w * 1.1, 1, Action::Idle, None, now);
        Tower { phase: 0, until: now + 7000, started: now }
    }

    pub fn stop(a: &mut Sim, b: &mut Sim, c: &mut Sim, now: u64) {
        for s in [&mut *a, &mut *b, &mut *c] {
            if s.puppet() {
                s.set_puppet(false, now);
            }
            s.set_script(false, Action::Idle, now);
        }
    }

    /// Um quadro. Devolve `true` quando acabou.
    pub fn tick(&mut self, a: &mut Sim, b: &mut Sim, c: &mut Sim, d: &impl Desktop, now: u64) -> bool {
        let gone = [&*a, &*b, &*c].iter().any(|s| s.is_away() || s.dragging());
        if gone || now >= self.started + MAX_MS {
            Self::stop(a, b, c, now);
            return true;
        }
        let (_, h) = a.size();
        let step = h * 0.78;
        match self.phase {
            0 => {
                let ready = a.settled() && b.settled() && c.settled();
                if !ready && now < self.until {
                    return false;
                }
                let work = d.work_area(a.center(), a.feet - 1.0);
                if a.feet - 3.0 * step < work.top || !sim::same_floor(a, b, d) || !sim::same_floor(a, c, d) {
                    Self::stop(a, b, c, now);
                    return true;
                }
                b.set_puppet(true, now);
                c.set_puppet(true, now);
                a.act(Action::Carry, now);
                b.chat("subindo!", now);
                self.phase = 1;
                self.until = now + 4500;
            }
            1 => {
                // balança cada vez mais
                let t = now.saturating_sub(self.started);
                let k = 1.0 - (self.until.saturating_sub(now) as f32 / 4500.0);
                let sway = (t as f32 / 260.0).sin() * k * a.size().0 * 0.12;
                let x = a.x;
                b.pose(x + sway * 0.5, a.feet - step, 1, Action::Ride, t, None, now);
                c.pose(x + sway, a.feet - 2.0 * step, -1, Action::Ride, t, None, now);
                if a.action() != Action::Carry {
                    a.act(Action::Carry, now);
                }
                if now + 1500 >= self.until && now + 1480 < self.until {
                    c.chat("opa opa opa… 😵", now);
                }
                if now >= self.until {
                    let s = a.scale;
                    b.set_puppet(false, now);
                    c.set_puppet(false, now);
                    b.set_script(true, Action::Idle, now);
                    c.set_script(true, Action::Idle, now);
                    b.knock(0.35 * s, -0.25 * s, now);
                    c.knock(-0.4 * s, -0.35 * s, now);
                    a.act(Action::Dizzy, now);
                    a.chat("desabou! 😂", now);
                    self.phase = 2;
                    self.until = now + 3200;
                }
            }
            _ => {
                if now >= self.until && b.settled() && c.settled() || now >= self.until + 4000 {
                    Self::stop(a, b, c, now);
                    return true;
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Rect;
    use crate::sim::Win;

    struct Desk {
        wins: Vec<Win>,
    }

    const LEFT: Rect = Rect::new(0.0, 0.0, 1920.0, 1040.0);
    const RIGHT: Rect = Rect::new(1920.0, 0.0, 3840.0, 1040.0);

    impl Desktop for Desk {
        fn work_area(&self, x: f32, _y: f32) -> Rect {
            if x >= 1920.0 {
                RIGHT
            } else {
                LEFT
            }
        }
        fn windows(&self) -> &[Win] {
            &self.wins
        }
        fn window_rect(&self, id: u64) -> Option<Rect> {
            self.wins.iter().find(|w| w.id == id).map(|w| w.rect)
        }
        fn is_spot_clear(&self, id: u64, x: f32, y: f32) -> bool {
            for w in &self.wins {
                if w.rect.contains(x, y) {
                    return w.id == id;
                }
            }
            true
        }
        fn cursor(&self) -> (f32, f32) {
            (1800.0, 100.0)
        }
        fn idle_ms(&self) -> u64 {
            0
        }
        fn monitors(&self) -> Vec<Rect> {
            vec![LEFT, RIGHT]
        }
    }

    fn desk() -> Desk {
        Desk { wins: vec![Win { id: 1, rect: Rect::new(200.0, 500.0, 900.0, 900.0), host: 0 }, Win { id: 2, rect: Rect::new(2300.0, 400.0, 3200.0, 800.0), host: 0 }] }
    }

    fn pair_on_floor(d: &Desk, xa: f32, xb: f32) -> (Sim, Sim, u64) {
        let mut a = Sim::new(d, 3.0, 4, 0);
        let mut b = Sim::new(d, 3.0, 9, 0);
        let mut t = 0;
        for _ in 0..100 {
            t += 20;
            a.tick(d, t);
            b.tick(d, t);
        }
        a.come_down(t);
        b.come_down(t);
        for _ in 0..100 {
            t += 20;
            a.tick(d, t);
            b.tick(d, t);
        }
        a.x = xa;
        b.x = xb;
        (a, b, t)
    }

    /// Roda até acabar; devolve o tempo, as ações vistas e os monitores por onde passaram.
    fn run(play: &mut Play, a: &mut Sim, b: &mut Sim, d: &Desk, mut t: u64) -> (u64, Vec<Action>, Vec<Rect>) {
        let (mut seen, mut screens) = (Vec::new(), Vec::new());
        let stop = t + 90_000;
        loop {
            t += 16;
            a.tick(d, t);
            b.tick(d, t);
            sim::together(a, b, d, t);
            for s in [&*a, &*b] {
                if !seen.contains(&s.action()) {
                    seen.push(s.action());
                }
                let m = d.work_area(s.center(), s.feet - 1.0);
                if !screens.contains(&m) {
                    screens.push(m);
                }
                // espiando da borda fica metade para fora, de propósito
                let peek = s.action() == Action::Peek;
                assert!(peek || (s.x >= -1.0 && s.x + s.size().0 <= 3841.0), "saiu da tela");
                assert!(s.feet <= 1040.5, "abaixo do chão");
            }
            if play.tick(a, b, d, t) {
                return (t, seen, screens);
            }
            assert!(t < stop, "não acabou");
        }
    }

    #[test]
    fn tag_runs_around_the_screens_and_ends() {
        let (mut total_tags, mut total_hops, mut two_screens) = (0, 0, 0);
        for seed in 1..12 {
            let d = desk();
            let (mut a, mut b, t) = pair_on_floor(&d, 500.0, 900.0);
            let mut play = Play::start(Game::Tag, &mut a, &mut b, &d, ("Vini", "Ana"), seed, t);
            let (t_end, seen, screens) = run(&mut play, &mut a, &mut b, &d, t);
            assert!((t_end - t) >= TAG_MS && (t_end - t) < MAX_MS + 100, "semente {seed}: {} ms", t_end - t);
            assert!(seen.contains(&Action::Run), "semente {seed}: {seen:?}");
            assert!(!a.fighting() && !b.fighting());
            total_tags += play.tags;
            total_hops += play.hops;
            two_screens += (screens.len() == 2) as u32;
        }
        assert!(total_tags >= 11, "pegou {total_tags} vezes");
        assert!(total_hops >= 5, "pulou {total_hops} vezes");
        assert!(two_screens >= 4, "passou pelos dois monitores em {two_screens} de 11");
    }

    #[test]
    fn rock_paper_scissors_has_a_winner_or_gives_up() {
        let mut wins = 0;
        for seed in 1..20 {
            let d = desk();
            let (mut a, mut b, t) = pair_on_floor(&d, 500.0, 1000.0);
            let mut play = Play::start(Game::Rps, &mut a, &mut b, &d, ("Vini", "Ana"), seed, t);
            let (t_end, seen, _) = run(&mut play, &mut a, &mut b, &d, t);
            assert!(seen.iter().any(|a| matches!(a, Action::Rock | Action::Paper | Action::Scissors)), "{seen:?}");
            assert!(play.rounds >= 2 && play.rounds <= 5);
            assert!(t_end - t < 30_000);
            wins += (play.score.iter().max() == Some(&2)) as u32;
        }
        assert!(wins >= 15, "{wins} de 19 com vencedor");
    }

    #[test]
    fn leapfrog_takes_turns_jumping_over_each_other() {
        let d = desk();
        // perto da parede direita: tem que virar e voltar
        let (mut a, mut b, t) = pair_on_floor(&d, 1500.0, 1700.0);
        let mut play = Play::start(Game::Leapfrog, &mut a, &mut b, &d, ("Vini", "Ana"), 3, t);
        let (start_a, start_b) = (a.x, b.x);
        let (_, seen, _) = run(&mut play, &mut a, &mut b, &d, t);
        assert!(seen.contains(&Action::Vault) && seen.contains(&Action::Duck), "{seen:?}");
        assert_eq!(play.leaps, LEAPS);
        // andaram pelo chão
        assert!((a.x - start_a).abs() > 100.0 || (b.x - start_b).abs() > 100.0);
    }

    #[test]
    fn grabbing_one_stops_the_game() {
        let d = desk();
        let (mut a, mut b, t) = pair_on_floor(&d, 500.0, 900.0);
        let mut play = Play::start(Game::Tag, &mut a, &mut b, &d, ("Vini", "Ana"), 1, t);
        b.grab((b.x + 5.0, b.feet - 5.0), t);
        assert!(play.tick(&mut a, &mut b, &d, t + 16));
        assert!(!a.fighting() && !b.fighting());
    }

    #[test]
    fn ball_goes_back_and_forth_and_ends() {
        let (mut passes, mut headers) = (0, 0);
        for seed in 1..10 {
            let d = desk();
            let (mut a, mut b, t) = pair_on_floor(&d, 500.0, 1100.0);
            let mut play = Play::start(Game::Ball, &mut a, &mut b, &d, ("Vini", "Ana"), seed, t);
            let mut t2 = t;
            let mut saw_ball = false;
            let stop = t + 90_000;
            loop {
                t2 += 16;
                a.tick(&d, t2);
                b.tick(&d, t2);
                sim::together(&mut a, &mut b, &d, t2);
                if let Some((x, y)) = play.ball(t2) {
                    saw_ball = true;
                    assert!(y <= 1040.5 && x > 0.0 && x < 1920.0, "bola fora: {x} {y}");
                }
                headers += (a.action() == Action::Jump || b.action() == Action::Jump) as u32;
                if play.tick(&mut a, &mut b, &d, t2) {
                    break;
                }
                assert!(t2 < stop, "não acabou");
            }
            assert!(saw_ball, "semente {seed}");
            passes += play.count;
        }
        assert!(passes >= 20, "{passes} passes");
        assert!(headers > 0, "ninguém cabeceou");
    }

    #[test]
    fn duo_juggle_counts_until_it_drops() {
        let mut best = 0;
        for seed in 1..10 {
            let d = desk();
            let (mut a, mut b, t) = pair_on_floor(&d, 600.0, 900.0);
            let mut play = Play::start(Game::Juggle, &mut a, &mut b, &d, ("Vini", "Ana"), seed, t);
            let (t_end, seen, _) = run(&mut play, &mut a, &mut b, &d, t);
            assert!(t_end - t < MAX_MS + 100);
            assert!(seen.contains(&Action::Kick), "{seen:?}");
            best = best.max(play.count);
        }
        assert!(best >= 4, "melhor sequência: {best}");
    }

    #[test]
    fn tug_of_war_has_a_winner_who_pulls_the_other() {
        let mut winners = 0;
        for seed in 1..10 {
            let d = desk();
            let (mut a, mut b, t) = pair_on_floor(&d, 700.0, 900.0);
            let mut play = Play::start(Game::Tug, &mut a, &mut b, &d, ("Vini", "Ana"), seed, t);
            let (_, seen, _) = run(&mut play, &mut a, &mut b, &d, t);
            assert!(seen.contains(&Action::Tug), "{seen:?}");
            if play.winner.is_some() {
                winners += 1;
                assert!(seen.contains(&Action::Trip), "quem perde cai: {seen:?}");
            }
        }
        assert!(winners >= 6, "{winners} de 9 com vencedor");
    }

    #[test]
    fn race_ends_at_the_edge_with_a_winner() {
        for seed in 1..8 {
            let d = desk();
            let (mut a, mut b, t) = pair_on_floor(&d, 800.0, 1000.0);
            let mut play = Play::start(Game::Race, &mut a, &mut b, &d, ("Vini", "Ana"), seed, t);
            let (t_end, seen, _) = run(&mut play, &mut a, &mut b, &d, t);
            assert!(seen.contains(&Action::Run), "{seen:?}");
            assert!(play.winner.is_some(), "semente {seed}: sem vencedor");
            assert!(t_end - t < 40_000);
            let edge = |s: &Sim| s.x < 10.0 || s.x + s.size().0 > 1910.0;
            assert!(edge(&a) && edge(&b), "chegaram na borda: {} {}", a.x, b.x);
        }
    }

    #[test]
    fn follow_the_leader_copies_poses() {
        let d = desk();
        let (mut a, mut b, t) = pair_on_floor(&d, 600.0, 900.0);
        let mut play = Play::start(Game::Mimic, &mut a, &mut b, &d, ("Vini", "Ana"), 5, t);
        let (_, seen, _) = run(&mut play, &mut a, &mut b, &d, t);
        assert!(seen.iter().filter(|a| POSES.contains(a)).count() >= 2, "{seen:?}");
        assert!(play.count <= 5);
    }

    #[test]
    fn talk_and_gift_end_on_their_own() {
        for game in [Game::Talk, Game::Gift] {
            let d = desk();
            let (mut a, mut b, t) = pair_on_floor(&d, 600.0, 1000.0);
            let mut play = Play::start(game, &mut a, &mut b, &d, ("Vini Medina", "Ana"), 2, t);
            let (t_end, seen, _) = run(&mut play, &mut a, &mut b, &d, t);
            assert!(t_end - t < 40_000, "{game:?}");
            if game == Game::Gift {
                assert!(seen.contains(&Action::Gift) && seen.contains(&Action::Coffee), "{seen:?}");
            }
        }
        for lines in TALKS {
            assert!(lines.len() >= 3 && lines.iter().all(|(who, _)| *who < 2));
        }
    }

    #[test]
    fn hide_and_seek_finds_the_one_hiding() {
        let mut found = 0;
        for seed in 1..8 {
            let d = desk();
            let (mut a, mut b, t) = pair_on_floor(&d, 1300.0, 1500.0);
            let mut play = Play::start(Game::Hide, &mut a, &mut b, &d, ("Vini", "Ana"), seed, t);
            let (_, seen, _) = run(&mut play, &mut a, &mut b, &d, t);
            assert!(seen.contains(&Action::Count) && seen.contains(&Action::Peek), "{seen:?}");
            found += ((a.center() - b.center()).abs() < a.size().0 * 3.0) as u32;
        }
        assert!(found >= 5, "achou {found} de 7");
    }

    #[test]
    fn tower_of_three_stacks_and_falls_down() {
        let d = desk();
        let (mut a, mut b, t) = pair_on_floor(&d, 600.0, 900.0);
        let mut c = Sim::new(&d, 3.0, 21, 0);
        let mut t = t;
        c.come_down(t);
        for _ in 0..200 {
            t += 20;
            c.tick(&d, t);
        }
        c.x = 1100.0;
        let mut tower = Tower::start(&mut a, &mut b, &mut c, &d, t);
        let (mut stacked, mut fell) = (false, false);
        let stop = t + 60_000;
        loop {
            t += 16;
            for s in [&mut a, &mut b, &mut c] {
                s.tick(&d, t);
            }
            stacked |= c.feet < a.feet - a.size().1 * 1.4;
            fell |= stacked && c.action() == Action::Fall;
            if tower.tick(&mut a, &mut b, &mut c, &d, t) {
                break;
            }
            assert!(t < stop);
        }
        assert!(stacked && fell);
        assert!(!a.fighting() && !b.fighting() && !c.fighting() && !b.puppet());
    }
}
