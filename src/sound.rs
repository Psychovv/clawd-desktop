//! Sons (opcionais, desligados por padrão): bipinhos sintetizados aqui mesmo, em WAV na memória.
//! Nada de arquivo de som: o app toca os bytes. Os da guerra ficam em `warsound`.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sound {
    /// Embaixadinha: um "plim" que sobe com a contagem.
    Juggle(u32),
    /// Golpe no duelo.
    Hit,
    /// Recorde: fanfarrinha.
    Record,
    /// Cesta.
    Basket,
    /// Guerra: tiro, explosão e caiu na água.
    Shot,
    Boom,
    Splash,
}

const RATE: u32 = 22_050;

/// Notas (frequência em Hz, duração em ms) de cada som.
fn notes(s: Sound) -> Vec<(f32, u32)> {
    match s {
        Sound::Juggle(n) => {
            let step = (n.min(20) as f32) * 0.06;
            vec![(660.0 * 2f32.powf(step), 70)]
        }
        Sound::Hit => vec![(140.0, 60), (90.0, 50)],
        Sound::Record => vec![(523.0, 110), (659.0, 110), (784.0, 110), (1047.0, 240)],
        Sound::Basket => vec![(880.0, 60), (1175.0, 120)],
        Sound::Shot => vec![(420.0, 40), (300.0, 50)],
        Sound::Boom => vec![(110.0, 70), (75.0, 90), (52.0, 160)],
        Sound::Splash => vec![(500.0, 40), (330.0, 50), (220.0, 90)],
    }
}

/// O som em WAV (mono, 16 bits), baixinho.
pub fn wav(s: Sound) -> Vec<u8> {
    let mut samples: Vec<i16> = Vec::new();
    for (freq, ms) in notes(s) {
        let n = (RATE * ms / 1000) as usize;
        for i in 0..n {
            let t = i as f32 / RATE as f32;
            // onda quadrada suave (dá cara de videogame) com fade no fim de cada nota
            let wave = (t * freq * std::f32::consts::TAU).sin();
            let square = wave.signum() * 0.35 + wave * 0.65;
            let fade = (1.0 - i as f32 / n as f32).powf(1.5);
            let attack = (i as f32 / 60.0).min(1.0);
            samples.push((square * fade * attack * 0.22 * i16::MAX as f32) as i16);
        }
    }
    riff(&samples)
}

/// Amostras de 16 bits num arquivo WAV.
pub fn riff(samples: &[i16]) -> Vec<u8> {
    let data = samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_valid_short_wavs() {
        for s in [Sound::Juggle(1), Sound::Juggle(30), Sound::Hit, Sound::Record, Sound::Basket, Sound::Shot, Sound::Boom, Sound::Splash] {
            let w = wav(s);
            assert_eq!(&w[0..4], b"RIFF");
            assert_eq!(&w[8..12], b"WAVE");
            let size = u32::from_le_bytes([w[4], w[5], w[6], w[7]]) as usize;
            assert_eq!(size + 8, w.len());
            assert!(w.len() < 60_000, "{s:?} grande demais");
        }
        assert_ne!(wav(Sound::Juggle(1)), wav(Sound::Juggle(10)), "sobe com a contagem");
    }
}
