//! Toca os sons da guerra, vários ao mesmo tempo. Roda numa thread própria: abrir a placa de som pode
//! demorar, e a janela não espera. Sem placa de som, fica quieto.

use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;
use windows_sys::Win32::Media::Audio::{
    waveOutClose, waveOutOpen, waveOutPrepareHeader, waveOutReset, waveOutUnprepareHeader, waveOutWrite, CALLBACK_NULL, HWAVEOUT, WAVEFORMATEX, WAVEHDR, WAVE_FORMAT_PCM, WAVE_MAPPER,
};

/// Sons ao mesmo tempo. Passou disso, o novo não toca.
const VOICES: usize = 8;
const HEADER: u32 = std::mem::size_of::<WAVEHDR>() as u32;
/// `WAVEHDR::dwFlags`: já acabou de tocar.
const DONE: u32 = 1;

/// Largar o misturador deixa o que está tocando terminar.
pub struct Mixer(Sender<Vec<i16>>);

/// Um som tocando. O Windows lê `data` e `header` enquanto toca: nenhum dos dois pode sair do lugar.
struct Voice {
    out: HWAVEOUT,
    header: Box<WAVEHDR>,
    _data: Vec<i16>,
}

impl Voice {
    fn start(mut data: Vec<i16>) -> Option<Voice> {
        let rate = crate::warsound::RATE;
        let format = WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 1, nSamplesPerSec: rate, nAvgBytesPerSec: rate * 2, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
        unsafe {
            let mut out: HWAVEOUT = std::mem::zeroed();
            if waveOutOpen(&mut out, WAVE_MAPPER, &format, 0, 0, CALLBACK_NULL) != 0 {
                return None;
            }
            let mut header: Box<WAVEHDR> = Box::new(std::mem::zeroed());
            header.lpData = data.as_mut_ptr().cast();
            header.dwBufferLength = data.len() as u32 * 2;
            let voice = &mut *header as *mut WAVEHDR;
            if waveOutPrepareHeader(out, voice, HEADER) != 0 || waveOutWrite(out, voice, HEADER) != 0 {
                waveOutUnprepareHeader(out, voice, HEADER);
                waveOutClose(out);
                return None;
            }
            Some(Voice { out, header, _data: data })
        }
    }

    fn done(&self) -> bool {
        // quem escreve aqui é o Windows
        unsafe { std::ptr::read_volatile(&raw const self.header.dwFlags) & DONE != 0 }
    }
}

impl Drop for Voice {
    fn drop(&mut self) {
        unsafe {
            waveOutReset(self.out);
            waveOutUnprepareHeader(self.out, &mut *self.header, HEADER);
            waveOutClose(self.out);
        }
    }
}

impl Mixer {
    pub fn new() -> Mixer {
        let (send, get) = channel();
        std::thread::spawn(move || run(get));
        Mixer(send)
    }

    /// Toca as amostras com este volume (0 a 1).
    pub fn play(&self, mut data: Vec<i16>, volume: f32) {
        data.iter_mut().for_each(|v| *v = (*v as f32 * volume) as i16);
        let _ = self.0.send(data);
    }
}

fn run(get: Receiver<Vec<i16>>) {
    let mut voices: Vec<Voice> = Vec::new();
    let mut open = true;
    while open || !voices.is_empty() {
        // parado, só espera; tocando, volta de vez em quando para fechar o que acabou
        let wait = Duration::from_millis(if voices.is_empty() { 60_000 } else { 60 });
        let next = if open { get.recv_timeout(wait) } else { Err(RecvTimeoutError::Timeout) };
        voices.retain(|v| !v.done());
        match next {
            Ok(data) if voices.len() < VOICES && !data.is_empty() => voices.extend(Voice::start(data)),
            Err(RecvTimeoutError::Disconnected) => open = false,
            _ if !open => std::thread::sleep(Duration::from_millis(60)),
            _ => {}
        }
    }
}
