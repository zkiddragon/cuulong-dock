//! Trạng thái, bố cục, chuyển động và thao tác chuột của dock.
//! Toạ độ logic: x = 0 ở giữa màn hình, y = 0 là mép trên thân đảo (cao 60).
use crate::{draw::*, lunar, model::*, pop::Pop, scene::{self, Light, Scene}};
use resvg::tiny_skia::{Pixmap, PixmapMut};
use std::{collections::{HashMap, HashSet}, f32::consts::PI, rc::Rc};

pub const UP: f32 = 70.; pub const UP_DRAG: f32 = 270.; pub const DOWN: f32 = scene::DEEP; pub const UP_SCENE: f32 = 92.; const GAP: f32 = 54.; pub const SIDE: f32 = 176.; /// Có cửa sổ phóng to thì ghe hạ xuống chừng này cho đỡ chiếm chỗ.
pub const LOW: f32 = 30.; const G: f32 = 6.;
#[derive(Clone, Debug, PartialEq)]
pub enum Act { Keys(&'static str), Toggle(isize), Activate(isize), Close(isize), Launch(Pin), Profile(String), Volume(i32), Mute, EmptyBin, OpenBin, TaskMgr, Save, System, City(String), Weather, PickApp, Quit, Notify(String, String), Autostart(bool), Icon(String, String), PopOpen, PopClose, Peek, Tray, Admin(Pin), Import, Wall(bool), Kill(Vec<isize>, String, String) }
#[derive(Default, Clone)]
struct It { x: f32, v: f32, w: f32, show: f32, mag: f32, push: f32, hop: f32 }
#[derive(Default, Clone)]
struct Isl { x: f32, vx: f32, w: f32, vw: f32, land: f32 }
pub struct Drag { pub id: String, vis: String, ox: f32, pub out: bool, cool: f32, on: Option<usize>, tilt: f32 }
pub struct Timer { pub left: f32, pub on: bool }

pub struct Ui {
    pub cfg: Cfg, pub wins: Vec<App>, pub profiles: Vec<Profile>, pub media: Option<Media>, pub cpu: i32, pub ram: i32, pub vol: Option<(i32, bool)>, pub bin: i64, pub wx: Option<Weather>, pub now: Now,
    pub icons: HashMap<String, Rc<Pixmap>>, asked: HashSet<String>, pub timer: Timer, pub max: bool, pub full: bool, pub away: bool, pub running: HashSet<String>, pub screen_w: f32, pub dpi: f32, pub s: f32, scene: Scene, pub t: f32, pub out: Vec<Act>,
    it: HashMap<String, It>, isl: Vec<Isl>, pub lay: Vec<Vec<(String, f32, f32)>>, tgt: Vec<(f32, f32)>, pub mouse: Option<(f32, f32)>, pub hover: Option<String>, down: Option<(String, f32, f32)>, pub drag: Option<Drag>,
    toast: Option<(String, f32)>, up: f32, pub slide: f32, roll: (String, String, f32), pub pop: Option<Pop>, pub dirty: bool, pub scene_dirty: bool, tip_a: f32, ring: f32, pano_w: f32, folded: Vec<String>, rings: Vec<scene::Ring>, ring_x: f32, calm: f32, pub no_tip: bool, pub flash: HashSet<isize>, pub drop: Option<(usize, f32)>,
}
pub fn is_app(id: &str) -> bool { id.starts_with("app:") || id.starts_with("run:") || id.starts_with("prof:") }
fn spring(x: &mut f32, v: &mut f32, to: f32, dt: f32, k: f32, c: f32) -> bool { *v += ((to - *x) * k - *v * c) * dt; *x += *v * dt; if (to - *x).abs() < 0.15 && v.abs() < 2. { *x = to; *v = 0.; false } else { true } }
fn ease(x: &mut f32, to: f32, dt: f32, rate: f32) -> bool { let d = to - *x; if d.abs() < 0.004 { *x = to; return false; } *x += d * (1. - (-rate * dt).exp()); true }

impl Ui {
    pub fn new(mut cfg: Cfg, screen_w: f32, dpi: f32) -> Ui {
        cfg.clean(); let left = cfg.minutes as f32 * 60.; let scene = Scene::new(&cfg.theme, dpi, Light::DAY);
        let mut u = Ui { cfg, wins: vec![], profiles: vec![], media: None, cpu: 0, ram: 0, vol: None, bin: 0, wx: None, now: Now::default(), icons: HashMap::new(), asked: HashSet::new(), timer: Timer { left, on: false }, max: false, full: false, away: false, running: HashSet::new(), screen_w, dpi, s: dpi, scene, t: 0., out: vec![], it: HashMap::new(), isl: vec![], lay: vec![], tgt: vec![], mouse: None, hover: None, down: None, drag: None, toast: None, up: 0., slide: 0., roll: Default::default(), pop: None, dirty: true, scene_dirty: true, tip_a: 0., ring: 0., pano_w: 0., folded: vec![], rings: vec![], ring_x: 0., calm: 0., no_tip: false, flash: HashSet::new(), drop: None };
        u.layout(); u
    }
    pub fn theme(&self) -> String { if self.cfg.daily { let n = &self.now; scene::THEMES[lunar::jd(n.d.max(1), n.m.max(1), n.y.max(2000)).rem_euclid(scene::THEMES.len() as i32) as usize].0.into() } else { self.cfg.theme.clone() } }
    /// Ánh sáng hiện tại, làm tròn 5 phút để không phải dựng lại cảnh liên tục.
    fn light(&self) -> Light { let q = self.sun_now(); let mut l = Light::at(q.0, q.1, q.2, q.3); l.cloud = match self.wx.as_ref().map_or(0, |w| w.code) { 0 => 0., 1 | 2 => 0.15, 3 => 0.5, 4..=50 => 0.55, 51..=61 | 80 => 0.7, _ => 1. }; l }
    /// (phút hiện tại, mọc, lặn, ngày âm)
    pub fn sun_now(&self) -> (f32, f32, f32, i32) {
        let n = self.now; let (d, m, y) = (n.d.max(1), n.m.max(1), n.y.max(2000)); let doy = (lunar::jd(d, m, y) - lunar::jd(1, 1, y) + 1) as f32; let (rise, set) = Light::sun_times(doy, self.cfg.city.lat as f32, self.cfg.city.lon as f32); let l = lunar::lunar(d, m, y).d;
        let t = match self.cfg.light.as_str() { "day" => 540., "dusk" => set - 8., "night" => 1290., _ => ((n.h * 60 + n.mi) / 5 * 5) as f32 }; (t, rise, set, l)
    }
    fn rain(&self) -> f32 { if !self.cfg.rain { return 0.; } match self.wx.as_ref().map_or(0, |w| w.code) { 51..=57 => 0.5, 61 | 80 => 0.9, 63..=67 | 81 => 1.4, 82 | 95..=99 => 2., _ => 0. } }
    pub fn pal(&self) -> &scene::Pal { &self.scene.pal }
    pub fn moving(&self) -> bool { self.cfg.motion != "off" }
    pub fn toast(&mut self, s: impl Into<String>) { self.toast = Some((s.into(), 2.8)); self.dirty = true; }
    pub fn save(&mut self) { self.out.push(Act::Save); self.layout(); }
    pub fn has(&self, id: &str) -> bool { self.cfg.islands.iter().any(|a| a.iter().any(|i| i == id)) }

    /* ---------- App và profile ---------- */
    pub fn run_of(&self, p: &Pin) -> Option<&App> { self.wins.iter().find(|w| { let l = w.path.to_lowercase(); w.key == p.key || (l == p.key && w.cmd.is_empty()) || (!p.aumid.is_empty() && w.key == p.aumid.to_lowercase()) || (!p.exe.is_empty() && l.starts_with(&p.dir) && l.ends_with(&format!("\\{}", p.exe))) }) }
    /// Profile theo thứ tự người dùng xếp: (hiện sẵn, gom trong nút +).
    pub fn prof_split(&self) -> (Vec<&Profile>, Vec<&Profile>) {
        let o = &self.cfg.prof_order; let mut v: Vec<&Profile> = self.profiles.iter().collect(); v.sort_by_key(|p| o.iter().position(|d| *d == p.dir).unwrap_or(o.len())); let n = self.cfg.profs.max(1); if v.len() <= n + 1 { return (v, vec![]); } let mut b = v.split_off(n); let mut i = 0; while i < b.len() { if self.chrome_wins(&b[i].dir).next().is_some() { v.push(b.remove(i)); } else { i += 1; } } (v, b)
    }
    /// Đưa profile lên đầu, hoặc cất xuống cuối.
    pub fn prof_move(&mut self, d: &str, first: bool) { let (a, b) = self.prof_split(); let mut o: Vec<String> = a.iter().chain(&b).map(|p| p.dir.clone()).filter(|x| x != d).collect(); if first { o.insert(0, d.into()) } else { o.push(d.into()) } self.cfg.prof_order = o; self.save(); }
    pub fn chrome_wins<'a>(&'a self, dir: &'a str) -> impl Iterator<Item = (&'a Win, bool)> { self.wins.iter().filter(|a| a.path.to_lowercase().ends_with("\\chrome.exe")).flat_map(move |a| a.wins.iter().filter(move |w| w.prof == dir).map(move |w| (w, a.active == w.h))) }
    /// (tên, các cửa sổ, đang dùng, khoá icon, nguồn icon)
    pub fn info(&self, id: &str) -> Option<(String, Vec<Win>, bool, String, String)> {
        if let Some(k) = id.strip_prefix("app:") { let p = self.cfg.pins.get(k)?; let r = self.run_of(p); return Some((p.name.clone(), r.map(|a| a.wins.clone()).unwrap_or_default(), r.map_or(false, |a| a.active != 0), p.key.clone(), p.icon.clone())); }
        if let Some(d) = id.strip_prefix("prof:") { let p = self.profiles.iter().find(|p| p.dir == d)?; let w: Vec<_> = self.chrome_wins(d).collect(); return Some((p.name.clone(), w.iter().map(|x| x.0.clone()).collect(), w.iter().any(|x| x.1), String::new(), String::new())); }
        let a = self.wins.iter().find(|a| Some(a.key.as_str()) == id.strip_prefix("run:"))?; Some((a.name.clone(), a.wins.clone(), a.active != 0, a.key.clone(), if !a.icon.is_empty() { a.icon.clone() } else if a.aumid.is_empty() { a.path.clone() } else { format!("shell:AppsFolder\\{}", a.aumid) }))
    }
    fn expand(&self, a: &[String]) -> Vec<String> {
        let mut r = vec![]; let chrome = self.has("chrome") && !self.profiles.is_empty();
        for i in a { match i.as_str() {
            "running" => for w in &self.wins { if self.cfg.pins.values().any(|p| self.run_of(p).map_or(false, |x| x.key == w.key)) { continue; } if chrome && w.cmd.is_empty() && w.path.to_lowercase().ends_with("\\chrome.exe") && w.wins.iter().all(|w| !w.prof.is_empty()) { continue; } r.push(format!("run:{}", w.key)); },
            "chrome" => { let (a, b) = self.prof_split(); r.extend(a.iter().map(|p| format!("prof:{}", p.dir))); if !b.is_empty() { r.push("more".into()); } } _ => r.push(i.clone()) } }
        r
    }
    fn width(&self, id: &str) -> f32 {
        if is_app(id) { return 44.; }
        match id {
            "clock" => { let (a, b) = self.clock_text(); 24. + text_w(&a, 2, 15.).max(text_w(&b, 0, 11.)).ceil() }
            "weather" => { let (a, b) = self.wx_text(); 58. + text_w(&a, 2, 15.).max(text_w(&b, 0, 11.)).ceil() }
            "stats" => 126.,
            "music" => match &self.media { None => 44., Some(m) => 129. + self.music_w(m) },
            _ => 44.,
        }
    }
    fn music_w(&self, m: &Media) -> f32 { text_w(&m.title, 1, 12.5).max(text_w(&m.artist, 0, 11.)).clamp(56., 124.).ceil() }
    fn clock_text(&self) -> (String, String) { let n = self.now; let l = lunar::lunar(n.d.max(1), n.m.max(1), n.y.max(2000)); (format!("{:02}:{:02}", n.h, n.mi), format!("{}, {}/{} · Âm {}/{}", DOW[lunar::weekday(lunar::jd(n.d.max(1), n.m.max(1), n.y.max(2000))) as usize], n.d, n.m, l.d, l.m)) }
    fn wx_text(&self) -> (String, String) { match &self.wx { Some(w) => (format!("{}°", w.temp.round()), wx_name(w.code).0.into()), None => ("--°".into(), "Đang tải".into()) } }

    /* ---------- Bố cục ---------- */
    fn measure(&self, lists: &[Vec<String>]) -> (Vec<Vec<(String, f32, f32)>>, Vec<f32>, f32) {
        let mut lay = vec![]; let mut ws = vec![];
        for l in lists { let mut x = 10.; let mut row = vec![]; for (i, id) in l.iter().enumerate() { if i > 0 { x += if id.starts_with("run:") && !l[i - 1].starts_with("run:") { G * 2. + 1. } else { G }; } let w = self.width(id); row.push((id.clone(), x, w)); x += w; } ws.push((x + 10.).max(76.)); lay.push(row); }
        let total = ws.iter().sum::<f32>() + GAP * (ws.len() as f32 - 1.); (lay, ws, total)
    }
    pub fn folded(&self) -> &[String] { &self.folded }
    pub fn layout(&mut self) {
        self.dirty = true; self.scene_dirty = true;
        let mut lists: Vec<Vec<String>> = self.cfg.islands.iter().map(|a| self.expand(a)).collect(); self.folded.clear();
        let want = match self.cfg.size.as_str() { "s" => 0.86, "l" => 1.18, _ => 1. }; let cap = self.screen_w * 0.74; let app = |i: &String| i.starts_with("app:") || i.starts_with("run:");
        // Dock không dài quá 3/4 màn hình: app chưa mở mà dư thì gom vào nút +. App đang mở luôn có mặt, như taskbar
        while self.measure(&lists).2 * want > cap { let Some(l) = lists.iter_mut().max_by_key(|l| l.iter().filter(|i| app(i)).count()) else { break }; if l.iter().filter(|i| app(i)).count() <= 8 { break; } let Some(at) = l.iter().rposition(|i| app(i) && self.info(i).map_or(true, |q| q.1.is_empty())) else { break }; self.folded.insert(0, l.remove(at)); if !l.iter().any(|i| i == "moreapps") { let e = l.iter().rposition(|i| app(i)).map_or(0, |e| e + 1); l.insert(e, "moreapps".into()); } }
        let (mut lay, ws, total) = self.measure(&lists); let z = f32::min(want, cap / total).max(0.7).min((self.screen_w - 24.) / (total + 70.)); self.s = self.dpi * (z * 40.).floor() / 40.;
        let th = self.theme(); let li = self.light(); if self.scene.id != th || (self.scene.scale() - self.s).abs() > 0.001 || self.scene.light != li { let fresh = self.scene.id != th; self.scene = Scene::new(&th, self.s, li); if fresh { self.up = 0.; } }
        self.scene.fit(total + SIDE * 2.); self.pano_w = ((total + SIDE * 2.) / 10.).round() * 10.;
        let mut x = -total / 2.; self.tgt = ws.iter().map(|w| { let q = (x, *w); x += w + GAP; q }).collect();
        let snap = self.isl.is_empty() || !self.moving(); while self.isl.len() < ws.len() { let q = self.tgt[self.isl.len()]; let n = self.isl.len() as f32; self.isl.push(Isl { x: q.0, w: q.1, land: if self.moving() { -0.09 * n } else { 1. }, ..Default::default() }); } self.isl.truncate(ws.len());
        if snap { for (a, q) in self.isl.iter_mut().zip(&self.tgt) { a.x = q.0; a.w = q.1; } }
        let mut live = HashSet::new();
        for (r, q) in lay.iter_mut().zip(&self.tgt) { for i in r.iter_mut() { i.1 += q.0; live.insert(i.0.clone()); let e = self.it.entry(i.0.clone()).or_insert(It { x: i.1, w: i.2, show: if snap { 1. } else { 0. }, ..Default::default() }); if snap { e.x = i.1; e.w = i.2; } } }
        self.it.retain(|k, _| live.contains(k)); self.lay = lay;
        for id in live.into_iter().chain(self.folded.clone()) { if let Some((_, _, _, k, src)) = self.info(&id) { if !k.is_empty() && !self.icons.contains_key(&k) && self.asked.insert(k.clone()) { self.out.push(Act::Icon(k, src)); } } }
    }
    pub fn total(&self) -> f32 { let a = self.isl.iter().zip(&self.tgt).map(|(i, q)| (i.x + i.w).max(q.0 + q.1)).fold(0., f32::max); a * 2. }
    fn find(&self, x: f32, y: f32) -> Option<String> { if !(0. ..=62.).contains(&y) { return None; } self.lay.iter().flatten().find(|i| x >= i.1 - G / 2. && x <= i.1 + i.2 + G / 2.).map(|i| i.0.clone()) }
    fn isl_at(&self, x: f32) -> Option<usize> { self.tgt.iter().position(|q| x > q.0 - GAP / 2. && x < q.0 + q.1 + GAP / 2.) }
    pub fn center(&self, id: &str) -> f32 { self.lay.iter().flatten().find(|i| i.0 == id).map_or(0., |i| i.1 + i.2 / 2.) }

    /* ---------- Mỗi khung hình ---------- */
    /// Trả về true khi còn chuyển động của giao diện (không tính cảnh nền).
    pub fn tick(&mut self, dt: f32) -> bool {
        let dt = dt.min(0.05); self.t = (self.t + dt) % 100_000.; let mv = self.moving(); let mut a = false; let k = if mv { 1. } else { 100. };
        for (i, q) in self.isl.iter_mut().zip(&self.tgt) { a |= spring(&mut i.x, &mut i.vx, q.0, dt, 260., 28.); a |= spring(&mut i.w, &mut i.vw, q.1, dt, 260., 28.); if i.land < 1. { i.land = (i.land + dt * 1.6 * k).min(1.); a = true; } }
        let mx = self.mouse.filter(|m| m.1 > -8. && self.pop.is_none() && self.drag.is_none() && mv).map(|m| m.0);
        for (id, x, w) in self.lay.iter().flatten() { let Some(i) = self.it.get_mut(id) else { continue };
            a |= spring(&mut i.x, &mut i.v, *x, dt, 340., 29.); a |= ease(&mut i.w, *w, dt, 14. * k); a |= ease(&mut i.show, 1., dt, 11. * k);
            let (mut m, mut p) = (0., 0.); if let (true, Some(mx)) = (is_app(id), mx) { let d = (x + w / 2. - mx) / 95.; if d.abs() < 1. { m = 0.34 * (d * PI / 2.).cos().powf(1.6); p = d * 6.; } }
            a |= ease(&mut i.mag, m, dt, 18.); a |= ease(&mut i.push, p, dt, 18.); if i.hop > 0. { i.hop = (i.hop - dt * 1.8).max(0.); a = true; } }
        let up = if self.cfg.scene && !self.max { 1. } else { 0. }; let e = ease(&mut self.up, up, dt, 5.5 * k); if e { self.scene_dirty = true; } a |= e;
        a |= ease(&mut self.slide, if self.full || self.away { 1. } else { 0. }, dt, 9. * k);
        if self.roll.2 < 1. { self.roll.2 = (self.roll.2 + dt * 2.2 * k).min(1.); a = true; } if self.ring > 0. { self.ring = (self.ring - dt * 0.6).max(0.); a = true; }
        let tip = !self.no_tip && self.hover.is_some() && self.pop.is_none() && self.drag.is_none(); a |= ease(&mut self.tip_a, if tip { 1. } else { 0. }, dt, 20. * k);
        if let Some(t) = &mut self.toast { t.1 -= dt; a = true; if t.1 <= 0. { self.toast = None; } } if let Some(d) = &mut self.drag { d.cool -= dt; d.tilt *= 0.86; a = true; }
        if let Some(p) = &mut self.pop { a |= p.tick(dt, mv); }
        if !self.flash.is_empty() { self.dirty = true; self.scene_dirty = true; }
        for r in &mut self.rings { r.1 += dt; } self.rings.retain(|r| r.1 < 1.3); if !self.rings.is_empty() { self.scene_dirty = true; }
        let still = self.isl.iter().any(|i| i.land < 1.) || self.drag.is_some() || self.toast.is_some() || self.pop.is_some(); ease(&mut self.calm, if still { 0. } else { 1. }, dt, 3.);
        if a { self.dirty = true; self.scene_dirty = true; } a
    }
    /// Gọi mỗi giây.
    pub fn second(&mut self, now: Now, dt: f32) {
        if now != self.now { let day = now.d != self.now.d || (self.cfg.light == "auto" && now.mi / 5 != self.now.mi / 5); let o = self.clock_text().0; self.now = now; self.roll = (o, self.clock_text().0, if self.moving() { 0. } else { 1. }); if day { self.layout() } else { self.dirty = true } if self.lay.iter().flatten().any(|i| i.0 == "clock" && (i.2 - self.width("clock")).abs() > 0.5) { self.layout(); } }
        if !self.flash.is_empty() { let live: HashSet<isize> = self.wins.iter().flat_map(|a| a.wins.iter().map(|w| w.h)).collect(); self.flash.retain(|h| live.contains(h)); self.dirty = true; } if self.timer.on { self.timer.left -= dt; self.dirty |= self.has("timer"); if self.timer.left <= 0. { let m = self.cfg.minutes; self.timer = Timer { left: m as f32 * 60., on: false }; self.ring = 1.; self.out.push(Act::Notify("Hết giờ rồi".into(), format!("Xong {m} phút. Nghỉ tay một chút."))); } }
    }
    /// Bờ sông đang chìm (có cửa sổ phóng to), chỉ còn ghe và nước.
    pub fn sunk(&self) -> bool { self.up < 0.02 }
    pub fn ambient(&self) -> bool { self.moving() && self.cfg.scene && !self.full && !self.away }
    /// Dock đang hạ thấp bao nhiêu.
    pub fn low(&self) -> f32 { LOW * (1. - self.up) }
    fn dy(&self) -> f32 { self.slide * 170. + self.low() }
    /// Các tiếng cần phát lúc này, đã nhân âm lượng.
    pub fn sounds(&self) -> [(f32, f32); scene::VOICES] {
        if !self.cfg.snd || self.full { return [(0., 0.); scene::VOICES]; } let w = self.screen_w * self.dpi / self.s; let live = self.moving() && self.cfg.motion != "light" && self.cfg.scene && !self.away; let g = (self.cfg.snd_vol as f32 / 100.).powf(1.6) * 2.8;
        self.scene.sounds((w - self.pano_w) / 2., w, self.up, self.t, live).map(|(a, p)| (a * g, p))
    }
    pub fn snd_flip(&mut self) { self.cfg.snd = !self.cfg.snd; if self.cfg.snd && self.cfg.snd_vol < 5 { self.cfg.snd_vol = 45; } self.out.push(Act::Save); self.dirty = true; }
    pub fn snd_set(&mut self, v: i32) { self.cfg.snd_vol = v.clamp(0, 100); self.cfg.snd = self.cfg.snd_vol > 0; self.out.push(Act::Save); self.dirty = true; if let Some(p) = &mut self.pop { p.dirty = true; } }
    pub fn eq(&self) -> bool { self.moving() && !self.full && self.has("music") && self.media.as_ref().map_or(false, |m| m.playing) }

    /* ---------- Dữ liệu mới ---------- */
    /// App gọi chú ý (tin nhắn mới...): icon nhún và sáng cam tới khi mở cửa sổ đó.
    pub fn flash(&mut self, h: isize) { if self.flash.insert(h) { if let Some(id) = self.lay.iter().flatten().map(|i| i.0.clone()).find(|i| is_app(i) && self.info(i).map_or(false, |q| q.1.iter().any(|w| w.h == h))) { if let Some(i) = self.it.get_mut(&id) { i.hop = 2.; } } self.dirty = true; } }
    pub fn set_wins(&mut self, w: Vec<App>) { if w != self.wins { self.wins = w; self.layout(); } }
    pub fn set_icon(&mut self, k: String, p: Pixmap) { self.icons.insert(k, Rc::new(p)); self.dirty = true; }
    pub fn set_media(&mut self, m: Option<Media>) { self.media = m; self.layout(); }
    pub fn set_wx(&mut self, w: Weather) { self.wx = Some(w); self.layout(); }

    /* ---------- Chuột ---------- */
    pub fn mouse_move(&mut self, x: f32, y: f32) {
        let old = self.mouse.replace((x, y)); if self.moving() && (x - self.ring_x).abs() > 26. && self.rings.len() < 14 { self.ring_x = x; self.rings.push((x, 0., 0.6)); } let h = self.find(x, y).filter(|_| self.drag.is_none()); if h != self.hover { self.hover = h; } self.dirty = true;
        if let (Some((id, dx, dy)), None) = (self.down.clone().filter(|d| d.0 != "moreapps"), &self.drag) { if (x - dx).hypot(y - dy) > 7. {
            let bx = self.lay.iter().flatten().find(|i| i.0 == id).map_or(x, |i| i.1); self.close_pop(); self.hover = None;
            self.drag = Some(Drag { ox: dx - bx, id: if id.starts_with("prof:") || id == "more" { "chrome".into() } else { id.clone() }, vis: id, out: false, cool: 0., on: None, tilt: 0. }); } }
        let Some(d) = &mut self.drag else { return }; d.out = y < -100.; if let Some(o) = old { d.tilt = (d.tilt + (x - o.0) * 0.004).clamp(-0.16, 0.16); }
        let on = if d.out { None } else { self.isl_at(x) }; let d = self.drag.as_mut().unwrap(); d.on = on; if let (Some(n), true) = (on, d.cool <= 0.) { self.drag_to(n, x); }
    }
    fn drag_to(&mut self, n: usize, x: f32) {
        let id = self.drag.as_ref().unwrap().id.clone();
        if let Some(k) = id.strip_prefix("run:") { let k = k.to_string(); if self.pin_run(&k, n) { let d = self.drag.as_mut().unwrap(); d.id = format!("app:{k}"); d.vis = d.id.clone(); d.cool = 0.13; self.layout(); } return; }
        let cx = |i: &str| -> Option<f32> { let p: Vec<_> = self.lay.iter().flatten().filter(|q| q.0 == i || (i == "chrome" && (q.0.starts_with("prof:") || q.0 == "more"))).collect(); Some((p.first()?.1 + p.last()?.1 + p.last()?.2) / 2.) };
        let mut v: Vec<String> = self.cfg.islands[n].iter().filter(|i| **i != id).cloned().collect(); let at = v.iter().position(|i| cx(i).map_or(false, |c| x < c)).unwrap_or(v.len()); v.insert(at, id.clone());
        if v == self.cfg.islands[n] { return; } for a in &mut self.cfg.islands { a.retain(|i| *i != id); } self.cfg.islands[n] = v; self.drag.as_mut().unwrap().cool = 0.13; self.layout();
    }
    pub fn pin_run(&mut self, key: &str, n: usize) -> bool {
        let Some(w) = self.wins.iter().find(|w| w.key == key) else { return false }; let ap = !w.aumid.is_empty();
        let p = Pin { key: w.key.clone(), name: w.name.clone(), launch: if w.cmd.is_empty() { w.path.clone() } else { w.cmd.clone() }, icon: if !w.icon.is_empty() { w.icon.clone() } else if ap { format!("shell:AppsFolder\\{}", w.aumid) } else { w.path.clone() }, aumid: w.aumid.clone(), ..Default::default() }; self.add_pin(p, n); true
    }
    /// Chỗ thả từ ngoài vào: đảo nào, chen trước món nào.
    pub fn drop_over(&mut self, x: f32) { let d = self.isl_at(x).map(|n| { let l = &self.lay[n]; let e = l.iter().filter(|i| i.0 != "trash" && !i.0.starts_with("more")).find(|i| x < i.1 + i.2 / 2.).map(|i| i.1 - G / 2.).unwrap_or_else(|| l.iter().filter(|i| i.0 != "trash").last().map_or(self.tgt[n].0 + 10., |i| i.1 + i.2 + G / 2.)); (n, e) }); if d != self.drop { self.drop = d; self.dirty = true; } }
    pub fn drop_pin(&mut self, p: Pin, x: f32) {
        let n = self.isl_at(x).unwrap_or(0); let id = format!("app:{}", p.key); let next = self.lay[n].iter().find(|i| x < i.1 + i.2 / 2. && !i.0.starts_with("run:") && !i.0.starts_with("more")).map(|i| if i.0.starts_with("prof:") { "chrome".to_string() } else { i.0.clone() }).filter(|i| *i != id);
        for a in &mut self.cfg.islands { a.retain(|i| *i != id); } let a = &mut self.cfg.islands[n]; let at = next.and_then(|q| a.iter().position(|i| *i == q)).or_else(|| a.iter().position(|i| i == "running")).unwrap_or(a.len()); a.insert(at, id); self.toast(format!("Đã ghim {}", p.name)); self.cfg.pins.insert(p.key.clone(), p); self.save();
    }
    pub fn app_at(&self, x: f32) -> Option<String> { self.lay.iter().flatten().find(|i| x > i.1 + 6. && x < i.1 + i.2 - 6. && i.0.starts_with("app:")).map(|i| i.0.clone()) }
    pub fn add_pin(&mut self, p: Pin, n: usize) { if self.cfg.pins.contains_key(&p.key) { return; } let id = format!("app:{}", p.key); let a = &mut self.cfg.islands[n]; let at = a.iter().position(|i| i == "running").unwrap_or(a.len()); a.insert(at, id); self.cfg.pins.insert(p.key.clone(), p); }
    pub fn remove(&mut self, id: &str) { for a in &mut self.cfg.islands { a.retain(|i| i != id); } if let Some(k) = id.strip_prefix("app:") { self.cfg.pins.remove(k); } self.save(); }
    pub fn mouse_down(&mut self, x: f32, y: f32) { if self.moving() { self.rings.push((x, 0., 1.25)); } self.down = self.find(x, y).map(|i| (i, x, y)); }
    pub fn mouse_leave(&mut self) { if self.drag.is_none() { self.mouse = None; self.hover = None; self.dirty = true; } }
    pub fn cancel_drag(&mut self) { self.down = None; if self.drag.take().is_some() { self.save(); } }
    pub fn mouse_up(&mut self, x: f32, y: f32) {
        let dn = self.down.take();
        if let Some(d) = self.drag.take() { if d.out { if !d.id.starts_with("run:") { self.toast(if d.id.starts_with("app:") { "Đã bỏ ghim" } else { "Đã cất đi. Lấy lại trong Tùy chỉnh" }); self.remove(&d.id); } } else { if let Some(i) = self.it.get_mut(&d.vis) { i.x = x - d.ox; } self.save(); } return; }
        let Some((id, ..)) = dn else { self.close_pop(); return }; if self.find(x, y).as_deref() != Some(&id) { return; }
        let same = self.pop.as_ref().map_or(false, |p| p.owner == id); self.close_pop(); if same { if id == "amb" { self.snd_flip(); } return; } self.click(&id, x);
    }
    fn click(&mut self, id: &str, x: f32) {
        if is_app(id) { let Some((_, w, ..)) = self.info(id) else { return }; match w.len() { 0 => self.launch(id), 1 => self.out.push(Act::Toggle(w[0].h)), _ => self.open_pop(Pop::wins(id, w)) } return; }
        match id {
            "start" => self.out.push(Act::Keys("start")), "quick" => self.out.push(Act::Keys("quick")), "tray" => self.out.push(Act::Tray), "taskview" => self.out.push(Act::Keys("taskview")), "notify" => self.out.push(Act::Keys("notify")), "desktop" => self.out.push(Act::Keys("desktop")),
            "trash" => self.out.push(Act::OpenBin), "stats" => self.out.push(Act::TaskMgr), "clock" => self.open_pop(Pop::cal()), "weather" => self.open_pop(Pop::weather()), "volume" => self.open_pop(Pop::volume()),
            "amb" => { self.snd_flip(); if self.cfg.snd { self.open_pop(Pop::amb()); } } "more" => self.open_pop(Pop::profs()), "moreapps" => self.open_pop(Pop::apps()), "timer" => self.timer.on = !self.timer.on,
            "music" => if let Some(m) = &mut self.media { let r = self.lay.iter().flatten().find(|i| i.0 == "music").map_or(0., |i| i.1 + i.2) - x; if r < 30. { self.out.push(Act::Keys("next")) } else { m.playing = !m.playing; self.out.push(Act::Keys("play")) } },
            _ => {}
        }
        self.dirty = true;
    }
    pub fn launch(&mut self, id: &str) {
        if let Some(i) = self.it.get_mut(id) { i.hop = 2.; } self.dirty = true;
        if let Some(d) = id.strip_prefix("prof:") { return self.out.push(Act::Profile(d.into())); }
        if let Some(k) = id.strip_prefix("app:") { if let Some(p) = self.cfg.pins.get(k) { self.out.push(Act::Launch(p.clone())); } return; }
        if let Some(a) = self.wins.iter().find(|a| Some(a.key.as_str()) == id.strip_prefix("run:")) { self.out.push(Act::Launch(Pin { name: a.name.clone(), launch: if a.cmd.is_empty() { a.path.clone() } else { a.cmd.clone() }, aumid: a.aumid.clone(), ..Default::default() })); }
    }
    /// File exe của app, chữ thường.
    pub fn exe_of(&self, id: &str) -> Option<String> { if let Some(k) = id.strip_prefix("app:") { let p = self.cfg.pins.get(k)?; if let Some(r) = self.run_of(p) { return Some(r.path.to_lowercase()); } return Some(if p.exe.is_empty() { p.key.clone() } else { format!("{}\\{}", p.dir, p.exe) }); } self.wins.iter().find(|a| Some(a.key.as_str()) == id.strip_prefix("run:")).map(|a| a.path.to_lowercase()) }
    /// Có cho buộc tắt không. File Explorer là vỏ Windows, tắt là mất màn hình nền; profile Chrome dùng chung một tiến trình.
    pub fn can_kill(&self, id: &str) -> bool { let Some(p) = self.exe_of(id) else { return false }; let open = self.info(id).map_or(false, |i| !i.1.is_empty()); !p.ends_with("\\explorer.exe") && !p.ends_with("\\applicationframehost.exe") && (open || self.running.contains(&p)) }
    pub fn middle(&mut self, x: f32, y: f32) { if let Some(id) = self.find(x, y).filter(|i| is_app(i)) { self.launch(&id); } }
    pub fn right(&mut self, x: f32, y: f32) { self.down = None; let id = self.find(x, y); self.close_pop(); if id.as_deref() == Some("amb") { return self.open_pop(Pop::amb()); } let n = self.isl_at(x).unwrap_or(0); let p = Pop::menu(self, id, n, x); self.open_pop(p); }
    pub fn wheel(&mut self, x: f32, y: f32, up: bool) { if self.find(x, y).as_deref() == Some("volume") { self.set_vol(self.vol.map_or(50, |v| v.0) + if up { 4 } else { -4 }); } if self.find(x, y).as_deref() == Some("amb") { let v = if self.cfg.snd { self.cfg.snd_vol } else { 0 }; self.snd_set(v + if up { 5 } else { -5 }); } }
    pub fn set_vol(&mut self, v: i32) { let v = v.clamp(0, 100); self.vol = Some((v, false)); self.out.push(Act::Volume(v)); self.dirty = true; if let Some(p) = &mut self.pop { p.dirty = true; } }
    pub fn open_pop(&mut self, p: Pop) { self.pop = Some(p); self.hover = None; self.dirty = true; self.out.push(Act::PopOpen); }
    pub fn close_pop(&mut self) { if self.pop.take().is_some() { self.dirty = true; self.out.push(Act::PopClose); } }
    pub fn settings(&mut self) { if self.pop.as_ref().map_or(true, |p| p.owner != "settings") { self.close_pop(); let p = Pop::settings(self); self.open_pop(p); } }
    pub fn reserve_px(&self) -> i32 { if self.cfg.reserve && !self.cfg.hide { ((DOWN - LOW - 2.) * self.s).round() as i32 } else { 0 } }

    /* ---------- Vẽ ---------- */
    /// Bảng hình thu nhỏ cửa sổ. `cards`: khung từng thẻ (logic), `shot`: có hình sống từ Windows hay không.
    pub fn draw_thumbs(&self, pm: &mut PixmapMut, id: &str, cards: &[(f32, f32, f32, f32, String, bool)], hot: Option<(usize, bool)>) {
        pm.fill(col("#1c2029", 1.)); let mut c = Cv::new(re(pm), self.dpi); let Some((name, _, _, key, _)) = self.info(id) else { return };
        for (i, (x, y, w, h, title, shot)) in cards.iter().enumerate() {
            let on = hot.map_or(false, |k| k.0 == i); if on { c.rr(*x, *y, *w, *h, 10., white(0.12)); } c.text(&elide(if title.is_empty() { &name } else { title }, 0, 12.5, w - if on { 44. } else { 20. }), x + 10., y + 15., 0, 12.5, white(0.95));
            if on { if hot.unwrap().1 { c.rr(x + w - 28., y + 4., 22., 22., 7., col("#d64545", 1.)); } c.icon(X, x + w - 23.5, y + 8.5, 13. / 18., 1.); }
            c.rr(x + 8., y + 30., w - 16., h - 38., 6., col("#0f1218", 1.)); if !shot { let (cx, cy) = (x + w / 2., y + 30. + (h - 38.) / 2.); if let Some(im) = self.icons.get(&key) { c.image(im, cx - 24., cy - 34., 48., 0., 1.); } else { letter(&mut c, &name, cx - 24., cy - 34., 48., 12., 1.); } c.text_c("Đang thu nhỏ", cx, cy + 30., 0, 12., white(0.65)); }
        }
    }
    /// Ghe chạy vào bến từ bên trái khi dock vừa mở.
    fn sail(&self, i: usize) -> f32 { let l = self.isl[i].land.clamp(0., 1.); -(1. - l).powi(3) * (self.pano_w * 0.5 + 200.) }
    /// Ghe tròng trành: (lệch dọc, độ nghiêng) theo đơn vị logic. Chậm, nhỏ, mỗi ghe một nhịp.
    fn rock(&self, i: usize) -> (f32, f32) { if !self.moving() || !self.cfg.scene { return (0., 0.); } let f = i as f32; let t = self.t; let w = self.isl[i].w.max(160.); let y = 0.55 * (t * 0.83 + f * 1.9).sin() + 0.25 * (t * 0.47 + f).sin(); let r = 1.5 * (t * 0.61 + f * 2.4).sin() + 0.6 * (t * 0.37 + f * 0.8).sin(); (y * self.calm, r * self.calm / (w * 0.5)) }
    fn rock_at(&self, i: usize, x: f32) -> f32 { let (y, k) = self.rock(i); y + k * (x - self.isl[i].x - self.isl[i].w / 2.) }
    /// Ghép ghe và icon (đã vẽ sẵn) lên cảnh.
    fn put_boats(&self, pm: &mut PixmapMut, items: &Pixmap, w: f32, head: f32) {
        let n = self.isl.len(); let s = self.s; let e = |k: usize| ((self.isl[k].x + self.isl[k].w + GAP / 2. + w / 2.) * s) as i32; let over = self.tip_a > 0. || self.toast.is_some() || self.drag.is_some() || self.slide > 0.; let head = head + self.low(); let hop = self.it.values().any(|i| i.hop > 0.);
        let rows = if over { (0, i32::MAX) } else { (((head - if hop { 60. } else { 26. }) * s) as i32, ((head + 66.) * s) as i32) }; let sail = self.isl.iter().any(|i| i.land < 1.);
        for i in 0..n { let (y, k) = self.rock(i); let c = (self.isl[i].x + self.isl[i].w / 2. + w / 2.) * s; warp(pm, items, if sail && n > 0 { if i > 0 { break; } (0, i32::MAX) } else { (if i == 0 { 0 } else { e(i - 1) }, if i + 1 == n { i32::MAX } else { e(i) }) }, rows, c, y * s, k); }
    }
    pub fn draw_scene(&mut self, pm: &mut PixmapMut, items: &Pixmap, w: f32, head: f32) {
        pm.fill(resvg::tiny_skia::Color::TRANSPARENT); let live = self.moving() && self.cfg.motion != "light"; let t = if self.moving() { self.t } else { 3. }; let (up, top, ox) = (self.up, head + self.dy(), (w - self.pano_w) / 2.); if self.slide > 0.97 { return; }
        if self.cfg.scene { let r = self.rain(); self.scene.back(pm, ox, top, up, t, live, r); }
        let boats: Vec<_> = (0..self.isl.len()).map(|i| (self.isl[i].x + self.sail(i) + w / 2., self.isl[i].w)).collect(); self.put_boats(pm, items, w, head);
        if let (Some(m), Some(i)) = (&self.media, self.lay.iter().position(|l| l.iter().any(|q| q.0 == "music"))) { let q = &self.it["music"]; let ex = q.x + 46. + self.music_w(m) + 9.; let mut c = Cv::new(re(pm), self.s); c.ox = w / 2. + self.sail(i); c.oy = top + self.rock_at(i, ex); let held = self.drag.as_ref().map_or(false, |d| d.id == "music"); for (j, p) in [0.70, 0.52, 0.61].iter().enumerate() { let h = if m.playing && self.moving() { 4. + 10. * (0.5 + 0.5 * (t * std::f32::consts::TAU / (p * 1.6) + j as f32 * 2.1).sin()) } else { 4. }; c.rr(ex + j as f32 * 5., 37. - h, 3., h, 1.5, white(if held { 0.25 } else { 0.95 })); } }
        if self.cfg.scene { let rain = self.rain(); let rings: Vec<_> = self.rings.iter().map(|r| (r.0 + w / 2., r.1, r.2)).collect(); self.scene.front(pm, ox, top, up, t, live, rain, &boats, &rings); }
    }
    /// Vùng nhận chuột của từng ghe, gần như trong suốt; ngoài ghe thì bấm xuyên xuống cửa sổ dưới.
    pub fn hit_key(&self) -> Vec<(i32, i32)> { self.tgt.iter().map(|q| (q.0 as i32, q.1 as i32)).collect() }
    pub fn draw_hit(&self, pm: &mut PixmapMut, w: f32) { pm.fill(resvg::tiny_skia::Color::TRANSPARENT); let mut c = Cv::new(re(pm), self.s); c.ox = w / 2.; for q in &self.tgt { c.dash(q.0, 0., q.1, 62., white(0.012)); } }
    pub fn draw_dock(&mut self, pm: &mut PixmapMut, w: f32, up: f32) {
        pm.fill(resvg::tiny_skia::Color::TRANSPARENT); let acc = self.scene.pal.accent.clone(); if self.slide <= 0.97 { let cell = col(&self.scene.pal.cell, 0.62); for i in 0..self.isl.len() {
            let sx = self.sail(i); let (x, iw) = (self.isl[i].x, self.isl[i].w); let top = up + self.dy(); self.scene.hull(pm, i, x + sx + w / 2., top, iw); let mut c = Cv::new(re(pm), self.s); c.ox = w / 2. + sx; c.oy = top;
            if self.drag.as_ref().map_or(false, |d| d.on == Some(i)) { c.rr_line(x + 2., 5., iw - 4., 50., 15., 2., col(&acc, 1.)); }
            for (id, _, _) in &self.lay[i] { if is_app(id) || id == "start" || id.starts_with("more") { continue; } let Some(q) = self.it.get(id) else { continue }; let k = q.show; let (xx, ww) = (q.x + q.w * (1. - k) / 2., q.w * k); c.rr(xx, 8. + 22. * (1. - k), ww, 43. * k, 12., cell); }
        } }
        let mut c = Cv::new(re(pm), self.s); c.ox = w / 2.;
        for i in 0..self.isl.len() {
            if self.slide > 0.97 { continue; } c.oy = up + self.dy(); c.ox = w / 2. + self.sail(i);
            for (j, (id, _, _)) in self.lay[i].iter().enumerate() {
                let Some(q) = self.it.get(id) else { continue }; let held = self.drag.as_ref().map_or(false, |d| d.id == *id || d.vis == *id || (d.id == "chrome" && (id.starts_with("prof:") || id == "more"))); let a = if held { 0.25 } else { 1. } * q.show.min(1.);
                if id.starts_with("run:") && j > 0 && !self.lay[i][j - 1].0.starts_with("run:") { c.rr(q.x - 7., 16., 1., 28., 0.5, white(0.24)); }
                self.item(&mut c, id, q, a, &acc);
            }
        }
        let up = up + self.low(); c.oy = up; c.ox = w / 2.;
        if let Some(d) = &self.drag { if let (Some(m), Some(q)) = (self.mouse, self.it.get(&d.vis)) { let mut g = q.clone(); g.x = m.0 - d.ox; g.show = 1.; g.mag = 0.12; c.oy = up + m.1 - 30.; if !is_app(&d.vis) && d.vis != "more" { c.rr(g.x, 8., g.w, 44., 13., col(&self.scene.pal.cell, if d.out { 0.5 } else { 0.95 })); } self.item(&mut c, &d.vis, &g, if d.out { 0.45 } else { 1. }, &acc); c.oy = up; } }
        if let Some((_, x)) = self.drop { c.rr(x - 1.5, 8., 3., 44., 1.5, col(&acc, 1.)); }
        if self.tip_a > 0.02 { if let Some((id, t)) = self.hover.as_ref().and_then(|h| Some((h, self.tip(h)?))) { let t = elide(&t, 1, 12., 330.); let tw = text_w(&t, 1, 12.) + 20.; let x = (self.center(id) - tw / 2.).clamp(-w / 2. + 4., (w / 2. - tw - 4.).max(-w / 2. + 4.)); let y = if is_app(id) { -42. } else { -32. } + 4. * (1. - self.tip_a); c.rr(x, y, tw, 26., 9., col("#1c2029", self.tip_a)); c.text(&t, x + 10., y + 13., 1, 12., white(self.tip_a)); } }
        if let Some((t, l)) = &self.toast { let a = (l * 4.).min((2.8 - l) * 5.).clamp(0., 1.); let tw = text_w(t, 1, 13.) + 32.; let y = -56. + 10. * (1. - a); c.rr(-tw / 2., y, tw, 36., 12., col("#1c2029", a)); c.text(t, -tw / 2. + 16., y + 18., 1, 13., white(a)); }
    }
    fn tip(&self, id: &str) -> Option<String> {
        if is_app(id) { let n = self.info(id)?.0; return Some(if id.starts_with("prof:") { format!("Chrome: {n}") } else { n }); }
        Some(match id { "start" => "Start".into(), "quick" => "Wi-Fi, pin, cài đặt nhanh".into(), "notify" => "Thông báo".into(), "taskview" => "Xem tất cả cửa sổ đang mở".into(), "tray" => "App chạy ẩn: Zalo, Unikey…".into(), "desktop" => "Hiện màn hình chính".into(), "trash" => if self.bin > 0 { format!("Thùng rác: {} mục", self.bin) } else { "Thùng rác trống".into() },
            "weather" => self.wx.as_ref()?.city.clone(), "volume" => match self.vol { Some((_, true)) => "Đang tắt tiếng".into(), Some((v, _)) => format!("Âm lượng {v}%, lăn chuột để chỉnh"), None => "Âm lượng".into() }, "amb" => if self.cfg.snd { format!("Tiếng sông nước {}%. Bấm để tắt, chuột phải để chỉnh to nhỏ", self.cfg.snd_vol) } else { "Tiếng sông nước đang tắt. Bấm để bật".into() }, "stats" => "Mở Task Manager".into(), "moreapps" => format!("Còn {} app", self.folded.len()), "more" => format!("Còn {} profile Chrome", self.prof_split().1.len()),
            "timer" => if self.timer.on { "Đang đếm, bấm để dừng".into() } else { "Bấm để chạy, chuột phải để đổi phút".into() }, "music" => match &self.media { None => "Mở nhạc ở Spotify, trình duyệt… là hiện ở đây".into(), Some(m) => m.title.clone() }, _ => return None })
    }
    fn item(&self, c: &mut Cv, id: &str, q: &It, a: f32, acc: &str) {
        let hov = self.hover.as_deref() == Some(id);
        if is_app(id) {
            let Some((name, wins, active, key, _)) = self.info(id) else { return }; let hop = if q.hop > 0. { 20. * ((1. - q.hop.fract()) * PI).sin().abs() } else { 0. }; let k = 38. * (1. + q.mag) * (0.3 + 0.7 * q.show); let cx = q.x + 22. + q.push; let (x, y) = (cx - k / 2., 45. - k - hop);
            if let Some(d) = id.strip_prefix("prof:") {
                let p = self.profiles.iter().find(|p| p.dir == d); let kk = k * 0.95; let (x, y) = (cx - kk / 2., 45. - kk - hop); let r = kk / 2.;
                c.rr(x - 1.5, y - 1.5, kk + 3., kk + 3., r + 1.5, white(a * if active { 1. } else { 0.75 }));
                match p.and_then(|p| p.pic.as_ref()) { Some(im) => c.image(im, x, y, kk, r, a), None => { letter(c, &name, x, y, kk, r, a) } }
            } else if let Some(im) = self.icons.get(&key) { c.image(im, x, y, k, 0., a); } else { letter(c, &name, x + 1., y + 1., k - 2., k * 0.26, a); }
            if wins.iter().any(|w| self.flash.contains(&w.h)) { let k = 0.55 + 0.45 * (self.t * 4.5).sin(); c.rr(q.x + 1., 5., 42., 41., 11., col("#ff8a1f", 0.30 * k * a)); c.rr(q.x + 8., 47.3, 28., 3.5, 1.7, col("#ff9a2e", a)); return; }
            if !wins.is_empty() { let w = if active { 16. } else { 5. }; c.rr(q.x + 22. - w / 2., 47.3, w, 3.5, 1.7, if active { col(acc, a) } else { white(0.75 * a) }); } return;
        }
        if hov && !id.starts_with("more") { c.rr(q.x, 8., q.w, 44., 13., white(0.09)); }
        let (x, m) = (q.x, q.x + q.w / 2.);
        match id {
            "start" => c.icon(&START.replace("ACC", acc), m - 12., 18., 1., a), "taskview" => c.icon(VIEW, m - 9.5, 20.5, 19. / 18., a), "tray" => c.icon(TRAY, m - 9.5, 20.5, 19. / 18., a), "quick" => c.icon(WIFI, m - 9.5, 20.5, 19. / 18., a), "notify" => c.icon(BELL, m - 9.5, 20.5, 19. / 18., a), "desktop" => c.icon(DESK, m - 9.5, 20.5, 19. / 18., a),
            "amb" => { let on = self.cfg.snd; c.icon(&AMB.replace("ACC", if on { acc } else { "#fff" }), m - 9.5, 20.5, 19. / 18., a * if on { 1. } else { 0.5 }); if !on { c.icon(SLASH, m - 9.5, 20.5, 19. / 18., a); } }
            "volume" => c.icon(if self.vol.map_or(false, |v| v.1 || v.0 == 0) { MUTE } else { VOL }, m - 9.5, 20.5, 19. / 18., a),
            "trash" => { c.icon(TRASH, m - 13., 15., 1., a); if self.bin > 0 { c.icon(TRASH_FILL, m - 13., 15., 1., a); } }
            "clock" => { let (t, s) = self.clock_text(); let (o, _, k) = &self.roll; let oc: Vec<char> = o.chars().collect(); let mut xx = x + 12.; let e = 1. - (1. - k).powi(3);
                for (j, ch) in t.chars().enumerate() { let cs = ch.to_string(); if *k < 1. && oc.get(j).map_or(false, |p| *p != ch) { c.text(&oc[j].to_string(), xx, 23. - 8. * e, 2, 15., white(a * (1. - e))); c.text(&cs, xx, 23. + 8. * (1. - e), 2, 15., white(a * e)); xx += text_w(&cs, 2, 15.); } else { xx += c.text(&cs, xx, 23., 2, 15., white(a)); } }
                c.text(&s, x + 12., 39.5, 0, 11., white(0.8 * a)); }
            "weather" => { let (t, s) = self.wx_text(); let (k, d) = self.wx.as_ref().map_or((1, true), |w| (wx_name(w.code).1, w.day)); c.icon(&wx_icon(k, d), x + 10., 17., 1., a); c.text(&t, x + 46., 23., 2, 15., white(a)); c.text(&s, x + 46., 39.5, 0, 11., white(0.8 * a)); }
            "stats" => for (j, (n, v)) in [("CPU", self.cpu), ("RAM", self.ram)].iter().enumerate() { let y = 23. + j as f32 * 15.; c.text(n, x + 12., y, 1, 11., white(a)); c.rr(x + 43., y - 2.5, 44., 5., 2.5, white(0.18 * a)); c.rr(x + 43., y - 2.5, (44. * *v as f32 / 100.).max(5.), 5., 2.5, col(acc, a)); let t = v.to_string(); c.text(&t, x + 114. - text_w(&t, 1, 11.), y, 1, 11., white(a)); },
            "more" => { let b = self.prof_split().1; let k = 36. * (0.3 + 0.7 * q.show); c.rr(m - k / 2. - 1.5, 27. - k / 2. - 1.5, k + 3., k + 3., k / 2. + 1.5, white(0.75 * a)); c.rr(m - k / 2., 27. - k / 2., k, k, k / 2., col(if hov { "#3b5f5a" } else { "#24403c" }, a)); c.text_c(&format!("+{}", b.len()), m, 27., 2, 13., white(a));
                if b.iter().any(|p| self.chrome_wins(&p.dir).next().is_some()) { let on = b.iter().any(|p| self.chrome_wins(&p.dir).any(|w| w.1)); let w = if on { 16. } else { 5. }; c.rr(m - w / 2., 47.3, w, 3.5, 1.7, if on { col(acc, a) } else { white(0.75 * a) }); } }
            "moreapps" => { c.rr(m - 18., 9., 36., 36., 10., white(if hov { 0.24 } else { 0.15 } * a)); c.text_c(&format!("+{}", self.folded.len()), m, 27., 2, 13., white(a)); let st: Vec<_> = self.folded.iter().filter_map(|i| self.info(i)).collect(); if st.iter().any(|i| !i.1.is_empty()) { let on = st.iter().any(|i| i.2); let w = if on { 16. } else { 5. }; c.rr(m - w / 2., 47.3, w, 3.5, 1.7, if on { col(acc, a) } else { white(0.75 * a) }); } }
            "timer" => { let tot = self.cfg.minutes as f32 * 60.; let r = (self.ring * 40.).sin() * 5. * self.ring; let m = m + r; c.arc(m, 30., 17., 1., 3.5, white(0.19 * a)); c.arc(m, 30., 17., (self.timer.left / tot).min(1.), 3.5, col(acc, a)); let l = self.timer.left.max(0.).ceil() as i32; let t = if l >= 60 { ((l + 59) / 60).to_string() } else { l.to_string() }; let dim = if self.timer.on || self.timer.left >= tot { 1. } else { 0.55 }; c.text_c(&t, m, 30., 2, 12.5, white(a * dim)); }
            "music" => match &self.media { None => c.icon(NOTE, m - 9., 21., 1., a), Some(md) => {
                match &md.art { Some(im) => c.image(im, x + 6., 14., 32., 9., a), None => { c.rr(x + 6., 14., 32., 32., 9., white(0.15 * a)); c.icon(NOTE, x + 13., 21., 1., a); } }
                let w = self.music_w(md); c.text(&elide(&md.title, 1, 12.5, w), x + 46., 23., 1, 12.5, white(a)); c.text(&elide(if md.artist.is_empty() { "Đang phát" } else { &md.artist }, 0, 11., w), x + 46., 38.5, 0, 11., white(0.8 * a));
                let r = x + 46. + w; let mx = self.mouse.map_or(-1e4, |m| m.0); if hov { let (bx, on) = if mx > x + q.w - 30. { (r + 53., true) } else { (r + 27., mx > r + 20.) }; if on { c.rr(bx, 17., 26., 26., 13., white(0.17)); } }
                c.icon(if md.playing { PAUSE } else { PLAY }, r + 33., 23., 1., a); c.icon(NEXT, r + 59., 23., 1., a); } },
            _ => {}
        }
    }
}
pub fn letter(c: &mut Cv, name: &str, x: f32, y: f32, k: f32, r: f32, a: f32) {
    let h = name.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32)); let p = ["#2f7d8f", "#b5523c", "#6a4fb0", "#3f8a55", "#b0467a", "#3b66b8", "#a87420"]; c.rr(x, y, k, k, r, col(p[h as usize % 7], a));
    let t = name.chars().find(|c| c.is_alphanumeric()).unwrap_or('?').to_uppercase().to_string(); c.text_c(&t, x + k / 2., y + k / 2., 2, k * 0.44, white(a));
}
pub fn wx_name(c: i64) -> (&'static str, u8) { match c { 0 => ("Trời quang", 0), 1 | 2 => ("Ít mây", 1), 3 => ("Nhiều mây", 2), 4..=48 => ("Sương mù", 2), 49..=57 => ("Mưa lất phất", 3), 58..=67 => ("Mưa", 3), 68..=77 => ("Tuyết", 3), 78..=82 => ("Mưa rào", 3), 83..=86 => ("Tuyết", 3), _ => ("Dông", 4) } }
pub fn wx_icon(k: u8, day: bool) -> String {
    let orb = if day { let mut s = "<circle cx=\"9\" cy=\"9\" r=\"4.3\" fill=\"#ffc83d\"/>".to_string(); for a in (0..360).step_by(45) { s += &format!("<path d=\"M9 2.6V.9\" stroke=\"#ffc83d\" stroke-width=\"1.7\" stroke-linecap=\"round\" transform=\"rotate({a} 9 9)\"/>"); } s } else { "<path d=\"M12 3a6.5 6.5 0 1 0 5 9.5A6 6 0 0 1 12 3Z\" fill=\"#ffe6a3\"/>".into() };
    let cl = "<path d=\"M8 21a4 4 0 0 1-.3-8 5.5 5.5 0 0 1 10.500-1A4.600 4.600 0 0 1 19 21Z\" fill=\"#fff\"/>"; let dr: String = [9., 13.5, 18.].iter().map(|x| format!("<path d=\"M{x} 21l-1.200 3.600\" stroke=\"#7cc4ff\" stroke-width=\"1.800\" stroke-linecap=\"round\"/>")).collect();
    match k { 0 => format!("<g transform=\"translate(4 4)\">{orb}</g>"), 1 => orb + cl, 2 => cl.into(), 3 => format!("<g transform=\"translate(0 -3)\">{cl}</g>{dr}"), _ => format!("<g transform=\"translate(0 -3)\">{cl}</g><path d=\"M14 17l-3.500 4.500h3L12 26l4.500-5.500h-3Z\" fill=\"#ffc83d\"/>") }
}
macro_rules! line { ($d:expr) => { concat!("<g fill=\"none\" stroke=\"#fff\" stroke-width=\"1.7\" stroke-linecap=\"round\" stroke-linejoin=\"round\">", $d, "</g>") } }
pub const NOTE: &str = line!("<path d=\"M7 13.500V4l7-1.500v9.500\"/><circle cx=\"5\" cy=\"13.500\" r=\"2\"/><circle cx=\"12\" cy=\"12\" r=\"2\"/>");
pub const VOL: &str = line!("<path d=\"M3 7v4h2.500L9 14V4L5.500 7Z\"/><path d=\"M11.500 6.500a3.500 3.500 0 0 1 0 5M13.500 4.500a6.300 6.300 0 0 1 0 9\"/>");
pub const MUTE: &str = line!("<path d=\"M3 7v4h2.500L9 14V4L5.500 7Z\"/><path d=\"M12 7l4 4m0-4l-4 4\"/>");
pub const AMB: &str = "<g fill=\"none\" stroke=\"#fff\" stroke-width=\"1.7\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"M2 6.500q2.500-3.500 4.800 0q2.300-3.500 4.800 0\" stroke=\"ACC\"/><path d=\"M1.500 11q1.900-2 3.750 0t3.750 0 3.750 0 3.750 0M1.500 15q1.900-2 3.750 0t3.750 0 3.750 0 3.750 0\"/></g>";
const SLASH: &str = line!("<path d=\"M3 16L15 2.500\"/>");
const WIFI: &str = line!("<path d=\"M2.500 7a9.500 9.500 0 0 1 13 0M5 10a6 6 0 0 1 8 0\"/><circle cx=\"9\" cy=\"13.300\" r=\".6\" fill=\"#fff\"/>");
const VIEW: &str = line!("<rect x=\"2.500\" y=\"4\" width=\"8.500\" height=\"10\" rx=\"1.500\"/><path d=\"M13.500 5v8M16 6.500v5\"/>");
const TRAY: &str = line!("<path d=\"M4 11.500L9 6.500l5 5\"/>");
const BELL: &str = line!("<path d=\"M4 12.500h10c-1.200-1.300-1.200-2.500-1.200-4.500a3.800 3.800 0 0 0-7.600 0c0 2 0 3.200-1.200 4.500ZM7.500 15h3\"/>");
const DESK: &str = line!("<rect x=\"2.500\" y=\"3.500\" width=\"13\" height=\"9\" rx=\"1.500\"/><path d=\"M6.500 15.500h5\"/>");
pub const X: &str = line!("<path d=\"M5 5l8 8m0-8l-8 8\"/>");
const PLAY: &str = "<path d=\"M4 2.300v9.400a.6.6 0 0 0 .9.500l7.300-4.700a.6.6 0 0 0 0-1L4.900 1.800a.6.6 0 0 0-.9.500Z\" fill=\"#fff\"/>";
const PAUSE: &str = "<rect x=\"3\" y=\"2\" width=\"3\" height=\"10\" rx=\"1\" fill=\"#fff\"/><rect x=\"8.500\" y=\"2\" width=\"3\" height=\"10\" rx=\"1\" fill=\"#fff\"/>";
const NEXT: &str = "<g fill=\"#fff\"><path d=\"M2.500 2.500v9l6.500-4.500Z\"/><rect x=\"9.800\" y=\"2.500\" width=\"2\" height=\"9\" rx=\"1\"/></g>";
const START: &str = "<g fill=\"#fff\"><rect x=\"2\" y=\"2\" width=\"9.200\" height=\"9.200\" rx=\"2.600\"/><rect x=\"12.800\" y=\"2\" width=\"9.200\" height=\"9.200\" rx=\"2.600\" opacity=\".8\"/><rect x=\"2\" y=\"12.800\" width=\"9.200\" height=\"9.200\" rx=\"2.600\" opacity=\".8\"/><rect x=\"12.800\" y=\"12.800\" width=\"9.200\" height=\"9.200\" rx=\"2.600\" fill=\"ACC\"/></g>";
const TRASH: &str = "<path d=\"M3 4h20l-2.200 22a2.500 2.500 0 0 1-2.500 2.200H7.700A2.500 2.500 0 0 1 5.200 26Z\" fill=\"#fff\" opacity=\".32\"/><ellipse cx=\"13\" cy=\"4\" rx=\"10.500\" ry=\"2.300\" fill=\"none\" stroke=\"#fff\" stroke-width=\"1.500\" opacity=\".85\"/>";
const TRASH_FILL: &str = "<path d=\"M5 14q8-5 16 0l-1.200 11.500q-.2 1.500-2 1.500H8.200q-1.800 0-2-1.500Z\" fill=\"#fff\" opacity=\".6\"/>";
