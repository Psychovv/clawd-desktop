//! Clawd online na rede local: os PCs se acham sozinhos (avisos UDP na rede) e trocam o Clawd.
//! Só passam mensagens pequenas em JSON: quem está online, "meu Clawd está indo para a sua tela",
//! "seu Clawd está voltando", recadinhos. Nada de arquivos, tela ou controle do PC.
//!
//! As mensagens importantes (ida e volta do Clawd) têm confirmação e são reenviadas se se perderem.

use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};

use serde_json::{json, Value};

/// Porta de todos os Clawds (precisa ser a mesma em todo mundo para se acharem).
pub const PORT: u16 = 47474;
const HELLO_EVERY_MS: u64 = 2500;
/// Sem aviso por esse tempo: o colega saiu.
/// Sem notícia por esse tempo, o colega saiu (Wi-Fi às vezes perde alguns avisos seguidos).
pub const PEER_TIMEOUT_MS: u64 = 15_000;
const RETRY_MS: u64 = 300;
const RETRIES: u32 = 10;
const MAX_PACKET: usize = 2048;
const MAX_NAME: usize = 20;
const MAX_TEXT: usize = 80;
/// Recado digitado por alguém.
pub const MAX_NOTE: usize = 80;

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
    Back { id: u64, seq: u64, flight: Flight, pets: u32, whips: u32, won: Option<bool> },
    Say { id: u64, text: String },
    /// Recado direto (o seu Clawd não pôde levar), com confirmação.
    Note { id: u64, seq: u64, text: String },
    Recall { id: u64 },
    Ack { id: u64, seq: u64 },
    Bye { id: u64 },
}

/// Nome que dá para mostrar: sem caracteres de controle, curto.
pub fn clean(s: &str, max: usize) -> String {
    s.chars().filter(|c| !c.is_control()).take(max).collect::<String>().trim().to_string()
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
            if let Some(l) = look {
                v["color"] = json!(l.color & 0xff_ffff);
                v["size"] = json!(l.size);
            }
            if let Some(n) = note {
                v["note"] = json!(n);
            }
            v
        }
        Msg::Back { id, seq, flight, pets, whips, won } => {
            let mut v = json!({ "t": "back", "id": id_str(id), "seq": seq, "f": flight_json(flight), "pets": pets, "whips": whips });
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
            look: v.get("color").and_then(Value::as_u64).map(|c| Look {
                color: 0xff00_0000 | (c as u32 & 0xff_ffff),
                size: v.get("size").and_then(Value::as_u64).unwrap_or(3).clamp(2, 8) as u8,
            }),
            battle: v.get("battle").and_then(Value::as_bool).unwrap_or(false),
        },
        "back" => Msg::Back {
            id,
            seq: seq()?,
            flight: flight_from(v.get("f")?)?,
            pets: count("pets"),
            whips: count("whips"),
            won: v.get("won").and_then(Value::as_bool),
        },
        "say" => Msg::Say { id, text: text("text", MAX_TEXT).filter(|t| !t.is_empty())? },
        "note" => Msg::Note { id, seq: seq()?, text: text("text", MAX_NOTE).filter(|t| !t.is_empty())? },
        "recall" => Msg::Recall { id },
        "ack" => Msg::Ack { id, seq: seq()? },
        "bye" => Msg::Bye { id },
        _ => return None,
    })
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
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Throw,
    Back,
    Note,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    PeerUp(Peer),
    PeerDown(Peer),
    /// O Clawd de um colega chegou na sua tela.
    Arrive { from: Peer, name: String, flight: Flight, note: Option<String>, look: Option<Look>, battle: bool },
    /// O seu Clawd voltou da tela de um colega.
    Returned { from: Peer, flight: Flight, pets: u32, whips: u32, won: Option<bool> },
    Say { from: Peer, text: String },
    /// Recado de um colega.
    Note { from: Peer, text: String },
    /// O dono quer o Clawd de volta.
    Recall { from: Peer },
    /// Ninguém confirmou o recebimento.
    Undelivered { kind: Kind, to: u64 },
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
            look: Look { color: crate::sprite::ORANGE, size: 3 },
            hosting: Vec::new(),
            gone: Vec::new(),
            seq: 0,
            pending: Vec::new(),
            seen: Vec::new(),
            hello_at: 0,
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
        let _ = self.sock.send_to(encode(m).as_bytes(), addr);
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
        let _ = self.sock.send_to(payload.as_bytes(), addr);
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
    pub fn send_back(&mut self, to: u64, flight: Flight, pets: u32, whips: u32, won: Option<bool>, now: u64) -> bool {
        let id = self.id;
        self.send_reliable(to, Kind::Back, |seq| Msg::Back { id, seq, flight, pets, whips, won }, now)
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
        }

        let mut buf = [0u8; MAX_PACKET + 1];
        for _ in 0..64 {
            let Ok((n, src)) = self.sock.recv_from(&mut buf) else { break };
            let Some(msg) = decode(&buf[..n]) else { continue };
            self.handle(msg, src, now, &mut events);
        }

        let mut i = 0;
        while i < self.pending.len() {
            if now >= self.pending[i].next_at {
                if self.pending[i].tries >= RETRIES {
                    let p = self.pending.remove(i);
                    events.push(Event::Undelivered { kind: p.kind, to: p.to });
                    continue;
                }
                let p = &mut self.pending[i];
                let _ = self.sock.send_to(p.payload.as_bytes(), p.addr);
                p.tries += 1;
                p.next_at = now + RETRY_MS;
            }
            i += 1;
        }

        let (gone, alive): (Vec<Peer>, Vec<Peer>) = self.peers.drain(..).partition(|p| now.saturating_sub(p.last_seen) > PEER_TIMEOUT_MS);
        self.peers = alive;
        self.remember_gone(&gone);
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
            | Msg::Bye { id } => *id,
        };
        if id == self.id {
            return;
        }
        if let Msg::Bye { .. } = msg {
            if let Some(i) = self.peers.iter().position(|p| p.id == id) {
                let p = self.peers.remove(i);
                self.remember_gone(std::slice::from_ref(&p));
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
                p.clone()
            }
            None => {
                let name = match &msg {
                    Msg::Hi { name, .. } | Msg::Throw { name, .. } => name.clone(),
                    _ => "colega".to_string(),
                };
                let hosting = match &msg {
                    Msg::Hi { hosting, .. } => hosting.clone(),
                    _ => None,
                };
                let hosting_at = if hosting.is_some() { now } else { 0 };
                let p = Peer { id, name, addr: src, last_seen: now, hosting, hosting_at };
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
            Msg::Back { seq, flight, pets, whips, won, .. } => {
                if fresh(seq, self) {
                    events.push(Event::Returned { from: peer, flight, pets, whips, won });
                }
            }
            Msg::Say { text, .. } => events.push(Event::Say { from: peer, text }),
            Msg::Recall { .. } => events.push(Event::Recall { from: peer }),
            Msg::Ack { seq, .. } => self.pending.retain(|p| !(p.to == id && p.seq == seq)),
            Msg::Hi { .. } | Msg::Bye { .. } => {}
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
            Msg::Throw { id: u64::MAX, seq: 3, name: "Vini".into(), flight: F, note: None, look: None, battle: false },
            Msg::Throw { id: 7, seq: 4, name: "Vini".into(), flight: F, note: Some("bora almoçar?".into()), look: Some(Look { color: 0xff5b8def, size: 5 }), battle: false },
            Msg::Note { id: 7, seq: 5, text: "café?".into() },
            Msg::Back { id: 2, seq: 4, flight: F, pets: 2, whips: 5, won: None },
            Msg::Back { id: 2, seq: 6, flight: F, pets: 0, whips: 0, won: Some(true) },
            Msg::Throw { id: 7, seq: 7, name: "Vini".into(), flight: F, note: None, look: None, battle: true },
            Msg::Say { id: 2, text: "o Claude do Vini terminou!".into() },
            Msg::Recall { id: 9 },
            Msg::Ack { id: 9, seq: 4 },
            Msg::Bye { id: 9 },
        ];
        for m in all {
            assert_eq!(decode(encode(&m).as_bytes()), Some(m));
        }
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
        assert!(matches!(big, Msg::Throw { look: Some(Look { color: 0xffffffff, size: 8 }), .. }));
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

        assert!(b.send_back(1, F, 1, 3, Some(false), now));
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
        assert!(b.send_back(1, F, 0, 0, None, now));
        let (ea, _) = settle(&mut a, &mut b, &mut now);
        assert!(ea.iter().any(|e| matches!(e, Event::Returned { .. })), "{ea:?}");
    }
}
