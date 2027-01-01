//! Các lời gọi Windows: cửa sổ đang mở, icon, nhạc, âm lượng, taskbar, mạng.
use crate::core::model::*;
use resvg::tiny_skia::{IntSize, Pixmap};
use std::{collections::HashMap, ffi::OsStr, os::windows::ffi::OsStrExt, path::{Path, PathBuf}, sync::mpsc::Sender};
use windows::{core::*, Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*, Imaging::*}, Media::Audio::{Endpoints::*, *}, Networking::WinHttp::*, Storage::FileSystem::*, System::{LibraryLoader::*, Environment, Com::{StructuredStorage::*, *}, Registry::*, SystemInformation::*, Threading::*}, UI::{Input::KeyboardAndMouse::*, Shell::{Common::*, PropertiesSystem::*, *}, WindowsAndMessaging::*}}};

pub fn wide(s: impl AsRef<OsStr>) -> Vec<u16> { s.as_ref().encode_wide().chain([0]).collect() }
pub fn hw(h: isize) -> HWND { HWND(h as *mut _) }
fn from_w(b: &[u16]) -> String { String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]) }
pub fn env(k: &str) -> String { std::env::var(k).unwrap_or_default() }
/// Có thư mục "du-lieu" nằm cạnh file exe thì cài đặt lưu ở đó, không thì lưu trong AppData.
pub fn portable() -> Option<PathBuf> { let d = std::env::current_exe().ok()?.parent()?.join("du-lieu"); d.is_dir().then_some(d) }
pub fn data_dir() -> PathBuf { let p = portable().unwrap_or_else(|| PathBuf::from(env("APPDATA")).join("CuuLongDock")); let _ = std::fs::create_dir_all(&p); p }
/// Chuyển cài đặt từ chỗ cũ sang chỗ mới một lần, rồi dọn chỗ cũ. Chỉ xoá những file do chính dock tạo ra.
pub fn migrate() {
    let new = data_dir(); let app = PathBuf::from(env("APPDATA")); let read = |p: &Path| std::fs::read_to_string(p).ok().filter(|s| serde_json::from_str::<Cfg>(s).is_ok());
    for old in ["CuuLongDock", "DockDao"].map(|n| app.join(n)) {
        if old == new || !old.is_dir() { continue; } let walls: Vec<PathBuf> = std::fs::read_dir(old.join("hinh-nen")).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
        if !new.join("dock.json").exists() { let Some(j) = read(&old.join("dock.json")) else { continue }; if std::fs::write(new.join("dock.json"), &j).is_err() || read(&new.join("dock.json")).is_none() { log("khong chuyen duoc cai dat, giu nguyen cho cu"); return; } if !walls.is_empty() { let _ = std::fs::create_dir_all(wall_dir()); for f in &walls { let _ = std::fs::copy(f, wall_dir().join(f.file_name().unwrap())); } } log(format!("da chuyen cai dat tu {}", old.display())); }
        if !walls.iter().all(|f| wall_dir().join(f.file_name().unwrap()).exists()) { continue; } for f in walls { let _ = std::fs::remove_file(f); } let _ = std::fs::remove_dir(old.join("hinh-nen")); for n in ["dock.json", "dock.tmp", "dock.log", "cua-so.txt", "nen-0.png", "nen-1.png"] { let _ = std::fs::remove_file(old.join(n)); } log(format!("don cho cu: {}", if std::fs::remove_dir(&old).is_ok() { "xong" } else { "con file khac, de lai" }));
    }
}
pub fn log(s: impl AsRef<str>) { use std::io::Write; let p = data_dir().join("dock.log"); if std::fs::metadata(&p).map_or(false, |m| m.len() > 200_000) { let _ = std::fs::remove_file(&p); } if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) { let _ = writeln!(f, "{}", s.as_ref()); } }

/* ---------- Cửa sổ ---------- */
unsafe fn title(h: HWND) -> String { let mut b = [0u16; 300]; let n = GetWindowTextW(h, &mut b); String::from_utf16_lossy(&b[..n as usize]) }
pub unsafe fn class(h: HWND) -> String { let mut b = [0u16; 128]; let n = GetClassNameW(h, &mut b); String::from_utf16_lossy(&b[..n as usize]) }
pub unsafe fn pid(h: HWND) -> u32 { let mut p = 0; GetWindowThreadProcessId(h, Some(&mut p)); p }
#[derive(Default)]
pub struct Procs { info: HashMap<u32, (String, String)>, names: HashMap<String, String> }
impl Procs {
    pub fn forget(&mut self) { self.info.clear(); }
    unsafe fn get(&mut self, pid: u32) -> Option<(String, String)> {
        if let Some(r) = self.info.get(&pid) { return Some(r.clone()); }
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?; let mut b = [0u16; 1024]; let mut n = 1024; let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok();
        let mut a = [0u16; 512]; let mut m = 512; let id = if app_id(p, &mut m, a.as_mut_ptr()) == 0 { from_w(&a) } else { String::new() }; let _ = CloseHandle(p);
        if !ok { return None; } let r = (String::from_utf16_lossy(&b[..n as usize]), id); self.info.insert(pid, r.clone()); Some(r)
    }
    unsafe fn of(&mut self, h: HWND) -> Option<(String, String)> {
        let id = pid(h); let Some(r) = self.get(id) else { return Some((format!("pid:{id}\\{}", proc_name(id)), String::new())) }; if !r.0.to_lowercase().ends_with("\\applicationframehost.exe") { return Some(r); }
        // App Store: khung cửa sổ luôn mang mã app, kể cả khi thu nhỏ (lúc đó nội dung bên trong bị tách ra)
        let a = win_aumid(h); let mut c = FindWindowExW(Some(h), None, w!("Windows.UI.Core.CoreWindow"), None).unwrap_or_default(); if c.is_invalid() { c = GetWindow(h, GW_CHILD).unwrap_or_default(); while !c.is_invalid() && pid(c) == id { c = GetWindow(c, GW_HWNDNEXT).unwrap_or_default(); } }
        let inner = if c.is_invalid() { None } else { self.get(pid(c)) }; if !a.is_empty() { return Some((inner.map(|i| i.0).unwrap_or(r.0), a)); } inner.or(Some(r))
    }
    unsafe fn name(&mut self, p: &(String, String), t: &str) -> String {
        let k = if p.1.is_empty() { p.0.clone() } else { p.1.clone() }; if let Some(n) = self.names.get(&k) { return n.clone(); } if !p.1.is_empty() && p.0.to_lowercase().ends_with("\\applicationframehost.exe") { return t.to_string(); }
        let mut n = file_desc(&p.0).unwrap_or_default(); if n.is_empty() { n = if !p.1.is_empty() { t.to_string() } else { Path::new(&p.0).file_stem().map(|s| s.to_string_lossy().into()).unwrap_or_default() }; } self.names.insert(k, n.clone()); n
    }
}
/// Tìm hàm lúc chạy để máy nào thiếu cũng không chết app.
unsafe fn app_id(p: HANDLE, n: *mut u32, b: *mut u16) -> u32 {
    type F = unsafe extern "system" fn(HANDLE, *mut u32, *mut u16) -> u32; static F: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    match F.get_or_init(|| GetModuleHandleW(w!("kernel32.dll")).ok().and_then(|k| GetProcAddress(k, s!("GetApplicationUserModelId"))).filter(|_| GetModuleHandleW(w!("ntdll.dll")).ok().and_then(|n| GetProcAddress(n, s!("wine_get_version"))).is_none()).map(|f| f as usize)) { Some(f) => std::mem::transmute::<usize, F>(*f)(p, n, b), None => 1 }
}
unsafe fn proc_name(id: u32) -> String { use windows::Win32::System::Diagnostics::ToolHelp::*; let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return "app".into() }; let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() }; let mut r = "app".to_string(); let mut ok = Process32FirstW(s, &mut e).is_ok(); while ok { if e.th32ProcessID == id { r = from_w(&e.szExeFile); break; } ok = Process32NextW(s, &mut e).is_ok(); } let _ = CloseHandle(s); r }
unsafe fn file_desc(p: &str) -> Option<String> {
    let w = wide(p); let n = GetFileVersionInfoSizeW(PCWSTR(w.as_ptr()), None); if n == 0 { return None; } let mut b = vec![0u8; n as usize]; GetFileVersionInfoW(PCWSTR(w.as_ptr()), None, n, b.as_mut_ptr() as _).ok()?;
    let mut q = std::ptr::null_mut(); let mut l = 0; if !VerQueryValueW(b.as_ptr() as _, w!("\\VarFileInfo\\Translation"), &mut q, &mut l).as_bool() || l < 4 { return None; } let t = *(q as *const [u16; 2]);
    let k = wide(format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription", t[0], t[1])); if !VerQueryValueW(b.as_ptr() as _, PCWSTR(k.as_ptr()), &mut q, &mut l).as_bool() || l < 2 { return None; }
    Some(from_w(std::slice::from_raw_parts(q as *const u16, l as usize)).trim().to_string())
}
/// Đúng luật của taskbar: cửa sổ hiện, và hoặc có WS_EX_APPWINDOW, hoặc không có cửa sổ mẹ và không phải tool window.
/// Thu nhỏ, không tiêu đề, chạy quyền quản trị đều tính. Trả về lý do nếu bị loại.
unsafe fn is_task(h: HWND, me: u32) -> std::result::Result<(), &'static str> {
    if !IsWindowVisible(h).as_bool() { return Err("an"); } let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32; let app = ex & WS_EX_APPWINDOW.0 != 0; if pid(h) == me { return Err("dock"); }
    if !app { if ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 { return Err("tool"); } if let Ok(o) = GetWindow(h, GW_OWNER) { if !o.is_invalid() { return Err("co me"); } } }
    let c = class(h); if matches!(c.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Windows.UI.Core.CoreWindow") { return Err("he thong"); }
    let mut k = 0u32; if DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut k as *mut _ as _, 4).is_ok() && k != 0 { return Err("cloak"); }
    if !IsIconic(h).as_bool() { let mut r = RECT::default(); let _ = GetWindowRect(h, &mut r); if (r.right - r.left < 2 || r.bottom - r.top < 2) && GetWindowTextLengthW(h) == 0 { return Err("rong"); } } Ok(())
}
/// Danh sách cửa sổ và lý do giữ/loại, để dò lỗi. Không ghi tiêu đề.
pub unsafe fn dump(p: &mut Procs) { let mut v: Vec<HWND> = vec![]; let _ = EnumWindows(Some(collect), LPARAM(&mut v as *mut _ as isize)); let me = std::process::id(); let mut o = String::new(); for h in v { let r = is_task(h, me); if r == Err("an") { continue; } let e = p.of(h).map(|i| i.0.rsplit('\\').next().unwrap_or("").to_string() + " " + &i.1).unwrap_or("?".into()); o += &format!("{:<9} {:08x} nho={} {} | {}\n", match r { Ok(()) => "HIEN", Err(e) => e }, GetWindowLongW(h, GWL_EXSTYLE), IsIconic(h).as_bool() as u8, class(h), e); } let _ = std::fs::write(data_dir().join("cua-so.txt"), o); }
unsafe extern "system" fn collect(h: HWND, l: LPARAM) -> BOOL { (*(l.0 as *mut Vec<HWND>)).push(h); true.into() }
pub unsafe fn windows(p: &mut Procs, fg: HWND, dirs: &[String]) -> Vec<App> {
    let mut v: Vec<HWND> = vec![]; let _ = EnumWindows(Some(collect), LPARAM(&mut v as *mut _ as isize)); let me = std::process::id(); let mut r: Vec<App> = vec![];
    for h in v { if is_task(h, me).is_err() { continue; } let Some(i) = p.of(h) else { continue }; let t = title(h); let low = i.0.to_lowercase(); let br = low.ends_with("\\chrome.exe") || low.ends_with("\\msedge.exe") || low.ends_with("\\brave.exe"); let wa = if br { win_aumid(h) } else { String::new() };
        // Trang web cài thành app (Netflix, ChatGPT...) là một icon riêng, không gộp vào trình duyệt
        let pwa = wa.contains("_crx_"); let key = if pwa { &wa } else if i.1.is_empty() { &i.0 } else { &i.1 }.to_lowercase(); let prof = if !pwa && low.ends_with("\\chrome.exe") { profile_of(&wa, dirs) } else { String::new() }; let k = match r.iter().position(|a| a.key == key) { Some(k) => k, None => { let (name, icon, cmd) = if pwa { win_relaunch(h) } else { Default::default() }; r.push(App { name: if name.is_empty() { p.name(&i, &t) } else { name }, key, path: i.0, aumid: if pwa { String::new() } else { i.1 }, icon, cmd, ..Default::default() }); r.len() - 1 } };
        r[k].wins.push(Win { h: h.0 as isize, title: t, prof }); if h == fg && !IsIconic(h).as_bool() { r[k].active = h.0 as isize; } }
    r.sort_by(|a, b| a.key.cmp(&b.key)); for a in &mut r { a.wins.sort_by_key(|w| w.h); } r
}
const AUMID: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 5 };
unsafe fn prop(s: &IPropertyStore) -> Option<String> { prop_of(s, &AUMID) }
unsafe fn prop_of(s: &IPropertyStore, k: &PROPERTYKEY) -> Option<String> { let v = s.GetValue(k).ok()?; let p = PropVariantToStringAlloc(&v).ok()?; let r = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); if r.is_empty() { None } else { Some(r) } }
unsafe fn win_relaunch(h: HWND) -> (String, String, String) { let Ok(s) = SHGetPropertyStoreForWindow::<IPropertyStore>(h) else { return Default::default() }; let g = |pid| prop_of(&s, &PROPERTYKEY { fmtid: AUMID.fmtid, pid }).unwrap_or_default(); (g(4), g(3), g(2)) }
unsafe fn win_aumid(h: HWND) -> String { SHGetPropertyStoreForWindow::<IPropertyStore>(h).ok().and_then(|s| prop(&s)).unwrap_or_default() }
pub unsafe fn activate(h: HWND) { if !IsWindow(Some(h)).as_bool() { return; } if IsIconic(h).as_bool() { let _ = ShowWindowAsync(h, SW_RESTORE); } SwitchToThisWindow(h, true); let _ = SetForegroundWindow(h); }
/// (có cửa sổ phóng to / chạm đáy, đang toàn màn hình)
pub unsafe fn fg_state(fg: HWND, mon: &RECT, bottom: i32) -> (bool, bool) {
    if fg.is_invalid() || !IsWindow(Some(fg)).as_bool() || IsIconic(fg).as_bool() || !IsWindowVisible(fg).as_bool() { return (false, false); } let c = class(fg); if matches!(c.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow" | "#32769") || fg == GetDesktopWindow() || fg == GetShellWindow() { return (false, false); }
    let mut r = RECT::default(); let _ = GetWindowRect(fg, &mut r); if (r.left + r.right) / 2 < mon.left || (r.left + r.right) / 2 >= mon.right || (r.top + r.bottom) / 2 >= mon.bottom || (r.top + r.bottom) / 2 < mon.top { return (false, false); }
    let z = IsZoomed(fg).as_bool(); let cap = GetWindowLongW(fg, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0; let full = r.left <= mon.left && r.top <= mon.top && r.right >= mon.right && r.bottom >= mon.bottom && !(z && cap); (z || r.bottom > bottom, full)
}
/// Đường dẫn exe (chữ thường) và pid của mọi chương trình đang chạy.
unsafe fn procs() -> Vec<(u32, String)> { use windows::Win32::System::ProcessStatus::*; let mut v = vec![0u32; 4096]; let mut n = 0; if EnumProcesses(v.as_mut_ptr(), (v.len() * 4) as u32, &mut n).is_err() { return vec![]; } v.truncate(n as usize / 4); v.into_iter().filter_map(|id| { let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?; let mut b = [0u16; 1024]; let mut n = 1024; let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok(); let _ = CloseHandle(p); ok.then(|| (id, String::from_utf16_lossy(&b[..n as usize]).to_lowercase())) }).collect() }
pub unsafe fn running() -> std::collections::HashSet<String> { procs().into_iter().map(|p| p.1).collect() }
/// Tắt ngang. Có cửa sổ thì chỉ tắt đúng chương trình đang giữ các cửa sổ đó; không có thì tắt mọi tiến trình của file exe này.
pub unsafe fn kill(w: &[isize], exe: &str) -> bool {
    let me = std::process::id(); let mut ids: Vec<u32> = if w.is_empty() { procs().into_iter().filter(|p| p.1 == exe).map(|p| p.0).collect() } else { w.iter().map(|h| pid(hw(*h))).collect() }; ids.sort(); ids.dedup(); let mut ok = !ids.is_empty();
    for id in ids { if id == 0 || id == me { continue; } match OpenProcess(PROCESS_TERMINATE, false, id) { Ok(p) => { ok &= TerminateProcess(p, 1).is_ok(); let _ = CloseHandle(p); } Err(e) => ok &= e.code() == ERROR_INVALID_PARAMETER.to_hresult() } } ok
}
pub unsafe fn keys(n: &str) {
    let k: &[u16] = match n { "start" => &[0x5B], "quick" => &[0x5B, 0x41], "notify" => &[0x5B, 0x4E], "traykey" => &[0x5B, 0x42], "enter" => &[0x0D], "desktop" => &[0x5B, 0x44], "taskview" => &[0x5B, 0x09], "play" => &[0xB3], "next" => &[0xB0], _ => return };
    let mk = |v: u16, up: bool| { let mut f = KEYBD_EVENT_FLAGS(0); if v == 0x5B || v >= 0xB0 { f |= KEYEVENTF_EXTENDEDKEY; } if up { f |= KEYEVENTF_KEYUP; } INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(v), dwFlags: f, ..Default::default() } } } };
    let v: Vec<INPUT> = k.iter().map(|v| mk(*v, false)).chain(k.iter().rev().map(|v| mk(*v, true))).collect(); SendInput(&v, size_of::<INPUT>() as i32);
}

/* ---------- Taskbar Windows và vùng chừa chỗ ---------- */
fn abd(h: HWND) -> APPBARDATA { APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: h, ..Default::default() } }
unsafe fn tray() -> HWND { FindWindowW(w!("Shell_TrayWnd"), None).unwrap_or_default() }
pub unsafe fn bar_state() -> isize { SHAppBarMessage(ABM_GETSTATE, &mut abd(tray())) as isize }
pub unsafe fn set_bar_state(s: isize) { let mut d = abd(tray()); d.lParam = LPARAM(s); SHAppBarMessage(ABM_SETSTATE, &mut d); }
pub unsafe fn show_bars(on: bool) {
    let c = if on { SW_SHOW } else { SW_HIDE }; let t = tray(); if !t.is_invalid() && IsWindowVisible(t).as_bool() != on { let _ = ShowWindow(t, c); }
    let mut s = HWND::default(); loop { s = FindWindowExW(None, Some(s), w!("Shell_SecondaryTrayWnd"), None).unwrap_or_default(); if s.is_invalid() { break; } if IsWindowVisible(s).as_bool() != on { let _ = ShowWindow(s, c); } }
}
/// Dự phòng khi Windows không chịu ẩn: làm trong suốt và đẩy xuống dưới màn hình.
pub unsafe fn force_bars(hide: bool) {
    let mut v = vec![tray()]; let mut s = HWND::default(); loop { s = FindWindowExW(None, Some(s), w!("Shell_SecondaryTrayWnd"), None).unwrap_or_default(); if s.is_invalid() { break; } v.push(s); }
    for h in v { if h.is_invalid() { continue; } let ex = GetWindowLongPtrW(h, GWL_EXSTYLE); if hide { SetWindowLongPtrW(h, GWL_EXSTYLE, ex | WS_EX_LAYERED.0 as isize | WS_EX_TRANSPARENT.0 as isize); let _ = SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA); } else { let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA); SetWindowLongPtrW(h, GWL_EXSTYLE, ex & !(WS_EX_TRANSPARENT.0 as isize)); } }
}
pub unsafe fn bar_visible() -> bool { let t = tray(); !t.is_invalid() && IsWindowVisible(t).as_bool() }
pub unsafe fn bar_height(m: &RECT) -> i32 { let t = tray(); if t.is_invalid() || !IsWindowVisible(t).as_bool() || bar_state() & 1 == 1 { return 0; } let mut r = RECT::default(); let _ = GetWindowRect(t, &mut r); if r.bottom >= m.bottom - 2 && r.top > (m.top + m.bottom) / 2 && r.right - r.left > (m.right - m.left) / 2 { m.bottom - r.top } else { 0 } }
pub unsafe fn reserve(h: HWND, m: &RECT, px: i32, have: bool, cb: u32) {
    let mut d = abd(h); if have { SHAppBarMessage(ABM_REMOVE, &mut d); } if px <= 0 { return; } d.uCallbackMessage = cb; SHAppBarMessage(ABM_NEW, &mut d); d.uEdge = ABE_BOTTOM; d.rc = *m; d.rc.top = m.bottom - px; SHAppBarMessage(ABM_QUERYPOS, &mut d); d.rc.top = d.rc.bottom - px; SHAppBarMessage(ABM_SETPOS, &mut d);
}

/* ---------- Âm lượng, máy, thùng rác ---------- */
unsafe fn vol() -> Result<IAudioEndpointVolume> { let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?; e.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None) }
pub unsafe fn get_vol() -> Option<(i32, bool)> { let v = vol().ok()?; Some(((v.GetMasterVolumeLevelScalar().ok()? * 100.).round() as i32, v.GetMute().ok()?.as_bool())) }
pub unsafe fn set_vol(n: i32) { if let Ok(v) = vol() { let _ = v.SetMasterVolumeLevelScalar(n as f32 / 100., std::ptr::null()); let _ = v.SetMute(false, std::ptr::null()); } }
pub unsafe fn mute() { if let Ok(v) = vol() { if let Ok(m) = v.GetMute() { let _ = v.SetMute(!m.as_bool(), std::ptr::null()); } } }
pub unsafe fn bin() -> i64 { let mut i = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() }; if SHQueryRecycleBinW(None, &mut i).is_ok() { i.i64NumItems } else { 0 } }
#[derive(Default)] pub struct Cpu(u64, u64);
impl Cpu { pub unsafe fn read(&mut self) -> (i32, i32) { let (mut a, mut b, mut c) = Default::default(); let _ = GetSystemTimes(Some(&mut a), Some(&mut b), Some(&mut c)); let u = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64; let (i, t) = (u(a), u(b) + u(c)); let (di, dt) = (i.wrapping_sub(self.0), t.wrapping_sub(self.1)); let first = self.1 == 0; *self = Cpu(i, t);
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() }; let _ = GlobalMemoryStatusEx(&mut m); (if first || dt == 0 { 0 } else { (100 - (100 * di.min(dt) / dt)) as i32 }, m.dwMemoryLoad as i32) } }
pub fn now() -> Now { let t = unsafe { GetLocalTime() }; Now { h: t.wHour as i32, mi: t.wMinute as i32, d: t.wDay as i32, m: t.wMonth as i32, y: t.wYear as i32 } }
pub unsafe fn autostart(on: bool) {
    let k = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"); let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, k, w!("DockDao")); if on { let v = wide(format!("\"{}\"", std::env::current_exe().unwrap_or_default().display())); let _ = RegSetKeyValueW(HKEY_CURRENT_USER, k, w!("CuuLongDock"), REG_SZ.0, Some(v.as_ptr() as _), (v.len() * 2) as u32); } else { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, k, w!("CuuLongDock")); }
}
unsafe fn reg(root: HKEY, k: PCWSTR) -> Option<String> { let mut b = [0u16; 600]; let mut n = 1200; if RegGetValueW(root, k, None, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) == ERROR_SUCCESS { Some(from_w(&b).trim_matches('"').to_string()) } else { None } }
pub fn chrome_exe() -> Option<String> { let k = w!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\chrome.exe"); unsafe { reg(HKEY_CURRENT_USER, k).or_else(|| reg(HKEY_LOCAL_MACHINE, k)) }.into_iter().chain(["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"].map(|e| env(e) + "\\Google\\Chrome\\Application\\chrome.exe")).find(|p| Path::new(p).exists()) }

/* ---------- Ảnh ---------- */
pub fn pix(b: Vec<u8>, w: u32, h: u32) -> Option<Pixmap> { Pixmap::from_vec(b, IntSize::from_wh(w, h)?) }
pub unsafe fn icon(src: &str) -> Option<Pixmap> {
    let l = src.to_lowercase();
    let p = if let Some(id) = src.strip_prefix("shell:AppsFolder\\") { package_icon(id) } else if l.ends_with(".lnk") { lnk_icon(src) } else if l.ends_with(".exe") || l.ends_with(".ico") { file_icon(src, 0) } else if let Some((f, n)) = src.rsplit_once(',') { n.trim().parse().ok().and_then(|n| file_icon(f.trim_matches('"'), n)) } else { None };
    p.or_else(|| icon_shell(src)).or_else(|| icon_old(src)).map(|p| crate::core::draw::shrink(&trim(p), 96))
}
/// Cắt lề trong suốt để mọi icon to bằng nhau.
fn trim(p: Pixmap) -> Pixmap {
    let (w, h) = (p.width() as usize, p.height() as usize); let d = p.data(); let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0); for y in 0..h { for x in 0..w { if d[(y * w + x) * 4 + 3] > 24 { x0 = x0.min(x); x1 = x1.max(x + 1); y0 = y0.min(y); y1 = y1.max(y + 1); } } } if x1 <= x0 || y1 <= y0 { return p; }
    let n = (x1 - x0).max(y1 - y0); if n * 100 > w.max(h) * 90 { return p; } let n = n + n / 16; let (cx, cy) = ((x0 + x1) / 2, (y0 + y1) / 2); let mut o = vec![0u8; n * n * 4]; for y in 0..n { for x in 0..n { let (sx, sy) = ((cx + x) as i64 - n as i64 / 2, (cy + y) as i64 - n as i64 / 2); if sx >= 0 && sy >= 0 && (sx as usize) < w && (sy as usize) < h { let (a, b) = ((y * n + x) * 4, (sy as usize * w + sx as usize) * 4); o[a..a + 4].copy_from_slice(&d[b..b + 4]); } } } pix(o, n as u32, n as u32).unwrap_or(p)
}
/// Icon gốc cỡ lớn nhất trong file, không bị Windows đóng khung.
unsafe fn file_icon(f: &str, n: i32) -> Option<Pixmap> { let f = expand(f); let mut p = [0u16; 260]; let w = wide(&f); if w.len() > 260 { return None; } p[..w.len()].copy_from_slice(&w); let mut h = [HICON::default()]; if PrivateExtractIconsW(&p, n, 256, 256, Some(&mut h), None, 0) == 0 || h[0].is_invalid() { return None; } from_hicon(h[0], 256) }
unsafe fn expand(s: &str) -> String { let w = wide(s); let mut b = [0u16; 600]; let n = Environment::ExpandEnvironmentStringsW(PCWSTR(w.as_ptr()), Some(&mut b)); if n == 0 { s.into() } else { from_w(&b) } }
unsafe fn from_hicon(h: HICON, z: i32) -> Option<Pixmap> { let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: z, biHeight: -z, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() }; let dc = CreateCompatibleDC(None); let mut b = std::ptr::null_mut(); let bm = CreateDIBSection(None, &bi, DIB_RGB_COLORS, &mut b, None, 0).ok()?; let old = SelectObject(dc, bm.into()); let _ = DrawIconEx(dc, 0, 0, h, z, z, 0, None, DI_NORMAL); let v = std::slice::from_raw_parts(b as *const u8, (z * z * 4) as usize).to_vec(); SelectObject(dc, old); let _ = DeleteObject(bm.into()); let _ = DeleteDC(dc); let _ = DestroyIcon(h); if v.iter().all(|x| *x == 0) { None } else { fix(v, z as u32, z as u32) } }
unsafe fn lnk_icon(f: &str) -> Option<Pixmap> {
    let w = wide(f); let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?; l.cast::<IPersistFile>().ok()?.Load(PCWSTR(w.as_ptr()), STGM_READ).ok()?; let mut b = [0u16; 1024]; let mut n = 0; let _ = l.GetIconLocation(&mut b, &mut n); let i = from_w(&b); if !i.is_empty() { if let Some(p) = file_icon(&i, n) { return Some(p); } }
    let mut b = [0u16; 1024]; let _ = l.GetPath(&mut b, std::ptr::null_mut(), 0); let t = from_w(&b); if t.to_lowercase().ends_with(".exe") { file_icon(&t, 0) } else { None }
}
/// App từ Store: lấy đúng ảnh "unplated" mà taskbar dùng, thay vì bản có nền màu.
unsafe fn package_icon(aumid: &str) -> Option<Pixmap> {
    use windows::Management::Deployment::PackageManager; let (fam, app) = aumid.split_once('!')?; let pk = PackageManager::new().ok()?.FindPackagesByUserSecurityIdPackageFamilyName(&HSTRING::new(), &HSTRING::from(fam)).ok()?.into_iter().next()?; let root = PathBuf::from(pk.InstalledPath().ok()?.to_string_lossy());
    let x = std::fs::read_to_string(root.join("AppxManifest.xml")).ok()?; let a = x.find(&format!("Id=\"{app}\""))?; let k = "Square44x44Logo=\""; let i = x[a..].find(k)? + a + k.len(); let logo = root.join(&x[i..i + x[i..].find('"')?]); let stem = logo.file_stem()?.to_string_lossy().to_lowercase();
    let mut best: Option<(i32, PathBuf)> = None; for e in std::fs::read_dir(logo.parent()?).ok()?.flatten() { let n = e.file_name().to_string_lossy().to_lowercase(); if !n.starts_with(&format!("{stem}.")) || !n.ends_with(".png") || n.contains("contrast") { continue; } let num = |k: &str| n.find(k).and_then(|i| n[i + k.len()..].split(|c: char| !c.is_ascii_digit()).next().and_then(|v| v.parse::<i32>().ok())); let mut v = num("targetsize-").or(num("scale-").map(|s| s * 44 / 100)).unwrap_or(44).min(256); if n.contains("unplated") { v += 1000; } if n.contains("lightunplated") { v -= 500; } if best.as_ref().map_or(true, |b| v > b.0) { best = Some((v, e.path())); } }
    let f = best.map(|b| b.1).unwrap_or(logo); decode_to(&std::fs::read(f).ok()?, 256)
}
/// Dự phòng: rút icon trực tiếp từ file.
unsafe fn icon_old(src: &str) -> Option<Pixmap> {
    let mut p = [0u16; 260]; let w = wide(src); if w.len() > 260 { return None; } p[..w.len()].copy_from_slice(&w); let mut h = [HICON::default()]; if PrivateExtractIconsW(&p, 0, 96, 96, Some(&mut h), None, 0) == 0 || h[0].is_invalid() { let mut i = SHFILEINFOW::default(); SHGetFileInfoW(PCWSTR(w.as_ptr()), FILE_FLAGS_AND_ATTRIBUTES(0), Some(&mut i), size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | SHGFI_LARGEICON); h[0] = i.hIcon; } if h[0].is_invalid() { return None; }
    let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: 96, biHeight: -96, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() }; let dc = CreateCompatibleDC(None); let mut b = std::ptr::null_mut(); let bm = CreateDIBSection(None, &bi, DIB_RGB_COLORS, &mut b, None, 0).ok()?; let old = SelectObject(dc, bm.into()); let _ = DrawIconEx(dc, 0, 0, h[0], 96, 96, 0, None, DI_NORMAL); let v = std::slice::from_raw_parts(b as *const u8, 96 * 96 * 4).to_vec(); SelectObject(dc, old); let _ = DeleteObject(bm.into()); let _ = DeleteDC(dc); let _ = DestroyIcon(h[0]); if v.iter().all(|x| *x == 0) { None } else { fix(v, 96, 96) }
}
fn fix(mut px: Vec<u8>, w: u32, h: u32) -> Option<Pixmap> { if px.chunks_exact(4).all(|p| p[3] == 0) { for p in px.chunks_exact_mut(4) { p[3] = 255; } } for p in px.chunks_exact_mut(4) { for k in 0..3 { p[k] = p[k].min(p[3]); } } pix(px, w, h) }
unsafe fn icon_shell(src: &str) -> Option<Pixmap> {
    let w = wide(src); let f: IShellItemImageFactory = SHCreateItemFromParsingName(PCWSTR(w.as_ptr()), None).ok()?; let hb = f.GetImage(SIZE { cx: 96, cy: 96 }, SIIGBF_ICONONLY).ok()?;
    let mut bm = BITMAP::default(); GetObjectW(hb.into(), size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as _)); let (w, h) = (bm.bmWidth, bm.bmHeight.abs()); let mut px = vec![0u8; (w * h * 4) as usize];
    let mut bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() }; let dc = GetDC(None); GetDIBits(dc, hb, 0, h as u32, Some(px.as_mut_ptr() as _), &mut bi, DIB_RGB_COLORS); ReleaseDC(None, dc); let _ = DeleteObject(hb.into());
    if px.iter().all(|x| *x == 0) { None } else { fix(px, w as u32, h as u32) }
}
/// Giải mã PNG/JPEG bằng bộ giải mã có sẵn của Windows, cắt vuông, thu còn 80 px.
pub unsafe fn decode(b: &[u8]) -> Option<Pixmap> { decode_to(b, 80) }
unsafe fn decode_to(b: &[u8], z: u32) -> Option<Pixmap> {
    let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?; let s = SHCreateMemStream(Some(b))?; let d = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?; let fr = d.GetFrame(0).ok()?; let (mut w, mut h) = (0, 0); fr.GetSize(&mut w, &mut h).ok()?; if w == 0 || h == 0 || w > 6000 || h > 6000 { return None; }
    let c = f.CreateFormatConverter().ok()?; c.Initialize(&fr, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeCustom).ok()?; let q = w.min(h); let r = WICRect { X: ((w - q) / 2) as i32, Y: ((h - q) / 2) as i32, Width: q as i32, Height: q as i32 }; let mut o = vec![0u8; (q * q * 4) as usize]; c.CopyPixels(&r, q * 4, &mut o).ok()?; Some(crate::core::draw::shrink(&pix(o, q, q)?, z))
}

/* ---------- Ghim ---------- */
pub unsafe fn pin_from(p: &Path) -> Option<Pin> {
    let file = p.to_string_lossy().to_string(); let stem = p.file_stem()?.to_string_lossy().to_string(); if !file.to_lowercase().ends_with(".lnk") { return Some(Pin { key: file.to_lowercase(), name: stem, launch: file.clone(), icon: file, ..Default::default() }); }
    let w = wide(&file); let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?; l.cast::<IPersistFile>().ok()?.Load(PCWSTR(w.as_ptr()), STGM_READ).ok()?; let mut b = [0u16; 1024]; let _ = l.GetPath(&mut b, std::ptr::null_mut(), 0); let t = from_w(&b); let mut b = [0u16; 1024]; let _ = l.GetArguments(&mut b); let args = from_w(&b);
    if t.is_empty() {
        let id = SHGetPropertyStoreFromParsingName::<_, _, IPropertyStore>(PCWSTR(w.as_ptr()), None, GPS_DEFAULT).ok().and_then(|s| prop(&s)); if id.as_deref() == Some("Microsoft.Windows.Explorer") || stem.contains("Explorer") { return Some(explorer()); }
        return Some(match id { Some(id) => Pin { key: id.to_lowercase(), name: stem, launch: file, icon: format!("shell:AppsFolder\\{id}"), aumid: id, ..Default::default() }, None => Pin { key: file.to_lowercase(), name: stem, launch: file.clone(), icon: file, ..Default::default() } });
    }
    let mut n = Pin { key: t.to_lowercase(), name: stem, launch: file.clone(), icon: file, ..Default::default() };
    // Lối tắt của trang web cài thành app: nhận theo mã riêng, không theo chrome_proxy.exe
    if args.contains("--app-id") { if let Some(id) = SHGetPropertyStoreFromParsingName::<_, _, IPropertyStore>(PCWSTR(w.as_ptr()), None, GPS_DEFAULT).ok().and_then(|s| prop(&s)) { n.key = id.to_lowercase(); return Some(n); } }
    // App chạy qua Update.exe (Discord, Slack...): nhận diện theo thư mục và exe thật
    if let Some(i) = args.find("--processStart") { let e = args[i + 14..].trim_start_matches(['=', ' ', '"']).split(['"', ' ']).next().unwrap_or(""); if !e.is_empty() { n.exe = e.to_lowercase(); n.dir = Path::new(&n.key).parent()?.to_string_lossy().into(); } } Some(n)
}
fn explorer() -> Pin { let e = env("SystemRoot") + "\\explorer.exe"; Pin { key: e.to_lowercase(), name: "File Explorer".into(), launch: e.clone(), icon: e, ..Default::default() } }
pub unsafe fn taskbar_pins() -> Vec<Pin> {
    let mut v: Vec<Pin> = vec![]; if let Ok(d) = std::fs::read_dir(env("APPDATA") + "\\Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar") { let mut f: Vec<_> = d.flatten().collect(); f.sort_by_key(|e| e.metadata().and_then(|m| m.created()).ok()); for e in f { if e.path().extension().map_or(false, |x| x.eq_ignore_ascii_case("lnk")) { if let Some(p) = pin_from(&e.path()) { if !v.iter().any(|q| q.key == p.key) { v.push(p) } } } } }
    let e = explorer(); if !v.iter().any(|p| p.key == e.key) { v.insert(0, e); } v.truncate(30); v
}
unsafe fn pick() -> Option<Pin> {
    let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?; let _ = d.SetTitle(w!("Chọn app để ghim")); let _ = d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("Ứng dụng"), pszSpec: w!("*.exe;*.lnk") }]); let _ = d.SetOptions(FOS_NODEREFERENCELINKS | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM);
    let s = wide(env("ProgramData") + "\\Microsoft\\Windows\\Start Menu\\Programs"); if let Ok(f) = SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(s.as_ptr()), None) { let _ = d.SetDefaultFolder(&f); } d.Show(None).ok()?; let n = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?; let p = n.to_string().ok(); CoTaskMemFree(Some(n.0 as _)); pin_from(Path::new(&p?))
}
/// Lệnh có tham số, dạng "C:\\...\\x.exe" --abc.
fn split_cmd(c: &str) -> Option<(String, String)> { let r = c.strip_prefix('"')?; let (e, a) = r.split_once('"')?; Some((e.into(), a.trim().into())) }
unsafe fn open(file: &str, args: &str) -> bool { let (f, a) = (wide(file), wide(args)); let dir = wide(Path::new(file).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default()); ShellExecuteW(None, None, PCWSTR(f.as_ptr()), if args.is_empty() { PCWSTR::null() } else { PCWSTR(a.as_ptr()) }, if file.contains(":\\") { PCWSTR(dir.as_ptr()) } else { PCWSTR::null() }, SW_SHOWNORMAL).0 as isize > 32 }

/* ---------- Mạng (WinHTTP) ---------- */
unsafe fn get(host: &str, path: &str) -> Option<String> {
    struct H(*mut std::ffi::c_void); impl Drop for H { fn drop(&mut self) { unsafe { if !self.0.is_null() { let _ = WinHttpCloseHandle(self.0); } } } }
    let s = H(WinHttpOpen(w!("CuuLongDock/1"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0)); let _ = WinHttpSetTimeouts(s.0, 8000, 8000, 8000, 12000); let h = wide(host); let c = H(WinHttpConnect(s.0, PCWSTR(h.as_ptr()), 443, 0)); let p = wide(path); let r = H(WinHttpOpenRequest(c.0, w!("GET"), PCWSTR(p.as_ptr()), None, None, std::ptr::null(), WINHTTP_FLAG_SECURE)); if r.0.is_null() { return None; }
    WinHttpSendRequest(r.0, None, None, 0, 0, 0).ok()?; WinHttpReceiveResponse(r.0, std::ptr::null_mut()).ok()?; let mut o = vec![]; loop { let mut b = [0u8; 4096]; let mut n = 0; WinHttpReadData(r.0, b.as_mut_ptr() as _, 4096, &mut n).ok()?; if n == 0 || o.len() > 400_000 { break; } o.extend_from_slice(&b[..n as usize]); } String::from_utf8(o).ok()
}
fn enc(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }

/* ---------- Luồng phụ ---------- */
pub enum Job { Admin(Pin), OpenWith(String, Vec<String>), Import, Wall(String, crate::core::scene::Light, [f32; 3], (u32, u32), usize), WallOff(String), Icon(String, String), Weather(City), City(String), Launch(Pin), Profile(String), OpenBin, TaskMgr, Profiles }
pub enum Msg { Icon(String, Pixmap), Media(Option<(String, String, bool, Option<Pixmap>)>), Weather(Weather), City(Option<City>), Pin(Pin), Pins(Vec<Pin>), WallOld(String), Profiles(Vec<(String, String, Option<Pixmap>)>), Toast(String) }
#[derive(Clone)] pub struct Out { pub tx: Sender<Msg>, pub h: isize, pub msg: u32 }
impl Out { fn put(&self, m: Msg) { if self.tx.send(m).is_ok() { unsafe { let _ = PostMessageW(Some(hw(self.h)), self.msg, WPARAM(0), LPARAM(0)); } } } }
pub fn chrome_dir() -> PathBuf { PathBuf::from(env("LOCALAPPDATA") + "\\Google\\Chrome\\User Data") }
pub fn chrome_profiles() -> Vec<(String, String)> { if chrome_exe().is_none() { return vec![]; } std::fs::read_to_string(chrome_dir().join("Local State")).map(|s| parse_profiles(&s)).unwrap_or_default() }
pub fn worker(rx: std::sync::mpsc::Receiver<Job>, out: Out) {
    std::thread::Builder::new().stack_size(512 << 10).spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        for j in rx { match j {
            Job::Icon(k, s) => if let Some(p) = icon(&s) { out.put(Msg::Icon(k, p)) },
            Job::Weather(c) => { if let Some(w) = get("api.open-meteo.com", &format!("/v1/forecast?latitude={}&longitude={}&current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,is_day,precipitation,cloud_cover&daily=temperature_2m_max,temperature_2m_min,weather_code,precipitation_probability_max&forecast_days=4&timezone=auto", c.lat, c.lon)).and_then(|s| parse_weather(&c.name, &s)) { out.put(Msg::Weather(w)) } }
            Job::City(q) => { if let Some(c) = crate::core::places::find(&q) { out.put(Msg::City(Some(c))); continue; } let v = get("geocoding-api.open-meteo.com", &format!("/v1/search?count=10&language=vi&name={}", enc(&q))).and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()); out.put(Msg::City(v.and_then(|v| { // Trùng tên nhiều nơi: ưu tiên chỗ đông dân, trung tâm tỉnh, và ở Việt Nam
                let x = v["results"].as_array()?.iter().enumerate().max_by_key(|(i, x)| x["population"].as_i64().unwrap_or(0) + if x["country_code"] == "VN" { 300_000 } else { 0 } + if x["feature_code"].as_str().map_or(false, |f| f.starts_with("PPLA") || f == "PPLC") { 150_000 } else { 0 } - *i as i64)?.1; Some(City { name: x["name"].as_str()?.into(), lat: x["latitude"].as_f64()?, lon: x["longitude"].as_f64()? }) }))) }
            Job::Launch(p) => { let ok = if let Some((e, a)) = split_cmd(&p.launch) { open(&e, &a) } else if p.aumid.is_empty() { open(&p.launch, "") } else { open("explorer.exe", &format!("shell:AppsFolder\\{}", p.aumid)) }; if !ok { log(format!("khong mo duoc {}", p.launch)); out.put(Msg::Toast(format!("Không mở được {}", p.name))) } }
            Job::Profile(d) => if let Some(e) = chrome_exe() { open(&e, &format!("--profile-directory=\"{}\"", d.replace('"', ""))); },
            Job::OpenWith(e, f) => { let a: Vec<String> = f.iter().map(|x| format!("\"{x}\"")).collect(); open(&e, &a.join(" ")); }
            Job::Admin(p) => { let f = if p.key.ends_with(".exe") { p.key.clone() } else { p.launch.clone() }; let w = wide(&f); ShellExecuteW(None, w!("runas"), PCWSTR(w.as_ptr()), None, None, SW_SHOWNORMAL); }
            Job::Import => out.put(Msg::Pins(taskbar_pins())),
            // Vẽ lâu cỡ một hai giây nên chạy riêng, không giữ chân các việc khác
            Job::Wall(th, li, m, (w, h), n) => { let out = out.clone(); std::thread::spawn(move || { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL); let Some(p) = custom_wall(m, w, h).or_else(|| crate::core::wall::render(&th, &li, m[0], m[1], m[2], w, h)) else { return };
                if let Some(old) = wall_get() { if !["\\DockDao\\nen-", "\\CuuLongDock\\nen-", "\\du-lieu\\nen-"].iter().any(|k| old.contains(k)) { out.put(Msg::WallOld(if old.is_empty() { "-".into() } else { old })); } } let f = data_dir().join(format!("nen-{}.png", n % 2)); if p.save_png(&f).is_ok() { drop(p); if !wall_set(&f.to_string_lossy()) { log("khong dat duoc hinh nen"); } } }); }
            Job::WallOff(old) => if old == "-" { if let Ok(d) = CoCreateInstance::<_, IDesktopWallpaper>(&DesktopWallpaper, None, CLSCTX_ALL) { let _ = d.Enable(false); } } else { wall_set(&old); }
            Job::OpenBin => { open("explorer.exe", "shell:RecycleBinFolder"); } Job::TaskMgr => { open(&(env("SystemRoot") + "\\System32\\Taskmgr.exe"), ""); }
            Job::Profiles => { let d = chrome_dir(); out.put(Msg::Profiles(chrome_profiles().into_iter().map(|(k, n)| { let p = std::fs::read(d.join(&k).join("Google Profile Picture.png")).ok().and_then(|b| decode(&b)); (k, n, p) }).collect())) }
        } }
    }).unwrap();
}
pub fn wall_dir() -> PathBuf { data_dir().join("hinh-nen") }
const GUIDE: &str = "Bo anh cua may vao day neu muon dung thay hinh dock tu ve.\r\nTen file: binhminh, ngay, chieu, dem (duoi .png hoac .jpg). Thieu file nao thi dung file gan nhat.\r\nDock tu pha tu anh nay sang anh kia theo gio that. Xoa het anh la quay ve hinh tu ve.\r\n\r\nPrompt goi y cho ChatGPT (lam lan luot 4 anh, giu nguyen bo cuc):\r\n\r\nWide 16:9 desktop wallpaper, painterly digital illustration of a calm Mekong Delta river in southern Vietnam. Horizon at two thirds from the top. Left side: tall leaning coconut palms, a small stilt house with thatched roof, nipa palms. Right side: a few smaller palms. One wooden sampan with a rower in a conical hat, small, slightly right of center. Large empty sky for desktop icons, soft reflections on the water, quiet bottom edge, warm brown, teal and cream palette, no text. Time of day: early sunrise with light mist.\r\n\r\nSau do nhan tiep: Same exact composition, time of day: clear midday. / golden sunset. / night with full moon, stars and one lit window.\r\n";
/// Ảnh người dùng tự bỏ vào thư mục hinh-nen, pha theo giờ.
unsafe fn custom_wall(m: [f32; 3], w: u32, h: u32) -> Option<Pixmap> {
    let d = wall_dir(); if !d.exists() { let _ = std::fs::create_dir_all(&d); let _ = std::fs::write(d.join("HUONG-DAN.txt"), GUIDE); } let f: Vec<Option<PathBuf>> = ["binhminh", "ngay", "chieu", "dem"].iter().map(|n| ["png", "jpg", "jpeg", "webp"].iter().map(|e| d.join(format!("{n}.{e}"))).find(|p| p.exists())).collect(); if f.iter().all(|x| x.is_none()) { return None; }
    let near = |i: usize| [0usize, 1, 3, 2].iter().map(|k| (i + k) % 4).find(|k| f[*k].is_some()).unwrap(); let (a, b, t) = crate::core::wall::phase(m[0], m[1], m[2]); let (a, b) = (near(a), near(b)); let mut p = cover(f[a].as_ref()?, w, h)?; if a != b && t > 0.01 { if let Some(q) = cover(f[b].as_ref()?, w, h) { let k = (t * 256.) as u32; for (x, y) in p.data_mut().iter_mut().zip(q.data()) { *x = ((*x as u32 * (256 - k) + *y as u32 * k) >> 8) as u8; } } } for q in p.data_mut().chunks_exact_mut(4) { q.swap(0, 2); q[3] = 255; } Some(p)
}
/// Đọc ảnh, co và cắt cho vừa khít màn hình.
unsafe fn cover(f: &Path, w: u32, h: u32) -> Option<Pixmap> {
    let fa: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?; let n = wide(f); let d = fa.CreateDecoderFromFilename(PCWSTR(n.as_ptr()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand).ok()?; let fr = d.GetFrame(0).ok()?; let (mut iw, mut ih) = (0, 0); fr.GetSize(&mut iw, &mut ih).ok()?; let k = (w as f32 / iw.max(1) as f32).max(h as f32 / ih.max(1) as f32); let (sw, sh) = (((iw as f32 * k).ceil() as u32).max(w), ((ih as f32 * k).ceil() as u32).max(h));
    let c = fa.CreateFormatConverter().ok()?; c.Initialize(&fr, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeCustom).ok()?; let s = fa.CreateBitmapScaler().ok()?; s.Initialize(&c, sw, sh, WICBitmapInterpolationModeFant).ok()?; let mut o = vec![0u8; (w * h * 4) as usize]; s.CopyPixels(&WICRect { X: ((sw - w) / 2) as i32, Y: ((sh - h) / 2) as i32, Width: w as i32, Height: h as i32 }, w * 4, &mut o).ok()?; pix(o, w, h)
}
unsafe fn wall_get() -> Option<String> { let d: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL).ok()?; let p = d.GetWallpaper(None).ok()?; let r = p.to_string().ok(); CoTaskMemFree(Some(p.0 as _)); r }
unsafe fn wall_set(f: &str) -> bool { let w = wide(f); let Ok(d) = CoCreateInstance::<_, IDesktopWallpaper>(&DesktopWallpaper, None, CLSCTX_ALL) else { return SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(w.as_ptr() as _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE).is_ok() }; let _ = d.SetPosition(DWPOS_FILL); d.SetWallpaper(None, PCWSTR(w.as_ptr())).is_ok() }
/// Những gì được kéo thả vào dock, thành các món ghim được. Món thứ hai: đường dẫn nếu là tài liệu thường.
pub unsafe fn dropped(o: &IDataObject) -> Vec<(Pin, Option<String>)> {
    let Ok(a) = SHCreateShellItemArrayFromDataObject::<_, IShellItemArray>(o) else { return vec![] }; let n = a.GetCount().unwrap_or(0).min(12); let mut v = vec![]; let g = |i: &IShellItem, k| i.GetDisplayName(k).ok().map(|p| { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s });
    for i in 0..n { let Ok(i) = a.GetItemAt(i) else { continue }; let name = g(&i, SIGDN_NORMALDISPLAY).unwrap_or_default();
        match g(&i, SIGDN_FILESYSPATH) { Some(f) => { let l = f.to_lowercase(); let doc = !(l.ends_with(".exe") || l.ends_with(".lnk") || Path::new(&f).is_dir()); if let Some(mut p) = pin_from(Path::new(&f)) { if !name.is_empty() && !l.ends_with(".exe") { p.name = name; } v.push((p, doc.then_some(f))); } }
            None => if let Some(id) = g(&i, SIGDN_PARENTRELATIVEPARSING).filter(|s| s.len() > 2) { v.push((Pin { key: id.to_lowercase(), name, launch: format!("shell:AppsFolder\\{id}"), icon: format!("shell:AppsFolder\\{id}"), aumid: id, ..Default::default() }, None)) } } } v
}
pub fn dialog(out: Out) { std::thread::spawn(move || unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); if let Some(p) = pick() { out.put(Msg::Pin(p)) } }); }
/// Win+B đưa con trỏ vào nút ^ của khay, Enter để xổ ra. Chờ taskbar kịp hiện.
pub fn open_tray(wait: u64) { std::thread::spawn(move || unsafe { let z = |n| std::thread::sleep(std::time::Duration::from_millis(n)); z(wait); keys("traykey"); z(260); if class(GetForegroundWindow()) == "Shell_TrayWnd" { keys("enter"); } else { log("khay: Win+B khong vao duoc taskbar"); } }); }
pub fn empty_bin() { std::thread::spawn(|| unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); let _ = SHEmptyRecycleBinW(None, None, 0); }); }
pub fn media(out: Out) {
    use windows::{Media::Control::*, Storage::Streams::*};
    std::thread::Builder::new().stack_size(512 << 10).spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let m = match GlobalSystemMediaTransportControlsSessionManager::RequestAsync().and_then(|a| a.join()) { Ok(m) => m, Err(e) => return log(format!("nhac: {e}")) };
        let mut last: Option<(String, String, bool, bool)> = None; let mut first = true; let mut tries = 0;
        loop {
            let cur = (|| -> Result<_> { let s = m.GetCurrentSession()?; let p = s.TryGetMediaPropertiesAsync()?.join()?; let play = s.GetPlaybackInfo()?.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing; Ok((p.Title()?.to_string_lossy(), p.Artist()?.to_string_lossy(), play, p)) })().ok().filter(|c| !c.0.is_empty());
            let song = |a: &Option<(String, String, bool, bool)>, t: &str, r: &str| a.as_ref().map_or(false, |l| l.0 == t && l.1 == r);
            match cur {
                None => if last.take().is_some() || first { out.put(Msg::Media(None)) },
                Some((t, r, play, p)) => {
                    let same = song(&last, &t, &r); if !same { tries = 0; } let had = same && last.as_ref().unwrap().3;
                    let mut art = None; if !had && tries < 4 { tries += 1; art = (|| -> Result<Option<Pixmap>> { let s = p.Thumbnail()?.OpenReadAsync()?.join()?; let n = s.Size()? as u32; if n == 0 || n > 6 << 20 { return Ok(None); } let d = DataReader::CreateDataReader(&s.GetInputStreamAt(0)?)?; d.LoadAsync(n)?.join()?; let mut b = vec![0u8; n as usize]; d.ReadBytes(&mut b)?; Ok(decode(&b)) })().ok().flatten(); }
                    let has = had || art.is_some(); let c = (t.clone(), r.clone(), play, has); if last.as_ref() != Some(&c) { last = Some(c); out.put(Msg::Media(Some((t, r, play, art)))) }
                }
            }
            first = false; std::thread::sleep(std::time::Duration::from_millis(1000));
        }
    }).unwrap();
}
