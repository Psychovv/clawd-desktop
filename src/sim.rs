//! O Clawd andando pela área de trabalho: onde ele está, o que faz e como reage aos agentes.
//! Não conhece o Windows: lê o mundo por `Desktop`, então dá para testar tudo no Linux.

use crate::agents::{Agent, AgentEvent, Board, Mood, Reaction, Work};
use crate::behavior::{self, Action, Perch, PickOptions};
use crate::geom::{clamp, Rect};
use crate::net::{Flight, Side};
use crate::rng::Rng;
use crate::sprite;

/// Uma janela que serve de chão para ele.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Win {
    pub id: u64,
    pub rect: Rect,
    /// 0 = janela comum, 1 = terminal ou editor, 2 = terminal com um agente aberto (título).
    pub host: u8,
}

pub trait Desktop {
    /// Área útil (sem a barra de tarefas) do monitor onde fica o ponto.
    fn work_area(&self, x: f32, y: f32) -> Rect;
    /// Janelas visíveis, da mais de cima para a mais de baixo.
    fn windows(&self) -> &[Win];
    /// Onde a janela está agora; `None` se fechou, minimizou ou sumiu.
    fn window_rect(&self, id: u64) -> Option<Rect>;
    /// O ponto (logo abaixo da borda de cima da janela) está visível, sem outra janela por cima?
    fn is_spot_clear(&self, id: u64, x: f32, y: f32) -> bool;
    fn cursor(&self) -> (f32, f32);
    /// Tempo desde a última tecla ou movimento do mouse.
    fn idle_ms(&self) -> u64;
    /// Área útil de cada monitor.
    fn monitors(&self) -> Vec<Rect>;
}

/// Retângulo que cobre todos os monitores (as paredes e o teto do arremesso).
fn screen_bounds(monitors: &[Rect]) -> Rect {
    monitors.iter().fold(Rect::new(f32::MAX, f32::MAX, f32::MIN, f32::MIN), |a, m| {
        Rect::new(a.left.min(m.left), a.top.min(m.top), a.right.max(m.right), a.bottom.max(m.bottom))
    })
}

/// O que dois Clawds fazem juntos quando se encontram na mesma tela (modo online).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Meet {
    /// Acenam um para o outro.
    Hello,
    Dance,
    /// Pulam juntos ("toca aqui!").
    HighFive,
    Party,
    /// Um faz malabarismo e o outro assiste.
    Show,
}

impl Meet {
    pub const ALL: [Meet; 5] = [Meet::Hello, Meet::Dance, Meet::HighFive, Meet::Party, Meet::Show];

    /// Ação e fala de cada um (`a` começa a conversa). `{}` vira o nome do outro.
    fn parts(self) -> ((Action, &'static str), (Action, &'static str)) {
        match self {
            Meet::Hello => ((Action::Wave, "oi, {}!"), (Action::Wave, "e aí, {}!")),
            Meet::Dance => ((Action::Dance, "dança comigo, {}!"), (Action::Dance, "bora!")),
            Meet::HighFive => ((Action::Jump, "toca aqui, {}!"), (Action::Jump, "")),
            Meet::Party => ((Action::Celebrate, "eeeba!"), (Action::Celebrate, "uhuu!")),
            Meet::Show => ((Action::Juggle, "olha isso, {}!"), (Action::Look, "uau!")),
        }
    }
}

/// Os dois andam um até o outro, ficam de frente e fazem a mesma brincadeira.
/// Só chame se os dois `can_meet` e estiverem no mesmo chão (`same_floor`).
pub fn meet_up(a: &mut Sim, b: &mut Sim, d: &impl Desktop, kind: Meet, names: (&str, &str), now: u64) {
    let (w, _) = a.size();
    let mid = (a.center() + b.center()) / 2.0;
    let gap = w * 0.1;
    let a_left = a.center() <= b.center();
    let (xa, xb) = if a_left { (mid - gap / 2.0 - w, mid + gap / 2.0) } else { (mid + gap / 2.0, mid - gap / 2.0 - w) };
    let (fa, fb) = if a_left { (1, -1) } else { (-1, 1) };
    let ((act_a, say_a), (act_b, say_b)) = kind.parts();
    let line = |text: &str, other: &str| (!text.is_empty()).then(|| text.replace("{}", other));
    a.approach(d, xa, fa, act_a, line(say_a, names.1), now);
    b.approach(d, xb, fb, act_b, line(say_b, names.0), now);
}

/* ---------- Física entre Clawds ---------- */

/// Velocidade de lado (px de tela por ms, a cada pixel do sprite) para derrubar o outro.
const KNOCK_SPEED: f32 = 0.25;
const BUMP_MS: u64 = 350;

/// O corpo, sem a sobra do desenho: (esquerda, topo, direita, pés).
fn hitbox(s: &Sim) -> (f32, f32, f32, f32) {
    let (w, h) = s.size();
    let c = s.center();
    (c - w * 0.3, s.feet - h * 0.75, c + w * 0.3, s.feet)
}

/// Dois Clawds na mesma tela se esbarrando, só a física (sem reações espertas).
/// Devolve o que aconteceu (para testes e sons futuros).
#[cfg(test)]
pub fn collide(a: &mut Sim, b: &mut Sim, now: u64) -> Bump {
    bump_into(a, b, now, false)
}

/// Dois Clawds na mesma tela, um quadro: quem está de carona ou no colo vai junto, esbarram
/// (desviando, pegando no colo, pulando por cima…) e prestam atenção um no outro (olham, seguem,
/// tiram satisfação, vão ver se o outro está bem). Chame a cada quadro para cada par.
pub fn together(a: &mut Sim, b: &mut Sim, d: &impl Desktop, now: u64) -> Bump {
    hold(a, b, now);
    hold(b, a, now);
    let bump = if a.mount.is_some() || b.mount.is_some() { Bump::None } else { bump_into(a, b, now, true) };
    social(a, b, d, now);
    social(b, a, d, now);
    a.catch_yawn(b, now);
    b.catch_yawn(a, now);
    bump
}

fn bump_into(a: &mut Sim, b: &mut Sim, now: u64, smart: bool) -> Bump {
    if a.away || b.away || a.drag.is_some() || b.drag.is_some() || a.fight || b.fight {
        return Bump::None;
    }
    let (al, at, ar, af) = hitbox(a);
    let (bl, bt, br, bf) = hitbox(b);
    let ox = ar.min(br) - al.max(bl);
    let oy = af.min(bf) - at.max(bt);
    if ox <= 0.0 || oy <= 0.0 {
        return Bump::None;
    }
    let (fa, fb) = (a.action == Action::Fall, b.action == Action::Fall);
    if now < a.bump_until.max(b.bump_until) {
        // acabaram de se esbarrar (ou um está desviando): deixa passar
        return Bump::None;
    }
    if !fa && !fb {
        return push_apart(a, b, ox, now, smart);
    }
    let bump = match (fa, fb) {
        (true, false) => hit(a, b, now, smart),
        (false, true) => hit(b, a, now, smart),
        _ => {
            // os dois voando: trocam de velocidade de lado e se separam
            std::mem::swap(&mut a.vx, &mut b.vx);
            separate(a, b, ox);
            Bump::Clash
        }
    };
    if bump != Bump::None {
        a.bump_until = a.bump_until.max(now + BUMP_MS);
        b.bump_until = b.bump_until.max(now + BUMP_MS);
    }
    bump
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bump {
    None,
    /// Caiu na cabeça do outro e quicou.
    Head,
    /// Veio voando de lado e derrubou o outro.
    Knock,
    /// Os dois voando.
    Clash,
    /// No chão, um empurrou o outro.
    Push,
    /// Caiu na cabeça do outro e ficou de carona.
    Ride,
    /// O outro pegou no colo.
    Catch,
    /// O outro desviou (agachou ou pulou).
    Dodge,
    /// Andando contra o outro, pulou por cima (pula-sela).
    Vault,
}

/// Parado no chão, livre para reagir a outro Clawd (pegar, desviar, dar carona).
fn steady(o: &Sim) -> bool {
    o.drag.is_none() && o.mount.is_none() && o.carrying.is_none() && o.place == Place::Ground && !behavior::airborne(o.action) && !o.fight
}

/// `m` vem voando e acerta `o`. `smart`: `o` pode reagir (desviar, pegar, dar carona).
fn hit(m: &mut Sim, o: &mut Sim, now: u64, smart: bool) -> Bump {
    let (_, ot, _, of) = hitbox(o);
    let (_, oh) = o.size();
    if smart && m.vy > 0.0 && m.feet - ot < (of - ot) * 0.5 && steady(o) && now >= m.mount_at && m.rng.chance(0.4) {
        // caiu na cabeça e ficou: carona
        m.mount = Some(Mount { base: o.uid, kind: MountKind::Ride, until: now + 4000 + (m.rng.next() * 5000.0) as u64, seen: now });
        o.carrying = Some(m.uid);
        m.vx = 0.0;
        m.vy = 0.0;
        m.start(Action::Ride, now);
        m.chat("eba, carona!", now);
        if o.rng.chance(0.5) {
            o.chat("ei! desce daí!", now);
        }
        return Bump::Ride;
    }
    if smart && m.vx.abs() >= KNOCK_SPEED * m.scale && steady(o) && (m.center() - o.center()) * o.facing as f32 > 0.0 {
        // viu chegando
        let slow = m.vx.abs() < 0.65 * m.scale;
        if slow && now >= m.mount_at && o.rng.chance(0.45) {
            o.facing = if m.center() > o.center() { 1 } else { -1 };
            o.start(Action::Carry, now);
            o.carrying = Some(m.uid);
            o.chat("peguei!", now);
            m.mount = Some(Mount { base: o.uid, kind: MountKind::Carried, until: now + 1500 + (o.rng.next() * 1200.0) as u64, seen: now });
            m.vx = 0.0;
            m.vy = 0.0;
            m.start(Action::Dangle, now);
            return Bump::Catch;
        }
        if o.rng.chance(0.4) {
            if m.feet < o.feet - oh * 0.45 {
                o.start(Action::Duck, now);
            } else {
                // vem baixo: pulinho por cima
                o.fall(now);
                o.vy = -0.55 * o.scale;
            }
            o.chat("errou!", now);
            m.bump_until = now + 700;
            o.bump_until = now + 700;
            return Bump::Dodge;
        }
    }
    if m.vy > 0.0 && m.feet - ot < (of - ot) * 0.5 {
        // na cabeça: quica como num trampolim
        m.feet = ot;
        m.vy = -(m.vy * 0.8).max(0.45 * m.scale);
        o.bonk("ui! minha cabeça", now);
        return Bump::Head;
    }
    if m.vx.abs() >= KNOCK_SPEED * m.scale {
        let vx = m.vx;
        o.fall(now);
        o.vx = vx * 0.75;
        o.vy = -0.4 * o.scale;
        o.facing = if vx > 0.0 { 1 } else { -1 };
        m.vx = -vx * 0.3;
        let (ml, _, mr, _) = hitbox(m);
        let (ol, _, or, _) = hitbox(o);
        separate(m, o, mr.min(or) - ml.max(ol));
        o.chat("ei!", now);
        if smart {
            // caiu tonto e ficou bravo com quem derrubou
            o.dizzy_on_land = true;
            o.grudge = Some((m.uid, now + 25_000));
        }
        return Bump::Knock;
    }
    Bump::None
}

/// Afasta os dois na horizontal pela sobreposição (metade para cada lado).
fn separate(a: &mut Sim, b: &mut Sim, overlap: f32) {
    let dir = if a.center() <= b.center() { -1.0 } else { 1.0 };
    a.x += dir * overlap / 2.0;
    b.x -= dir * overlap / 2.0;
}

/// No chão: não ficam um dentro do outro. Quem anda para cima do outro para (ou, às vezes,
/// pula por cima: pula-sela).
fn push_apart(a: &mut Sim, b: &mut Sim, overlap: f32, now: u64, smart: bool) -> Bump {
    if behavior::airborne(a.action) || behavior::airborne(b.action) || (a.feet - b.feet).abs() > 2.0 {
        return Bump::None;
    }
    if smart && (try_vault(a, b, now) || try_vault(b, a, now)) {
        return Bump::Vault;
    }
    let step = (overlap / 2.0).min(1.5 * a.scale);
    let a_left = a.center() <= b.center();
    a.x += if a_left { -step } else { step };
    b.x += if a_left { step } else { -step };
    for (s, toward) in [(&mut *a, if a_left { 1.0 } else { -1.0 }), (&mut *b, if a_left { -1.0 } else { 1.0 })] {
        if s.action == Action::Walk && (s.walk_to - s.x) * toward > 0.0 {
            s.ends = Some(now);
        }
    }
    Bump::Push
}

/// `s` andando contra `o`: às vezes pula por cima dele (e `o` se abaixa).
fn try_vault(s: &mut Sim, o: &mut Sim, now: u64) -> bool {
    let toward = if o.center() > s.center() { 1.0 } else { -1.0 };
    let walking_in = behavior::stride(s.action).is_some() && (s.walk_to - s.x) * toward > 0.0;
    if !walking_in || s.fight || s.mount.is_some() || s.carrying.is_some() || now < s.vault_at || s.reduced_motion {
        return false;
    }
    s.vault_at = now + 6000;
    if !s.rng.chance(0.4) {
        return false;
    }
    s.vault_over(o, now);
    if steady(o) && o.rng.chance(0.6) {
        o.start(Action::Duck, now);
    }
    s.bump_until = now + 900;
    o.bump_until = now + 900;
    true
}

/// Quem está de carona (ou no colo) vai junto com quem está embaixo; acabou o tempo, desce.
fn hold(r: &mut Sim, base: &mut Sim, now: u64) {
    // o de cima já desceu sozinho (pegaram com o mouse, por exemplo): o de baixo fica livre
    if base.carrying == Some(r.uid) && r.mount.is_none_or(|m| m.base != base.uid) {
        base.carrying = None;
        if base.action == Action::Carry && base.drag.is_none() {
            base.ends = Some(now);
        }
    }
    let Some(m) = r.mount else { return };
    if m.base != base.uid {
        return;
    }
    let broken = base.away
        || base.drag.is_some()
        || r.drag.is_some()
        || base.fight
        || r.fight
        || (m.kind == MountKind::Ride && behavior::airborne(base.action))
        || (m.kind == MountKind::Carried && base.action != Action::Carry);
    if broken || now >= m.until {
        r.mount = None;
        r.mount_at = now + 6000;
        base.carrying = None;
        let (w, _) = r.size();
        match m.kind {
            MountKind::Ride => {
                r.fall(now);
                r.vy = -0.4 * r.scale;
                r.vx = if r.rng.chance(0.5) { 0.15 } else { -0.15 } * r.scale;
                if !broken {
                    r.chat("valeu pela carona!", now);
                }
            }
            MountKind::Carried => {
                r.fall(now);
                if !broken && base.rng.chance(0.5) {
                    // lá vai!
                    base.start(Action::Throw, now);
                    base.chat("lá vai!", now);
                    r.vx = base.facing as f32 * 0.85 * r.scale;
                    r.vy = -0.6 * r.scale;
                    r.dizzy_on_land = true;
                    r.chat("aaaaa!", now);
                } else {
                    r.x += base.facing as f32 * w * 0.7;
                    if base.action == Action::Carry && base.drag.is_none() {
                        base.ends = Some(now);
                    }
                }
            }
        }
        return;
    }
    if let Some(mm) = r.mount.as_mut() {
        mm.seen = now;
    }
    let (rw, _) = r.size();
    r.x = base.center() - rw / 2.0;
    r.place = Place::Ground;
    match m.kind {
        // em cima da cabeça (o corpo começa 10 pixels do sprite acima dos pés)
        MountKind::Ride => {
            r.feet = base.feet - 10.0 * base.scale;
            r.facing = base.facing;
        }
        // nos bracinhos levantados
        MountKind::Carried => {
            r.feet = base.feet - 12.0 * base.scale;
            r.facing = -base.facing;
        }
    }
}

/// `a` prestando atenção em `b`: olha, segue de vez em quando, tira satisfação, vai ajudar.
fn social(a: &mut Sim, b: &mut Sim, d: &impl Desktop, now: u64) {
    if a.fight || b.fight || a.away || b.away {
        a.look_at = None;
        a.friend = None;
        return;
    }
    let (w, h) = a.size();
    let near = (a.center() - b.center()).abs() < 140.0 * a.scale && (a.feet - b.feet).abs() < 100.0 * a.scale;
    a.look_at = near.then(|| (b.center(), b.feet - h * 0.55));
    let floor = same_floor(a, b, d);
    a.friend = floor.then_some(b.x);
    if !floor || !a.free() {
        return;
    }
    // derrubou ele: vai lá tirar satisfação
    if let Some((who, until)) = a.grudge {
        if who != b.uid {
            return;
        }
        a.grudge = None;
        if now > until {
            return;
        }
        let left = a.center() < b.center();
        let x = if left { b.x - w * 1.05 } else { b.x + w * 1.05 };
        a.approach(d, x, if left { 1 } else { -1 }, Action::Taunt, Some("ei! isso doeu!".into()), now);
        if b.free() {
            if b.rng.chance(0.45) {
                b.flee_from(d, a.center(), now);
                b.chat("foi mal!!", now);
            } else {
                b.start(Action::Wave, now);
                b.chat("foi sem querer!", now);
            }
        }
        return;
    }
    // o outro caiu tonto (ou nocauteado): vai ver se está tudo bem
    if matches!(b.action, Action::Dizzy | Action::Ko) && now >= a.care_at {
        a.care_at = now + 20_000;
        let left = a.center() < b.center();
        let x = if left { b.x - w * 0.85 } else { b.x + w * 0.85 };
        a.approach(d, x, if left { 1 } else { -1 }, Action::Hug, Some("tudo bem? vem cá 🤗".into()), now);
    }
}

/// Mesmo chão do mesmo monitor (dá para andar um até o outro).
pub fn same_floor(a: &Sim, b: &Sim, d: &impl Desktop) -> bool {
    let (_, h) = a.size();
    (a.feet - b.feet).abs() < 2.0 && d.work_area(a.center(), a.feet - h / 2.0) == d.work_area(b.center(), b.feet - h / 2.0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum MountKind {
    /// Sentado na cabeça do outro.
    Ride,
    /// No colo (nos braços levantados) do outro.
    Carried,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Mount {
    /// `uid` de quem está embaixo.
    base: u64,
    kind: MountKind,
    until: u64,
    /// Última vez que o par passou por aqui (sumiu o de baixo: desce).
    seen: u64,
}

/// Combinado para quando ele terminar de andar.
struct Then {
    action: Action,
    facing: i8,
    line: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    Ground,
    Perch { id: u64, rect: Rect },
}

/// Modo troll: o que ele pede para o app fazer (o app confere as regras de novo antes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Troll {
    /// Pisou na janela e ela minimizou.
    Minimize(u64),
    /// Empurrou a janela uns pixels para o lado.
    Push(u64, f32),
    /// Puxou o cursor de leve.
    Nudge(f32, f32),
}

#[derive(Clone, Copy, Debug)]
struct Leap {
    from: (f32, f32),
    to: (f32, f32),
    start: u64,
    dur: f32,
    lift: f32,
    target: Option<(u64, Rect)>,
}

#[derive(Clone, Debug)]
struct Drag {
    offset: (f32, f32),
    down_at: (f32, f32),
    moved: bool,
    /// Posições recentes do mouse (ms, x, y), para saber a força do arremesso.
    trail: Vec<(u64, f32, f32)>,
}

/// O que desenhar agora.
pub struct Frame<'a> {
    /// Canto esquerdo do sprite e linha dos pés, em pixels de tela.
    pub x: f32,
    pub feet: f32,
    pub action: Action,
    pub t: u64,
    pub flip: bool,
    pub eyes: (f32, f32),
    pub bubble: Option<&'a str>,
    /// Acabou de levar chicotada: tudo mais rápido (desenha os risquinhos de velocidade).
    pub turbo: bool,
    pub body: u32,
    /// Qual bichinho (Clawd ou gatinho).
    pub kind: sprite::Kind,
    /// Skin dos duelos (faixa, coroa…).
    pub skin: sprite::Skin,
    /// Plaquinha em cima dele (o nome do dono, quando é visitante).
    pub tag: Option<&'a str>,
    /// Vida na batalha (0..1): barrinha em cima da cabeça.
    pub hp: Option<f32>,
    /// Voando depois de um arremesso: área de pegar maior em volta dele (invisível).
    pub catch_pad: bool,
    /// Enfeite da época do ano e se cai neve/confete em volta dele.
    pub season: crate::season::Season,
    pub fall: bool,
    /// Relógio que não volta a zero a cada ação (ms), para o que cai em volta.
    pub clock: u64,
    /// Cara de agora (cansado, triste, emburrado) e se é noite (touca de dormir).
    pub face: crate::life::Face,
    pub night: bool,
    /// Em reunião: gravata.
    pub tie: bool,
    /// Sonho no balão de pensamento (dormindo).
    pub dream: u8,
    /// No duelo: aparece com o que o lutador usa.
    pub armed: bool,
}

/// Depois da chicotada: quanto tempo e quanto mais rápido ele fica.
const TURBO_MS: u64 = 12_000;
const TURBO_SPEED: f32 = 2.2;
const OUCH_LINES: [&str; 5] = ["ai! vou mais rápido!", "tá bom, tá bom! acelerando!", "ui! modo turbo!", "sim, chefe! mais rápido!", "ai! já tô indo!"];
const OUCH_WORK_LINES: [&str; 3] = ["ai! vou programar mais rápido!", "ui! compilando mais rápido!", "tá bom! digitando mais rápido!"];

/// Modo online: arremessado com pelo menos essa velocidade (pixels do sprite por ms) contra a
/// borda da tela, ele sai por ela e vai para o PC de um colega.
pub const EXIT_SPEED: f32 = 0.35;
/// Visita: quanto tempo ele fica na tela do colega antes de voltar sozinho.
const VISIT_MIN_MS: u64 = 60_000;
const VISIT_MAX_MS: u64 = 120_000;

/// O que aconteceu ao soltar o botão do mouse em cima dele.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Released {
    Nothing,
    Thrown,
    Pet,
    Whip,
}

/// Velocidade da caminhada, em pixels do sprite por ms.
const WALK_SPEED: f32 = 0.04;
/// Arremesso: velocidade máxima (pixels do sprite por ms), quique no chão e nas paredes.
const THROW_MAX: f32 = 1.6;
const BOUNCE_FLOOR: f32 = 0.35;
const BOUNCE_WALL: f32 = 0.55;
/// Abaixo disso (pixels do sprite por ms) ele para de quicar.
const BOUNCE_MIN: f32 = 0.12;
/// Resistência do ar na velocidade horizontal, por ms.
const AIR_DRAG: f32 = 0.0004;
/// Chance de, ao pular do chão, ir para outro monitor.
const OTHER_MONITOR_CHANCE: f32 = 0.3;

/// Subida do balão, em pixels do sprite por ms.
const BALLOON_RISE: f32 = 0.012;
/// Subindo pela lateral de uma janela (px por ms, por pixel do sprite / 3).
const CLIMB_SPEED: f32 = 0.04;
/// Longe do PC por tanto tempo: quando você volta, ele comemora.
const BACK_AFTER_MS: u64 = 20 * 60_000;
/// Cursor mais rápido que isso (px/ms, no tamanho 3) passando por cima dele: foge.
const FLEE_SPEED: f32 = 3.0;
const BUBBLE_MS: u64 = 3200;
/// Recado de um colega: fica mais tempo no balão.
const NOTE_MS: u64 = 10_000;
/// Chamando você de novo enquanto o agente espera (até `NAG_TIMES` vezes; depois só acena).
const NAG_EVERY_MS: u64 = 15_000;
const NAG_TIMES: u32 = 4;
/// Intervalo mínimo entre comentários sobre o trabalho do agente.
const WORK_SAY_EVERY_MS: u64 = 45_000;
/// Intervalo entre tentativas de pular para a janela do agente.
const HOST_RETRY_MS: u64 = 15_000;

pub struct Sim {
    pub x: f32,
    pub feet: f32,
    pub facing: i8,
    pub scale: f32,
    pub reduced_motion: bool,
    pub react_to_agents: bool,
    /// Pode pular para os outros monitores.
    pub multi_monitor: bool,
    /// Não fala sozinho nem comenta os agentes (ainda responde quando você mexe nele
    /// e avisa quando o agente precisa de você).
    pub silent: bool,
    /// Clique nele dá chicotada em vez de carinho.
    pub whip_mode: bool,
    /// Modo online: pode sair pelas bordas da tela.
    pub online: bool,
    /// Cor do corpo e plaquinha com o nome (visitantes do modo online).
    pub body: u32,
    pub kind: sprite::Kind,
    pub skin: sprite::Skin,
    pub tag: Option<String>,
    /// Vida na batalha (0..1), quando está lutando.
    pub hp: Option<f32>,
    /// Está na tela de outro PC (não desenha nem se mexe aqui).
    away: bool,
    exit: Option<Flight>,
    /// Visitante: hora de voltar para casa.
    leave_at: Option<u64>,
    /// Logo depois de chegar ele não sai de novo (nem se bater na borda).
    no_exit_until: u64,
    action: Action,
    prev: Option<Action>,
    started: u64,
    ends: Option<u64>,
    place: Place,
    walk_to: f32,
    then: Option<Then>,
    leap: Option<Leap>,
    vy: f32,
    vx: f32,
    drag: Option<Drag>,
    bubble: Option<(String, u64)>,
    rng: Rng,
    board: Board,
    nag_at: u64,
    nags: u32,
    work_say_at: u64,
    /// Relógio das animações: anda mais rápido no modo turbo.
    clock: f64,
    clock_started: f64,
    turbo_until: u64,
    /// O que ele fazia antes da chicotada, para voltar a fazer (mais rápido).
    resume: Option<Action>,
    /// Logo depois de uma trombada não conta outra (senão grudam).
    bump_until: u64,
    /// Em batalha: quem manda nas ações é o `battle`.
    fight: bool,
    /// Duelo: posição e ação vêm prontas de fora (`pose`); a simulação dele fica parada.
    puppet: bool,
    /// Em batalha ou brincadeira comandada de fora: o que fazer quando acaba uma ação.
    rest: Action,
    /// Identidade, para lembrar de outro Clawd (quem está de carona, quem derrubou quem).
    pub uid: u64,
    /// De carona ou no colo de outro Clawd.
    mount: Option<Mount>,
    /// Alguém está de carona ou no colo dele.
    carrying: Option<u64>,
    /// Ficou bravo com esse Clawd (derrubou ele): vai tirar satisfação. (uid, até quando)
    grudge: Option<(u64, u64)>,
    /// Outro Clawd perto: olha para ele em vez do cursor.
    look_at: Option<(f32, f32)>,
    /// Outro Clawd no mesmo chão (x dele): às vezes anda até perto.
    friend: Option<f32>,
    /// Próxima vez que pode ir ver se o outro está bem.
    care_at: u64,
    /// Próximo pula-sela.
    vault_at: u64,
    /// Acabou de descer: não sobe de novo logo.
    mount_at: u64,
    /// Foi derrubado: cai tonto.
    dizzy_on_land: bool,
    /// Embaixadinhas: pegou no ar quantas vezes seguidas desde o último arremesso, e se a
    /// sequência ainda vale (ele não tocou no chão nem numa janela).
    juggles: u32,
    juggle_live: bool,
    /// Ao pousar depois de uma sequência boa: comemora (ou dança) em vez de só amortecer.
    land_cheer: Option<Action>,
    /// Melhor sequência de embaixadinhas (o app guarda no config) e se acabou de mudar.
    pub juggle_best: u32,
    juggle_new_best: bool,
    /// Olhando para um brinquedo no ar (até quando).
    toy_look: Option<(f32, f32, u64)>,
    /// O que ele percebe (digitação, som, vídeo, reunião); o app preenche.
    pub senses: crate::senses::Senses,
    /// Última batida que ele dançou e se já falou da pipoca neste vídeo.
    beat_seen: u64,
    popcorn_said: bool,
    /// Cursor no passo anterior (posição e hora) e a velocidade dele (px/ms).
    cursor_prev: (f32, f32, u64),
    cursor_speed: f32,
    /// Próxima vez que pode fugir do cursor.
    flee_at: u64,
    /// Espiando: de que lado sai da tela (-1 esquerda, 1 direita) ou atrás de qual janela.
    peek_side: i8,
    pub peek_behind: Option<u64>,
    /// Ciúmes: não fica emburrado de novo antes disso.
    jealous_at: u64,
    /// Modo troll ligado (o app liga), a próxima travessura e o pedido para o app.
    pub troll: bool,
    troll_at: u64,
    troll_out: Option<Troll>,
    /// 1 = sentado no X da janela; 2 = pendurado tampando o texto.
    troll_mode: u8,
    /// Escalada combinada (janela, retângulo) e escalada em andamento.
    climb_plan: Option<(u64, Rect)>,
    climb: Option<(u64, Rect)>,
    /// Pendurado: onde estava em cima da janela, para voltar.
    hang_from: Option<f32>,
    /// Você ficou longe muito tempo (para comemorar quando voltar).
    away_long: bool,
    /// Com o que está sonhando (0 = nada, 1 biscoito, 2 bola, 3 amigo, 4 coração, 5 estrela).
    dream: u8,
    /// Enfeite da época do ano (o app escolhe pela data).
    pub season: crate::season::Season,
    /// Fome, sono, alegria, personalidade e a hora do dia.
    pub life: crate::life::Life,
    host_try_at: u64,
    /// Ir para o terminal do agente assim que der (janela nova do Claude, sessão começando).
    seek_host: bool,
    /// Janelas de agente que ele já viu, para notar quando abre uma nova.
    known_hosts: Vec<u64>,
    /// Um lembrete está no balão (até quando).
    calling_until: u64,
    now: u64,
}

fn work_action(work: Work) -> Action {
    match work {
        Work::Think | Work::Shell | Work::Edit => Action::Computer,
        Work::Read => Action::Inspect,
        Work::Web => Action::Telescope,
        Work::Task => Action::Juggle,
        Work::Todo => Action::Checklist,
        Work::Compact => Action::Read,
    }
}

impl Sim {
    pub fn new(d: &impl Desktop, scale: f32, seed: u64, now: u64) -> Sim {
        let (cx, cy) = d.cursor();
        let work = d.work_area(cx, cy);
        let mut sim = Sim {
            x: 0.0,
            feet: work.bottom,
            facing: 1,
            scale,
            reduced_motion: false,
            react_to_agents: true,
            multi_monitor: true,
            silent: false,
            whip_mode: false,
            online: false,
            body: sprite::ORANGE,
            kind: sprite::Kind::Clawd,
            skin: sprite::Skin::None,
            tag: None,
            hp: None,
            away: false,
            exit: None,
            leave_at: None,
            no_exit_until: 0,
            action: Action::Idle,
            prev: None,
            started: now,
            ends: Some(now + 1500),
            place: Place::Ground,
            walk_to: 0.0,
            then: None,
            leap: None,
            vy: 0.0,
            vx: 0.0,
            drag: None,
            bubble: None,
            rng: Rng::new(seed),
            board: Board::default(),
            nag_at: 0,
            nags: 0,
            work_say_at: 0,
            clock: 0.0,
            clock_started: 0.0,
            turbo_until: 0,
            resume: None,
            bump_until: 0,
            fight: false,
            puppet: false,
            rest: Action::Guard,
            uid: seed.wrapping_mul(0x2545_f491_4f6c_dd1d) | 1,
            mount: None,
            carrying: None,
            grudge: None,
            look_at: None,
            friend: None,
            care_at: 0,
            vault_at: 0,
            mount_at: 0,
            dizzy_on_land: false,
            juggles: 0,
            juggle_live: false,
            land_cheer: None,
            juggle_best: 0,
            juggle_new_best: false,
            toy_look: None,
            senses: Default::default(),
            beat_seen: 0,
            popcorn_said: false,
            cursor_prev: (0.0, 0.0, 0),
            cursor_speed: 0.0,
            flee_at: 0,
            peek_side: 0,
            peek_behind: None,
            jealous_at: 0,
            troll: false,
            troll_at: 3 * 60_000,
            troll_out: None,
            troll_mode: 0,
            climb_plan: None,
            climb: None,
            hang_from: None,
            away_long: false,
            dream: 0,
            season: crate::season::Season::None,
            life: crate::life::Life::new(crate::life::Personality::Curious, now),
            host_try_at: 0,
            seek_host: false,
            known_hosts: Vec::new(),
            calling_until: 0,
            now,
        };
        sim.x = (work.left + (work.width() - sim.size().0) * (0.2 + 0.6 * sim.rng.next())).round();
        // o jeito vem da semente (sem gastar o sorteio): o app troca pelo que está salvo
        sim.life.personality = crate::life::PERSONALITIES[((seed >> 11) % 4) as usize];
        sim.say("oi!", now);
        sim
    }

    pub fn size(&self) -> (f32, f32) {
        (sprite::W * self.scale, sprite::H * self.scale)
    }

    pub fn action(&self) -> Action {
        self.action
    }

    #[cfg(test)]
    pub fn place(&self) -> Place {
        self.place
    }

    pub fn mood(&self) -> Mood {
        if self.react_to_agents {
            self.board.mood()
        } else {
            Mood::Idle
        }
    }

    pub fn frame(&self, d: &impl Desktop) -> Frame<'_> {
        let (w, h) = self.size();
        let (cx, cy) = d.cursor();
        let (mx, my) = (self.x + w / 2.0, self.feet - h * 0.55);
        // outro Clawd por perto e o cursor longe: olha para o outro
        let cursor_far = (cx - mx).abs() + (cy - my).abs() > 200.0 * self.scale / 3.0;
        let (cx, cy) = match (self.toy_look.filter(|l| l.2 > self.now), self.look_at) {
            (Some((x, y, _)), _) => (x, y),
            (None, Some(p)) if cursor_far => p,
            _ => (cx, cy),
        };
        let (mut ex, ey) = behavior::eye_offset(cx - mx, cy - my, 320.0 * self.scale / 3.0);
        if self.facing < 0 {
            ex = -ex;
        }
        // pendurado: o corpo fica para baixo da borda, só as mãos em cima
        let hang = if self.action == Action::Hang {
            h * 0.8
        } else if self.action == Action::Sit && self.troll_mode == 1 {
            // sentado em cima do X: afunda na barra de título
            h * 0.4
        } else {
            0.0
        };
        Frame {
            x: self.x,
            feet: self.feet + hang,
            action: self.action,
            t: (self.clock - self.clock_started).max(0.0) as u64,
            flip: self.facing < 0,
            eyes: (ex, ey),
            bubble: self.bubble.as_ref().filter(|(_, until)| *until > self.now).map(|(s, _)| s.as_str()),
            turbo: self.turbo(),
            body: self.body,
            kind: self.kind,
            skin: self.skin,
            tag: self.tag.as_deref(),
            hp: self.hp,
            catch_pad: self.action == Action::Fall && self.drag.is_none() && !self.fight,
            season: self.season,
            fall: !self.reduced_motion && !self.fight && self.season.fall().is_some(),
            clock: self.now,
            face: if self.fight { crate::life::Face::Normal } else { self.life.face() },
            night: !self.fight && self.life.clock.night(),
            tie: !self.fight && self.senses.meeting,
            dream: if self.action == Action::Sleep { self.dream } else { 0 },
            armed: self.puppet && self.hp.is_some(),
        }
    }

    /* ---------- O que está em volta ---------- */

    /// Repara no cursor (rápido para cima dele: foge) e em você voltando depois de muito tempo.
    fn notice(&mut self, d: &impl Desktop, now: u64) {
        let (w, h) = self.size();
        let c = d.cursor();
        let (px, py, pt) = self.cursor_prev;
        let dt = now.saturating_sub(pt) as f32;
        if dt > 0.0 && pt > 0 {
            let v = ((c.0 - px).powi(2) + (c.1 - py).powi(2)).sqrt() / dt;
            self.cursor_speed = self.cursor_speed * 0.6 + v * 0.4;
        }
        self.cursor_prev = (c.0, c.1, now);
        if self.fight || self.puppet || self.away {
            return;
        }
        // você voltou depois de um tempão (almoço, reunião longa): corre até perto do cursor
        let idle = d.idle_ms();
        if idle >= BACK_AFTER_MS {
            self.away_long = true;
        } else if self.away_long && idle < 1500 {
            self.away_long = false;
            if self.can_fetch() && self.place == Place::Ground && !self.reduced_motion {
                let x = c.0 - w / 2.0;
                let facing = if c.0 > self.center() { 1 } else { -1 };
                self.run_to(d, x, facing, Action::Celebrate, Some("você voltou! 🥳".to_string()), now);
                return;
            }
        }
        // travessura: o mouse chegou perto, sai correndo
        if self.troll_mode != 0 {
            let near = (c.0 - self.center()).abs() < w * 1.3 && (c.1 - (self.feet - h * 0.3)).abs() < h * 1.5;
            if near && matches!(self.action, Action::Sit | Action::Hang) {
                let line = if self.troll_mode == 1 { "tá bom, tá bom 😅" } else { "fui! 🏃" };
                self.troll_mode = 0;
                if let Some(x) = self.hang_from.take() {
                    self.x = x;
                }
                self.start(Action::Idle, now);
                self.come_down(now);
                self.chat(line, now);
                return;
            }
        }
        // o cursor vem voando para cima dele: sai correndo
        let calm = matches!(self.action, Action::Idle | Action::Walk | Action::Look | Action::Inspect | Action::Coin | Action::Checklist);
        let close = (c.0 - self.center()).abs() < w * 1.6 && c.1 > self.feet - h * 2.5 && c.1 < self.feet + h * 0.5;
        let fast = self.cursor_speed > FLEE_SPEED * self.scale / 3.0;
        if calm && close && fast && now >= self.flee_at && self.place == Place::Ground && !self.reduced_motion && self.then.is_none() && matches!(self.mood(), Mood::Idle) {
            self.flee_at = now + 25_000;
            self.flee_from(d, c.0, now);
            let line = if self.kind == crate::sprite::Kind::Cat { "fsssst! 🙀" } else { "aaah! 😱" };
            self.chat(line, now);
        }
    }

    /// Dá um jeito de fazer algo do que está em volta (vídeo, música, digitação, relógio, borda
    /// da tela, janelas, cursor). Devolve se começou alguma coisa.
    fn surroundings(&mut self, d: &impl Desktop, now: u64) -> bool {
        let (w, h) = self.size();
        self.peek_side = 0;
        self.peek_behind = None;
        self.climb_plan = None;
        let senses = self.senses;
        if senses.meeting || senses.quiet {
            // reunião (de gravata) ou modo foco: quietinho
            let quiet = if senses.meeting { [Action::Idle, Action::Read, Action::Checklist, Action::Look] } else { [Action::Computer, Action::Read, Action::Computer, Action::Checklist] };
            let a = quiet[(now / 13 % quiet.len() as u64) as usize];
            self.start(if Some(a) == self.prev { Action::Idle } else { a }, now);
            return true;
        }
        if senses.video && self.place == Place::Ground {
            self.start(Action::Popcorn, now);
            if !std::mem::replace(&mut self.popcorn_said, true) {
                self.chat("sessão pipoca! 🍿", now);
            }
            return true;
        }
        if !senses.video {
            self.popcorn_said = false;
        }
        if senses.music() && !self.reduced_motion {
            self.start(Action::Dance, now);
            if self.rng.chance(0.15) {
                self.chat("essa música é boa! 🎶", now);
            }
            return true;
        }
        if senses.typing_fast() && self.rng.chance(0.6) {
            self.start(Action::Computer, now);
            if self.rng.chance(0.2) {
                self.chat("digitando junto! ⌨️", now);
            }
            return true;
        }
        if self.reduced_motion {
            return false;
        }
        let work = self.work(d);
        let cat = self.kind == crate::sprite::Kind::Cat;
        let roll = self.rng.next();
        let c = d.cursor();
        match self.place {
            Place::Ground => {
                // o cursor perto do chão dele: corre atrás e dá o bote
                let near_floor = c.1 > self.feet - h * 3.0 && c.1 < self.feet + 40.0 && (c.0 - self.center()).abs() < 600.0;
                if near_floor && roll < if cat { 0.18 } else { 0.06 } {
                    let facing = if c.0 > self.center() { 1 } else { -1 };
                    let x = c.0 - w / 2.0 - facing as f32 * w * 0.6;
                    let line = if cat { "o laser! 🔴" } else { "vou te pegar!" };
                    self.run_to(d, x, facing, Action::Pounce, Some(line.to_string()), now);
                    return true;
                }
                let roll = self.rng.next();
                if cat && roll < 0.05 {
                    self.start(Action::ChaseTail, now);
                    self.chat("cadê meu rabo?! 🌀", now);
                    return true;
                }
                if roll < 0.10 {
                    // sentar no relógio da barra de tarefas
                    let m = self.life.clock.minute;
                    let line = format!("já são {:02}:{:02}! ⏰", m / 60, m % 60);
                    self.approach(d, work.right - w, -1, Action::Sit, Some(line), now);
                    return true;
                }
                let screen = screen_bounds(&d.monitors());
                let side: i8 = if self.center() < work.left + work.width() / 2.0 { -1 } else { 1 };
                let outer = if side < 0 { work.left <= screen.left + 1.0 } else { work.right >= screen.right - 1.0 };
                if roll < 0.15 && outer {
                    // espiar da borda da tela mais perto (só a borda de fora, não a entre monitores)
                    let edge = if side < 0 { work.left } else { work.right - w };
                    self.peek_side = side;
                    self.approach(d, edge, -side, Action::Peek, None, now);
                    return true;
                }
                // janelas que chegam até o chão: esconder atrás e espiar, ou escalar a lateral
                let tall: Vec<Win> = d
                    .windows()
                    .iter()
                    .filter(|win| win.rect.bottom >= work.bottom - 6.0 && win.rect.top > work.top + h * 2.0 && win.rect.width() > w * 3.0 && win.rect.left > work.left && win.rect.right < work.right)
                    .copied()
                    .collect();
                if tall.is_empty() {
                    return false;
                }
                let win = tall[((self.rng.next() * tall.len() as f32) as usize).min(tall.len() - 1)];
                let left_side = (win.rect.left - self.center()).abs() < (win.rect.right - self.center()).abs();
                if roll < 0.20 {
                    // atrás da janela, metade para fora, espiando
                    let x = if left_side { win.rect.left - w * 0.45 } else { win.rect.right - w * 0.55 };
                    self.peek_behind = Some(win.id);
                    self.approach(d, x, if left_side { -1 } else { 1 }, Action::Peek, Some("me acha! 🙈".to_string()), now);
                    return true;
                }
                if roll < 0.26 && d.is_spot_clear(win.id, win.rect.left + w, win.rect.top + 2.0) {
                    // escala pela lateral
                    let x = if left_side { win.rect.left - w * 0.7 } else { win.rect.right - w * 0.3 };
                    self.climb_plan = Some((win.id, win.rect));
                    self.approach(d, x, if left_side { 1 } else { -1 }, Action::Climb, None, now);
                    return true;
                }
                false
            }
            Place::Perch { rect, .. } => {
                // perto da quina: pendura um pouco
                if roll < 0.08 {
                    let right = self.center() > rect.left + rect.width() / 2.0;
                    self.hang_from = Some(self.x);
                    self.x = if right { rect.right - w * 0.25 } else { rect.left - w * 0.75 };
                    self.facing = if right { -1 } else { 1 };
                    self.start(Action::Hang, now);
                    let mut r = || self.rng.next();
                    if let Some(line) = behavior::phrase(Action::Hang, &mut r) {
                        self.chat(line, now);
                    }
                    return true;
                }
                false
            }
        }
    }

    /// Bocejo pega: o outro, perto, boceja também.
    pub fn catch_yawn(&mut self, other: &Sim, now: u64) {
        if other.action == Action::Yawn && now.saturating_sub(other.started) < 60 && self.free() && self.action != Action::Yawn {
            let close = (self.center() - other.center()).abs() < self.size().0 * 5.0;
            if close && self.rng.chance(0.6) {
                self.start(Action::Yawn, now);
                self.chat("aaahh… (bocejo pega!)", now);
            }
        }
    }

    /* ---------- Modo troll ---------- */

    /// De vez em quando (5 a 12 minutos), com o modo troll ligado, uma travessura. Nunca na
    /// janela que você está usando (só tampar um pedaço, quando você não está digitando), nem em
    /// reunião, nem com você longe.
    fn mischief(&mut self, d: &impl Desktop, now: u64) -> bool {
        if !self.troll || now < self.troll_at || self.senses.meeting || self.senses.quiet || d.idle_ms() > 60_000 || self.reduced_motion || self.then.is_some() {
            return false;
        }
        self.troll_at = now + 5 * 60_000 + (self.rng.next() * 7.0 * 60_000.0) as u64;
        let (w, h) = self.size();
        let focus = self.senses.focus;
        let roll = self.rng.next();
        match self.place {
            Place::Perch { id, rect } if id != focus => {
                if roll < 0.34 {
                    // pisa forte e a janela minimiza
                    self.troll_out = Some(Troll::Minimize(id));
                    self.start(Action::Jump, now);
                    self.chat("ops 🙊", now);
                } else if roll < 0.67 {
                    // senta em cima do X
                    self.troll_mode = 1;
                    self.approach(d, rect.right - w * 0.95, -1, Action::Sit, Some("esse X é meu 😼".to_string()), now);
                } else {
                    // empurra a janela uns pixels e disfarça
                    let left = self.center() < rect.left + rect.width() / 2.0;
                    let dx = if left { 1.0 } else { -1.0 } * 4.0 * self.scale;
                    self.facing = if left { 1 } else { -1 };
                    self.troll_out = Some(Troll::Push(id, dx));
                    self.start(Action::Grab, now);
                    self.chat("não fui eu 😇", now);
                }
                true
            }
            Place::Perch { id, .. } if id == focus && self.senses.typing < 0.3 => {
                // pendura no meio da borda e tampa um pedaço do que você está lendo
                self.troll_mode = 2;
                self.hang_from = Some(self.x);
                self.start(Action::Hang, now);
                self.chat("lendo o quê? 👀", now);
                true
            }
            Place::Ground => {
                // puxa o cursor de leve na direção dele e olha para o outro lado
                let c = d.cursor();
                let near = (c.0 - self.center()).abs() < 300.0 * self.scale / 3.0 && c.1 > self.feet - h * 4.0;
                if !near {
                    return false;
                }
                let toward = if c.0 > self.center() { -1.0 } else { 1.0 };
                self.troll_out = Some(Troll::Nudge(toward * 2.0 * self.scale, 0.0));
                self.facing = if c.0 > self.center() { -1 } else { 1 };
                self.start(Action::Look, now);
                self.chat("👀", now);
                true
            }
            _ => false,
        }
    }

    /// O que o modo troll pediu para o app fazer.
    pub fn take_troll(&mut self) -> Option<Troll> {
        self.troll_out.take()
    }

    /// Você clicou nele: desfez tudo.
    pub fn untroll(&mut self, now: u64) {
        self.troll_mode = 0;
        self.say("tá bom, desfiz 😇", now);
    }

    /* ---------- Brincadeiras novas ---------- */

    /// Esconde-esconde: vai se esconder atrás de uma janela que chega no chão ou na borda da
    /// tela. Devolve o meio de onde vai ficar (para quem procura), ou `None` se não tem onde.
    pub fn hide(&mut self, d: &impl Desktop, now: u64) -> Option<f32> {
        let (w, h) = self.size();
        if self.place != Place::Ground {
            return None;
        }
        let work = self.work(d);
        let screen = screen_bounds(&d.monitors());
        let mut spots: Vec<(f32, i8, Option<u64>)> = Vec::new();
        for win in d.windows() {
            let r = win.rect;
            let tall = r.bottom >= work.bottom - 6.0 && r.top > work.top + h * 2.0 && r.width() > w * 3.0 && r.left > work.left && r.right < work.right;
            if tall {
                spots.push((r.left - w * 0.45, -1, Some(win.id)));
                spots.push((r.right - w * 0.55, 1, Some(win.id)));
            }
        }
        if work.left <= screen.left + 1.0 {
            spots.push((work.left, -1, None));
        }
        if work.right >= screen.right - 1.0 {
            spots.push((work.right - w, 1, None));
        }
        // longe de onde está (senão não tem graça)
        spots.retain(|s| (s.0 + w / 2.0 - self.center()).abs() > w * 2.5);
        if spots.is_empty() {
            return None;
        }
        let (x, side, win) = spots[((self.rng.next() * spots.len() as f32) as usize).min(spots.len() - 1)];
        self.peek_side = if win.is_none() { side } else { 0 };
        self.peek_behind = win;
        self.run_to(d, x, if win.is_some() { side } else { -side }, Action::Peek, None, now);
        Some(x + w / 2.0)
    }

    /// Continua mais um pouco na ação de agora (esconde-esconde: segue escondido).
    pub fn extend(&mut self, ms: u64, now: u64) {
        if let Some(end) = self.ends {
            self.ends = Some(end.max(now + ms));
        }
    }

    /// Passam um pelo outro sem trombar até `until` (corrida).
    pub fn ghost(&mut self, until: u64) {
        self.bump_until = self.bump_until.max(until);
    }

    /// Vai até o castelinho (de `left` a `right`, no chão) pôr mais um bloco.
    pub fn build(&mut self, d: &impl Desktop, left: f32, right: f32, now: u64) -> bool {
        if !self.can_fetch() || !self.free() || self.then.is_some() {
            return false;
        }
        let (w, h) = self.size();
        let work = self.work(d);
        if d.work_area(left, self.feet - h / 2.0) != work {
            return false;
        }
        let from_left = left - w * 0.8 >= work.left;
        let x = if from_left { left - w * 0.8 } else { right - w * 0.2 };
        self.approach(d, x, if from_left { 1 } else { -1 }, Action::Build, Some("mais um bloquinho 🧱".to_string()), now);
        true
    }

    /// Você fez carinho no visitante: ciúmes!
    pub fn jealous(&mut self, d: &impl Desktop, x: f32, now: u64) {
        if !self.free() || self.away || now < self.jealous_at || !self.rng.chance(0.5) {
            return;
        }
        self.jealous_at = now + 60_000;
        let (w, _) = self.size();
        let left = self.center() < x;
        let to = if left { x - w * 1.6 } else { x + w * 0.6 };
        let lines = ["ei! e eu? 😤", "e o meu carinho?! 😾", "hmpf… 😒"];
        let line = lines[((self.rng.next() * 3.0) as usize).min(2)];
        self.approach(d, to, if left { 1 } else { -1 }, Action::Sulk, Some(line.to_string()), now);
    }

    /// Você arrastou um arquivo até ele: pega, olha com a lupa e comenta o nome.
    pub fn look_at_file(&mut self, name: &str, now: u64) {
        if self.fight || self.puppet || self.away {
            return;
        }
        self.then = None;
        self.start(Action::Inspect, now);
        let line = crate::senses::file_remark(name, self.rng.next());
        self.say(&line, now);
    }

    /* ---------- Brinquedos ---------- */

    /// Pode ir buscar um brinquedo agora (não está voando, lutando, sendo arrastado nem fora).
    pub fn can_fetch(&self) -> bool {
        !self.fight
            && !self.puppet
            && !self.away
            && self.drag.is_none()
            && self.mount.is_none()
            && self.carrying.is_none()
            && !behavior::airborne(self.action)
            && !matches!(self.action, Action::Eat | Action::Land | Action::Ouch | Action::Dizzy | Action::Throw)
    }

    /// No ar depois de um arremesso (ou caindo).
    pub fn flying(&self) -> bool {
        self.action == Action::Fall && self.drag.is_none()
    }

    pub fn face_toward(&mut self, x: f32) {
        self.facing = if x >= self.center() { 1 } else { -1 };
    }

    /// Olha para um ponto (um brinquedo no ar).
    pub fn look_toward(&mut self, x: f32, y: f32) {
        self.toy_look = Some((x, y, self.now + 300));
    }

    /// Vai até `x` com os pés em `feet`: correndo no mesmo chão, pulando se for outro. Não
    /// recomeça se já está indo para lá.
    pub fn fetch(&mut self, d: &impl Desktop, x: f32, feet: f32, now: u64) {
        if self.reduced_motion {
            return;
        }
        let same_floor = (feet - self.feet).abs() < 2.0;
        if same_floor {
            let (min_x, max_x, _) = self.bounds(d);
            let target = clamp(x, min_x, max_x);
            let going = behavior::stride(self.action).is_some() && (self.walk_to - target).abs() < 6.0;
            if going || (target - self.x).abs() < 3.0 {
                return;
            }
            self.then = None;
            self.walk_to = target;
            self.facing = if target > self.x { 1 } else { -1 };
            self.start(Action::Run, now);
        } else if self.action != Action::Leap {
            self.hop_to(d, x, feet, now);
        }
    }

    /// Joga ele com essa velocidade (pixels de tela por ms), como num arremesso.
    #[cfg(test)]
    pub fn toss(&mut self, vx: f32, vy: f32, now: u64) {
        self.fall(now);
        self.vx = vx;
        self.vy = vy;
        self.juggle_live = true;
    }

    /// Achou uma coisinha: pega e olha com a lupa.
    pub fn pick_up(&mut self, now: u64) {
        self.then = None;
        self.start(Action::Inspect, now);
        self.life.play(now);
    }

    /// Gatinho: dá uma patada no que está do lado.
    pub fn swat(&mut self, now: u64) {
        self.then = None;
        self.start(Action::Pounce, now);
        self.say("ops 😼", now);
    }

    /// Chegou um biscoito até ele: come, todo feliz.
    pub fn eat(&mut self, now: u64) {
        let line = self.life.feed(now);
        self.then = None;
        self.start(Action::Eat, now);
        self.say(line, now);
    }

    pub fn say(&mut self, text: &str, now: u64) {
        self.bubble = Some((text.to_string(), now + BUBBLE_MS));
    }

    /// Recado de gente (modo online): fica mais tempo e aparece mesmo no silencioso.
    pub fn note(&mut self, text: &str, now: u64) {
        self.bubble = Some((text.to_string(), now + NOTE_MS));
    }

    /// Lembrete (ponto, card): fala mesmo no silencioso, fica mais tempo e acena.
    pub fn remind(&mut self, text: &str, now: u64) {
        self.remind_doing(text, Action::Wave, now);
    }

    /// Lembrete fazendo a animação que combina (tomando água, se espreguiçando).
    pub fn remind_doing(&mut self, text: &str, action: Action, now: u64) {
        self.note(text, now);
        self.calling_until = now + NOTE_MS;
        if !self.busy() {
            self.start(action, now);
        }
    }

    /// Chamando você agora: um lembrete no balão, ou um agente esperando (mesmo com ele sem reagir
    /// aos agentes).
    pub fn calling(&self, now: u64) -> bool {
        (now < self.calling_until && self.bubble.is_some()) || matches!(self.board.mood(), Mood::NeedsYou { .. })
    }

    /// Fala por conta própria (o silencioso cala isto).
    pub fn chat(&mut self, text: &str, now: u64) {
        if !self.silent && !self.senses.meeting && !self.senses.quiet {
            self.say(text, now);
        }
    }

    pub fn turbo(&self) -> bool {
        self.now < self.turbo_until
    }

    fn speed(&self) -> f32 {
        if self.turbo() {
            TURBO_SPEED
        } else {
            1.0
        }
    }

    /// Chicotada (de brincadeira): ele leva um susto, reclama e volta ao que fazia, bem mais rápido.
    pub fn whip(&mut self, now: u64) {
        if self.drag.is_some() || behavior::airborne(self.action) {
            return;
        }
        if self.action != Action::Ouch {
            self.resume = match self.action {
                Action::Land | Action::Pet | Action::Celebrate | Action::Sleep | Action::Yawn => None,
                a => Some(a),
            };
        }
        self.now = self.now.max(now);
        self.turbo_until = now + TURBO_MS;
        self.start(Action::Ouch, now);
        let working = matches!(self.mood(), Mood::Working { .. });
        let lines: &[&str] = if working { &OUCH_WORK_LINES } else { &OUCH_LINES };
        let i = ((self.rng.next() * lines.len() as f32) as usize).min(lines.len() - 1);
        self.say(lines[i], now);
    }

    /// Levou uma pancada de outro Clawd: susto rápido, depois volta ao que fazia.
    fn bonk(&mut self, line: &str, now: u64) {
        if self.drag.is_some() || behavior::airborne(self.action) || self.action == Action::Ouch {
            return;
        }
        self.resume = match self.action {
            Action::Land | Action::Pet | Action::Celebrate | Action::Sleep | Action::Yawn | Action::Walk => None,
            a => Some(a),
        };
        self.start(Action::Ouch, now);
        self.chat(line, now);
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    /// Fecha o balão (clique nele).
    pub fn hush(&mut self) {
        self.bubble = None;
    }

    fn start(&mut self, action: Action, now: u64) {
        if action != self.action {
            self.prev = Some(self.action);
        }
        if self.action == Action::Peek && action != Action::Peek {
            self.peek_side = 0;
            self.peek_behind = None;
        }
        if (self.action == Action::Sit && action != Action::Sit) || (self.action == Action::Hang && action != Action::Hang) {
            self.troll_mode = 0;
        }
        if action == Action::Climb {
            self.climb = self.climb_plan.take();
        } else if self.action == Action::Climb {
            self.climb = None;
        }
        if action == Action::Sleep && self.action != Action::Sleep {
            self.dream = if self.life.needs.food < 0.5 {
                1
            } else if self.friend.is_some() {
                3
            } else {
                [2, 4, 5][(now / 7 % 3) as usize]
            };
        }
        self.action = action;
        self.started = now;
        self.clock_started = self.clock;
        let speed = if action == Action::Ouch { 1.0 } else { self.speed() };
        let mut r = || self.rng.next();
        self.ends = behavior::duration(action, &mut r).map(|ms| now + (ms as f32 / speed) as u64);
    }

    fn busy(&self) -> bool {
        self.fight || self.drag.is_some() || self.mount.is_some() || behavior::airborne(self.action) || self.action == Action::Land
    }

    /// Livre para reagir a outro Clawd (tirar satisfação, ajudar, fugir).
    pub fn free(&self) -> bool {
        !self.fight
            && !self.away
            && self.drag.is_none()
            && self.mount.is_none()
            && self.carrying.is_none()
            && self.place == Place::Ground
            && !behavior::airborne(self.action)
            && !matches!(self.action, Action::Land | Action::Pet | Action::Ouch | Action::Sleep | Action::Dizzy | Action::Throw | Action::Duck)
            && self.then.is_none()
            && self.exit.is_none()
            && matches!(self.mood(), Mood::Idle)
    }

    /// Pula por cima de `o` (pula-sela), caindo do outro lado.
    fn vault_over(&mut self, o: &Sim, now: u64) {
        let (w, h) = self.size();
        let dir = if o.center() > self.center() { 1.0 } else { -1.0 };
        let to = (o.center() + dir * w * 0.95 - w / 2.0, self.feet);
        self.facing = dir as i8;
        self.then = None;
        // sem a agachada do pulo para a janela: já vem correndo
        self.leap = Some(Leap { from: (self.x, self.feet), to, start: now.saturating_sub(behavior::CROUCH_MS), dur: 520.0, lift: h * 1.3, target: None });
        self.place = Place::Ground;
        self.start(Action::Vault, now);
        self.chat("pula-sela!", now);
    }

    /// Sai correndo para longe de `x` (o mais longe que der no chão onde está).
    pub fn flee_from(&mut self, d: &impl Desktop, x: f32, now: u64) {
        let (min_x, max_x, _) = self.bounds(d);
        let target = if x > self.center() { min_x } else { max_x };
        self.then = None;
        self.walk_to = target;
        self.facing = if target > self.x { 1 } else { -1 };
        self.start(Action::Flee, now);
    }

    /// Limites da borda esquerda do sprite e linha dos pés onde ele está.
    fn bounds(&self, d: &impl Desktop) -> (f32, f32, f32) {
        let (w, h) = self.size();
        match self.place {
            Place::Perch { rect, .. } => behavior::perch_stand(&Perch { left: rect.left, right: rect.right, top: rect.top }, (w, h)),
            Place::Ground => {
                let work = self.work(d);
                (work.left, (work.right - w).max(work.left), work.bottom)
            }
        }
    }

    fn work(&self, d: &impl Desktop) -> Rect {
        let (w, h) = self.size();
        d.work_area(self.x + w / 2.0, self.feet - h / 2.0)
    }

    fn perches(&self, d: &impl Desktop) -> Vec<(Win, Perch)> {
        d.windows().iter().map(|w| (*w, Perch { left: w.rect.left, right: w.rect.right, top: w.rect.top })).collect()
    }

    /* ---------- Mouse ---------- */

    /// Botão apertado em cima dele (o Windows só manda o clique nos pixels visíveis).
    pub fn grab(&mut self, cursor: (f32, f32), now: u64) {
        self.then = None;
        if self.action == Action::Fall && self.juggle_live && !self.fight {
            self.juggle(now);
        } else if !behavior::airborne(self.action) {
            self.juggles = 0;
            self.juggle_live = false;
        }
        self.drag = Some(Drag { offset: (cursor.0 - self.x, cursor.1 - self.feet), down_at: cursor, moved: false, trail: Vec::new() });
    }

    pub fn release(&mut self, d: &impl Desktop, now: u64) -> Released {
        let Some(drag) = self.drag.take() else { return Released::Nothing };
        let _ = d;
        if drag.moved {
            self.fall(now);
            // A força vem de como o mouse andava nos últimos ~100 ms.
            let recent: Vec<&(u64, f32, f32)> = drag.trail.iter().filter(|p| now.saturating_sub(p.0) <= 100).collect();
            if let (Some(a), Some(b)) = (recent.first(), recent.last()) {
                let dt = (b.0 - a.0) as f32;
                if dt >= 10.0 {
                    let max = THROW_MAX * self.scale;
                    let (vx, vy) = ((b.1 - a.1) / dt, (b.2 - a.2) / dt);
                    let speed = (vx * vx + vy * vy).sqrt();
                    let k = if speed > max { max / speed } else { 1.0 };
                    self.vx = vx * k;
                    self.vy = vy * k;
                    if self.vx.abs() > 0.05 {
                        self.facing = if self.vx > 0.0 { 1 } else { -1 };
                    }
                }
            }
            if !self.fight {
                self.juggle_live = true;
                self.life.play(now);
            }
            Released::Thrown
        } else if self.whip_mode {
            self.whip(now);
            Released::Whip
        } else if !behavior::airborne(self.action) {
            self.start(Action::Pet, now);
            if let Some(line) = self.life.pet(now) {
                self.say(line, now);
            } else {
                let mut r = || self.rng.next();
                if let Some(line) = behavior::phrase(Action::Pet, &mut r) {
                    self.say(line, now);
                }
            }
            Released::Pet
        } else {
            Released::Nothing
        }
    }

    /* ---------- Online ---------- */

    pub fn is_away(&self) -> bool {
        self.away
    }

    /// Saiu pela borda da tela agora: para onde e como (o app manda para o colega).
    pub fn take_exit(&mut self) -> Option<Flight> {
        self.exit.take()
    }

    /// Chega voando pela borda (`flight.side` é a borda por onde saiu do outro PC).
    pub fn enter(&mut self, d: &impl Desktop, flight: Flight, now: u64) {
        let (w, h) = self.size();
        let screen = screen_bounds(&d.monitors());
        let side = flight.side.opposite();
        // entra mais devagar do que saiu, para não atravessar a tela de uma vez
        let speed = (flight.vx.abs() * 0.5).clamp(0.3, 0.6) * self.scale;
        // entra pela altura em que saiu, mas nunca fora da área útil do monitor da borda
        let edge_x = if side == Side::Left { screen.left + 1.0 } else { screen.right - w - 1.0 };
        let work = d.work_area(edge_x + w / 2.0, screen.top + flight.y * screen.height());
        self.away = false;
        self.exit = None;
        self.drag = None;
        self.leave_at = None;
        self.no_exit_until = now + 2000;
        self.fall(now);
        // dentro de um monitor de verdade (com telas de tamanhos diferentes, a borda do conjunto
        // pode cair num canto sem tela)
        self.x = clamp(edge_x, work.left, (work.right - w).max(work.left));
        self.feet = clamp(screen.top + flight.y * screen.height(), work.top + h + 2.0, work.bottom);
        self.vx = if side == Side::Left { speed } else { -speed };
        self.vy = flight.vy * self.scale;
        self.facing = if self.vx > 0.0 { 1 } else { -1 };
    }

    /// Visitante: fica um tempo e depois volta para casa sozinho.
    pub fn visit(&mut self, now: u64) {
        self.leave_at = Some(now + VISIT_MIN_MS + (self.rng.next() * (VISIT_MAX_MS - VISIT_MIN_MS) as f32) as u64);
    }

    /// Vai embora agora: pula para fora pela borda mais perto (visitante voltando, ou o seu
    /// Clawd indo visitar alguém).
    pub fn leave(&mut self, now: u64) {
        self.leave_at = Some(now);
    }

    fn leap_out(&mut self, d: &impl Desktop, now: u64) {
        let (w, _) = self.size();
        let screen = screen_bounds(&d.monitors());
        let right = self.x + w / 2.0 > (screen.left + screen.right) / 2.0;
        self.fall(now);
        self.vx = if right { 1.5 } else { -1.5 } * self.scale;
        self.vy = -0.7 * self.scale;
        self.facing = if right { 1 } else { -1 };
        if !self.bubble.as_ref().is_some_and(|(_, until)| *until > now) {
            self.chat("tchau!", now);
        }
    }

    /// Desiste de sair (não tem mais para onde ir).
    pub fn stay(&mut self) {
        self.leave_at = None;
    }

    /// Força a volta (o colega sumiu da rede, ou ninguém pegou ele): reaparece aqui.
    pub fn come_back(&mut self, d: &impl Desktop, side: Side, now: u64) {
        let flight = Flight { side: side.opposite(), y: 0.5, vx: 0.8, vy: -0.4 };
        self.enter(d, flight, now);
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn center(&self) -> f32 {
        self.x + self.size().0 / 2.0
    }

    /// Livre para brincar com outro Clawd: no chão, sem fazer nada importante.
    pub fn can_meet(&self, now: u64) -> bool {
        self.mount.is_none()
            && self.carrying.is_none()
            && !matches!(self.action, Action::Dizzy | Action::Carry | Action::Throw | Action::Duck)
            && !self.fight
            && !self.away
            && self.drag.is_none()
            && self.place == Place::Ground
            && !behavior::airborne(self.action)
            && !matches!(self.action, Action::Land | Action::Pet | Action::Ouch | Action::Sleep)
            // visitante sempre tem hora para ir embora: só atrapalha se for logo
            && self.leave_at.map_or(true, |t| t > now + 10_000)
            && self.then.is_none()
            && self.exit.is_none()
            && now >= self.no_exit_until
            && !self.bubble.as_ref().is_some_and(|(_, until)| *until > now)
            && matches!(self.mood(), Mood::Idle)
    }

    /* ---------- Batalha (quem comanda é o `battle`) ---------- */

    pub fn fighting(&self) -> bool {
        self.fight
    }

    /// Pode começar uma batalha pedida (menu ou desafio): basta estar aqui, no chão, sem voar.
    /// Agente trabalhando ou balão aberto não impedem (a batalha foi pedida).
    pub fn can_fight(&self) -> bool {
        !self.fight
            && !self.away
            && self.drag.is_none()
            && self.place == Place::Ground
            // pousando no chão já serve (senão ele pode pular para uma janela logo depois)
            && !behavior::airborne(self.action)
            && self.exit.is_none()
    }

    /// Brincadeira comandada de fora (pega-pega, pedra-papel-tesoura…): parecido com a batalha, mas
    /// entre uma ação e outra ele fica `rest` (parado normal), sem barra de vida.
    pub fn set_script(&mut self, on: bool, rest: Action, now: u64) {
        self.set_fight(on, now);
        self.rest = if on { rest } else { Action::Guard };
    }

    /// Corre até `x` (borda esquerda) no chão onde está e, chegando, vira para `facing` e faz `action`.
    pub fn run_to(&mut self, d: &impl Desktop, x: f32, facing: i8, action: Action, line: Option<String>, now: u64) {
        self.approach(d, x, facing, action, line, now);
        if self.action == Action::Walk {
            self.action = Action::Run;
        }
    }

    /// Foge correndo até `x`, apavorado.
    pub fn flee_to(&mut self, d: &impl Desktop, x: f32, now: u64) {
        let (min_x, max_x, _) = self.bounds(d);
        self.then = None;
        self.walk_to = clamp(x, min_x, max_x);
        self.facing = if self.walk_to > self.x { 1 } else { -1 };
        self.start(Action::Flee, now);
    }

    /// Investida até `x`: corre bem rápido (encontrão).
    pub fn dash_to(&mut self, d: &impl Desktop, x: f32, now: u64) {
        let (min_x, max_x, _) = self.bounds(d);
        self.then = None;
        self.walk_to = clamp(x, min_x, max_x);
        self.facing = if self.walk_to > self.x { 1 } else { -1 };
        self.start(Action::Dash, now);
    }

    /// Pula até o ponto `(x, pés)`: em cima da janela que está ali, ou no chão de algum monitor.
    /// Devolve falso se lá não dá para ficar.
    pub fn hop_to(&mut self, d: &impl Desktop, x: f32, feet: f32, now: u64) -> bool {
        let (w, _) = self.size();
        let c = x + w / 2.0;
        let work = d.work_area(c, feet - 1.0);
        let x = clamp(x, work.left, work.right - w);
        let c = x + w / 2.0;
        let perch = d.windows().iter().find(|win| (win.rect.top - feet).abs() < 2.0 && c >= win.rect.left && c <= win.rect.right && d.is_spot_clear(win.id, c, win.rect.top + 2.0));
        let target = match perch {
            Some(win) => Some((win.id, win.rect)),
            None if (work.bottom - feet).abs() < 2.0 => None,
            None => return false,
        };
        self.leap_arc(d, (x, target.map_or(work.bottom, |(_, r)| r.top)), target, now);
        true
    }

    /// Salta passando por `(x, pés)` lá no alto e cai do outro lado, no mesmo chão (invasão).
    pub fn leap_over(&mut self, d: &impl Desktop, x: f32, feet: f32, now: u64) {
        let (min_x, max_x, _) = self.bounds(d);
        let to = clamp(self.x + 2.0 * (x - self.center()), min_x, max_x);
        let lift = (self.feet - feet).max(12.0 * self.scale);
        let target = if let Place::Perch { id, rect } = self.place { Some((id, rect)) } else { None };
        self.then = None;
        self.facing = if x >= self.center() { 1 } else { -1 };
        self.leap = Some(Leap { from: (self.x, self.feet), to: (to, self.feet), start: now, dur: clamp(420.0 + lift, 480.0, 900.0), lift, target });
        self.place = Place::Ground;
        self.start(Action::Leap, now);
    }

    /// Há quanto tempo (ms) ele está na ação de agora.
    pub fn action_age(&self, now: u64) -> u64 {
        now.saturating_sub(self.started)
    }

    /// Parado (não está andando, pulando nem voando): pronto para o próximo passo da batalha.
    pub fn settled(&self) -> bool {
        self.drag.is_none() && self.mount.is_none() && !behavior::airborne(self.action) && behavior::stride(self.action).is_none() && self.action != Action::Land && self.then.is_none()
    }

    /// Em cima de uma janela.
    pub fn perched(&self) -> bool {
        matches!(self.place, Place::Perch { .. })
    }

    /// Vai até ficar do lado de `o`: correndo, se estão no mesmo chão; pulando, se não.
    /// Devolve se pulou.
    pub fn chase(&mut self, o: &Sim, d: &impl Desktop, now: u64) -> bool {
        let w = (self.size().0 + o.size().0) / 2.0;
        let left = self.center() <= o.center();
        let x = if left { o.x - w * 0.9 } else { o.x + w * 0.9 };
        if same_floor(self, o, d) {
            self.run_to(d, x, if left { 1 } else { -1 }, self.rest, None, now);
            return false;
        }
        self.hop_to(d, x, o.feet, now) || self.hop_to(d, o.x, o.feet, now)
    }

    /// Foge de `o`: para outro monitor, para cima de uma janela longe dele, ou correndo para o
    /// lado mais longe. Devolve se pulou.
    pub fn escape(&mut self, o: &Sim, d: &impl Desktop, now: u64) -> bool {
        let (w, h) = self.size();
        let here = self.work(d);
        let others: Vec<Rect> = if self.multi_monitor { d.monitors().into_iter().filter(|m| *m != here).collect() } else { Vec::new() };
        let roll = self.rng.next();
        let pick = |rng: &mut Rng, n: usize| ((rng.next() * n as f32) as usize).min(n.saturating_sub(1));
        if !others.is_empty() && roll < 0.55 {
            let m = others[pick(&mut self.rng, others.len())];
            let x = m.left + 8.0 + self.rng.next() * (m.width() - w - 16.0).max(0.0);
            if self.hop_to(d, x, m.bottom, now) {
                return true;
            }
        }
        if roll < 0.85 {
            // uma janela neste monitor, com espaço em cima e longe de quem persegue
            let wins: Vec<Rect> = d
                .windows()
                .iter()
                .map(|win| win.rect)
                .filter(|r| r.width() > w * 1.6 && r.top > here.top + h + 20.0 && r.top < here.bottom - h && r.left < here.right && r.right > here.left)
                .collect();
            let spots: Vec<(f32, f32)> = wins
                .iter()
                .map(|r| (r.left + 4.0 + self.rng.next() * (r.width() - w - 8.0), r.top))
                .filter(|&(x, top)| (x - o.x).abs() > w * 2.0 || (top - o.feet).abs() > h)
                .collect();
            if !spots.is_empty() {
                let (x, top) = spots[pick(&mut self.rng, spots.len())];
                if self.hop_to(d, x, top, now) {
                    return true;
                }
            }
        }
        // corre para o lado mais longe de quem persegue
        let target = if o.center() > self.center() { self.x - 4000.0 } else { self.x + 4000.0 };
        self.flee_to(d, target, now);
        false
    }

    /// Pula-sela por cima de `o` (que está do lado).
    pub fn leapfrog(&mut self, o: &Sim, now: u64) {
        self.vault_over(o, now);
    }

    /// Duelo: quem manda é o jogador (o `duel`). Saindo, cai até o chão e volta à vida normal.
    pub fn set_puppet(&mut self, on: bool, now: u64) {
        self.puppet = on;
        self.fight = on;
        self.drag = None;
        self.then = None;
        self.leap = None;
        if on {
            self.place = Place::Ground;
        } else {
            self.hp = None;
            self.fall(now);
        }
    }

    pub fn puppet(&self) -> bool {
        self.puppet
    }

    /// Duelo: põe o Clawd onde o jogo diz, fazendo `action` há `t` ms.
    #[allow(clippy::too_many_arguments)]
    pub fn pose(&mut self, x: f32, feet: f32, facing: i8, action: Action, t: u64, hp: Option<f32>, now: u64) {
        self.now = self.now.max(now);
        self.x = x;
        self.feet = feet;
        self.facing = facing;
        if self.action != action {
            self.prev = Some(self.action);
            self.action = action;
        }
        self.clock_started = self.clock - t as f64;
        self.hp = hp;
    }

    /// Está em cima de uma janela: desce para o chão (para poder brigar).
    pub fn come_down(&mut self, now: u64) {
        if let Place::Perch { rect, .. } = self.place {
            if !behavior::airborne(self.action) && self.drag.is_none() {
                self.fall(now);
                // começa já abaixo do topo da janela, para não pousar nela de novo
                self.feet = rect.top + 1.0;
            }
        }
    }

    /// Entra ou sai do modo luta. Saindo, volta à vida normal no próximo quadro.
    pub fn set_fight(&mut self, on: bool, now: u64) {
        self.fight = on;
        if on {
            // a hora de ir embora continua marcada: só não sai no meio da luta
            self.drag = None;
        } else {
            self.hp = None;
            self.then = None;
            if !behavior::airborne(self.action) {
                self.ends = Some(now);
            }
        }
    }

    /// Faz um golpe (ou leva, ou cai nocauteado) agora.
    pub fn act(&mut self, action: Action, now: u64) {
        self.now = self.now.max(now);
        self.start(action, now);
    }

    /// Sai voando (nocaute).
    pub fn knock(&mut self, vx: f32, vy: f32, now: u64) {
        self.fall(now);
        self.vx = vx;
        self.vy = vy;
    }

    /// Anda até `x` (borda esquerda) e, chegando, vira para `facing` e faz `action`.
    pub fn approach(&mut self, d: &impl Desktop, x: f32, facing: i8, action: Action, line: Option<String>, now: u64) {
        let (min_x, max_x, _) = self.bounds(d);
        let target = clamp(x, min_x, max_x);
        self.then = Some(Then { action, facing, line });
        if self.reduced_motion || (target - self.x).abs() < 4.0 {
            self.next(d, now);
        } else {
            self.walk_to = target;
            self.start(Action::Walk, now);
        }
    }

    /// Pousou: amortece (ou fica tonto, se foi derrubado).
    fn touch_down(&mut self, now: u64) {
        self.juggle_over(now);
        let cheer = self.land_cheer.take();
        if std::mem::take(&mut self.dizzy_on_land) && !self.fight {
            self.start(Action::Dizzy, now);
        } else if let Some(action) = cheer.filter(|_| !self.fight) {
            self.start(action, now);
        } else {
            self.start(Action::Land, now);
        }
    }

    /// Pegou ele no ar sem ele tocar no chão: mais uma embaixadinha.
    fn juggle(&mut self, now: u64) {
        self.juggles += 1;
        let n = self.juggles;
        let record = self.juggle_best >= 3 && n == self.juggle_best + 1;
        let line = match n {
            _ if record => format!("{n}! recorde!"),
            3 => "3! embaixadinha!".into(),
            5 => "5! olha o controle!".into(),
            10 => "10!! craque!".into(),
            15 => "15! tá de brincadeira".into(),
            20 => "20!!! lenda!".into(),
            30 => "30?! para tudo!".into(),
            50 => "50!!! inacreditável".into(),
            100 => "100!!! chama a seleção".into(),
            _ => format!("{n}!"),
        };
        self.say(&line, now);
        // a partir de 5, risquinhos de velocidade
        if n >= 5 {
            self.turbo_until = self.turbo_until.max(now + 2500);
        }
    }

    /// Tocou no chão (ou numa janela): a sequência acabou. Fala como foi.
    fn juggle_over(&mut self, now: u64) {
        let n = std::mem::take(&mut self.juggles);
        self.juggle_live = false;
        if n == 0 || self.fight {
            return;
        }
        let record = n >= 3 && n > self.juggle_best;
        if n > self.juggle_best {
            self.juggle_best = n;
            self.juggle_new_best = true;
        }
        let line = if record {
            format!("recorde: {n} embaixadinhas!")
        } else if n >= 3 {
            format!("{n} embaixadinhas! (recorde: {})", self.juggle_best)
        } else {
            format!("{n}… caí!")
        };
        self.say(&line, now);
        self.land_cheer = match n {
            _ if record => Some(Action::Celebrate),
            10.. => Some(Action::Dance),
            5.. => Some(Action::Celebrate),
            _ => None,
        };
    }

    /// O recorde de embaixadinhas mudou desde a última vez (para salvar).
    pub fn take_juggle_best(&mut self) -> Option<u32> {
        std::mem::take(&mut self.juggle_new_best).then_some(self.juggle_best)
    }

    /// Embaixadinhas seguidas agora (0 fora de uma sequência).
    pub fn juggles(&self) -> u32 {
        self.juggles
    }

    fn fall(&mut self, now: u64) {
        self.then = None;
        self.place = Place::Ground;
        self.leap = None;
        self.vy = 0.0;
        self.vx = 0.0;
        self.start(Action::Fall, now);
    }

    /* ---------- Agentes ---------- */

    pub fn agent_event(&mut self, ev: &AgentEvent, now: u64) {
        let reaction = self.board.apply(ev, now);
        if !self.react_to_agents {
            return;
        }
        let Some(reaction) = reaction else { return };
        match reaction {
            Reaction::Hello(agent) => {
                self.chat(&format!("oi, {}!", agent.name()), now);
                self.seek_host = true;
                if !self.busy() {
                    self.start(Action::Wave, now);
                }
            }
            Reaction::Working(_, work) => {
                // Só comenta o trabalho de vez em quando, não a cada ferramenta.
                if now >= self.work_say_at {
                    self.chat(crate::agents::work_line(work), now);
                    self.work_say_at = now + WORK_SAY_EVERY_MS;
                }
                self.host_try_at = 0;
                if !self.busy() && self.action != work_action(work) {
                    self.ends = Some(now);
                }
            }
            Reaction::NeedsYou(agent) => {
                self.nags = 0;
                self.nag(agent, now);
            }
            Reaction::Done(agent) => {
                self.chat(&format!("{} terminou!", agent.name()), now);
                if !self.busy() {
                    self.start(Action::Celebrate, now);
                }
            }
            Reaction::Bye(agent) => self.chat(&format!("tchau, {}!", agent.name()), now),
        }
    }

    fn nag(&mut self, agent: Agent, now: u64) {
        if self.nags < NAG_TIMES {
            self.say(&format!("{} precisa de você!", agent.name()), now);
        }
        self.nags += 1;
        self.nag_at = now + NAG_EVERY_MS;
        if !self.busy() {
            self.start(Action::Wave, now);
        }
    }

    /* ---------- Passo da simulação ---------- */

    pub fn tick(&mut self, d: &impl Desktop, now: u64) {
        let dt = (now.saturating_sub(self.now) as f32).min(100.0);
        self.now = now;
        if self.away || self.puppet {
            self.board.expire(now);
            return;
        }
        if self.leave_at.is_some_and(|t| now >= t) && !self.busy() {
            self.leave_at = Some(now + 4000);
            self.leap_out(d, now);
        }
        self.clock += (dt * self.speed()) as f64;
        self.board.expire(now);
        if !self.fight {
            self.life.tick(dt, self.action == Action::Sleep, d.idle_ms() < 5 * 60_000, now);
        }
        let (w, h) = self.size();

        // de carona ou no colo: quem põe ele no lugar é o par (`together`)
        if let Some(m) = self.mount {
            if self.drag.is_none() && now <= m.seen + 300 {
                return;
            }
            // pegaram ele com o mouse, ou o de baixo sumiu: desce
            self.mount = None;
            self.mount_at = now + 6000;
            if self.drag.is_none() {
                self.fall(now);
            }
        }
        if self.carrying.is_some() && self.drag.is_some() {
            self.carrying = None;
        }

        // Abriu um terminal ou editor (de preferência com o Claude): ele vai até lá.
        let hosts: Vec<u64> = d.windows().iter().filter(|w| w.host >= 1).map(|w| w.id).collect();
        if hosts.iter().any(|id| !self.known_hosts.contains(id)) && self.react_to_agents {
            self.seek_host = true;
            if !self.busy() && self.action != Action::Wave {
                self.ends = Some(now);
            }
        }
        self.known_hosts = hosts;

        if let Some(drag) = &mut self.drag {
            let c = d.cursor();
            if (c.0 - drag.down_at.0).abs() + (c.1 - drag.down_at.1).abs() > 6.0 {
                drag.moved = true;
            }
            drag.trail.push((now, c.0, c.1));
            drag.trail.retain(|p| now.saturating_sub(p.0) <= 150);
            if drag.moved {
                self.x = c.0 - drag.offset.0;
                self.feet = c.1 - drag.offset.1;
                self.place = Place::Ground;
                if self.action != Action::Dangle {
                    self.start(Action::Dangle, now);
                }
            }
            return;
        }

        self.notice(d, now);

        // A janela embaixo dele mexeu, fechou ou ficou coberta: cai.
        if let Place::Perch { id, rect } = self.place {
            if self.action == Action::Hang {
                // pendurado na quina: só confere se a janela continua lá
                if d.window_rect(id) != Some(rect) {
                    if let Some(x) = self.hang_from.take() {
                        self.x = x;
                    }
                    self.fall(now);
                }
            } else if self.action != Action::Leap {
                match d.window_rect(id) {
                    Some(r) if (r.top - rect.top).abs() < 1.0 && (r.left - rect.left).abs() < 1.0 => {
                        if r.right != rect.right {
                            self.place = Place::Perch { id, rect: r };
                            if self.x + w / 2.0 > r.right {
                                self.fall(now);
                            }
                        } else if !d.is_spot_clear(id, self.x + w / 2.0, r.top + 2.0) {
                            self.fall(now);
                        }
                    }
                    _ => self.fall(now),
                }
            }
        }

        // No chão: segue a barra de tarefas e não sai da tela.
        if self.place == Place::Ground && !behavior::airborne(self.action) {
            let work = self.work(d);
            if self.feet < work.bottom - 1.0 {
                self.fall(now);
            } else {
                self.feet = work.bottom;
                if self.action == Action::Peek && self.peek_side != 0 {
                    // metade para fora da tela, espiando
                    self.x = if self.peek_side < 0 { work.left - w * 0.55 } else { work.right - w * 0.45 };
                } else {
                    self.x = clamp(self.x, work.left, (work.right - w).max(work.left));
                }
            }
        }

        match self.action {
            a if behavior::stride(a).is_some() => {
                let step = WALK_SPEED * self.scale * dt * self.speed() * behavior::stride(a).unwrap_or(1.0);
                let (min_x, max_x, _) = self.bounds(d);
                let target = clamp(self.walk_to, min_x, max_x);
                if (target - self.x).abs() <= step {
                    self.x = target;
                    self.ends = Some(now);
                } else {
                    self.facing = if target > self.x { 1 } else { -1 };
                    self.x += step * self.facing as f32;
                }
            }
            Action::Leap | Action::Vault => {
                if let Some(leap) = self.leap {
                    let t = (now.saturating_sub(leap.start) as f32 - behavior::CROUCH_MS as f32) / leap.dur;
                    if t >= 0.0 {
                        let (x, feet) = behavior::leap_position(leap.from, leap.to, t, leap.lift);
                        self.x = x;
                        self.feet = feet;
                    }
                    if t >= 1.0 {
                        self.leap = None;
                        match leap.target {
                            Some((id, rect)) if d.window_rect(id) == Some(rect) => {
                                self.place = Place::Perch { id, rect };
                                self.touch_down(now);
                            }
                            Some(_) => self.fall(now),
                            None => {
                                self.place = Place::Ground;
                                self.touch_down(now);
                            }
                        }
                    }
                } else {
                    self.ends = Some(now);
                }
            }
            Action::Fall => {
                let gravity = behavior::GRAVITY * self.scale / 3.0;
                let screen = screen_bounds(&d.monitors());
                let prev = self.feet;
                // de lado: resistência do ar e quique nas bordas da tela
                self.vx *= 1.0 - AIR_DRAG * dt;
                self.x += self.vx * dt;
                if self.x < screen.left || self.x + w > screen.right {
                    if self.online && !self.fight && now >= self.no_exit_until && self.vx.abs() >= EXIT_SPEED * self.scale {
                        let side = if self.x < screen.left { Side::Left } else { Side::Right };
                        let y = ((self.feet - screen.top) / screen.height()).clamp(0.0, 1.0);
                        self.exit = Some(Flight { side, y, vx: self.vx / self.scale, vy: self.vy / self.scale });
                        self.away = true;
                        self.bubble = None;
                        self.juggles = 0;
                        self.juggle_live = false;
                        return;
                    }
                    self.x = clamp(self.x, screen.left, screen.right - w);
                    self.vx = -self.vx * BOUNCE_WALL;
                    self.facing = if self.vx >= 0.0 { 1 } else { -1 };
                }
                let floor = self.work(d).bottom;
                let impact = self.vy + gravity * dt;
                let (mut feet, vy, landed) = behavior::step_fall(self.feet, self.vy, dt, floor, gravity);
                self.vy = vy;
                // teto
                if feet - h < screen.top {
                    feet = screen.top + h;
                    self.vy = self.vy.abs() * BOUNCE_WALL;
                }
                self.feet = feet;
                let perches = self.perches(d);
                let list: Vec<Perch> = perches.iter().map(|p| p.1).collect();
                let work = self.work(d);
                let hit = if self.vy >= 0.0 {
                    behavior::landing_perch(&list, self.x, prev, feet, &work, (w, h))
                        .filter(|&i| d.is_spot_clear(perches[i].0.id, self.x + w / 2.0, perches[i].0.rect.top + 2.0))
                } else {
                    None
                };
                if let Some(i) = hit {
                    let win = perches[i].0;
                    self.feet = win.rect.top;
                    self.vx = 0.0;
                    self.place = Place::Perch { id: win.id, rect: win.rect };
                    self.touch_down(now);
                } else if landed {
                    if impact > BOUNCE_MIN * self.scale * 2.0 {
                        // quica e continua indo para o lado (tocou no chão: acabou a sequência)
                        self.vy = -impact * BOUNCE_FLOOR;
                        self.vx *= 0.7;
                        self.juggle_over(now);
                    } else {
                        self.vx = 0.0;
                        self.place = Place::Ground;
                        self.touch_down(now);
                    }
                }
            }
            Action::Climb => match self.climb {
                Some((id, rect)) if d.window_rect(id) == Some(rect) => {
                    self.feet -= CLIMB_SPEED * self.scale * dt * self.speed();
                    if self.feet <= rect.top {
                        // chegou em cima: sobe na janela
                        self.feet = rect.top;
                        let inside = if self.center() < rect.left + rect.width() / 2.0 { rect.left + 2.0 } else { rect.right - w - 2.0 };
                        self.x = inside;
                        self.climb = None;
                        self.place = Place::Perch { id, rect };
                        self.touch_down(now);
                    }
                }
                _ => self.fall(now),
            },
            Action::Balloon => {
                let top = self.work(d).top + h + 8.0;
                if self.place != Place::Ground {
                    self.place = Place::Ground;
                }
                self.feet = (self.feet - BALLOON_RISE * self.scale * dt).max(top);
            }
            _ => {}
        }

        if let Mood::NeedsYou { agent } = self.mood() {
            if now >= self.nag_at && !self.busy() {
                self.nag(agent, now);
            }
        }

        // dançando com música: cada batida recomeça o passinho (dança no ritmo)
        if self.action == Action::Dance && self.senses.beat_at > self.beat_seen {
            self.beat_seen = self.senses.beat_at;
            self.clock_started = self.clock;
        }
        if self.ends.is_some_and(|end| now >= end) && self.action == Action::Hang {
            if let Some(x) = self.hang_from.take() {
                self.x = x;
            }
        }
        if self.ends.map_or(false, |end| now >= end) {
            if self.action == Action::Ouch {
                match self.resume.take() {
                    Some(a) => self.start(a, now),
                    None => self.next(d, now),
                }
            } else if self.action == Action::Balloon {
                self.fall(now);
            } else {
                self.next(d, now);
            }
        }
        // Dormindo e você voltou: acorda.
        if self.action == Action::Sleep && d.idle_ms() < 1500 && now.saturating_sub(self.started) > 2000 {
            self.start(Action::Yawn, now);
        }
    }

    fn next(&mut self, d: &impl Desktop, now: u64) {
        if let Some(then) = self.then.take() {
            self.facing = then.facing;
            self.start(then.action, now);
            if let Some(line) = then.line {
                self.chat(&line, now);
            }
            return;
        }
        if self.fight {
            self.start(self.rest, now);
            return;
        }
        let (w, h) = self.size();
        let perched = matches!(self.place, Place::Perch { .. });
        let (min_x, max_x, _) = self.bounds(d);
        let room = max_x - min_x;

        if self.seek_host && !self.reduced_motion {
            self.seek_host = false;
            if self.try_leap_to_host(d, now) {
                return;
            }
        }

        let mood = self.mood();
        let action = match mood {
            Mood::NeedsYou { .. } => Action::Wave,
            Mood::Working { work, .. } => {
                if !self.reduced_motion && now >= self.host_try_at && self.try_leap_to_host(d, now) {
                    return;
                }
                work_action(work)
            }
            Mood::Idle => {
                let can_leap = !self.reduced_motion && self.perches(d).iter().any(|(_, p)| behavior::perch_usable(p, &self.work(d), (w, h)));
                let opts = PickOptions {
                    reduced_motion: self.reduced_motion,
                    inactive_ms: d.idle_ms(),
                    // Mesa e telescópio só em janelas largas.
                    perched: perched && room < w * 1.6,
                    can_leap,
                    weights: Some(self.life.weights()),
                };
                if !self.fight && self.mischief(d, now) {
                    return;
                }
                if d.idle_ms() < behavior::DROWSY_AFTER_MS && !self.fight && self.surroundings(d, now) {
                    return;
                }
                // a vida pede antes (fome, emburrado, espirro…); dormindo de sono não
                if d.idle_ms() < behavior::DROWSY_AFTER_MS && !self.fight {
                    if let Some(urge) = self.life.urge(&mut self.rng, now) {
                        let ok = match urge.action {
                            Action::Trip => self.place == Place::Ground && !self.reduced_motion,
                            _ => true,
                        };
                        if ok {
                            if urge.action == Action::Sulk {
                                // de costas para o cursor
                                self.facing = if d.cursor().0 > self.center() { -1 } else { 1 };
                            }
                            self.start(urge.action, now);
                            if let Some(line) = urge.line {
                                self.chat(line, now);
                            }
                            return;
                        }
                    }
                }
                let mut r = || self.rng.next();
                behavior::pick_next(self.prev.or(Some(self.action)), &mut r, opts)
            }
        };

        match action {
            Action::Walk => {
                let mut r = || self.rng.next();
                self.walk_to = behavior::pick_walk_target(self.x, min_x, max_x, &mut r);
                // outro Clawd no mesmo chão: às vezes vai para perto dele
                if let Some(fx) = self.friend.filter(|_| self.rng.chance(0.3)) {
                    let side = if fx > self.x { -1.0 } else { 1.0 };
                    self.walk_to = clamp(fx + side * w * 1.3, min_x, max_x);
                }
                if (self.walk_to - self.x).abs() < 4.0 {
                    self.start(Action::Idle, now);
                    return;
                }
            }
            Action::Leap => {
                if !self.start_leap(d, now, None) {
                    self.start(Action::Idle, now);
                }
                return;
            }
            a if behavior::side_prop(a) => self.facing = behavior::facing_with_room(self.x, min_x, max_x),
            _ => {}
        }
        self.start(action, now);
        if matches!(mood, Mood::Idle) {
            let mut r = || self.rng.next();
            if let Some(line) = behavior::phrase(action, &mut r) {
                self.chat(line, now);
            }
        }
    }

    /// Pula para outra janela (ou para o chão, se estiver em cima de uma). `only`: só essas janelas.
    fn start_leap(&mut self, d: &impl Desktop, now: u64, only: Option<&[u64]>) -> bool {
        let (w, h) = self.size();
        let work = self.work(d);
        let current = match self.place {
            Place::Perch { id, .. } => Some(id),
            Place::Ground => None,
        };
        let perches = self.perches(d);
        let list: Vec<Perch> = perches
            .iter()
            .map(|(win, p)| {
                let allowed = only.map_or(true, |ids| ids.contains(&win.id));
                // Janelas fora da lista viram poleiros impossíveis.
                if allowed { *p } else { Perch { left: 0.0, right: 0.0, top: f32::MIN } }
            })
            .collect();
        let exclude = current.and_then(|id| perches.iter().position(|(win, _)| win.id == id));

        let others: Vec<Rect> = if only.is_none() && self.multi_monitor {
            d.monitors().into_iter().filter(|m| !(m.left <= self.x + w / 2.0 && self.x + w / 2.0 < m.right && m.top <= self.feet - 1.0 && self.feet - 1.0 <= m.bottom)).collect()
        } else {
            Vec::new()
        };
        let down = only.is_none() && current.is_some() && self.rng.chance(0.35);
        let away = !others.is_empty() && current.is_none() && self.rng.chance(OTHER_MONITOR_CHANCE);
        let target = if away {
            // o monitor mais perto (de lado), num ponto qualquer do chão dele
            let center = self.x + w / 2.0;
            let m = *others
                .iter()
                .min_by(|a, b| {
                    let da = (a.left.max(center.min(a.right)) - center).abs();
                    let db = (b.left.max(center.min(b.right)) - center).abs();
                    da.total_cmp(&db)
                })
                .unwrap();
            let x = (m.left + 8.0 + self.rng.next() * (m.width() - w - 16.0).max(0.0)).round();
            Some((None, (x, m.bottom)))
        } else if down {
            let mut r = || self.rng.next();
            let x = behavior::pick_walk_target(self.x, work.left, work.right - w, &mut r);
            Some((None, (x, work.bottom)))
        } else {
            let mut found = None;
            for _ in 0..4 {
                let mut r = || self.rng.next();
                let Some((i, x)) = behavior::pick_perch(&list, (self.x, self.feet), &work, (w, h), &mut r, exclude) else { break };
                let win = perches[i].0;
                if d.is_spot_clear(win.id, x + w / 2.0, win.rect.top + 2.0) {
                    found = Some((Some((win.id, win.rect)), (x, win.rect.top)));
                    break;
                }
            }
            found
        };
        let Some((perch, to)) = target else { return false };
        self.leap_arc(d, to, perch, now);
        let mut r = || self.rng.next();
        if only.is_none() {
            if let Some(line) = behavior::phrase(Action::Leap, &mut r) {
                self.chat(line, now);
            }
        }
        true
    }

    /// O arco do pulo até `to` (em cima da janela `perch`, ou no chão).
    fn leap_arc(&mut self, d: &impl Desktop, to: (f32, f32), perch: Option<(u64, Rect)>, now: u64) {
        let (w, h) = self.size();
        let work = self.work(d);
        let from = (self.x, self.feet);
        self.then = None;
        self.facing = if to.0 >= from.0 { 1 } else { -1 };
        let dx = (to.0 - from.0).abs();
        // o arco não passa do topo da tela (nem no monitor de saída, nem no de chegada)
        let top = work.top.max(d.work_area(to.0 + w / 2.0, to.1 - 1.0).top);
        let room = (from.1.min(to.1) - h - top - 8.0 - (to.1 - from.1).abs() * 0.12).max(0.0);
        let lift = (40.0 * self.scale / 3.0).max(dx * 0.18).min(room);
        let dur = if dx > 1000.0 { behavior::leap_duration(dx, to.1 - from.1).max(1400.0) } else { behavior::leap_duration(dx, to.1 - from.1) };
        self.leap = Some(Leap { from, to, start: now, dur, lift, target: perch });
        self.place = Place::Ground;
        self.start(Action::Leap, now);
    }

    /// Enquanto um agente trabalha, ele vai para cima do terminal ou editor (se ainda não está lá).
    fn try_leap_to_host(&mut self, d: &impl Desktop, now: u64) -> bool {
        self.host_try_at = now + HOST_RETRY_MS;
        let best = d.windows().iter().map(|w| w.host).max().unwrap_or(0);
        if best == 0 {
            return false;
        }
        if let Place::Perch { id, .. } = self.place {
            if d.windows().iter().any(|w| w.id == id && w.host == best) {
                return false;
            }
        }
        let ids: Vec<u64> = d.windows().iter().filter(|w| w.host == best).map(|w| w.id).collect();
        self.start_leap(d, now, Some(&ids))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::parse_event;
    use std::cell::Cell;

    struct Fake {
        work: Rect,
        wins: Vec<Win>,
        cursor: Cell<(f32, f32)>,
        idle: u64,
        /// Outros monitores, além de `work`.
        extra: Vec<Rect>,
    }

    impl Desktop for Fake {
        fn work_area(&self, x: f32, _: f32) -> Rect {
            self.monitors().into_iter().find(|m| m.left <= x && x < m.right).unwrap_or(self.work)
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
            self.cursor.get()
        }
        fn idle_ms(&self) -> u64 {
            self.idle
        }
        fn monitors(&self) -> Vec<Rect> {
            self.extra.iter().copied().chain(Some(self.work)).collect()
        }
    }

    fn desk() -> Fake {
        Fake {
            work: Rect::new(0.0, 0.0, 1920.0, 1040.0),
            wins: vec![Win { id: 7, rect: Rect::new(400.0, 300.0, 1300.0, 900.0), host: 2 }],
            cursor: Cell::new((1800.0, 100.0)),
            idle: 0,
            extra: Vec::new(),
        }
    }

    fn run(sim: &mut Sim, d: &Fake, from: u64, ms: u64) -> u64 {
        let mut t = from;
        while t < from + ms {
            t += 33;
            sim.tick(d, t);
        }
        t
    }

    /// Um Clawd parado no chão em `x` (sem agente trabalhando, nada no caminho).
    fn calm(d: &Fake, x: f32, seed: u64) -> (Sim, u64) {
        let mut sim = Sim::new(d, 3.0, seed, 0);
        let t = run(&mut sim, d, 0, 400);
        sim.place = Place::Ground;
        sim.feet = 1040.0;
        sim.x = x;
        sim.then = None;
        sim.start(Action::Idle, t);
        (sim, t)
    }

    #[test]
    fn climbs_up_the_side_of_a_window_and_stands_on_top() {
        let mut d = desk();
        d.wins = vec![Win { id: 9, rect: Rect::new(600.0, 500.0, 1200.0, 1040.0), host: 0 }];
        let (mut sim, t) = calm(&d, 500.0, 3);
        let w = sim.size().0;
        sim.climb_plan = Some((9, d.wins[0].rect));
        sim.approach(&d, 600.0 - w * 0.7, 1, Action::Climb, None, t);
        let mut t = t;
        let mut climbed = false;
        for _ in 0..600 {
            t += 33;
            sim.tick(&d, t);
            climbed |= sim.action() == Action::Climb && sim.feet < 1000.0;
            if sim.perched() {
                break;
            }
        }
        assert!(climbed, "subiu pela lateral");
        assert!(sim.perched() && sim.feet == 500.0, "feet={} {:?}", sim.feet, sim.action());
        assert!(sim.center() > 600.0 && sim.center() < 1200.0);
    }

    #[test]
    fn hangs_from_the_corner_and_comes_back_up() {
        let mut d = desk();
        d.wins = vec![Win { id: 9, rect: Rect::new(600.0, 500.0, 1200.0, 900.0), host: 0 }];
        let (mut sim, t) = calm(&d, 1100.0, 3);
        sim.place = Place::Perch { id: 9, rect: d.wins[0].rect };
        sim.feet = 500.0;
        let before = sim.x;
        sim.hang_from = Some(sim.x);
        sim.x = 1200.0 - sim.size().0 * 0.25;
        sim.start(Action::Hang, t);
        let f = sim.frame(&d);
        assert!(f.feet > 500.0, "o corpo fica para baixo da borda");
        let mut t = t;
        for _ in 0..30 {
            t += 33;
            sim.tick(&d, t);
            assert!(sim.perched(), "não cai pendurado");
        }
        let end = t + 8000;
        while sim.action() == Action::Hang && t < end {
            t += 33;
            sim.tick(&d, t);
        }
        assert_eq!(sim.x, before, "voltou para cima da janela");
    }

    #[test]
    fn peeks_from_the_edge_half_off_screen() {
        let mut d = desk();
        d.wins.clear();
        let (mut sim, t) = calm(&d, 1700.0, 3);
        let w = sim.size().0;
        sim.peek_side = 1;
        sim.approach(&d, 1920.0 - w, -1, Action::Peek, None, t);
        let mut t = t;
        let mut out = false;
        for _ in 0..300 {
            t += 33;
            sim.tick(&d, t);
            out |= sim.action() == Action::Peek && sim.x + w > 1920.0 + w * 0.3;
        }
        assert!(out, "metade para fora");
        assert!(sim.x + w <= 1920.0 + 0.5 || sim.action() == Action::Peek);
    }

    #[test]
    fn music_makes_him_dance_and_meetings_make_him_quiet() {
        let mut d = desk();
        d.wins.clear();
        let (mut sim, mut t) = calm(&d, 800.0, 3);
        sim.senses.sound = 0.3;
        sim.ends = Some(t);
        t += 33;
        sim.tick(&d, t);
        assert_eq!(sim.action(), Action::Dance);
        sim.senses.meeting = true;
        sim.ends = Some(t);
        t += 33;
        sim.tick(&d, t);
        assert!(matches!(sim.action(), Action::Idle | Action::Read | Action::Checklist | Action::Look), "{:?}", sim.action());
        assert!(sim.frame(&d).tie, "gravata");
        sim.hush();
        sim.chat("oi", t);
        assert!(sim.frame(&d).bubble.is_none(), "quieto na reunião");
    }

    #[test]
    fn coming_back_after_a_long_time_he_runs_to_you() {
        let mut d = desk();
        d.wins.clear();
        let (mut sim, t) = calm(&d, 300.0, 3);
        d.idle = 30 * 60_000;
        let mut t = run(&mut sim, &d, t, 200);
        d.idle = 0;
        d.cursor.set((1500.0, 1000.0));
        t += 33;
        sim.tick(&d, t);
        assert!(matches!(sim.action(), Action::Run | Action::Walk), "{:?}", sim.action());
        let end = t + 15_000;
        let mut cheered = None;
        while t < end && cheered.is_none() {
            t += 33;
            sim.tick(&d, t);
            if sim.action() == Action::Celebrate {
                cheered = Some(sim.center());
            }
        }
        let at = cheered.expect("comemorou");
        assert!((at - 1500.0).abs() < 100.0, "{at}");
    }

    #[test]
    fn a_puppet_goes_where_the_duel_says_and_comes_back_to_life() {
        let d = desk();
        let mut sim = Sim::new(&d, 3.0, 42, 0);
        let t = run(&mut sim, &d, 0, 2000);
        sim.set_puppet(true, t);
        assert!(sim.fighting() && sim.puppet());
        sim.pose(300.0, 950.0, -1, Action::Kick, 250, Some(0.5), t);
        // a simulação dele fica parada: não cai nem anda sozinho
        let t = run(&mut sim, &d, t, 500);
        let f = sim.frame(&d);
        assert_eq!((f.x, f.feet, f.flip, f.action, f.t, f.hp), (300.0, 950.0, true, Action::Kick, 250, Some(0.5)));
        sim.set_puppet(false, t);
        assert!(!sim.fighting() && sim.frame(&d).hp.is_none());
        let t = run(&mut sim, &d, t, 1500);
        assert_eq!(sim.feet, 1040.0, "caiu até o chão");
        let _ = t;
    }

    #[test]
    fn stays_on_screen_for_a_long_time() {
        let d = desk();
        let mut sim = Sim::new(&d, 3.0, 42, 0);
        let mut t = 0;
        let mut perched = false;
        for _ in 0..20_000 {
            t += 33;
            sim.tick(&d, t);
            let (w, h) = sim.size();
            assert!(sim.x >= -1.0 && sim.x + w <= 1921.0, "x={} {:?}", sim.x, sim.action());
            assert!(sim.feet - h >= -1.0 && sim.feet <= 1040.5, "feet={} {:?}", sim.feet, sim.action());
            perched |= matches!(sim.place(), Place::Perch { .. });
        }
        assert!(perched, "nunca subiu na janela em 11 minutos");
    }

    #[test]
    fn falls_when_the_window_closes_and_lands_on_the_floor() {
        let mut d = desk();
        let mut sim = Sim::new(&d, 3.0, 1, 0);
        sim.place = Place::Perch { id: 7, rect: d.wins[0].rect };
        sim.x = 600.0;
        sim.feet = 300.0;
        sim.start(Action::Idle, 0);
        d.wins.clear();
        let t = run(&mut sim, &d, 0, 40);
        assert_eq!(sim.action(), Action::Fall);
        run(&mut sim, &d, t, 2000);
        assert_eq!(sim.place(), Place::Ground);
        assert_eq!(sim.feet, 1040.0);
    }

    #[test]
    fn falls_when_the_window_moves() {
        let mut d = desk();
        let mut sim = Sim::new(&d, 3.0, 1, 0);
        sim.place = Place::Perch { id: 7, rect: d.wins[0].rect };
        sim.x = 600.0;
        sim.feet = 300.0;
        sim.start(Action::Computer, 0);
        d.wins[0].rect = Rect::new(450.0, 350.0, 1350.0, 950.0);
        run(&mut sim, &d, 0, 40);
        assert_eq!(sim.action(), Action::Fall);
    }

    #[test]
    fn a_falling_clawd_lands_on_a_window_below() {
        let d = desk();
        let mut sim = Sim::new(&d, 3.0, 1, 0);
        sim.x = 700.0;
        sim.feet = 100.0;
        sim.fall(0);
        run(&mut sim, &d, 0, 1500);
        assert!(matches!(sim.place(), Place::Perch { id: 7, .. }));
        assert_eq!(sim.feet, 300.0);
    }

    #[test]
    fn drag_and_drop() {
        let d = desk();
        let mut sim = Sim::new(&d, 3.0, 1, 0);
        sim.x = 100.0;
        sim.grab((130.0, 1020.0), 0);
        d.cursor.set((800.0, 200.0));
        sim.tick(&d, 33);
        assert_eq!(sim.action(), Action::Dangle);
        assert_eq!((sim.x, sim.feet), (770.0, 220.0));
        sim.release(&d, 40);
        assert_eq!(sim.action(), Action::Fall);
        run(&mut sim, &d, 40, 1500);
        assert!(matches!(sim.place(), Place::Perch { id: 7, .. }));
    }

    /// Arrasta de `from` até `to` em `ms` e solta.
    fn fling(sim: &mut Sim, d: &Fake, from: (f32, f32), to: (f32, f32), ms: u64) -> u64 {
        sim.x = from.0 - 30.0;
        sim.feet = from.1 + 20.0;
        sim.grab(from, 0);
        let steps = (ms / 16).max(1);
        let mut t = 0;
        for i in 1..=steps {
            let k = i as f32 / steps as f32;
            d.cursor.set((from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k));
            t += 16;
            sim.tick(d, t);
        }
        sim.release(d, t);
        t
    }

    /// Pega ele onde está e joga para cima (de `t` em diante). Devolve a hora em que soltou.
    fn toss(sim: &mut Sim, d: &Fake, t: u64) -> u64 {
        let at = (sim.x + 30.0, sim.feet - 20.0);
        d.cursor.set(at);
        sim.grab(at, t);
        let mut t = t;
        for i in 1..=8 {
            t += 16;
            d.cursor.set((at.0, at.1 - 30.0 * i as f32));
            sim.tick(d, t);
        }
        sim.release(d, t);
        t
    }

    #[test]
    fn catching_him_in_the_air_counts_keepy_ups_until_he_touches_the_ground() {
        let d = desk();
        let mut sim = Sim::new(&d, 3.0, 1, 0);
        sim.x = 120.0;
        sim.start(Action::Idle, 0);
        // o primeiro arremesso, do chão, ainda não conta
        let mut t = toss(&mut sim, &d, 10);
        assert_eq!((sim.action(), sim.juggles()), (Action::Fall, 0));
        assert!(sim.frame(&d).catch_pad, "voando: área de pegar maior");
        for n in 1..=5 {
            t += 120;
            sim.tick(&d, t);
            assert_eq!(sim.action(), Action::Fall, "ainda no ar ({n})");
            t = toss(&mut sim, &d, t);
            assert_eq!(sim.juggles(), n);
        }
        assert!(sim.turbo(), "5 seguidas: risquinhos de velocidade");
        assert_eq!(sim.take_juggle_best(), None, "o recorde só conta quando acaba");
        // agora deixa cair: acabou, e foi recorde
        let t = run(&mut sim, &d, t, 2500);
        assert_eq!(sim.juggles(), 0);
        assert_eq!(sim.take_juggle_best(), Some(5));
        assert_eq!(sim.take_juggle_best(), None);
        assert!(!sim.frame(&d).catch_pad, "no chão: hitbox normal");
        // pegar do chão e jogar de novo começa do zero
        let mut t = toss(&mut sim, &d, t + 2000);
        t += 120;
        sim.tick(&d, t);
        toss(&mut sim, &d, t);
        assert_eq!(sim.juggles(), 1);
    }

    #[test]
    fn a_bounce_on_the_floor_ends_the_keepy_ups() {
        let d = desk();
        let mut sim = Sim::new(&d, 3.0, 1, 0);
        sim.x = 120.0;
        sim.start(Action::Idle, 0);
        let mut t = toss(&mut sim, &d, 10);
        t += 120;
        sim.tick(&d, t);
        t = toss(&mut sim, &d, t);
        assert_eq!(sim.juggles(), 1);
        // cai, quica no chão e ainda está no ar: pegar agora não vale
        let floor = 1040.0;
        while sim.feet < floor - 0.5 || sim.vy > 0.0 {
            t += 16;
            sim.tick(&d, t);
            assert!(t < 10_000);
        }
        assert_eq!(sim.juggles(), 0, "tocou no chão");
        if sim.action() == Action::Fall {
            sim.grab((sim.x + 30.0, sim.feet - 20.0), t);
            assert_eq!(sim.juggles(), 0);
        }
        assert_eq!(sim.take_juggle_best(), Some(1));
    }

    #[test]
    fn a_strong_throw_flies_far_and_a_gentle_one_drops() {
        let mut d = desk();
        d.wins.clear();
        let mut strong = Sim::new(&d, 3.0, 1, 0);
        let t = fling(&mut strong, &d, (300.0, 600.0), (700.0, 500.0), 160);
        assert!(strong.vx > 1.0, "vx={}", strong.vx);
        run(&mut strong, &d, t, 4000);
        assert!(strong.x > 1000.0, "foi só até {}", strong.x);
        assert_eq!(strong.feet, 1040.0);

        let mut gentle = Sim::new(&d, 3.0, 1, 0);
        let t = fling(&mut gentle, &d, (300.0, 600.0), (330.0, 600.0), 600);
        run(&mut gentle, &d, t, 4000);
        assert!((gentle.x - 300.0).abs() < 60.0, "x={}", gentle.x);
    }

    #[test]
    fn a_throw_bounces_off_the_screen_edge() {
        let mut d = desk();
        d.wins.clear();
        let mut sim = Sim::new(&d, 3.0, 1, 0);
        let mut t = fling(&mut sim, &d, (1500.0, 500.0), (1850.0, 450.0), 100);
        let mut bounced = false;
        for _ in 0..200 {
            t += 16;
            sim.tick(&d, t);
            assert!(sim.x + sim.size().0 <= 1920.5);
            bounced |= sim.vx < 0.0;
        }
        assert!(bounced);
    }

    #[test]
    fn leaps_to_the_other_monitor() {
        let mut d = desk();
        d.wins.clear();
        d.extra = vec![Rect::new(1920.0, 0.0, 3840.0, 1080.0)];
        let mut went = false;
        for seed in 1..60 {
            let mut sim = Sim::new(&d, 3.0, seed, 0);
            sim.x = 1500.0;
            sim.feet = 1040.0;
            if sim.start_leap(&d, 0, None) && sim.leap.unwrap().to.0 >= 1920.0 {
                run(&mut sim, &d, 0, 3000);
                assert!(sim.x >= 1920.0, "x={}", sim.x);
                assert_eq!(sim.feet, 1080.0);
                went = true;
                break;
            }
        }
        assert!(went, "nunca pulou para o outro monitor");

        let mut sim = Sim::new(&d, 3.0, 5, 0);
        sim.multi_monitor = false;
        sim.x = 1500.0;
        for _ in 0..30 {
            assert!(!sim.start_leap(&d, 0, None) || sim.leap.unwrap().to.0 < 1920.0);
        }
    }

    #[test]
    fn wanders_across_two_monitors_without_leaving_them() {
        let mut d = desk();
        d.extra = vec![Rect::new(1920.0, 200.0, 3200.0, 1000.0)];
        let mut sim = Sim::new(&d, 3.0, 11, 0);
        // um jeito que pula normalmente (o preguiçoso pula menos)
        sim.life.personality = crate::life::Personality::Curious;
        let mut t = 0;
        let mut visited = false;
        for _ in 0..60_000 {
            t += 33;
            sim.tick(&d, t);
            let (w, h) = sim.size();
            // espiando, metade dele fica para fora da tela de propósito
            let peek = if sim.action() == Action::Peek { w * 0.6 } else { 0.0 };
            assert!(sim.x >= -1.0 - peek && sim.x + w <= 3201.0 + peek, "x={} {:?}", sim.x, sim.action());
            assert!(sim.feet - h >= -1.0 && sim.feet <= 1040.5, "feet={} {:?}", sim.feet, sim.action());
            visited |= sim.x >= 1920.0 && sim.action() != Action::Leap;
        }
        assert!(visited, "nunca foi para o segundo monitor");
    }

    #[test]
    fn the_whip_makes_him_hurry_back_to_work() {
        let mut d = desk();
        d.wins.clear();
        let mut sim = Sim::new(&d, 3.0, 2, 0);
        sim.start(Action::Computer, 0);
        let t = run(&mut sim, &d, 0, 500);
        let normal_end = sim.ends.unwrap();
        sim.whip(t);
        assert_eq!(sim.action(), Action::Ouch);
        assert!(sim.frame(&d).bubble.is_some());
        assert!(sim.frame(&d).turbo);
        let t = run(&mut sim, &d, t, 1000);
        assert_eq!(sim.action(), Action::Computer, "voltou ao que fazia");
        // a mesma atividade agora acaba bem antes e a animação corre mais rápido
        let left = sim.ends.unwrap() - t;
        assert!(left < normal_end - 500, "{left}");
        let f0 = sim.frame(&d).t;
        run(&mut sim, &d, t, 1000);
        assert!(sim.frame(&d).t - f0 >= 2000);
        // passa depois de um tempo
        run(&mut sim, &d, t, TURBO_MS + 500);
        assert!(!sim.frame(&d).turbo);
    }

    #[test]
    fn walks_faster_in_turbo() {
        let mut d = desk();
        d.wins.clear();
        let mut sim = Sim::new(&d, 3.0, 2, 0);
        sim.x = 100.0;
        sim.walk_to = 1800.0;
        sim.start(Action::Walk, 0);
        let t = run(&mut sim, &d, 0, 1000);
        let slow = sim.x - 100.0;
        sim.whip(t);
        let t = run(&mut sim, &d, t, 900);
        let x = sim.x;
        run(&mut sim, &d, t, 1000);
        assert!(sim.x - x > slow * 1.8, "{} vs {}", sim.x - x, slow);
    }

    #[test]
    fn silent_mode_keeps_quiet_but_still_calls_you() {
        let d = desk();
        let mut sim = Sim::new(&d, 3.0, 5, 0);
        sim.silent = true;
        sim.hush();
        sim.start(Action::Idle, 0);
        let mut t = 0;
        for _ in 0..3000 {
            t += 33;
            sim.tick(&d, t);
            assert!(sim.frame(&d).bubble.is_none(), "falou {:?}", sim.frame(&d).bubble);
        }
        let ev = parse_event(r#"{"agent":"claude","data":{"hook_event_name":"PreToolUse","tool_name":"Edit","session_id":"s"}}"#).unwrap();
        sim.agent_event(&ev, t);
        assert!(sim.frame(&d).bubble.is_none());
        let ev = parse_event(r#"{"agent":"claude","data":{"hook_event_name":"Notification","session_id":"s","message":"Claude needs your permission"}}"#).unwrap();
        sim.agent_event(&ev, t);
        assert_eq!(sim.frame(&d).bubble, Some("Claude precisa de você!"));
    }

    #[test]
    fn online_a_strong_throw_leaves_through_the_edge() {
        let mut d = desk();
        d.wins.clear();
        let mut sim = Sim::new(&d, 3.0, 1, 0);
        sim.online = true;
        let mut t = fling(&mut sim, &d, (1500.0, 500.0), (1850.0, 450.0), 100);
        let mut exit = None;
        for _ in 0..200 {
            t += 16;
            sim.tick(&d, t);
            if let Some(f) = sim.take_exit() {
                exit = Some(f);
                break;
            }
        }
        let f = exit.expect("não saiu pela borda");
        assert_eq!(f.side, Side::Right);
        assert!(f.vx > EXIT_SPEED && f.y > 0.0 && f.y < 1.0, "{f:?}");
        assert!(sim.is_away());
        // longe, ele não se mexe nem cai
        let (x, feet) = (sim.x, sim.feet);
        run(&mut sim, &d, t, 2000);
        assert_eq!((sim.x, sim.feet), (x, feet));

        // um arremesso fraco só quica
        let mut soft = Sim::new(&d, 3.0, 1, 0);
        soft.online = true;
        let mut t = fling(&mut soft, &d, (1700.0, 900.0), (1760.0, 900.0), 300);
        for _ in 0..300 {
            t += 16;
            soft.tick(&d, t);
            assert!(soft.take_exit().is_none());
        }
    }

    #[test]
    fn a_visitor_flies_in_from_the_other_side_and_later_goes_home() {
        let mut d = desk();
        d.wins.clear();
        let mut sim = Sim::new(&d, 3.0, 4, 0);
        sim.online = true;
        // saiu pela direita do outro PC: entra pela esquerda daqui
        sim.enter(&d, Flight { side: Side::Right, y: 0.4, vx: 0.9, vy: -0.1 }, 0);
        assert!(sim.x < 10.0 && sim.vx > 0.0);
        let t = run(&mut sim, &d, 0, 3000);
        assert!(sim.x > 100.0, "x={}", sim.x);
        assert_eq!(sim.feet, 1040.0);
        assert!(sim.take_exit().is_none());

        sim.visit(t);
        sim.leave(t);
        let mut t = t;
        let mut exit = None;
        for _ in 0..2000 {
            t += 16;
            sim.tick(&d, t);
            if let Some(f) = sim.take_exit() {
                exit = Some(f);
                break;
            }
        }
        assert!(exit.is_some(), "não foi embora");
    }

    #[test]
    fn going_on_a_visit_and_coming_back_stays_home() {
        let mut d = desk();
        d.wins.clear();
        let mut sim = Sim::new(&d, 3.0, 4, 0);
        sim.online = true;
        let t = run(&mut sim, &d, 0, 3000);
        sim.say("vou visitar a Ana!", t);
        sim.leave(t);
        let mut t = t;
        let mut exit = None;
        for _ in 0..2000 {
            t += 16;
            sim.tick(&d, t);
            if let Some(f) = sim.take_exit() {
                exit = Some(f);
                break;
            }
        }
        let f = exit.expect("não saiu para a visita");
        // voltou: não sai de novo sozinho
        sim.enter(&d, Flight { side: f.side.opposite(), ..f }, t + 60_000);
        let mut t = t + 60_000;
        for _ in 0..1000 {
            t += 16;
            sim.tick(&d, t);
            assert!(sim.take_exit().is_none(), "saiu de novo logo depois de voltar");
        }
    }

    #[test]
    fn notes_show_even_when_silent_and_last_longer() {
        let d = desk();
        let mut sim = Sim::new(&d, 3.0, 4, 0);
        sim.silent = true;
        sim.note("Vini diz: bora almoçar?", 0);
        sim.tick(&d, 8000);
        assert_eq!(sim.frame(&d).bubble, Some("Vini diz: bora almoçar?"));
        sim.tick(&d, 10_500);
        assert_eq!(sim.frame(&d).bubble, None);
    }

    #[test]
    fn two_clawds_meet_face_to_face_and_play_together() {
        let mut d = desk();
        d.wins.clear();
        let mut home = Sim::new(&d, 3.0, 4, 0);
        let mut guest = Sim::new(&d, 3.0, 9, 0);
        let t = run(&mut home, &d, 0, 2000);
        run(&mut guest, &d, 0, 2000);
        home.x = 200.0;
        guest.x = 1200.0;
        home.start(Action::Idle, t);
        guest.start(Action::Idle, t);
        home.hush();
        guest.hush();
        assert!(home.can_meet(t) && guest.can_meet(t) && same_floor(&home, &guest, &d));
        meet_up(&mut home, &mut guest, &d, Meet::Dance, ("Vini", "Ana"), t);
        let mut t = t;
        let mut danced = (false, false);
        for _ in 0..1500 {
            t += 16;
            home.tick(&d, t);
            guest.tick(&d, t);
            if home.action() == Action::Dance && guest.action() == Action::Dance {
                danced = (true, true);
                break;
            }
        }
        assert_eq!(danced, (true, true), "home={:?} guest={:?}", home.action(), guest.action());
        // lado a lado, um de frente para o outro
        let (w, _) = home.size();
        assert!(home.x < guest.x && guest.x - home.x < w * 1.3, "home={} guest={}", home.x, guest.x);
        assert_eq!((home.facing, guest.facing), (1, -1));
        assert_eq!(home.frame(&d).bubble, Some("dança comigo, Ana!"));
        // falando (um recado, por exemplo), ele não começa outra brincadeira
        assert!(!home.can_meet(t));
    }

    /// Dois Clawds parados no chão, um ao lado do outro.
    fn pair_on_floor(d: &Fake) -> (Sim, Sim, u64) {
        let mut a = Sim::new(d, 3.0, 4, 0);
        let mut b = Sim::new(d, 3.0, 9, 0);
        let t = run(&mut a, d, 0, 2000);
        run(&mut b, d, 0, 2000);
        for s in [&mut a, &mut b] {
            s.start(Action::Idle, t);
            s.hush();
        }
        (a, b, t)
    }

    #[test]
    fn a_thrown_clawd_knocks_the_other_one_over() {
        let mut d = desk();
        d.wins.clear();
        let (mut a, mut b, t) = pair_on_floor(&d);
        b.x = 800.0;
        a.x = 800.0 - 30.0;
        a.fall(t);
        a.vx = 1.2;
        a.vy = 0.0;
        assert_eq!(collide(&mut a, &mut b, t), Bump::Knock);
        assert_eq!(b.action(), Action::Fall);
        assert!(b.vx > 0.5 && b.vy < 0.0, "b voa para a direita: vx={} vy={}", b.vx, b.vy);
        assert!(a.vx < 0.0, "a quica para trás");
        assert_eq!(b.frame(&d).bubble, Some("ei!"));
        // logo em seguida não conta de novo
        assert_eq!(collide(&mut a, &mut b, t + 16), Bump::None);
        // e o derrubado cai no chão de novo
        run(&mut b, &d, t, 3000);
        assert_eq!(b.feet, 1040.0);
    }

    #[test]
    fn falling_on_the_head_bounces() {
        let mut d = desk();
        d.wins.clear();
        let (mut a, mut b, t) = pair_on_floor(&d);
        a.x = b.x;
        a.fall(t);
        a.feet = b.feet - b.size().1 * 0.6;
        a.vy = 0.8;
        assert_eq!(collide(&mut a, &mut b, t), Bump::Head);
        assert!(a.vy < 0.0, "quicou para cima");
        assert_eq!(b.action(), Action::Ouch);
    }

    /// Roda os dois juntos (cada um no seu passo e o par) por `ms`.
    fn run_pair(a: &mut Sim, b: &mut Sim, d: &Fake, mut t: u64, ms: u64) -> (u64, Vec<Bump>) {
        let mut bumps = Vec::new();
        let end = t + ms;
        while t < end {
            t += 16;
            a.tick(d, t);
            b.tick(d, t);
            let bump = together(a, b, d, t);
            if bump != Bump::None {
                bumps.push(bump);
            }
        }
        (t, bumps)
    }

    #[test]
    fn falling_on_the_head_sometimes_rides_along() {
        let mut d = desk();
        d.wins.clear();
        let mut rides = 0;
        for seed in 0..30u64 {
            let mut a = Sim::new(&d, 3.0, seed * 3 + 1, 0);
            let mut b = Sim::new(&d, 3.0, seed * 7 + 2, 0);
            let t = run(&mut a, &d, 0, 2000);
            run(&mut b, &d, 0, 2000);
            // os dois de pé no chão (no meio de um pulo, o de baixo cairia)
            b.feet = b.work(&d).bottom;
            b.place = Place::Ground;
            b.start(Action::Idle, t);
            a.x = b.x;
            a.fall(t);
            a.feet = b.feet - b.size().1 * 0.6;
            a.vy = 0.8;
            if together(&mut a, &mut b, &d, t) != Bump::Ride {
                continue;
            }
            rides += 1;
            assert_eq!(a.action(), Action::Ride);
            // o de baixo anda: o de cima vai junto, sentado na cabeça
            // anda para o lado que tem espaço (perto da borda, a caminhada acabaria antes)
            b.walk_to = if b.x < 900.0 { b.x + 300.0 } else { b.x - 300.0 };
            b.start(Action::Walk, t);
            let (t, _) = run_pair(&mut a, &mut b, &d, t, 600);
            assert!((a.center() - b.center()).abs() < 1.0, "seed {seed}: {:?} {:?} {} {}", a.action(), b.action(), a.center(), b.center());
            assert_eq!(a.feet, b.feet - 10.0 * 3.0);
            // depois de um tempo desce e cai no chão
            let (_, _) = run_pair(&mut a, &mut b, &d, t, 10_000);
            assert!(a.mount.is_none() && b.carrying.is_none());
            assert_ne!(a.action(), Action::Ride);
        }
        assert!(rides >= 5, "só {rides} caronas em 30");
    }

    #[test]
    fn grabbing_the_rider_with_the_mouse_takes_it_off() {
        let mut d = desk();
        d.wins.clear();
        let (mut a, mut b, t) = pair_on_floor(&d);
        a.mount = Some(Mount { base: b.uid, kind: MountKind::Ride, until: t + 60_000, seen: t });
        b.carrying = Some(a.uid);
        a.start(Action::Ride, t);
        let (t, _) = run_pair(&mut a, &mut b, &d, t, 100);
        a.grab((a.x + 10.0, a.feet - 10.0), t);
        run_pair(&mut a, &mut b, &d, t, 100);
        assert!(a.mount.is_none() && b.carrying.is_none());
    }

    #[test]
    fn a_clawd_thrown_at_one_who_sees_it_can_be_caught_or_dodged() {
        let mut d = desk();
        d.wins.clear();
        let (mut caught, mut dodged, mut knocked) = (0, 0, 0);
        for seed in 0..40u64 {
            let mut a = Sim::new(&d, 3.0, seed * 5 + 1, 0);
            let mut b = Sim::new(&d, 3.0, seed * 11 + 3, 0);
            let t = run(&mut a, &d, 0, 2000);
            run(&mut b, &d, 0, 2000);
            b.start(Action::Idle, t);
            b.x = 800.0;
            b.facing = -1;
            a.x = 770.0;
            a.fall(t);
            a.vx = 1.0;
            a.vy = 0.0;
            a.feet = b.feet - 3.0;
            match together(&mut a, &mut b, &d, t) {
                Bump::Catch => {
                    caught += 1;
                    assert_eq!(b.action(), Action::Carry);
                    let (t, _) = run_pair(&mut a, &mut b, &d, t, 200);
                    assert!(a.feet < b.feet - 30.0, "no alto");
                    // depois põe no chão ou arremessa; o de baixo volta ao normal
                    run_pair(&mut a, &mut b, &d, t, 6000);
                    assert!(a.mount.is_none() && b.carrying.is_none());
                    assert_ne!(b.action(), Action::Carry);
                }
                Bump::Dodge => dodged += 1,
                Bump::Knock => {
                    knocked += 1;
                    assert!(b.dizzy_on_land && b.grudge.is_some());
                }
                other => panic!("semente {seed}: {other:?}"),
            }
        }
        assert!(caught > 3 && dodged > 3 && knocked > 3, "pegou {caught}, desviou {dodged}, caiu {knocked}");
    }

    #[test]
    fn knocked_over_it_lands_dizzy_then_goes_after_the_one_who_did_it() {
        let mut d = desk();
        d.wins.clear();
        let (mut a, mut b, t) = pair_on_floor(&d);
        b.x = 800.0;
        b.facing = 1; // de costas: não vê chegando
        a.x = 770.0;
        a.fall(t);
        a.vx = 1.2;
        a.vy = 0.0;
        assert_eq!(together(&mut a, &mut b, &d, t), Bump::Knock);
        let mut t = t;
        let mut dizzy = false;
        let mut taunted = false;
        for _ in 0..800 {
            t += 16;
            a.tick(&d, t);
            b.tick(&d, t);
            together(&mut a, &mut b, &d, t);
            dizzy |= b.action() == Action::Dizzy;
            taunted |= b.action() == Action::Taunt || b.then.as_ref().is_some_and(|th| th.action == Action::Taunt);
        }
        assert!(dizzy, "caiu tonto");
        assert!(taunted, "foi tirar satisfação");
    }

    #[test]
    fn walking_into_each_other_sometimes_leapfrogs() {
        let mut d = desk();
        d.wins.clear();
        let mut vaults = 0;
        for seed in 0..30u64 {
            let mut a = Sim::new(&d, 3.0, seed * 13 + 1, 0);
            let mut b = Sim::new(&d, 3.0, seed * 17 + 2, 0);
            let t = run(&mut a, &d, 0, 2000);
            run(&mut b, &d, 0, 2000);
            for s in [&mut a, &mut b] {
                s.feet = 1040.0;
                s.place = Place::Ground;
            }
            b.start(Action::Idle, t);
            b.x = 900.0;
            a.x = 800.0;
            a.walk_to = 1300.0;
            a.start(Action::Walk, t);
            // até o pula-sela; depois, até ele pousar do outro lado
            let mut t = t;
            let mut vaulted = false;
            for _ in 0..160 {
                t += 16;
                a.tick(&d, t);
                b.tick(&d, t);
                vaulted |= together(&mut a, &mut b, &d, t) == Bump::Vault;
                if vaulted && a.action() != Action::Vault {
                    break;
                }
            }
            if vaulted {
                vaults += 1;
                assert!(a.x > b.x, "passou para o outro lado");
                assert_eq!(a.feet, 1040.0);
            }
        }
        assert!(vaults >= 5, "só {vaults} pula-selas em 30");
    }

    #[test]
    fn they_look_at_each_other_when_close() {
        let mut d = desk();
        d.wins.clear();
        let (mut a, mut b, t) = pair_on_floor(&d);
        a.x = 700.0;
        b.x = 850.0;
        a.facing = 1;
        // cursor longe, à esquerda: mesmo assim os olhos vão para o outro (à direita)
        d.cursor.set((10.0, 1000.0));
        a.start(Action::Idle, t);
        together(&mut a, &mut b, &d, t);
        assert!(a.frame(&d).eyes.0 > 0.0);
    }

    #[test]
    fn on_the_floor_they_do_not_overlap() {
        let mut d = desk();
        d.wins.clear();
        let (mut a, mut b, t) = pair_on_floor(&d);
        a.x = 900.0;
        b.x = 905.0;
        let mut t = t;
        for _ in 0..60 {
            t += 16;
            collide(&mut a, &mut b, t);
        }
        let (al, _, ar, _) = hitbox(&a);
        let (bl, _, br, _) = hitbox(&b);
        assert!(ar.min(br) - al.max(bl) <= 0.0, "ainda sobrepostos");
        assert!(a.x < b.x);
    }

    #[test]
    fn a_visitor_with_time_left_is_free_to_play_and_fight() {
        let mut d = desk();
        d.wins.clear();
        let (mut a, mut b, t) = pair_on_floor(&d);
        b.online = true;
        b.visit(t);
        assert!(b.can_meet(t), "visitante recém-chegado tem que poder brincar");
        // indo embora já já: não começa brincadeira
        b.leave(t + 5000);
        assert!(!b.can_meet(t));
        // batalha pedida: agente trabalhando e balão aberto não impedem
        a.say("compilando…", t);
        assert!(!a.can_meet(t) && a.can_fight());
    }

    #[test]
    fn coming_down_from_a_window_to_fight() {
        let d = desk();
        let mut sim = Sim::new(&d, 3.0, 4, 0);
        sim.place = Place::Perch { id: 7, rect: Rect::new(400.0, 300.0, 1300.0, 900.0) };
        sim.feet = 300.0;
        sim.start(Action::Idle, 0);
        assert!(!sim.can_fight());
        sim.come_down(0);
        let mut t = 0;
        while !sim.can_fight() && t < 4000 {
            t += 16;
            sim.tick(&d, t);
        }
        assert!(sim.can_fight(), "não desceu ({:?})", sim.action());
        assert_eq!(sim.feet, 1040.0, "desceu até o chão, não para a mesma janela");
    }

    #[test]
    fn a_visitor_enters_on_a_real_monitor_even_with_uneven_screens() {
        // monitor da esquerda mais baixo: a borda esquerda, no alto, não tem tela
        let mut d = desk();
        d.wins.clear();
        d.work = Rect::new(1920.0, 0.0, 3840.0, 1040.0);
        d.extra = vec![Rect::new(0.0, 600.0, 1920.0, 1640.0)];
        let mut sim = Sim::new(&d, 3.0, 4, 0);
        sim.online = true;
        sim.enter(&d, Flight { side: Side::Right, y: 0.05, vx: 0.9, vy: 0.0 }, 0);
        let (w, _) = sim.size();
        let on_some = [d.work, d.extra[0]].iter().any(|m| sim.x >= m.left && sim.x + w <= m.right && sim.feet <= m.bottom && sim.feet > m.top);
        assert!(on_some, "entrou fora das telas: x={} feet={}", sim.x, sim.feet);
    }

    #[test]
    fn coming_back_lands_at_home() {
        let mut d = desk();
        d.wins.clear();
        let mut sim = Sim::new(&d, 3.0, 4, 0);
        sim.online = true;
        sim.away = true;
        sim.come_back(&d, Side::Right, 0);
        assert!(!sim.is_away());
        run(&mut sim, &d, 0, 3000);
        assert_eq!(sim.feet, 1040.0);
        assert!(sim.x + sim.size().0 <= 1920.0);
    }

    #[test]
    fn a_click_is_a_pet() {
        let d = desk();
        let mut sim = Sim::new(&d, 3.0, 1, 0);
        sim.grab((130.0, 1020.0), 0);
        d.cursor.set((131.0, 1020.0));
        sim.tick(&d, 33);
        sim.release(&d, 60);
        assert_eq!(sim.action(), Action::Pet);
    }

    #[test]
    fn goes_to_the_agent_terminal_and_works_there() {
        let d = desk();
        let mut sim = Sim::new(&d, 3.0, 5, 0);
        sim.start(Action::Idle, 0);
        let ev = parse_event(r#"{"agent":"claude","data":{"hook_event_name":"PreToolUse","tool_name":"Edit","session_id":"s"}}"#).unwrap();
        sim.agent_event(&ev, 10);
        assert_eq!(sim.frame(&d).bubble, Some("escrevendo código…"));
        let t = run(&mut sim, &d, 10, 100);
        assert_eq!(sim.action(), Action::Leap);
        let t = run(&mut sim, &d, t, 2500);
        assert!(matches!(sim.place(), Place::Perch { id: 7, .. }));
        assert_eq!(sim.action(), Action::Computer);

        let stop = parse_event(r#"{"agent":"claude","data":{"hook_event_name":"Stop","session_id":"s"}}"#).unwrap();
        sim.agent_event(&stop, t);
        assert_eq!(sim.action(), Action::Celebrate);
        assert_eq!(sim.frame(&d).bubble, Some("Claude terminou!"));
    }

    #[test]
    fn goes_to_a_new_claude_window_without_any_hook() {
        let mut d = desk();
        d.wins[0].host = 0;
        let mut sim = Sim::new(&d, 3.0, 3, 0);
        sim.start(Action::Read, 0);
        let t = run(&mut sim, &d, 0, 200);
        d.wins.push(Win { id: 9, rect: Rect::new(1350.0, 500.0, 1900.0, 1000.0), host: 2 });
        let t = run(&mut sim, &d, t, 100);
        assert_eq!(sim.action(), Action::Leap);
        run(&mut sim, &d, t, 2500);
        assert!(matches!(sim.place(), Place::Perch { id: 9, .. }));
    }

    #[test]
    fn calls_you_while_the_agent_waits() {
        let d = desk();
        let mut sim = Sim::new(&d, 3.0, 5, 0);
        sim.start(Action::Idle, 0);
        let ev = parse_event(r#"{"agent":"claude","data":{"hook_event_name":"Notification","session_id":"s"}}"#).unwrap();
        sim.agent_event(&ev, 10);
        assert_eq!(sim.action(), Action::Wave);
        let t = run(&mut sim, &d, 10, NAG_EVERY_MS + 100);
        assert_eq!(sim.action(), Action::Wave);
        assert_eq!(sim.frame(&d).bubble, Some("Claude precisa de você!"));
        let _ = t;
    }

    #[test]
    fn ignores_agents_when_turned_off() {
        let d = desk();
        let mut sim = Sim::new(&d, 3.0, 5, 0);
        sim.react_to_agents = false;
        sim.start(Action::Idle, 0);
        let ev = parse_event(r#"{"agent":"claude","data":{"hook_event_name":"Notification","session_id":"s"}}"#).unwrap();
        sim.agent_event(&ev, 10);
        assert_eq!(sim.action(), Action::Idle);
        assert_eq!(sim.mood(), Mood::Idle);
    }

    #[test]
    fn reduced_motion_keeps_him_still() {
        let d = desk();
        let mut sim = Sim::new(&d, 3.0, 9, 0);
        sim.reduced_motion = true;
        let x = sim.x;
        let mut t = 0;
        for _ in 0..5000 {
            t += 33;
            sim.tick(&d, t);
            assert!(!behavior::motion_heavy(sim.action()));
        }
        assert_eq!(sim.x, x);
    }

    #[test]
    fn troll_mode_only_when_on_and_never_touches_the_window_in_use() {
        let mut d = desk();
        d.wins = vec![Win { id: 9, rect: Rect::new(600.0, 500.0, 1200.0, 900.0), host: 0 }];
        let (mut sim, t) = calm(&d, 800.0, 4);
        sim.place = Place::Perch { id: 9, rect: d.wins[0].rect };
        sim.feet = 500.0;
        // desligado: nada
        sim.troll_at = 0;
        assert!(!sim.mischief(&d, t));
        sim.troll = true;
        let (mut minimized, mut pushed, mut sat) = (0, 0, 0);
        for i in 0..60 {
            sim.troll_at = 0;
            sim.then = None;
            sim.troll_mode = 0;
            sim.start(Action::Idle, t + i);
            assert!(sim.mischief(&d, t + i));
            match sim.take_troll() {
                Some(Troll::Minimize(9)) => minimized += 1,
                Some(Troll::Push(9, dx)) => {
                    assert!(dx.abs() <= 12.0);
                    pushed += 1
                }
                None => sat += (sim.troll_mode == 1) as u32,
                other => panic!("{other:?}"),
            }
        }
        assert!(minimized > 5 && pushed > 5 && sat > 5, "{minimized} {pushed} {sat}");
        // na janela que você está usando: só tampa (e só sem digitar)
        sim.senses.focus = 9;
        for i in 0..20 {
            sim.troll_at = 0;
            sim.troll_mode = 0;
            sim.hang_from = None;
            sim.start(Action::Idle, t + 100 + i);
            sim.mischief(&d, t + 100 + i);
            assert_eq!(sim.take_troll(), None);
            assert_eq!(sim.action(), Action::Hang);
        }
        sim.senses.typing = 4.0;
        sim.troll_at = 0;
        sim.start(Action::Idle, t + 200);
        assert!(!sim.mischief(&d, t + 200));
        // em reunião, nunca
        sim.senses = Default::default();
        sim.senses.meeting = true;
        sim.troll_at = 0;
        assert!(!sim.mischief(&d, t + 300));
    }

    #[test]
    fn the_cursor_chases_him_off_the_x_button() {
        let mut d = desk();
        d.wins = vec![Win { id: 9, rect: Rect::new(600.0, 500.0, 1200.0, 900.0), host: 0 }];
        let (mut sim, t) = calm(&d, 1100.0, 4);
        sim.place = Place::Perch { id: 9, rect: d.wins[0].rect };
        sim.feet = 500.0;
        sim.troll_mode = 1;
        sim.start(Action::Sit, t);
        assert!(sim.frame(&d).feet > 500.0, "afunda no X");
        d.cursor.set((sim.center(), 505.0));
        sim.tick(&d, t + 33);
        assert_eq!(sim.troll_mode, 0);
        assert!(!sim.perched() || sim.action() == Action::Fall);
    }
}
