//! A vida dele fora do trabalho: fome, sono e alegria ao longo do dia, o jeito de ser
//! (personalidade), a hora do dia e o dia da semana. Nada disso atrapalha: só muda o que ele
//! escolhe fazer, a cara e as falas.
//!
//! Tudo puro e testável: o tempo entra em ms e a hora local vem de fora (`set_clock`).

use crate::behavior::{Action, BRAIN};
use crate::rng::Rng;

/// Jeito de ser, sorteado uma vez e guardado (o dos colegas é outro).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Personality {
    /// Dorme e medita mais; cansa mais rápido.
    Lazy,
    /// Pula, dança e malha mais.
    Hyper,
    /// Investiga, olha pelo telescópio e lê mais.
    Curious,
    /// Sente fome mais rápido e fala de comida.
    Glutton,
}

pub const PERSONALITIES: [Personality; 4] = [Personality::Lazy, Personality::Hyper, Personality::Curious, Personality::Glutton];

impl Personality {
    pub fn id(self) -> &'static str {
        match self {
            Personality::Lazy => "preguicoso",
            Personality::Hyper => "agitado",
            Personality::Curious => "curioso",
            Personality::Glutton => "comilao",
        }
    }

    pub fn from_id(s: &str) -> Option<Personality> {
        PERSONALITIES.into_iter().find(|p| p.id() == s)
    }

    /// Nome para o painel.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn name(self) -> &'static str {
        match self {
            Personality::Lazy => "Preguiçoso 😴",
            Personality::Hyper => "Agitado ⚡",
            Personality::Curious => "Curioso 🔍",
            Personality::Glutton => "Comilão 🍪",
        }
    }

    /// Quanto mais (ou menos) ele escolhe cada ação.
    fn weight(self, a: Action) -> f32 {
        use Action::*;
        match (self, a) {
            (Personality::Lazy, Sleep | Meditate | Yawn | Read) => 2.2,
            (Personality::Lazy, Workout | Jump | Leap | Dance) => 0.5,
            (Personality::Hyper, Jump | Dance | Workout | Leap | Juggle | Balloon) => 1.9,
            (Personality::Hyper, Sleep | Meditate | Read) => 0.4,
            (Personality::Curious, Inspect | Telescope | Look | Read | Checklist) => 2.0,
            (Personality::Glutton, Coffee) => 2.0,
            _ => 1.0,
        }
    }

    fn hunger_rate(self) -> f32 {
        if self == Personality::Glutton { 1.6 } else { 1.0 }
    }

    fn tire_rate(self) -> f32 {
        match self {
            Personality::Lazy => 1.5,
            Personality::Hyper => 0.7,
            _ => 1.0,
        }
    }
}

/// Fome (food), sono (rest) e alegria (joy), de 0 (nada) a 1 (cheio).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Needs {
    pub food: f32,
    pub rest: f32,
    pub joy: f32,
}

impl Default for Needs {
    fn default() -> Self {
        Needs { food: 0.8, rest: 0.9, joy: 0.8 }
    }
}

/// Quanto tempo (ms ligado) para cada um ir de cheio a vazio.
const FOOD_EMPTY_MS: f32 = 5.0 * 3_600_000.0;
const REST_EMPTY_MS: f32 = 10.0 * 3_600_000.0;
const JOY_EMPTY_MS: f32 = 3.0 * 3_600_000.0;
/// Dormindo, recupera o sono nesse ritmo (cheio em uns 15 minutos de cochilo).
const REST_GAIN_MS: f32 = 15.0 * 60_000.0;

/// Abaixo disso ele sente.
pub const HUNGRY: f32 = 0.3;
pub const TIRED: f32 = 0.25;
pub const SAD: f32 = 0.25;

/// Sem ninguém mexer com ele por tanto tempo (com você no PC), ele emburra.
pub const FORGOTTEN_MS: u64 = 2 * 3_600_000;

/// Cara que ele faz parado (andando, olhando).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Face {
    #[default]
    Normal,
    /// Cansado: olhos meio fechados.
    Sleepy,
    /// Triste: olhos para baixo.
    Sad,
    /// Emburrado: sobrancelha.
    Grumpy,
}

/// Hora e dia local (o app atualiza; nos testes, fixo).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    /// 0 = domingo … 6 = sábado.
    pub weekday: u8,
    /// Minutos desde a meia-noite.
    pub minute: u16,
}

impl Clock {
    fn hour(self) -> u16 {
        self.minute / 60
    }

    /// Noite (22h às 6h): pijama e sono.
    pub fn night(self) -> bool {
        self.hour() >= 22 || self.hour() < 6
    }

    fn morning(self) -> bool {
        (6..10).contains(&self.hour())
    }
}

/// O que a vida pede agora (o `Sim` decide se dá para fazer).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Urge {
    pub action: Action,
    /// Falar mesmo no modo normal (não só às vezes).
    pub line: Option<&'static str>,
}

#[derive(Clone, Debug)]
pub struct Life {
    pub personality: Personality,
    pub needs: Needs,
    pub clock: Clock,
    /// Última vez que alguém mexeu com ele (carinho, arremesso, biscoito, brincadeira).
    last_touch: u64,
    /// Emburrado até alguém fazer carinho.
    pub sulking: bool,
    /// Próximo espirro, soluço ou tropeção (no mínimo).
    critter_at: u64,
    /// Último dia (AAAAMMDD) em que falou do dia da semana.
    weekday_said: u32,
    /// Biscoitos comidos e carinhos (para as conquistas e o painel).
    pub cookies: u32,
    pub pets: u32,
}

impl Life {
    pub fn new(personality: Personality, now: u64) -> Life {
        Life {
            personality,
            needs: Needs::default(),
            clock: Clock::default(),
            last_touch: now,
            sulking: false,
            critter_at: now + 5 * 60_000,
            weekday_said: 0,
            cookies: 0,
            pets: 0,
        }
    }

    pub fn random_personality(rng: &mut Rng) -> Personality {
        PERSONALITIES[((rng.next() * 4.0) as usize).min(3)]
    }

    /// Passa o tempo. `asleep`: está dormindo (recupera o sono). `present`: você está no PC
    /// (esquecido só conta com você por perto).
    pub fn tick(&mut self, dt: f32, asleep: bool, present: bool, now: u64) {
        let p = self.personality;
        let night = if self.clock.night() { 1.8 } else { 1.0 };
        self.needs.food = (self.needs.food - dt * p.hunger_rate() / FOOD_EMPTY_MS).max(0.0);
        if asleep {
            self.needs.rest = (self.needs.rest + dt / REST_GAIN_MS).min(1.0);
        } else {
            self.needs.rest = (self.needs.rest - dt * p.tire_rate() * night / REST_EMPTY_MS).max(0.0);
        }
        if present {
            self.needs.joy = (self.needs.joy - dt / JOY_EMPTY_MS).max(0.0);
            if now.saturating_sub(self.last_touch) >= FORGOTTEN_MS && self.needs.joy < 0.5 {
                self.sulking = true;
            }
        } else {
            // longe do PC não conta como esquecer
            self.last_touch = self.last_touch.max(now.saturating_sub(FORGOTTEN_MS / 2));
        }
    }

    fn touched(&mut self, joy: f32, now: u64) {
        self.last_touch = now;
        self.needs.joy = (self.needs.joy + joy).min(1.0);
    }

    /// Carinho. Devolve a fala, se for especial (estava emburrado).
    pub fn pet(&mut self, now: u64) -> Option<&'static str> {
        self.pets += 1;
        self.touched(0.15, now);
        if self.sulking {
            self.sulking = false;
            self.needs.joy = self.needs.joy.max(0.6);
            return Some("hmpf… tá bom, te perdoo 💛");
        }
        None
    }

    /// Brincou com ele (arremesso, embaixadinha, cesta, brincadeira com outro Clawd).
    pub fn play(&mut self, now: u64) {
        self.touched(0.08, now);
        if self.needs.joy > 0.5 {
            self.sulking = false;
        }
    }

    /// Comeu um biscoito.
    pub fn feed(&mut self, now: u64) -> &'static str {
        self.cookies += 1;
        let was = self.needs.food;
        self.needs.food = (self.needs.food + 0.45).min(1.0);
        self.touched(0.25, now);
        self.sulking = false;
        if was > 0.9 {
            "tô cheio… mas biscoito sempre cabe 😋"
        } else if was < HUNGRY {
            "aaah, salvou minha vida! 🍪"
        } else {
            "nham! obrigado! 🍪"
        }
    }

    /// Cara de agora (parado ou andando).
    pub fn face(&self) -> Face {
        if self.sulking {
            Face::Grumpy
        } else if self.needs.rest < TIRED {
            Face::Sleepy
        } else if self.needs.joy < SAD || self.needs.food < HUNGRY * 0.5 {
            Face::Sad
        } else {
            Face::Normal
        }
    }

    /// Peso de cada ação do cérebro agora (personalidade, hora, dia da semana, cansaço).
    pub fn weights(&self) -> [f32; BRAIN.len()] {
        use Action::*;
        let mut w = [1.0; BRAIN.len()];
        for (i, (a, _)) in BRAIN.iter().enumerate() {
            let mut k = self.personality.weight(*a);
            if self.clock.morning() && *a == Coffee {
                k *= 3.0;
            }
            if self.clock.night() && matches!(a, Sleep | Yawn | Meditate | Read) {
                k *= 2.5;
            }
            if self.clock.night() && matches!(a, Workout | Dance | Jump) {
                k *= 0.4;
            }
            match self.clock.weekday {
                1 if matches!(a, Coffee | Yawn | Meditate) => k *= 1.8,
                5 if matches!(a, Dance | Celebrate | Balloon) => k *= 2.5,
                _ => {}
            }
            if self.needs.rest < TIRED && matches!(a, Sleep | Yawn) {
                k *= 3.0;
            }
            if self.sulking && matches!(a, Dance | Wave | Juggle | Balloon) {
                k *= 0.2;
            }
            w[i] = k;
        }
        w
    }

    /// O que a vida pede antes do sorteio normal (fome, emburrado, coisa de bicho).
    pub fn urge(&mut self, rng: &mut Rng, now: u64) -> Option<Urge> {
        if self.sulking && rng.chance(0.45) {
            return Some(Urge { action: Action::Sulk, line: Some(pick(rng, &["hmpf.", "ninguém liga pra mim…", "tô de mal.", "…"])) });
        }
        if self.needs.food < HUNGRY && rng.chance(0.35) {
            let lines: &[&str] = if self.personality == Personality::Glutton {
                &["FOME! 🍪", "biscoito, biscoito, biscoito…", "*ronc* *ronc*", "me dá um biscoito? (painel → Diversão)"]
            } else {
                &["tô com fome…", "um biscoitinho cairia bem 🍪", "*ronc*", "me dá um biscoito? (painel → Diversão)"]
            };
            return Some(Urge { action: Action::Hungry, line: Some(pick(rng, lines)) });
        }
        if now >= self.critter_at && rng.chance(0.25) {
            self.critter_at = now + 4 * 60_000 + (rng.next() * 8.0 * 60_000.0) as u64;
            let (action, line) = match (rng.next() * 3.0) as u8 {
                0 => (Action::Sneeze, "atchim! 🤧"),
                1 => (Action::Hiccup, "hic!"),
                _ => (Action::Trip, "opa!"),
            };
            return Some(Urge { action, line: Some(line) });
        }
        None
    }

    /// Frase do dia da semana, uma vez por dia (`day` AAAAMMDD), quando você chega.
    pub fn weekday_line(&mut self, day: u32) -> Option<&'static str> {
        if self.weekday_said == day {
            return None;
        }
        self.weekday_said = day;
        match self.clock.weekday {
            1 => Some("segunda-feira… bora que bora ☕"),
            3 => Some("quarta-feira: metade do caminho!"),
            5 => Some("sextou! 🎉"),
            0 | 6 => Some("trabalhando no fim de semana? 👀"),
            _ => None,
        }
    }

    /// Para o config: "personalidade,comida,sono,alegria,biscoitos,carinhos".
    pub fn save(&self) -> String {
        let n = self.needs;
        format!("{},{:.3},{:.3},{:.3},{},{}", self.personality.id(), n.food, n.rest, n.joy, self.cookies, self.pets)
    }

    /// Volta do config, descontando o tempo desligado (`away_ms`): fica com fome e descansado.
    pub fn load(s: &str, away_ms: u64, rng: &mut Rng, now: u64) -> Life {
        let parts: Vec<&str> = s.split(',').collect();
        let personality = parts.first().and_then(|p| Personality::from_id(p)).unwrap_or_else(|| Life::random_personality(rng));
        let mut life = Life::new(personality, now);
        let f = |i: usize, d: f32| parts.get(i).and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite()).map_or(d, |v| v.clamp(0.0, 1.0));
        let n = |i: usize| parts.get(i).and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
        let away = away_ms as f32;
        life.needs = Needs {
            food: (f(1, 0.8) - away * 0.5 / FOOD_EMPTY_MS).max(0.2),
            rest: (f(2, 0.9) + away / REST_GAIN_MS).min(1.0),
            joy: (f(3, 0.8) - away * 0.2 / JOY_EMPTY_MS).max(0.4),
        };
        life.cookies = n(4);
        life.pets = n(5);
        life
    }
}

fn pick(rng: &mut Rng, lines: &[&'static str]) -> &'static str {
    lines[((rng.next() * lines.len() as f32) as usize).min(lines.len() - 1)]
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: f32 = 3_600_000.0;

    #[test]
    fn he_gets_hungry_and_a_cookie_fixes_it() {
        let mut life = Life::new(Personality::Curious, 0);
        for i in 0..300 {
            life.tick(60_000.0, false, true, i * 60_000);
        }
        assert!(life.needs.food < HUNGRY, "{:?}", life.needs);
        let mut rng = Rng::new(1);
        let urges: Vec<Action> = (0..40).filter_map(|_| life.urge(&mut rng, 0)).map(|u| u.action).collect();
        assert!(urges.contains(&Action::Hungry));
        let before = life.needs.food;
        assert!(life.feed(0).contains("salvou"));
        assert!(life.needs.food >= before + 0.4);
    }

    #[test]
    fn forgotten_for_hours_he_sulks_until_petted() {
        let mut life = Life::new(Personality::Hyper, 0);
        let mut now = 0;
        while now < 3 * 3_600_000 {
            now += 60_000;
            life.tick(60_000.0, false, true, now);
        }
        assert!(life.sulking);
        assert_eq!(life.face(), Face::Grumpy);
        assert!(life.pet(now).unwrap().contains("perdoo"));
        assert!(!life.sulking);
    }

    #[test]
    fn away_from_the_pc_does_not_count_as_forgotten() {
        let mut life = Life::new(Personality::Hyper, 0);
        let mut now = 0;
        while now < 4 * 3_600_000 {
            now += 60_000;
            life.tick(60_000.0, false, false, now);
        }
        assert!(!life.sulking);
    }

    #[test]
    fn sleeping_rests_him() {
        let mut life = Life::new(Personality::Lazy, 0);
        life.needs.rest = 0.1;
        assert_eq!(life.face(), Face::Sleepy);
        life.tick(10.0 * 60_000.0, true, true, 600_000);
        assert!(life.needs.rest > 0.7);
    }

    #[test]
    fn mornings_mean_coffee_and_fridays_mean_dancing() {
        let coffee = BRAIN.iter().position(|(a, _)| *a == Action::Coffee).unwrap();
        let dance = BRAIN.iter().position(|(a, _)| *a == Action::Dance).unwrap();
        let mut life = Life::new(Personality::Curious, 0);
        life.clock = Clock { weekday: 3, minute: 14 * 60 };
        let (c0, d0) = (life.weights()[coffee], life.weights()[dance]);
        life.clock = Clock { weekday: 5, minute: 8 * 60 };
        assert!(life.weights()[coffee] > c0 * 2.0);
        assert!(life.weights()[dance] > d0 * 2.0);
        assert_eq!(life.weekday_line(20261218), Some("sextou! 🎉"));
        assert_eq!(life.weekday_line(20261218), None, "uma vez por dia");
    }

    #[test]
    fn saved_life_comes_back_hungrier_and_rested() {
        let mut rng = Rng::new(3);
        let mut life = Life::new(Personality::Glutton, 0);
        life.needs = Needs { food: 0.9, rest: 0.2, joy: 0.7 };
        life.cookies = 4;
        let back = Life::load(&life.save(), (8.0 * HOUR) as u64, &mut rng, 0);
        assert_eq!(back.personality, Personality::Glutton);
        assert_eq!(back.cookies, 4);
        assert!(back.needs.food < 0.9 && back.needs.rest > 0.9);
        // config vazio: sorteia um jeito
        let fresh = Life::load("", 0, &mut rng, 0);
        assert!(PERSONALITIES.contains(&fresh.personality));
    }
}
