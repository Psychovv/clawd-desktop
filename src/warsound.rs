//! Os sons da guerra, gerados na hora, e o ouvido que descobre o que tocar olhando o jogo. Assim quem
//! recebe a partida pela rede ouve o mesmo que quem roda ela, sem nada a mais nos pacotes.

use crate::rng::Rng;
use crate::war::boss::Act;
use crate::war::{Boss, Fx, Kind, Phase, Shell, War, Weapon, CLOSE, UNDO};
use std::f32::consts::TAU;

pub const RATE: u32 = 22_050;

/// Um som para tocar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    /// Usou esta arma.
    Fire(Weapon),
    /// Explosão, com o raio.
    Boom(f32),
    Splash,
    /// A bomba de fedor abrindo.
    Gas,
    /// A panela de pressão apitando.
    Kettle,
    /// Doeu: quem.
    Hurt(usize),
    /// Alguém fala: quem e quantas sílabas.
    Talk(usize, usize),
    Bounce,
    /// Pavio e mina apitando.
    Beep,
    /// Os últimos segundos da vez.
    Tick,
    /// Começou uma vez (`true`: a sua).
    Turn(bool),
    Got,
    Warp,
    Plane,
    Hop,
    Land,
    /// Carregando a força, de 0 a 9.
    Charge(u8),
    /// Um pedacinho do barulho da mochila e da furadeira.
    Jet,
    Drill,
    /// O chão treme: erupção e avalanche.
    Rumble,
    /// O trem fantasma: o apito, um pedacinho das rodas no trilho e a risada do palhaço.
    Whistle,
    Rails,
    Laugh,
    /// A cobra gigante: o silvo, um pedacinho dela raspando no chão, e quando ela engole e cospe alguém.
    Hiss,
    Slither,
    Gulp,
    Spit,
    /// O ídolo de ouro na mão de alguém, o templo tremendo e a pedra: o tombo e um pedacinho dela rolando.
    Idol,
    Temple,
    Thud,
    Roll,
    /// Pedra: a parede subindo, a estalactite quebrando.
    Stone,
    /// A janela que fecha, e a terra que volta.
    Shut,
    Undo,
    Win,
    Lose,
}

/// Onde o som é montado, camada por camada.
struct Tape {
    buf: Vec<f32>,
    rng: Rng,
}

#[derive(Clone, Copy)]
enum Wave {
    Sine,
    Square,
    Saw,
}

fn samples(ms: f32) -> usize {
    (RATE as f32 * ms / 1000.0) as usize
}

impl Tape {
    fn put(&mut self, at: f32, ms: f32, vol: f32, decay: f32, mut wave: impl FnMut(f32, &mut Rng) -> f32) {
        let (from, n) = (samples(at), samples(ms));
        if self.buf.len() < from + n {
            self.buf.resize(from + n, 0.0);
        }
        for i in 0..n {
            let k = i as f32 / n as f32;
            // entra em 3 ms e sempre termina no zero, para não estalar
            let env = (i as f32 / samples(3.0) as f32).min(1.0) * (1.0 - k).powf(decay);
            self.buf[from + i] += wave(k, &mut self.rng) * env * vol;
        }
    }

    /// Nota que desliza de `f0` a `f1`.
    fn tone(&mut self, at: f32, ms: f32, (f0, f1): (f32, f32), wave: Wave, vol: f32, decay: f32) {
        let mut turn = 0.0f32;
        self.put(at, ms, vol, decay, |k, _| {
            turn = (turn + f0 * (f1 / f0).powf(k) / RATE as f32).fract();
            match wave {
                Wave::Sine => (turn * TAU).sin(),
                Wave::Square => if turn < 0.5 { 0.6 } else { -0.6 },
                Wave::Saw => 1.0 - 2.0 * turn,
            }
        });
    }

    /// Chiado: grave se o corte é baixo, agudo se é alto. O corte também desliza.
    fn hiss(&mut self, at: f32, ms: f32, (c0, c1): (f32, f32), vol: f32, decay: f32) {
        let (mut a, mut b) = (0.0f32, 0.0f32);
        self.put(at, ms, vol, decay, |k, rng| {
            let cut = c0 * (c1 / c0).powf(k);
            let g = 1.0 - (-TAU * cut / RATE as f32).exp();
            a += (rng.next() * 2.0 - 1.0 - a) * g;
            b += (a - b) * g;
            // o filtro tira volume: devolve
            b * (0.6 / g.sqrt()).min(7.0)
        });
    }

    /// Uma sílaba: uma corda vocal e a boca numa vogal.
    fn voice(&mut self, at: f32, ms: f32, (f0, f1): (f32, f32), vowel: usize, vol: f32) {
        const MOUTH: [(f32, f32); 5] = [(850.0, 1400.0), (560.0, 2100.0), (340.0, 2600.0), (520.0, 980.0), (380.0, 820.0)];
        let (m1, m2) = MOUTH[vowel % MOUTH.len()];
        // dois ressonadores simples
        let make = |f: f32| {
            let r = (-std::f32::consts::PI * 110.0 / RATE as f32).exp();
            (2.0 * r * (TAU * f / RATE as f32).cos(), -r * r, (1.0 - r) * 1.6)
        };
        let (p1, p2) = (make(m1), make(m2));
        let (mut s1, mut s2, mut turn) = ([0.0f32; 2], [0.0f32; 2], 0.0f32);
        self.put(at, ms, vol, 0.7, |k, _| {
            turn = (turn + f0 * (f1 / f0).powf(k) * (1.0 + 0.02 * (k * 40.0).sin()) / RATE as f32).fract();
            let push = 1.0 - 2.0 * turn;
            let ring = |p: (f32, f32, f32), s: &mut [f32; 2]| {
                let y = p.0 * s[0] + p.1 * s[1] + p.2 * push;
                *s = [y, s[0]];
                y
            };
            0.6 * ring(p1, &mut s1) + 0.36 * ring(p2, &mut s2)
        });
    }
}

/// A altura da voz de cada Clawd.
fn pitch(who: usize) -> f32 {
    [330.0, 400.0, 290.0, 450.0, 360.0, 270.0, 420.0, 310.0][who % 8]
}

/// O som pronto, em 16 bits. `n` muda um pouco cada vez, para não cansar.
pub fn render(cue: Cue, n: u64) -> Vec<i16> {
    use Wave::*;
    let mut t = Tape { buf: Vec::new(), rng: Rng::new(n ^ 0x7f4a) };
    let odd = 0.94 + 0.12 * t.rng.next();
    match cue {
        Cue::Boom(r) => {
            // quanto maior, mais grave e mais comprida
            let big = (r / 30.0).clamp(0.25, 1.2);
            let ms = 380.0 + 620.0 * big;
            t.hiss(0.0, 60.0, (7000.0, 3000.0), 0.5, 1.0);
            t.hiss(0.0, ms, (2600.0 * odd, 110.0), 0.75, 1.8);
            t.tone(0.0, ms * 0.7, (150.0 * odd, 34.0), Sine, 0.85, 1.6);
            t.hiss(90.0, ms * 1.1, (420.0, 80.0), 0.35 * big, 1.5);
        }
        Cue::Fire(w) => match w {
            Weapon::Bazooka => {
                t.tone(0.0, 130.0, (260.0 * odd, 60.0), Sine, 0.7, 1.4);
                t.hiss(0.0, 420.0, (3200.0, 700.0), 0.35, 1.8);
            }
            Weapon::Shotgun => {
                t.hiss(0.0, 260.0, (8000.0, 500.0), 0.8, 2.6);
                t.tone(0.0, 110.0, (190.0 * odd, 50.0), Sine, 0.7, 1.4);
                // recarrega
                t.hiss(330.0, 45.0, (5000.0, 2500.0), 0.28, 1.5);
                t.hiss(430.0, 55.0, (3500.0, 1800.0), 0.32, 1.5);
            }
            Weapon::Cat => {
                t.voice(0.0, 170.0, (520.0 * odd, 780.0), 2, 0.5);
                t.voice(150.0, 420.0, (780.0 * odd, 430.0), 0, 0.6);
            }
            Weapon::Bird => {
                for (i, f) in [2300.0, 2900.0, 2500.0, 3200.0].into_iter().enumerate() {
                    t.tone(i as f32 * 85.0, 70.0, (f * odd, f * 1.25), Sine, 0.25, 1.0);
                }
            }
            Weapon::Shove => {
                t.hiss(0.0, 90.0, (900.0, 3000.0), 0.3, 0.6);
                t.tone(80.0, 140.0, (210.0 * odd, 55.0), Sine, 0.8, 1.6);
                t.hiss(80.0, 60.0, (2500.0, 800.0), 0.4, 1.5);
            }
            Weapon::Rope => {
                t.hiss(0.0, 130.0, (1500.0, 5000.0), 0.25, 0.7);
                t.tone(110.0, 260.0, (240.0 * odd, 225.0), Saw, 0.22, 2.2);
            }
            Weapon::Strike | Weapon::Statue => {
                for i in 0..3 {
                    t.tone(i as f32 * 90.0, 60.0, (1250.0, 1250.0), Square, 0.16, 0.5);
                }
                t.hiss(290.0, 160.0, (4000.0, 3500.0), 0.1, 0.8);
            }
            Weapon::Fan => t.hiss(0.0, 900.0, (500.0, 1700.0 * odd), 0.45, 0.9),
            Weapon::Rocket => {
                t.hiss(0.0, 1300.0, (400.0, 2600.0), 0.55, 0.8);
                t.tone(0.0, 1200.0, (70.0, 130.0), Saw, 0.2, 0.8);
            }
            Weapon::Umbrella => {
                t.hiss(0.0, 60.0, (900.0, 4000.0), 0.5, 0.5);
                t.tone(45.0, 120.0, (300.0 * odd, 170.0), Sine, 0.4, 1.6);
            }
            Weapon::Paper => {
                for i in 0..6 {
                    t.hiss(i as f32 * 75.0, 60.0, (3000.0, 6000.0), 0.18, 1.0);
                }
            }
            Weapon::Pigeon => {
                for i in 0..3 {
                    let at = i as f32 * 150.0;
                    t.tone(at, 130.0, (330.0 * odd, 270.0), Sine, 0.4, 0.8);
                    t.hiss(at, 70.0, (1200.0, 2400.0), 0.18, 1.0);
                }
            }
            Weapon::Mole => {
                for i in 0..3 {
                    t.voice(i as f32 * 80.0, 65.0, (900.0 * odd, 1250.0), 2, 0.4);
                }
            }
            Weapon::Mine => {
                t.tone(0.0, 45.0, (900.0, 700.0), Square, 0.2, 1.0);
                t.tone(110.0, 60.0, (1350.0, 1350.0), Square, 0.16, 0.6);
            }
            Weapon::Cooker => {
                // lata
                t.tone(0.0, 260.0, (620.0 * odd, 600.0), Square, 0.16, 2.0);
                t.tone(0.0, 340.0, (1430.0 * odd, 1400.0), Sine, 0.25, 2.0);
                t.hiss(0.0, 60.0, (4000.0, 2000.0), 0.3, 1.5);
            }
            // jogou da mão
            _ => t.hiss(0.0, 210.0, (700.0 * odd, 2600.0), 0.4, 1.2),
        },
        Cue::Splash => {
            t.hiss(0.0, 520.0, (4200.0, 700.0), 0.5, 1.9);
            t.tone(0.0, 120.0, (190.0 * odd, 70.0), Sine, 0.5, 1.4);
            for i in 0..5 {
                let f = 380.0 + 520.0 * t.rng.next();
                t.tone(170.0 + i as f32 * 75.0, 60.0, (f, f * 1.7), Sine, 0.2, 1.0);
            }
        }
        Cue::Gas => {
            t.tone(0.0, 260.0, (105.0 * odd, 62.0), Saw, 0.35, 0.8);
            t.hiss(120.0, 900.0, (1500.0, 500.0), 0.4, 1.4);
        }
        Cue::Kettle => {
            // sobe até doer
            t.tone(0.0, 1450.0, (1100.0, 2500.0), Sine, 0.3, 0.2);
            t.tone(0.0, 1450.0, (1112.0, 2530.0), Sine, 0.2, 0.2);
            t.hiss(0.0, 1450.0, (4000.0, 7000.0), 0.16, 0.3);
        }
        Cue::Hurt(who) => {
            let f = pitch(who) * odd * 1.25;
            t.voice(0.0, 110.0, (f, f * 1.35), 0, 0.6);
            t.voice(95.0, 170.0, (f * 1.3, f * 0.8), 2, 0.45);
        }
        Cue::Talk(who, words) => {
            // ninguém entende, mas dá para sentir o tom
            let f = pitch(who);
            let mut at = 0.0;
            for i in 0..words.clamp(2, 9) {
                let ms = 70.0 + 55.0 * t.rng.next();
                let (a, b) = (0.86 + 0.34 * t.rng.next(), 0.86 + 0.34 * t.rng.next());
                let vowel = (t.rng.next() * 5.0) as usize;
                // a última sílaba sobe
                let end = if i + 1 == words.clamp(2, 9) { b * 1.25 } else { b };
                t.voice(at, ms, (f * a, f * end), vowel, 0.42);
                at += ms + 14.0 + if t.rng.chance(0.2) { 60.0 } else { 0.0 };
            }
        }
        Cue::Bounce => {
            t.tone(0.0, 55.0, (520.0 * odd, 260.0), Sine, 0.4, 1.5);
            t.hiss(0.0, 25.0, (5000.0, 3000.0), 0.2, 1.0);
        }
        Cue::Beep => t.tone(0.0, 55.0, (1650.0, 1650.0), Square, 0.17, 0.4),
        Cue::Tick => {
            t.tone(0.0, 40.0, (980.0, 940.0), Sine, 0.4, 1.4);
            t.hiss(0.0, 14.0, (7000.0, 5000.0), 0.25, 1.0);
        }
        Cue::Turn(mine) => {
            let list: &[f32] = if mine { &[659.0, 988.0] } else { &[494.0, 392.0] };
            for (i, f) in list.iter().enumerate() {
                t.tone(i as f32 * 95.0, 190.0, (*f, *f), Sine, if mine { 0.32 } else { 0.18 }, 1.6);
                t.tone(i as f32 * 95.0, 120.0, (*f * 2.0, *f * 2.0), Sine, 0.08, 1.8);
            }
        }
        Cue::Got => {
            for (i, f) in [784.0, 1047.0, 1319.0].into_iter().enumerate() {
                t.tone(i as f32 * 60.0, 130.0, (f, f), Square, 0.17, 1.6);
            }
        }
        Cue::Warp => {
            t.tone(0.0, 320.0, (260.0, 1700.0 * odd), Sine, 0.3, 0.8);
            t.tone(40.0, 320.0, (390.0, 2500.0 * odd), Sine, 0.16, 0.8);
        }
        Cue::Plane => {
            t.tone(0.0, 1000.0, (118.0 * odd, 78.0), Saw, 0.22, 0.7);
            t.tone(0.0, 1000.0, (121.0 * odd, 80.0), Saw, 0.2, 0.7);
            t.hiss(0.0, 1000.0, (1600.0, 500.0), 0.16, 0.8);
        }
        Cue::Hop => t.tone(0.0, 95.0, (270.0 * odd, 560.0), Sine, 0.24, 0.9),
        Cue::Land => {
            t.tone(0.0, 60.0, (150.0 * odd, 70.0), Sine, 0.4, 1.4);
            t.hiss(0.0, 50.0, (1400.0, 500.0), 0.16, 1.4);
        }
        Cue::Charge(level) => {
            let f = 210.0 * 1.13f32.powi(level.min(9) as i32);
            t.tone(0.0, 95.0, (f, f * 1.1), Square, 0.14, 0.7);
        }
        Cue::Jet => t.hiss(0.0, 210.0, (900.0 * odd, 1500.0), 0.3, 0.8),
        Cue::Drill => {
            t.tone(0.0, 190.0, (96.0 * odd, 110.0), Saw, 0.3, 0.6);
            t.hiss(0.0, 190.0, (2600.0, 1800.0), 0.16, 0.8);
        }
        Cue::Rumble => {
            t.hiss(0.0, 1500.0, (160.0, 260.0), 0.7, 0.9);
            t.tone(0.0, 1300.0, (46.0, 38.0), Sine, 0.6, 0.9);
        }
        Cue::Whistle => {
            // três notas que não combinam, caindo no fim
            for f in [311.0, 370.0, 466.0] {
                t.tone(0.0, 260.0, (f * 0.94, f), Saw, 0.13, 0.4);
                t.tone(330.0, 1150.0, (f, f * 0.84), Saw, 0.14, 0.7);
            }
            t.hiss(0.0, 1400.0, (2400.0, 1500.0), 0.12, 0.7);
        }
        Cue::Rails => {
            for at in [0.0, 70.0] {
                t.hiss(at, 90.0, (900.0 * odd, 350.0), 0.4, 1.6);
                t.tone(at, 60.0, (92.0 * odd, 60.0), Sine, 0.4, 1.4);
            }
        }
        Cue::Laugh => {
            // cada "ha" um pouco mais baixo que o outro, e o último se arrasta
            for i in 0..7 {
                let (at, f) = (i as f32 * 165.0, 208.0 * 0.945f32.powi(i) * odd);
                let ms = if i == 6 { 420.0 } else { 125.0 };
                t.hiss(at, 45.0, (1500.0, 1100.0), 0.16, 0.8);
                t.voice(at + 18.0, ms, (f * 1.22, f * 0.86), 0, 0.62);
                t.voice(at + 18.0, ms, (f * 0.62, f * 0.43), 3, 0.42);
            }
        }
        Cue::Hiss => {
            // um "sss" que cresce, com a língua tremendo, e o guizo por baixo
            t.put(0.0, 1250.0, 0.55, 0.5, |k, rng| (rng.next() * 2.0 - 1.0) * (k * 5.0).min(1.0) * (0.8 + 0.2 * (k * 210.0).sin()));
            t.hiss(0.0, 1200.0, (5200.0, 3000.0), 0.3, 0.7);
            for i in 0..22 {
                t.hiss(i as f32 * 52.0, 30.0, (3600.0 * odd, 2400.0), 0.22, 1.2);
            }
            t.tone(0.0, 900.0, (74.0, 52.0), Saw, 0.16, 0.8);
        }
        Cue::Slither => {
            t.hiss(0.0, 170.0, (700.0 * odd, 1500.0), 0.3, 0.8);
            t.tone(0.0, 150.0, (58.0 * odd, 48.0), Sine, 0.45, 1.0);
        }
        Cue::Gulp => {
            t.tone(0.0, 110.0, (420.0 * odd, 120.0), Sine, 0.6, 0.6);
            t.tone(125.0, 190.0, (110.0, 330.0 * odd), Sine, 0.6, 1.0);
            t.hiss(0.0, 60.0, (1600.0, 500.0), 0.3, 1.2);
        }
        Cue::Spit => {
            t.hiss(0.0, 210.0, (900.0, 4200.0), 0.5, 1.0);
            t.tone(0.0, 190.0, (150.0 * odd, 620.0), Sine, 0.45, 1.0);
        }
        Cue::Idol => {
            // um acorde de tesouro, com um brilho no fim
            for (i, f) in [523.0, 659.0, 784.0, 1047.0, 1319.0].into_iter().enumerate() {
                t.tone(i as f32 * 70.0, 420.0, (f, f), Sine, 0.22, 1.4);
                t.tone(i as f32 * 70.0, 260.0, (f * 2.0, f * 2.0), Square, 0.06, 1.8);
            }
            for i in 0..5 {
                t.tone(420.0 + i as f32 * 55.0, 120.0, (2093.0 + 260.0 * i as f32, 2200.0 + 260.0 * i as f32), Sine, 0.1, 1.6);
            }
        }
        Cue::Temple => {
            // pedra arrastando em pedra, cada vez mais forte
            t.put(0.0, 1300.0, 0.7, 0.25, |k, rng| (rng.next() * 2.0 - 1.0) * k * (0.6 + 0.4 * (k * 95.0).sin()) * 0.5);
            t.hiss(0.0, 1300.0, (130.0, 330.0), 0.7, 0.3);
            t.tone(0.0, 1300.0, (44.0, 58.0), Sine, 0.6, 0.4);
        }
        Cue::Thud => {
            t.tone(0.0, 260.0, (95.0 * odd, 34.0), Sine, 0.95, 1.4);
            t.hiss(0.0, 240.0, (1300.0, 200.0), 0.6, 1.8);
        }
        Cue::Roll => {
            for at in [0.0, 85.0] {
                t.hiss(at, 110.0, (520.0 * odd, 240.0), 0.5, 1.2);
                t.tone(at, 95.0, (70.0 * odd, 46.0), Sine, 0.55, 1.2);
            }
        }
        Cue::Stone => {
            t.hiss(0.0, 170.0, (1500.0 * odd, 300.0), 0.6, 1.6);
            t.tone(0.0, 110.0, (120.0, 55.0), Sine, 0.5, 1.5);
        }
        Cue::Shut => {
            for (i, f) in [880.0, 659.0, 440.0].into_iter().enumerate() {
                t.tone(i as f32 * 110.0, 170.0, (f, f * 0.97), Sine, 0.32, 1.4);
            }
            t.hiss(330.0, 160.0, (2400.0, 400.0), 0.3, 1.4);
        }
        Cue::Undo => {
            // a explosão, de trás para a frente
            t.put(0.0, 420.0, 0.5, 0.05, |k, rng| (rng.next() * 2.0 - 1.0) * k * k * 0.5);
            t.tone(0.0, 420.0, (70.0, 620.0 * odd), Sine, 0.45, 0.3);
        }
        Cue::Win => {
            for (at, ms, f) in [(0.0, 130.0, 523.0), (120.0, 130.0, 659.0), (240.0, 130.0, 784.0), (360.0, 240.0, 1047.0), (560.0, 120.0, 784.0), (680.0, 620.0, 1047.0)] {
                t.tone(at, ms, (f, f), Square, 0.2, 1.1);
                t.tone(at, ms, (f / 2.0, f / 2.0), Sine, 0.22, 1.1);
            }
        }
        Cue::Lose => {
            for (at, ms, f0, f1) in [(0.0, 260.0, 392.0, 386.0), (280.0, 260.0, 370.0, 364.0), (560.0, 260.0, 349.0, 343.0), (840.0, 760.0, 330.0, 285.0)] {
                t.tone(at, ms, (f0, f1), Saw, 0.2, 0.9);
                t.tone(at, ms, (f0 / 2.0, f1 / 2.0), Sine, 0.2, 0.9);
            }
        }
    }
    // o que passar do limite amacia, em vez de rasgar
    t.buf.iter().map(|v| (v.tanh() * 0.72 * i16::MAX as f32) as i16).collect()
}

/// Quem escuta o jogo. Chamado a cada quadro, diz o que é novo desde a última vez.
#[derive(Default)]
pub struct Ear {
    seen: Vec<(u64, i32, i32)>,
    turn: u32,
    flying: bool,
    over: bool,
    hurt: Vec<u64>,
    ground: Vec<bool>,
    /// Quem está dentro da cobra.
    inside: Vec<bool>,
    shells: Vec<Shell>,
    holes: usize,
    charge: u8,
    second: u64,
    news: u64,
    wind: f32,
    rope: bool,
    glide: bool,
    /// Quando o palhaço ri de novo.
    laugh: u64,
    /// Até quando o barulho contínuo que está tocando dura.
    loops: u64,
    beep: u64,
    /// O que o chefe está fazendo, e se já ficou bravo.
    boss: Option<Act>,
    angry: bool,
    /// Quantas coisas ele já jogou neste golpe.
    tossed: usize,
    ready: bool,
}

impl Ear {
    /// O chefe: a voz dele no começo de cada golpe, quando fica bravo e quando joga alguma coisa.
    fn beast(&mut self, b: &Boss, now: u64, out: &mut Vec<Cue>) {
        let voice = match b.kind {
            Kind::Cobra => Cue::Hiss,
            Kind::Clown => Cue::Laugh,
            Kind::Giant => Cue::Rumble,
        };
        if b.angry() && !self.angry {
            out.push(voice);
        }
        self.angry = b.angry();
        let act = b.act.map(|a| a.0);
        if act != self.boss {
            self.tossed = 0;
            out.extend(act.map(|act| match act {
                Act::Dive | Act::Fall => Cue::Rumble,
                Act::Train => Cue::Whistle,
                Act::Leap => Cue::Hop,
                Act::Swipe => Cue::Plane,
                Act::Throw => Cue::Thud,
                _ => voice,
            }));
        }
        self.boss = act;
        let Some((act, age)) = b.act else { return };
        // cada gota, balão ou pedaço que sai
        let gone = (0..b.marks.len()).filter(|&i| b.thrown(i).is_some() || age >= b.lands(act, i)).count();
        if matches!(act, Act::Venom | Act::Balloons | Act::Throw) && gone > self.tossed {
            self.tossed = gone;
            out.push(if act == Act::Venom { Cue::Spit } else { Cue::Bounce });
        }
        if act == Act::Train && age > 600 && age < b.lands(act, 0) && now >= self.loops {
            self.loops = now + 150;
            out.push(Cue::Rails);
        }
    }

    pub fn listen(&mut self, war: &War, me: usize) -> Vec<Cue> {
        let mut out = Vec::new();
        let now = war.now;
        let turning = matches!(war.phase, Phase::Turn { .. });
        let who = war.acting();

        let effects: Vec<_> = war.effects.iter().map(|e| (e.at, e.x as i32, e.y as i32)).collect();
        for (e, _) in war.effects.iter().zip(&effects).filter(|(_, k)| !self.seen.contains(k)) {
            match e.fx {
                Fx::Boom { r } => out.push(Cue::Boom(r)),
                Fx::Splash => out.push(Cue::Splash),
                Fx::Gas { .. } => out.push(Cue::Gas),
                Fx::Got(_) => out.push(Cue::Got),
                Fx::Warp => out.push(Cue::Warp),
                Fx::Plane => out.push(Cue::Plane),
                Fx::Trace => out.push(Cue::Fire(Weapon::Shotgun)),
                Fx::Block(_) => out.push(Cue::Stone),
                Fx::Gush => out.push(Cue::Plane),
                Fx::Idol => out.push(Cue::Idol),
                Fx::Damage(_) | Fx::Heal(_) | Fx::Puff | Fx::Dust => {}
            }
        }
        self.seen = effects;

        for (i, f) in war.fighters.iter().enumerate() {
            let hurt = f.alive && f.hurt_until > now && self.hurt.get(i).is_some_and(|h| *h <= now);
            if hurt {
                out.push(Cue::Hurt(i));
            }
            let was = self.ground.get(i).copied().unwrap_or(f.grounded);
            if f.alive && was != f.grounded && !hurt && f.hurt_until <= now && war.rope.is_none() && war.jet.is_none() {
                if f.grounded {
                    out.push(Cue::Land);
                } else if i == war.active && turning && f.vy < 0.0 {
                    out.push(Cue::Hop);
                }
            }
        }
        let inside = war.fighters.iter().map(|f| f.swallowed());
        for (was, is) in self.inside.iter().copied().zip(inside.clone()).filter(|(was, is)| was != is) {
            out.push(if is && !was { Cue::Gulp } else { Cue::Spit });
        }
        self.inside = inside.collect();
        self.hurt = war.fighters.iter().map(|f| f.hurt_until).collect();
        self.ground = war.fighters.iter().map(|f| f.grounded).collect();

        if let Some(b) = &war.boss {
            self.beast(b, now, &mut out);
        }
        // atirou: a vez acabou de virar tiro no ar
        let flying = war.phase == Phase::Flying && !war.boss_busy();
        let new = |w: Weapon| war.shells.iter().any(|s| s.weapon == w) && !self.shells.iter().any(|s| s.weapon == w);
        let wild = [Weapon::Ember, Weapon::Snow].into_iter().any(new);
        if wild {
            out.push(Cue::Rumble);
        }
        if new(Weapon::Train) {
            out.push(Cue::Whistle);
            self.laugh = now + 500;
        }
        if new(Weapon::Snake) {
            out.push(Cue::Hiss);
        }
        if new(Weapon::Boulder) {
            out.push(Cue::Temple);
        }
        if war.visitor().is_some_and(|v| v.weapon == Weapon::Train) && now >= self.laugh {
            self.laugh = now + 2100;
            out.push(Cue::Laugh);
        }
        out.extend([Weapon::Rocket, Weapon::Paper].into_iter().filter(|w| new(*w)).map(Cue::Fire));
        if flying && !self.flying && !wild && !new(Weapon::Paper) && !new(Weapon::Train) && !new(Weapon::Snake) && !matches!(war.weapon, Weapon::Shotgun | Weapon::Teleport) {
            out.push(Cue::Fire(war.weapon));
        }
        self.flying = flying;
        for s in &war.shells {
            let hops = matches!(s.weapon, Weapon::Grenade | Weapon::Triple | Weapon::Cat | Weapon::Cooker);
            let old = self.shells.iter().find(|o| o.weapon == s.weapon && o.owner == s.owner && o.age <= s.age);
            if s.weapon == Weapon::Boulder && old.is_some_and(|o| o.vy > 90.0 && s.vy < 1.0) {
                out.push(Cue::Thud);
            }
            // grudou
            let stuck = s.weapon == Weapon::Sticky && s.vx == 0.0 && s.vy == 0.0 && old.is_some_and(|o| o.vx != 0.0 || o.vy != 0.0);
            if s.whistling() && old.is_some_and(|o| !o.whistling()) {
                out.push(Cue::Kettle);
            }
            if stuck || hops && old.is_some_and(|o| o.vy > 25.0 && s.vy < 0.0) {
                out.push(Cue::Bounce);
            }
        }
        // pavio e minas: apita cada vez mais depressa
        let left = war.shells.iter().filter(|s| matches!(s.weapon, Weapon::Grenade | Weapon::Sticky | Weapon::Dynamite | Weapon::Triple)).map(|s| s.fuse.saturating_sub(s.age));
        let left = left.chain(war.props.iter().filter_map(|p| p.fuse)).min();
        if let Some(left) = left.filter(|_| now >= self.beep) {
            self.beep = now + (left / 5).clamp(90, 500);
            out.push(Cue::Beep);
        }
        self.shells = war.shells.clone();

        for h in war.holes.get(self.holes..).unwrap_or_default().iter() {
            // só a parede: os buracos já fizeram barulho
            match h.2 {
                -1.0 => out.push(Cue::Stone),
                UNDO => out.push(Cue::Undo),
                CLOSE => out.push(Cue::Shut),
                _ => {}
            }
        }
        self.holes = war.holes.len();
        if war.rope.is_some() && !self.rope {
            out.push(Cue::Fire(Weapon::Rope));
        }
        self.rope = war.rope.is_some();
        if war.glide && !self.glide {
            out.push(Cue::Fire(Weapon::Umbrella));
        }
        self.glide = war.glide;
        if turning && self.turn == war.turn && (war.wind - self.wind).abs() > 0.01 {
            out.push(Cue::Fire(Weapon::Fan));
        }
        self.wind = war.wind;
        if now >= self.loops {
            let hum = if let Some(v) = war.visitor() { Some(if v.weapon == Weapon::Snake { Cue::Slither } else { Cue::Rails }) } else if war.boulder().is_some_and(|b| b.vx != 0.0) { Some(Cue::Roll) } else if war.drill.is_some() || war.shells.iter().any(|s| s.weapon == Weapon::Mole && s.dive) { Some(Cue::Drill) } else if war.jet.is_some() && !who.grounded && who.vy < 0.0 { Some(Cue::Jet) } else { None };
            if let Some(hum) = hum {
                self.loops = now + 150;
                out.push(hum);
            }
        }

        let charge = war.charge.map_or(0, |c| 1 + (c * 9.0) as u8);
        if charge > self.charge {
            out.push(Cue::Charge(charge - 1));
        }
        self.charge = charge;
        if let Some(n) = war.news.filter(|n| n.at > self.news) {
            self.news = n.at;
            if let Some((i, line)) = n.speech(war) {
                out.push(Cue::Talk(i, line.chars().filter(|c| "aeiouáéíóúãõâêô".contains(*c)).count()));
            }
        }
        if let Phase::Turn { until } = war.phase {
            let second = until.saturating_sub(now).div_ceil(1000);
            if self.turn != war.turn {
                out.push(Cue::Turn(who.team == me));
            } else if second != self.second && (1..=5).contains(&second) {
                out.push(Cue::Tick);
            }
            self.second = second;
            self.turn = war.turn;
        }
        if let (Phase::Over { winner, .. }, false) = (war.phase, self.over) {
            self.over = true;
            out.push(if winner == Some(me) || war.won(me) { Cue::Win } else { Cue::Lose });
        }
        // a primeira escutada só conhece o jogo
        if !std::mem::replace(&mut self.ready, true) {
            out.retain(|c| matches!(c, Cue::Turn(_)));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::war::{Bot, Input, Level, WEAPONS};
    use crate::warmap::Map;

    fn all() -> Vec<Cue> {
        let mut list = vec![
            Cue::Splash, Cue::Hurt(0), Cue::Talk(1, 6), Cue::Bounce, Cue::Beep, Cue::Tick, Cue::Turn(true), Cue::Turn(false), Cue::Got, Cue::Warp, Cue::Plane, Cue::Hop, Cue::Land,
            Cue::Jet, Cue::Drill, Cue::Rumble, Cue::Whistle, Cue::Rails, Cue::Laugh, Cue::Hiss, Cue::Slither, Cue::Gulp, Cue::Spit, Cue::Idol, Cue::Temple, Cue::Thud, Cue::Roll, Cue::Stone, Cue::Win, Cue::Lose,
        ];
        list.extend([4.0, 10.0, 15.0, 22.0, 30.0, 40.0].map(Cue::Boom));
        list.extend((0..10).map(Cue::Charge));
        list.extend(WEAPONS.into_iter().chain([Weapon::Rocket, Weapon::Paper]).map(Cue::Fire));
        list
    }

    /// Todo som toca, não estoura, não estala no fim e é curto.
    #[test]
    fn every_sound_is_clean() {
        for cue in all() {
            for n in 0..3 {
                let s = render(cue, n);
                let peak = s.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0);
                assert!((1500..26_000).contains(&peak), "{cue:?}: pico {peak}");
                assert!((samples(30.0)..samples(1700.0)).contains(&s.len()), "{cue:?}: {} amostras", s.len());
                assert!(s[s.len() - 1].abs() < 400 && s[0].abs() < 2500, "{cue:?}: estala");
                let mean = s.iter().map(|v| *v as f32).sum::<f32>() / s.len() as f32;
                assert!(mean.abs() < 900.0, "{cue:?}: fora do centro ({mean})");
            }
        }
        assert!(render(Cue::Boom(40.0), 0).len() > render(Cue::Boom(10.0), 0).len());
    }

    /// Uma partida inteira: ouve de tudo, sem metralhar.
    #[test]
    fn the_ear_hears_the_whole_war() {
        let mut war = War::new(Map::Volcano, 5);
        let (mut ear, mut bot) = (Ear::default(), Bot::new(Level::Normal, 5));
        let (mut heard, mut frames) = (Vec::new(), 0);
        while war.finished().is_none() {
            let input = bot.input(&war);
            war.step(input);
            war.step(input);
            frames += 1;
            heard.extend(ear.listen(&war, 0));
        }
        let count = |f: fn(&Cue) -> bool| heard.iter().filter(|c| f(c)).count();
        assert_eq!(count(|c| matches!(c, Cue::Turn(_))), war.turn as usize);
        assert_eq!(count(|c| matches!(c, Cue::Win | Cue::Lose)), 1);
        assert!(count(|c| matches!(c, Cue::Boom(_))) > 8);
        assert!(count(|c| matches!(c, Cue::Hurt(_))) > 3 && count(|c| matches!(c, Cue::Fire(_))) > 8);
        assert!(count(|c| matches!(c, Cue::Talk(..))) > 3 && count(|c| *c == Cue::Rumble) >= 1);
        assert!(heard.len() * 3 < frames, "{} sons em {frames} quadros", heard.len());
    }

    /// Os chefes têm voz: silvo, apito, risada e tombo, sem metralhar.
    #[test]
    fn the_bosses_are_heard() {
        for (kind, voice) in [(Kind::Cobra, Cue::Hiss), (Kind::Clown, Cue::Laugh), (Kind::Giant, Cue::Rumble)] {
            let mut war = War::with_boss(kind, Level::Easy, 5, crate::war::Rules::default());
            let (mut ear, mut bot) = (Ear::default(), Bot::new(Level::Normal, 5));
            let (mut heard, mut frames) = (Vec::new(), 0);
            while war.finished().is_none() {
                let input = bot.input(&war);
                (0..2).for_each(|_| war.step(input));
                frames += 1;
                heard.extend(ear.listen(&war, 1));
            }
            assert!(heard.contains(&voice), "{kind:?}");
            assert_eq!(heard.contains(&Cue::Win), war.won(1));
            assert!(heard.len() * 3 < frames, "{kind:?}: {} sons em {frames} quadros", heard.len());
        }
    }

    /// Quem recebe a partida pela rede ouve os mesmos tiros e explosões.
    #[test]
    fn the_other_side_hears_it_too() {
        let (mut host, mut guest) = (War::new(Map::Isles, 7), War::new(Map::Isles, 7));
        let (mut a, mut b) = (Ear::default(), Ear::default());
        let mut bot = Bot::new(Level::Normal, 7);
        let (mut here, mut there) = (Vec::new(), Vec::new());
        let loud = |c: &Cue| matches!(c, Cue::Boom(_) | Cue::Fire(_) | Cue::Splash | Cue::Turn(_) | Cue::Talk(..));
        while host.turn < 9 && host.finished().is_none() {
            for _ in 0..2 {
                let input = bot.input(&host);
                host.step(input);
            }
            let text = crate::warnet::state_json(&host, guest.holes.len()).to_string();
            crate::warnet::apply(&mut guest, &serde_json::from_str(&text).unwrap()).unwrap();
            here.extend(a.listen(&host, 0).into_iter().filter(loud));
            there.extend(b.listen(&guest, 1).into_iter().filter(loud));
        }
        let kinds = |l: &[Cue]| l.iter().map(|c| match c {
            Cue::Turn(_) => "vez".to_string(),
            Cue::Boom(_) => "bum".to_string(),
            c => format!("{c:?}"),
        }).collect::<Vec<_>>();
        assert!(here.len() > 20);
        assert_eq!(kinds(&here), kinds(&there));
    }

    /// O trem apita, anda no trilho e o palhaço ri, mais de uma vez.
    #[test]
    fn the_ghost_train_is_heard() {
        let mut war = War::new(Map::Park, 2);
        let mut ear = Ear::default();
        let mut heard = Vec::new();
        while war.turn < 6 {
            war.step(Input { skip: matches!(war.phase, Phase::Turn { .. }), ..Default::default() });
            heard.extend(ear.listen(&war, 0));
        }
        let count = |c: Cue| heard.iter().filter(|h| **h == c).count();
        assert_eq!(count(Cue::Whistle), 1);
        assert!((2..=4).contains(&count(Cue::Laugh)) && count(Cue::Rails) > 15, "{} {}", count(Cue::Laugh), count(Cue::Rails));
    }

    #[test]
    fn the_giant_snake_is_heard() {
        let mut war = War::new(Map::Jungle, 2);
        let mut ear = Ear::default();
        let mut heard = Vec::new();
        while war.turn < 6 {
            war.step(Input { skip: matches!(war.phase, Phase::Turn { .. }), ..Default::default() });
            // alguém esperando na primeira gruta
            if war.visitor().is_some_and(|v| v.age < 20) {
                let (x, y) = war.world.land.rail.dots[400];
                (war.fighters[0].x, war.fighters[0].y) = (x as f32, y as f32 + 8.0);
            }
            heard.extend(ear.listen(&war, 0));
        }
        let count = |c: Cue| heard.iter().filter(|h| **h == c).count();
        assert_eq!((count(Cue::Hiss), count(Cue::Rails), count(Cue::Laugh)), (1, 0, 0));
        assert!(count(Cue::Gulp) >= 1 && count(Cue::Gulp) == count(Cue::Spit) && count(Cue::Slither) > 25, "{} {}", count(Cue::Gulp), count(Cue::Slither));
    }

    #[test]
    fn the_temple_is_heard() {
        let mut war = War::new(Map::Jungle, 2);
        let (x, y) = war.world.land.spot(crate::warmap::Spot::Idol).unwrap();
        let mut ear = Ear::default();
        let mut heard = ear.listen(&war, 0);
        let me = war.active;
        (war.fighters[me].x, war.fighters[me].y) = (x as f32, y as f32);
        for _ in 0..700 {
            war.step(Input::default());
            heard.extend(ear.listen(&war, 0));
        }
        let count = |c: Cue| heard.iter().filter(|h| **h == c).count();
        assert_eq!((count(Cue::Idol), count(Cue::Temple)), (1, 1));
        assert!((1..=4).contains(&count(Cue::Thud)) && count(Cue::Roll) > 12, "{} {}", count(Cue::Thud), count(Cue::Roll));
    }

    #[test]
    fn a_quiet_turn_only_ticks_at_the_end() {
        let mut war = War::new(Map::Moon, 3);
        war.props.clear();
        for _ in 0..60 {
            war.step(Input::default());
        }
        let mut ear = Ear::default();
        ear.listen(&war, 0);
        let mut heard = Vec::new();
        while war.turn == 1 && matches!(war.phase, Phase::Turn { .. }) {
            war.step(Input::default());
            heard.extend(ear.listen(&war, 0));
        }
        assert_eq!(heard.iter().filter(|c| **c == Cue::Tick).count(), 5, "{heard:?}");
        assert!(heard.len() <= 7, "{heard:?}");
    }

    /// Grava todos em arquivos, para ouvir: CLAWD_WAR_DIR=pasta cargo test save_sounds -- --ignored
    #[test]
    #[ignore = "grava os sons para ouvir"]
    fn save_sounds() {
        let Ok(dir) = std::env::var("CLAWD_WAR_DIR") else { return };
        let mut tape: Vec<i16> = Vec::new();
        for cue in all() {
            tape.extend(render(cue, 1));
            tape.extend(vec![0i16; samples(250.0)]);
        }
        std::fs::write(format!("{dir}/sons.wav"), crate::sound::riff(&tape)).unwrap();
    }
}
