//! A sua área de trabalho virando mapa: cada janela aberta é uma plataforma, no mesmo lugar e do
//! mesmo formato. Daqui só se usa o retângulo delas: nem o título nem o que está dentro.

use super::{Dice, Land, BLUE, DARK, DESK, H, LEAF, METAL, PANE, PAPER, RED, VINE, W, WOOD};

/// Uma janela no mapa: canto, largura e altura, em pixels do sprite.
pub type Pane = [i32; 4];

/// No máximo tantas janelas; com menos que isto, o Clawd abre umas de mentira.
pub const MOST: usize = 7;
const FEW: usize = 4;
/// Onde cabem as janelas: do teto até a barra de tarefas.
const ROOM: (i32, i32) = (48, H - 42);
/// Barra de título, borda de baixo e a barra de tarefas.
const TITLE: i32 = 9;
const SILL: i32 = 4;
const BAR: i32 = 30;
/// A menor janela.
const LEAST: (i32, i32) = (70, 34);
/// Cor de cada barra de título.
const TITLES: [u8; 6] = [BLUE, LEAF, RED, METAL, DESK, WOOD];
/// As de mentira, para quem tem poucas abertas.
const SPARE: [Pane; 4] = [[90, 176, 210, 120], [660, 150, 220, 130], [360, 84, 240, 96], [404, 226, 170, 76]];

/// Os retângulos das janelas (da mais de cima para a mais de baixo: esquerda, topo, direita, base), em
/// pixels da tela, viram janelas do mapa. `work`: a área útil do monitor. Quem está em outro monitor ou
/// toda escondida fica de fora, e a maximizada entra do tamanho que teria restaurada.
pub fn panes(work: [f32; 4], wins: &[[f32; 4]]) -> Vec<Pane> {
    let (ww, wh) = ((work[2] - work[0]).max(1.0), (work[3] - work[1]).max(1.0));
    let mut list: Vec<Pane> = Vec::new();
    let mut wide = 0;
    for r in wins {
        let (l, t) = ((r[0] - work[0]).max(0.0) / ww, (r[1] - work[1]).max(0.0) / wh);
        let (rt, b) = (((r[2] - work[0]) / ww).min(1.0), ((r[3] - work[1]) / wh).min(1.0));
        if rt - l < 0.04 || b - t < 0.04 {
            continue; // em outro monitor, ou quase toda para fora
        }
        let (l, t, rt, b) = if rt - l > 0.92 && b - t > 0.85 {
            // maximizada: uma em cascata depois da outra
            wide += 1;
            let k = (wide - 1) as f32;
            (0.12 + 0.17 * k, 0.1 + 0.19 * (k % 4.0), 0.44 + 0.17 * k, 0.5 + 0.19 * (k % 4.0))
        } else {
            (l, t, rt, b)
        };
        let tall = (ROOM.1 - ROOM.0) as f32;
        let (x0, x1) = ((l * W as f32) as i32, (rt * W as f32) as i32);
        let (y0, y1) = (ROOM.0 + (t * tall) as i32, ROOM.0 + (b * tall) as i32);
        let p = fit([x0, y0, x1 - x0, y1 - y0]);
        if seen(&list, p) > 0.2 {
            list.push(p);
        }
        if list.len() == MOST {
            break;
        }
    }
    for p in SPARE {
        if list.len() < FEW && seen(&list, p) > 0.75 {
            list.push(p);
        }
    }
    // tudo tapado por uma janela enorme: põe assim mesmo, na frente dela
    if list.len() < 2 {
        list.insert(0, SPARE[2]);
        list.insert(0, SPARE[0]);
    }
    list
}

/// Conserta um retângulo qualquer (também os que chegam pela rede).
pub fn fit([x, y, w, h]: Pane) -> Pane {
    let (w, h) = (w.clamp(LEAST.0, W - 40), h.clamp(LEAST.1, ROOM.1 - ROOM.0));
    [x.clamp(20, W - 20 - w), y.clamp(ROOM.0, ROOM.1 - h), w, h]
}

/// Quanto de `p` aparece por trás das outras.
fn seen(front: &[Pane], p: Pane) -> f32 {
    let mut free = 0;
    for i in 0..256 {
        let (x, y) = (p[0] + p[2] * (2 * (i % 16) + 1) / 32, p[1] + p[3] * (2 * (i / 16) + 1) / 32);
        free += i32::from(!front.iter().any(|f| inside(f, x, y)));
    }
    free as f32 / 256.0
}

pub fn inside(p: &Pane, x: i32, y: i32) -> bool {
    (p[0]..p[0] + p[2]).contains(&x) && (p[1]..p[1] + p[3]).contains(&y)
}

pub(super) fn build(land: &mut Land, d: &mut Dice, panes: &[Pane]) {
    // ícones soltos no canto
    for i in 0..6 {
        let (x, y) = (26 + i % 2 * 34, 70 + i / 2 * 66 + i % 2 * 30);
        land.rect(x, y, 15, 11, [DESK, BLUE, LEAF][i as usize % 3]);
        land.rect(x + 2, y + 13, 11, 1, VINE);
    }
    // a barra de tarefas, em três pedaços: dá para cair no meio
    for (x, w) in [(40, 190), (300, 380), (750, 180)] {
        let y = H - BAR;
        land.rect(x, y, w, BAR, DARK);
        land.rect(x, y, w, 2, METAL);
        for i in 0..(w - 12) / 17 {
            let m = [BLUE, DESK, LEAF, RED, PAPER][d.int(0, 4) as usize];
            land.rect(x + 8 + i * 17, y + 5, 9, 9, m);
        }
    }
    land.panes = if panes.is_empty() { SPARE.to_vec() } else { panes.iter().take(MOST).map(|p| fit(*p)).collect() };
    for (i, p) in land.panes.clone().into_iter().enumerate().rev() {
        window(land, d, p, TITLES[i % TITLES.len()]);
    }
}

fn window(land: &mut Land, d: &mut Dice, [x, y, w, h]: Pane, title: u8) {
    land.rect(x, y, w, h, PANE);
    land.rect(x, y, 1, h, VINE);
    land.rect(x + w - 1, y, 1, h, VINE);
    land.rect(x, y + h - SILL, w, SILL, METAL);
    land.rect(x, y, w, TITLE, title);
    // minimizar, maximizar e fechar
    for (k, m) in [PAPER, PAPER, if title == RED { PAPER } else { RED }].into_iter().enumerate() {
        land.rect(x + w - 22 + 7 * k as i32, y + 3, 4, 4, m);
    }
    // linhas de texto de mentira: degraus lá dentro
    let mut left = d.int(0, 1) == 0;
    for row in (y + h - SILL - 24..=y + h - SILL).rev().step_by(24).skip(1).chain((y + TITLE + 24..y + h - SILL - 40).rev().step_by(24)) {
        if row < y + TITLE + 18 || w < 90 {
            break;
        }
        let long = w * d.int(28, 52) / 100;
        let from = if left { x + 8 } else { x + w - 8 - long };
        land.rect(from, row, long, 3, PAPER);
        left = !left;
    }
}

impl Land {
    /// A janela com o canto em (x, y) fecha: some tudo dela que não está atrás de outra. Parede fica.
    pub fn close(&mut self, x: i32, y: i32) {
        let Some(i) = self.panes.iter().position(|p| (p[0], p[1]) == (x, y)) else { return };
        let gone = self.panes.remove(i);
        let front = self.panes[..i].to_vec();
        for cy in y..y + gone[3] {
            for cx in x..x + gone[2] {
                if self.mat(cx, cy) != super::STONE && !front.iter().any(|f| inside(f, cx, cy)) && cy < H - BAR {
                    self.set(cx, cy, 0);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::warmap::{desk_land, Map};

    const FULL: [f32; 4] = [0.0, 0.0, 1920.0, 1040.0];

    #[test]
    fn windows_keep_their_place_and_shape() {
        let list = panes(FULL, &[[200.0, 200.0, 1000.0, 700.0], [1200.0, 100.0, 1800.0, 900.0]]);
        // (e as de mentira que couberam atrás)
        assert!((3..=FEW).contains(&list.len()));
        let [x, y, w, h] = list[0];
        assert!(x == 100 && (w - 400).abs() < 2);
        assert!((y - ROOM.0 - 51).abs() < 3 && (h - 129).abs() < 4, "{y} {h}");
        // a segunda está mais à direita e mais no alto, como na tela
        assert!(list[1][0] >= x + w && list[1][1] < y);
    }

    #[test]
    fn hidden_far_and_maximized_windows_are_handled() {
        // a de trás some; a do outro monitor também
        let list = panes(FULL, &[[100.0, 100.0, 1100.0, 900.0], [300.0, 300.0, 700.0, 700.0], [2000.0, 0.0, 3000.0, 900.0]]);
        assert_eq!(list.iter().filter(|p| !SPARE.contains(p)).count(), 1);
        // maximizadas: em cascata, sem uma tapar a outra
        let list = panes(FULL, &[FULL, FULL, FULL, FULL, FULL]);
        assert_eq!(list.len(), 5);
        assert!((1..5).all(|i| seen(&list[..i], list[i]) > 0.4));
        // nada aberto, ou lixo: sempre dá para jogar
        assert_eq!(panes(FULL, &[]), SPARE.to_vec());
        for junk in [[f32::NAN; 4], [f32::INFINITY; 4], [-1e30, -1e30, 1e30, 1e30]] {
            assert!(panes(FULL, &[junk, junk]).len() >= 2);
            assert!(panes(junk, &[FULL]).len() >= 2);
        }
        assert_eq!(fit([i32::MIN, i32::MAX, i32::MAX, i32::MIN]), [20, ROOM.1 - LEAST.1, W - 40, LEAST.1]);
    }

    #[test]
    fn closing_a_window_leaves_the_others_and_the_taskbar() {
        let list = [[200, 100, 300, 120], [400, 150, 300, 120]];
        let mut land = desk_land(9, &list);
        assert!(land.at(210, 101) && land.at(600, 151));
        land.close(200, 100);
        assert_eq!(land.panes, vec![list[1]]);
        assert!(!land.at(210, 101) && land.at(600, 151) && land.at(400, H - 20));
        // de novo, ou uma que não existe: nada
        let same = land.clone();
        land.close(200, 100);
        assert!(land == same);
        assert_eq!(Map::Desktop.name(), "Sua tela");
    }
}
