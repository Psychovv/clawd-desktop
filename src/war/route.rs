//! O computador achando o caminho: anda, pula e dá o mortal até um lugar bom.

use super::{Input, Thing, War, STEP_MS};
use crate::warpath::{Paths, NONE};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Quanto demora cada jeito de ir, em milésimos: andar um pixel, pular, mortal (com a
/// pausa de quem cai).
const COST: [u32; 6] = [36, 36, 1500, 1500, 2000, 2000];
/// Longe assim de uma mina ninguém passa.
const SCARY: f32 = 17.0;
/// Pulando há mais tempo que isso (passos), deu errado.
const STUCK: u32 = (3000 / STEP_MS) as u32;

pub(super) struct Route {
    paths: Paths,
    /// Quanto falta de cada lugar até o mais perto dos bons.
    cost: Vec<u32>,
    /// No meio de um pulo: qual, e há quantos passos.
    leap: Option<(usize, u32)>,
    until: u64,
}

impl Route {
    /// Caminho de quem joga até onde `goal` vale, se der para chegar em `max` milésimos.
    pub(super) fn new(war: &War, max: u32, goal: impl Fn(f32, f32) -> bool) -> Option<Route> {
        let paths = Paths::new(&war.world.land, war.world.sea as i32, war.world.lift());
        let mines: Vec<(f32, f32)> = war.props.iter().filter(|p| p.thing == Thing::Mine).map(|p| (p.x, p.y)).collect();
        let scary = |i: usize| {
            let (x, y) = (paths.spots[i].0 as f32, paths.spots[i].1 as f32);
            mines.iter().any(|m| (m.0 - x).abs() < SCARY && (m.1 - y).abs() < SCARY)
        };
        let n = paths.spots.len();
        let mut back: Vec<Vec<(u32, u32)>> = vec![Vec::new(); n];
        for i in (0..n).filter(|&i| !scary(i)) {
            for (k, &to) in paths.to[i].iter().enumerate().filter(|(_, to)| **to != NONE) {
                back[to as usize].push((i as u32, COST[k]));
            }
        }
        let mut cost = vec![u32::MAX; n];
        let mut todo = BinaryHeap::new();
        for i in (0..n).filter(|&i| !scary(i) && goal(paths.spots[i].0 as f32, paths.spots[i].1 as f32)) {
            cost[i] = 0;
            todo.push(Reverse((0, i as u32)));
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
        let route = Route { paths, cost, leap: None, until: war.now + max as u64 + 2000 };
        route.here(war).filter(|&i| (1..=max).contains(&route.cost[i])).map(|_| route)
    }

    /// O lugar em que ele está, com um pixel de folga.
    fn here(&self, war: &War) -> Option<usize> {
        let me = war.acting();
        let (x, y) = (me.x.round() as i32, me.y.round() as i32);
        let near = [0, -1, 1].into_iter().flat_map(|dx| [0, -1, 1, -2, 2].map(|dy| self.paths.id(x + dx, y + dy)));
        near.into_iter().find(|n| *n != NONE).map(|n| n as usize)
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
        let after = |k: &usize| match self.paths.to[i][*k] {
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

