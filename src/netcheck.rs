//! "Testar conexão": junta o que se sabe da rede (placas, firewall, ping, respostas dos colegas) e
//! diz o que está errado, com um código (E01, E02…) e o que fazer. Aqui só tem a lógica; quem
//! pergunta as coisas ao Windows é `win/lan_win.rs`. Os códigos estão explicados em docs/guia/online.md.

use std::net::{IpAddr, Ipv4Addr};

use crate::net::{Health, Probe, PORT};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Error,
    Warn,
    Ok,
}

/// Um resultado do teste.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub level: Level,
    /// "E04"; vazio quando está tudo certo.
    pub code: &'static str,
    pub title: String,
    /// O que fazer (vazio se nada).
    pub fix: String,
}

impl Check {
    fn new(level: Level, code: &'static str, title: impl Into<String>, fix: impl Into<String>) -> Check {
        Check { level, code, title: title.into(), fix: fix.into() }
    }
}

/// Tipo da rede no Windows (cada um tem as suas regras de firewall).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    Public,
    Private,
    Domain,
}

impl Profile {
    /// Como aparece nas regras do firewall e no PowerShell.
    pub fn from_name(s: &str) -> Option<Profile> {
        match s.trim() {
            "Public" => Some(Profile::Public),
            "Private" => Some(Profile::Private),
            "Domain" | "DomainAuthenticated" => Some(Profile::Domain),
            _ => None,
        }
    }
}

/// Uma placa de rede ligada, com IPv4.
#[derive(Clone, Debug, PartialEq)]
pub struct NetIf {
    pub index: u32,
    pub name: String,
    pub ip: Ipv4Addr,
    /// Tamanho da máscara (24 = 255.255.255.0).
    pub bits: u32,
    pub profile: Option<Profile>,
}

fn mask(bits: u32) -> u32 {
    if bits == 0 {
        0
    } else {
        u32::MAX << (32 - bits.min(32))
    }
}

impl NetIf {
    pub fn broadcast(&self) -> Ipv4Addr {
        Ipv4Addr::from(u32::from(self.ip) | !mask(self.bits))
    }

    pub fn contains(&self, ip: Ipv4Addr) -> bool {
        (u32::from(self.ip) ^ u32::from(ip)) & mask(self.bits) == 0
    }

    /// Vizinhos para procurar um por um: a rede toda, ou só os 254 mais perto se ela for grande.
    pub fn neighbors(&self) -> Vec<Ipv4Addr> {
        let me = u32::from(self.ip);
        let m = mask(self.bits.max(24));
        ((me & m)..=(me | !m)).map(Ipv4Addr::from).filter(|&ip| ip != self.ip && u32::from(ip) & !m != 0 && u32::from(ip) | m != u32::MAX).collect()
    }
}

/// Placas que servem para achar colegas (169.254.x.x é "não ganhei IP do roteador").
pub fn usable(nets: &[NetIf]) -> impl Iterator<Item = &NetIf> {
    nets.iter().filter(|n| !n.ip.is_link_local())
}

/* ---------- Firewall ---------- */

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Firewall {
    /// Não deu para ler.
    #[default]
    Unknown,
    Off,
    Allowed,
    /// Tem regra bloqueando o Clawd (alguém clicou em Cancelar na pergunta do Windows).
    Blocked,
    /// Nenhuma regra libera o Clawd neste tipo de rede.
    NoRule,
    /// "Bloquear todas as conexões de entrada" ligado.
    BlockAll,
}

/// Regra do firewall como o Windows guarda no registro:
/// `v2.31|Action=Block|Active=TRUE|Dir=In|Protocol=17|Profile=Private|App=C:\…\clawd.exe|Name=…|`.
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub allow: bool,
    pub app: Option<String>,
    /// Vazio: qualquer tipo de rede.
    pub profiles: Vec<Profile>,
}

/// Só interessam as regras ligadas, de entrada, que valem para a porta UDP do Clawd.
pub fn parse_rule(text: &str) -> Option<Rule> {
    let mut rule = Rule { allow: false, app: None, profiles: Vec::new() };
    let (mut action, mut active, mut inbound) = (false, false, false);
    let mut ports: Vec<&str> = Vec::new();
    for part in text.split('|') {
        let Some((key, value)) = part.split_once('=') else { continue };
        match key {
            "Action" => {
                action = true;
                rule.allow = value.eq_ignore_ascii_case("Allow");
            }
            "Active" => active = value.eq_ignore_ascii_case("TRUE"),
            "Dir" => inbound = value.eq_ignore_ascii_case("In"),
            "Protocol" if value != "17" => return None,
            "Profile" => rule.profiles.extend(Profile::from_name(value)),
            "App" => rule.app = Some(value.to_string()),
            k if k.starts_with("LPort") => ports.push(value),
            _ => {}
        }
    }
    let port_ok = |p: &&str| match p.split_once('-') {
        Some((a, b)) => matches!((a.parse::<u16>(), b.parse::<u16>()), (Ok(a), Ok(b)) if (a..=b).contains(&PORT)),
        None => p.parse() == Ok(PORT),
    };
    let ours = if ports.is_empty() { rule.app.is_some() } else { ports.iter().any(port_ok) };
    (action && active && inbound && ours).then_some(rule)
}

/// O que as regras dizem do Clawd em `exe`, na rede de tipo `profile` (bloqueio ganha de liberação).
pub fn firewall_verdict(rules: &[Rule], exe: &str, profile: Option<Profile>) -> Firewall {
    let exe = exe.to_lowercase();
    let mine = |r: &&Rule| {
        r.app.as_ref().is_none_or(|a| a.to_lowercase() == exe) && (r.profiles.is_empty() || profile.is_none_or(|p| r.profiles.contains(&p)))
    };
    let mut found = Firewall::NoRule;
    for r in rules.iter().filter(mine) {
        if !r.allow {
            return Firewall::Blocked;
        }
        found = Firewall::Allowed;
    }
    found
}

/* ---------- O teste ---------- */

/// O que se descobriu de um colega (IP adicionado à mão ou que já apareceu).
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub ip: Ipv4Addr,
    /// Nome, se está online agora no Clawd.
    pub online: Option<String>,
    /// Ping do Windows: tempo médio e quantos de `PINGS` se perderam. `None`: nenhum voltou.
    pub ping: Option<(u32, u32)>,
    /// Existe um aparelho com esse IP na rede (ARP). `None`: não dá para saber daqui.
    pub present: Option<bool>,
    pub probe: Probe,
}

pub const PINGS: u32 = 4;

#[derive(Clone, Debug, Default)]
pub struct Facts {
    pub nets: Vec<NetIf>,
    pub firewall: Firewall,
    pub targets: Vec<Target>,
    pub health: Health,
    /// Colegas online: nome, tempo de resposta (ms) e quanto se perde (%).
    pub peers: Vec<(String, Option<u32>, u32)>,
}

/// Erro ao abrir a porta, ao ligar o modo online.
pub fn port_check(os_error: Option<i32>, text: &str) -> Check {
    match os_error {
        // WSAEADDRINUSE (e o equivalente do Linux, nos testes)
        Some(10048 | 98) => Check::new(
            Level::Error,
            "E01",
            format!("A porta UDP {PORT} já está em uso neste PC"),
            "Outro programa (ou outro Clawd, talvez em outro usuário do Windows) está usando. Feche-o ou reinicie o PC.",
        ),
        // WSAEACCES
        Some(10013) => Check::new(
            Level::Error,
            "E02",
            format!("O Windows não deixou usar a porta UDP {PORT}"),
            "Reinicie o PC: às vezes o Hyper-V, o WSL ou o Docker reservam a porta. Se continuar, veja o antivírus.",
        ),
        _ => Check::new(Level::Error, "E02", format!("Não consegui abrir a porta UDP {PORT}"), text.to_string()),
    }
}

/// O que dá para concluir, do mais grave para o que está certo.
pub fn judge(f: &Facts) -> Vec<Check> {
    use Level::*;
    let mut out = Vec::new();
    let nets: Vec<&NetIf> = usable(&f.nets).collect();
    if nets.is_empty() {
        let (title, fix) = if f.nets.is_empty() {
            ("Este PC não está em nenhuma rede", "Conecte no mesmo Wi-Fi ou cabo do seu colega.")
        } else {
            ("O roteador não deu um IP para este PC", "Desligue e ligue o Wi-Fi (ou o cabo). Se não resolver, reinicie o roteador.")
        };
        out.push(Check::new(Error, "E03", title, fix));
        return out;
    }
    for n in &nets {
        out.push(Check::new(Ok, "", format!("Seu IP: {} ({})", n.ip, n.name), ""));
    }

    // se já tem colega online, o firewall não está impedindo tudo: vira só aviso
    let connected = !f.peers.is_empty();
    let grave = if connected { Warn } else { Error };
    let public = nets.iter().any(|n| n.profile == Some(Profile::Public));
    match f.firewall {
        Firewall::Blocked => out.push(Check::new(grave, "E04", "O firewall deste PC está bloqueando o Clawd", "Clique em Liberar no firewall.")),
        Firewall::NoRule => out.push(Check::new(
            grave,
            "E05",
            if public { "O firewall não liberou o Clawd em redes públicas" } else { "O firewall ainda não liberou o Clawd" },
            "Clique em Liberar no firewall. O seu colega precisa fazer o mesmo teste no PC dele.",
        )),
        Firewall::BlockAll => out.push(Check::new(
            grave,
            "E06",
            "O Windows está bloqueando todas as conexões de entrada",
            "Em Segurança do Windows → Firewall, abra a sua rede e desligue \"Bloquear todas as conexões de entrada\".",
        )),
        Firewall::Allowed => out.push(Check::new(Ok, "", "Firewall do Windows: Clawd liberado", "")),
        Firewall::Off => out.push(Check::new(Ok, "", "Firewall do Windows: desligado", "")),
        Firewall::Unknown => {}
    }
    if public && !connected && f.firewall != Firewall::Off {
        out.push(Check::new(
            Warn,
            "E07",
            "O Windows trata esta rede como pública",
            "Se for a rede de casa ou do trabalho, mude para Rede privada em Configurações → Rede e Internet → Propriedades.",
        ));
    }
    if let (Some(code), false) = (f.health.send_error, connected) {
        out.push(Check::new(
            Warn,
            "E14",
            format!("O Windows recusou alguns envios (erro {code})"),
            "Uma VPN ou o antivírus pode estar segurando a rede local. Desligue por um instante e teste de novo.",
        ));
    }

    for t in &f.targets {
        out.push(judge_target(t, &nets));
    }
    for (name, ms, lost) in &f.peers {
        let time = ms.map_or(String::new(), |ms| format!(" · resposta em {ms} ms"));
        if *lost >= 15 || ms.is_some_and(|ms| ms >= 200) {
            out.push(Check::new(
                Warn,
                "E15",
                format!("Conexão ruim com {name}: {lost}% perdido{time}"),
                "Cheguem mais perto do roteador, usem o Wi-Fi de 5 GHz ou o cabo, e pausem downloads.",
            ));
        } else {
            out.push(Check::new(Ok, "", format!("{name} está online{time}"), ""));
        }
    }
    if !connected && f.targets.is_empty() {
        out.push(Check::new(
            Error,
            "E13",
            "Procurei na rede toda e nenhum Clawd respondeu",
            "Seu colega precisa estar com o modo online ligado. Peça o IP que aparece na aba Online dele, clique em Conectar por IP e façam o teste nos dois PCs.",
        ));
    }
    out.sort_by_key(|c| c.level);
    out
}

fn judge_target(t: &Target, nets: &[&NetIf]) -> Check {
    use Level::*;
    let ip = t.ip;
    let ping = match t.ping {
        Some((ms, 0)) => format!("ping {} ms", ms.max(1)),
        Some((ms, lost)) => format!("ping {} ms, {lost} de {PINGS} perdidos", ms.max(1)),
        None => "sem ping".to_string(),
    };
    if nets.iter().any(|n| n.ip == ip) {
        return Check::new(Error, "E08", format!("{ip} é o IP deste PC"), "Use o IP do seu colega (aparece na aba Online dele).");
    }
    if let Some(name) = &t.online {
        return Check::new(Ok, "", format!("{ip} ({name}): conectado, {ping}"), "");
    }
    if let Probe::Answer(ms) = t.probe {
        return Check::new(Ok, "", format!("{ip}: o Clawd de lá respondeu em {ms} ms, {ping}"), "Deve aparecer na lista em alguns segundos.");
    }
    if t.probe == Probe::Refused {
        return Check::new(Error, "E12", format!("{ip}: achei o PC, mas o Clawd está fechado lá"), "Peça para o seu colega abrir o Clawd e ligar o modo online.");
    }
    if t.present == Some(true) || t.ping.is_some() {
        return Check::new(
            Error,
            "E11",
            format!("{ip}: achei o PC ({ping}), mas o Clawd de lá não respondeu"),
            "No PC do colega: ligar o modo online, atualizar o Clawd e clicar em Testar conexão para liberar o firewall. Antivírus com firewall próprio também bloqueia.",
        );
    }
    if !nets.iter().any(|n| n.contains(ip)) {
        let mine = nets.first().map(|n| n.ip.to_string()).unwrap_or_default();
        return Check::new(
            Error,
            "E09",
            format!("{ip} parece estar em outra rede (o seu IP é {mine})"),
            "Confira se os dois estão no mesmo Wi-Fi: rede de convidados, repetidor, 4G e VPN separam os PCs.",
        );
    }
    Check::new(
        Error,
        "E10",
        format!("{ip}: nenhum aparelho com esse IP respondeu"),
        "Confira o IP (ele muda às vezes) e se o PC está ligado. Se estiver certo, o roteador pode estar isolando os aparelhos (\"isolamento de AP\" ou rede de convidados).",
    )
}

/// Dá para resolver com o botão "Liberar no firewall"?
pub fn can_fix(checks: &[Check]) -> bool {
    checks.iter().any(|c| matches!(c.code, "E04" | "E05"))
}

/// Texto para mandar para alguém (botão "Copiar").
pub fn report(checks: &[Check], health: &Health, log: &[String]) -> String {
    let mut out = format!("Clawd {} — teste de conexão\r\n\r\n", crate::update::VERSION);
    for c in checks {
        let mark = match c.level {
            Level::Error => "ERRO",
            Level::Warn => "AVISO",
            Level::Ok => "OK",
        };
        let code = if c.code.is_empty() { String::new() } else { format!(" {}", c.code) };
        out.push_str(&format!("[{mark}{code}] {}\r\n", c.title));
        if !c.fix.is_empty() {
            out.push_str(&format!("    {}\r\n", c.fix));
        }
    }
    let err = health.send_error.map_or("nenhum".to_string(), |e| e.to_string());
    out.push_str(&format!("\r\nMensagens: {} enviadas, {} recebidas, {} envios com falha (último erro: {err})\r\n", health.sent, health.heard, health.failed));
    if !log.is_empty() {
        out.push_str("\r\nO que aconteceu:\r\n");
        for line in log {
            out.push_str(&format!("- {line}\r\n"));
        }
    }
    out
}

/// IP digitado em "Conectar por IP". Aceita espaços em volta e a porta do Clawd no fim.
pub fn parse_ip(text: &str) -> Option<IpAddr> {
    let text = text.trim();
    let text = text.strip_suffix(&format!(":{PORT}")).unwrap_or(text);
    let ip: Ipv4Addr = text.parse().ok()?;
    (!ip.is_unspecified() && !ip.is_loopback() && !ip.is_broadcast() && !ip.is_multicast()).then_some(IpAddr::V4(ip))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXE: &str = r"C:\Users\Vini\Downloads\clawd.exe";

    fn net(ip: [u8; 4], bits: u32) -> NetIf {
        NetIf { index: 1, name: "Wi-Fi".into(), ip: ip.into(), bits, profile: Some(Profile::Private) }
    }

    fn facts() -> Facts {
        Facts { nets: vec![net([192, 168, 0, 36], 24)], firewall: Firewall::Allowed, ..Facts::default() }
    }

    fn target(ip: [u8; 4]) -> Target {
        Target { ip: ip.into(), online: None, ping: None, present: Some(false), probe: Probe::Silent }
    }

    fn codes(f: &Facts) -> Vec<&'static str> {
        judge(f).iter().filter(|c| c.level != Level::Ok).map(|c| c.code).collect()
    }

    #[test]
    fn network_math() {
        let n = net([192, 168, 80, 36], 23);
        assert_eq!(n.broadcast(), Ipv4Addr::new(192, 168, 81, 255));
        assert!(n.contains([192, 168, 81, 9].into()) && !n.contains([192, 168, 82, 9].into()));
        // rede grande: só os 254 mais perto, sem o próprio IP
        let near = n.neighbors();
        assert_eq!(near.len(), 253);
        assert!(!near.contains(&n.ip) && near.contains(&[192, 168, 80, 1].into()) && !near.contains(&[192, 168, 80, 255].into()));
        assert_eq!(net([10, 0, 0, 1], 30).neighbors(), vec![Ipv4Addr::new(10, 0, 0, 2)]);
    }

    #[test]
    fn firewall_rules_from_the_registry() {
        let rule = |action: &str, profile: &str, extra: &str| {
            parse_rule(&format!(r"v2.31|Action={action}|Active=TRUE|Dir=In|Protocol=17|{profile}App=C:\users\vini\downloads\clawd.exe|{extra}Name=clawd.exe|"))
        };
        let allow = rule("Allow", "Profile=Private|", "").unwrap();
        let block = rule("Block", "Profile=Private|Profile=Public|", "").unwrap();
        let v = |rules: &[Rule], p| firewall_verdict(rules, EXE, p);
        assert_eq!(v(std::slice::from_ref(&allow), Some(Profile::Private)), Firewall::Allowed);
        assert_eq!(v(std::slice::from_ref(&allow), Some(Profile::Public)), Firewall::NoRule);
        assert_eq!(v(std::slice::from_ref(&allow), None), Firewall::Allowed);
        assert_eq!(v(&[allow, block], Some(Profile::Private)), Firewall::Blocked, "bloqueio ganha");
        assert_eq!(v(&[], None), Firewall::NoRule);
        // porta: só interessa a do Clawd
        assert!(rule("Allow", "", "LPort=47474|").is_some());
        assert!(rule("Allow", "", "LPort2_10=47000-48000|").is_some());
        assert!(rule("Allow", "", "LPort=80|").is_none());
        // desligada, de saída, TCP ou de outro programa
        assert!(parse_rule(&format!("v2.31|Action=Allow|Active=FALSE|Dir=In|App={EXE}|")).is_none());
        assert!(parse_rule(&format!("v2.31|Action=Allow|Active=TRUE|Dir=Out|App={EXE}|")).is_none());
        assert!(parse_rule(&format!("v2.31|Action=Allow|Active=TRUE|Dir=In|Protocol=6|App={EXE}|")).is_none());
        let other = parse_rule(r"v2.31|Action=Block|Active=TRUE|Dir=In|App=C:\outro.exe|").unwrap();
        assert_eq!(v(&[other], None), Firewall::NoRule);
        assert_eq!(parse_rule("lixo"), None);
    }

    #[test]
    fn each_problem_has_its_code() {
        assert_eq!(port_check(Some(10048), "").code, "E01");
        assert_eq!(port_check(Some(10013), "").code, "E02");
        assert_eq!(codes(&Facts::default()), ["E03"]);
        assert_eq!(codes(&Facts { nets: vec![net([169, 254, 3, 4], 16)], ..Facts::default() }), ["E03"]);
        assert_eq!(codes(&facts()), ["E13"], "ninguém respondeu");
        assert_eq!(codes(&Facts { firewall: Firewall::Blocked, ..facts() }), ["E04", "E13"]);
        assert_eq!(codes(&Facts { firewall: Firewall::BlockAll, ..facts() }), ["E06", "E13"]);
        let mut public = Facts { firewall: Firewall::NoRule, ..facts() };
        public.nets[0].profile = Some(Profile::Public);
        assert_eq!(codes(&public), ["E05", "E13", "E07"], "erros antes dos avisos");
        assert!(can_fix(&judge(&public)) && !can_fix(&judge(&facts())));

        let one = |t: Target| codes(&Facts { targets: vec![t], ..facts() });
        assert_eq!(one(target([192, 168, 0, 36])), ["E08"]);
        assert_eq!(one(Target { present: None, ..target([10, 0, 0, 5]) }), ["E09"]);
        assert_eq!(one(target([192, 168, 0, 50])), ["E10"]);
        assert_eq!(one(Target { present: Some(true), ..target([192, 168, 0, 50]) }), ["E11"]);
        assert_eq!(one(Target { ping: Some((3, 0)), present: None, ..target([10, 0, 0, 5]) }), ["E11"], "outra sub-rede, mas o ping chega");
        assert_eq!(one(Target { probe: Probe::Refused, ..target([192, 168, 0, 50]) }), ["E12"]);
        assert!(one(Target { probe: Probe::Answer(9), ..target([192, 168, 0, 50]) }).is_empty());
    }

    #[test]
    fn a_connected_friend_calms_the_test_down() {
        let f = Facts { peers: vec![("Ana".into(), Some(12), 0)], firewall: Firewall::NoRule, ..facts() };
        assert!(judge(&f).iter().all(|c| c.level != Level::Error));
        let bad = Facts { peers: vec![("Ana".into(), Some(30), 40)], ..facts() };
        assert_eq!(codes(&bad), ["E15"]);
    }

    #[test]
    fn the_report_has_codes_and_what_happened() {
        let f = Facts { firewall: Firewall::Blocked, ..facts() };
        let text = report(&judge(&f), &Health { sent: 5, failed: 1, send_error: Some(10051), ..Health::default() }, &["há 3 s: Ana entrou".into()]);
        for part in ["[ERRO E04]", "[OK] Seu IP: 192.168.0.36", "5 enviadas", "10051", "há 3 s: Ana entrou"] {
            assert!(text.contains(part), "{part}: {text}");
        }
    }

    #[test]
    fn typed_ips() {
        let ok = Some(IpAddr::V4(Ipv4Addr::new(192, 168, 0, 20)));
        assert_eq!(parse_ip(" 192.168.0.20 "), ok);
        assert_eq!(parse_ip("192.168.0.20:47474"), ok);
        for bad in ["", "192.168.0", "127.0.0.1", "0.0.0.0", "255.255.255.255", "fe80::1", "ana"] {
            assert_eq!(parse_ip(bad), None, "{bad}");
        }
    }
}
