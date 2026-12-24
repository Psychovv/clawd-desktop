//! Os cenários do duelo, atrás dos lutadores: o ringue de sempre (só as cordas, com a sua tela
//! aparecendo), o telhado à noite, a praia e o vulcão. São só para ver: a luta é a mesma em todos.
//!
//! Nada aqui é mais claro ou mais colorido que os lutadores e as barras, e tudo deixa a tela de trás
//! aparecer um pouco. Medidas em pixels do sprite, a partir do canto de cima da arena.

use crate::canvas::Canvas;
use crate::rng::Rng;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scene {
    /// Só as cordas.
    #[default]
    Ring,
    Roof,
    Beach,
    Volcano,
}

/// Na ordem do painel e do código que vai pela rede (novos, só no fim).
pub const SCENES: [Scene; 4] = [Scene::Ring, Scene::Roof, Scene::Beach, Scene::Volcano];

/// De quanto em quanto tempo o fundo muda (devagar, para não distrair nem gastar).
const STEP_MS: u64 = 160;

impl Scene {
    pub fn code(self) -> u8 {
        SCENES.iter().position(|&s| s == self).unwrap_or(0) as u8
    }

    /// Código que esta versão não conhece vira o ringue de sempre.
    pub fn from_code(n: u64) -> Scene {
        SCENES.get(n as usize).copied().unwrap_or_default()
    }

    pub fn name(self) -> &'static str {
        match self {
            Scene::Ring => "Ringue",
            Scene::Roof => "Telhado",
            Scene::Beach => "Praia",
            Scene::Volcano => "Vulcão",
        }
    }

    /// O que está escolhido no painel: 0 sorteia, o resto é um cenário.
    pub fn picked(choice: u8, seed: u64) -> Scene {
        match choice {
            0 => SCENES[(Rng::new(seed).next() * SCENES.len() as f32) as usize % SCENES.len()],
            n => Scene::from_code(n as u64 - 1),
        }
    }

    /// Em que passo da animação o fundo está (`None`: não tem fundo).
    pub fn phase(self, clock: u64) -> Option<u64> {
        (self != Scene::Ring).then_some(clock / STEP_MS)
    }
}

/// Onde desenhar: o retângulo em pixels da tela, e quantos deles vale um pixel do sprite.
#[derive(Clone, Copy)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub s: f32,
}

struct Brush<'a> {
    c: &'a mut Canvas,
    p: Place,
    w: f32,
    h: f32,
}

impl Brush<'_> {
    /// Retângulo em pixels do sprite, cortado no tamanho do cenário.
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: u32) {
        let px = |v: f32, most: i32| ((v * self.p.s).round() as i32).clamp(0, most);
        let (x0, x1) = (px(x, self.p.w), px(x + w, self.p.w));
        let (y0, y1) = (px(y, self.p.h), px(y + h, self.p.h));
        self.c.fill(self.p.x + x0, self.p.y + y0, self.p.x + x1, self.p.y + y1, color);
    }

    /// Céu (ou mar) em faixas, de `top` até `bottom`.
    fn bands(&mut self, colors: &[u32], top: f32, bottom: f32) {
        let band = (bottom - top) / colors.len() as f32;
        for (i, &c) in colors.iter().enumerate() {
            self.rect(0.0, top + i as f32 * band, self.w, band, c);
        }
    }

    /// Disco em linhas.
    fn disc(&mut self, x: f32, y: f32, r: i32, color: u32) {
        for dy in -r..r {
            let half = ((r * r) as f32 - (dy as f32 + 0.5).powi(2)).sqrt().round();
            self.rect(x - half, y + dy as f32, 2.0 * half, 1.0, color);
        }
    }

    /// Nuvem ou fumaça: três degraus.
    fn puff(&mut self, x: f32, y: f32, w: f32, color: u32) {
        self.rect(x + w * 0.25, y - 2.0, w * 0.4, 2.0, color);
        self.rect(x, y, w, 2.0, color);
        self.rect(x + w * 0.12, y + 2.0, w * 0.7, 1.0, color);
    }
}

/// Vai e volta entre 0 e 1 em `n` passos.
fn swing(step: u64, n: u64) -> f32 {
    let k = step % (2 * n);
    k.min(2 * n - k) as f32 / n as f32
}

/// Número fixo de 0 a `n` para a coisa número `i` (estrelas, janelas, brasas).
fn fixed(i: u64, n: u64) -> f32 {
    (i.wrapping_mul(2_654_435_761) >> 7).wrapping_mul(40_503) as u32 as f32 % n as f32
}

/// Desenha o cenário. `step` é o de `Scene::phase` (sempre 0 com os efeitos reduzidos).
pub fn draw(c: &mut Canvas, scene: Scene, place: Place, step: u64) {
    let (w, h) = (place.w as f32 / place.s, place.h as f32 / place.s);
    let mut b = Brush { c, p: place, w, h };
    match scene {
        Scene::Ring => {}
        Scene::Roof => roof(&mut b, step),
        Scene::Beach => beach(&mut b, step),
        Scene::Volcano => volcano(&mut b, step),
    }
}

/// Telhado à noite: lua, prédios com janelas que apagam e acendem, e a mureta.
fn roof(b: &mut Brush, step: u64) {
    let (w, h) = (b.w, b.h);
    b.bands(&[0xec0b1026, 0xec101734, 0xec172042, 0xec1f2a50, 0xec28345e], 0.0, h);
    for i in 0..34 {
        if !(step / 4 + i).is_multiple_of(9) {
            b.rect(fixed(i, w as u64), 1.0 + fixed(i + 50, (h * 0.55) as u64), 0.6, 0.6, 0xffb9c3e6);
        }
    }
    let (mx, my) = (w * 0.82, h * 0.42);
    b.disc(mx, my, 10, 0x18dbe4ff);
    b.disc(mx, my, 7, 0xffcdd5ea);
    for (x, y, s) in [(-3.0, -3.0, 2.0), (2.0, 1.0, 3.0), (-4.0, 3.0, 2.0)] {
        b.rect(mx + x, my + y, s, s * 0.8, 0xffb2bcd8);
    }
    // uma nuvem fina passando na frente
    let drift = (step as f32 * 0.12) % (w + 40.0);
    b.puff(drift - 34.0, my + 2.0, 30.0, 0x5a3a4670);
    for (color, lit, wide, low, seed) in [(0xff141b36, 0xff4a4f6e, 17.0, 14.0, 3), (0xff0c1127, 0xffc79a4a, 23.0, 7.0, 11)] {
        let mut x = -4.0;
        let mut i = seed;
        while x < w {
            let bw = wide - fixed(i, 6);
            let top = h - low - fixed(i + 7, 13);
            b.rect(x, top, bw, h - top, color);
            if i % 3 == 0 {
                // antena com a luzinha
                b.rect(x + bw / 2.0, top - 6.0, 0.6, 6.0, color);
                if (step / 5).is_multiple_of(2) {
                    b.rect(x + bw / 2.0 - 0.3, top - 6.6, 1.2, 1.0, 0xffdc4a4a);
                }
            }
            let mut k = i * 13;
            let mut y = top + 2.0;
            while y < h - 5.0 {
                let mut wx = x + 2.0;
                while wx + 1.4 < x + bw - 1.0 {
                    k += 1;
                    // cada janela muda de vez em quando
                    if (fixed(k, 100) as u64 + step / 40) % 5 < 2 {
                        b.rect(wx, y, 1.4, 1.6, lit);
                    }
                    wx += 3.4;
                }
                y += 4.0;
            }
            x += bw + 1.0;
            i += 1;
        }
    }
    // caixa-d'água e a mureta do telhado
    let (tx, ty) = (w * 0.09, h - 24.0);
    b.rect(tx + 1.0, ty + 11.0, 1.0, 11.0, 0xff231d2c);
    b.rect(tx + 10.0, ty + 11.0, 1.0, 11.0, 0xff231d2c);
    b.rect(tx, ty, 12.0, 11.0, 0xff3a3044);
    b.rect(tx, ty + 3.0, 12.0, 0.8, 0xff231d2c);
    b.rect(tx, ty + 7.0, 12.0, 0.8, 0xff231d2c);
    b.rect(tx + 1.5, ty - 2.0, 9.0, 2.0, 0xff2c2436);
    b.rect(0.0, h - 4.0, w, 4.0, 0xff2f2a3c);
    b.rect(0.0, h - 4.6, w, 1.0, 0xff4b4460);
    let mut x = 3.0;
    while x < w {
        b.rect(x, h - 3.2, 0.5, 3.2, 0xff221e2e);
        x += 9.0;
    }
}

/// Praia no fim da tarde: mar com ondas e espuma, coqueiros balançando e um veleiro.
fn beach(b: &mut Brush, step: u64) {
    let (w, h) = (b.w, b.h);
    let sea = h - 25.0;
    b.bands(&[0xe6173f5f, 0xe61d5272, 0xe6266783, 0xe6347d92, 0xe64a949f], 0.0, sea);
    // sol quase no mar, apagado o bastante para não brigar com as barras
    let sun = w * 0.34;
    b.disc(sun, sea - 3.0, 9, 0x30f3d9a0);
    b.disc(sun, sea - 3.0, 6, 0xffd9b878);
    for (i, (y, wide, speed)) in [(6.0, 26.0, 0.10), (13.0, 18.0, 0.16), (9.0, 22.0, 0.13)].into_iter().enumerate() {
        let x = (step as f32 * speed + i as f32 * w * 0.37) % (w + 30.0) - 28.0;
        b.puff(x, y, wide, 0x6ec5dbe0);
    }
    b.bands(&[0xf0195a72, 0xf0174f69, 0xf0154560], sea, h - 9.0);
    // o brilho do sol na água
    for i in 0..5 {
        let y = sea + 1.5 + i as f32 * 2.6;
        let wide = 9.0 - i as f32 + 3.0 * swing(step / 2 + i * 3, 3);
        b.rect(sun - wide / 2.0, y, wide, 0.7, 0xa0d9c79a);
    }
    for i in 0..16 {
        let x = (fixed(i, w as u64) + step as f32 * 0.15) % w;
        b.rect(x, sea + 2.0 + fixed(i + 9, 12), 5.0, 0.6, 0x803f8aa0);
    }
    // veleiro lá no fundo
    let (bx, by) = ((w * 0.62 + step as f32 * 0.05) % (w + 20.0) - 10.0, sea + (step / 6 % 2) as f32 * 0.5);
    b.rect(bx, by - 1.0, 9.0, 1.6, 0xff4a3426);
    for i in 0..6 {
        b.rect(bx + 4.4, by - 8.0 + i as f32 * 1.1, 0.8 + i as f32 * 0.6, 1.2, 0xffb9c9cc);
    }
    // areia, com a espuma indo e voltando
    b.rect(0.0, h - 9.0, w, 9.0, 0xff8a7450);
    b.rect(0.0, h - 5.0, w, 5.0, 0xff7a6545);
    let wash = 2.4 * swing(step / 2, 6);
    b.rect(0.0, h - 9.0, w, wash, 0xf0154560);
    let mut x = 0.0;
    let mut i = 0;
    while x < w {
        b.rect(x, h - 9.0 + wash + fixed(i, 2) * 0.5, 7.0, 0.8, 0xffa9c4c4);
        x += 7.0;
        i += 1;
    }
    for i in 0..26 {
        b.rect(fixed(i, w as u64), h - 5.0 + fixed(i + 5, 4), 1.0, 0.5, 0xff675538);
    }
    // coqueiros dos dois lados
    let sway = swing(step / 3, 4) * 1.2 - 0.6;
    for (x, tall, lean) in [(9.0, 32.0, 1.0f32), (w - 12.0, 38.0, -1.0), (w - 24.0, 27.0, -0.7)] {
        let mut top = (0.0, 0.0);
        let n = (tall / 2.0) as i32;
        for k in 0..n {
            let q = k as f32 / n as f32;
            top = (x + lean * 7.0 * q * q + sway * q, h - 4.0 - 2.0 * k as f32 - 2.0);
            b.rect(top.0, top.1, 2.4 - q * 0.8, 2.2, if k % 2 == 0 { 0xff3f2c20 } else { 0xff4d3728 });
        }
        for (dir, len, drop) in [(-1.0f32, 11, 0.16), (1.0, 11, 0.16), (-1.0, 8, 0.02), (1.0, 8, 0.02), (-1.0, 7, 0.42), (1.0, 7, 0.42)] {
            for k in 0..len {
                let k = k as f32;
                let lift = if drop < 0.1 { -0.55 * k + 0.06 * k * k } else { drop * k * k * 0.35 - 0.2 * k };
                b.rect(top.0 + 0.8 + dir * k + sway, top.1 + lift, 1.4, 1.3, if drop > 0.3 { 0xff173d33 } else { 0xff1f4f3f });
            }
        }
        b.rect(top.0 - 0.6, top.1 + 1.0, 1.4, 1.4, 0xff2f2118);
        b.rect(top.0 + 1.6, top.1 + 1.4, 1.4, 1.4, 0xff2f2118);
    }
}

/// Vulcão: a montanha escorrendo lava, fumaça, brasas subindo e as rachaduras do chão.
fn volcano(b: &mut Brush, step: u64) {
    let (w, h) = (b.w, b.h);
    b.bands(&[0xee1c1018, 0xee2b141c, 0xee40191e, 0xee5a221e, 0xee74301f], 0.0, h);
    let (cx, top) = (w * 0.5, h - 46.0);
    // fumaça saindo da boca
    for i in 0..6 {
        let q = ((step as f32 * 0.02 + i as f32 / 6.0) % 1.0).max(0.02);
        b.puff(cx - 6.0 + q * 34.0 - 8.0 * q, top - 2.0 - q * 18.0, 10.0 + 16.0 * q, ((90.0 * (1.0 - q)) as u32) << 24 | 0x6b5560);
    }
    let glow = swing(step / 2, 5);
    b.disc(cx, top + 2.0, 9, ((36.0 + 26.0 * glow) as u32) << 24 | 0xe2571f);
    // a montanha em degraus, e as menores dos lados
    let tall = (h - top) as i32;
    for k in 0..tall {
        let half = 7.0 + k as f32 * 1.35 + (k / 5 % 2) as f32;
        b.rect(cx - half, top + k as f32, 2.0 * half, 1.0, if k % 7 == 6 { 0xff1c1219 } else { 0xff261821 });
    }
    for (x, high) in [(w * 0.08, 20.0), (w * 0.93, 25.0)] {
        for k in 0..high as i32 {
            let half = 2.0 + k as f32 * 1.7;
            b.rect(x - half, h - high + k as f32, 2.0 * half, 1.0, 0xff1f131b);
        }
    }
    b.rect(cx - 7.0, top, 14.0, 1.6, 0xffc2481c);
    b.rect(cx - 5.0, top + 0.3, 10.0, 0.9, 0xffdf8a2c);
    // três fios de lava, com a parte clara escorrendo
    for (i, (dx, bend, long)) in [(-2.0, -0.32, 34), (2.5, 0.42, 26), (0.5, 0.06, 18)].into_iter().enumerate() {
        for k in 0..long {
            let wob = ((k / 4) % 3) as f32 - 1.0;
            let x = cx + dx + bend * k as f32 + wob;
            let bright = (k as u64 + 40 - (step / 2 + i as u64 * 3) % 9).is_multiple_of(9);
            b.rect(x, top + 1.0 + k as f32, 2.0, 1.1, if bright { 0xffdf8a2c } else { 0xffa83a1a });
        }
    }
    // chão de pedra com rachaduras que pulsam
    b.rect(0.0, h - 6.0, w, 6.0, 0xff1b1118);
    b.rect(0.0, h - 6.0, w, 0.9, 0xff3a2630);
    let crack = if glow > 0.5 { 0xffc2561f } else { 0xff93381a };
    let mut x = 6.0;
    let mut i = 0;
    while x < w {
        let len = 5.0 + fixed(i, 8);
        b.rect(x, h - 3.6, len, 0.7, crack);
        b.rect(x + len - 0.7, h - 3.6, 0.7, 2.0, crack);
        b.rect(x + len, h - 2.2, 4.0, 0.7, crack);
        x += 19.0 + fixed(i + 3, 9);
        i += 1;
    }
    // brasas subindo devagar
    for i in 0..18 {
        let q = (step as f32 * 0.012 * (1.0 + fixed(i, 3) * 0.3) + fixed(i + 4, 100) / 100.0) % 1.0;
        let x = fixed(i + 20, w as u64) + 3.0 * swing(step / 2 + i, 6);
        b.rect(x, h - 6.0 - q * (h - 10.0), 0.9, 0.9, ((230.0 * (1.0 - q)) as u32) << 24 | 0xe07a2c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_have_codes_and_unknown_ones_become_the_ring() {
        for s in SCENES {
            assert_eq!(Scene::from_code(s.code() as u64), s);
            assert_eq!(Scene::picked(s.code() + 1, 5), s, "escolhido no painel");
        }
        assert_eq!(Scene::from_code(200), Scene::Ring);
        assert_eq!(Scene::picked(200, 5), Scene::Ring);
        // sorteado: todos aparecem
        for s in SCENES {
            assert!((0..60).any(|seed| Scene::picked(0, seed * 7919) == s), "{s:?}");
        }
    }

    #[test]
    fn a_scene_stays_inside_its_place_and_moves() {
        let place = Place { x: 20, y: 10, w: 400, h: 146, s: 2.0 };
        for scene in SCENES {
            let shot = |step| {
                let mut c = Canvas::new(440, 170);
                draw(&mut c, scene, place, step);
                c
            };
            let c = shot(3);
            for y in 0..170i32 {
                for x in 0..440i32 {
                    let inside = (20..420).contains(&x) && (10..156).contains(&y);
                    assert!(inside || !c.opaque_at(x, y), "{scene:?} vazou em {x},{y}");
                }
            }
            if scene == Scene::Ring {
                assert!(!c.opaque_at(200, 80));
                assert_eq!(scene.phase(5000), None);
            } else {
                assert!(c.opaque_at(30, 20) && c.opaque_at(200, 150));
                assert!((4..40).any(|s| shot(s).px != c.px), "{scene:?} parado");
            }
        }
    }
}
