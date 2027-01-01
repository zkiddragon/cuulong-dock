//! Âm thanh sông nước: các bản thu thật, mỗi tiếng bám theo vị trí của vật trên màn hình (loa trái, loa phải).
//! Không có gì để phát thì đóng loa và ngủ hẳn.
use lewton::inside_ogg::OggStreamReader;
use std::{io::Cursor, sync::{Arc, Mutex}, time::Duration};
use windows::Win32::Media::Audio::*;

pub const N: usize = crate::core::scene::VOICES;
static FILES: [&[u8]; N] = [include_bytes!("../assets/sounds/river-water.ogg"), include_bytes!("../assets/sounds/birds.ogg"), include_bytes!("../assets/sounds/crickets.ogg"), include_bytes!("../assets/sounds/wooden-boat.ogg"), include_bytes!("../assets/sounds/motorboat.ogg"), include_bytes!("../assets/sounds/bullfrogs-left.ogg"), include_bytes!("../assets/sounds/bullfrogs-right.ogg")];
const RATE: u32 = 32000; const LEN: usize = 2560; // 80 ms

struct Voice { f: &'static [u8], r: Option<OggStreamReader<Cursor<&'static [u8]>>>, buf: Vec<i16>, at: usize, l: f32, rr: f32 }
impl Voice {
    fn next(&mut self) -> f32 {
        let mut tries = 0; while self.at >= self.buf.len() { self.at = 0; self.buf.clear(); tries += 1; if tries > 50 { return 0.; }
            if self.r.is_none() { self.r = OggStreamReader::new(Cursor::new(self.f)).ok(); }
            match self.r.as_mut().and_then(|r| r.read_dec_packet_itl().ok().flatten()) { Some(b) => self.buf = b, None => self.r = None } }
        let v = self.buf[self.at] as f32; self.at += 1; v
    }
}
#[derive(Clone)] pub struct Sound(Arc<Mutex<[(f32, f32); N]>>, std::thread::Thread);
impl Sound {
    pub fn new() -> Sound {
        let t = Arc::new(Mutex::new([(0f32, 0f32); N])); let q = t.clone();
        let th = std::thread::Builder::new().stack_size(512 << 10).spawn(move || loop { if q.lock().unwrap().iter().all(|v| v.0 <= 0.001) { std::thread::park(); continue; } if !unsafe { play(&q) } { std::thread::sleep(Duration::from_secs(5)); } }).unwrap().thread().clone(); Sound(t, th)
    }
    /// Mỗi tiếng: (to nhỏ 0..1, trái -1 .. phải 1).
    pub fn set(&self, v: [(f32, f32); N]) { let wake = v.iter().any(|x| x.0 > 0.001); *self.0.lock().unwrap() = v; if wake { self.1.unpark(); } }
}
/// Phát tới khi mọi tiếng đã tắt hẳn. false: không mở được loa.
unsafe fn play(t: &Mutex<[(f32, f32); N]>) -> bool {
    let wf = WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 2, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 4, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 }; let mut h = HWAVEOUT::default();
    if waveOutOpen(Some(&mut h), WAVE_MAPPER, &wf, None, None, CALLBACK_NULL) != 0 { return false; }
    let hz = size_of::<WAVEHDR>() as u32; let mut mem: Vec<Vec<i16>> = (0..4).map(|_| vec![0i16; LEN * 2]).collect(); let mut hd: Vec<WAVEHDR> = mem.iter_mut().map(|m| WAVEHDR { lpData: windows::core::PSTR(m.as_mut_ptr() as _), dwBufferLength: (LEN * 4) as u32, ..Default::default() }).collect();
    for d in &mut hd { waveOutPrepareHeader(h, d, hz); d.dwFlags |= WHDR_DONE; }
    let mut vs: Vec<Voice> = FILES.iter().map(|f| Voice { f, r: None, buf: vec![], at: 0, l: 0., rr: 0. }).collect(); let mut ok = true; let mut quiet = 0; let k = 1. - (-1. / (RATE as f32 * 0.25)).exp();
    'a: loop {
        for i in 0..hd.len() { if hd[i].dwFlags & WHDR_DONE == 0 { continue; }
            let tg = t.lock().unwrap().map(|(g, p)| { let a = (p.clamp(-1., 1.) + 1.) * std::f32::consts::FRAC_PI_4; (g * a.cos(), g * a.sin()) }); let mut mix = vec![0f32; LEN * 2];
            for (v, (l, r)) in vs.iter_mut().zip(tg) { if l + r <= 0.001 && v.l + v.rr < 0.0008 { v.l = 0.; v.rr = 0.; continue; } for s in mix.chunks_exact_mut(2) { v.l += (l - v.l) * k; v.rr += (r - v.rr) * k; let x = v.next(); s[0] += x * v.l; s[1] += x * v.rr; } }
            if vs.iter().all(|v| v.l + v.rr == 0.) { quiet += 1; if quiet > 6 { break 'a; } } else { quiet = 0; }
            // giới hạn mềm cho khỏi vỡ tiếng
            for (o, x) in mem[i].iter_mut().zip(&mix) { let x = x / 32768.; *o = (x / (1. + x.abs().powi(3)).cbrt() * 32000.) as i16; }
            hd[i].dwFlags &= !WHDR_DONE; if waveOutWrite(h, &mut hd[i], hz) != 0 { ok = false; break 'a; } }
        std::thread::sleep(Duration::from_millis(25));
    }
    waveOutReset(h); for d in &mut hd { waveOutUnprepareHeader(h, d, hz); } waveOutClose(h); ok
}
