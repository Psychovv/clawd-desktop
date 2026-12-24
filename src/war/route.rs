//! O computador achando o caminho: anda, pula e dá o mortal até um lugar bom.

use super::{idol, wild, Breath, Input, Thing, War, STEP_MS};
use crate::warpath::{Ground, NONE};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

/// Quanto demora cada jeito de ir, em milésimos: andar um pixel, pular, mortal (com a
/// pausa de quem cai).
const COST: [u32; 6] = [36, 36, 1500, 1500, 2000, 2000];
/// Longe assim de uma mina ninguém passa.
const SCARY: f32 = 17.0;
/// Pulando há mais tempo que isso (passos), deu errado.
const STUCK: u32 = (3000 / STEP_MS) as u32;
/// Folga: até onde ele olha depois de achar o mais perto, para saber voltar se cair fora do caminho, e
/// quanto pode se atrasar (milésimos).
const SLACK: u32 = 2000;
/// Linhas do mapa por vez, nas contas do terreno.
const ROWS: i32 = 8;

/// Aonde ele quer chegar.
pub(super) enum Goal {
    /// Acima desta linha.
    Above(f32),
    /// Em cima de uma destas coisas.
    Loot(Vec<(f32, f32)>),
    /// Fora do caminho da pedra.
    Clear(Vec<(f32, f32)>),
    /// Fora da linha do trem (ou da cobra), a no máximo `far` de `x`.
    Aside { x: f32, far: f32 },
    /// Perto de um destes inimigos, acima da linha `dry`.
    Near { foes: Vec<(f32, f32)>, dry: f32 },
}

impl Goal {
    fn ok(&self, war: &War, x: f32, y: f32) -> bool {
        match self {
            Goal::Above(line) => y < *line,
            Goal::Loot(all) => all.iter().any(|c| (c.0 - x).abs() <= 7.0 && (c.1 - y).abs() <= 8.0),
            Goal::Clear(path) => !idol::crushed(path, x, y),
            Goal::Aside { x: from, far } => {
                super::toil(war.world.land.rail.dots.len() as u32 / 2);
                (x - from).abs() < *far && !war.on_the_line(x, y)
            }
            Goal::Near { foes, dry } => y < *dry && foes.iter().any(|f| (45.0..90.0).contains(&(f.0 - x).abs()) && (f.1 - y).abs() < 45.0),
        }
    }
}

/// Os lugares por onde já passou a procura, e aonde se vai de cada um.
#[derive(Default)]
struct Web {
    spots: Vec<(i32, i32)>,
    ids: HashMap<(i32, i32), u32>,
    to: Vec<[u32; 6]>,
}

impl Web {
    fn id(&self, x: i32, y: i32) -> Option<usize> {
        self.ids.get(&(x, y)).map(|i| *i as usize)
    }

    fn add(&mut self, at: (i32, i32)) -> usize {
        *self.ids.entry(at).or_insert_with(|| {
            self.spots.push(at);
            self.to.push([NONE; 6]);
            self.spots.len() as u32 - 1
        }) as usize
    }
}

/// Procurando o caminho, um pouco por passo do jogo: do lugar dele para fora, até achar.
pub(super) struct Hunt {
    goal: Goal,
    max: u32,
    until: u64,
    /// Quantas mudanças a terra já tinha quando começou.
    holes: usize,
    ground: Ground,
    ready: bool,
    mines: Vec<(f32, f32)>,
    web: Web,
    /// Quanto custa vir até cada lugar.
    far: Vec<u32>,
    todo: BinaryHeap<Reverse<(u32, u32)>>,
    /// Lugares bons, o mais perto primeiro.
    good: Vec<(u32, u32)>,
}

impl Hunt {
    /// Caminho de quem joga até `goal`, se der para chegar em `max` milésimos.
    pub(super) fn new(war: &War, max: u32, goal: Goal) -> Hunt {
        Hunt {
            goal,
            max,
            until: war.now + u64::from(max + SLACK),
            holes: war.holes.len(),
            ground: Ground::new(&war.world.land, war.world.sea as i32, war.world.lift()),
            ready: false,
            mines: war.props.iter().filter(|p| p.thing == Thing::Mine).map(|p| (p.x, p.y)).collect(),
            web: Web::default(),
            far: Vec::new(),
            todo: BinaryHeap::new(),
            good: Vec::new(),
        }
    }

    /// Procura mais um pouco. `Some`: acabou, com o caminho, se tiver.
    pub(super) fn search(&mut self, war: &War, breath: &Breath) -> Option<Option<Route>> {
        // a terra mudou no meio (o barco subindo não conta: ele leva quem está em cima)
        if war.holes[self.holes.min(war.holes.len())..].iter().any(|h| h.2 != wild::FLOAT) {
            let goal = std::mem::replace(&mut self.goal, Goal::Above(0.0));
            *self = Hunt { until: self.until, ..Hunt::new(war, self.max, goal) };
        }
        while !self.ready {
            if breath.out() {
                return None;
            }
            self.ready = self.ground.survey(&war.world.land, ROWS);
            if self.ready {
                let start = around(war).into_iter().find(|&(x, y)| self.ground.stands(x, y));
                if let Some(at) = start {
                    self.reach(at, 0);
                }
            }
        }
        while let Some(&Reverse((c, i))) = self.todo.peek() {
            if c > self.good.first().map_or(self.max, |g| g.0 + SLACK) {
                break;
            }
            if breath.out() {
                return None;
            }
            self.todo.pop();
            if c > self.far[i as usize] {
                continue;
            }
            if !self.visit(war, i as usize, c) {
                return Some(None);
            }
        }
        Some(self.finish())
    }

    /// Um jeito de chegar em `at` que custa `c`.
    fn reach(&mut self, at: (i32, i32), c: u32) -> u32 {
        let i = self.web.add(at);
        if i == self.far.len() {
            self.far.push(u32::MAX);
        }
        if c < self.far[i] {
            self.far[i] = c;
            self.todo.push(Reverse((c, i as u32)));
        }
        i as u32
    }

    /// Vê se este lugar serve e aonde se vai dele. `false`: já está num lugar bom.
    fn visit(&mut self, war: &War, i: usize, c: u32) -> bool {
        let at = self.web.spots[i];
        let (x, y) = (at.0 as f32, at.1 as f32);
        super::toil(40);
        if self.mines.iter().any(|m| (m.0 - x).abs() < SCARY && (m.1 - y).abs() < SCARY) {
            return true;
        }
        if self.goal.ok(war, x, y) {
            self.good.push((c, i as u32));
            if c == 0 {
                return false;
            }
        }
        for (k, to) in self.ground.moves(at.0, at.1).into_iter().enumerate() {
            if let Some(to) = to.filter(|t| self.ground.stands(t.0, t.1)) {
                self.web.to[i][k] = self.reach(to, c + COST[k]);
            }
        }
        true
    }

    /// De trás para a frente: quanto falta de cada lugar até o mais perto dos bons.
    fn finish(&mut self) -> Option<Route> {
        if self.good.is_empty() {
            return None;
        }
        let web = std::mem::take(&mut self.web);
        let n = web.spots.len();
        super::toil(4 * n as u32);
        let mut back: Vec<Vec<(u32, u32)>> = vec![Vec::new(); n];
        for (i, to) in web.to.iter().enumerate() {
            for (k, &to) in to.iter().enumerate().filter(|(_, to)| **to != NONE) {
                back[to as usize].push((i as u32, COST[k]));
            }
        }
        let mut cost = vec![u32::MAX; n];
        let mut todo = BinaryHeap::new();
        for &(_, i) in &self.good {
            cost[i as usize] = 0;
            todo.push(Reverse((0, i)));
        }
        while let Some(Reverse((c, i))) = todo.pop() {
            if c > cost[i as usize] {
                continue;
            }
            for &(from, w) in &back[i as usize] {
                if c + w < cost[from as usize] {
                    cost[from as usize] = c + w;
                    todo.push(Reverse((c + w, from)));
                }
            }
        }
        Some(Route { web, cost, leap: None, until: self.until })
    }
}

/// Os pontos em volta dos pés de quem joga, do mais provável para o menos: um pixel de folga.
fn around(war: &War) -> [(i32, i32); 15] {
    let me = war.acting();
    let (x, y) = (me.x.round() as i32, me.y.round() as i32);
    std::array::from_fn(|n| (x + [0, -1, 1][n / 5], y + [0, -1, 1, -2, 2][n % 5]))
}

pub(super) struct Route {
    web: Web,
    /// Quanto falta de cada lugar até o mais perto dos bons.
    cost: Vec<u32>,
    /// No meio de um pulo: qual, e há quantos passos.
    leap: Option<(usize, u32)>,
    until: u64,
}

impl Route {
    /// O lugar em que ele está.
    fn here(&self, war: &War) -> Option<usize> {
        around(war).into_iter().find_map(|(x, y)| self.web.id(x, y))
    }

    /// O que apertar agora. `None`: chegou, ou não dá mais.
    pub(super) fn input(&mut self, war: &War) -> Option<Input> {
        let me = war.acting();
        let mut input = Input::default();
        if war.now > self.until {
            return None;
        }
        if let Some((k, tick)) = self.leap.as_mut() {
            *tick += 1;
            let (flip, right) = (*k >= 4, *k % 2 == 1);
            // para o mortal ele fica de costas
            let look = right != flip;
            if *tick == 1 && (me.dir > 0.0) != look {
                (input.left, input.right) = (!look, look);
            }
            input.jump = *tick == 3 || (flip && *tick == 6);
            if *tick > 9 && me.grounded {
                self.leap = None;
            } else if *tick > STUCK {
                return None;
            }
            return Some(input);
        }
        if !me.grounded {
            return Some(input);
        }
        let i = self.here(war).filter(|&i| (1..u32::MAX).contains(&self.cost[i]))?;
        let after = |k: &usize| match self.web.to[i][*k] {
            NONE => u32::MAX,
            n => self.cost[n as usize].saturating_add(COST[*k]),
        };
        let k = (0..COST.len()).min_by_key(after).filter(|k| after(k) < u32::MAX)?;
        if k < 2 {
            (input.left, input.right) = (k == 0, k == 1);
        } else {
            self.leap = Some((k, 0));
        }
        Some(input)
    }
}

