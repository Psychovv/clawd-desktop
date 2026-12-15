//! Lê as reuniões direto do app do Teams (o novo) no PC, sem login nem link: o Teams guarda o
//! calendário no IndexedDB do WebView2 dele, que é um LevelDB. Aqui tem o mínimo para ler isso:
//! tabelas `.ldb` (blocos com snappy), o diário `.log`, as chaves do IndexedDB do Chromium e os
//! valores no formato de clonagem do V8.
//!
//! Banco `Teams:calendar:*`, object store `calendar`; cada registro é um objeto com `startTime`
//! e `endTime` (datas), `subject`, `skypeTeamsMeetingUrl`, `isCancelled`, `eventType`…
//! Pode haver mais de um banco com esse nome (gerações): junta todos pelo `objectId`.
//!
//! Formato interno do Teams: pode mudar numa atualização. Qualquer coisa estranha é pulada
//! sem travar, e o resto continua funcionando.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::agenda::Meeting;

/* ---------- Bytes ---------- */

fn varint(b: &[u8], pos: &mut usize) -> Option<u64> {
    let mut v = 0u64;
    for shift in (0..64).step_by(7) {
        let byte = *b.get(*pos)?;
        *pos += 1;
        v |= ((byte & 0x7f) as u64) << shift;
        if byte < 0x80 {
            return Some(v);
        }
    }
    None
}

fn take<'a>(b: &'a [u8], pos: &mut usize, n: usize) -> Option<&'a [u8]> {
    let s = b.get(*pos..pos.checked_add(n)?)?;
    *pos += n;
    Some(s)
}

fn u32_le(b: &[u8], pos: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(pos..pos + 4)?.try_into().ok()?))
}

/* ---------- Snappy ---------- */

pub fn snappy(src: &[u8]) -> Option<Vec<u8>> {
    let mut pos = 0;
    let len = varint(src, &mut pos)? as usize;
    if len > 64 << 20 {
        return None;
    }
    let mut out = Vec::with_capacity(len);
    while pos < src.len() {
        let tag = src[pos];
        pos += 1;
        let (n, offset) = match tag & 3 {
            0 => {
                let mut n = (tag >> 2) as usize + 1;
                if n > 60 {
                    let extra = n - 60;
                    let mut v = 0usize;
                    for (i, &x) in take(src, &mut pos, extra)?.iter().enumerate() {
                        v |= (x as usize) << (8 * i);
                    }
                    n = v + 1;
                }
                out.extend_from_slice(take(src, &mut pos, n)?);
                continue;
            }
            1 => (((tag >> 2) & 7) as usize + 4, (((tag >> 5) as usize) << 8) | *take(src, &mut pos, 1)?.first()? as usize),
            2 => {
                let o = take(src, &mut pos, 2)?;
                ((tag >> 2) as usize + 1, u16::from_le_bytes([o[0], o[1]]) as usize)
            }
            _ => {
                let o = take(src, &mut pos, 4)?;
                ((tag >> 2) as usize + 1, u32::from_le_bytes([o[0], o[1], o[2], o[3]]) as usize)
            }
        };
        if offset == 0 || offset > out.len() {
            return None;
        }
        let start = out.len() - offset;
        for i in 0..n {
            let byte = out[start + i];
            out.push(byte);
        }
    }
    (out.len() == len).then_some(out)
}

/* ---------- LevelDB ---------- */

/// Uma entrada: chave do usuário, número de sequência e valor (`None` = apagada).
pub struct Entry {
    pub key: Vec<u8>,
    pub seq: u64,
    pub value: Option<Vec<u8>>,
}

/// Bloco de tabela (já descomprimido): entradas com prefixo compartilhado.
fn block_entries(block: &[u8], mut each: impl FnMut(&[u8], &[u8])) -> Option<()> {
    let n = block.len().checked_sub(4)?;
    let restarts = u32_le(block, n)? as usize;
    let end = n.checked_sub(restarts.checked_mul(4)?)?;
    let mut pos = 0;
    let mut key: Vec<u8> = Vec::new();
    while pos < end {
        let shared = varint(block, &mut pos)? as usize;
        let fresh = varint(block, &mut pos)? as usize;
        let vlen = varint(block, &mut pos)? as usize;
        if shared > key.len() {
            return None;
        }
        key.truncate(shared);
        key.extend_from_slice(take(block, &mut pos, fresh)?);
        let value = take(block, &mut pos, vlen)?;
        each(&key, value);
    }
    Some(())
}

/// Lê um bloco pelo "handle" (posição, tamanho): tira o snappy se tiver.
fn read_block(file: &[u8], handle: &[u8]) -> Option<Vec<u8>> {
    let mut p = 0;
    let off = varint(handle, &mut p)? as usize;
    let size = varint(handle, &mut p)? as usize;
    let data = file.get(off..off.checked_add(size)?)?;
    match *file.get(off + size)? {
        0 => Some(data.to_vec()),
        1 => snappy(data),
        _ => None,
    }
}

/// Chave interna: chave do usuário + 8 bytes (sequência << 8 | tipo).
fn internal(key: &[u8]) -> Option<(&[u8], u64, u8)> {
    let n = key.len().checked_sub(8)?;
    let tail = u64::from_le_bytes(key[n..].try_into().ok()?);
    Some((&key[..n], tail >> 8, (tail & 0xff) as u8))
}

/// Todas as entradas de uma tabela `.ldb`, passando pelo filtro.
pub fn read_table(file: &[u8], keep: &impl Fn(&[u8], Option<&[u8]>) -> bool, out: &mut Vec<Entry>) -> Option<()> {
    let footer = file.get(file.len().checked_sub(48)?..)?;
    if footer[40..] != 0xdb47_7524_8b80_fb57u64.to_le_bytes() {
        return None;
    }
    let mut p = 0;
    varint(footer, &mut p)?;
    varint(footer, &mut p)?;
    let start = p;
    varint(footer, &mut p)?;
    varint(footer, &mut p)?;
    let index = read_block(file, &footer[start..p])?;
    let mut handles = Vec::new();
    block_entries(&index, |_, h| handles.push(h.to_vec()))?;
    for h in handles {
        let Some(block) = read_block(file, &h) else { continue };
        block_entries(&block, |k, v| {
            if let Some((user, seq, kind)) = internal(k) {
                let value = (kind == 1).then_some(v);
                if keep(user, value) {
                    out.push(Entry { key: user.to_vec(), seq, value: value.map(<[u8]>::to_vec) });
                }
            }
        });
    }
    Some(())
}

/// Entradas do diário `.log` (o que ainda não foi para as tabelas).
pub fn read_log(file: &[u8], keep: &impl Fn(&[u8], Option<&[u8]>) -> bool, out: &mut Vec<Entry>) {
    const BLOCK: usize = 32 * 1024;
    let mut record = Vec::new();
    let mut pos = 0;
    while pos + 7 <= file.len() {
        let room = BLOCK - pos % BLOCK;
        if room < 7 {
            pos += room;
            continue;
        }
        let len = u16::from_le_bytes([file[pos + 4], file[pos + 5]]) as usize;
        let kind = file[pos + 6];
        let Some(data) = file.get(pos + 7..pos + 7 + len) else { break };
        pos += 7 + len;
        match kind {
            1 => {
                record.clear();
                record.extend_from_slice(data);
                batch(&record, keep, out);
            }
            2 => {
                record.clear();
                record.extend_from_slice(data);
            }
            3 => record.extend_from_slice(data),
            4 => {
                record.extend_from_slice(data);
                batch(&record, keep, out);
                record.clear();
            }
            // 0: resto de bloco zerado
            _ => pos += room.saturating_sub(7 + len),
        }
    }
}

fn batch(b: &[u8], keep: &impl Fn(&[u8], Option<&[u8]>) -> bool, out: &mut Vec<Entry>) -> Option<()> {
    let seq0 = u64::from_le_bytes(b.get(0..8)?.try_into().ok()?);
    let count = u32_le(b, 8)? as u64;
    let mut pos = 12;
    for i in 0..count {
        let kind = *b.get(pos)?;
        pos += 1;
        let klen = varint(b, &mut pos)? as usize;
        let key = take(b, &mut pos, klen)?;
        let value = if kind == 1 {
            let vlen = varint(b, &mut pos)? as usize;
            Some(take(b, &mut pos, vlen)?)
        } else {
            None
        };
        if keep(key, value) {
            out.push(Entry { key: key.to_vec(), seq: seq0 + i, value: value.map(<[u8]>::to_vec) });
        }
    }
    Some(())
}

/// A versão mais nova de cada chave (as apagadas somem).
pub fn latest(entries: Vec<Entry>) -> HashMap<Vec<u8>, Vec<u8>> {
    let mut best: HashMap<Vec<u8>, (u64, Option<Vec<u8>>)> = HashMap::new();
    for e in entries {
        match best.get(&e.key) {
            Some((seq, _)) if *seq >= e.seq => {}
            _ => {
                best.insert(e.key, (e.seq, e.value));
            }
        }
    }
    best.into_iter().filter_map(|(k, (_, v))| v.map(|v| (k, v))).collect()
}

/* ---------- Chaves do IndexedDB (Chromium) ---------- */

/// Prefixo das chaves: (banco, object store, índice) e onde começa o resto.
pub fn key_prefix(k: &[u8]) -> Option<(u64, u64, u64, usize)> {
    let first = *k.first()?;
    let (dl, sl, il) = ((first >> 5) as usize + 1, ((first >> 2) & 7) as usize + 1, (first & 3) as usize + 1);
    let int = |b: &[u8]| b.iter().rev().fold(0u64, |v, &x| (v << 8) | x as u64);
    let mut pos = 1;
    let db = int(take(k, &mut pos, dl)?);
    let store = int(take(k, &mut pos, sl)?);
    let index = int(take(k, &mut pos, il)?);
    Some((db, store, index, pos))
}

/// Texto com tamanho na frente (UTF-16 big-endian).
fn idb_string(b: &[u8], pos: &mut usize) -> Option<String> {
    let n = varint(b, pos)? as usize;
    let raw = take(b, pos, n.checked_mul(2)?)?;
    Some(String::from_utf16_lossy(&raw.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>()))
}

const DB_NAME: [u8; 5] = [0, 0, 0, 0, 201];
/// Metadados do banco: (banco, 0, 0) + 1 = nome do banco.
const DB_META_NAME: u8 = 1;
const STORE_META: u8 = 50;

/// Nome de banco: (nome, id).
fn db_name(key: &[u8], value: &[u8]) -> Option<(String, u64)> {
    let mut pos = DB_NAME.len();
    let _origin = idb_string(key, &mut pos)?;
    let name = idb_string(key, &mut pos)?;
    let id = value.iter().rev().fold(0u64, |v, &x| (v << 8) | x as u64);
    Some((name, id))
}

/// Nome do banco guardado nos metadados dele: (id, nome). Pega também gerações antigas do
/// mesmo banco, que a lista de nomes já não aponta.
fn db_meta_name(key: &[u8], value: &[u8]) -> Option<(String, u64)> {
    let (db, 0, 0, pos) = key_prefix(key)? else { return None };
    if *key.get(pos)? != DB_META_NAME || pos + 1 != key.len() {
        return None;
    }
    let name = String::from_utf16_lossy(&value.chunks(2).filter(|c| c.len() == 2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>());
    Some((name, db))
}

/// Nome de object store: (banco, store, nome).
fn store_name(key: &[u8], value: &[u8]) -> Option<(u64, u64, String)> {
    let (db, 0, 0, mut pos) = key_prefix(key)? else { return None };
    if *key.get(pos)? != STORE_META {
        return None;
    }
    pos += 1;
    let store = varint(key, &mut pos)?;
    if *key.get(pos)? != 0 || pos + 1 != key.len() {
        return None;
    }
    let name = String::from_utf16_lossy(&value.chunks(2).filter(|c| c.len() == 2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>());
    Some((db, store, name))
}

/* ---------- Valores do V8 ---------- */

#[derive(Clone, Debug, PartialEq)]
pub enum V {
    Undefined,
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    /// Milissegundos desde 1970 (UTC).
    Date(f64),
    Obj(Vec<(String, V)>),
    Arr(Vec<V>),
}

impl V {
    pub fn get(&self, key: &str) -> Option<&V> {
        match self {
            V::Obj(props) => props.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    fn str(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            V::Str(s) => Some(s),
            _ => None,
        }
    }
    fn date(&self, key: &str) -> Option<f64> {
        match self.get(key)? {
            V::Date(ms) => Some(*ms),
            _ => None,
        }
    }
    fn flag(&self, key: &str) -> bool {
        matches!(self.get(key), Some(V::Bool(true)))
    }
}

struct De<'a> {
    b: &'a [u8],
    pos: usize,
    depth: u32,
}

impl De<'_> {
    fn byte(&mut self) -> Option<u8> {
        let x = *self.b.get(self.pos)?;
        self.pos += 1;
        Some(x)
    }
    fn var(&mut self) -> Option<u64> {
        varint(self.b, &mut self.pos)
    }
    fn f64(&mut self) -> Option<f64> {
        Some(f64::from_le_bytes(take(self.b, &mut self.pos, 8)?.try_into().ok()?))
    }
    /// Pula o preenchimento (0x00) e devolve a próxima marca.
    fn tag(&mut self) -> Option<u8> {
        loop {
            let t = self.byte()?;
            if t != 0 {
                return Some(t);
            }
        }
    }
    fn peek_tag(&mut self) -> Option<u8> {
        while *self.b.get(self.pos)? == 0 {
            self.pos += 1;
        }
        self.b.get(self.pos).copied()
    }

    fn value(&mut self) -> Option<V> {
        self.depth += 1;
        if self.depth > 64 {
            return None;
        }
        let v = self.value_inner();
        self.depth -= 1;
        v
    }

    fn value_inner(&mut self) -> Option<V> {
        Some(match self.tag()? {
            b'_' | b'-' => V::Undefined,
            b'0' => V::Null,
            b'T' => V::Bool(true),
            b'F' => V::Bool(false),
            b'I' => {
                let z = self.var()?;
                V::Num(((z >> 1) as i64 ^ -((z & 1) as i64)) as f64)
            }
            b'U' => V::Num(self.var()? as f64),
            b'N' => V::Num(self.f64()?),
            b'D' => V::Date(self.f64()?),
            b'"' => {
                let n = self.var()? as usize;
                V::Str(take(self.b, &mut self.pos, n)?.iter().map(|&c| c as char).collect())
            }
            b'S' => {
                let n = self.var()? as usize;
                V::Str(String::from_utf8_lossy(take(self.b, &mut self.pos, n)?).into_owned())
            }
            b'c' => {
                let n = self.var()? as usize;
                let raw = take(self.b, &mut self.pos, n)?;
                V::Str(String::from_utf16_lossy(&raw.chunks(2).filter(|c| c.len() == 2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()))
            }
            b'^' => {
                self.var()?;
                V::Undefined
            }
            b'o' => V::Obj(self.props(b'{')?),
            b'A' => {
                let n = self.var()? as usize;
                let mut items = Vec::with_capacity(n.min(1024));
                for _ in 0..n {
                    items.push(self.value()?);
                }
                self.props(b'$')?;
                self.var()?;
                self.var()?;
                V::Arr(items)
            }
            b'a' => {
                self.var()?;
                let props = self.props(b'@')?;
                self.var()?;
                self.var()?;
                V::Arr(props.into_iter().map(|(_, v)| v).collect())
            }
            b';' => {
                // Map: pares até ':'
                loop {
                    if self.peek_tag()? == b':' {
                        self.byte();
                        self.var()?;
                        break V::Undefined;
                    }
                    self.value()?;
                    self.value()?;
                }
            }
            b'\'' => loop {
                if self.peek_tag()? == b',' {
                    self.byte();
                    self.var()?;
                    break V::Undefined;
                }
                self.value()?;
            },
            b'y' => V::Bool(true),
            b'x' => V::Bool(false),
            b'n' => V::Num(self.f64()?),
            b's' => self.value()?,
            b'?' => {
                self.var()?;
                self.value()?
            }
            b'B' => {
                let n = self.var()? as usize;
                take(self.b, &mut self.pos, n)?;
                V::Undefined
            }
            _ => return None,
        })
    }

    /// Propriedades até a marca de fim (seguida do número de propriedades).
    fn props(&mut self, end: u8) -> Option<Vec<(String, V)>> {
        let mut out = Vec::new();
        loop {
            if self.peek_tag()? == end {
                self.byte();
                if end == b'{' {
                    self.var()?;
                }
                // '$' e '@': quem chamou lê os dois números do fim
                return Some(out);
            }
            let key = match self.value()? {
                V::Str(s) => s,
                V::Num(n) => n.to_string(),
                _ => return None,
            };
            out.push((key, self.value()?));
        }
    }
}

/// Valor guardado pelo IndexedDB: versão, envelope do Blink, e o objeto do V8.
pub fn idb_value(b: &[u8]) -> Option<V> {
    let mut pos = 0;
    varint(b, &mut pos)?;
    loop {
        match *b.get(pos)? {
            0xff => {
                pos += 1;
                varint(b, &mut pos)?;
            }
            // marca do Blink com a posição e o tamanho de um anexo
            0xfe => pos += 13,
            0x00 => pos += 1,
            _ => break,
        }
    }
    De { b, pos, depth: 0 }.value()
}

/* ---------- Reuniões ---------- */

/// Reunião de um registro do calendário, se for para avisar.
pub fn meeting(v: &V) -> Option<(String, Meeting)> {
    let start = v.date("startTime")?;
    let end = v.date("endTime").unwrap_or(start + 30.0 * 60_000.0);
    if v.flag("isCancelled") || v.flag("isAllDayEvent") {
        return None;
    }
    // a série em si (as repetições vêm em registros próprios)
    if v.str("eventType") == Some("RecurringMaster") {
        return None;
    }
    if v.str("myResponseType") == Some("Declined") || v.str("showAs") == Some("Free") {
        return None;
    }
    // compromisso só seu, sem ninguém (bloqueio de agenda): não é reunião
    if v.flag("isAppointment") && !v.flag("isOnlineMeeting") {
        return None;
    }
    let title = v.str("subject").map(str::trim).filter(|s| !s.is_empty()).unwrap_or("reunião").to_string();
    let join = v.str("skypeTeamsMeetingUrl").filter(|u| u.starts_with("https://")).map(str::to_string);
    let id = v.str("objectId").map(str::to_string).unwrap_or_else(|| format!("{start}{title}"));
    Some((id, Meeting { start: (start / 1000.0) as i64, end: (end / 1000.0) as i64, title, join }))
}

/// Junta as reuniões de todos os registros (de todas as gerações do banco), sem repetir.
/// Só as que ainda não acabaram e começam nos próximos dias.
pub fn meetings_from(records: &[V], now: i64) -> Vec<Meeting> {
    let mut by_id: HashMap<String, Meeting> = HashMap::new();
    for v in records {
        let Some((id, m)) = meeting(v) else { continue };
        if m.end <= now || m.start > now + 3 * 86_400 {
            continue;
        }
        // a mesma reunião nas duas gerações: fica a que tem o link
        match by_id.get(&id) {
            Some(old) if old.join.is_some() && m.join.is_none() => {}
            _ => {
                by_id.insert(id, m);
            }
        }
    }
    let mut list: Vec<Meeting> = by_id.into_values().collect();
    list.sort_by(|a, b| (a.start, &a.title).cmp(&(b.start, &b.title)));
    list.dedup_by(|a, b| a.start == b.start && a.title == b.title);
    list
}

/// Registros do calendário numa pasta LevelDB do IndexedDB do Teams.
pub fn records(dir: &Path) -> Result<Vec<V>, String> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("não consegui abrir a pasta do Teams ({e})"))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| matches!(p.extension().and_then(|x| x.to_str()), Some("ldb" | "log" | "sst")))
        .collect();
    files.sort();
    // só o que interessa: nomes de banco e de store, registros com cara de reunião, e apagadas
    let keep = |k: &[u8], v: Option<&[u8]>| -> bool {
        match v {
            None => key_prefix(k).is_some_and(|(_, _, index, _)| index == 1),
            Some(v) => {
                k.starts_with(&DB_NAME)
                    || key_prefix(k).is_some_and(|(_, s, i, p)| s == 0 && i == 0 && matches!(k.get(p), Some(&STORE_META | &DB_META_NAME)))
                    || (contains(v, b"startTime") && contains(v, b"subject"))
            }
        }
    };
    let mut entries = Vec::new();
    for f in &files {
        let Ok(bytes) = std::fs::read(f) else { continue };
        if f.extension().is_some_and(|x| x == "log") {
            read_log(&bytes, &keep, &mut entries);
        } else {
            read_table(&bytes, &keep, &mut entries);
        }
    }
    let live = latest(entries);
    let mut dbs: Vec<u64> = live
        .iter()
        .filter_map(|(k, v)| if k.starts_with(&DB_NAME) { db_name(k, v) } else { db_meta_name(k, v) })
        .filter(|(name, _)| name.starts_with("Teams:calendar"))
        .map(|(_, id)| id)
        .collect();
    dbs.sort_unstable();
    dbs.dedup();
    if dbs.is_empty() {
        return Err("o Teams ainda não guardou o calendário (abra o calendário no Teams uma vez)".into());
    }
    let stores: Vec<(u64, u64)> =
        live.iter().filter_map(|(k, v)| store_name(k, v)).filter(|(db, _, name)| dbs.contains(db) && name == "calendar").map(|(db, s, _)| (db, s)).collect();
    Ok(live
        .iter()
        .filter(|(k, _)| {
            key_prefix(k).is_some_and(|(db, store, index, _)| index == 1 && dbs.contains(&db) && (stores.contains(&(db, store)) || (stores.is_empty() && store == 1)))
        })
        .filter_map(|(_, v)| idb_value(v))
        .collect())
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// Pastas do IndexedDB do Teams neste usuário (`LOCALAPPDATA`).
pub fn find_dirs(local_app_data: &Path) -> Vec<PathBuf> {
    let base = local_app_data.join("Packages").join("MSTeams_8wekyb3d8bbwe").join("LocalCache").join("Microsoft").join("MSTeams").join("EBWebView");
    let mut out = Vec::new();
    let Ok(profiles) = std::fs::read_dir(&base) else { return out };
    for p in profiles.flatten() {
        let Ok(dbs) = std::fs::read_dir(p.path().join("IndexedDB")) else { continue };
        for d in dbs.flatten() {
            let name = d.file_name().to_string_lossy().to_lowercase();
            if name.contains("teams") && name.ends_with(".indexeddb.leveldb") {
                out.push(d.path());
            }
        }
    }
    out.sort();
    out
}

/// Tudo junto: as próximas reuniões do Teams deste PC.
pub fn read_meetings(local_app_data: &Path, now: i64) -> Result<Vec<Meeting>, String> {
    let dirs = find_dirs(local_app_data);
    if dirs.is_empty() {
        return Err("não achei o Teams novo neste PC".into());
    }
    let mut all = Vec::new();
    let mut last_err = None;
    for d in dirs {
        match records(&d) {
            Ok(r) => all.extend(r),
            Err(e) => last_err = Some(e),
        }
    }
    if all.is_empty() {
        if let Some(e) = last_err {
            return Err(e);
        }
    }
    Ok(meetings_from(&all, now))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put_var(out: &mut Vec<u8>, mut v: u64) {
        while v >= 0x80 {
            out.push((v as u8) | 0x80);
            v >>= 7;
        }
        out.push(v as u8);
    }

    /// Objeto V8 simples (como o Teams guarda), dentro do envelope do IndexedDB e do Blink.
    fn v8_obj(props: &[(&str, V)]) -> Vec<u8> {
        fn val(out: &mut Vec<u8>, v: &V) {
            match v {
                V::Str(s) if s.is_ascii() => {
                    out.push(b'"');
                    put_var(out, s.len() as u64);
                    out.extend_from_slice(s.as_bytes());
                }
                V::Str(s) => {
                    let units: Vec<u16> = s.encode_utf16().collect();
                    if out.len() % 2 == 0 {
                        out.push(0); // preenchimento para alinhar
                    }
                    out.push(b'c');
                    put_var(out, units.len() as u64 * 2);
                    for u in units {
                        out.extend_from_slice(&u.to_le_bytes());
                    }
                }
                V::Date(ms) => {
                    out.push(b'D');
                    out.extend_from_slice(&ms.to_le_bytes());
                }
                V::Bool(b) => out.push(if *b { b'T' } else { b'F' }),
                V::Num(n) => {
                    out.push(b'I');
                    let z = ((*n as i64) << 1) ^ ((*n as i64) >> 63);
                    put_var(out, z as u64);
                }
                V::Obj(p) => {
                    out.push(b'o');
                    for (k, v) in p {
                        val(out, &V::Str(k.clone()));
                        val(out, v);
                    }
                    out.push(b'{');
                    put_var(out, p.len() as u64);
                }
                _ => out.push(b'_'),
            }
        }
        let mut out = vec![0x10, 0xff, 0x15, 0xfe];
        out.extend_from_slice(&[0; 12]);
        out.extend_from_slice(&[0xff, 0x0f]);
        val(&mut out, &V::Obj(props.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()));
        out
    }

    fn utf16be(s: &str) -> Vec<u8> {
        let mut out = Vec::new();
        put_var(&mut out, s.encode_utf16().count() as u64);
        for u in s.encode_utf16() {
            out.extend_from_slice(&u.to_be_bytes());
        }
        out
    }

    /// Bloco de tabela sem compressão (todas as chaves por inteiro).
    fn block(entries: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
        let mut b = Vec::new();
        for (k, v) in entries {
            put_var(&mut b, 0);
            put_var(&mut b, k.len() as u64);
            put_var(&mut b, v.len() as u64);
            b.extend_from_slice(k);
            b.extend_from_slice(v);
        }
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(&1u32.to_le_bytes());
        b
    }

    fn ikey(user: &[u8], seq: u64, kind: u8) -> Vec<u8> {
        let mut k = user.to_vec();
        k.extend_from_slice(&((seq << 8) | kind as u64).to_le_bytes());
        k
    }

    /// Tabela `.ldb` com um bloco de dados (sem compressão) e o índice.
    fn table(entries: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
        let data = block(entries);
        let mut file = data.clone();
        file.extend_from_slice(&[0, 0, 0, 0, 0]);
        let mut handle = Vec::new();
        put_var(&mut handle, 0);
        put_var(&mut handle, data.len() as u64);
        let index = block(&[(entries.last().unwrap().0.clone(), handle)]);
        let index_at = file.len();
        file.extend_from_slice(&index);
        file.extend_from_slice(&[0, 0, 0, 0, 0]);
        let mut footer = Vec::new();
        put_var(&mut footer, 0);
        put_var(&mut footer, 0);
        put_var(&mut footer, index_at as u64);
        put_var(&mut footer, index.len() as u64);
        footer.resize(40, 0);
        footer.extend_from_slice(&0xdb47_7524_8b80_fb57u64.to_le_bytes());
        file.extend_from_slice(&footer);
        file
    }

    /// Diário `.log` com um lote.
    fn log(seq: u64, ops: &[(&[u8], Option<&[u8]>)]) -> Vec<u8> {
        let mut b = seq.to_le_bytes().to_vec();
        b.extend_from_slice(&(ops.len() as u32).to_le_bytes());
        for (k, v) in ops {
            b.push(v.is_some() as u8);
            put_var(&mut b, k.len() as u64);
            b.extend_from_slice(k);
            if let Some(v) = v {
                put_var(&mut b, v.len() as u64);
                b.extend_from_slice(v);
            }
        }
        let mut out = vec![0, 0, 0, 0];
        out.extend_from_slice(&(b.len() as u16).to_le_bytes());
        out.push(1);
        out.extend_from_slice(&b);
        out
    }

    const NOW_MS: f64 = 1_797_336_000_000.0; // 2026-12-15 09:00 de Brasília

    fn reuniao(id: &str, title: &str, start_min: f64, extra: &[(&str, V)]) -> Vec<u8> {
        let mut p = vec![
            ("objectId", V::Str(id.into())),
            ("subject", V::Str(title.into())),
            ("startTime", V::Date(NOW_MS + start_min * 60_000.0)),
            ("endTime", V::Date(NOW_MS + (start_min + 30.0) * 60_000.0)),
            ("utcOffset", V::Num(-180.0)),
            ("isOnlineMeeting", V::Bool(true)),
            ("eventType", V::Str("Occurrence".into())),
        ];
        for (k, v) in extra {
            p.retain(|(old, _)| old != k);
            p.push((k, v.clone()));
        }
        v8_obj(&p)
    }

    fn record_key(db: u8, id: &str) -> Vec<u8> {
        let mut k = vec![0x00, db, 1, 1, 0x01];
        k.extend_from_slice(&utf16be(id));
        k
    }

    #[test]
    fn snappy_literals_and_copies() {
        // "abcabcabcabcX": literal "abc", cópia de 9 a 3 para trás, literal "X"
        let src = [13, 0b0000_1000, b'a', b'b', b'c', (5 << 2) | 1, 3, 0, b'X'];
        assert_eq!(snappy(&src).unwrap(), b"abcabcabcabcX");
        assert_eq!(snappy(&[5, 0, b'a']), None, "curto demais");
        assert_eq!(snappy(&[4, 1, 9]), None, "cópia antes do começo");
    }

    #[test]
    fn v8_values_with_unicode_and_nesting() {
        let bytes = v8_obj(&[
            ("subject", V::Str("Revisão do código ✅".into())),
            ("startTime", V::Date(NOW_MS)),
            ("isCancelled", V::Bool(true)),
            ("utcOffset", V::Num(-180.0)),
            ("skypeTeamsDataObj", V::Obj(vec![("mid".into(), V::Num(0.0))])),
        ]);
        let v = idb_value(&bytes).unwrap();
        assert_eq!(v.str("subject"), Some("Revisão do código ✅"));
        assert_eq!(v.date("startTime"), Some(NOW_MS));
        assert!(v.flag("isCancelled"));
        assert_eq!(v.get("utcOffset"), Some(&V::Num(-180.0)));
        assert!(idb_value(&[0x10, 0xff, 0x0f, b'!']).is_none(), "marca desconhecida");
    }

    #[test]
    fn idb_keys() {
        assert_eq!(key_prefix(&[0x00, 143, 1, 1, 9]), Some((143, 1, 1, 4)));
        // banco de dois bytes (id 300)
        assert_eq!(key_prefix(&[0b0010_0000, 0x2c, 0x01, 1, 1]), Some((300, 1, 1, 5)));
        let mut k = DB_NAME.to_vec();
        k.extend_from_slice(&utf16be("https_teams.microsoft.com_0@1"));
        k.extend_from_slice(&utf16be("Teams:calendar:react-web-client:a:b:en-us"));
        assert_eq!(db_name(&k, &[143]), Some(("Teams:calendar:react-web-client:a:b:en-us".into(), 143)));
    }

    /// O banco inteiro de mentira: duas gerações, a tabela e o diário, apagada, cancelada, série.
    #[test]
    fn reads_meetings_from_a_fake_teams_folder() {
        let dir = std::env::temp_dir().join(format!("clawd-teams-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let name_key = |db: u8, name: &str| {
            let mut k = DB_NAME.to_vec();
            k.extend_from_slice(&utf16be("https_teams.microsoft.com_0@1"));
            k.extend_from_slice(&utf16be(name));
            (k, vec![db])
        };
        let store_key = |db: u8, store: u8, name: &str| {
            let k = vec![0x00, db, 0, 0, STORE_META, store, 0];
            let v: Vec<u8> = name.encode_utf16().flat_map(|u| u.to_be_bytes()).collect();
            (k, v)
        };
        let link = ("skypeTeamsMeetingUrl", V::Str("https://teams.microsoft.com/l/meetup-join/XXX?context=YYY".into()));
        let mut rows: Vec<(Vec<u8>, Vec<u8>, u64)> = vec![];
        let meta_name = |db: u8, name: &str| (vec![0x00, db, 0, 0, DB_META_NAME], name.encode_utf16().flat_map(|u| u.to_be_bytes()).collect::<Vec<u8>>());
        let cal = "Teams:calendar:react-web-client:a:b:en-us";
        // a lista de nomes só aponta para a geração nova; a velha aparece nos metadados dela
        for (k, v) in [name_key(143, cal), name_key(7, "Teams:chats"), meta_name(50, cal), meta_name(143, cal), meta_name(7, "Teams:chats")] {
            rows.push((k, v, 1));
        }
        for (k, v) in [store_key(50, 1, "calendar"), store_key(143, 1, "calendar"), store_key(143, 2, "channel-calendar")] {
            rows.push((k, v, 1));
        }
        // geração velha com o link; a nova, sem link, da mesma reunião
        rows.push((record_key(50, "daily"), reuniao("daily", "Daily", 30.0, &[link.clone()]), 5));
        rows.push((record_key(143, "daily"), reuniao("daily", "Daily", 30.0, &[]), 6));
        rows.push((record_key(143, "cancelada"), reuniao("cancelada", "Planning", 60.0, &[("isCancelled", V::Bool(true))]), 7));
        rows.push((record_key(143, "serie"), reuniao("serie", "Série", 90.0, &[("eventType", V::Str("RecurringMaster".into()))]), 8));
        rows.push((record_key(143, "recusei"), reuniao("recusei", "Chata", 100.0, &[("myResponseType", V::Str("Declined".into()))]), 9));
        rows.push((record_key(143, "ontem"), reuniao("ontem", "Ontem", -24.0 * 60.0, &[]), 10));
        rows.push((record_key(143, "apagada"), reuniao("apagada", "Apagada", 120.0, &[]), 11));
        rows.push((record_key(143, "mudou"), reuniao("mudou", "Antes", 150.0, &[]), 12));
        // reunião de canal (outro store) e de outro banco: não entram
        let mut canal = record_key(143, "canal");
        canal[2] = 2;
        rows.push((canal, reuniao("canal", "Canal", 45.0, &[]), 13));
        rows.push((record_key(7, "chat"), reuniao("chat", "Chat", 45.0, &[]), 14));
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        let entries: Vec<(Vec<u8>, Vec<u8>)> = rows.iter().map(|(k, v, s)| (ikey(k, *s, 1), v.clone())).collect();
        std::fs::write(dir.join("000005.ldb"), table(&entries)).unwrap();
        // o diário (mais novo): apaga uma, muda o título de outra, cria uma de amanhã
        let novo = reuniao("mudou", "Depois", 150.0, &[link.clone()]);
        let amanha = reuniao("amanha", "Amanhã cedo", 24.0 * 60.0, &[link]);
        let apagada = record_key(143, "apagada");
        let (mudou, amanha_k) = (record_key(143, "mudou"), record_key(143, "amanha"));
        let ops: [(&[u8], Option<&[u8]>); 3] = [(&apagada, None), (&mudou, Some(&novo)), (&amanha_k, Some(&amanha))];
        std::fs::write(dir.join("000006.log"), log(100, &ops)).unwrap();
        std::fs::write(dir.join("LOCK"), b"").unwrap();

        let recs = records(&dir).unwrap();
        let list = meetings_from(&recs, (NOW_MS / 1000.0) as i64);
        let got: Vec<(i64, &str, bool)> = list.iter().map(|m| ((m.start - (NOW_MS / 1000.0) as i64) / 60, m.title.as_str(), m.join.is_some())).collect();
        assert_eq!(got, vec![(30, "Daily", true), (150, "Depois", true), (24 * 60, "Amanhã cedo", true)]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_teams_is_a_clear_error() {
        let dir = std::env::temp_dir().join(format!("clawd-sem-teams-{}", std::process::id()));
        assert!(read_meetings(&dir, 0).unwrap_err().contains("Teams"));
    }

    #[test]
    fn garbage_files_do_not_panic() {
        let keep = |_: &[u8], _: Option<&[u8]>| true;
        let mut out = Vec::new();
        for junk in [&b""[..], &[0u8; 47], &[0xffu8; 200], &table(&[(ikey(b"k", 1, 1), b"v".to_vec())])[..30]] {
            read_table(junk, &keep, &mut out);
            read_log(junk, &keep, &mut out);
        }
        let _ = idb_value(&[0xff; 64]);
        let _ = snappy(&[0xff; 64]);
    }
}

/// Testa com o Teams de verdade (no WSL, por exemplo):
/// `CLAWD_TEAMS_DIR=/mnt/c/Users/<você>/AppData/Local cargo test teams_real -- --ignored --nocapture`
#[cfg(test)]
#[test]
#[ignore]
fn teams_real() {
    let Ok(dir) = std::env::var("CLAWD_TEAMS_DIR") else { return };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    for d in find_dirs(Path::new(&dir)) {
        let t = std::time::Instant::now();
        match records(&d) {
            Ok(r) => println!("{}: {} registros em {:?}", d.display(), r.len(), t.elapsed()),
            Err(e) => println!("{}: {e}", d.display()),
        }
    }
    match read_meetings(Path::new(&dir), now) {
        Ok(list) => {
            println!("{} reuniões nos próximos 3 dias:", list.len());
            for m in list {
                println!("  {} ({} min) {} {}", crate::agenda::clock(m.start, -3 * 3600), (m.end - m.start) / 60, m.title, if m.join.is_some() { "[link]" } else { "" });
            }
        }
        Err(e) => println!("erro: {e}"),
    }
}
