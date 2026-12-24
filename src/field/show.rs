//! A vitrine da aba Guerra no painel: uma partida de verdade, robô contra robô, no mapa escolhido e
//! com o seu Clawd num dos times. Quando acaba, começa outra.

use super::{scene, Cam, Field, Info, Side, TOP_BAR};
use crate::canvas::Canvas;
use crate::render::TextRaster;
use crate::rng::Rng;
use crate::war::{Bot, Kind as Boss, Level, Phase, Rules, War, STEP_MS};
use crate::warmap::{self, Map};

/// Parou mais que isso (outra janela na frente, outra aba): não tenta recuperar.
const LAG_MS: u64 = 100;
/// Quanto a partida anda antes de aparecer, para ninguém ser visto caindo no lugar.
const WARM_UP: usize = 60;
/// Quanto a câmera desce além do mapa, para os botões não taparem quem está perto da água.
const UNDER: i32 = 34;

pub struct Show {
    /// O que foi pedido: o mapa (nenhum = um diferente por partida) e as regras.
    pick: Option<Map>,
    rules: Rules,
    /// Contra um chefe, com os dois times do mesmo lado.
    foe: Option<Boss>,
    rng: Rng,
    game: War,
    bots: [Bot; 2],
    field: Field,
    cam: Cam,
    /// O campo como o jogo desenha, e o pedaço que aparece.
    whole: Canvas,
    view: Canvas,
    at: Option<u64>,
}

impl Show {
    pub fn new(pick: Option<Map>, rules: Rules, foe: Option<Boss>, seed: u64) -> Show {
        let mut rng = Rng::new(seed);
        let (game, bots) = Show::deal(pick, rules, foe, &mut rng, None);
        let mut cam = Cam::new(game.map.size(), 0, 2);
        cam.under = UNDER;
        let field = Field::new(&game, &cam);
        let mut show = Show { pick, rules, foe, rng, game, bots, field, cam, whole: Canvas::new(1, 1), view: Canvas::new(1, 1), at: None };
        show.open();
        show
    }

    /// Ainda é esta a partida que se quer ver?
    pub fn fits(&self, pick: Option<Map>, rules: Rules, foe: Option<Boss>) -> bool {
        self.foe == foe && self.rules == rules && (foe.is_some() || self.pick == pick)
    }

    pub fn map(&self) -> Map {
        self.game.map
    }

    fn deal(pick: Option<Map>, rules: Rules, foe: Option<Boss>, rng: &mut Rng, last: Option<Map>) -> (War, [Bot; 2]) {
        if let Some(kind) = foe {
            let seed = (rng.next() * 1e6) as u64;
            return (War::with_boss(kind, Level::Normal, seed, rules), [Bot::new(Level::Normal, seed), Bot::new(Level::Normal, seed + 1)]);
        }
        let any = |rng: &mut Rng| warmap::MAPS[((rng.next() * warmap::MAPS.len() as f32) as usize).min(warmap::MAPS.len() - 1)];
        let mut map = pick.unwrap_or_else(|| any(rng));
        while pick.is_none() && Some(map) == last {
            map = any(rng);
        }
        let seed = (rng.next() * 1e6) as u64;
        (War::with_rules(map, seed, rules), [Bot::new(Level::Hard, seed), Bot::new(Level::Hard, seed + 1)])
    }

    /// Começa a partida já com todo mundo no chão e a câmera no lugar.
    fn open(&mut self) {
        for _ in 0..WARM_UP {
            self.step();
        }
        self.aim(1.0);
    }

    fn step(&mut self) {
        let input = self.bots[self.game.acting().team].input(&self.game);
        self.game.step(input);
    }

    /// A câmera vai até a ação, um pouco para cima do meio: embaixo ficam os botões.
    fn aim(&mut self, k: f32) {
        // (no começo de cada vez, o chefe, que é quem se veio ver)
        let calm = self.game.now < self.game.turn_at + 2200 && matches!(self.game.phase, Phase::Turn { .. });
        let (x, y) = self.game.foe().filter(|_| calm).map_or_else(|| Cam::action(&self.game), |b| b.heart());
        let (tx, ty) = (x - self.cam.vw as f32 / 2.0, y - self.cam.vh as f32 * 0.4);
        self.cam.place(self.cam.x + (tx - self.cam.x) * k, self.cam.y + (ty - self.cam.y) * k);
    }

    /// Anda até o instante `t` do painel. A primeira chamada só acerta o relógio.
    pub fn run(&mut self, t: u64) {
        let from = self.at.filter(|at| *at <= t).unwrap_or(t).max(t.saturating_sub(LAG_MS));
        let steps = (t - from) / STEP_MS;
        self.at = Some(from + steps * STEP_MS);
        for _ in 0..steps {
            self.step();
        }
        if steps > 0 {
            // (tiro no ar: a câmera corre atrás)
            self.aim(if self.game.phase == Phase::Flying { 0.26 } else { 0.14 });
        }
        if self.game.finished().is_some() {
            (self.game, self.bots) = Show::deal(self.pick, self.rules, self.foe, &mut self.rng, Some(self.game.map));
            self.cam.land = self.game.map.size();
            self.field = Field::new(&self.game, &self.cam);
            self.open();
        }
    }

    /// Um quadro de `w` × `h` pixels, com `s` pixels de tela por pixel do sprite. Embaixo ele se
    /// desmancha em pontinhos na cor `fade`. `names` são os do seu time (o primeiro lado).
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, (w, h): (i32, i32), s: i32, sides: &[Side; 2], names: &[String], calm: bool, fade: u32, text: &mut impl TextRaster) -> &Canvas {
        let (vw, vh) = ((w + s - 1) / s, (h + s - 1) / s);
        if (self.cam.s, self.cam.vw, self.cam.vh) != (s, vw, vh) {
            (self.cam.s, self.cam.vw, self.cam.vh) = (s, vw.min(self.cam.land.0), vh.min(self.cam.land.1));
            self.field.rescale(&self.game, &self.cam);
            self.aim(1.0);
        }
        self.game.rename(0, names);
        self.field.repaint(&self.game);
        self.game.dirty.clear();
        let info = Info { sides, me: 0, online: false, notice: None, focused: true, target: None, calm, volume: 0, menu: false, mouse: None, ask: None, replay: None, card: None };
        self.field.stage(&mut self.whole, &self.game, &info, &self.cam, text);
        let (w, h) = (w as usize, h as usize);
        if (self.view.w, self.view.h) != (w, h) {
            self.view.resize(w, h);
        }
        let from = (TOP_BAR * s) as usize;
        for (y, row) in self.view.px.chunks_exact_mut(w).enumerate() {
            row.copy_from_slice(&self.whole.px[(from + y) * self.whole.w..][..w]);
            // o pé da vitrine vira o fundo do painel, em degraus pontilhados
            let k = ((y as f32 / h as f32 - 0.5) / 0.5).max(0.0).powf(1.3) * 8.0;
            if k > 0.0 {
                let line = y as i32 / s;
                let tone: [u32; 4] = std::array::from_fn(|x| (k.floor() + f32::from(k.fract() > scene::bayer(x as i32, line))) as u32 * 32);
                row.iter_mut().enumerate().for_each(|(x, p)| *p = scene::blend(*p, fade, tone[x / s as usize & 3].min(256)));
            }
        }
        &self.view
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::Mask;
    use crate::sprite::{self, Kind, Skin};

    struct Blocks;
    impl TextRaster for Blocks {
        fn mask(&mut self, text: &str, px: i32, max_w: i32) -> Mask {
            let w = (text.chars().count() as i32 * px / 2).clamp(1, max_w.max(1)) as usize;
            Mask { w, h: px.max(1) as usize, alpha: vec![255; w * px.max(1) as usize] }
        }
    }

    fn sides() -> [Side; 2] {
        let me = Side::new("Vini".into(), sprite::ORANGE, Kind::Clawd, Skin::None);
        [me.clone(), me.robot()]
    }

    #[test]
    fn the_show_fights_and_deals_another_map() {
        let mut show = Show::new(None, Rules::default(), None, 3);
        let first = show.map();
        let (mut t, mut hurt) = (0, false);
        // (uma partida inteira de robôs, com o relógio do painel)
        while show.map() == first && t < 1_200_000 {
            t += 33;
            show.run(t);
            hurt |= show.game.fighters.iter().any(|f| f.hp < 100);
        }
        assert!(hurt, "ninguém se machucou");
        assert_ne!(show.map(), first, "acabou e não trocou de mapa");
    }

    /// Na página do Chefão, a vitrine é a luta com ele, e trocar de chefe troca a luta.
    #[test]
    fn the_boss_has_a_show_too() {
        for kind in crate::war::BOSSES {
            let mut show = Show::new(None, Rules::default(), Some(kind), 5);
            assert!(show.map() == kind.map() && show.fits(Some(Map::Moon), Rules::default(), Some(kind)) && !show.fits(None, Rules::default(), None));
            for t in 0..400 {
                show.run(t * 33);
            }
            let c = show.draw((566, 205), 2, &sides(), &[], false, 0xff262624, &mut Blocks);
            assert!(c.px.iter().all(|p| p >> 24 == 255));
        }
    }

    #[test]
    fn it_draws_any_size_and_does_not_catch_up() {
        let mut show = Show::new(Some(Map::Desktop), Rules::default(), None, 5);
        assert!(show.fits(Some(Map::Desktop), Rules::default(), None) && !show.fits(None, Rules::default(), None));
        for ((w, h), s) in [((566, 205), 2), ((707, 120), 2), ((849, 309), 3), ((1133, 411), 4)] {
            let c = show.draw((w, h), s, &sides(), &[], false, 0xff262624, &mut Blocks);
            assert_eq!((c.w as i32, c.h as i32), (w, h));
            assert!(c.px.iter().all(|p| p >> 24 == 255), "vazou transparência");
        }
        show.run(1000);
        let now = show.game.now;
        show.run(900_000);
        assert!(show.game.now - now <= LAG_MS + STEP_MS);
        // o painel fechou e abriu: o relógio dele voltou para o zero
        show.run(0);
        show.run(33);
        assert!(show.game.now > now);
    }
}
