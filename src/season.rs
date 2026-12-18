//! Datas comemorativas: qual enfeite ele usa em cada época do ano (gorro de Papai Noel em
//! dezembro, orelhas de coelho na Páscoa…), o que cai em volta dele (neve, confete) e o que
//! ele fala no dia.

/// Época do ano com enfeite.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Season {
    #[default]
    None,
    /// Dezembro: gorro e neve.
    Christmas,
    /// 31/12 e 1º/1: chapéu de festa e confete.
    NewYear,
    /// Sábado de Carnaval até a Quarta-feira de Cinzas: plumas e confete.
    Carnival,
    /// Semana da Páscoa: orelhas de coelho.
    Easter,
    /// Junho: chapéu de palha de festa junina.
    June,
    /// Última semana de outubro: chapéu de bruxa.
    Halloween,
}

/// O que cai em volta dele.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fall {
    Snow,
    Confetti,
}

impl Season {
    /// Nome para o painel ("" quando não é época de nada).
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn name(self) -> &'static str {
        match self {
            Season::None => "",
            Season::Christmas => "Natal 🎄",
            Season::NewYear => "Ano Novo 🎉",
            Season::Carnival => "Carnaval 🎊",
            Season::Easter => "Páscoa 🐰",
            Season::June => "Festa junina 🌽",
            Season::Halloween => "Halloween 🎃",
        }
    }

    pub fn fall(self) -> Option<Fall> {
        match self {
            Season::Christmas => Some(Fall::Snow),
            Season::NewYear | Season::Carnival => Some(Fall::Confetti),
            _ => None,
        }
    }

    /// Quanto o enfeite sobe acima da cabeça (em pixels do sprite), para o balão não ficar em cima.
    pub fn above_head(self) -> f32 {
        match self {
            Season::None => 0.0,
            Season::June => 2.0,
            Season::Christmas => 3.0,
            Season::NewYear | Season::Carnival => 4.0,
            Season::Easter | Season::Halloween => 5.0,
        }
    }
}

/// Domingo de Páscoa do ano (mês, dia), pelo cálculo de Meeus/Jones/Butcher.
pub fn easter(year: i32) -> (u32, u32) {
    let a = year % 19;
    let b = year / 100;
    let c = year % 100;
    let d = b / 4;
    let e = b % 4;
    let f = (b + 8) / 25;
    let g = (b - f + 1) / 3;
    let h = (19 * a + b - d - g + 15) % 30;
    let i = c / 4;
    let k = c % 4;
    let l = (32 + 2 * e + 2 * i - h - k) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let month = (h + l - 7 * m + 114) / 31;
    let day = (h + l - 7 * m + 114) % 31 + 1;
    (month as u32, day as u32)
}

/// Dias desde 1970-01-01 (calendário gregoriano).
fn days(year: i32, month: u32, day: u32) -> i64 {
    crate::agenda::days_from_civil(year as i64, month as i64, day as i64)
}

/// Enfeite do dia, a partir de `day` no formato AAAAMMDD.
pub fn of(day: u32) -> Season {
    let (y, m, d) = ((day / 10_000) as i32, day / 100 % 100, day % 100);
    if (m == 12 && d == 31) || (m == 1 && d == 1) {
        return Season::NewYear;
    }
    if m == 12 {
        return Season::Christmas;
    }
    let today = days(y, m, d);
    let (em, ed) = easter(y);
    let e = days(y, em, ed);
    // Carnaval: terça é 47 dias antes da Páscoa; vai do sábado até a Quarta-feira de Cinzas
    if (e - 50..=e - 46).contains(&today) {
        return Season::Carnival;
    }
    if (e - 7..=e).contains(&today) {
        return Season::Easter;
    }
    if m == 6 {
        return Season::June;
    }
    if m == 10 && d >= 25 {
        return Season::Halloween;
    }
    Season::None
}

/// Frase do dia, quando é um dia especial (só uma vez por dia; quem chama controla).
pub fn greeting(day: u32) -> Option<&'static str> {
    let (y, m, d) = ((day / 10_000) as i32, day / 100 % 100, day % 100);
    let (em, ed) = easter(y);
    Some(match (m, d) {
        (12, 24) => "feliz véspera de Natal! 🎄",
        (12, 25) => "feliz Natal! 🎅🎁",
        (12, 31) => "último dia do ano! bora virar? 🎆",
        (1, 1) => "feliz ano novo! 🎉",
        (10, 31) => "doces ou travessuras? 🎃",
        (6, 24) => "olha pro céu, meu amor! é São João! 🔥",
        _ if (m, d) == (em, ed) => "feliz Páscoa! cadê o chocolate? 🐰",
        _ if of(day) == Season::Carnival => "é Carnaval! 🎊",
        _ if m == 12 && d < 24 => "tá chegando o Natal! 🎄",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easter_dates_match_the_calendar() {
        assert_eq!(easter(2024), (3, 31));
        assert_eq!(easter(2025), (4, 20));
        assert_eq!(easter(2026), (4, 5));
        assert_eq!(easter(2027), (3, 28));
    }

    #[test]
    fn each_time_of_year_has_its_look() {
        assert_eq!(of(20261218), Season::Christmas);
        assert_eq!(of(20261231), Season::NewYear);
        assert_eq!(of(20270101), Season::NewYear);
        assert_eq!(of(20270102), Season::None);
        // Carnaval 2026: terça 17/2
        assert_eq!(of(20260214), Season::Carnival);
        assert_eq!(of(20260218), Season::Carnival);
        assert_eq!(of(20260219), Season::None);
        assert_eq!(of(20260405), Season::Easter);
        assert_eq!(of(20260329), Season::Easter);
        assert_eq!(of(20260615), Season::June);
        assert_eq!(of(20261031), Season::Halloween);
        assert_eq!(of(20260815), Season::None);
    }

    #[test]
    fn special_days_have_a_line() {
        assert!(greeting(20261225).unwrap().contains("Natal"));
        assert!(greeting(20260405).unwrap().contains("Páscoa"));
        assert!(greeting(20260815).is_none());
    }
}
