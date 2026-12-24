//! Clawd online na rede local: os PCs se acham sozinhos (avisos UDP na rede) e trocam o Clawd.
//! Só passam mensagens pequenas em JSON: quem está online, "meu Clawd está indo para a sua tela",
//! "seu Clawd está voltando", recadinhos. Nada de arquivos, tela ou controle do PC.
//!
//! As mensagens importantes (ida e volta do Clawd) têm confirmação e são reenviadas se se perderem.

use std::cell::Cell;
use std::collections::VecDeque;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::war;
use crate::warmap::{self, Map, Pane};
use crate::warnet::{self, Order};
use crate::duel::{self, Finish, FighterView, Input, Outcome, ShotView, Spark, Stage, View, Who};
use crate::ring::scenes::Scene;

/// Porta de todos os Clawds (precisa ser a mesma em todo mundo para se acharem).
pub const PORT: u16 = 47474;
const HELLO_EVERY_MS: u64 = 2500;
/// Sem notícia por esse tempo, o colega saiu (Wi-Fi às vezes perde alguns avisos seguidos).
pub const PEER_TIMEOUT_MS: u64 = 15_000;
const RETRY_MS: u64 = 300;
const RETRIES: u32 = 10;
const MAX_PACKET: usize = 2048;
const MAX_NAME: usize = 20;
const MAX_TEXT: usize = 80;
/// Recado digitado por alguém.
pub const MAX_NOTE: usize = 80;
/// Quantos "oi" por quadro na busca IP por IP (para não mandar tudo de uma vez).
const SEARCH_PER_POLL: usize = 24;
/// Quantos acontecimentos guardar para o relatório do teste de conexão.
const MAX_LOG: usize = 30;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub fn opposite(self) -> Side {
        match self {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
        }
    }
}

/// Como o Clawd saiu de uma tela (e vai entrar na outra): por qual lado, em que altura
/// (0 = topo, 1 = chão) e com que velocidade (pixels do sprite por ms, para não depender do tamanho).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    pub side: Side,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
}

/// Como o seu Clawd aparece na tela dos outros.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// Cor do corpo (0xffRRGGBB).
    pub color: u32,
    /// Tamanho do menu (2 = Pequeno … 5 = Enorme, 8 = Troll).
    pub size: u8,
    /// Qual bichinho (versões antigas não mandam: Clawd).
    pub kind: crate::sprite::Kind,
    /// Skin liberada nos duelos (versões antigas não mandam: nenhuma).
    pub skin: crate::sprite::Skin,
    /// Duelos vencidos contra colegas (para o título no placar).
    pub wins: u32,
    /// Com quem luta no duelo (versões antigas não mandam: o Clawd).
    pub fighter: Who,
}

/// Versão do duelo. A 2 tem rounds, combos, golpes especiais e defesa segurando para trás;
/// quem tem a 1 (ou não manda) não consegue duelar com a 2. A 3 tem lutadores diferentes, e os
/// golpes deles, que a 2 não saberia desenhar.
pub const DUEL_VERSION: u8 = 3;

/// Versão da Guerra de Clawds pela rede: os dois precisam da mesma. A 15 tem o Chefão em Dupla.
pub const WAR_VERSION: u8 = 15;

/// Convite para a guerra: o mapa e o sorteio dele (os dois PCs geram o mesmo terreno), as regras e
/// os nomes do time de quem chamou.
#[derive(Clone, Debug, PartialEq)]
pub struct WarOffer {
    pub map: Map,
    pub seed: u64,
    pub rules: war::Rules,
    pub names: Vec<String>,
    /// No mapa "Sua tela": o lugar e o tamanho das janelas de quem chamou, e mais nada.
    pub panes: Vec<Pane>,
    /// Chefão em Dupla: contra quem e em que dificuldade. Os dois times jogam do mesmo lado.
    pub boss: Option<(war::Kind, war::Level)>,
}

/// O chefe do convite. De fora: o convite é de uma guerra comum; de dentro: não existe esse chefe.
fn boss_from(v: &Value) -> Option<Option<(war::Kind, war::Level)>> {
    let Some(b) = v.get("b") else { return Some(None) };
    let level = [war::Level::Easy, war::Level::Normal, war::Level::Hard].get(usize::try_from(b.get(1)?.as_u64()?).ok()?).copied()?;
    Some(Some((war::Kind::from_code(b.get(0)?.as_u64()?)?, level)))
}

fn panes_from(v: &Value) -> Vec<Pane> {
    let list = v.get("wn").and_then(Value::as_array);
    let one = |p: &Value| serde_json::from_value::<Pane>(p.clone()).ok().map(warmap::desk::fit);
    list.map(|l| l.iter().take(warmap::desk::MOST).filter_map(one).collect()).unwrap_or_default()
}

fn rules_from(v: &Value) -> war::Rules {
    let picks = v.get("r").and_then(Value::as_array);
    war::Rules::from_picks(picks.into_iter().flatten().map(|n| n.as_u64().unwrap_or(u64::MAX)))
}

fn names_from(v: &Value) -> Vec<String> {
    let list = v.get("nm").and_then(Value::as_array);
    list.map(|l| l.iter().take(war::MAX_TEAM).map(|n| clean(n.as_str().unwrap_or(""), war::MAX_NAME)).collect()).unwrap_or_default()
}

#[derive(Clone, Debug, PartialEq)]
pub enum Msg {
    /// `hosting`: de quem são os Clawds visitando este PC agora (versões antigas não mandam).
    Hi { id: u64, name: String, hosting: Option<Vec<u64>> },
    /// `note`: recado que o Clawd leva junto.
    /// `look`: cor e tamanho (versões antigas não mandam).
    /// `battle`: veio desafiar para uma batalha.
    Throw { id: u64, seq: u64, name: String, flight: Flight, note: Option<String>, look: Option<Look>, battle: bool },
    /// `won`: resultado da batalha lá (se teve).
    Back { id: u64, seq: u64, flight: Flight, pets: u32, whips: u32, throws: u32, won: Option<bool> },
    Say { id: u64, text: String },
    /// Recado direto (o seu Clawd não pôde levar), com confirmação.
    Note { id: u64, seq: u64, text: String },
    Recall { id: u64 },
    Ack { id: u64, seq: u64 },
    Bye { id: u64 },
    /// Convite para um duelo (os dois controlam o seu Clawd pelo teclado).
    /// `rounds`: 1, 3 ou 5. `v`: versão do duelo de quem mandou.
    DuelAsk { id: u64, seq: u64, name: String, look: Option<Look>, rounds: u8, v: u8 },
    DuelReply { id: u64, seq: u64, accept: bool, look: Option<Look>, v: u8 },
    /// Saiu do duelo (desistiu, fechou, pausou).
    DuelQuit { id: u64, seq: u64 },
    /// Teclas de quem foi convidado, várias vezes por segundo (sem confirmação; `n` só cresce).
    DuelInput { id: u64, n: u32, input: Input },
    /// A luta como está agora, de quem convidou para o outro (sem confirmação).
    DuelState { id: u64, n: u32, view: View },
    /// Placar para o ranking da equipe e, se estiver duelando como anfitrião, contra quem.
    Board { id: u64, board: Board, duel: Option<(u64, u64)> },
    /// Quero assistir ao seu duelo (repete enquanto assiste).
    Watch { id: u64 },
    /// Quem está lutando (para quem assiste): nomes e visual.
    DuelInfo { id: u64, names: [String; 2], looks: [Option<Look>; 2] },
    /// Convite para a Guerra de Clawds, a resposta (com o monitor de quem aceita) e a desistência.
    WarAsk { id: u64, seq: u64, name: String, look: Option<Look>, v: u8, offer: WarOffer },
    WarReply { id: u64, seq: u64, accept: bool, look: Option<Look>, v: u8, names: Vec<String> },
    WarQuit { id: u64, seq: u64 },
    /// Teclas e janelas de quem aceitou; o jogo como está, de quem convidou (sem confirmação).
    WarOrder { id: u64, n: u32, order: Order },
    WarState { id: u64, n: u32, state: Value },
    /// "Está aí?" e a resposta, para medir a conexão (versões antigas não respondem).
    Ping { id: u64, n: u32 },
    Pong { id: u64, n: u32 },
}

/// Recordes de cada um, para o ranking da equipe.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Board {
    pub wins: u32,
    pub juggle: u32,
    pub hoop: u32,
    pub duo: u32,
    pub titles: u32,
    /// Guerras contra colegas: ganhas e perdidas.
    pub war_wins: u32,
    pub war_losses: u32,
    /// Melhor placar no mapa do dia, e de que dia (AAAAMMDD).
    pub daily: u32,
    pub daily_day: u32,
}

/// Nome que dá para mostrar: sem caracteres de controle, curto.
pub fn clean(s: &str, max: usize) -> String {
    s.chars().filter(|c| !c.is_control()).take(max).collect::<String>().trim().to_string()
}

fn look_into(v: &mut Value, look: &Option<Look>) {
    if let Some(l) = look {
        v["color"] = json!(l.color & 0xff_ffff);
        v["size"] = json!(l.size);
        if l.kind != crate::sprite::Kind::Clawd {
            v["pet"] = json!(l.kind.id());
        }
        if l.skin != crate::sprite::Skin::None {
            v["skin"] = json!(l.skin.id());
        }
        if l.wins > 0 {
            v["wins"] = json!(l.wins);
        }
        if l.fighter != Who::Clawd {
            v["ft"] = json!(l.fighter.id());
        }
    }
}

fn look_from(v: &Value) -> Option<Look> {
    v.get("color").and_then(Value::as_u64).map(|c| Look {
        color: 0xff00_0000 | (c as u32 & 0xff_ffff),
        size: v.get("size").and_then(Value::as_u64).unwrap_or(3).clamp(2, 8) as u8,
        kind: crate::sprite::Kind::from_id(v.get("pet").and_then(Value::as_str).unwrap_or("")),
        skin: crate::sprite::Skin::from_id(v.get("skin").and_then(Value::as_str).unwrap_or("")),
        wins: v.get("wins").and_then(Value::as_u64).unwrap_or(0).min(1_000_000) as u32,
        fighter: Who::from_id(v.get("ft").and_then(Value::as_str).unwrap_or("")),
    })
}

/// Número curto para a rede (duas casas bastam).
fn short(x: f32) -> Value {
    json!((x as f64 * 100.0).round() / 100.0)
}

fn stage_code(s: Stage) -> u8 {
    match s {
        Stage::Countdown => 0,
        Stage::Fight => 1,
        Stage::End => 2,
        Stage::Over => 3,
        Stage::RoundEnd => 4,
    }
}

fn view_json(view: &View) -> Value {
    let f = |f: &FighterView| {
        json!([short(f.x), short(f.y), f.facing, duel::action_code(f.action), f.t.min(60_000), short(f.hp), short(f.meter), f.say_n, f.say, f.hits, f.wins])
    };
    let outcome = match view.outcome {
        None => -1,
        Some(Outcome::Winner(w)) => w as i64,
        Some(Outcome::Draw) => 2,
    };
    let finish = match view.finish {
        None => -1,
        Some(Finish::Ko) => 0,
        Some(Finish::Perfect) => 1,
        Some(Finish::Time) => 2,
    };
    let mut v = json!({
        "st": stage_code(view.stage),
        "s": view.secs,
        "o": outcome,
        "f": [f(&view.fighters[0]), f(&view.fighters[1])],
        "rd": [view.round, view.need, view.stage_t.min(60_000), finish],
    });
    // quem luta e onde: só quando não é o Clawd no ringue de sempre
    let cast = [view.fighters[0].who.code(), view.fighters[1].who.code(), view.scene.code()];
    if cast != [0; 3] {
        v["w"] = json!(cast);
    }
    if !view.shots.is_empty() {
        v["b"] = json!(view.shots.iter().map(|s| json!([short(s.x), s.dir, s.owner, duel::shot_code(s.kind), short(s.y)])).collect::<Vec<_>>());
    }
    if let Some(sp) = view.spark {
        v["sp"] = json!([short(sp.x), short(sp.y), sp.kind, sp.age]);
    }
    if view.shake != 0.0 {
        v["k"] = short(view.shake);
    }
    if let Some(w) = view.flash {
        v["fl"] = json!(w);
    }
    v
}

fn view_from(v: &Value) -> Option<View> {
    let cast = |i: usize| v.get("w").and_then(|w| w.get(i)).and_then(Value::as_u64).unwrap_or(0);
    let fighter = |a: &Value, i: usize| -> Option<FighterView> {
        let a = a.as_array()?;
        let num = |i: usize| a.get(i).and_then(Value::as_f64).filter(|n| n.is_finite());
        Some(FighterView {
            who: Who::from_code(cast(i)),
            x: (num(0)? as f32).clamp(0.0, duel::ARENA_W),
            y: (num(1)? as f32).clamp(0.0, 400.0),
            facing: if num(2)? < 0.0 { -1 } else { 1 },
            action: duel::action_from(a.get(3)?.as_u64()?),
            t: num(4)?.clamp(0.0, 60_000.0) as u64,
            hp: (num(5)? as f32).clamp(0.0, 1.0),
            meter: (num(6)? as f32).clamp(0.0, duel::MAX_METER),
            say_n: a.get(7)?.as_u64()? as u32,
            say: clean(a.get(8)?.as_str()?, MAX_TEXT),
            hits: num(9).unwrap_or(0.0).clamp(0.0, 99.0) as u8,
            wins: num(10).unwrap_or(0.0).clamp(0.0, 9.0) as u8,
        })
    };
    let f = v.get("f")?.as_array()?;
    let rd = |i: usize| v.get("rd").and_then(|r| r.get(i)).and_then(Value::as_i64);
    let shots = v
        .get("b")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .take(2)
                .filter_map(|s| {
                    let kind = duel::shot_from(s.get(3).and_then(Value::as_u64).unwrap_or(0));
                    Some(ShotView {
                        kind,
                        y: s.get(4).and_then(Value::as_f64).map_or(kind.height(), |y| (y as f32).clamp(0.0, 200.0)),
                        x: (s.get(0)?.as_f64()? as f32).clamp(-10.0, duel::ARENA_W + 10.0),
                        dir: if s.get(1)?.as_i64()? < 0 { -1 } else { 1 },
                        owner: (s.get(2)?.as_u64()? as usize).min(1),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let spark = v.get("sp").and_then(|s| {
        Some(Spark {
            x: (s.get(0)?.as_f64()? as f32).clamp(-10.0, duel::ARENA_W + 10.0),
            y: (s.get(1)?.as_f64()? as f32).clamp(0.0, 200.0),
            kind: s.get(2)?.as_u64()?.min(3) as u8,
            age: s.get(3)?.as_u64()?.min(1000),
        })
    });
    Some(View {
        scene: Scene::from_code(cast(2)),
        stage: match v.get("st")?.as_u64()? {
            0 => Stage::Countdown,
            1 => Stage::Fight,
            2 => Stage::End,
            4 => Stage::RoundEnd,
            _ => Stage::Over,
        },
        secs: v.get("s")?.as_u64()?.min(999) as u32,
        outcome: match v.get("o")?.as_i64()? {
            0 => Some(Outcome::Winner(0)),
            1 => Some(Outcome::Winner(1)),
            2 => Some(Outcome::Draw),
            _ => None,
        },
        fighters: [fighter(f.first()?, 0)?, fighter(f.get(1)?, 1)?],
        round: rd(0).unwrap_or(1).clamp(1, 9) as u8,
        need: rd(1).unwrap_or(1).clamp(1, 5) as u8,
        stage_t: rd(2).unwrap_or(0).clamp(0, 60_000) as u64,
        finish: match rd(3) {
            Some(0) => Some(Finish::Ko),
            Some(1) => Some(Finish::Perfect),
            Some(2) => Some(Finish::Time),
            _ => None,
        },
        shots,
        spark,
        shake: v.get("k").and_then(Value::as_f64).unwrap_or(0.0).clamp(-4.0, 4.0) as f32,
        flash: v.get("fl").and_then(Value::as_u64).map(|w| (w as usize).min(1)),
    })
}

fn input_json(i: &Input) -> Value {
    // (o bit 4 era a defesa da versão 1)
    let keys = i.left as u8 | (i.right as u8) << 1 | (i.down as u8) << 3;
    json!({ "k": keys, "tp": i.taps })
}

fn input_from(v: &Value) -> Option<Input> {
    let keys = v.get("k")?.as_u64()?;
    let tp = v.get("tp")?.as_array()?;
    let mut taps = [0u8; duel::BUTTONS];
    for (slot, x) in taps.iter_mut().zip(tp.iter()) {
        *slot = (x.as_u64()? & 0xff) as u8;
    }
    Some(Input { left: keys & 1 != 0, right: keys & 2 != 0, down: keys & 8 != 0, taps })
}

fn flight_json(f: &Flight) -> Value {
    json!({ "side": if f.side == Side::Left { "l" } else { "r" }, "y": f.y, "vx": f.vx, "vy": f.vy })
}

fn flight_from(v: &Value) -> Option<Flight> {
    let num = |k: &str| v.get(k).and_then(Value::as_f64).map(|n| n as f32).filter(|n| n.is_finite());
    Some(Flight {
        side: match v.get("side")?.as_str()? {
            "l" => Side::Left,
            "r" => Side::Right,
            _ => return None,
        },
        y: num("y")?.clamp(0.0, 1.0),
        vx: num("vx")?.clamp(-3.0, 3.0),
        vy: num("vy")?.clamp(-3.0, 3.0),
    })
}

pub fn encode(m: &Msg) -> String {
    let id_str = |id: &u64| id.to_string();
    let v = match m {
        Msg::Hi { id, name, hosting } => {
            let mut v = json!({ "t": "hi", "v": 1, "id": id_str(id), "name": name });
            if let Some(list) = hosting {
                v["g"] = json!(list.iter().map(id_str).collect::<Vec<_>>());
            }
            v
        }
        Msg::Throw { id, seq, name, flight, note, look, battle } => {
            let mut v = json!({ "t": "throw", "id": id_str(id), "seq": seq, "name": name, "f": flight_json(flight) });
            if *battle {
                v["battle"] = json!(true);
            }
            look_into(&mut v, look);
            if let Some(n) = note {
                v["note"] = json!(n);
            }
            v
        }
        Msg::Back { id, seq, flight, pets, whips, throws, won } => {
            let mut v = json!({ "t": "back", "id": id_str(id), "seq": seq, "f": flight_json(flight), "pets": pets, "whips": whips, "throws": throws });
            if let Some(w) = won {
                v["won"] = json!(w);
            }
            v
        }
        Msg::Say { id, text } => json!({ "t": "say", "id": id_str(id), "text": text }),
        Msg::Note { id, seq, text } => json!({ "t": "note", "id": id_str(id), "seq": seq, "text": text }),
        Msg::Recall { id } => json!({ "t": "recall", "id": id_str(id) }),
        Msg::Ack { id, seq } => json!({ "t": "ack", "id": id_str(id), "seq": seq }),
        Msg::Bye { id } => json!({ "t": "bye", "id": id_str(id) }),
        Msg::DuelAsk { id, seq, name, look, rounds, v: ver } => {
            let mut v = json!({ "t": "duel", "id": id_str(id), "seq": seq, "name": name, "r": rounds, "v": ver });
            look_into(&mut v, look);
            v
        }
        Msg::DuelReply { id, seq, accept, look, v: ver } => {
            let mut v = json!({ "t": "duel-reply", "id": id_str(id), "seq": seq, "ok": accept, "v": ver });
            look_into(&mut v, look);
            v
        }
        Msg::DuelQuit { id, seq } => json!({ "t": "duel-quit", "id": id_str(id), "seq": seq }),
        Msg::DuelInput { id, n, input } => {
            let mut v = input_json(input);
            v["t"] = json!("di");
            v["id"] = json!(id_str(id));
            v["n"] = json!(n);
            v
        }
        Msg::DuelState { id, n, view } => {
            let mut v = view_json(view);
            v["t"] = json!("ds");
            v["id"] = json!(id_str(id));
            v["n"] = json!(n);
            v
        }
        Msg::WarAsk { id, seq, name, look, v: ver, offer: o } => {
            let mut v = json!({ "t": "war", "id": id_str(id), "seq": seq, "name": name, "v": ver, "m": o.map.code(), "s": id_str(&o.seed), "r": o.rules.picks(), "nm": o.names, "wn": o.panes });
            if let Some((kind, level)) = o.boss {
                v["b"] = json!([kind.code(), level as u8]);
            }
            look_into(&mut v, look);
            v
        }
        Msg::WarReply { id, seq, accept, look, v: ver, names } => {
            let mut v = json!({ "nm": names, "t": "war-reply", "id": id_str(id), "seq": seq, "ok": accept, "v": ver });
            look_into(&mut v, look);
            v
        }
        Msg::WarQuit { id, seq } => json!({ "t": "war-quit", "id": id_str(id), "seq": seq }),
        Msg::WarOrder { id, n, order } => json!({ "t": "wo", "id": id_str(id), "n": n, "o": warnet::order_json(order) }),
        Msg::WarState { id, n, state } => json!({ "t": "ws", "id": id_str(id), "n": n, "g": state }),
        Msg::Board { id, board: b, duel } => {
            let mut v = json!({ "t": "board", "id": id_str(id), "s": [b.wins, b.juggle, b.hoop, b.duo, b.titles, b.war_wins, b.war_losses, 0, 0, b.daily, b.daily_day, WAR_VERSION] });
            if let Some((x, y)) = duel {
                v["d"] = json!([id_str(x), id_str(y)]);
            }
            v
        }
        Msg::Watch { id } => json!({ "t": "watch", "id": id_str(id) }),
        Msg::DuelInfo { id, names, looks } => {
            let mut a = json!({ "name": names[0] });
            let mut b = json!({ "name": names[1] });
            look_into(&mut a, &looks[0]);
            look_into(&mut b, &looks[1]);
            json!({ "t": "duel-info", "id": id_str(id), "a": a, "b": b })
        }
        Msg::Ping { id, n } => json!({ "t": "ping", "id": id_str(id), "n": n }),
        Msg::Pong { id, n } => json!({ "t": "pong", "id": id_str(id), "n": n }),
    };
    v.to_string()
}

pub fn decode(bytes: &[u8]) -> Option<Msg> {
    if bytes.len() > MAX_PACKET {
        return None;
    }
    let v: Value = serde_json::from_slice(bytes).ok()?;
    let id: u64 = v.get("id")?.as_str()?.parse().ok()?;
    let seq = || v.get("seq").and_then(Value::as_u64);
    let text = |k: &str, max: usize| v.get(k).and_then(Value::as_str).map(|s| clean(s, max));
    let count = |k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0).min(999) as u32;
    Some(match v.get("t")?.as_str()? {
        "hi" => Msg::Hi {
            id,
            name: text("name", MAX_NAME).filter(|n| !n.is_empty())?,
            hosting: v.get("g").and_then(Value::as_array).map(|a| a.iter().take(16).filter_map(|x| x.as_str()?.parse().ok()).collect()),
        },
        "throw" => Msg::Throw {
            id,
            seq: seq()?,
            name: text("name", MAX_NAME)?,
            flight: flight_from(v.get("f")?)?,
            note: text("note", MAX_NOTE).filter(|t| !t.is_empty()),
            look: look_from(&v),
            battle: v.get("battle").and_then(Value::as_bool).unwrap_or(false),
        },
        "back" => Msg::Back {
            id,
            seq: seq()?,
            flight: flight_from(v.get("f")?)?,
            pets: count("pets"),
            whips: count("whips"),
            throws: count("throws"),
            won: v.get("won").and_then(Value::as_bool),
        },
        "say" => Msg::Say { id, text: text("text", MAX_TEXT).filter(|t| !t.is_empty())? },
        "note" => Msg::Note { id, seq: seq()?, text: text("text", MAX_NOTE).filter(|t| !t.is_empty())? },
        "recall" => Msg::Recall { id },
        "ack" => Msg::Ack { id, seq: seq()? },
        "bye" => Msg::Bye { id },
        "duel" => Msg::DuelAsk {
            id,
            seq: seq()?,
            name: text("name", MAX_NAME)?,
            look: look_from(&v),
            rounds: duel::Rules::new(v.get("r").and_then(Value::as_u64).unwrap_or(1).min(9) as u8).rounds,
            v: version(&v),
        },
        "duel-reply" => Msg::DuelReply { id, seq: seq()?, accept: v.get("ok")?.as_bool()?, look: look_from(&v), v: version(&v) },
        "duel-quit" => Msg::DuelQuit { id, seq: seq()? },
        "war" => {
            // (chefe que não existe aqui: ou é lixo, ou é de uma versão mais nova, que recebe o aviso de atualizar)
            let boss = match boss_from(&v) {
                None if version(&v) == WAR_VERSION => return None,
                b => b.flatten(),
            };
            // cada chefe tem o mapa dele, diga o convite o que disser
            let map = boss.map_or(Map::from_code(v.get("m")?.as_u64()?)?, |(kind, _)| kind.map());
            Msg::WarAsk {
                id,
                seq: seq()?,
                name: text("name", MAX_NAME)?,
                look: look_from(&v),
                v: version(&v),
                offer: WarOffer { map, seed: v.get("s")?.as_str()?.parse().ok()?, rules: rules_from(&v), names: names_from(&v), panes: panes_from(&v), boss },
            }
        }
        "war-reply" => {
            let accept = v.get("ok")?.as_bool()?;
            Msg::WarReply { id, seq: seq()?, accept, look: look_from(&v), v: version(&v), names: names_from(&v) }
        }
        "war-quit" => Msg::WarQuit { id, seq: seq()? },
        "wo" => Msg::WarOrder { id, n: v.get("n")?.as_u64()? as u32, order: warnet::order_from(v.get("o")?)? },
        "ws" => Msg::WarState { id, n: v.get("n")?.as_u64()? as u32, state: v.get("g")?.clone() },
        "di" => Msg::DuelInput { id, n: v.get("n")?.as_u64()? as u32, input: input_from(&v)? },
        "ds" => Msg::DuelState { id, n: v.get("n")?.as_u64()? as u32, view: view_from(&v)? },
        "board" => {
            let s = v.get("s")?.as_array()?;
            let n = |i: usize| s.get(i).and_then(Value::as_u64).unwrap_or(0).min(99_999_999) as u32;
            let duel = v.get("d").and_then(Value::as_array).and_then(|d| Some((d.first()?.as_str()?.parse().ok()?, d.get(1)?.as_str()?.parse().ok()?)));
            // o placar do mapa do dia só vale entre quem joga com as mesmas regras
            let same = n(11) == u32::from(WAR_VERSION);
            let day = |i: usize| if same { n(i) } else { 0 };
            Msg::Board { id, board: Board { wins: n(0), juggle: n(1), hoop: n(2), duo: n(3), titles: n(4), war_wins: n(5), war_losses: n(6), daily: day(9), daily_day: day(10) }, duel }
        }
        "watch" => Msg::Watch { id },
        "duel-info" => {
            let side = |k: &str| -> Option<(String, Option<Look>)> {
                let x = v.get(k)?;
                Some((clean(x.get("name")?.as_str()?, MAX_NAME), look_from(x)))
            };
            let (a, la) = side("a")?;
            let (b, lb) = side("b")?;
            Msg::DuelInfo { id, names: [a, b], looks: [la, lb] }
        }
        "ping" => Msg::Ping { id, n: v.get("n")?.as_u64()? as u32 },
        "pong" => Msg::Pong { id, n: v.get("n")?.as_u64()? as u32 },
        _ => return None,
    })
}

/// Versão do duelo de quem mandou (as antigas não mandam: 1).
fn version(v: &Value) -> u8 {
    v.get("v").and_then(Value::as_u64).unwrap_or(1).min(255) as u8
}

/// O que o seu Clawd conta quando volta da casa do colega.
pub fn trip_line(name: &str, pets: u32, whips: u32) -> String {
    let plural = |n: u32, one: &str, many: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {many}") };
    match (pets, whips) {
        (0, 0) => format!("voltei! {name} mandou um oi"),
        (p, 0) => format!("{name} me deu {}!", plural(p, "carinho", "carinhos")),
        (0, w) => format!("{name} me deu {}… ai", plural(w, "chicotada", "chicotadas")),
        (p, w) => format!("{} e {} de {name}", plural(p, "carinho", "carinhos"), plural(w, "chicotada", "chicotadas")),
    }
}


#[derive(Clone, Debug, PartialEq)]
pub struct Peer {
    pub id: u64,
    pub name: String,
    pub addr: SocketAddr,
    last_seen: u64,
    /// De quem são os Clawds visitando esse colega (pelo último "oi"), e quando chegou.
    pub hosting: Option<Vec<u64>>,
    pub hosting_at: u64,
    /// Recordes (para o ranking) e o duelo que está rodando lá (anfitrião, convidado).
    pub board: Option<Board>,
    pub duel: Option<(u64, u64)>,
    pub link: Link,
}

/// Como está a conexão com um colega, medida pelos pings do próprio Clawd.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Link {
    /// Tempo médio de ida e volta (inclui a espera até o outro Clawd olhar a rede).
    pub ms: Option<u32>,
    /// Ping esperando resposta: número e quando saiu.
    waiting: Option<(u32, Instant)>,
    /// Últimos pings, um bit cada (1 = se perdeu), e quantos valem.
    lost: u32,
    count: u32,
}

impl Link {
    const KEEP: u32 = 20;

    fn result(&mut self, lost: bool) {
        self.lost = (self.lost << 1 | u32::from(lost)) & ((1 << Self::KEEP) - 1);
        self.count = (self.count + 1).min(Self::KEEP);
    }

    fn sent(&mut self, n: u32) {
        // quem nunca respondeu é de uma versão antiga: não conta como perda
        if self.waiting.is_some() && self.ms.is_some() {
            self.result(true);
        }
        self.waiting = Some((n, Instant::now()));
    }

    fn answered(&mut self, n: u32) {
        let Some((_, at)) = self.waiting.take_if(|w| w.0 == n) else { return };
        let ms = at.elapsed().as_millis().min(60_000) as u32;
        self.ms = Some(self.ms.map_or(ms, |old| (old * 3 + ms) / 4));
        self.result(false);
    }

    /// Quanto se perde, em % (só depois de alguns pings).
    pub fn lost_percent(&self) -> u32 {
        if self.count < 5 {
            0
        } else {
            self.lost.count_ones() * 100 / self.count
        }
    }

    /// "12 ms" ou "12 ms, perde 20%"; vazio enquanto não mediu.
    pub fn label(&self) -> String {
        match (self.ms, self.lost_percent()) {
            (None, _) => String::new(),
            (Some(ms), 0) => format!("{ms} ms"),
            (Some(ms), lost) => format!("{ms} ms, perde {lost}%"),
        }
    }
}

/// Números da rede, para o teste de conexão.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Health {
    pub sent: u32,
    /// Mensagens de outros Clawds que chegaram.
    pub heard: u32,
    pub failed: u32,
    /// Último erro do sistema ao enviar.
    pub send_error: Option<i32>,
}

/// O que um PC respondeu quando perguntamos direto se tem um Clawd lá.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Probe {
    /// Respondeu, em tantos ms.
    Answer(u32),
    /// O PC avisou que não tem ninguém nessa porta (Clawd fechado ou offline).
    Refused,
    /// Nada voltou.
    Silent,
}

/// Pergunta direto a `addr` se tem um Clawd (espera até uns 2 segundos; use fora da janela).
pub fn probe(addr: SocketAddr, id: u64) -> Probe {
    const TRIES: u32 = 3;
    let open = || -> io::Result<UdpSocket> {
        let s = UdpSocket::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0))?;
        s.connect(addr)?;
        s.set_read_timeout(Some(Duration::from_millis(700)))?;
        Ok(s)
    };
    let Ok(sock) = open() else { return Probe::Silent };
    let mut buf = [0u8; 256];
    for n in 0..TRIES {
        let start = Instant::now();
        let sent = sock.send(encode(&Msg::Ping { id, n }).as_bytes());
        let got = sent.and_then(|_| sock.recv(&mut buf));
        match got {
            Ok(len) if matches!(decode(&buf[..len]), Some(Msg::Pong { .. })) => return Probe::Answer(start.elapsed().as_millis() as u32),
            Err(e) if matches!(e.kind(), io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionRefused) => return Probe::Refused,
            _ => {}
        }
    }
    Probe::Silent
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Throw,
    Back,
    Note,
    Duel,
    War,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    PeerUp(Peer),
    PeerDown(Peer),
    /// O Clawd de um colega chegou na sua tela.
    Arrive { from: Peer, name: String, flight: Flight, note: Option<String>, look: Option<Look>, battle: bool },
    /// O seu Clawd voltou da tela de um colega.
    Returned { from: Peer, flight: Flight, pets: u32, whips: u32, throws: u32, won: Option<bool> },
    Say { from: Peer, text: String },
    /// Recado de um colega.
    Note { from: Peer, text: String },
    /// O dono quer o Clawd de volta.
    Recall { from: Peer },
    /// Ninguém confirmou o recebimento.
    Undelivered { kind: Kind, to: u64 },
    DuelAsk { from: Peer, look: Option<Look>, rounds: u8, v: u8 },
    DuelReply { from: Peer, accept: bool, look: Option<Look>, v: u8 },
    DuelQuit { from: Peer },
    WarAsk { from: Peer, look: Option<Look>, v: u8, offer: WarOffer },
    WarReply { from: Peer, accept: bool, look: Option<Look>, v: u8, names: Vec<String> },
    WarQuit { from: Peer },
    WarOrder { from: Peer, n: u32, order: Order },
    WarState { from: Peer, n: u32, state: Value },
    DuelInput { from: Peer, n: u32, input: Input },
    DuelState { from: Peer, n: u32, view: View },
    /// Um colega quer assistir ao seu duelo.
    Watch { from: Peer },
    /// Quem está lutando no duelo que você assiste.
    DuelInfo { from: Peer, names: [String; 2], looks: [Option<Look>; 2] },
}

struct Pending {
    to: u64,
    addr: SocketAddr,
    seq: u64,
    kind: Kind,
    payload: String,
    next_at: u64,
    tries: u32,
}

pub struct Lan {
    sock: UdpSocket,
    pub id: u64,
    pub name: String,
    port: u16,
    peers: Vec<Peer>,
    manual: Vec<SocketAddr>,
    /// Endereços de aviso da rede (o da rede toda, 255.255.255.255, mais os de cada placa).
    pub broadcasts: Vec<SocketAddr>,
    /// Donos dos Clawds visitando este PC agora (vai em cada "oi").
    pub hosting: Vec<u64>,
    /// Colegas que sumiram há pouco: ainda dá para devolver o Clawd deles.
    gone: Vec<Peer>,
    /// Cor e tamanho que vão junto quando o Clawd é arremessado.
    pub look: Look,
    seq: u64,
    pending: Vec<Pending>,
    seen: Vec<(u64, u64)>,
    hello_at: u64,
    /// Seus recordes e o duelo que você está hospedando (vão junto com o "oi").
    pub board: Board,
    pub dueling: Option<(u64, u64)>,
    health: Cell<Health>,
    /// Entradas, saídas e falhas, com a hora.
    log: VecDeque<(u64, String)>,
    /// Endereços que faltam na busca IP por IP.
    searching: VecDeque<SocketAddr>,
    ping_n: u32,
}

impl Lan {
    pub fn open(id: u64, name: &str, port: u16) -> io::Result<Lan> {
        let sock = UdpSocket::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), port))?;
        sock.set_nonblocking(true)?;
        sock.set_broadcast(true)?;
        Ok(Lan {
            sock,
            id,
            name: clean(name, MAX_NAME),
            port,
            peers: Vec::new(),
            manual: Vec::new(),
            broadcasts: vec![SocketAddr::new(IpAddr::V4(Ipv4Addr::BROADCAST), port)],
            look: Look { color: crate::sprite::ORANGE, size: 3, kind: crate::sprite::Kind::Clawd, skin: crate::sprite::Skin::None, wins: 0, fighter: Who::Clawd },
            hosting: Vec::new(),
            gone: Vec::new(),
            seq: 0,
            pending: Vec::new(),
            seen: Vec::new(),
            hello_at: 0,
            board: Board::default(),
            dueling: None,
            health: Cell::new(Health::default()),
            log: VecDeque::new(),
            searching: VecDeque::new(),
            ping_n: 0,
        })
    }

    pub fn peers(&self) -> &[Peer] {
        &self.peers
    }

    pub fn peer(&self, id: u64) -> Option<&Peer> {
        self.peers.iter().find(|p| p.id == id)
    }

    /// "Conectar por IP": avisa esse PC direto (para redes que bloqueiam os avisos gerais).
    pub fn add_manual(&mut self, ip: IpAddr) {
        let addr = SocketAddr::new(ip, self.port);
        if !self.manual.contains(&addr) {
            self.manual.push(addr);
        }
        self.hello_at = 0;
    }

    pub fn set_name(&mut self, name: &str) {
        self.name = clean(name, MAX_NAME);
        self.hello_at = 0;
    }

    fn send_to(&self, addr: SocketAddr, m: &Msg) {
        self.send_raw(addr, encode(m).as_bytes());
    }

    fn send_raw(&self, addr: SocketAddr, bytes: &[u8]) {
        let mut h = self.health.get();
        match self.sock.send_to(bytes, addr) {
            Ok(_) => h.sent = h.sent.wrapping_add(1),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
            Err(e) => {
                h.failed = h.failed.wrapping_add(1);
                h.send_error = e.raw_os_error();
            }
        }
        self.health.set(h);
    }

    pub fn health(&self) -> Health {
        self.health.get()
    }

    fn note(&mut self, now: u64, line: String) {
        if self.log.len() >= MAX_LOG {
            self.log.pop_front();
        }
        self.log.push_back((now, line));
    }

    /// O que aconteceu na rede ("há 12 s: Ana entrou"), do mais antigo para o mais novo.
    pub fn history(&self, now: u64) -> Vec<String> {
        self.log
            .iter()
            .map(|(at, line)| match now.saturating_sub(*at) / 1000 {
                s @ 0..=119 => format!("há {s} s: {line}"),
                s => format!("há {} min: {line}", s / 60),
            })
            .collect()
    }

    /// Procura colegas nesses IPs um por um, para redes que não entregam os avisos gerais.
    pub fn search(&mut self, ips: impl IntoIterator<Item = Ipv4Addr>) {
        let port = self.port;
        self.searching = ips.into_iter().map(|ip| SocketAddr::new(IpAddr::V4(ip), port)).collect();
        self.hello_at = 0;
    }

    /// "Oi" com a lista de visitantes daqui.
    fn hello(&self) -> Msg {
        Msg::Hi { id: self.id, name: self.name.clone(), hosting: Some(self.hosting.clone()) }
    }

    /// Endereço de um colega, mesmo que ele tenha sumido há pouco (para devolver o Clawd dele).
    fn addr_of(&self, id: u64) -> Option<SocketAddr> {
        self.peers.iter().chain(self.gone.iter()).find(|p| p.id == id).map(|p| p.addr)
    }

    fn remember_gone(&mut self, list: &[Peer]) {
        for p in list {
            self.gone.retain(|g| g.id != p.id);
            self.gone.push(p.clone());
        }
        if self.gone.len() > 8 {
            let extra = self.gone.len() - 8;
            self.gone.drain(..extra);
        }
    }

    fn send_reliable(&mut self, to: u64, kind: Kind, make: impl FnOnce(u64) -> Msg, now: u64) -> bool {
        let Some(addr) = self.addr_of(to) else { return false };
        self.seq += 1;
        let seq = self.seq;
        let payload = encode(&make(seq));
        self.send_raw(addr, payload.as_bytes());
        self.pending.push(Pending { to, addr, seq, kind, payload, next_at: now + RETRY_MS, tries: 1 });
        true
    }

    /// Manda o seu Clawd para a tela do colega.
    pub fn send_throw(&mut self, to: u64, flight: Flight, note: Option<&str>, battle: bool, now: u64) -> bool {
        let (id, name) = (self.id, self.name.clone());
        let note = note.map(|n| clean(n, MAX_NOTE)).filter(|n| !n.is_empty());
        let look = Some(self.look);
        self.send_reliable(to, Kind::Throw, |seq| Msg::Throw { id, seq, name, flight, note, look, battle }, now)
    }

    /// Recado direto, sem o Clawd levar.
    pub fn send_note(&mut self, to: u64, text: &str, now: u64) -> bool {
        let (id, text) = (self.id, clean(text, MAX_NOTE));
        self.send_reliable(to, Kind::Note, |seq| Msg::Note { id, seq, text }, now)
    }

    /// IPs adicionados à mão.
    pub fn manual(&self) -> Vec<IpAddr> {
        self.manual.iter().map(|a| a.ip()).collect()
    }

    pub fn remove_manual(&mut self, ip: IpAddr) {
        self.manual.retain(|a| a.ip() != ip);
    }

    /// Devolve o Clawd do colega para ele.
    #[allow(clippy::too_many_arguments)]
    pub fn send_back(&mut self, to: u64, flight: Flight, pets: u32, whips: u32, throws: u32, won: Option<bool>, now: u64) -> bool {
        let id = self.id;
        self.send_reliable(to, Kind::Back, |seq| Msg::Back { id, seq, flight, pets, whips, throws, won }, now)
    }

    /// Chama o colega para um duelo.
    pub fn send_duel_ask(&mut self, to: u64, rounds: u8, now: u64) -> bool {
        let (id, name, look) = (self.id, self.name.clone(), Some(self.look));
        self.send_reliable(to, Kind::Duel, |seq| Msg::DuelAsk { id, seq, name, look, rounds, v: DUEL_VERSION }, now)
    }

    pub fn send_duel_reply(&mut self, to: u64, accept: bool, now: u64) -> bool {
        let (id, look) = (self.id, Some(self.look));
        self.send_reliable(to, Kind::Duel, |seq| Msg::DuelReply { id, seq, accept, look, v: DUEL_VERSION }, now)
    }

    pub fn send_duel_quit(&mut self, to: u64, now: u64) -> bool {
        let id = self.id;
        self.send_reliable(to, Kind::Duel, |seq| Msg::DuelQuit { id, seq }, now)
    }

    /// Chama o colega para a Guerra de Clawds.
    pub fn send_war_ask(&mut self, to: u64, offer: WarOffer, now: u64) -> bool {
        let (id, name, look) = (self.id, self.name.clone(), Some(self.look));
        self.send_reliable(to, Kind::War, |seq| Msg::WarAsk { id, seq, name, look, v: WAR_VERSION, offer }, now)
    }

    pub fn send_war_reply(&mut self, to: u64, accept: bool, names: Vec<String>, now: u64) -> bool {
        let (id, look) = (self.id, Some(self.look));
        self.send_reliable(to, Kind::War, |seq| Msg::WarReply { id, seq, accept, look, v: WAR_VERSION, names }, now)
    }

    pub fn send_war_quit(&mut self, to: u64, now: u64) -> bool {
        let id = self.id;
        self.send_reliable(to, Kind::War, |seq| Msg::WarQuit { id, seq }, now)
    }

    pub fn send_war_order(&self, to: u64, n: u32, order: Order) {
        if let Some(p) = self.peer(to) {
            self.send_to(p.addr, &Msg::WarOrder { id: self.id, n, order });
        }
    }

    pub fn send_war_state(&self, to: u64, n: u32, state: Value) {
        if let Some(p) = self.peer(to) {
            self.send_to(p.addr, &Msg::WarState { id: self.id, n, state });
        }
    }

    /// Teclas e quadros do duelo: vão direto, sem confirmação (o próximo já corrige).
    pub fn send_duel_input(&self, to: u64, n: u32, input: &Input) {
        if let Some(p) = self.peer(to) {
            self.send_to(p.addr, &Msg::DuelInput { id: self.id, n, input: *input });
        }
    }

    pub fn send_duel_state(&self, to: u64, n: u32, view: &View) {
        if let Some(p) = self.peer(to) {
            self.send_to(p.addr, &Msg::DuelState { id: self.id, n, view: view.clone() });
        }
    }

    /// Pede para assistir ao duelo de `to` (repita a cada 2 s enquanto assiste).
    pub fn watch(&self, to: u64) {
        if let Some(p) = self.peer(to) {
            self.send_to(p.addr, &Msg::Watch { id: self.id });
        }
    }

    pub fn send_duel_info(&self, to: u64, names: [String; 2], looks: [Option<Look>; 2]) {
        if let Some(p) = self.peer(to) {
            self.send_to(p.addr, &Msg::DuelInfo { id: self.id, names, looks });
        }
    }

    pub fn say(&self, to: u64, text: &str) {
        if let Some(p) = self.peer(to) {
            self.send_to(p.addr, &Msg::Say { id: self.id, text: clean(text, MAX_TEXT) });
        }
    }

    pub fn recall(&self, to: u64) {
        if let Some(addr) = self.addr_of(to) {
            self.send_to(addr, &Msg::Recall { id: self.id });
        }
    }

    /// Avisa todo mundo que está saindo.
    pub fn bye(&self) {
        let m = Msg::Bye { id: self.id };
        for p in &self.peers {
            self.send_to(p.addr, &m);
        }
    }

    /// Recebe o que chegou, manda os avisos e reenvios. Chame com frequência (a cada quadro).
    pub fn poll(&mut self, now: u64) -> Vec<Event> {
        let mut events = Vec::new();
        if now >= self.hello_at {
            self.hello_at = now + HELLO_EVERY_MS;
            let hi = self.hello();
            let mut targets: Vec<SocketAddr> = self.broadcasts.clone();
            targets.extend(self.manual.iter().copied());
            targets.extend(self.peers.iter().map(|p| p.addr));
            targets.dedup();
            for addr in targets {
                self.send_to(addr, &hi);
            }
            let board = Msg::Board { id: self.id, board: self.board, duel: self.dueling };
            for p in &self.peers {
                self.send_to(p.addr, &board);
            }
            self.ping_n = self.ping_n.wrapping_add(1);
            let ping = Msg::Ping { id: self.id, n: self.ping_n };
            for i in 0..self.peers.len() {
                self.peers[i].link.sent(self.ping_n);
                self.send_to(self.peers[i].addr, &ping);
            }
        }
        if !self.searching.is_empty() {
            let hi = self.hello();
            for _ in 0..SEARCH_PER_POLL {
                let Some(addr) = self.searching.pop_front() else { break };
                self.send_to(addr, &hi);
            }
        }

        let mut buf = [0u8; MAX_PACKET + 1];
        for _ in 0..64 {
            let (n, src) = match self.sock.recv_from(&mut buf) {
                Ok(got) => got,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                // No Windows, um envio para um PC sem Clawd volta como erro aqui (10054), e um pacote
                // grande demais também (10040): não são o fim da fila, continua lendo.
                Err(_) => continue,
            };
            let Some(msg) = decode(&buf[..n]) else { continue };
            self.handle(msg, src, now, &mut events);
        }

        let mut i = 0;
        while i < self.pending.len() {
            if now >= self.pending[i].next_at {
                if self.pending[i].tries >= RETRIES {
                    let p = self.pending.remove(i);
                    let what = match p.kind {
                        Kind::Throw => "o Clawd",
                        Kind::Back => "a volta do Clawd",
                        Kind::Note => "o recado",
                        Kind::Duel => "a mensagem do duelo",
                        Kind::War => "a mensagem da guerra",
                    };
                    self.note(now, format!("{} não confirmou {what} em {} tentativas", p.addr.ip(), p.tries));
                    events.push(Event::Undelivered { kind: p.kind, to: p.to });
                    continue;
                }
                self.send_raw(self.pending[i].addr, self.pending[i].payload.as_bytes());
                let p = &mut self.pending[i];
                p.tries += 1;
                p.next_at = now + RETRY_MS;
            }
            i += 1;
        }

        let (gone, alive): (Vec<Peer>, Vec<Peer>) = self.peers.drain(..).partition(|p| now.saturating_sub(p.last_seen) > PEER_TIMEOUT_MS);
        self.peers = alive;
        self.remember_gone(&gone);
        for p in &gone {
            self.note(now, format!("{} ({}) parou de responder", p.name, p.addr.ip()));
        }
        events.extend(gone.into_iter().map(Event::PeerDown));
        events
    }

    fn handle(&mut self, msg: Msg, src: SocketAddr, now: u64, events: &mut Vec<Event>) {
        let id = match &msg {
            Msg::Hi { id, .. }
            | Msg::Throw { id, .. }
            | Msg::Back { id, .. }
            | Msg::Say { id, .. }
            | Msg::Note { id, .. }
            | Msg::Recall { id }
            | Msg::Ack { id, .. }
            | Msg::Bye { id }
            | Msg::DuelAsk { id, .. }
            | Msg::DuelReply { id, .. }
            | Msg::DuelQuit { id, .. }
            | Msg::DuelInput { id, .. }
            | Msg::DuelState { id, .. }
            | Msg::WarAsk { id, .. }
            | Msg::WarReply { id, .. }
            | Msg::WarQuit { id, .. }
            | Msg::WarOrder { id, .. }
            | Msg::WarState { id, .. }
            | Msg::Board { id, .. }
            | Msg::Watch { id }
            | Msg::DuelInfo { id, .. }
            | Msg::Ping { id, .. }
            | Msg::Pong { id, .. } => *id,
        };
        if id == self.id {
            return;
        }
        let h = self.health.get_mut();
        h.heard = h.heard.wrapping_add(1);
        // Ping não apresenta ninguém: o teste de conexão pergunta de outra porta.
        if let Msg::Ping { n, .. } = msg {
            self.send_to(src, &Msg::Pong { id: self.id, n });
            return;
        }
        if let Msg::Pong { n, .. } = msg {
            if let Some(p) = self.peers.iter_mut().find(|p| p.id == id) {
                p.last_seen = now;
                p.link.answered(n);
            }
            return;
        }
        if let Msg::Bye { .. } = msg {
            if let Some(i) = self.peers.iter().position(|p| p.id == id) {
                let p = self.peers.remove(i);
                self.remember_gone(std::slice::from_ref(&p));
                self.note(now, format!("{} ({}) saiu", p.name, p.addr.ip()));
                events.push(Event::PeerDown(p));
            }
            return;
        }
        // Qualquer mensagem conta como "estou online".
        let peer = match self.peers.iter_mut().find(|p| p.id == id) {
            Some(p) => {
                p.addr = src;
                p.last_seen = now;
                if let Msg::Hi { name, hosting, .. } = &msg {
                    p.name = name.clone();
                    if hosting.is_some() {
                        p.hosting = hosting.clone();
                        p.hosting_at = now;
                    }
                }
                if let Msg::Board { board, duel, .. } = &msg {
                    p.board = Some(*board);
                    p.duel = *duel;
                }
                p.clone()
            }
            None => {
                let name = match &msg {
                    Msg::Hi { name, .. } | Msg::Throw { name, .. } | Msg::DuelAsk { name, .. } | Msg::WarAsk { name, .. } => name.clone(),
                    _ => "colega".to_string(),
                };
                let hosting = match &msg {
                    Msg::Hi { hosting, .. } => hosting.clone(),
                    _ => None,
                };
                let hosting_at = if hosting.is_some() { now } else { 0 };
                let p = Peer { id, name, addr: src, last_seen: now, hosting, hosting_at, board: None, duel: None, link: Link::default() };
                self.note(now, format!("{} ({}) entrou", p.name, src.ip()));
                self.gone.retain(|g| g.id != id);
                self.peers.push(p.clone());
                events.push(Event::PeerUp(p.clone()));
                // Responde na hora para o outro também achar este PC.
                self.send_to(src, &self.hello());
                p
            }
        };
        let fresh = |seq: u64, this: &mut Lan| {
            this.send_to(src, &Msg::Ack { id: this.id, seq });
            if this.seen.contains(&(id, seq)) {
                return false;
            }
            this.seen.push((id, seq));
            if this.seen.len() > 128 {
                this.seen.remove(0);
            }
            true
        };
        match msg {
            Msg::Throw { seq, name, flight, note, look, battle, .. } => {
                if fresh(seq, self) {
                    events.push(Event::Arrive { from: peer, name, flight, note, look, battle });
                }
            }
            Msg::Note { seq, text, .. } => {
                if fresh(seq, self) {
                    events.push(Event::Note { from: peer, text });
                }
            }
            Msg::Back { seq, flight, pets, whips, throws, won, .. } => {
                if fresh(seq, self) {
                    events.push(Event::Returned { from: peer, flight, pets, whips, throws, won });
                }
            }
            Msg::DuelAsk { seq, look, rounds, v, .. } => {
                if fresh(seq, self) {
                    events.push(Event::DuelAsk { from: peer, look, rounds, v });
                }
            }
            Msg::DuelReply { seq, accept, look, v, .. } => {
                if fresh(seq, self) {
                    events.push(Event::DuelReply { from: peer, accept, look, v });
                }
            }
            Msg::DuelQuit { seq, .. } => {
                if fresh(seq, self) {
                    events.push(Event::DuelQuit { from: peer });
                }
            }
            Msg::WarAsk { seq, look, v, offer, .. } => {
                if fresh(seq, self) {
                    events.push(Event::WarAsk { from: peer, look, v, offer });
                }
            }
            Msg::WarReply { seq, accept, look, v, names, .. } => {
                if fresh(seq, self) {
                    events.push(Event::WarReply { from: peer, accept, look, v, names });
                }
            }
            Msg::WarQuit { seq, .. } => {
                if fresh(seq, self) {
                    events.push(Event::WarQuit { from: peer });
                }
            }
            Msg::WarOrder { n, order, .. } => events.push(Event::WarOrder { from: peer, n, order }),
            Msg::WarState { n, state, .. } => events.push(Event::WarState { from: peer, n, state }),
            Msg::DuelInput { n, input, .. } => events.push(Event::DuelInput { from: peer, n, input }),
            Msg::DuelState { n, view, .. } => events.push(Event::DuelState { from: peer, n, view }),
            Msg::Say { text, .. } => events.push(Event::Say { from: peer, text }),
            Msg::Recall { .. } => events.push(Event::Recall { from: peer }),
            Msg::Ack { seq, .. } => self.pending.retain(|p| !(p.to == id && p.seq == seq)),
            Msg::Watch { .. } => events.push(Event::Watch { from: peer }),
            Msg::DuelInfo { names, looks, .. } => events.push(Event::DuelInfo { from: peer, names, looks }),
            Msg::Hi { .. } | Msg::Bye { .. } | Msg::Board { .. } | Msg::Ping { .. } | Msg::Pong { .. } => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const F: Flight = Flight { side: Side::Right, y: 0.4, vx: 0.8, vy: -0.2 };

    #[test]
    fn messages_round_trip() {
        let all = [
            Msg::Hi { id: 1, name: "Vini".into(), hosting: None },
            Msg::Hi { id: 1, name: "Vini".into(), hosting: Some(vec![u64::MAX, 7]) },
            Msg::Hi { id: 1, name: "Vini".into(), hosting: Some(vec![]) },
            Msg::Board { id: 3, board: Board { wins: 4, juggle: 15, hoop: 3, duo: 9, titles: 1, war_wins: 2, war_losses: 6, daily: 900, daily_day: 20261222 }, duel: Some((3, u64::MAX)) },
            Msg::Board { id: 3, board: Board::default(), duel: None },
            Msg::Watch { id: 8 },
            Msg::Ping { id: 8, n: 3 },
            Msg::Pong { id: 8, n: u32::MAX },
            Msg::DuelInfo { id: 8, names: ["Ana".into(), "Bruno".into()], looks: [None, Some(Look { color: 0xff5b8def, size: 3, kind: crate::sprite::Kind::Cat, skin: crate::sprite::Skin::Champion, wins: 2, fighter: Who::Clawd })] },
            Msg::Throw { id: u64::MAX, seq: 3, name: "Vini".into(), flight: F, note: None, look: None, battle: false },
            Msg::Throw { id: 7, seq: 4, name: "Vini".into(), flight: F, note: Some("bora almoçar?".into()), look: Some(Look { color: 0xff5b8def, size: 5, kind: crate::sprite::Kind::Cat, skin: crate::sprite::Skin::Crown, wins: 31, fighter: Who::Clawd }), battle: false },
            Msg::Note { id: 7, seq: 5, text: "café?".into() },
            Msg::Back { id: 2, seq: 4, flight: F, pets: 2, whips: 5, throws: 3, won: None },
            Msg::Back { id: 2, seq: 6, flight: F, pets: 0, whips: 0, throws: 0, won: Some(true) },
            Msg::Throw { id: 7, seq: 7, name: "Vini".into(), flight: F, note: None, look: None, battle: true },
            Msg::Say { id: 2, text: "o Claude do Vini terminou!".into() },
            Msg::Recall { id: 9 },
            Msg::Ack { id: 9, seq: 4 },
            Msg::Bye { id: 9 },
            Msg::DuelAsk { id: 3, seq: 8, name: "Vini".into(), look: Some(Look { color: 0xff5b8def, size: 8, kind: crate::sprite::Kind::Clawd, skin: crate::sprite::Skin::None, wins: 0, fighter: Who::Clawd }), rounds: 3, v: DUEL_VERSION },
            Msg::DuelAsk { id: 3, seq: 8, name: "Vini".into(), look: None, rounds: 1, v: 1 },
            Msg::DuelReply { id: 4, seq: 9, accept: true, look: Some(Look { color: 0xff4cc38a, size: 2, kind: crate::sprite::Kind::Cat, skin: crate::sprite::Skin::Fire, wins: 4, fighter: Who::Clawd }), v: DUEL_VERSION },
            Msg::DuelReply { id: 4, seq: 10, accept: false, look: None, v: 1 },
            Msg::DuelQuit { id: 4, seq: 11 },
            Msg::WarAsk { id: 4, seq: 1, name: "Vini".into(), look: None, v: 1, offer: WarOffer { map: Map::Office, seed: u64::MAX, rules: war::Rules::from_picks([0, 2, 3, 0, 2]), names: vec!["Ana".into(), "".into()], panes: vec![[100, 60, 300, 120]], boss: None } },
            Msg::WarAsk { id: 4, seq: 1, name: "Vini".into(), look: None, v: WAR_VERSION, offer: WarOffer { map: Map::Jungle, seed: 9, rules: war::Rules::default(), names: Vec::new(), panes: Vec::new(), boss: Some((war::Kind::Cobra, war::Level::Hard)) } },
            Msg::WarReply { id: 4, seq: 2, accept: true, look: None, v: 1, names: vec!["Zé".into()] },
            Msg::WarQuit { id: 4, seq: 3 },
            Msg::WarOrder { id: 4, n: 5, order: Order::default() },
            Msg::DuelInput { id: 4, n: 77, input: Input { left: true, right: false, down: true, taps: [1, 255, 0, 3, 9, 2, 7, 8, 9] } },
        ];
        for m in all {
            assert_eq!(decode(encode(&m).as_bytes()), Some(m));
        }
    }

    #[test]
    fn duel_frames_carry_rounds_shots_and_sparks() {
        let mut view = crate::duel::Duel::with_rules(crate::duel::Rules::new(3), 0).view();
        view.stage = Stage::RoundEnd;
        view.round = 2;
        view.finish = Some(Finish::Perfect);
        view.stage_t = 900;
        view.fighters[0].hits = 4;
        view.fighters[1].wins = 1;
        view.fighters[1].meter = 1.5;
        view.shots = vec![ShotView { kind: duel::ShotKind::Laser, x: 50.5, y: 8.0, dir: -1, owner: 1 }];
        view.spark = Some(Spark { x: 80.0, y: 8.0, kind: 2, age: 40 });
        view.shake = -1.5;
        view.flash = Some(1);
        let bytes = encode(&Msg::DuelState { id: 5, n: 1, view: view.clone() });
        assert!(bytes.len() < 400, "{} bytes: {bytes}", bytes.len());
        let Some(Msg::DuelState { view: back, .. }) = decode(bytes.as_bytes()) else { panic!("{bytes}") };
        assert_eq!(back, view);
    }

    #[test]
    fn duel_frames_carry_fighters_shots_and_scene() {
        use crate::behavior::Action;
        use crate::duel::{ShotKind, FIGHTERS, SHOTS};
        use crate::ring::scenes::SCENES;
        let look = Look { color: 0xff5b8def, size: 3, kind: crate::sprite::Kind::Cat, skin: crate::sprite::Skin::Crown, wins: 2, fighter: Who::Clawd };
        for (i, who) in FIGHTERS.into_iter().enumerate() {
            for (k, scene) in SCENES.into_iter().enumerate() {
                let mut view = duel::Duel::between([who, FIGHTERS[(i + k) % 5]], scene, duel::Rules::new(3), 0).view();
                // o quadro mais cheio que existe: os dois falando, duas bolas, faísca, tremida e super
                for (f, say) in view.fighters.iter_mut().zip(["RAIO ESTELAR!!", "aguentou firme"]) {
                    (f.x, f.y, f.t, f.hp, f.meter, f.say_n) = (123.45, 41.25, 12_345, 0.12, 1.98, 1234);
                    f.say = say.into();
                    f.action = Action::Meteor;
                }
                view.stage_t = 59_999;
                view.shots = [0, 1].map(|n| ShotView { kind: SHOTS[(k + n) % 3], x: 101.25, y: 33.75, dir: -1, owner: n }).to_vec();
                view.spark = Some(Spark { x: 180.25, y: 18.5, kind: 3, age: 140 });
                view.shake = -1.25;
                view.flash = Some(1);
                let bytes = encode(&Msg::DuelState { id: u64::MAX, n: 9_999, view: view.clone() });
                assert!(bytes.len() < 400, "{} bytes: {bytes}", bytes.len());
                let Some(Msg::DuelState { view: back, .. }) = decode(bytes.as_bytes()) else { panic!("{bytes}") };
                assert_eq!(back, view);
            }
            // e o lutador vai no convite e na resposta
            let m = Msg::DuelReply { id: 4, seq: 9, accept: true, look: Some(Look { fighter: who, ..look }), v: DUEL_VERSION };
            assert_eq!(decode(encode(&m).as_bytes()), Some(m));
        }
        // o que esta versão não conhece vira o Clawd, a bola de sempre e o ringue de sempre
        let odd = br#"{"t":"ds","id":"1","n":1,"st":1,"s":5,"o":-1,"w":[9,-3,77],"b":[[50,1,0,12,1e9],[60,1,1]],"f":[[50,0,1,99,0,1,0,1,""],[90,0,-1,2,10,0.5,0.5,2,""]]}"#;
        let Some(Msg::DuelState { view, .. }) = decode(odd) else { panic!() };
        assert_eq!((view.fighters[0].who, view.fighters[1].who, view.scene), (Who::Clawd, Who::Clawd, Scene::Ring));
        assert_eq!((view.fighters[0].action, view.shots[0].kind, view.shots[0].y), (Action::Guard, ShotKind::Laser, 200.0));
        assert_eq!(view.shots[1].y, 8.0, "a versão antiga não manda a altura");
        let odd = br#"{"t":"duel-reply","id":"4","seq":9,"ok":true,"color":16711680,"ft":"dragao","v":3}"#;
        let Some(Msg::DuelReply { look: Some(look), .. }) = decode(odd) else { panic!() };
        assert_eq!(look.fighter, Who::Clawd);
    }

    #[test]
    fn duel_frames_round_trip_small_enough() {
        let mut d = crate::duel::Duel::new(0);
        d.forfeit(1, 0);
        let view = d.view();
        let m = Msg::DuelState { id: 5, n: 12, view: view.clone() };
        let bytes = encode(&m);
        assert!(bytes.len() < 400, "{} bytes: {bytes}", bytes.len());
        let Some(Msg::DuelState { id: 5, n: 12, view: back }) = decode(bytes.as_bytes()) else { panic!("{bytes}") };
        assert_eq!(back.stage, view.stage);
        assert_eq!(back.outcome, view.outcome);
        for (a, b) in back.fighters.iter().zip(view.fighters.iter()) {
            assert!((a.x - b.x).abs() < 0.01 && a.action == b.action && a.facing == b.facing && a.say == b.say && a.say_n == b.say_n);
        }
        // números absurdos viram valores válidos
        let wild = br#"{"t":"ds","id":"1","n":1,"st":9,"s":5,"o":7,"f":[[-50,9999,0,999,1e12,5,-1,1,"x"],[1e9,0,-1,2,10,0.5,0.5,2,""]]}"#;
        let Some(Msg::DuelState { view, .. }) = decode(wild) else { panic!() };
        assert_eq!(view.fighters[0].x, 0.0);
        assert_eq!(view.fighters[0].y, 400.0);
        assert_eq!(view.fighters[0].hp, 1.0);
        assert_eq!(view.fighters[1].x, crate::duel::ARENA_W);
        assert_eq!(view.outcome, None);
    }

    #[test]
    fn duel_invites_are_confirmed() {
        let (mut a, mut b) = pair(47871);
        let mut now = 0;
        settle(&mut a, &mut b, &mut now);
        assert!(a.send_duel_ask(2, 3, now));
        let (ea, eb) = settle(&mut a, &mut b, &mut now);
        assert_eq!(eb.iter().filter(|e| matches!(e, Event::DuelAsk { from, look: Some(_), rounds: 3, v: DUEL_VERSION } if from.name == "Ana")).count(), 1, "{eb:?}");
        assert!(!ea.iter().any(|e| matches!(e, Event::Undelivered { .. })));
        assert!(b.send_duel_reply(1, true, now));
        b.send_duel_input(1, 1, &Input::default());
        let (ea, _) = settle(&mut a, &mut b, &mut now);
        assert!(ea.iter().any(|e| matches!(e, Event::DuelReply { accept: true, v: DUEL_VERSION, .. })), "{ea:?}");
        assert!(ea.iter().any(|e| matches!(e, Event::DuelInput { n: 1, .. })), "{ea:?}");
    }

    /// Os dois PCs no duelo: quem convidou roda o jogo e manda os quadros; as teclas de quem
    /// aceitou chegam lá e mexem no Clawd dele; os dois veem a mesma luta.
    #[test]
    fn a_networked_duel_shows_the_same_fight_on_both_screens() {
        use crate::duel::{Duel, Pad, Stage};
        let (mut host, mut guest) = pair(47881);
        let mut now = 0;
        settle(&mut host, &mut guest, &mut now);
        let mut game = Duel::new(now);
        let mut pad = Pad::default();
        pad.facing = -1;
        let (mut remote, mut seen, mut sent) = (Input::default(), None::<View>, 0u32);
        let mut punched_at = None;
        for step in 0..400 {
            now += 16;
            // quem aceitou aperta J (soco) depois da contagem, perto do outro
            if step == 220 {
                game.fighters[0].x = 60.0;
                game.fighters[1].x = 78.0;
                pad.key(0x4A, true, now);
            }
            sent += 1;
            guest.send_duel_input(1, sent, &pad.input());
            for e in host.poll(now) {
                if let Event::DuelInput { input, .. } = e {
                    remote = input;
                }
            }
            game.tick([Input::default(), remote], now);
            host.send_duel_state(2, sent, &game.view());
            std::thread::sleep(std::time::Duration::from_millis(1));
            for e in guest.poll(now) {
                if let Event::DuelState { view, .. } = e {
                    seen = Some(view);
                }
            }
            if punched_at.is_none() && game.fighters[0].hp < duel::MAX_HP {
                punched_at = Some(step);
            }
        }
        assert!(punched_at.is_some(), "o soco de quem aceitou acertou");
        let seen = seen.expect("quem aceitou recebeu os quadros");
        let real = game.view();
        assert_eq!(seen.stage, Stage::Fight);
        assert!((seen.fighters[0].hp - real.fighters[0].hp).abs() < 0.01, "{} vs {}", seen.fighters[0].hp, real.fighters[0].hp);
        assert!(seen.fighters[0].hp < 1.0);
    }

    /// O chefe do convite: o mapa é sempre o dele, e um que não existe não passa (de uma versão mais nova, passa sem
    /// ele, para o aviso de atualizar sair).
    #[test]
    fn a_boss_invite_is_checked() {
        let offer = WarOffer { map: Map::Moon, seed: 9, rules: war::Rules::default(), names: Vec::new(), panes: Vec::new(), boss: Some((war::Kind::Clown, war::Level::Easy)) };
        let good: Value = serde_json::from_slice(encode(&Msg::WarAsk { id: 4, seq: 1, name: "Vini".into(), look: None, v: WAR_VERSION, offer }).as_bytes()).unwrap();
        let read = |b: Value, ver: u8| {
            let mut v = good.clone();
            (v["b"], v["v"]) = (b, json!(ver));
            decode(v.to_string().as_bytes()).map(|m| if let Msg::WarAsk { offer, .. } = m { (offer.map, offer.boss) } else { panic!() })
        };
        assert_eq!(read(json!([1, 0]), WAR_VERSION), Some((Map::Park, Some((war::Kind::Clown, war::Level::Easy)))));
        for junk in [json!([3, 0]), json!([0, 3]), json!([0]), json!([]), json!(null), json!("x"), json!([-1, 0]), json!([u64::MAX, u64::MAX])] {
            assert_eq!(read(junk.clone(), WAR_VERSION), None, "{junk}");
            assert_eq!(read(junk, WAR_VERSION + 1), Some((Map::Moon, None)));
        }
    }

    /// Convite, aceite e uns turnos pela rede de verdade: as teclas de quem aceitou mexem no time
    /// dele e as duas telas mostram o mesmo jogo.
    #[test]
    fn a_networked_war_is_the_same_on_both_screens() {
        use crate::war::{Bot, Level, Phase, War};
        let (mut host, mut guest) = pair(47961);
        let mut now = 0;
        settle(&mut host, &mut guest, &mut now);
        let offer = WarOffer { map: Map::Snow, seed: 77, rules: war::Rules::from_picks([3, 1, 1, 1, 2]), names: vec!["Ana".into()], panes: Vec::new(), boss: None };
        assert!(host.send_war_ask(2, offer.clone(), now));
        let (_, eb) = settle(&mut host, &mut guest, &mut now);
        let got = eb.iter().find_map(|e| if let Event::WarAsk { offer, v: WAR_VERSION, .. } = e { Some(offer.clone()) } else { None });
        assert_eq!(got.as_ref(), Some(&offer));
        assert!(guest.send_war_reply(1, true, Vec::new(), now));
        let (ea, _) = settle(&mut host, &mut guest, &mut now);
        assert!(ea.iter().any(|e| matches!(e, Event::WarReply { accept: true, .. })), "{ea:?}");

        let (mut real, mut seen) = (War::with_rules(offer.map, offer.seed, offer.rules), War::with_rules(offer.map, offer.seed, offer.rules));
        let (mut mine, mut theirs) = (Bot::new(Level::Hard, 1), Bot::new(Level::Hard, 2));
        let (mut remote, mut n) = (Order::default(), 0);
        while real.turn < 6 && !matches!(real.phase, Phase::Over { .. }) && n < 20_000 {
            n += 1;
            now += 16;
            // quem aceitou só sabe o que chegou pela rede
            let input = if seen.acting().team == 1 { theirs.input(&seen) } else { Default::default() };
            guest.send_war_order(1, n, Order { input, holes: seen.holes.len(), game: seen.id });
            for e in host.poll(now) {
                if let Event::WarOrder { order, .. } = e {
                    remote = order;
                }
            }
            let input = if real.acting().team == 0 { mine.input(&real) } else { remote.input };
            real.step(input);
            host.send_war_state(2, n, warnet::state_json(&real, remote.holes));
            if n % 4 == 0 {
                std::thread::sleep(std::time::Duration::from_micros(200));
            }
            for e in guest.poll(now) {
                if let Event::WarState { state, .. } = e {
                    warnet::apply(&mut seen, &state).expect("pacote bom");
                }
            }
        }
        assert!(real.turn >= 5, "os dois times jogaram: turno {}", real.turn);
        assert!(!real.holes.is_empty());
        // o último pacote ainda pode estar no caminho
        assert!(real.holes.len() - seen.holes.len() <= 1 && real.turn - seen.turn <= 1);
    }

    #[test]
    fn rejects_junk_and_cleans_names() {
        assert_eq!(decode(b"oi"), None);
        assert_eq!(decode(br#"{"t":"hi","id":"1"}"#), None);
        assert_eq!(decode(br#"{"t":"nope","id":"1"}"#), None);
        assert_eq!(decode(&vec![b' '; 5000]), None);
        let m = decode("{\"t\":\"hi\",\"id\":\"1\",\"name\":\"a\\u0007b muito muito muito comprido\"}".as_bytes()).unwrap();
        assert_eq!(m, Msg::Hi { id: 1, name: "ab muito muito muito".into(), hosting: None });
        // versão antiga (sem cor): sem look; tamanho absurdo vira um válido
        let old = decode(br#"{"t":"throw","id":"1","seq":1,"name":"x","f":{"side":"l","y":0.5,"vx":1,"vy":0}}"#).unwrap();
        assert!(matches!(old, Msg::Throw { look: None, .. }));
        let big = decode(br#"{"t":"throw","id":"1","seq":1,"name":"x","color":4294967295,"size":99,"f":{"side":"l","y":0.5,"vx":1,"vy":0}}"#).unwrap();
        assert!(matches!(big, Msg::Throw { look: Some(Look { color: 0xffffffff, size: 8, kind: crate::sprite::Kind::Clawd, .. }), .. }));
        // bichinho que esta versão não conhece: vira o Clawd
        let odd = decode(br#"{"t":"throw","id":"1","seq":1,"name":"x","color":1,"pet":"dragao","f":{"side":"l","y":0.5,"vx":1,"vy":0}}"#).unwrap();
        assert!(matches!(odd, Msg::Throw { look: Some(Look { kind: crate::sprite::Kind::Clawd, .. }), .. }));
        // convite da versão antiga: sem rounds, versão 1
        let old = decode(br#"{"t":"duel","id":"1","seq":1,"name":"x"}"#).unwrap();
        assert!(matches!(old, Msg::DuelAsk { rounds: 1, v: 1, .. }));
        let odd = decode(br#"{"t":"duel","id":"1","seq":1,"name":"x","r":4,"v":2}"#).unwrap();
        assert!(matches!(odd, Msg::DuelAsk { rounds: 5, v: 2, .. }));
        let wild = decode(br#"{"t":"throw","id":"1","seq":1,"name":"x","f":{"side":"l","y":9,"vx":99,"vy":-99}}"#).unwrap();
        let Msg::Throw { flight, .. } = wild else { panic!() };
        assert_eq!((flight.y, flight.vx, flight.vy), (1.0, 3.0, -3.0));
    }

    fn pair(base: u16) -> (Lan, Lan) {
        let mut a = Lan::open(1, "Ana", base).unwrap();
        let mut b = Lan::open(2, "Beto", base + 1).unwrap();
        // no teste, cada um em uma porta e sem avisos gerais: "Conectar por IP" no localhost
        a.broadcasts.clear();
        b.broadcasts.clear();
        a.manual.push(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), base + 1));
        (a, b)
    }

    fn settle(a: &mut Lan, b: &mut Lan, now: &mut u64) -> (Vec<Event>, Vec<Event>) {
        let (mut ea, mut eb) = (Vec::new(), Vec::new());
        for _ in 0..20 {
            *now += 20;
            ea.extend(a.poll(*now));
            eb.extend(b.poll(*now));
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        (ea, eb)
    }

    #[test]
    fn two_clawds_find_each_other_and_trade_the_pet() {
        let (mut a, mut b) = pair(47811);
        let mut now = 0;
        let (ea, eb) = settle(&mut a, &mut b, &mut now);
        assert!(eb.iter().any(|e| matches!(e, Event::PeerUp(p) if p.name == "Ana")), "{eb:?}");
        assert!(ea.iter().any(|e| matches!(e, Event::PeerUp(p) if p.name == "Beto")), "{ea:?}");

        assert!(a.send_throw(2, F, None, false, now));
        let (ea, eb) = settle(&mut a, &mut b, &mut now);
        let arrivals: Vec<_> = eb.iter().filter(|e| matches!(e, Event::Arrive { .. })).collect();
        assert_eq!(arrivals.len(), 1, "{eb:?}");
        assert!(!ea.iter().any(|e| matches!(e, Event::Undelivered { .. })));
        assert!(a.pending.is_empty(), "a confirmação chegou");

        assert!(b.send_back(1, F, 1, 3, 2, Some(false), now));
        let (ea, _) = settle(&mut a, &mut b, &mut now);
        assert!(ea.iter().any(|e| matches!(e, Event::Returned { pets: 1, whips: 3, won: Some(false), .. })), "{ea:?}");

        b.bye();
        let (ea, _) = settle(&mut a, &mut b, &mut now);
        assert!(ea.iter().any(|e| matches!(e, Event::PeerDown(p) if p.id == 2)));
    }

    #[test]
    fn an_unanswered_throw_is_reported() {
        let (mut a, mut b) = pair(47821);
        let mut now = 0;
        settle(&mut a, &mut b, &mut now);
        drop(b);
        assert!(a.send_throw(2, F, None, false, now));
        let mut events = Vec::new();
        for _ in 0..RETRIES + 2 {
            now += RETRY_MS;
            events.extend(a.poll(now));
        }
        assert!(events.contains(&Event::Undelivered { kind: Kind::Throw, to: 2 }), "{events:?}");
    }

    #[test]
    fn notes_arrive_once_with_the_clawd_or_alone() {
        let (mut a, mut b) = pair(47841);
        let mut now = 0;
        settle(&mut a, &mut b, &mut now);
        assert!(a.send_throw(2, F, Some("bora almoçar?"), false, now));
        assert!(a.send_note(2, "café?", now));
        let (_, eb) = settle(&mut a, &mut b, &mut now);
        assert!(eb.iter().any(|e| matches!(e, Event::Arrive { note: Some(n), .. } if n == "bora almoçar?")), "{eb:?}");
        assert_eq!(eb.iter().filter(|e| matches!(e, Event::Note { text, .. } if text == "café?")).count(), 1, "{eb:?}");
        assert!(a.pending.is_empty());
    }

    #[test]
    fn manual_ips_can_be_listed_and_removed() {
        let (mut a, _b) = pair(47851);
        assert_eq!(a.manual(), vec![IpAddr::V4(Ipv4Addr::LOCALHOST)]);
        a.remove_manual(IpAddr::V4(Ipv4Addr::LOCALHOST));
        assert!(a.manual().is_empty());
    }

    #[test]
    fn forgets_quiet_peers() {
        let (mut a, mut b) = pair(47831);
        let mut now = 0;
        settle(&mut a, &mut b, &mut now);
        drop(b);
        let events = a.poll(now + PEER_TIMEOUT_MS + 1);
        assert!(events.iter().any(|e| matches!(e, Event::PeerDown(p) if p.id == 2)));
        assert!(a.peers().is_empty());
    }

    #[test]
    fn trip_lines() {
        assert_eq!(trip_line("Ana", 0, 0), "voltei! Ana mandou um oi");
        assert_eq!(trip_line("Ana", 1, 0), "Ana me deu 1 carinho!");
        assert_eq!(trip_line("Ana", 0, 3), "Ana me deu 3 chicotadas… ai");
        assert_eq!(trip_line("Ana", 2, 1), "2 carinhos e 1 chicotada de Ana");
    }
    #[test]
    fn hellos_say_who_is_visiting_and_a_lost_peer_still_gets_its_clawd_back() {
        let (mut a, mut b) = pair(47861);
        let mut now = 0;
        settle(&mut a, &mut b, &mut now);
        // Beto está com o Clawd da Ana
        b.hosting = vec![1];
        now += HELLO_EVERY_MS;
        settle(&mut a, &mut b, &mut now);
        let beto = a.peer(2).unwrap();
        assert_eq!(beto.hosting, Some(vec![1]));
        assert!(beto.hosting_at > 0);
        // Beto acha que a Ana sumiu (Wi-Fi), mas ainda consegue devolver o Clawd dela
        let ana = b.peers.remove(0);
        b.remember_gone(&[ana]);
        assert!(b.peer(1).is_none());
        assert!(b.send_back(1, F, 0, 0, 0, None, now));
        let (ea, _) = settle(&mut a, &mut b, &mut now);
        assert!(ea.iter().any(|e| matches!(e, Event::Returned { .. })), "{ea:?}");
    }

    #[test]
    fn colleagues_measure_the_connection() {
        let (mut a, mut b) = pair(47891);
        let mut now = 0;
        settle(&mut a, &mut b, &mut now);
        assert_eq!(a.peer(2).unwrap().link.label(), "", "ainda não mediu");
        for _ in 0..6 {
            now += HELLO_EVERY_MS;
            settle(&mut a, &mut b, &mut now);
        }
        let link = a.peer(2).unwrap().link;
        assert!(link.ms.is_some_and(|ms| ms < 500), "{link:?}");
        assert_eq!(link.lost_percent(), 0);
        // Beto parou de olhar a rede: os pings se perdem
        for _ in 0..4 {
            now += HELLO_EVERY_MS;
            a.poll(now);
        }
        assert!(a.peer(2).unwrap().link.lost_percent() > 0);
        assert!(a.health().sent > 0 && a.health().heard > 0);
        assert!(a.history(now).iter().any(|l| l.contains("Beto") && l.contains("entrou")), "{:?}", a.history(now));
    }

    #[test]
    fn a_probe_tells_open_from_closed_without_joining_the_list() {
        let mut b = Lan::open(2, "Beto", 47901).unwrap();
        b.broadcasts.clear();
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 47901);
        let asking = std::thread::spawn(move || probe(addr, 1));
        let start = Instant::now();
        while !asking.is_finished() && start.elapsed() < Duration::from_secs(5) {
            b.poll(start.elapsed().as_millis() as u64);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(matches!(asking.join().unwrap(), Probe::Answer(_)));
        assert!(b.peers().is_empty(), "o teste não vira colega");
        drop(b);
        assert_eq!(probe(addr, 1), Probe::Refused);
    }

    #[test]
    fn searching_finds_someone_the_broadcasts_miss() {
        // os dois na mesma porta, em IPs diferentes do localhost
        let mut a = Lan::open(1, "Ana", 47911).unwrap();
        a.broadcasts.clear();
        let sock = UdpSocket::bind("127.0.0.77:47912").unwrap();
        sock.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        a.port = 47912;
        a.search((1..=100).map(|n| Ipv4Addr::new(127, 0, 0, n)));
        for i in 0..6 {
            a.poll(i * 33);
        }
        let mut buf = [0u8; 512];
        let (n, _) = sock.recv_from(&mut buf).unwrap();
        assert!(matches!(decode(&buf[..n]), Some(Msg::Hi { id: 1, .. })));
        assert!(a.searching.is_empty());
    }
}
