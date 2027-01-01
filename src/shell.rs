//! Ba cửa sổ trong suốt: hình (bấm xuyên qua), lớp nhận chuột, bảng nổi. Không có việc thì không vẽ.
use crate::{core::{model::*, pop::M, ui::*}, sys::{self, *}};
use resvg::tiny_skia::{Pixmap, PixmapMut};
use std::{cell::RefCell, rc::Rc, sync::{atomic::{AtomicBool, AtomicU32, Ordering::SeqCst}, mpsc::*, Arc}, time::{Instant, SystemTime}};
use windows::{core::*, Win32::{System::{Ole::*, SystemServices::*}, Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::{Com::*, LibraryLoader::*, Threading::*}, UI::{Accessibility::*, Controls::*, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}}};

// Tên lớp cửa sổ và mutex giữ nguyên từ bản đầu (DockDao) để bản mới nhận ra và thay được bản cũ.
const WM_DATA: u32 = WM_APP + 1; const WM_OPEN: u32 = WM_APP + 2; const WM_BAR: u32 = WM_APP + 3; const WM_TRAY: u32 = WM_APP + 4; const WM_FRAME: u32 = WM_APP + 5; const WM_VER: u32 = WM_APP + 9; const VER: isize = 11;
const T_SEC: usize = 2; const T_WIN: usize = 3; const T_HOVER: usize = 4; const T_EDGE: usize = 5;

struct PaceIn { fps: AtomicU32, done: AtomicBool }
/// Bộ giữ nhịp: gõ theo đúng nhịp quét của màn hình nên khung hình cách đều nhau. fps = 0 thì ngủ hẳn.
struct Pace(Arc<PaceIn>, std::thread::Thread);
impl Pace {
    fn new(h: isize) -> Pace {
        let p = Arc::new(PaceIn { fps: AtomicU32::new(0), done: AtomicBool::new(true) }); let q = p.clone();
        let t = std::thread::Builder::new().stack_size(256 << 10).spawn(move || unsafe { loop {
            let f = q.fps.load(SeqCst); if f == 0 { std::thread::park(); continue; }
            let mut m = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() }; let hz = if EnumDisplaySettingsW(None, ENUM_CURRENT_SETTINGS, &mut m).as_bool() && m.dmDisplayFrequency > 20 { m.dmDisplayFrequency } else { 60 }; let n = ((hz + f / 2) / f).max(1);
            // đọc tần số một lần rồi chạy chừng vài giây
            for _ in 0..f * 4 { if q.fps.load(SeqCst) != f { break; } let t = Instant::now(); let want = std::time::Duration::from_micros(1_000_000 * n as u64 / hz as u64); for _ in 0..n { if DwmFlush().is_err() { break; } } let el = t.elapsed(); if el < want / 2 { std::thread::sleep(want - el); }
                if q.done.swap(false, SeqCst) { let _ = PostMessageW(Some(hw(h)), WM_FRAME, WPARAM(0), LPARAM(0)); } }
        } }).unwrap().thread().clone(); Pace(p, t)
    }
    fn set(&self, f: u32) { self.0.fps.store(f, SeqCst); self.1.unpark(); }
}
#[implement(IDropTarget)] struct Drop_;
fn can(o: Ref<IDataObject>) -> bool { o.as_ref().map_or(false, |o| unsafe { SHCreateShellItemArrayFromDataObject::<_, IShellItemArray>(o).is_ok() }) }
thread_local! { static CAN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
impl IDropTarget_Impl for Drop__Impl {
    fn DragEnter(&self, o: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> Result<()> { CAN.with(|c| c.set(can(o))); unsafe { over(p, e) } Ok(()) }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> Result<()> { unsafe { over(p, e) } Ok(()) }
    fn DragLeave(&self) -> Result<()> { unsafe { with(|s| { s.ui.drop = None; s.ui.dirty = true; s.poke() }); } Ok(()) }
    fn Drop(&self, o: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        unsafe { let v = o.as_ref().map(|o| dropped(o)).unwrap_or_default(); *e = if v.is_empty() { DROPEFFECT_NONE } else { DROPEFFECT_LINK }; with(|s| {
            s.ui.drop = None; s.ui.dirty = true; let x = s.to_dock(p.x, p.y).0; let docs: Vec<String> = v.iter().filter_map(|q| q.1.clone()).collect();
            // Thả tài liệu lên một app thì mở bằng app đó; còn lại là ghim
            match s.ui.app_at(x).filter(|_| !docs.is_empty() && docs.len() == v.len()).and_then(|i| s.ui.cfg.pins.get(&i[4..]).cloned()) { Some(a) if !a.launch.starts_with("shell:") => { let _ = s.jobs.send(Job::OpenWith(if a.key.ends_with(".exe") { a.key } else { a.launch }, docs)); } _ => for (p, _) in v { s.ui.drop_pin(p, x); } } s.poke()
        }); } Ok(())
    }
}
unsafe fn over(p: &POINTL, e: *mut DROPEFFECT) { let ok = CAN.with(|c| c.get()); *e = if ok { DROPEFFECT_LINK } else { DROPEFFECT_NONE }; if ok { with(|s| { let x = s.to_dock(p.x, p.y).0; s.ui.drop_over(x); s.poke() }); } }

/// Bảng hình thu nhỏ khi rê chuột. Hình do Windows (DWM) chiếu trực tiếp nên không tốn CPU.
struct Thumb { h: HWND, id: String, cards: Vec<(f32, f32, f32, f32, String, bool)>, shots: Vec<(isize, isize)>, rect: RECT, hot: Option<(usize, bool)>, seen: Instant, want: String, pm: Option<Pixmap> }
struct Surf { h: HWND, dc: HDC, bmp: HBITMAP, bits: *mut u8, w: i32, hh: i32, shown: bool }
impl Surf {
    unsafe fn new(h: HWND) -> Surf { Surf { h, dc: CreateCompatibleDC(None), bmp: HBITMAP::default(), bits: std::ptr::null_mut(), w: 0, hh: 0, shown: false } }
    unsafe fn ensure(&mut self, w: i32, h: i32) {
        if self.w == w && self.hh == h { return; } let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() }; let mut p = std::ptr::null_mut(); let Ok(b) = CreateDIBSection(None, &bi, DIB_RGB_COLORS, &mut p, None, 0) else { return };
        SelectObject(self.dc, b.into()); if !self.bmp.is_invalid() { let _ = DeleteObject(self.bmp.into()); } self.bmp = b; self.bits = p as _; self.w = w; self.hh = h;
    }
    unsafe fn pm(&mut self) -> PixmapMut<'static> { PixmapMut::from_bytes(std::slice::from_raw_parts_mut(self.bits, (self.w * self.hh * 4) as usize), self.w as u32, self.hh as u32).unwrap() }
    unsafe fn show(&mut self, x: i32, y: i32, a: f32) {
        let b = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: (a * 255.) as u8, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
        let _ = UpdateLayeredWindow(self.h, None, Some(&POINT { x, y }), Some(&SIZE { cx: self.w, cy: self.hh }), Some(self.dc), Some(&POINT::default()), COLORREF(0), Some(&b), ULW_ALPHA); if !self.shown { self.shown = true; let _ = ShowWindow(self.h, SW_SHOWNOACTIVATE); }
    }
    unsafe fn hide(&mut self) { if self.shown { self.shown = false; let _ = ShowWindow(self.h, SW_HIDE); } }
    unsafe fn free(&mut self) { self.hide(); let _ = SelectObject(self.dc, GetStockObject(BLACK_BRUSH)); }
}
struct Shell { pace: Pace, ui: Ui, dock: Surf, scene: Surf, pop: Surf, mon: RECT, gap: i32, last: Instant, every: u32, jobs: Sender<Job>, rx: Receiver<Msg>, out: Out, procs: Procs, cpu: Cpu, fg: HWND, secs: u64, bar: isize, replaced: bool, reserved: i32, guard: bool, prof_t: Option<SystemTime>, tracking: bool, taskbar_msg: u32, quit: bool, opened: Instant, items: Option<Pixmap>, hit: (Vec<(i32, i32)>, i32, i32), peek: u64, settle: u8, stuck: u32, forced: bool, thumb: Thumb, wall_key: String, wall_n: usize, hook: u32, snd: crate::audio::Sound, near: Instant }
thread_local! { static S: RefCell<Option<Shell>> = const { RefCell::new(None) }; }
/// Bỏ qua nếu đang bận (Windows gọi lồng vào giữa một lời gọi khác).
fn with<R>(f: impl FnOnce(&mut Shell) -> R) -> Option<R> { S.with(|s| { let mut b = s.try_borrow_mut().ok()?; let s = b.as_mut()?; Some(f(s)) }) }

pub fn main() { unsafe {
    let a: Vec<String> = std::env::args().collect();
    if a.iter().any(|x| x == "--restore") { force_bars(false); set_bar_state(2); show_bars(true); return; }
    // Người gác: dock có bị tắt ngang thì taskbar vẫn hiện lại
    if let Some(i) = a.iter().position(|x| x == "--guard") { let (p, st) = (a[i + 1].parse().unwrap_or(0), a[i + 2].parse().unwrap_or(2)); if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, p) { WaitForSingleObject(h, INFINITE); } force_bars(false); set_bar_state(st); show_bars(true); return; }
    let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let mut mx = CreateMutexW(None, true, w!("DockDao.Single")); if GetLastError() == ERROR_ALREADY_EXISTS {
        let Ok(h) = FindWindowW(w!("DockDaoDock"), None) else { return };
        // Hỏi số bản đang chạy. Bản cũ hơn (hoặc quá cũ nên không biết trả lời) thì nhường chỗ.
        let mut v = 0usize; let _ = SendMessageTimeoutW(h, WM_VER, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 1500, Some(&mut v)); let id = sys::pid(h); if v as isize >= VER { let _ = AllowSetForegroundWindow(id); let _ = PostMessageW(Some(h), WM_OPEN, WPARAM(0), LPARAM(0)); return; }
        log(format!("thay ban {v} bang ban {VER}")); let old = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, id);
        if let Ok(m) = &mx { let _ = CloseHandle(*m); } let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); if let Ok(o) = old { if WaitForSingleObject(o, 4000) != WAIT_OBJECT_0 { log("ban cu khong tu tat, dung han"); let _ = TerminateProcess(o, 0); WaitForSingleObject(o, 2000); } let _ = CloseHandle(o); } std::thread::sleep(std::time::Duration::from_millis(1200)); mx = CreateMutexW(None, true, w!("DockDao.Single")); } let _mx = mx;
    let _ = OleInitialize(None); let inst: HINSTANCE = GetModuleHandleW(None).unwrap().into();
    std::panic::set_hook(Box::new(|p| { log(format!("loi: {p}")); show_bars(true); }));
    for n in [w!("DockDaoScene"), w!("DockDaoDock"), w!("DockDaoPop"), w!("DockDaoThumb")] { RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: n, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), hIcon: LoadIconW(Some(inst), PCWSTR(1 as _)).unwrap_or_default(), ..Default::default() }); }
    let base = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST; let mk = |c: PCWSTR, ex, own: Option<HWND>| CreateWindowExW(ex, c, w!("Cửu Long Dock"), WS_POPUP, 0, 0, 1, 1, own, None, Some(inst), None).unwrap();
    let scene = mk(w!("DockDaoScene"), base | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, None); let dock = mk(w!("DockDaoDock"), base | WS_EX_NOACTIVATE, Some(scene)); let pop = mk(w!("DockDaoPop"), base, Some(dock)); let th = mk(w!("DockDaoThumb"), WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, Some(dock)); let round = 2u32; let _ = DwmSetWindowAttribute(th, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as _, 4); let dt: IDropTarget = Drop_.into(); if let Err(e) = RegisterDragDrop(dock, &dt) { log(format!("keo tha: {e}")); }
    migrate(); let cfg = std::fs::read_to_string(data_dir().join("dock.json")).ok().and_then(|s| serde_json::from_str::<Cfg>(&s).ok()); let first = cfg.is_none(); let mut cfg = cfg; let up = cfg.as_mut().map_or(false, |c| c.upgrade()); let profs = chrome_profiles(); let cfg = cfg.unwrap_or_else(|| Cfg::first(taskbar_pins(), !profs.is_empty()));
    let (tx, rx) = channel(); let (jobs, jrx) = channel(); let out = Out { tx, h: dock.0 as isize, msg: WM_DATA }; worker(jrx, out.clone()); media(out.clone());
    let (mon, dpi) = monitor(); let mut ui = Ui::new(cfg, (mon.right - mon.left) as f32 / dpi, dpi); ui.profiles = profs.into_iter().map(|p| Profile { dir: p.0, name: p.1, pic: None }).collect(); ui.now = now(); ui.vol = get_vol(); ui.bin = bin(); ui.layout(); if first { ui.toast("Chuột phải vào dock để tùy chỉnh"); ui.out.push(Act::Save); } if up { ui.out.push(Act::Save); }
    let mut s = Shell { pace: Pace::new(dock.0 as isize), ui, dock: Surf::new(dock), scene: Surf::new(scene), pop: Surf::new(pop), mon, gap: 0, last: Instant::now(), every: 0, jobs, rx, out, procs: Procs::default(), cpu: Cpu::default(), fg: GetForegroundWindow(), secs: 0, bar: 2, replaced: false, reserved: 0, guard: false, prof_t: None, tracking: false, taskbar_msg: RegisterWindowMessageW(w!("TaskbarCreated")), quit: false, opened: Instant::now(), items: None, hit: Default::default(), peek: 0, settle: 0, stuck: 0, forced: false, thumb: Thumb { h: th, id: String::new(), cards: vec![], shots: vec![], rect: RECT::default(), hot: None, seen: Instant::now(), want: String::new(), pm: None }, wall_key: String::new(), wall_n: 0, hook: RegisterWindowMessageW(w!("SHELLHOOK")), snd: crate::audio::Sound::new(), near: Instant::now() }; let _ = RegisterShellHookWindow(dock);
    if s.ui.cfg.autostart { autostart(true); }
    s.system(); s.refresh(); s.tray(true); let _ = s.jobs.send(Job::Weather(s.ui.cfg.city.clone())); S.with(|c| *c.borrow_mut() = Some(s)); with(|s| s.frame());
    SetTimer(Some(dock), T_SEC, 1000, None);
    for (a, b) in [(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND), (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND), (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND), (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE)] { SetWinEventHook(a, b, None, Some(event), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS); }
    let mut m = MSG::default(); while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
} }
unsafe fn monitor() -> (RECT, f32) { let m = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY); let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }; let _ = GetMonitorInfoW(m, &mut i); let (mut x, mut y) = (96, 96); let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y); (i.rcMonitor, x as f32 / 96.) }
/// Cửa sổ mở/đóng/đổi: gộp lại rồi đọc một lần.
unsafe extern "system" fn event(_: HWINEVENTHOOK, _: u32, h: HWND, obj: i32, child: i32, _: u32, _: u32) { if obj != 0 || child != 0 || h.is_invalid() { return; } with(|s| { SetTimer(Some(s.dock.h), T_WIN, 90, None); }); }

impl Shell {
    unsafe fn thumb_hide(&mut self) { for q in self.thumb.shots.drain(..) { if q.1 != 0 { let _ = DwmUnregisterThumbnail(q.1); } } if !self.thumb.id.is_empty() { let _ = ShowWindow(self.thumb.h, SW_HIDE); self.thumb.id.clear(); self.thumb.cards.clear(); self.thumb.pm = None; self.thumb.hot = None; self.ui.no_tip = false; self.ui.dirty = true; } }
    unsafe fn thumb_show(&mut self, id: &str) {
        let Some((_, wins, ..)) = self.ui.info(id) else { return }; self.thumb_hide(); if wins.is_empty() { return; } let d = self.ui.dpi; let mw = (self.mon.right - self.mon.left) as f32 / d - 40.; let n = wins.len().min(10); let cw = ((mw - 16.) / n as f32 - 6.).clamp(120., 226.); let n = n.min(((mw - 16.) / (cw + 6.)) as usize).max(1); let ch = 38. + (cw - 16.) * 0.6;
        for (i, w) in wins.iter().take(n).enumerate() { let h = hw(w.h); let mut t = 0isize; if !IsIconic(h).as_bool() { t = DwmRegisterThumbnail(self.thumb.h, h).unwrap_or(0); } self.thumb.cards.push((8. + i as f32 * (cw + 6.), 8., cw, ch, w.title.clone(), t != 0)); self.thumb.shots.push((w.h, t)); }
        let (pw, ph) = (((16. + n as f32 * (cw + 6.) - 6.) * d) as i32, ((ch + 16.) * d) as i32); let cx = (self.mon.left + self.mon.right) as f32 / 2. + self.ui.center(id) * self.ui.s; let x = (cx as i32 - pw / 2).clamp(self.mon.left + 8, (self.mon.right - pw - 8).max(self.mon.left)); let y = self.mon.bottom - self.gap - ((DOWN + 26. - self.ui.low()) * self.ui.s) as i32 - ph; self.thumb.rect = RECT { left: x, top: y, right: x + pw, bottom: y + ph };
        self.thumb.id = id.into(); self.ui.no_tip = true; self.ui.dirty = true; self.thumb_paint(); let _ = SetWindowPos(self.thumb.h, Some(HWND_TOPMOST), x, y, pw, ph, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        for (c, q) in self.thumb.cards.iter().zip(&self.thumb.shots) { if q.1 == 0 { continue; } let s = DwmQueryThumbnailSourceSize(q.1).unwrap_or(SIZE { cx: 16, cy: 9 }); let (bx, by, bw, bh) = ((c.0 + 8.) * d, (c.1 + 30.) * d, (c.2 - 16.) * d, (c.3 - 38.) * d); let k = (bw / s.cx.max(1) as f32).min(bh / s.cy.max(1) as f32); let (w, h) = (s.cx as f32 * k, s.cy as f32 * k); let (l, t) = (bx + (bw - w) / 2., by + (bh - h) / 2.);
            let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY, rcDestination: RECT { left: l as i32, top: t as i32, right: (l + w) as i32, bottom: (t + h) as i32 }, opacity: 255, fVisible: true.into(), ..Default::default() }; let _ = DwmUpdateThumbnailProperties(q.1, &p); }
    }
    unsafe fn thumb_paint(&mut self) { let r = self.thumb.rect; let (w, h) = ((r.right - r.left) as u32, (r.bottom - r.top) as u32); let mut p = self.thumb.pm.take().filter(|p| (p.width(), p.height()) == (w, h)).unwrap_or_else(|| Pixmap::new(w.max(1), h.max(1)).unwrap()); self.ui.draw_thumbs(&mut p.as_mut(), &self.thumb.id, &self.thumb.cards, self.thumb.hot); self.thumb.pm = Some(p); let _ = InvalidateRect(Some(self.thumb.h), None, false); }
    unsafe fn thumb_blit(&self) { let mut ps = PAINTSTRUCT::default(); let dc = BeginPaint(self.thumb.h, &mut ps); if let Some(p) = &self.thumb.pm { let (w, h) = (p.width() as i32, p.height() as i32); let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() }; SetDIBitsToDevice(dc, 0, 0, w as u32, h as u32, 0, 0, 0, h as u32, p.data().as_ptr() as _, &bi, DIB_RGB_COLORS); } let _ = EndPaint(self.thumb.h, &ps); }
    fn thumb_at(&self, x: f32, y: f32) -> Option<(usize, bool)> { let d = self.ui.dpi; let (x, y) = (x / d, y / d); self.thumb.cards.iter().position(|c| x >= c.0 && x <= c.0 + c.2 && y >= c.1 && y <= c.1 + c.3).map(|i| { let c = &self.thumb.cards[i]; (i, x > c.0 + c.2 - 30. && y < c.1 + 28.) }) }
    /// Gõ 10 lần/giây chỉ trong lúc chuột ở gần: hiện sau 0,35 giây, rời đi 0,25 giây thì tắt.
    unsafe fn hover(&mut self) {
        let busy = self.ui.pop.is_some() || self.ui.drag.is_some() || self.ui.full; let on = self.ui.hover.clone().filter(|i| !busy && is_app(i) && self.ui.info(i).map_or(false, |q| !q.1.is_empty())).unwrap_or_default(); if on != self.thumb.want { self.thumb.want = on.clone(); self.thumb.seen = Instant::now(); } let ms = self.thumb.seen.elapsed().as_millis();
        if busy { self.thumb_hide(); } else if !on.is_empty() { if self.thumb.id != on && (ms > 350 || (!self.thumb.id.is_empty() && ms > 60)) { self.thumb_show(&on); self.poke(); } }
        else if !self.thumb.id.is_empty() { let mut p = POINT::default(); let _ = GetCursorPos(&mut p); let r = self.thumb.rect; let inside = p.x >= r.left - 6 && p.x < r.right + 6 && p.y >= r.top - 6 && p.y < r.bottom + (30. * self.ui.s) as i32; if inside { self.thumb.seen = Instant::now(); } else if ms > 250 { self.thumb_hide(); self.poke(); } }
        // cửa sổ trong bảng vừa đóng/mở thì dựng lại
        if !self.thumb.id.is_empty() { let id = self.thumb.id.clone(); let now: Vec<isize> = self.ui.info(&id).map(|q| q.1.iter().map(|w| w.h).collect()).unwrap_or_default(); if now.is_empty() { self.thumb_hide(); } else if self.thumb.shots.iter().any(|q| !now.contains(&q.0)) { self.thumb_show(&id); } }
        if self.thumb.id.is_empty() && self.thumb.want.is_empty() { let _ = KillTimer(Some(self.dock.h), T_HOVER); }
    }
    /// Hình nền: chỉ vẽ lại khi giờ (mỗi 10 phút), chủ đề hoặc cỡ màn hình đổi.
    unsafe fn wall(&mut self) { if !self.ui.cfg.wall { return; } let q = self.ui.sun_now(); let m = (q.0 / 10.).floor() * 10.; let (w, h) = ((self.mon.right - self.mon.left) as u32, (self.mon.bottom - self.mon.top) as u32); let own = std::fs::metadata(wall_dir()).and_then(|m| m.modified()).ok(); let k = format!("{}{m}{w}{h}{}{}{own:?}", self.ui.theme(), q.3, self.ui.cfg.light); if k == self.wall_key { return; } self.wall_key = k; self.wall_n += 1; let _ = self.jobs.send(Job::Wall(self.ui.theme(), crate::core::scene::Light::at(m, q.1, q.2, q.3), [m, q.1, q.2], (w, h), self.wall_n)); }
    /// Bảng vừa mở thì bỏ qua cú mất tiêu điểm thoáng qua.
    fn settled(&self) -> bool { self.opened.elapsed().as_millis() > 350 }
    unsafe fn refresh(&mut self) {
        self.hide_bar();
        let f = GetForegroundWindow(); if !f.is_invalid() && pid(f) != std::process::id() { if f != self.fg && self.ui.pop.is_some() && self.settled() { self.ui.close_pop(); } self.fg = f; } let dirs: Vec<String> = self.ui.profiles.iter().map(|p| p.dir.clone()).collect(); self.ui.flash.remove(&(self.fg.0 as isize)); let w = sys::windows(&mut self.procs, self.fg, &dirs); self.ui.set_wins(w);
        let (m, full) = fg_state(self.fg, &self.mon, self.mon.bottom - self.gap - ((DOWN + 44.) * self.ui.s) as i32); if (m, full) != (self.ui.max, self.ui.full) { self.ui.max = m; self.ui.full = full; self.ui.dirty = true; if full { self.ui.close_pop(); } }
    }
    /// Tạm cho taskbar gốc hiện `n` giây, dock nhích lên trên nó.
    unsafe fn peek_on(&mut self, n: u64) { self.peek = self.secs + n; self.unforce(); set_bar_state(2); show_bars(true); self.gap = bar_height(&self.mon); self.ui.dirty = true; self.ui.scene_dirty = true; }
    unsafe fn hide_bar(&mut self) { if !self.replaced || self.peek > 0 { return; } if !bar_visible() { self.stuck = 0; return; } show_bars(false); if bar_visible() { self.stuck += 1; if self.stuck == 3 { log("taskbar khong chiu an, chuyen sang lam trong suot"); force_bars(true); self.forced = true; } } }
    unsafe fn unforce(&mut self) { if self.forced { force_bars(false); self.forced = false; self.stuck = 0; } }
    unsafe fn second(&mut self) {
        self.secs += 1; let n = self.secs; if n % 2 == 1 { self.wall(); } self.ui.second(now(), 1.); if n % 2 == 0 { self.refresh(); } if n % 60 == 0 { self.procs.forget(); } if n == 15 || n % 300 == 0 { dump(&mut self.procs); }
        if self.ui.has("stats") && n % 2 == 0 { let (c, r) = self.cpu.read(); if (c, r) != (self.ui.cpu, self.ui.ram) { self.ui.cpu = c; self.ui.ram = r; self.ui.dirty = true; } }
        if self.ui.has("volume") { let v = get_vol(); if v != self.ui.vol { self.ui.vol = v; self.ui.dirty = true; if let Some(p) = &mut self.ui.pop { p.dirty = true; } } } if self.ui.has("trash") && n % 5 == 0 { let b = bin(); if b != self.ui.bin { self.ui.bin = b; self.ui.dirty = true; } }
        if n % 15 == 1 { let t = std::fs::metadata(chrome_dir().join("Local State")).and_then(|m| m.modified()).ok(); if t.is_some() && t != self.prof_t { self.prof_t = t; let _ = self.jobs.send(Job::Profiles); } } if n % 900 == 0 || (self.ui.wx.is_none() && n % 60 == 0) { let _ = self.jobs.send(Job::Weather(self.ui.cfg.city.clone())); }
        if self.settle > 0 { self.settle -= 1; if self.reserved > 0 { reserve(self.dock.h, &self.mon, self.reserved, true, WM_BAR); } } if self.peek > 0 && self.secs >= self.peek { self.peek = 0; set_bar_state(1); self.settle = 1; self.ui.dirty = true; } self.hide_bar(); let g = if self.replaced && self.peek == 0 { 0 } else { bar_height(&self.mon) }; if g != self.gap { self.gap = g; self.ui.dirty = true; self.ui.scene_dirty = true; }
        if !self.ui.full { self.stack(); } self.snd.set(self.ui.sounds());
    }
    /// Chế độ tự ẩn: có cửa sổ phóng to thì dock lặn xuống, chuột chạm đáy màn hình thì nổi lên.
    unsafe fn edge(&mut self) {
        let mut p = POINT::default(); let _ = GetCursorPos(&mut p); let inx = p.x >= self.mon.left && p.x < self.mon.right; let b = self.mon.bottom - self.gap; let h = ((DOWN - self.ui.low() + 16.) * self.ui.s) as i32;
        if (inx && (p.y >= b - 2 || (!self.ui.away && p.y > b - h)) && p.y < self.mon.bottom) || !self.thumb.id.is_empty() || self.ui.pop.is_some() || self.ui.drag.is_some() || !self.ui.flash.is_empty() { self.near = Instant::now(); }
        let away = self.ui.cfg.hide && self.ui.max && !self.ui.full && self.near.elapsed().as_millis() > 600; if away != self.ui.away { self.ui.away = away; self.ui.dirty = true; self.poke(); }
    }
    /// Bảng nổi trên cùng, rồi dock, rồi cảnh.
    /// Bảng thuộc dock, dock thuộc cảnh, nên chỉ cần đẩy lớp trên cùng là cả chồng lên theo đúng thứ tự.
    unsafe fn stack(&self) { let _ = SetWindowPos(if self.pop.shown { self.pop.h } else { self.dock.h }, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
    /// Áp dụng ẩn taskbar và chừa chỗ.
    unsafe fn system(&mut self) {
        let flip = self.ui.cfg.replace != self.replaced; if flip { self.peek = 0; self.settle = 3; if self.ui.cfg.replace { self.bar = bar_state(); set_bar_state(1); show_bars(false); if !self.guard { self.guard = std::process::Command::new(std::env::current_exe().unwrap()).args(["--guard", &std::process::id().to_string(), &self.bar.to_string()]).spawn().is_ok(); } } else { self.unforce(); set_bar_state(self.bar); show_bars(true); } self.replaced = self.ui.cfg.replace; }
        if self.ui.cfg.hide { SetTimer(Some(self.dock.h), T_EDGE, 70, None); } else { let _ = KillTimer(Some(self.dock.h), T_EDGE); self.ui.away = false; } self.gap = if self.replaced && self.peek == 0 { 0 } else { bar_height(&self.mon) }; let px = self.ui.reserve_px(); if px != self.reserved || flip { reserve(self.dock.h, &self.mon, px, self.reserved > 0, WM_BAR); self.reserved = px; } self.ui.dirty = true; self.ui.scene_dirty = true;
    }
    unsafe fn tray(&self, on: bool) { let mut n = self.nid(); if on { n.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP; n.uCallbackMessage = WM_TRAY; let i: HINSTANCE = GetModuleHandleW(None).unwrap().into(); n.hIcon = LoadIconW(Some(i), PCWSTR(1 as _)).unwrap_or_default(); put(&mut n.szTip, "Cửu Long Dock"); let _ = Shell_NotifyIconW(NIM_ADD, &n); } else { let _ = Shell_NotifyIconW(NIM_DELETE, &n); } }
    fn nid(&self) -> NOTIFYICONDATAW { NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: self.dock.h, uID: 1, ..Default::default() } }
    /// Toạ độ chuột lúc sự kiện xảy ra (không phải lúc xử lý), theo hệ của dock.
    unsafe fn at(&self) -> (f32, f32) { let q = GetMessagePos(); let p = POINT { x: q as u16 as i16 as i32, y: (q >> 16) as u16 as i16 as i32 }; self.to_dock(p.x, p.y) }
    fn to_dock(&self, x: i32, y: i32) -> (f32, f32) { let p = POINT { x, y }; let s = self.ui.s; ((p.x as f32 - (self.mon.left + self.mon.right) as f32 / 2.) / s, (p.y - (self.mon.bottom - self.gap)) as f32 / s + DOWN - self.ui.low()) }

    unsafe fn frame(&mut self) {
        let now = Instant::now(); let dt = (now - self.last).as_secs_f32(); self.last = now; let act = self.ui.tick(dt); self.acts();
        let (amb, eq) = (self.ui.ambient(), self.ui.eq()); let s = self.ui.s; let mw = self.mon.right - self.mon.left;
        if (self.ui.full || self.ui.away) && self.ui.slide >= 1. { self.dock.hide(); self.scene.hide(); } else {
            let w = ((((self.ui.total() + SIDE * 2.) * s) as i32 / 64 + 1) * 64).min(mw + mw % 2); let x = (self.mon.left + self.mon.right - w) / 2; let bottom = self.mon.bottom - self.gap; let lw = w as f32 / s;
            let head = if self.ui.drag.is_some() { UP_DRAG } else { UP_SCENE }; let h = ((head + DOWN) * s).round() as i32; let (uw, uh) = (w as u32, h as u32);
            if self.ui.dirty || self.items.as_ref().map_or(true, |p| (p.width(), p.height()) != (uw, uh)) { let mut p = self.items.take().filter(|p| (p.width(), p.height()) == (uw, uh)).unwrap_or_else(|| Pixmap::new(uw, uh).unwrap()); self.ui.draw_dock(&mut p.as_mut(), lw, head); self.items = Some(p); self.ui.scene_dirty = true; }
            if self.ui.scene_dirty || amb || eq { self.scene.ensure(w, h); let mut pm = self.scene.pm(); self.ui.draw_scene(&mut pm, self.items.as_ref().unwrap(), lw, head); self.scene.show(x, bottom - h, 1.); self.ui.scene_dirty = false; }
            let low = (self.ui.low() * s).round() as i32; let key = (self.ui.hit_key(), w, bottom + low); if self.hit != key || !self.dock.shown { let h = (DOWN * s).round() as i32; self.dock.ensure(w, h); self.ui.draw_hit(&mut self.dock.pm(), lw); self.dock.show(x, bottom - h + low, 1.); self.hit = key; }
        }
        if self.ui.pop.is_some() { let a = self.ui.pop.as_ref().unwrap().a; if self.ui.pop.as_ref().unwrap().dirty || a < 1. || !self.pop.shown {
            let (w, h) = self.ui.pop_size(); let d = self.ui.dpi; let (pw, ph) = ((w * d).ceil() as i32, (h * d).ceil() as i32); let e = 1. - (1. - a).powi(3); self.pop.ensure(pw, ph); self.ui.draw_pop(&mut self.pop.pm()); let x = ((self.mon.left + self.mon.right) / 2 + self.ui.pop_x() as i32 - pw / 2).clamp(self.mon.left, (self.mon.right - pw).max(self.mon.left)); let y = self.mon.bottom - self.gap - ((DOWN + 12. - self.ui.low()) * s) as i32 - ph + (M * d) as i32 + (14. * d * (1. - e)) as i32; let new = !self.pop.shown; self.pop.show(x, y.max(self.mon.top), e); if new { let _ = SetForegroundWindow(self.pop.h); self.stack(); } } }
        self.snd.set(self.ui.sounds()); self.ui.dirty = false; let fps = if act { 60 } else if amb { match self.ui.cfg.motion.as_str() { "max" => 60, "full" => 30, _ => 15 } } else if eq { 12 } else { 0 };
        if fps != self.every { self.every = fps; self.pace.set(fps); }
    }
    /// Có việc mới: vẽ ngay và bật lại nhịp nếu cần.
    unsafe fn poke(&mut self) { self.acts(); if self.every == 0 { self.last = Instant::now(); } if self.every != 60 { self.frame(); } }
    unsafe fn acts(&mut self) {
        for a in std::mem::take(&mut self.ui.out) { let j = |j| { let _ = self.jobs.send(j); }; match a {
            Act::Keys(k) => keys(k), Act::Activate(h) => activate(hw(h)), Act::Toggle(h) => if self.fg == hw(h) && !IsIconic(hw(h)).as_bool() { let _ = ShowWindowAsync(hw(h), SW_MINIMIZE); } else { activate(hw(h)) }, Act::Close(h) => { let _ = PostMessageW(Some(hw(h)), WM_CLOSE, WPARAM(0), LPARAM(0)); }
            Act::Kill(w, exe, n) => { let ok = kill(&w, &exe); self.ui.toast(if ok { format!("Đã tắt {n}") } else { format!("Không tắt được {n}, app này chạy quyền quản trị") }); SetTimer(Some(self.dock.h), T_WIN, 200, None); }
            Act::Launch(p) => j(Job::Launch(p)), Act::Profile(d) => j(Job::Profile(d)), Act::Volume(v) => set_vol(v), Act::Mute => mute(), Act::Admin(p) => j(Job::Admin(p)), Act::Import => j(Job::Import), Act::Wall(on) => { self.wall_key.clear(); if !on && !self.ui.cfg.wall_old.is_empty() { let o = std::mem::take(&mut self.ui.cfg.wall_old); j(Job::WallOff(o)); self.ui.out.push(Act::Save); } } Act::Peek => self.peek_on(15), Act::Tray => if self.peek > 0 { self.peek = self.secs.max(1); self.ui.dirty = true; } else { if self.replaced { self.peek_on(20); } open_tray(if self.replaced { 350 } else { 0 }); }, Act::EmptyBin => empty_bin(), Act::OpenBin => j(Job::OpenBin), Act::TaskMgr => j(Job::TaskMgr), Act::City(q) => j(Job::City(q)), Act::Weather => j(Job::Weather(self.ui.cfg.city.clone())), Act::Icon(k, s) => j(Job::Icon(k, s)),
            Act::Save => { let p = data_dir().join("dock.json"); let t = p.with_extension("tmp"); if std::fs::write(&t, serde_json::to_string_pretty(&self.ui.cfg).unwrap()).and_then(|_| std::fs::rename(&t, &p)).is_err() { log("khong luu duoc cau hinh") } }
            Act::System => self.system(), Act::Autostart(b) => autostart(b), Act::PickApp => dialog(self.out.clone()), Act::Quit => self.close(),
            Act::Notify(t, b) => { let mut n = self.nid(); n.uFlags = NIF_INFO; put(&mut n.szInfoTitle, &t); put(&mut n.szInfo, &b); n.dwInfoFlags = NIIF_INFO; let _ = Shell_NotifyIconW(NIM_MODIFY, &n); }
            Act::PopOpen => self.opened = Instant::now(), Act::PopClose => if self.ui.pop.is_none() { let mine = GetForegroundWindow() == self.pop.h; self.pop.free(); if mine && !self.fg.is_invalid() { let _ = SetForegroundWindow(self.fg); } }
        } }
    }
    unsafe fn data(&mut self) { while let Ok(m) = self.rx.try_recv() { match m {
        Msg::Icon(k, p) => self.ui.set_icon(k, p), Msg::Weather(w) => self.ui.set_wx(w), Msg::City(c) => self.ui.city_found(c), Msg::Toast(t) => self.ui.toast(t), Msg::Pin(p) => { self.ui.add_pin(p, 0); self.ui.save(); }
        Msg::WallOld(o) => { self.ui.cfg.wall_old = o; self.ui.save(); }
        Msg::Pins(v) => { let mut n = 0; for p in v { if p.key.ends_with("\\chrome.exe") && self.ui.has("chrome") { continue; } if !self.ui.cfg.pins.contains_key(&p.key) { self.ui.add_pin(p, 0); n += 1; } } self.ui.toast(if n > 0 { format!("Đã thêm {n} app") } else { "Đã đủ app rồi".into() }); self.ui.save(); }
        Msg::Media(None) => self.ui.set_media(None), Msg::Media(Some((title, artist, playing, art))) => { let old = self.ui.media.take().filter(|m| m.title == title && m.artist == artist).and_then(|m| m.art); self.ui.set_media(Some(Media { title, artist, playing, art: art.map(Rc::new).or(old) })) }
        Msg::Profiles(v) => { self.ui.profiles = v.into_iter().map(|p| Profile { dir: p.0, name: p.1, pic: p.2.map(Rc::new) }).collect(); self.refresh(); self.ui.layout(); }
    } } }
    unsafe fn close(&mut self) { if self.quit { return; } self.quit = true; self.snd.set([(0., 0.); crate::audio::N]); if self.reserved > 0 { reserve(self.dock.h, &self.mon, 0, true, WM_BAR); } if self.replaced { self.unforce(); set_bar_state(self.bar); show_bars(true); self.replaced = false; } self.tray(false); self.pace.set(0); PostQuitMessage(0); }
    unsafe fn relocate(&mut self) { let (m, d) = monitor(); if m == self.mon && d == self.ui.dpi { return; } self.mon = m; self.ui.dpi = d; self.ui.screen_w = (m.right - m.left) as f32 / d; self.ui.close_pop(); self.ui.layout(); if self.reserved > 0 { reserve(self.dock.h, &self.mon, 0, true, WM_BAR); self.reserved = 0; } self.system(); }
}
fn put(d: &mut [u16], s: &str) { let v: Vec<u16> = s.encode_utf16().take(d.len() - 1).collect(); d[..v.len()].copy_from_slice(&v); d[v.len()] = 0; }

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let lp = || ((l.0 as i16) as f32, ((l.0 >> 16) as i16) as f32);
    if m == WM_TRAY && l.0 as u32 == WM_RBUTTONUP { if let Ok(mn) = CreatePopupMenu() { let _ = AppendMenuW(mn, MF_STRING, 1, w!("Tùy chỉnh dock")); let _ = AppendMenuW(mn, MF_STRING, 2, w!("Thoát dock")); let mut p = POINT::default(); let _ = GetCursorPos(&mut p); let _ = SetForegroundWindow(h); let c = TrackPopupMenu(mn, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, None, h, None); let _ = DestroyMenu(mn); with(|s| { if c.0 == 1 { s.ui.settings() } else if c.0 == 2 { s.ui.out.push(Act::Quit) } s.poke() }); } return LRESULT(0); }
    // Khung hình không được chen trước chuột và phím
    if m == WM_FRAME { let mut q = MSG::default(); for (a, b) in [(WM_MOUSEFIRST, WM_MOUSELAST), (WM_KEYFIRST, WM_KEYLAST)] { let mut n = 0; while n < 40 && PeekMessageW(&mut q, None, a, b, PM_REMOVE).as_bool() { if q.message == WM_QUIT { PostQuitMessage(0); return LRESULT(0); } let _ = TranslateMessage(&q); DispatchMessageW(&q); n += 1; } } }
    let r = with(|s| {
        let thumb = h == s.thumb.h; let dock = h == s.dock.h; let pop = h == s.pop.h;
        match m {
            WM_FRAME => { s.pace.0.done.store(true, SeqCst); s.frame() } WM_TIMER if w.0 == T_SEC => { s.second(); s.poke() } WM_TIMER if w.0 == T_WIN => { let _ = KillTimer(Some(h), T_WIN); s.refresh(); s.poke() }
            WM_VER => return Some(LRESULT(VER)), WM_TIMER if w.0 == T_HOVER => s.hover(), WM_TIMER if w.0 == T_EDGE => s.edge(),
            WM_DATA => { s.data(); s.poke() } WM_OPEN => { s.ui.settings(); s.poke() } WM_TRAY if l.0 as u32 == WM_LBUTTONUP => { s.ui.settings(); s.poke() }
            WM_MOUSEACTIVATE if dock => return Some(LRESULT(MA_NOACTIVATE as isize)),
            WM_MOUSEMOVE if dock => { if !s.tracking { s.tracking = true; let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); } let p = s.at(); s.ui.mouse_move(p.0, p.1); if s.ui.hover.is_some() && s.thumb.want.is_empty() { SetTimer(Some(s.dock.h), T_HOVER, 100, None); } s.poke() }
            WM_MOUSELEAVE => { if dock { s.tracking = false; s.ui.mouse_leave() } else { s.ui.pop_leave() } s.poke() }
            WM_PAINT if thumb => s.thumb_blit(), WM_ERASEBKGND if thumb => return Some(LRESULT(1)), WM_MOUSEACTIVATE if thumb => return Some(LRESULT(MA_NOACTIVATE as isize)),
            WM_MOUSEMOVE if thumb => { let p = lp(); let k = s.thumb_at(p.0, p.1); if k != s.thumb.hot { s.thumb.hot = k; s.thumb_paint(); } }
            WM_LBUTTONUP | WM_MBUTTONUP if thumb => { let p = lp(); if let Some((i, x)) = s.thumb_at(p.0, p.1) { let w = s.thumb.shots[i].0; if x || m == WM_MBUTTONUP { s.ui.out.push(Act::Close(w)) } else { s.thumb_hide(); s.ui.out.push(Act::Activate(w)) } } s.poke() }
            WM_LBUTTONDOWN if dock => { s.thumb_hide(); SetCapture(h); let p = s.at(); s.ui.mouse_down(p.0, p.1) } WM_LBUTTONUP if dock => { let p = s.at(); if w.0 & 4 != 0 { s.ui.cancel_drag(); s.ui.middle(p.0, p.1); } else { s.ui.mouse_up(p.0, p.1); } let _ = ReleaseCapture(); s.poke() } WM_CAPTURECHANGED if dock => { s.ui.cancel_drag(); s.poke() }
            WM_RBUTTONUP if dock => { let p = s.at(); s.ui.running = running(); s.thumb_hide(); s.ui.right(p.0, p.1); s.poke() } WM_MBUTTONUP if dock => { let p = s.at(); s.ui.middle(p.0, p.1); s.poke() }
            WM_MOUSEWHEEL => { let up = ((w.0 >> 16) as i16) > 0; if s.ui.pop.is_some() { s.ui.pop_wheel(up) } else { let p = s.at(); s.ui.wheel(p.0, p.1, up) } s.poke() }
            WM_MOUSEMOVE if pop => { let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); let p = lp(); let d = s.ui.dpi; s.ui.pop_move(p.0 / d, p.1 / d); s.poke() }
            WM_LBUTTONDOWN if pop => { SetCapture(h); let p = lp(); let d = s.ui.dpi; s.ui.pop_down(p.0 / d, p.1 / d); s.poke() } WM_LBUTTONUP if pop => { let _ = ReleaseCapture(); s.ui.pop_up() }
            WM_CHAR if pop => { if let Some(c) = char::from_u32(w.0 as u32) { s.ui.pop_char(c) } s.poke() } WM_ACTIVATE if pop && w.0 & 0xffff == 0 && s.settled() => { s.ui.close_pop(); s.poke() }
            WM_DISPLAYCHANGE | WM_DPICHANGED => { s.relocate(); s.poke() } WM_ENDSESSION if dock && w.0 != 0 => s.close(), WM_CLOSE => { s.close() }
            // Báo hiệu của Windows dành cho thanh taskbar: cửa sổ mới, đóng, đổi, gọi chú ý
            _ if m == s.hook && dock => { match w.0 as u32 { 0x8006 => { if hw(l.0) != s.fg { s.ui.flash(l.0); } } 4 | 0x8004 => { s.ui.flash.remove(&l.0); } _ => {} } SetTimer(Some(h), T_WIN, 60, None); s.poke() }
            _ if m == s.taskbar_msg && dock => { s.tray(true); s.reserved = 0; let r = s.replaced; s.replaced = false; if r { s.system() } else { s.system() } s.poke() }
            _ => return None,
        }
        Some(LRESULT(0))
    });
    r.flatten().unwrap_or_else(|| DefWindowProcW(h, m, w, l))
}
