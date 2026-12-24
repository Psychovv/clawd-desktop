//! A terra do mapa e o corpo de cada Clawd nela: andar, cair, bater no chão e se afogar.

use super::{moves, Gulp, Fx, Mark, Twist, War, DT, GRAVITY, HALF, SAFE_FALL, STEP_UP, TALL};
use crate::geom::{clamp, round};
use crate::warmap::Land;

/// A terra, a água e a gravidade.
#[derive(Clone)]
pub struct World {
    pub land: Land,
    /// Linha da água.
    pub sea: f32,
    pub(super) gravity: f32,
    /// Quanto o vento empurra neste mapa.
    pub(super) gust: f32,
    /// O corpo do chefe, se tem um: tiro que encosta explode.
    pub(super) bulk: Vec<super::boss::Part>,
}

impl World {
    /// Tem terra dentro do corpo com os pés em (x, y)?
    pub(super) fn blocked(&self, x: f32, y: f32) -> bool {
        let (x, y) = (round(x), round(y));
        (y - TALL..y).any(|cy| (x - HALF..=x + HALF).any(|cx| self.land.at(cx, cy)))
    }

    /// Tem chão logo embaixo dos pés?
    pub(super) fn support(&self, x: f32, y: f32) -> bool {
        let (xi, yi) = (round(x), round(y));
        (xi - HALF..=xi + HALF).any(|cx| self.land.at(cx, yi))
    }

    /// Quanto da gravidade normal.
    pub fn lift(&self) -> f32 {
        self.gravity / GRAVITY
    }

    /// Aqui venta?
    pub fn windy(&self) -> bool {
        self.gust > 0.0
    }

    pub(super) fn outside(&self, x: f32, y: f32) -> bool {
        y >= self.sea || x < -40.0 || x > self.land.w as f32 + 40.0
    }
}

#[derive(Clone, Debug, Default)]
pub struct Fighter {
    pub team: usize,
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub grounded: bool,
    /// 1 = olhando para a direita, -1 = para a esquerda.
    pub dir: f32,
    pub hp: i32,
    pub alive: bool,
    /// Ângulo da mira em graus (para cima é positivo).
    pub aim: f32,
    pub walking: bool,
    /// Levou pancada até quando (ms do jogo).
    pub hurt_until: u64,
    /// Dando um mortal desde quando, e quando tocou o chão (para o desenho).
    pub flip_at: Option<u64>,
    pub landed_at: u64,
    /// O último tiro dele, para acertar o próximo.
    pub mark: Option<Mark>,
    /// Pegou o dano em dobro e ainda não usou.
    pub double: bool,
    /// Quanto o escudo ainda aguenta.
    pub shield: i32,
    /// Por mais quantas vezes do time o veneno tira vida.
    pub poison: u8,
    /// A cobra engoliu ou cuspiu este.
    pub gulp: Option<Gulp>,
}

impl Fighter {
    /// Meio do corpo.
    pub fn center(&self) -> (f32, f32) {
        (self.x, self.y - TALL as f32 / 2.0)
    }

    pub fn aim_dir(&self) -> (f32, f32) {
        let a = self.aim.to_radians();
        (a.cos() * self.dir, -a.sin())
    }

    /// De onde sai o tiro.
    pub fn muzzle(&self) -> (f32, f32) {
        let (cx, cy) = self.center();
        let (dx, dy) = self.aim_dir();
        (cx + dx * 7.0, cy + dy * 7.0)
    }
}

impl War {
    fn drown(&mut self, i: usize) {
        if self.fighters[i].grounded {
            // foi a maré: não é obra de quem está jogando
            self.tally.spare(i);
        }
        self.tally.wet.push(i);
        let sea = self.world.sea;
        let f = &mut self.fighters[i];
        f.alive = false;
        f.hp = 0;
        f.walking = false;
        let x = clamp(f.x, 0.0, self.world.land.w as f32);
        self.effect(Fx::Splash, x, sea);
    }

    pub(super) fn move_fighter(&mut self, i: usize) {
        if !self.fighters[i].alive {
            return;
        }
        let f = &mut self.fighters[i];
        if f.carried(self.world.gravity) {
            return;
        }
        if f.grounded {
            if self.world.support(f.x, f.y) {
                if f.y >= self.world.sea + 2.0 {
                    self.drown(i);
                }
                return;
            }
            f.grounded = false;
            f.vx = 0.0;
            f.vy = 0.0;
        }
        f.vy = (f.vy + self.world.gravity * DT).min(520.0);
        if self.rules.twist() == Twist::Gale {
            f.vx = clamp(f.vx + self.wind * self.world.gust * 80.0 * DT, -260.0, 260.0);
        }
        if self.glide && i == self.active {
            f.float(self.wind * self.world.gust);
        }
        let steps = ((f.vx.abs().max(f.vy.abs()) * DT).ceil() as i32).max(1);
        let (sx, sy) = (f.vx * DT / steps as f32, f.vy * DT / steps as f32);
        let mut crash = 0.0;
        // pendurado não gruda em nada: quica
        let roped = i == self.active && self.rope.is_some();
        for _ in 0..steps {
            let f = &mut self.fighters[i];
            if f.vx != 0.0 {
                if self.world.blocked(f.x + sx, f.y) && !self.world.blocked(f.x, f.y) {
                    if roped {
                        self.kick_off(sx);
                        break;
                    }
                    // quem está pulando guarda o embalo: passou da quina, sobe
                    if i != self.active || f.vy > moves::CLING {
                        f.vx = 0.0;
                    }
                } else {
                    f.x += sx;
                }
            }
            let y = f.y + sy;
            if f.vy < 0.0 {
                if self.world.blocked(f.x, y) && !self.world.blocked(f.x, f.y) {
                    f.vy = if roped { super::rope::rebound(f.vy) } else { 0.0 };
                    break;
                }
                f.y = y;
                continue;
            }
            if self.world.blocked(f.x, y) || self.world.support(f.x, y) {
                f.y = y.round();
                // ficou um pouco dentro da terra: sobe até a superfície
                for _ in 0..TALL {
                    if !self.world.blocked(f.x, f.y) {
                        break;
                    }
                    f.y -= 1.0;
                }
                crash = f.vy;
                let ice = self.map.ice();
                if f.vx.abs() > if ice { 34.0 } else { 70.0 } {
                    // vem rolando: quica (no gelo, escorrega longe)
                    f.vx *= if ice || roped { 0.8 } else { 0.45 };
                    f.vy *= -0.25;
                } else {
                    f.vx = 0.0;
                    f.vy = 0.0;
                    f.grounded = true;
                    f.landed_at = self.now;
                }
                f.flip_at = None;
                break;
            }
            f.y = y;
        }
        let (x, y) = (self.fighters[i].x, self.fighters[i].y);
        if crash > 100.0 {
            self.effect(Fx::Dust, x, y);
        }
        if crash > SAFE_FALL && !(i == self.active && self.gait.soft) {
            self.hurt(i, ((crash - SAFE_FALL) / 6.0).ceil() as i32);
        }
        if self.world.outside(x, y - 5.0) {
            self.drown(i);
        }
    }
}

/// Anda `dx` pelo chão, subindo e descendo degraus. `None`: parede.
pub(super) fn step_along(world: &World, x: f32, y: f32, dx: f32) -> Option<(f32, f32)> {
    let nx = x + dx;
    let ny = (0..=STEP_UP).map(|up| y - up as f32).find(|&ny| !world.blocked(nx, ny))?;
    // desce a ladeira junto com o chão (buraco maior: cai)
    let down = (0..=STEP_UP).map(|d| ny + d as f32).find(|&dy| world.support(nx, dy) && !world.blocked(nx, dy));
    Some((nx, down.unwrap_or(ny)))
}
