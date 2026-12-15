//! Reuniões do Teams pelo link do calendário publicado (.ics) da conta da empresa: lê o
//! calendário, abre as repetições (toda semana, todo dia…), respeita fuso e reunião cancelada, e
//! avisa uns minutos antes e na hora. Tudo puro: o texto do .ics e a hora entram de fora.
//!
//! Horas são segundos Unix. "Parede" é a hora como aparece no relógio de um fuso, contada como
//! se fosse UTC; `utc = parede - deslocamento`.

use std::collections::HashMap;

/// Avisa estes minutos antes.
pub const LEAD_MIN: i64 = 5;
/// Olha até quantos dias para a frente (as repetições são abertas só até aqui).
const AHEAD_DAYS: i64 = 3;

#[derive(Clone, Debug, PartialEq)]
pub struct Meeting {
    pub start: i64,
    pub end: i64,
    pub title: String,
    /// Link para entrar na reunião do Teams, se o calendário mostrar.
    pub join: Option<String>,
}

/* ---------- Datas ---------- */

/// Dias desde 1970-01-01 (calendário gregoriano).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + if m <= 2 { 1 } else { 0 }, m, d)
}

/// 0 = domingo … 6 = sábado.
fn weekday(days: i64) -> i64 {
    (days + 4).rem_euclid(7)
}

fn days_in_month(y: i64, m: i64) -> i64 {
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    days_from_civil(ny, nm, 1) - days_from_civil(y, m, 1)
}

/// O n-ésimo dia da semana `wd` do mês (n < 0: contando do fim).
fn nth_weekday(y: i64, m: i64, n: i64, wd: i64) -> Option<i64> {
    if n > 0 {
        let first = days_from_civil(y, m, 1);
        let d = first + (wd - weekday(first)).rem_euclid(7) + 7 * (n - 1);
        (d < first + days_in_month(y, m)).then_some(d)
    } else {
        let last = days_from_civil(y, m, 1) + days_in_month(y, m) - 1;
        Some(last - (weekday(last) - wd).rem_euclid(7) - 7 * (-n - 1))
    }
}

/// "20261215T093000" (com ou sem Z) ou "20261215": (parede, é UTC, é só data).
fn parse_dt(v: &str) -> Option<(i64, bool, bool)> {
    let v = v.trim();
    let num = |s: &str| s.parse::<i64>().ok();
    let (y, m, d) = (num(v.get(0..4)?)?, num(v.get(4..6)?)?, num(v.get(6..8)?)?);
    let day = days_from_civil(y, m, d) * 86_400;
    if v.len() == 8 {
        return Some((day, false, true));
    }
    if v.as_bytes().get(8) != Some(&b'T') {
        return None;
    }
    let (h, mi, s) = (num(v.get(9..11)?)?, num(v.get(11..13)?)?, num(v.get(13..15)?)?);
    Some((day + h * 3600 + mi * 60 + s, v.ends_with('Z'), false))
}

fn weekday_code(s: &str) -> Option<i64> {
    ["SU", "MO", "TU", "WE", "TH", "FR", "SA"].iter().position(|c| *c == s).map(|p| p as i64)
}

/// "2TU" → (2, terça); "TU" → (0, terça); "-1SU" → (-1, domingo).
fn parse_byday(s: &str) -> Option<(i64, i64)> {
    let s = s.trim();
    let split = s.len().checked_sub(2)?;
    let wd = weekday_code(&s[split..])?;
    let n = if split == 0 { 0 } else { s[..split].parse().ok()? };
    Some((n, wd))
}

/* ---------- O arquivo ---------- */

#[derive(Default, Clone)]
struct Prop {
    params: HashMap<String, String>,
    value: String,
}

#[derive(Default)]
struct Block {
    name: String,
    props: Vec<(String, Prop)>,
    children: Vec<Block>,
}

impl Block {
    fn get(&self, name: &str) -> Option<&Prop> {
        self.props.iter().find(|(n, _)| n == name).map(|(_, p)| p)
    }
    fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Prop> + 'a {
        self.props.iter().filter(move |(n, _)| n == name).map(|(_, p)| p)
    }
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') | Some('N') => out.push('\n'),
                Some(o) => out.push(o),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn parse_blocks(text: &str) -> Block {
    // linhas dobradas: começam com espaço ou tab
    let mut lines: Vec<String> = Vec::new();
    for raw in text.split('\n') {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some(rest) = raw.strip_prefix(' ').or_else(|| raw.strip_prefix('\t')) {
            if let Some(last) = lines.last_mut() {
                last.push_str(rest);
                continue;
            }
        }
        lines.push(raw.to_string());
    }
    let mut stack = vec![Block { name: "ROOT".into(), ..Default::default() }];
    for line in lines {
        // o ':' que separa o valor é o primeiro fora de aspas
        let mut colon = None;
        let mut quoted = false;
        for (i, c) in line.char_indices() {
            match c {
                '"' => quoted = !quoted,
                ':' if !quoted => {
                    colon = Some(i);
                    break;
                }
                _ => {}
            }
        }
        let Some(colon) = colon else { continue };
        let (head, value) = (&line[..colon], &line[colon + 1..]);
        let mut parts = head.split(';');
        let name = parts.next().unwrap_or("").to_ascii_uppercase();
        match name.as_str() {
            "BEGIN" => stack.push(Block { name: value.trim().to_ascii_uppercase(), ..Default::default() }),
            "END" => {
                if stack.len() > 1 {
                    let b = stack.pop().unwrap();
                    stack.last_mut().unwrap().children.push(b);
                }
            }
            _ => {
                let params = parts
                    .filter_map(|p| p.split_once('='))
                    .map(|(k, v)| (k.to_ascii_uppercase(), v.trim_matches('"').to_string()))
                    .collect();
                stack.last_mut().unwrap().props.push((name, Prop { params, value: value.to_string() }));
            }
        }
    }
    while stack.len() > 1 {
        let b = stack.pop().unwrap();
        stack.last_mut().unwrap().children.push(b);
    }
    stack.pop().unwrap()
}

/* ---------- Fusos ---------- */

/// Regra de um lado do fuso (padrão ou horário de verão).
struct Side {
    /// Deslocamento depois da mudança, em segundos.
    to: i64,
    /// Mês e "n-ésimo dia da semana" da mudança, e a hora (parede) em que muda.
    rule: Option<(i64, i64, i64, i64)>,
}

struct Zone {
    standard: Side,
    daylight: Option<Side>,
}

fn parse_offset(v: &str) -> Option<i64> {
    let v = v.trim();
    let sign = if v.starts_with('-') { -1 } else { 1 };
    let v = v.trim_start_matches(['+', '-']);
    let h: i64 = v.get(0..2)?.parse().ok()?;
    let m: i64 = v.get(2..4)?.parse().ok()?;
    Some(sign * (h * 3600 + m * 60))
}

fn parse_side(b: &Block) -> Option<Side> {
    let to = parse_offset(&b.get("TZOFFSETTO")?.value)?;
    let time = b.get("DTSTART").and_then(|p| parse_dt(&p.value)).map_or(0, |(w, _, _)| w.rem_euclid(86_400));
    let rule = b.get("RRULE").and_then(|p| {
        let r = rrule(&p.value);
        let month: i64 = r.get("BYMONTH")?.parse().ok()?;
        let (n, wd) = parse_byday(r.get("BYDAY")?.split(',').next()?)?;
        Some((month, n, wd, time))
    });
    Some(Side { to, rule })
}

impl Zone {
    /// Deslocamento numa hora de parede.
    fn offset(&self, wall: i64) -> i64 {
        let Some(dl) = &self.daylight else { return self.standard.to };
        let (Some((m1, n1, w1, t1)), Some((m2, n2, w2, t2))) = (dl.rule, self.standard.rule) else { return self.standard.to };
        let (y, _, _) = civil_from_days(wall.div_euclid(86_400));
        let (Some(a), Some(b)) = (nth_weekday(y, m1, n1, w1), nth_weekday(y, m2, n2, w2)) else { return self.standard.to };
        let (start, end) = (a * 86_400 + t1, b * 86_400 + t2);
        let summer = if start < end { wall >= start && wall < end } else { wall >= start || wall < end };
        if summer {
            dl.to
        } else {
            self.standard.to
        }
    }
}

/// Fusos sem VTIMEZONE no arquivo (nomes IANA comuns), sem horário de verão.
fn known_zone(tzid: &str) -> Option<i64> {
    let h = match tzid {
        "America/Sao_Paulo" | "E. South America Standard Time" | "America/Fortaleza" | "America/Recife" | "America/Bahia" => -3,
        "America/Manaus" | "SA Western Standard Time" => -4,
        "Asia/Shanghai" | "China Standard Time" | "Asia/Hong_Kong" => 8,
        "UTC" | "Etc/UTC" | "GMT" => 0,
        _ => return None,
    };
    Some(h * 3600)
}

fn rrule(v: &str) -> HashMap<String, String> {
    v.split(';').filter_map(|p| p.split_once('=')).map(|(k, v)| (k.to_ascii_uppercase(), v.to_string())).collect()
}

/* ---------- Leitura ---------- */

struct Ctx<'a> {
    zones: &'a HashMap<String, Zone>,
    /// Deslocamento do PC agora (para horas sem fuso).
    local: i64,
}

impl Ctx<'_> {
    /// Hora de uma propriedade de data: (parede no fuso dela, UTC, é só data).
    fn time(&self, p: &Prop, value: &str) -> Option<(i64, i64, bool)> {
        let (wall, utc, date) = parse_dt(value)?;
        if utc {
            return Some((wall, wall, date));
        }
        let off = match p.params.get("TZID") {
            Some(id) => self.zones.get(id).map(|z| z.offset(wall)).or_else(|| known_zone(id)).unwrap_or(self.local),
            None => self.local,
        };
        Some((wall, wall - off, date))
    }

    fn to_utc(&self, p: &Prop, wall: i64) -> i64 {
        if p.value.trim().ends_with('Z') {
            return wall;
        }
        let off = match p.params.get("TZID") {
            Some(id) => self.zones.get(id).map(|z| z.offset(wall)).or_else(|| known_zone(id)).unwrap_or(self.local),
            None => self.local,
        };
        wall - off
    }
}

fn teams_link(text: &str) -> Option<String> {
    let i = text.find("https://teams.microsoft.com/l/meetup-join/").or_else(|| text.find("https://teams.live.com/meet/"))?;
    let end = text[i..].find(|c: char| c.is_whitespace() || matches!(c, '>' | '<' | '"' | ')' | ']')).map_or(text.len(), |e| i + e);
    Some(text[i..end].to_string())
}

fn cancelled(ev: &Block, title: &str) -> bool {
    let t = title.to_lowercase();
    ev.get("STATUS").is_some_and(|p| p.value.trim().eq_ignore_ascii_case("CANCELLED"))
        || ["canceled:", "cancelled:", "cancelado:", "cancelada:", "cancelado -", "cancelada -"].iter().any(|p| t.starts_with(p))
}

/// Reuniões do calendário que acabam depois de `now` e começam até alguns dias à frente,
/// em ordem. `local`: deslocamento do fuso do PC agora (segundos), para horas sem fuso.
pub fn meetings(ics: &str, now: i64, local: i64) -> Vec<Meeting> {
    let root = parse_blocks(ics);
    let cal = root.children.iter().find(|b| b.name == "VCALENDAR").unwrap_or(&root);
    let mut zones = HashMap::new();
    for z in cal.children.iter().filter(|b| b.name == "VTIMEZONE") {
        let Some(id) = z.get("TZID") else { continue };
        let std = z.children.iter().find(|b| b.name == "STANDARD").and_then(parse_side);
        let day = z.children.iter().find(|b| b.name == "DAYLIGHT").and_then(parse_side);
        if let Some(standard) = std.or_else(|| z.children.iter().find(|b| b.name == "DAYLIGHT").and_then(parse_side)) {
            zones.insert(id.value.clone(), Zone { standard, daylight: day });
        }
    }
    let ctx = Ctx { zones: &zones, local };
    let horizon = now + AHEAD_DAYS * 86_400;
    let events: Vec<&Block> = cal.children.iter().filter(|b| b.name == "VEVENT").collect();

    // repetições mudadas ou canceladas uma vez (RECURRENCE-ID): a original sai
    let mut moved: Vec<(String, i64)> = Vec::new();
    for ev in &events {
        if let (Some(uid), Some(rid)) = (ev.get("UID"), ev.get("RECURRENCE-ID")) {
            if let Some((_, utc, _)) = ctx.time(rid, &rid.value) {
                moved.push((uid.value.clone(), utc));
            }
        }
    }

    let mut out = Vec::new();
    for ev in events {
        let Some(dtstart) = ev.get("DTSTART") else { continue };
        let Some((wall0, start0, all_day)) = ctx.time(dtstart, &dtstart.value) else { continue };
        if all_day {
            continue;
        }
        let title = ev.get("SUMMARY").map(|p| unescape(&p.value)).unwrap_or_default();
        let title = if title.trim().is_empty() { "reunião".to_string() } else { title.trim().to_string() };
        if cancelled(ev, &title) {
            continue;
        }
        let len = match (ev.get("DTEND").and_then(|p| ctx.time(p, &p.value)), ev.get("DURATION")) {
            (Some((_, end, _)), _) => (end - start0).max(0),
            (None, Some(d)) => duration(&d.value).unwrap_or(1800),
            _ => 1800,
        };
        let join = ["X-MICROSOFT-SKYPETEAMSMEETINGURL", "X-MICROSOFT-ONLINEMEETINGEXTERNALLINK", "DESCRIPTION", "LOCATION", "URL"]
            .iter()
            .find_map(|n| ev.get(n).and_then(|p| teams_link(&unescape(&p.value))));
        let uid = ev.get("UID").map(|p| p.value.clone()).unwrap_or_default();
        let excluded: Vec<i64> = ev
            .all("EXDATE")
            .flat_map(|p| p.value.split(',').filter_map(|v| ctx.time(p, v).map(|t| t.1)).collect::<Vec<_>>())
            .collect();
        let is_override = ev.get("RECURRENCE-ID").is_some();

        let starts: Vec<i64> = match ev.get("RRULE") {
            Some(r) if !is_override => expand(&rrule(&r.value), wall0, now - len, horizon, &ctx, dtstart),
            _ => vec![start0],
        };
        for start in starts {
            if start + len <= now || start > horizon || excluded.contains(&start) {
                continue;
            }
            if !is_override && moved.iter().any(|(u, t)| *u == uid && *t == start) {
                continue;
            }
            out.push(Meeting { start, end: start + len, title: title.clone(), join: join.clone() });
        }
    }
    out.sort_by_key(|m| m.start);
    out.dedup_by(|a, b| a.start == b.start && a.title == b.title);
    out
}

/// "PT1H30M", "PT45M"…
fn duration(v: &str) -> Option<i64> {
    let v = v.trim().trim_start_matches(['+', 'P']);
    let mut total = 0;
    let mut n = String::new();
    let mut time = false;
    for c in v.chars() {
        match c {
            '0'..='9' => n.push(c),
            'T' => time = true,
            'W' => total += n.drain(..).collect::<String>().parse::<i64>().ok()? * 7 * 86_400,
            'D' => total += n.drain(..).collect::<String>().parse::<i64>().ok()? * 86_400,
            'H' if time => total += n.drain(..).collect::<String>().parse::<i64>().ok()? * 3600,
            'M' if time => total += n.drain(..).collect::<String>().parse::<i64>().ok()? * 60,
            'S' if time => total += n.drain(..).collect::<String>().parse::<i64>().ok()?,
            _ => return None,
        }
    }
    Some(total)
}

/// Abre as repetições (em hora de parede do fuso do evento) entre `from` e `to` (UTC).
fn expand(r: &HashMap<String, String>, wall0: i64, from: i64, to: i64, ctx: &Ctx, dtstart: &Prop) -> Vec<i64> {
    let interval = r.get("INTERVAL").and_then(|v| v.parse::<i64>().ok()).unwrap_or(1).max(1);
    let count = r.get("COUNT").and_then(|v| v.parse::<usize>().ok());
    let until = r.get("UNTIL").and_then(|v| parse_dt(v)).map(|(w, utc, date)| {
        if date {
            w + 86_399 - ctx.local
        } else if utc {
            w
        } else {
            ctx.to_utc(dtstart, w)
        }
    });
    let byday: Vec<(i64, i64)> = r.get("BYDAY").map(|v| v.split(',').filter_map(parse_byday).collect()).unwrap_or_default();
    let tod = wall0.rem_euclid(86_400);
    let day0 = wall0.div_euclid(86_400);
    let (y0, m0, d0) = civil_from_days(day0);

    let mut out = Vec::new();
    let mut n = 0usize;
    let mut take = |wall: i64, out: &mut Vec<i64>| -> bool {
        // devolve false quando acabou a regra
        if wall < wall0 {
            return true;
        }
        let utc = ctx.to_utc(dtstart, wall);
        if until.is_some_and(|u| utc > u) || count.is_some_and(|c| n >= c) || utc > to {
            return false;
        }
        n += 1;
        if utc + 86_400 >= from {
            out.push(utc);
        }
        true
    };
    // limite de voltas, para um calendário maluco não travar nada
    const MAX: i64 = 5000;
    match r.get("FREQ").map(String::as_str) {
        Some("DAILY") => {
            for k in 0..MAX {
                let day = day0 + k * interval;
                if !byday.is_empty() && !byday.iter().any(|&(_, wd)| wd == weekday(day)) {
                    if day * 86_400 > to + 3 * 86_400 {
                        break;
                    }
                    continue;
                }
                if !take(day * 86_400 + tod, &mut out) {
                    break;
                }
            }
        }
        Some("WEEKLY") => {
            let mut days: Vec<i64> = if byday.is_empty() { vec![weekday(day0)] } else { byday.iter().map(|&(_, wd)| wd).collect() };
            // semana começando na segunda
            days.sort_by_key(|wd| (wd + 6) % 7);
            let monday = day0 - (weekday(day0) + 6) % 7;
            'weeks: for k in 0..MAX {
                let week = monday + k * 7 * interval;
                for wd in &days {
                    let day = week + (wd + 6) % 7;
                    if !take(day * 86_400 + tod, &mut out) {
                        break 'weeks;
                    }
                }
            }
        }
        Some("MONTHLY") => {
            let bymd: Option<i64> = r.get("BYMONTHDAY").and_then(|v| v.split(',').next()?.parse().ok());
            for k in 0..MAX / 10 {
                let mi = (m0 - 1) + k * interval;
                let (y, m) = (y0 + mi.div_euclid(12), mi.rem_euclid(12) + 1);
                let day = match (bymd, byday.first()) {
                    (Some(md), _) if md > 0 && md <= days_in_month(y, m) => Some(days_from_civil(y, m, md)),
                    (Some(_), _) => None,
                    (None, Some(&(nth, wd))) if nth != 0 => {
                        let nth = r.get("BYSETPOS").and_then(|v| v.parse().ok()).unwrap_or(nth);
                        nth_weekday(y, m, nth, wd)
                    }
                    _ => (d0 <= days_in_month(y, m)).then(|| days_from_civil(y, m, d0)),
                };
                if let Some(day) = day {
                    if !take(day * 86_400 + tod, &mut out) {
                        break;
                    }
                }
            }
        }
        Some("YEARLY") => {
            for k in 0..200 {
                let y = y0 + k * interval;
                if d0 <= days_in_month(y, m0) && !take(days_from_civil(y, m0, d0) * 86_400 + tod, &mut out) {
                    break;
                }
            }
        }
        _ => out.push(ctx.to_utc(dtstart, wall0)),
    }
    out
}

/* ---------- Avisos ---------- */

/// O que falar das reuniões agora.
#[derive(Default)]
pub struct Agenda {
    pub list: Vec<Meeting>,
    /// (início, título, 0 = "daqui a pouco" / 1 = "começou") já avisados.
    said: Vec<(i64, String, u8)>,
}

pub struct Say {
    pub text: String,
    pub join: Option<String>,
}

impl Agenda {
    /// `now` em segundos Unix. Fala no máximo uma coisa por vez.
    pub fn tick(&mut self, now: i64) -> Option<Say> {
        self.said.retain(|(start, _, _)| *start > now - 86_400);
        for m in &self.list {
            let until = m.start - now;
            let stage = if until > 0 && until <= LEAD_MIN * 60 {
                0
            } else if until <= 0 && until > -120 {
                1
            } else {
                continue;
            };
            if self.said.iter().any(|(s, t, st)| *s == m.start && *t == m.title && *st >= stage) {
                continue;
            }
            // começou e o "daqui a pouco" nem saiu (PC desligado): só o "começou"
            self.said.push((m.start, m.title.clone(), stage));
            let title = short(&m.title);
            let mins = (until + 59) / 60;
            let text = match stage {
                0 if m.join.is_some() => format!("reunião em {mins} min: {title} (clica no balão para entrar)"),
                0 => format!("reunião em {mins} min: {title}"),
                _ if m.join.is_some() => format!("começou: {title}! clica no balão para entrar"),
                _ => format!("começou a reunião: {title}!"),
            };
            return Some(Say { text, join: m.join.clone() });
        }
        None
    }

    /// Próximas reuniões de hoje (para o menu).
    pub fn upcoming(&self, now: i64, n: usize) -> impl Iterator<Item = &Meeting> {
        self.list.iter().filter(move |m| m.end > now).take(n)
    }
}

fn short(t: &str) -> String {
    let t: String = t.chars().take(48).collect();
    if t.chars().count() == 48 {
        format!("{}…", t.trim_end())
    } else {
        t
    }
}

/// "14:30" na hora local.
pub fn clock(utc: i64, local: i64) -> String {
    let s = (utc + local).rem_euclid(86_400);
    format!("{:02}:{:02}", s / 3600, (s % 3600) / 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BRT: i64 = -3 * 3600;

    fn at(y: i64, m: i64, d: i64, h: i64, mi: i64) -> i64 {
        days_from_civil(y, m, d) * 86_400 + h * 3600 + mi * 60 - BRT
    }

    fn cal(events: &str) -> String {
        format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTIMEZONE\r\nTZID:E. South America Standard Time\r\nBEGIN:STANDARD\r\nDTSTART:16010101T000000\r\nTZOFFSETFROM:-0300\r\nTZOFFSETTO:-0300\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\n\
BEGIN:VTIMEZONE\r\nTZID:Pacific Standard Time\r\nBEGIN:STANDARD\r\nDTSTART:16010101T020000\r\nTZOFFSETFROM:-0700\r\nTZOFFSETTO:-0800\r\nRRULE:FREQ=YEARLY;INTERVAL=1;BYDAY=1SU;BYMONTH=11\r\nEND:STANDARD\r\n\
BEGIN:DAYLIGHT\r\nDTSTART:16010101T020000\r\nTZOFFSETFROM:-0800\r\nTZOFFSETTO:-0700\r\nRRULE:FREQ=YEARLY;INTERVAL=1;BYDAY=2SU;BYMONTH=3\r\nEND:DAYLIGHT\r\nEND:VTIMEZONE\r\n{events}END:VCALENDAR\r\n"
        )
    }

    #[test]
    fn dates_round_trip() {
        for d in [-1000, 0, 19_000, 20_437, 30_000] {
            let (y, m, dd) = civil_from_days(d);
            assert_eq!(days_from_civil(y, m, dd), d);
        }
        assert_eq!(weekday(days_from_civil(2026, 12, 15)), 2); // terça
        assert_eq!(nth_weekday(2026, 3, 2, 0), Some(days_from_civil(2026, 3, 8)));
        assert_eq!(nth_weekday(2026, 11, -1, 0), Some(days_from_civil(2026, 11, 29)));
    }

    #[test]
    fn single_meeting_with_zone_link_and_folded_lines() {
        let ics = cal("BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:Daily do time\r\nDTSTART;TZID=E. South America Standard Time:20261215T093000\r\nDTEND;TZID=E. South America Standard Time:20261215T094500\r\nDESCRIPTION:Entrar: https://teams.microsoft.com/l/meetup-join/19%3ameeting_abc\r\n def%40thread.v2/0?context=x\\nOutro texto\r\nEND:VEVENT\r\n");
        let m = meetings(&ics, at(2026, 12, 15, 8, 0), BRT);
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].start, at(2026, 12, 15, 9, 30));
        assert_eq!(m[0].end - m[0].start, 15 * 60);
        assert_eq!(m[0].title, "Daily do time");
        assert_eq!(m[0].join.as_deref(), Some("https://teams.microsoft.com/l/meetup-join/19%3ameeting_abcdef%40thread.v2/0?context=x"));
    }

    #[test]
    fn weekly_repeats_skip_exdate_moves_and_cancellations() {
        let tz = "TZID=E. South America Standard Time";
        let ics = cal(&format!(
            "BEGIN:VEVENT\r\nUID:w\r\nSUMMARY:Planning\r\nDTSTART;{tz}:20261102T140000\r\nDTEND;{tz}:20261102T150000\r\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE;INTERVAL=1\r\nEXDATE;{tz}:20261216T140000\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:w\r\nSUMMARY:Planning (mudou)\r\nRECURRENCE-ID;{tz}:20261214T140000\r\nDTSTART;{tz}:20261214T160000\r\nDTEND;{tz}:20261214T170000\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:c\r\nSUMMARY:Cancelado: 1:1\r\nDTSTART:20261214T180000Z\r\nDTEND:20261214T183000Z\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:d\r\nSUMMARY:Feriado\r\nDTSTART;VALUE=DATE:20261214\r\nEND:VEVENT\r\n"
        ));
        let now = at(2026, 12, 14, 8, 0);
        let m = meetings(&ics, now, BRT);
        let got: Vec<(i64, &str)> = m.iter().map(|m| (m.start, m.title.as_str())).collect();
        // segunda 14: a das 14h foi para as 16h; quarta 16: tirada; quinta não tem
        assert_eq!(got, vec![(at(2026, 12, 14, 16, 0), "Planning (mudou)")]);
        // na outra semana volta ao normal
        let m = meetings(&ics, at(2026, 12, 21, 8, 0), BRT);
        assert_eq!(m.iter().map(|m| m.start).collect::<Vec<_>>(), vec![at(2026, 12, 21, 14, 0), at(2026, 12, 23, 14, 0)]);
    }

    #[test]
    fn daily_with_count_until_and_other_zones() {
        let ics = cal(
            "BEGIN:VEVENT\r\nUID:d\r\nSUMMARY:Sync\r\nDTSTART:20261210T120000Z\r\nDURATION:PT30M\r\nRRULE:FREQ=DAILY;COUNT=5\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:p\r\nSUMMARY:Com a matriz\r\nDTSTART;TZID=Pacific Standard Time:20260701T080000\r\nDTEND;TZID=Pacific Standard Time:20260701T083000\r\nRRULE:FREQ=WEEKLY;BYDAY=TU;UNTIL=20271231T000000Z\r\nEND:VEVENT\r\n",
        );
        let m = meetings(&ics, at(2026, 12, 14, 0, 0), BRT);
        // 10..14 (5 vezes): só a do dia 14 ainda; e terça 15, 8h do Pacífico no inverno = 13h aqui
        let got: Vec<(i64, &str)> = m.iter().map(|m| (m.start, m.title.as_str())).collect();
        assert_eq!(got, vec![(at(2026, 12, 14, 9, 0), "Sync"), (at(2026, 12, 15, 13, 0), "Com a matriz")]);
        // no verão de lá (julho) é 12h aqui
        let m = meetings(&ics, at(2027, 7, 5, 0, 0), BRT);
        assert_eq!(m[0].start, at(2027, 7, 6, 12, 0));
    }

    #[test]
    fn warns_before_and_at_start_once() {
        let mut a = Agenda { list: vec![Meeting { start: 10_000, end: 11_800, title: "Daily".into(), join: Some("https://teams.microsoft.com/l/meetup-join/x".into()) }], ..Default::default() };
        assert!(a.tick(10_000 - 6 * 60).is_none());
        let s = a.tick(10_000 - 5 * 60).unwrap();
        assert!(s.text.starts_with("reunião em 5 min: Daily"), "{}", s.text);
        assert!(s.join.is_some());
        assert!(a.tick(10_000 - 60).is_none());
        assert!(a.tick(10_000).unwrap().text.starts_with("começou"));
        assert!(a.tick(10_030).is_none());
        // PC ligado depois que começou (mais de 2 min): nada
        let mut b = Agenda { list: a.list.clone(), ..Default::default() };
        assert!(b.tick(10_000 + 300).is_none());
    }

    #[test]
    fn junk_does_not_panic() {
        for junk in ["", "oi", "BEGIN:VEVENT\nDTSTART:2026", "BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART:20261215T100000\nRRULE:FREQ=WEEKLY;INTERVAL=0\nEND:VEVENT"] {
            let _ = meetings(junk, at(2026, 12, 15, 8, 0), BRT);
        }
    }
}
