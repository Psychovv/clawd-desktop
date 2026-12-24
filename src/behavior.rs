//! Cérebro do Clawd: o que ele faz a seguir, por quanto tempo, o que fala, como pula e cai.
//! Tudo puro: o sorteio entra como uma função `rand` (0..1), para os testes fixarem o resultado.
//! Coordenadas em pixels de tela, com y crescendo para baixo; `feet` é a linha dos pés.

use crate::geom::{clamp, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    // Escolhidas por ele mesmo
    Walk,
    Idle,
    Look,
    Inspect,
    Jump,
    Computer,
    Telescope,
    Coffee,
    Read,
    Dance,
    Sleep,
    Wave,
    Leap,
    Workout,
    Juggle,
    Balloon,
    Meditate,
    Yawn,
    Checklist,
    Coin,
    Water,
    // Reações
    Celebrate,
    Pet,
    Dangle,
    Fall,
    Land,
    /// Levou uma chicotada (de brincadeira) do menu Chicote.
    Ouch,
    // Batalha (modo online)
    /// Posição de luta, esperando a vez.
    Guard,
    Punch,
    /// Voadora.
    Kick,
    /// Laser dos olhos.
    Laser,
    /// Escudo.
    Block,
    /// Especial: tornado girando.
    Spin,
    /// Levou um golpe.
    Hurt,
    /// Nocaute: achatado no chão, olhos de X e estrelinhas.
    Ko,
    // Brincadeiras e física entre Clawds (e a batalha andando pelas telas)
    /// Correndo (poeirinha atrás).
    Run,
    /// Fugindo apavorado: braços para cima, suando.
    Flee,
    /// Investida de ombro (encontrão).
    Dash,
    /// Agachado (desviando de alguma coisa).
    Duck,
    /// Agarrando o outro.
    Grab,
    /// Arremessando o outro por cima da cabeça.
    Throw,
    /// Segurando o outro no alto.
    Carry,
    /// Sentado na cabeça do outro, de carona.
    Ride,
    /// Provocando ("vem!").
    Taunt,
    /// Pulando por cima do outro (pula-sela).
    Vault,
    /// Pedra, papel e tesoura.
    Rock,
    Paper,
    Scissors,
    /// Tonto depois de levar um tombo.
    Dizzy,
    // Duelo (jogo de luta)
    /// Agachado em guarda.
    Crouch,
    /// Defesa agachada (pega golpe baixo).
    LowBlock,
    /// Soco agachado.
    LowPunch,
    /// Chute baixo, agachado (só defende agachado).
    LowKick,
    /// Gancho: sobe batendo (pega quem pula).
    Uppercut,
    /// Rasteira giratória (golpe baixo, derruba).
    Sweep,
    /// Solta a bola de laser (a bola é desenhada no ringue).
    Fireball,
    /// Super: concentra e solta o raio gigante.
    Super,
    /// Derrubado no chão, levantando.
    Floored,
    // Golpes próprios dos lutadores do duelo
    /// Bote do gatinho: agacha, voa esticado e cai com as garras.
    Lunge,
    /// Três arranhões seguidos.
    Claws,
    /// Arpéu do pirata (a corda e a ponta são desenhadas no ringue).
    Hook,
    /// Empurra o barril (rolando, ele é do ringue).
    Barrel,
    /// Investida do viking, de cabeça baixa.
    Charge,
    /// Soca o chão (a onda é do ringue).
    Quake,
    /// Machadada.
    Axe,
    /// Jato do astronauta, no ar.
    Jet,
    /// Tiro na diagonal, para baixo, no ar.
    Star,
    /// Desce com tudo, pegando fogo.
    Meteor,
    // Humor e coisas de bicho
    /// Comendo um biscoito (segurando com as duas mãos, farelo caindo).
    Eat,
    /// Emburrado: braços cruzados, de costas, nuvenzinha em cima.
    Sulk,
    /// Com fome: mão na barriga, barriga roncando.
    Hungry,
    /// Espirro: puxa o ar e "atchim!".
    Sneeze,
    /// Soluço: pulinho a cada "hic".
    Hiccup,
    /// Tropeção: cai de cara e levanta.
    Trip,
    // Mais vivo: o que está em volta
    /// Sentado assistindo vídeo, com pipoca.
    Popcorn,
    /// Espiando da borda da tela ou de trás de uma janela.
    Peek,
    /// Sentado (em cima do relógio da barra de tarefas).
    Sit,
    /// Subindo pela lateral de uma janela.
    Climb,
    /// Pendurado na quina de uma janela.
    Hang,
    /// Bote: agacha rebolando e pula em cima (do cursor, do "laser").
    Pounce,
    /// Correndo atrás do próprio rabo (gatinho).
    ChaseTail,
    // Brincadeiras novas entre Clawds
    /// Cabo de guerra: inclinado para trás puxando a corda.
    Tug,
    /// Entregando um presente (um café) com as duas mãos.
    Gift,
    /// Abraço (consolar quem perdeu ou caiu tonto).
    Hug,
    /// Esconde-esconde: tapando os olhos e contando.
    Count,
    /// Pondo mais um bloco no castelinho.
    Build,
}

use Action::*;

/// Ações que ele sorteia sozinho, com o peso de cada uma.
pub const BRAIN: [(Action, f32); 21] = [
    (Walk, 30.0),
    (Idle, 10.0),
    (Look, 8.0),
    (Inspect, 6.0),
    (Jump, 6.0),
    (Computer, 10.0),
    (Telescope, 7.0),
    (Coffee, 6.0),
    (Read, 6.0),
    (Dance, 4.0),
    (Sleep, 3.0),
    (Wave, 4.0),
    (Leap, 20.0),
    (Workout, 4.0),
    (Juggle, 5.0),
    (Balloon, 3.0),
    (Meditate, 4.0),
    (Yawn, 3.0),
    (Checklist, 4.0),
    (Coin, 4.0),
    (Water, 4.0),
];

/// Tiram o Clawd do lugar ou chacoalham: fora quando o Windows está com as animações desligadas.
pub fn motion_heavy(action: Action) -> bool {
    matches!(action, Walk | Jump | Dance | Leap | Balloon)
}

/// Objeto grande ao lado (mesa, telescópio): não cabe em cima de uma janela estreita.
pub fn big_prop(action: Action) -> bool {
    matches!(action, Computer | Telescope)
}

/// Objeto de um lado (grande ou pequeno): ele vira para o lado com mais espaço.
pub fn side_prop(action: Action) -> bool {
    matches!(action, Computer | Telescope | Checklist | Water | Coin)
}

/// No ar: sem janela embaixo, ele não cai no meio dessas.
pub fn airborne(action: Action) -> bool {
    matches!(action, Leap | Fall | Dangle | Balloon | Vault | Climb)
}

/// Ações que andam até `walk_to`, e quantas vezes mais rápido que andar.
pub fn stride(action: Action) -> Option<f32> {
    match action {
        Walk => Some(1.0),
        Run => Some(3.2),
        Flee => Some(3.6),
        Dash => Some(5.5),
        _ => None,
    }
}

/// Mão do pedra-papel-tesoura que ganha da outra (empate: `None`).
pub fn rps_winner(a: Action, b: Action) -> Option<bool> {
    let beats = |x: Action, y: Action| matches!((x, y), (Rock, Scissors) | (Scissors, Paper) | (Paper, Rock));
    if beats(a, b) {
        Some(true)
    } else if beats(b, a) {
        Some(false)
    } else {
        None
    }
}

/// Quanto tempo o pedra-papel-tesoura balança a mão antes de mostrar.
pub const RPS_SHAKE_MS: u64 = 900;

/// Os olhos seguem o cursor (nas outras, a animação cuida deles).
pub fn tracks_cursor(action: Action) -> bool {
    matches!(action, Idle | Walk | Dance | Jump | Dangle | Fall)
}

/// Golpes da batalha: duração da animação (o acerto é no meio, ver `battle`).
pub const PUNCH_MS: u64 = 500;
pub const KICK_MS: u64 = 700;
pub const LASER_MS: u64 = 800;
pub const SPIN_MS: u64 = 900;
/// Golpes do duelo (jogo de luta): duração da animação.
pub const LOW_PUNCH_MS: u64 = 320;
pub const LOW_KICK_MS: u64 = 460;
pub const UPPERCUT_MS: u64 = 650;
pub const SWEEP_MS: u64 = 700;
pub const FIREBALL_MS: u64 = 600;
pub const SUPER_MS: u64 = 1100;
pub const FLOORED_MS: u64 = 900;

/// Comer o biscoito e o tropeção (a animação usa os mesmos valores).
pub const EAT_MS: u64 = 3600;
/// Entregar um presente, abraçar e contar no esconde-esconde.
pub const GIFT_MS: u64 = 2400;
pub const HUG_MS: u64 = 2600;
pub const COUNT_MS: u64 = 3200;
/// Pôr um bloco no castelinho.
pub const BUILD_MS: u64 = 2200;
pub const TRIP_MS: u64 = 1400;
pub const POUNCE_MS: u64 = 1300;

/// Duração de um pulinho (a animação usa o mesmo valor).
pub const HOP_MS: u64 = 600;
/// Agachada antes de pular para uma janela.
pub const CROUCH_MS: u64 = 160;
/// Sem mexer no mouse nem no teclado por esse tempo, ele vai dormir.
pub const DROWSY_AFTER_MS: u64 = 90_000;

#[derive(Default, Clone, Copy)]
pub struct PickOptions {
    pub reduced_motion: bool,
    pub inactive_ms: u64,
    pub perched: bool,
    pub can_leap: bool,
    /// Multiplica o peso de cada ação do `BRAIN` (humor, personalidade, hora do dia).
    pub weights: Option<[f32; BRAIN.len()]>,
}

/// Sorteia a próxima ação pelo peso, sem repetir a anterior (andar pode repetir).
pub fn pick_next(previous: Option<Action>, rand: &mut impl FnMut() -> f32, opts: PickOptions) -> Action {
    if opts.inactive_ms >= DROWSY_AFTER_MS {
        return Sleep;
    }
    let allowed = |a: Action| {
        if a != Walk && Some(a) == previous {
            return false;
        }
        if opts.reduced_motion && motion_heavy(a) {
            return false;
        }
        if opts.perched && big_prop(a) {
            return false;
        }
        if a == Leap && !opts.perched && !opts.can_leap {
            return false;
        }
        true
    };
    let weight = |i: usize| BRAIN[i].1 * opts.weights.map_or(1.0, |w| w[i].max(0.0));
    let total: f32 = (0..BRAIN.len()).filter(|&i| allowed(BRAIN[i].0)).map(weight).sum();
    let mut roll = rand() * total;
    let mut last = Idle;
    for i in (0..BRAIN.len()).filter(|&i| allowed(BRAIN[i].0)) {
        let a = BRAIN[i].0;
        roll -= weight(i);
        last = a;
        if roll < 0.0 {
            return a;
        }
    }
    last
}

/// Quanto tempo a ação dura, em ms. Andar, pular, cair e ser arrastado acabam por conta própria: `None`.
pub fn duration(action: Action, rand: &mut impl FnMut() -> f32) -> Option<u64> {
    let (min, max): (u64, u64) = match action {
        Walk | Leap | Fall | Dangle | Guard | Run | Flee | Dash | Vault | Ride | Carry | Crouch | LowBlock => return None,
        Idle => (2500, 5000),
        Look => (3000, 4500),
        Inspect => (4000, 6500),
        Jump => {
            let hops = 2 + (rand() * 2.999) as u64;
            return Some(hops * HOP_MS);
        }
        Computer => (7000, 12000),
        Telescope => (6000, 9000),
        Coffee => (6000, 9000),
        Read => (7000, 11000),
        Dance => (4000, 6000),
        Sleep => (9000, 15000),
        Wave => (2000, 2600),
        Workout => (4800, 7200),
        Juggle => (4800, 7200),
        Balloon => (3800, 5200),
        Meditate => (6000, 9000),
        Yawn => (2400, 2400),
        Checklist => (4800, 6400),
        Coin => (3600, 4800),
        Water => (5000, 6000),
        Celebrate => (HOP_MS * 4, HOP_MS * 4),
        Pet => (HOP_MS + 400, HOP_MS + 400),
        Land => (350, 350),
        Ouch => (900, 900),
        Punch => (PUNCH_MS, PUNCH_MS),
        Kick => (KICK_MS, KICK_MS),
        Laser => (LASER_MS, LASER_MS),
        Spin => (SPIN_MS, SPIN_MS),
        Block => (700, 700),
        Hurt => (450, 450),
        Ko => (4000, 4000),
        Duck => (550, 550),
        Grab => (380, 380),
        Throw => (500, 500),
        Taunt => (1200, 1600),
        Rock | Paper | Scissors => (2200, 2200),
        Dizzy => (1500, 2100),
        LowPunch => (LOW_PUNCH_MS, LOW_PUNCH_MS),
        LowKick => (LOW_KICK_MS, LOW_KICK_MS),
        Uppercut => (UPPERCUT_MS, UPPERCUT_MS),
        Sweep => (SWEEP_MS, SWEEP_MS),
        Fireball => (FIREBALL_MS, FIREBALL_MS),
        Super => (SUPER_MS, SUPER_MS),
        Floored => (FLOORED_MS, FLOORED_MS),
        Lunge | Axe | Meteor => (900, 900),
        Hook | Quake | Charge => (860, 860),
        Claws | Barrel => (620, 620),
        Jet => (300, 300),
        Star => (360, 360),
        Eat => (EAT_MS, EAT_MS),
        Sulk => (7000, 11000),
        Hungry => (3200, 4200),
        Sneeze => (1500, 1500),
        Hiccup => (3600, 4800),
        Trip => (TRIP_MS, TRIP_MS),
        Popcorn => (9000, 15000),
        Peek => (5000, 8000),
        Sit => (6000, 9000),
        Climb => return None,
        Hang => (3500, 5500),
        Pounce => (POUNCE_MS, POUNCE_MS),
        ChaseTail => (2800, 3800),
        Tug => (2000, 2000),
        Gift => (GIFT_MS, GIFT_MS),
        Hug => (HUG_MS, HUG_MS),
        Count => (COUNT_MS, COUNT_MS),
        Build => (BUILD_MS, BUILD_MS),
    };
    Some(min + (rand() * (max - min) as f32) as u64)
}

/// Quanto ele fala sozinho: multiplica a chance de cada ação (1.0 = tagarela).
pub const TALKATIVE: f32 = 0.25;

/// Fala ao começar uma ação, às vezes. `None` quando ele fica quieto.
pub fn phrase(action: Action, rand: &mut impl FnMut() -> f32) -> Option<&'static str> {
    let (chance, lines): (f32, &[&str]) = match action {
        Computer => (0.6, &["compilando…", "só mais um commit", "funciona na minha máquina", "rodando os testes…"]),
        Telescope => (0.6, &["uma estrela nova!", "olha, um cometa!", "que galáxia é aquela?"]),
        Coffee => (0.5, &["café é vida", "ahh…", "mais um golinho"]),
        Read => (0.5, &["hmm, interessante…", "capítulo 3…", "não conta o final!"]),
        Look => (0.5, &["hmm?", "o que é aquilo?", "ouvi alguma coisa…"]),
        Inspect => (0.6, &["investigando…", "uma pista!", "elementar."]),
        Wave => (1.0, &["oi!", "olá!", "e aí?"]),
        Dance => (0.4, &["♪ ♫", "bora!"]),
        Leap => (0.3, &["upa!", "hop!", "lá vou eu!"]),
        Workout => (0.7, &["agachamento!", "sem dor, sem ganho", "mais uma série!"]),
        Juggle => (0.5, &["olha só!", "três planetas!", "não cai, não cai…"]),
        Balloon => (0.6, &["weeee!", "tô voando!", "ai, a altura…"]),
        Meditate => (0.6, &["ommm…", "paz interior", "respira…"]),
        Yawn => (0.5, &["aaahh…", "que sono…"]),
        Checklist => (0.6, &["anotado!", "feito, feito, feito"]),
        Coin => (0.5, &["cara ou coroa?", "deu cara!", "deu coroa!"]),
        Water => (0.6, &["cresce, plantinha!", "um dia de cada vez"]),
        Eat => (1.0, &["nham nham!", "hmm, biscoito!", "obrigado! 🍪", "crocante!"]),
        Sulk => (0.9, &["hmpf.", "nem liga pra mim…", "tô de mal.", "…"]),
        Hungry => (0.9, &["tô com fome…", "um biscoitinho cairia bem 🍪", "*ronc*", "cadê o lanche?"]),
        Sneeze => (1.0, &["atchim!", "atchim! 🤧"]),
        Hiccup => (1.0, &["hic!", "hic! …hic!"]),
        Trip => (1.0, &["opa!", "ai, tropecei!", "ninguém viu, né?"]),
        Popcorn => (0.8, &["pipoca! 🍿", "esse filme é bom?", "não dá spoiler!"]),
        Peek => (0.6, &["achou! 👀", "psiu…", "tô vendo você…"]),
        Climb => (0.6, &["escalando! 🧗", "upa, upa…"]),
        Hang => (0.6, &["olha, sem as mãos! …quer dizer, com as mãos", "segura, segura!"]),
        Pounce => (0.5, &["te peguei!", "rawr!"]),
        Pet => (1.0, &["ei!", "isso faz cócegas", "tô ocupado aqui…", "beep boop", "me arrasta!", "<3"]),
        _ => return None,
    };
    if rand() >= chance * TALKATIVE {
        return None;
    }
    let i = ((rand() * lines.len() as f32) as usize).min(lines.len() - 1);
    Some(lines[i])
}

/// Menor caminhada que vale a pena.
pub const MIN_WALK_PX: f32 = 80.0;

/// Para onde andar: um ponto dentro dos limites, longe o bastante de onde ele está.
pub fn pick_walk_target(x: f32, min_x: f32, max_x: f32, rand: &mut impl FnMut() -> f32) -> f32 {
    let span = max_x - min_x;
    if span <= MIN_WALK_PX {
        return clamp(min_x + rand() * span.max(0.0), min_x, max_x);
    }
    for _ in 0..6 {
        let target = min_x + rand() * span;
        if (target - x).abs() >= MIN_WALK_PX {
            return target.round();
        }
    }
    if x - min_x > max_x - x {
        min_x
    } else {
        max_x
    }
}

/// Lado para o qual ele olha ao montar algo ao lado: o que tem mais espaço (1 = direita).
pub fn facing_with_room(x: f32, min_x: f32, max_x: f32) -> i8 {
    if max_x - x >= x - min_x {
        1
    } else {
        -1
    }
}

/// Gravidade, em px/ms² (escala com o tamanho do sprite).
pub const GRAVITY: f32 = 0.0028;

/// Um passo da queda: `feet` desce até `floor`. Devolve (pés, velocidade, chegou ao chão).
pub fn step_fall(feet: f32, vy: f32, dt: f32, floor: f32, gravity: f32) -> (f32, f32, bool) {
    let next_vy = vy + gravity * dt;
    let next = feet + next_vy * dt;
    if next >= floor {
        (floor, 0.0, true)
    } else {
        (next, next_vy, false)
    }
}

/// Tempo no ar, maior para pulos mais longos.
pub fn leap_duration(dx: f32, dy: f32) -> f32 {
    clamp(420.0 + (dx * dx + dy * dy).sqrt() * 0.5, 520.0, 1200.0).round()
}

/// Posição no arco do pulo (t de 0 a 1): uma parábola que passa pelos dois pontos e sobe
/// um pouco acima do mais alto. `lift` é quanto acima, em px.
pub fn leap_position(from: (f32, f32), to: (f32, f32), t: f32, lift: f32) -> (f32, f32) {
    let p = clamp(t, 0.0, 1.0);
    // Alturas (para cima positivo) a partir dos pés iniciais.
    let e = from.1 - to.1;
    let peak = e.max(0.0) + lift + e.abs() * 0.12;
    let d = peak;
    let disc = ((4.0 * d - 2.0 * e).powi(2) - 4.0 * e * e).max(0.0);
    let a = (4.0 * d - 2.0 * e + disc.sqrt()) / 2.0;
    let b = a + e;
    let height = b * p - a * p * p;
    (from.0 + (to.0 - from.0) * p, from.1 - height)
}

/// Para onde os olhos apontam (pixels do sprite, -1 a 1) olhando para o cursor.
pub fn eye_offset(dx: f32, dy: f32, radius: f32) -> (f32, f32) {
    if (dx * dx + dy * dy).sqrt() > radius {
        return (0.0, 0.0);
    }
    let axis = |d: f32| if d.abs() < 24.0 { 0.0 } else { d.signum() };
    (axis(dx), axis(dy))
}

/* ---------- Janelas como poleiros ---------- */

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Perch {
    pub left: f32,
    pub right: f32,
    pub top: f32,
}

/// Janela visível, larga o bastante, com espaço acima e longe do chão.
pub fn perch_usable(p: &Perch, work: &Rect, sprite: (f32, f32)) -> bool {
    p.right - p.left >= sprite.0 + 16.0
        && p.top - sprite.1 >= work.top + 4.0
        && p.top <= work.bottom - 40.0
        && p.right > work.left
        && p.left < work.right
}

/// Onde ele fica em cima da janela: limites para a borda esquerda do sprite e a linha dos pés.
pub fn perch_stand(p: &Perch, sprite: (f32, f32)) -> (f32, f32, f32) {
    let min_x = p.left + 4.0;
    let max_x = (p.right - sprite.0 - 4.0).max(min_x);
    (min_x, max_x, p.top)
}

/// Sorteia uma janela para pular, de preferência perto. Devolve o índice e o x de pouso.
pub fn pick_perch(
    perches: &[Perch],
    from: (f32, f32),
    work: &Rect,
    sprite: (f32, f32),
    rand: &mut impl FnMut() -> f32,
    exclude: Option<usize>,
) -> Option<(usize, f32)> {
    let options: Vec<(usize, f32, f32, f32)> = perches
        .iter()
        .enumerate()
        .filter(|(i, p)| Some(*i) != exclude && perch_usable(p, work, sprite))
        .map(|(i, p)| {
            let (min_x, max_x, feet) = perch_stand(p, sprite);
            let nx = clamp(from.0, min_x, max_x);
            let dist = ((nx - from.0).powi(2) + (feet - from.1).powi(2)).sqrt();
            (i, min_x, max_x, 1.0 / (1.0 + dist / 250.0))
        })
        .collect();
    if options.is_empty() {
        return None;
    }
    let total: f32 = options.iter().map(|o| o.3).sum();
    let mut roll = rand() * total;
    let mut chosen = options[options.len() - 1];
    for o in &options {
        roll -= o.3;
        if roll < 0.0 {
            chosen = *o;
            break;
        }
    }
    let x = (chosen.1 + rand() * (chosen.2 - chosen.1)).round();
    Some((chosen.0, x))
}

/// Caindo de `prev` para `next` (linha dos pés), ele passa pela borda de cima de alguma janela?
/// Vale a mais alta cruzada com o meio do sprite em cima dela.
pub fn landing_perch(perches: &[Perch], x: f32, prev: f32, next: f32, work: &Rect, sprite: (f32, f32)) -> Option<usize> {
    let center = x + sprite.0 / 2.0;
    let mut best: Option<(usize, f32)> = None;
    for (i, p) in perches.iter().enumerate() {
        if !perch_usable(p, work, sprite) {
            continue;
        }
        if prev <= p.top && next >= p.top && center >= p.left && center <= p.right {
            if best.map_or(true, |(_, top)| p.top < top) {
                best = Some((i, p.top));
            }
        }
    }
    best.map(|(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Seq;

    fn fixed(v: f32) -> impl FnMut() -> f32 {
        move || v
    }

    #[test]
    fn covers_every_brain_action() {
        let mut seen = std::collections::HashSet::new();
        let mut r = 0.0;
        while r < 1.0 {
            seen.insert(pick_next(None, &mut fixed(r), PickOptions { can_leap: true, ..Default::default() }));
            r += 0.002;
        }
        assert_eq!(seen.len(), BRAIN.len());
    }

    #[test]
    fn does_not_repeat_except_walking() {
        let mut r = 0.0;
        while r < 1.0 {
            assert_ne!(pick_next(Some(Computer), &mut fixed(r), PickOptions::default()), Computer);
            r += 0.01;
        }
        assert_eq!(pick_next(Some(Walk), &mut fixed(0.0), PickOptions::default()), Walk);
    }

    #[test]
    fn reduced_motion_stays_in_place() {
        let mut r = 0.0;
        let opts = PickOptions { reduced_motion: true, can_leap: true, ..Default::default() };
        while r < 1.0 {
            assert!(!motion_heavy(pick_next(None, &mut fixed(r), opts)));
            r += 0.005;
        }
    }

    #[test]
    fn leaps_only_with_somewhere_to_land_and_no_big_props_on_windows() {
        let mut r = 0.0;
        while r < 1.0 {
            assert_ne!(pick_next(None, &mut fixed(r), PickOptions::default()), Leap);
            let perched = pick_next(None, &mut fixed(r), PickOptions { perched: true, ..Default::default() });
            assert!(!big_prop(perched));
            r += 0.005;
        }
    }

    #[test]
    fn sleeps_when_idle() {
        let opts = PickOptions { inactive_ms: DROWSY_AFTER_MS, ..Default::default() };
        assert_eq!(pick_next(Some(Walk), &mut fixed(0.3), opts), Sleep);
    }

    #[test]
    fn durations() {
        assert_eq!(duration(Walk, &mut fixed(0.5)), None);
        assert_eq!(duration(Idle, &mut fixed(0.0)), Some(2500));
        for r in [0.0, 0.5, 0.999] {
            let ms = duration(Jump, &mut fixed(r)).unwrap();
            assert_eq!(ms % HOP_MS, 0);
            assert!((HOP_MS * 2..=HOP_MS * 4).contains(&ms));
        }
    }

    #[test]
    fn phrases() {
        let mut s = Seq(vec![0.1 * TALKATIVE, 0.0], 0);
        assert_eq!(phrase(Wave, &mut || s.next()), Some("oi!"));
        assert_eq!(phrase(Coffee, &mut fixed(0.9)), None);
        assert_eq!(phrase(Walk, &mut fixed(0.0)), None);
    }

    #[test]
    fn walk_target_far_enough_and_inside() {
        let mut s = Seq(vec![0.11, 0.8], 0);
        assert_eq!(pick_walk_target(100.0, 0.0, 1000.0, &mut || s.next()), 800.0);
        assert_eq!(pick_walk_target(100.0, 0.0, 1000.0, &mut fixed(0.1)), 1000.0);
        let t = pick_walk_target(10.0, 0.0, 50.0, &mut fixed(0.5));
        assert!((0.0..=50.0).contains(&t));
    }

    #[test]
    fn falls_down_to_the_floor() {
        let (f1, v1, l1) = step_fall(100.0, 0.0, 16.0, 500.0, GRAVITY);
        let (f2, v2, _) = step_fall(f1, v1, 16.0, 500.0, GRAVITY);
        assert!(!l1 && f2 > f1 && v2 > v1);
        assert_eq!(step_fall(499.0, 1.0, 16.0, 500.0, GRAVITY), (500.0, 0.0, true));
    }

    #[test]
    fn leap_arc_hits_both_ends_and_rises_above() {
        let from = (100.0, 800.0);
        let to = (400.0, 500.0);
        assert_eq!(leap_position(from, to, 0.0, 30.0), from);
        let end = leap_position(from, to, 1.0, 30.0);
        assert!((end.0 - 400.0).abs() < 0.01 && (end.1 - 500.0).abs() < 0.01);
        let top = (0..=100).map(|i| leap_position(from, to, i as f32 / 100.0, 30.0).1).fold(f32::MAX, f32::min);
        assert!(top < 500.0);
        let down = (0..=100).map(|i| leap_position(to, from, i as f32 / 100.0, 30.0).1).fold(f32::MAX, f32::min);
        assert!(down < 500.0);
    }

    #[test]
    fn eyes_follow_the_cursor() {
        assert_eq!(eye_offset(100.0, -100.0, 320.0), (1.0, -1.0));
        assert_eq!(eye_offset(10.0, 10.0, 320.0), (0.0, 0.0));
        assert_eq!(eye_offset(1000.0, 0.0, 320.0), (0.0, 0.0));
    }

    const WORK: Rect = Rect::new(0.0, 0.0, 1920.0, 1040.0);
    const SPRITE: (f32, f32) = (60.0, 48.0);

    #[test]
    fn usable_windows() {
        assert!(perch_usable(&Perch { left: 300.0, right: 900.0, top: 400.0 }, &WORK, SPRITE));
        // estreita, colada no topo (maximizada), perto do chão
        assert!(!perch_usable(&Perch { left: 300.0, right: 360.0, top: 400.0 }, &WORK, SPRITE));
        assert!(!perch_usable(&Perch { left: 0.0, right: 1920.0, top: 0.0 }, &WORK, SPRITE));
        assert!(!perch_usable(&Perch { left: 300.0, right: 900.0, top: 1020.0 }, &WORK, SPRITE));
    }

    #[test]
    fn picks_a_window_and_lands_on_it() {
        let perches = [
            Perch { left: 300.0, right: 900.0, top: 400.0 },
            Perch { left: 1000.0, right: 1600.0, top: 300.0 },
            Perch { left: 0.0, right: 1920.0, top: 0.0 },
        ];
        let (i, x) = pick_perch(&perches, (400.0, 1040.0), &WORK, SPRITE, &mut fixed(0.0), None).unwrap();
        assert_eq!((i, x), (0, 304.0));
        let (i, _) = pick_perch(&perches, (400.0, 400.0), &WORK, SPRITE, &mut fixed(0.99), Some(0)).unwrap();
        assert_eq!(i, 1);
        assert_eq!(pick_perch(&perches[2..], (0.0, 0.0), &WORK, SPRITE, &mut fixed(0.0), None), None);
        // caindo de 200 a 450 com o meio em 430: atravessa a janela 0
        assert_eq!(landing_perch(&perches, 400.0, 200.0, 450.0, &WORK, SPRITE), Some(0));
        assert_eq!(landing_perch(&perches, 100.0, 200.0, 450.0, &WORK, SPRITE), None);
    }
}
