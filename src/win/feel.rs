//! O que ele percebe no Windows: quantas teclas por segundo (nunca quais), o volume que está
//! tocando (medidor de pico do áudio, o mesmo do mixer de volume) e o título da janela da frente
//! (vídeo ou reunião). A conta fica em `senses`.

use std::ffi::c_void;
use std::ptr::null_mut;

use windows_sys::core::GUID;
use windows_sys::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW};

use crate::senses::{is_meeting, is_video, Ears, Keys, Senses};

const CLSID_ENUMERATOR: GUID = GUID::from_u128(0xbcde0395_e52f_467c_8e3d_c4579291692e);
const IID_ENUMERATOR: GUID = GUID::from_u128(0xa95664d2_9614_4f35_a746_de8db63617e6);
const IID_METER: GUID = GUID::from_u128(0xc02216f6_8c67_4b5b_9d00_d008e73e0064);

/// Teclas que contam: letras, números, espaço, Enter e Backspace.
fn counted(vk: usize) -> bool {
    matches!(vk, 0x08 | 0x0D | 0x20 | 0x30..=0x39 | 0x41..=0x5A)
}

type Vtbl = *const *const c_void;

/// Chama o método `slot` da tabela do objeto COM.
unsafe fn method(obj: *mut c_void, slot: usize) -> *const c_void {
    *(*(obj as *const Vtbl)).add(slot)
}

unsafe fn release(obj: *mut c_void) {
    if !obj.is_null() {
        let f: unsafe extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(method(obj, 2));
        f(obj);
    }
}

/// Medidor de pico do alto-falante padrão.
struct Meter {
    obj: *mut c_void,
}

impl Meter {
    fn open() -> Option<Meter> {
        unsafe {
            let mut en: *mut c_void = null_mut();
            if CoCreateInstance(&CLSID_ENUMERATOR, null_mut(), CLSCTX_ALL, &IID_ENUMERATOR, &mut en) < 0 || en.is_null() {
                return None;
            }
            // IMMDeviceEnumerator::GetDefaultAudioEndpoint(eRender, eMultimedia, &device)
            let get: unsafe extern "system" fn(*mut c_void, i32, i32, *mut *mut c_void) -> i32 = std::mem::transmute(method(en, 4));
            let mut dev: *mut c_void = null_mut();
            let ok = get(en, 0, 1, &mut dev) >= 0 && !dev.is_null();
            release(en);
            if !ok {
                return None;
            }
            // IMMDevice::Activate(IID_IAudioMeterInformation, CLSCTX_ALL, null, &meter)
            let activate: unsafe extern "system" fn(*mut c_void, *const GUID, u32, *const c_void, *mut *mut c_void) -> i32 =
                std::mem::transmute(method(dev, 3));
            let mut meter: *mut c_void = null_mut();
            let ok = activate(dev, &IID_METER, CLSCTX_ALL, std::ptr::null(), &mut meter) >= 0 && !meter.is_null();
            release(dev);
            ok.then_some(Meter { obj: meter })
        }
    }

    fn peak(&self) -> Option<f32> {
        unsafe {
            let get: unsafe extern "system" fn(*mut c_void, *mut f32) -> i32 = std::mem::transmute(method(self.obj, 3));
            let mut v = 0.0f32;
            (get(self.obj, &mut v) >= 0).then_some(v)
        }
    }
}

impl Drop for Meter {
    fn drop(&mut self) {
        unsafe { release(self.obj) };
    }
}

pub struct Feel {
    keys: Keys,
    down: [bool; 256],
    ears: Ears,
    meter: Option<Meter>,
    /// Quando tentar abrir o medidor de novo (troca de fone, som desligado).
    meter_at: u64,
    level: f32,
    beat_at: u64,
    title_at: u64,
    video: bool,
    call: bool,
    focus: u64,
}

impl Feel {
    pub fn new() -> Feel {
        unsafe { CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) };
        Feel { keys: Keys::default(), down: [false; 256], ears: Ears::default(), meter: None, meter_at: 0, level: 0.0, beat_at: 0, title_at: 0, video: false, call: false, focus: 0 }
    }

    /// Mede tudo; `agenda_meeting` é a agenda do Teams dizendo que tem reunião agora.
    pub fn sense(&mut self, agenda_meeting: bool, now: u64) -> Senses {
        // teclado: só conta quantas foram apertadas desde a última olhada
        let mut n = 0;
        for vk in 0..256usize {
            if !counted(vk) {
                continue;
            }
            let on = unsafe { GetAsyncKeyState(vk as i32) } as u16 & 0x8000 != 0;
            if on && !self.down[vk] {
                n += 1;
            }
            self.down[vk] = on;
        }
        if n > 0 {
            self.keys.press(n, now);
        }

        // som: a cada passo (o relógio roda de 16 a 250 ms)
        if now >= self.meter_at {
            // fone novo vira o padrão: reabre de vez em quando
            self.meter = Meter::open();
            self.meter_at = now + 30_000;
        }
        let peak = self.meter.as_ref().and_then(Meter::peak);
        if peak.is_none() {
            self.meter = None;
        }
        let (level, beat) = self.ears.hear(peak.unwrap_or(0.0), now);
        self.level = level;
        if beat {
            self.beat_at = now;
        }

        // janela da frente: vídeo ou chamada
        self.focus = unsafe { GetForegroundWindow() } as usize as u64;
        if now >= self.title_at {
            self.title_at = now + 1500;
            let title = foreground_title();
            self.video = is_video(&title);
            self.call = is_meeting(&title);
        }

        Senses { typing: self.keys.rate(now), sound: self.level, beat_at: self.beat_at, video: self.video, meeting: self.call || agenda_meeting, focus: self.focus, quiet: false }
    }
}

fn foreground_title() -> String {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 256];
        let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
        String::from_utf16_lossy(&buf[..n])
    }
}
