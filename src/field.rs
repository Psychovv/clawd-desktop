//! O campo da Guerra de Clawds: a ilha de terra, o mar, os topos das janelas, os times, a mira, as
//! explosões e o placar. Só desenho: a regra do jogo fica em `war`.

use crate::behavior::Action;
use crate::canvas::Canvas;
use crate::render::TextRaster;
use crate::sprite::{self, Kind, Painter, Skin};
use crate::war::{Crate, Fighter, Fx, Loot, Phase, War, Weapon, BANNER_MS, ENDLESS, FX_MS, HEAL, MAX_HP, TEAM, WEAPONS};

const PANEL: u32 = 0xe61b1730;
const PANEL_EDGE: u32 = 0xff3a3550;
const SLOT: u32 = 0xff2a2540;
const DARK: u32 = 0xff0e0b18;
const WHITE: u32 = 0xffffffff;
const HINT: u32 = 0xffc9c3e6;
const YELLOW: u32 = 0xfffacc15;
const RED: u32 = 0xffef4444;
const ORANGE: u32 = 0xfffb923c;
const OUTLINE: u32 = 0xff120b06;

const DIRT: [u32; 3] = [0xff8a5a3c, 0xff7d5036, 0xff976545];
const DEEP: u32 = 0xff5f3b29;
const GRASS: [u32; 2] = [0xff5fbf4a, 0xff4aa53a];
const LEDGE: [u32; 2] = [0xff8ec5ff, 0xff4b7fc4];
const SEA: u32 = 0xc82b6cb0;
const FOAM: u32 = 0xe6bfe3ff;

pub const KEYS_HINT: &str = "A/D andar · W/S mirar · Enter pular · segurar Espaço atira · 1 a 7 arma · P passa a vez · Esc sair";

/// Como é cada time.
#[derive(Clone)]
pub struct Side {
    pub name: String,
    pub color: u32,
    pub kind: Kind,
    pub skin: Skin,
}

pub struct Info<'a> {
    pub sides: &'a [Side; 2],
    /// Seu time.
    pub me: usize,
    /// Contra um colega, pela rede: sem o foco o jogo não para.
    pub online: bool,
    /// Aviso grande ("conectando…").
    pub notice: Option<&'a str>,
    /// O campo tem o foco do teclado (senão o jogo está em pausa).
    pub focused: bool,
    /// Recado do Clawd (lembrete, reunião) que chegou no meio do jogo.
    pub note: Option<&'a str>,
}

/// O terreno já pintado (ou só um pedaço dele): só o que explodiu é refeito.
pub struct Field {
    land: Canvas,
    scale: i32,
    /// Primeira coluna do campo que aparece.
    x0: i32,
}

/// Número "sorteado" fixo para cada pixel da terra.
fn speck(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca6b);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^ (h >> 13)
}

impl Field {
    pub fn new(war: &War, scale: i32) -> Field {
        Field::part(war, scale, (0, war.world.land.w))
    }

    /// Só as colunas de `x0` a `x0 + w`.
    pub fn part(war: &War, scale: i32, (x0, w): (i32, i32)) -> Field {
        let h = war.world.land.h;
        let mut f = Field { land: Canvas::new((w * scale) as usize, (h * scale) as usize), scale, x0 };
        f.paint(war, (x0, 0, x0 + w, h));
        f
    }

    /// Refaz os pedaços que mudaram.
    pub fn repaint(&mut self, war: &War) {
        for d in &war.dirty {
            self.paint(war, *d);
        }
    }

    fn paint(&mut self, war: &War, (x0, y0, x1, y1): (i32, i32, i32, i32)) {
        let land = &war.world.land;
        let s = self.scale;
        let (left, cols) = (self.x0, self.land.w as i32 / s);
        let (x0, y0, x1, y1) = (x0.max(left), y0.max(0), x1.min(left + cols), y1.min(land.h));
        for y in y0..y1 {
            for x in x0..x1 {
                let color = if !land.at(x, y) {
                    0
                } else if let Some(d) = (1..=3).find(|d| !land.at(x, y - d)) {
                    // grama, com a franja irregular
                    if d == 3 && !speck(x, 0).is_multiple_of(3) {
                        DIRT[0]
                    } else {
                        GRASS[usize::from(d > 1)]
                    }
                } else if !land.at(x - 1, y) || !land.at(x + 1, y) || !land.at(x, y + 1) {
                    DEEP
                } else {
                    match speck(x / 2, y / 2) % 23 {
                        0 => DEEP,
                        1..=3 => DIRT[2],
                        4..=8 => DIRT[1],
                        _ => DIRT[0],
                    }
                };
                for py in y * s..(y + 1) * s {
                    let row = (py as usize) * self.land.w;
                    self.land.px[row + ((x - left) * s) as usize..row + ((x - left + 1) * s) as usize].fill(color);
                }
            }
        }
    }

    /// Desenha o quadro inteiro em `c`, com o placar.
    pub fn draw(&mut self, c: &mut Canvas, war: &War, info: &Info, text: &mut impl TextRaster) {
        self.scene(c, war, info, text, true);
        hud(c, war, info, self.scale, text);
    }

    /// O campo, sem o placar. `names`: com os nomes (na telinha pequena não cabem).
    fn scene(&mut self, c: &mut Canvas, war: &War, info: &Info, text: &mut impl TextRaster, names: bool) {
        if (c.w, c.h) != (self.land.w, self.land.h) {
            c.resize(self.land.w, self.land.h);
        }
        c.px.copy_from_slice(&self.land.px);
        c.ox = self.x0 * self.scale;
        let s = self.scale;
        ledges(c, war, s);
        for k in &war.crates {
            crate_at(c, war, k, s);
        }
        for (i, f) in war.fighters.iter().enumerate().filter(|(_, f)| f.alive) {
            fighter(c, war, i, f, &info.sides[f.team], s);
        }
        for shell in &war.shells {
            shell_at(c, war, shell.weapon, (shell.x, shell.y), (shell.vx, shell.vy), shell.age, &info.sides[war.fighters[shell.owner].team], s);
        }
        effects(c, war, s, text);
        sea(c, war, s);
        for (i, f) in war.fighters.iter().enumerate().filter(|(_, f)| f.alive) {
            tag(c, war, i, f, info.sides[f.team].color, s, names, text);
        }
        if let Phase::Turn { .. } = war.phase {
            aim(c, war, s);
        }
        c.ox = 0;
    }
}

/// A telinha: o monitor do colega, ao vivo, no canto do lado dele. Cresce quando a ação está lá.
pub struct Far {
    small: Field,
    big: Field,
    canvas: Canvas,
    /// Do lado direito da sua tela.
    right: bool,
    grown: bool,
    /// Quando a ação foi vista lá pela última vez (ms do jogo).
    seen: u64,
}

impl Far {
    /// `half`: as colunas do monitor do colega; `scale`: a escala da sua tela.
    pub fn new(war: &War, scale: i32, half: (i32, i32)) -> Far {
        Far {
            small: Field::part(war, (scale / 4).max(1), half),
            big: Field::part(war, (scale / 2).max(1), half),
            canvas: Canvas::new(1, 1),
            right: half.0 > 0,
            grown: false,
            seen: 0,
        }
    }

    pub fn repaint(&mut self, war: &War) {
        self.small.repaint(war);
        self.big.repaint(war);
    }

    /// Tem alguma coisa acontecendo só lá?
    fn action(&self, war: &War, me: usize) -> bool {
        let (x0, x1) = (self.small.x0 as f32, (self.small.x0 + self.small.land.w as i32 / self.small.scale) as f32);
        let there = |x: f32| x >= x0 && x < x1;
        match war.phase {
            // a vez do colega cabe na pequena; a sua, com o seu Clawd jogado para lá, não
            Phase::Turn { .. } => war.acting().team == me && there(war.acting().x),
            Phase::Flying => !war.shells.is_empty() && war.shells.iter().all(|s| there(s.x)),
            Phase::Settle { .. } => war.effects.iter().any(|e| there(e.x)) && war.effects.iter().all(|e| there(e.x)),
            Phase::Over { .. } => false,
        }
    }

    /// Desenha a telinha por cima do quadro já pronto. `s`: a escala da sua tela.
    pub fn draw(&mut self, c: &mut Canvas, war: &War, info: &Info, s: i32, text: &mut impl TextRaster) {
        if self.action(war, info.me) {
            self.grown = true;
            self.seen = war.now;
        } else if war.now > self.seen + 900 {
            self.grown = false;
        }
        let grown = self.grown;
        let field = if grown { &mut self.big } else { &mut self.small };
        field.scene(&mut self.canvas, war, info, text, grown);
        let (w, h) = (self.canvas.w as i32, self.canvas.h as i32);
        let m = 2 * s;
        // embaixo do placar, a não ser que caiba do lado dele
        let beside = !grown && w + 2 * m < c.w as i32 / 2 - hud_half(c, s);
        let y = if beside { m } else { 36 * s };
        let x = if self.right { c.w as i32 - w - m } else { m };
        let b = (s / 2).max(1);
        c.fill(x - b, y - b, x + w + b, y + h + b, info.sides[1 - info.me].color);
        c.fill(x, y, x + w, y + h, 0xff24304a);
        c.draw_over(&self.canvas, x, y);
        let size = (4 * s).max(11);
        outlined(c, text, &format!("tela de {}", info.sides[1 - info.me].name), size, x + w / 2, y + h - size * 3 / 2, WHITE);
    }
}

fn hud_half(c: &Canvas, s: i32) -> i32 {
    (106 * s).min(c.w as i32 / 2 - 4)
}

fn px(v: f32, s: i32) -> i32 {
    (v * s as f32).round() as i32
}

/// Quadrado de `size` pixels do sprite com o meio em (x, y).
fn dot(c: &mut Canvas, x: f32, y: f32, size: f32, color: u32, s: i32) {
    let h = size / 2.0;
    c.fill(px(x - h, s), px(y - h, s), px(x + h, s), px(y + h, s), color);
}

/// Bola "de pixel": linhas do tamanho de um pixel do sprite.
fn ball(c: &mut Canvas, x: f32, y: f32, r: f32, color: u32, s: i32) {
    for dy in -(r as i32)..=r as i32 {
        let half = (r * r - (dy * dy) as f32).max(0.0).sqrt().round();
        let y = (y.round() as i32 + dy) * s;
        c.fill(px((x - half).round(), s), y, px((x + half + 1.0).round(), s), y + s, color);
    }
}

fn outlined(c: &mut Canvas, text: &mut impl TextRaster, t: &str, size: i32, cx: i32, y: i32, color: u32) {
    let mask = text.mask(t, size, c.w as i32);
    let x = (cx - mask.w as i32 / 2 - c.ox).clamp(2, (c.w as i32 - mask.w as i32 - 2).max(2)) + c.ox;
    let o = (size / 14).max(1);
    for (dx, dy) in [(-o, 0), (o, 0), (0, -o), (0, o), (-o, -o), (o, o), (-o, o), (o, -o)] {
        c.blit_mask(x + dx, y + dy, &mask, OUTLINE);
    }
    c.blit_mask(x, y, &mask, color);
}

fn ledges(c: &mut Canvas, war: &War, s: i32) {
    for l in &war.world.ledges {
        let (x0, x1, y) = (px(l.x0, s), px(l.x1, s), px(l.y, s));
        c.fill(x0, y, x1, y + s, LEDGE[0]);
        c.fill(x0, y + s, x1, y + 2 * s, LEDGE[1]);
    }
}

fn sea(c: &mut Canvas, war: &War, s: i32) {
    let t = war.now as f32 / 1000.0;
    let bottom = c.h as i32;
    // ondas em blocos de 4 pixels do sprite
    for i in c.ox / s / 4..=(c.ox + bottom.max(c.w as i32)) / s / 4 {
        let x = i as f32 * 4.0;
        let y = war.world.sea + ((x / 17.0 + t * 1.6).sin() * 1.3 + (x / 7.0 - t).sin() * 0.7).round();
        let (x0, x1, y0) = (px(x, s), px(x + 4.0, s), px(y, s));
        c.fill(x0, y0, x1, y0 + s, FOAM);
        c.fill(x0, y0 + s, x1, bottom, SEA);
    }
}

fn pose(war: &War, i: usize, f: &Fighter) -> (Action, u64) {
    if let Phase::Over { winner, at } = war.phase {
        if winner == Some(f.team) {
            return (Action::Celebrate, war.now - at + i as u64 * 130);
        }
    }
    if f.hp <= 0 {
        (Action::Dizzy, war.now)
    } else if war.now < f.hurt_until {
        (Action::Hurt, 700u64.saturating_sub(f.hurt_until - war.now))
    } else if !f.grounded {
        (Action::Fall, war.now)
    } else if f.walking {
        (Action::Walk, war.now)
    } else {
        (Action::Idle, war.now + i as u64 * 777)
    }
}

fn fighter(c: &mut Canvas, war: &War, i: usize, f: &Fighter, side: &Side, s: i32) {
    let (action, t) = pose(war, i, f);
    let sc = s as f32;
    let (ox, oy) = (((f.x - sprite::W / 2.0) * sc).round(), ((f.y - sprite::H) * sc).round());
    let mut p = Painter::new(c, ox, oy, sc, f.dir < 0.0);
    p.body = side.color;
    p.kind = side.kind;
    p.skin = side.skin;
    sprite::draw(&mut p, action, t, (0.0, 0.0));
}

/// A caixa (branca com cruz: vida; de madeira: arma) e o paraquedas enquanto desce.
fn crate_at(c: &mut Canvas, war: &War, k: &Crate, s: i32) {
    let sway = if k.grounded { 0.0 } else { (war.now as f32 / 350.0).sin().round() };
    let mut r = |x: f32, y: f32, w: f32, h: f32, color: u32| {
        let (x, y) = (k.x.round() + x + sway, k.y.round() + y);
        c.fill(px(x, s), px(y, s), px(x + w, s), px(y + h, s), color);
    };
    if !k.grounded {
        r(-5.0, -24.0, 10.0, 2.0, RED);
        r(-8.0, -22.0, 16.0, 2.0, RED);
        r(-9.0, -20.0, 18.0, 2.0, RED);
        r(-3.0, -24.0, 6.0, 6.0, WHITE);
        for i in 0..4 {
            let i = i as f32;
            r(-9.0 + i, -18.0 + i * 2.5, 1.0, 2.5, HINT);
            r(8.0 - i, -18.0 + i * 2.5, 1.0, 2.5, HINT);
        }
    }
    r(-5.0, -9.0, 10.0, 9.0, OUTLINE);
    match k.loot {
        Loot::Health => {
            r(-4.0, -8.0, 8.0, 7.0, WHITE);
            r(-1.0, -7.0, 2.0, 5.0, RED);
            r(-3.0, -5.5, 6.0, 2.0, RED);
        }
        Loot::Weapon(_) => {
            r(-4.0, -8.0, 8.0, 7.0, 0xffc68a4e);
            r(-4.0, -6.0, 8.0, 1.0, 0xff8a5a3c);
            r(-4.0, -3.0, 8.0, 1.0, 0xff8a5a3c);
            r(-1.0, -6.0, 2.0, 3.0, YELLOW);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn shell_at(c: &mut Canvas, war: &War, weapon: Weapon, (x, y): (f32, f32), (vx, vy): (f32, f32), age: u64, side: &Side, s: i32) {
    match weapon {
        Weapon::Bazooka => {
            let v = vx.hypot(vy).max(1.0);
            let (dx, dy) = (vx / v, vy / v);
            for i in 1..6 {
                let k = i as f32;
                dot(c, x - dx * k * 2.6, y - dy * k * 2.6, 2.4 - k * 0.25, 0x00d8d8e0 | (0xb0 - i * 0x1c) << 24, s);
            }
            dot(c, x - dx * 1.5, y - dy * 1.5, 3.0, 0xff4b5563, s);
            dot(c, x, y, 3.0, RED, s);
        }
        Weapon::Grenade => {
            ball(c, x, y - 1.0, 2.0, 0xff2f6b35, s);
            dot(c, x, y - 4.0, 1.6, 0xffcbd5e1, s);
            if (age / 120).is_multiple_of(2) {
                dot(c, x + 1.0, y - 5.5, 1.4, YELLOW, s);
            }
        }
        Weapon::Cat => {
            let sc = s as f32 * 0.6;
            let ox = (x * s as f32 - sprite::W / 2.0 * sc).round();
            let oy = (y * s as f32 - sprite::H * sc).round();
            let mut p = Painter::new(c, ox, oy, sc, vx < 0.0);
            p.body = if (age / 150).is_multiple_of(2) && age > 3500 { RED } else { side.color };
            p.kind = Kind::Cat;
            sprite::draw(&mut p, Action::Run, war.now, (0.0, 0.0));
            // pavio aceso
            dot(c, x, y - 11.0, 1.0, 0xff3b2a1a, s);
            dot(c, x + 1.0, y - 12.5, if (age / 90).is_multiple_of(2) { 2.4 } else { 1.4 }, YELLOW, s);
        }
        Weapon::Bird => {
            // passarinho amarelo, batendo asa (mergulhando, de bico para baixo)
            let d = if vx < 0.0 { -1.0 } else { 1.0 };
            ball(c, x, y, 2.0, YELLOW, s);
            if war.shells.iter().any(|k| k.dive) {
                dot(c, x, y + 3.0, 2.0, ORANGE, s);
                dot(c, x - 2.0, y - 3.0, 2.0, 0xffca8a04, s);
                dot(c, x + 2.0, y - 3.0, 2.0, 0xffca8a04, s);
            } else {
                dot(c, x + d * 3.0, y, 2.0, ORANGE, s);
                dot(c, x + d, y - 1.0, 1.0, DARK, s);
                dot(c, x - d, if (age / 90).is_multiple_of(2) { y - 3.0 } else { y + 2.0 }, 3.0, 0xffca8a04, s);
            }
        }
        Weapon::Triple => {
            for (dx, dy) in [(-2.0, 1.0), (2.0, 1.0), (0.0, -2.0)] {
                ball(c, x + dx, y + dy, 1.5, 0xff7c3aed, s);
            }
            dot(c, x, y, 1.4, WHITE, s);
        }
        Weapon::Shard => {
            ball(c, x, y, 1.0, 0xffa78bfa, s);
        }
        Weapon::Dynamite => {
            dot(c, x, y - 2.0, 4.0, RED, s);
            dot(c, x, y - 5.0, 4.0, RED, s);
            dot(c, x, y - 3.5, 1.4, WHITE, s);
            dot(c, x, y - 8.0, 1.2, HINT, s);
            dot(c, x + 1.0, y - 9.5, if (age / 90).is_multiple_of(2) { 2.6 } else { 1.4 }, YELLOW, s);
        }
        Weapon::Shove => {}
    }
}

fn effects(c: &mut Canvas, war: &War, s: i32, text: &mut impl TextRaster) {
    let shown = (c.ox / s - 20)..((c.ox + c.w as i32) / s + 20);
    for e in war.effects.iter().filter(|e| shown.contains(&(e.x as i32))) {
        let age = (war.now - e.at) as f32;
        let k = age / FX_MS as f32;
        match e.fx {
            Fx::Boom { r } => {
                if age < 380.0 {
                    let grow = (age / 120.0).min(1.0);
                    let fade = 1.0 - ((age - 120.0) / 260.0).clamp(0.0, 1.0);
                    let a = ((fade * 255.0) as u32) << 24;
                    ball(c, e.x, e.y, r * grow, a | (ORANGE & 0xffffff), s);
                    ball(c, e.x, e.y, r * 0.7 * grow, a | (YELLOW & 0xffffff), s);
                    ball(c, e.x, e.y, r * 0.38 * grow, a | 0xffffff, s);
                }
                // terra voando
                for i in 0..14 {
                    let n = speck(i, e.at as i32);
                    let ang = (n % 628) as f32 / 100.0;
                    let v = 25.0 + (n / 700 % 60) as f32;
                    let t = age / 1000.0;
                    let (x, y) = (e.x + ang.cos() * v * t * 1.6, e.y + ang.sin() * v * t - 45.0 * t + 130.0 * t * t);
                    let a = ((1.0 - k) * 255.0) as u32;
                    dot(c, x, y, 1.0 + (n % 3) as f32, a << 24 | (DIRT[i as usize % 3] & 0xffffff), s);
                }
            }
            Fx::Splash => {
                for i in 0..12 {
                    let n = speck(i, e.at as i32);
                    let t = age / 1000.0;
                    let vx = (n % 60) as f32 - 30.0;
                    let vy = 55.0 + (n / 64 % 55) as f32;
                    let (x, y) = (e.x + vx * t, e.y - vy * t + 150.0 * t * t);
                    if y < e.y + 1.0 {
                        dot(c, x, y, 2.0, FOAM, s);
                    }
                }
            }
            Fx::Damage(n) => {
                let y = e.y - 14.0 * k;
                outlined(c, text, &format!("-{n}"), 6 * s, px(e.x, s), px(y - 6.0, s), RED);
            }
            Fx::Got(loot) => {
                let y = e.y - 14.0 * k;
                let line = match loot {
                    Loot::Health => format!("+{HEAL} vida"),
                    Loot::Weapon(w) => format!("+1 {}", w.name()),
                };
                outlined(c, text, &line, 5 * s, px(e.x, s), px(y - 8.0, s), YELLOW);
            }
            Fx::Puff => {
                if age < 300.0 {
                    let t = age / 300.0;
                    let a = ((1.0 - t) * 255.0) as u32;
                    for d in [-3.0, 0.0, 3.0] {
                        dot(c, e.x + d * t, e.y + d * (1.0 + t), 3.0 - 2.0 * t, a << 24 | 0xffffff, s);
                    }
                }
            }
        }
    }
}

/// Nome e barrinha de vida em cima da cabeça, e a seta em quem joga.
#[allow(clippy::too_many_arguments)]
fn tag(c: &mut Canvas, war: &War, i: usize, f: &Fighter, color: u32, s: i32, names: bool, text: &mut impl TextRaster) {
    let (cx, top) = (px(f.x, s), px(f.y - 15.0, s));
    // fora deste pedaço do campo (o texto não pode grudar na borda)
    if cx < c.ox - 8 * s || cx > c.ox + c.w as i32 + 8 * s {
        return;
    }
    let half = 7 * s;
    c.fill(cx - half - 1, top - 1, cx + half + 1, top + 2 * s + 1, DARK);
    let w = 2 * half * f.hp / MAX_HP;
    c.fill(cx - half, top, cx - half + w, top + 2 * s, color);
    let size = (4 * s).max(11);
    if names {
        outlined(c, text, f.name, size, cx, top - size - size / 3 - 1, WHITE);
    }
    let mine = i == war.active && matches!(war.phase, Phase::Turn { .. });
    if mine && (war.now < war.turn_at + 4000) {
        let bob = ((war.now as f32 / 180.0).sin() * 2.0).round() as i32;
        let y = top - size - size / 3 - 9 * s + bob * s;
        for k in 0..4 {
            c.fill(cx - (4 - k) * s, y + k * s, cx + (4 - k) * s, y + (k + 1) * s, YELLOW);
        }
    }
}

fn aim(c: &mut Canvas, war: &War, s: i32) {
    let f = war.acting();
    if matches!(war.weapon, Weapon::Cat | Weapon::Dynamite) {
        return;
    }
    let (cx, cy) = f.center();
    let (dx, dy) = f.aim_dir();
    let far = if war.weapon == Weapon::Shove { 15.0 } else { 34.0 };
    let mut d = 12.0;
    while d < far {
        dot(c, cx + dx * d, cy + dy * d, 1.8, OUTLINE, s);
        dot(c, cx + dx * d, cy + dy * d, 1.0, WHITE, s);
        d += 5.0;
    }
    // a cruz da mira
    let (x, y) = (cx + dx * far, cy + dy * far);
    for (w, h, color) in [(8.0, 3.0, OUTLINE), (3.0, 8.0, OUTLINE), (6.0, 1.0, RED), (1.0, 6.0, RED)] {
        c.fill(px(x - w / 2.0, s), px(y - h / 2.0, s), px(x + w / 2.0, s), px(y + h / 2.0, s), color);
    }
    if let Some(power) = war.charge {
        // a força cresce da boca da arma até a mira
        let n = (power * 14.0).ceil() as i32;
        for i in 0..n {
            let k = i as f32 / 14.0;
            let color = if k < 0.4 { YELLOW } else if k < 0.75 { ORANGE } else { RED };
            let d = 8.0 + k * (far - 10.0);
            dot(c, cx + dx * d, cy + dy * d, 2.0 + 3.0 * k, color, s);
        }
    }
}

/// Desenho da arma no quadradinho dela, com o meio em (cx, cy).
fn icon(c: &mut Canvas, weapon: Weapon, cx: i32, cy: i32, u: i32) {
    let mut r = |x: i32, y: i32, w: i32, h: i32, color: u32| c.fill(cx + x * u, cy + y * u, cx + (x + w) * u, cy + (y + h) * u, color);
    match weapon {
        Weapon::Bazooka => {
            r(-5, -1, 8, 3, 0xff9ca3af);
            r(3, -2, 2, 5, 0xffd1d5db);
            r(-2, 2, 2, 3, 0xff6b7280);
            r(-6, -1, 1, 3, ORANGE);
        }
        Weapon::Grenade => {
            r(-3, -2, 6, 6, 0xff3f8f49);
            r(-2, -3, 4, 8, 0xff3f8f49);
            r(-1, -5, 2, 2, 0xffcbd5e1);
            r(1, -5, 3, 1, 0xffcbd5e1);
        }
        Weapon::Shove => {
            r(-5, -1, 6, 3, 0xffd97757);
            r(1, -3, 4, 7, 0xffd97757);
            r(5, -1, 1, 1, WHITE);
            r(5, 2, 1, 1, WHITE);
        }
        Weapon::Cat => {
            r(-4, -2, 8, 6, ORANGE);
            r(-4, -4, 2, 2, ORANGE);
            r(2, -4, 2, 2, ORANGE);
            r(-2, 0, 1, 2, DARK);
            r(1, 0, 1, 2, DARK);
            r(0, -5, 1, 2, YELLOW);
        }
        Weapon::Bird => {
            r(-3, -3, 6, 6, YELLOW);
            r(3, -1, 2, 2, ORANGE);
            r(1, -2, 1, 1, DARK);
            r(-4, 0, 4, 2, 0xffca8a04);
        }
        Weapon::Triple | Weapon::Shard => {
            r(-4, 0, 4, 4, 0xff8b5cf6);
            r(1, 0, 4, 4, 0xff8b5cf6);
            r(-2, -4, 4, 4, 0xffa78bfa);
        }
        Weapon::Dynamite => {
            r(-3, -2, 2, 6, RED);
            r(-1, -2, 2, 6, 0xffb91c1c);
            r(1, -2, 2, 6, RED);
            r(-3, 0, 6, 1, WHITE);
            r(0, -4, 1, 2, HINT);
            r(1, -5, 2, 1, YELLOW);
        }
    }
}

fn hud(c: &mut Canvas, war: &War, info: &Info, s: i32, text: &mut impl TextRaster) {
    let cx = c.w as i32 / 2;
    let small = (4 * s).max(11);
    let half = hud_half(c, s);
    let (top, h) = (2 * s, 26 * s);
    c.rounded(cx - half, top, cx + half, top + h, 2 * s, PANEL, PANEL_EDGE);

    // os times: nome e a soma das vidas
    let bar = half - 22 * s;
    for (team, side) in info.sides.iter().enumerate() {
        let left = team == 0;
        let (x0, x1) = if left { (cx - half + 4 * s, cx - half + 4 * s + bar) } else { (cx + half - 4 * s - bar, cx + half - 4 * s) };
        let name = text.mask(&side.name, small, bar);
        c.blit_mask(if left { x0 } else { x1 - name.w as i32 }, top + s, &name, WHITE);
        let y = top + 2 * s + small + small / 3;
        c.fill(x0, y, x1, y + 3 * s, DARK);
        let w = bar * war.team_hp(team) / (MAX_HP * TEAM as i32);
        let (a, b) = if left { (x1 - w, x1) } else { (x0, x0 + w) };
        c.fill(a, y, b, y + 3 * s, side.color);
    }

    // o relógio
    let secs = match war.phase {
        Phase::Turn { until } => until.saturating_sub(war.now).div_ceil(1000),
        _ => 0,
    };
    let (clock, color) = match war.phase {
        Phase::Turn { .. } => (secs.to_string(), if secs <= 5 { RED } else { YELLOW }),
        _ => ("·".to_string(), HINT),
    };
    let m = text.mask(&clock, 9 * s, 40 * s);
    c.blit_mask(cx - m.w as i32 / 2, top + s / 2, &m, color);

    // armas, à esquerda, e o vento, à direita
    let team = war.acting().team;
    let y = top + h - 12 * s;
    let slot = 11 * s;
    for (i, w) in WEAPONS.iter().enumerate() {
        let x = cx - half + 4 * s + i as i32 * (slot + s);
        let gone = !war.has(team, *w);
        if *w == war.weapon && !gone {
            c.fill(x - 1, y - 1, x + slot + 1, y + slot + 1, YELLOW);
        }
        c.fill(x, y, x + slot, y + slot, SLOT);
        icon(c, *w, x + slot / 2, y + slot / 2 + s / 2, (s * 4 / 5).max(1));
        if gone {
            c.fill(x, y, x + slot, y + slot, 0xb00e0b18);
        }
        let n = text.mask(&(i + 1).to_string(), (3 * s).max(9), slot);
        c.blit_mask(x + 1, y - s / 2, &n, HINT);
        let left = war.ammo[team][i];
        if left != ENDLESS && left > 0 {
            let n = text.mask(&format!("x{left}"), (3 * s).max(9), slot);
            c.blit_mask(x + slot - n.w as i32 - 1, y + slot - n.h as i32 + s / 2, &n, YELLOW);
        }
    }
    let name = text.mask(war.weapon.name(), small, half);
    c.blit_mask(cx - half + 4 * s + WEAPONS.len() as i32 * (slot + s) + s, y + (slot - name.h as i32) / 2, &name, HINT);

    let label = text.mask("Vento", small, half);
    let (wx, wy, reach) = (cx + half - 26 * s, y + slot / 2, 20 * s);
    c.blit_mask(wx - reach - 2 * s - label.w as i32, wy - label.h as i32 / 2, &label, HINT);
    c.fill(wx - reach, wy - 2 * s, wx + reach, wy + 2 * s, DARK);
    let gust = (war.wind * reach as f32) as i32;
    c.fill(wx.min(wx + gust), wy - 2 * s, wx.max(wx + gust), wy + 2 * s, if war.wind.abs() > 0.66 { ORANGE } else { LEDGE[0] });
    c.fill(wx - s / 2, wy - 3 * s, wx + s.div_euclid(2).max(1), wy + 3 * s, WHITE);

    let mut y = top + h + s;
    outlined(c, text, KEYS_HINT, small, cx, y, HINT);
    y += small * 3 / 2 + s;
    if let Some(note) = info.note {
        outlined(c, text, note, small * 5 / 4, cx, y, YELLOW);
        y += small * 2 + s;
    }

    let big = 11 * s;
    if let Phase::Over { winner, .. } = war.phase {
        let (line, color) = match winner {
            Some(w) => (format!("{} venceu!", info.sides[w].name), info.sides[w].color),
            None => ("Ninguém sobrou! Empate!".to_string(), WHITE),
        };
        outlined(c, text, &line, big, cx, y + 4 * s, color);
    } else if let Some(line) = info.notice {
        outlined(c, text, line, big, cx, y + 4 * s, YELLOW);
    } else if !info.focused && info.online {
        outlined(c, text, "Clique na terra para jogar!", big, cx, y + 4 * s, YELLOW);
    } else if !info.focused {
        outlined(c, text, "Pausado", big, cx, y + 4 * s, YELLOW);
        outlined(c, text, "clique na terra para continuar", small * 5 / 4, cx, y + 6 * s + big * 4 / 3, WHITE);
    } else if matches!(war.phase, Phase::Turn { .. }) && war.now < war.turn_at + BANNER_MS {
        let f = war.acting();
        let line = if f.team == info.me { format!("Sua vez, {}!", f.name) } else { format!("Vez de {}!", f.name) };
        outlined(c, text, &line, big, cx, y + 4 * s, info.sides[f.team].color);
        if war.tide() {
            outlined(c, text, "A maré está subindo!", small * 5 / 4, cx, y + 6 * s + big * 4 / 3, LEDGE[0]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::Mask;
    use crate::war::{Bot, Ledge, Level};

    struct Blocks;
    impl TextRaster for Blocks {
        fn mask(&mut self, t: &str, px: i32, max_w: i32) -> Mask {
            let w = (t.chars().count() as i32 * px / 2).clamp(1, max_w.max(1)) as usize;
            Mask { w, h: px as usize, alpha: vec![255; w * px as usize] }
        }
    }

    fn sides() -> [Side; 2] {
        let side = |name: &str, color, kind| Side { name: name.into(), color, kind, skin: Skin::None };
        [side("Você", sprite::ORANGE, Kind::Clawd), side("Computador", sprite::PALETTE[0], Kind::Cat)]
    }

    /// Um jogo inteiro desenhado, do começo ao resultado, em tamanhos bem diferentes.
    #[test]
    fn draws_a_whole_war_without_touching_the_edges() {
        for (w, h, s) in [(200, 120, 2), (420, 230, 1)] {
            let mut war = War::new(w, h, vec![Ledge { x0: 40.0, x1: 120.0, y: 60.0 }], 5);
            let mut field = Field::new(&war, s);
            let mut bot = Bot::new(Level::Normal, 5);
            let mut c = Canvas::new(1, 1);
            let sides = sides();
            for i in 0..60_000 {
                let input = bot.input(&war);
                war.step(input);
                if i % 240 == 0 {
                    let info = Info { sides: &sides, me: 0, online: i % 2 > 0, notice: None, focused: i % 3 > 0, note: (i % 7 == 0).then_some("reunião em 5 min") };
                    field.repaint(&war);
                    war.dirty.clear();
                    field.draw(&mut c, &war, &info, &mut Blocks);
                }
                if war.finished().is_some() {
                    break;
                }
            }
            assert!(war.finished().is_some());
            assert_eq!((c.w, c.h), ((w * s) as usize, (h * s) as usize));
        }
    }

    /// Os dois pedaços do campo de dois monitores, lado a lado, dão o campo inteiro.
    #[test]
    fn two_monitors_together_show_the_whole_field() {
        let setup = crate::war::Setup { halves: [170, 160], h: 130, host_left: false, seed: 3 };
        let mut war = War::online(&setup);
        let mut bot = Bot::new(Level::Normal, 3);
        for _ in 0..600 {
            let input = bot.input(&war);
            war.step(input);
        }
        let sides = sides();
        let info = Info { sides: &sides, me: 0, online: true, notice: None, focused: true, note: None };
        let (mut all, mut a, mut b) = (Canvas::new(1, 1), Canvas::new(1, 1), Canvas::new(1, 1));
        Field::new(&war, 2).scene(&mut all, &war, &info, &mut Blocks, false);
        Field::part(&war, 2, setup.half(1)).scene(&mut a, &war, &info, &mut Blocks, false);
        Field::part(&war, 2, setup.half(0)).scene(&mut b, &war, &info, &mut Blocks, false);
        assert_eq!((a.w, b.w), (320, 340));
        let mut same = 0;
        for y in 0..all.h {
            let row = &all.px[y * all.w..(y + 1) * all.w];
            same += usize::from(row[..a.w] == a.px[y * a.w..(y + 1) * a.w] && row[a.w..] == b.px[y * b.w..(y + 1) * b.w]);
        }
        assert_eq!(same, all.h);
        // e a telinha desenha dos dois lados, pequena e grande
        for team in 0..2 {
            let mut far = Far::new(&war, 4, setup.half(team));
            for active in [0, 3] {
                war.active = active;
                let mut c = Canvas::new(680, 520);
                far.draw(&mut c, &war, &info, 4, &mut Blocks);
                assert!(c.px.iter().any(|p| *p != 0));
            }
        }
    }

    #[test]
    fn repainting_only_the_hole_matches_repainting_everything() {
        let mut war = War::new(300, 180, Vec::new(), 9);
        let mut field = Field::new(&war, 2);
        let mut bot = Bot::new(Level::Hard, 9);
        let sides = sides();
        let mut c = Canvas::new(1, 1);
        while war.turn < 8 && !matches!(war.phase, Phase::Over { .. }) {
            let input = bot.input(&war);
            war.step(input);
            field.repaint(&war);
            war.dirty.clear();
            field.draw(&mut c, &war, &Info { sides: &sides, me: 0, online: false, notice: None, focused: true, note: None }, &mut Blocks);
        }
        assert!(field.land.px == Field::new(&war, 2).land.px);
    }
}
