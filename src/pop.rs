//! Các bảng nổi: menu chuột phải, danh sách cửa sổ, lịch, thời tiết, âm lượng, tùy chỉnh.
use crate::{draw::*, lunar, model::*, scene::{self, Light, Scene}, ui::*};
use resvg::tiny_skia::{Pixmap, PixmapMut, PixmapPaint, Transform};

pub const M: f32 = 18.; // lề chừa cho bóng đổ
const MAX_H: f32 = 430.;
#[derive(Clone, Debug, PartialEq)]
pub enum Pa { None, Key(&'static str), Task, Admin(String), Import, App(String), Prof(String), ProfMove(String, bool), Profs(usize), Peek, New(String), Close(Vec<isize>), Unpin(String), Pin(String, usize), Show(isize), CloseOne(isize), Kill(String), AmbVol, AmbFlip, Settings, Minutes(u32), ResetTimer, Bin, Empty, Month(i32), Vol, Mute, Count(usize), Size(&'static str), Motion(&'static str), Light(&'static str), Theme(&'static str), Flip(&'static str), Feat(&'static str, i32), Add, CityBox, CityGo, Quit }
enum K { Menu(Vec<(String, Pa)>), Wins(Vec<Win>), Profs, Apps, Cal(i32), Weather, Volume, Amb, Settings }
pub struct Pop { kind: K, pub owner: String, at: Option<f32>, pub w: f32, pub h: f32, full_h: f32, scroll: f32, hits: Vec<(f32, f32, f32, f32, Pa)>, mouse: Option<(f32, f32)>, pub dirty: bool, pub a: f32, input: String, typing: bool, sliding: bool, thumbs: Vec<Pixmap>, cache: Option<Pixmap> }

impl Pop {
    fn mk(kind: K, owner: &str) -> Pop { Pop { kind, owner: owner.into(), at: None, w: 0., h: 0., full_h: 0., scroll: 0., hits: vec![], mouse: None, dirty: true, a: 0., input: String::new(), typing: false, sliding: false, thumbs: vec![], cache: None } }
    pub fn wins(id: &str, w: Vec<Win>) -> Pop { Self::mk(K::Wins(w), id) }
    pub fn profs() -> Pop { Self::mk(K::Profs, "more") }
    pub fn apps() -> Pop { Self::mk(K::Apps, "moreapps") }
    pub fn cal() -> Pop { Self::mk(K::Cal(0), "clock") }
    pub fn weather() -> Pop { Self::mk(K::Weather, "weather") }
    pub fn volume() -> Pop { Self::mk(K::Volume, "volume") }
    pub fn amb() -> Pop { Self::mk(K::Amb, "amb") }
    pub fn settings(u: &Ui) -> Pop { let mut p = Self::mk(K::Settings, "settings"); p.input = u.cfg.city.name.clone(); p }
    pub fn menu(u: &Ui, id: Option<String>, n: usize, x: f32) -> Pop {
        let mut m: Vec<(String, Pa)> = vec![];
        match id.as_deref() {
            Some(i) if is_app(i) => if let Some((_, w, ..)) = u.info(i) {
                m.push((if w.is_empty() { "Mở" } else { "Mở cửa sổ mới" }.into(), Pa::New(i.into())));
                if !i.starts_with("prof:") { m.push(("Chạy với quyền quản trị".into(), Pa::Admin(i.into()))); }
                if i.starts_with("app:") { m.push(("Bỏ ghim".into(), Pa::Unpin(i.into()))) } else if let Some(k) = i.strip_prefix("run:") { m.push(("Ghim vào đảo này".into(), Pa::Pin(k.into(), n))) }
                if let Some(d) = i.strip_prefix("prof:") { m.push(("Đưa lên đầu".into(), Pa::ProfMove(d.into(), true))); if !u.prof_split().1.is_empty() { m.push(("Cất vào nút +".into(), Pa::ProfMove(d.into(), false))); } }
                // Giống taskbar: mấy món đóng app nằm dưới cùng, sát con trỏ
                m.push(("Tùy chỉnh dock…".into(), Pa::Settings));
                if u.can_kill(i) { m.push((if w.is_empty() { "Tắt hẳn (đang chạy ngầm)" } else { "Buộc tắt, mất phần chưa lưu" }.into(), Pa::Kill(i.into()))) }
                if !w.is_empty() { m.push((if w.len() > 1 { format!("Đóng cả {} cửa sổ", w.len()) } else { "Đóng".into() }, Pa::Close(w.iter().map(|w| w.h).collect()))) } },
            Some("trash") => { m.push(("Mở thùng rác".into(), Pa::Bin)); if u.bin > 0 { m.push(("Dọn sạch thùng rác".into(), Pa::Empty)) } }
            Some("timer") => { for k in [5, 15, 25, 45, 60] { m.push((format!("{k} phút"), Pa::Minutes(k))) } m.push(("Đặt lại".into(), Pa::ResetTimer)) }
            _ => {}
        }
        if id.is_none() || matches!(id.as_deref(), Some("start" | "taskview")) { m.push(("Xem tất cả cửa sổ".into(), Pa::Key("taskview"))); m.push(("Hiện màn hình chính".into(), Pa::Key("desktop"))); m.push(("Task Manager".into(), Pa::Task)); }
        if id.as_deref() == Some("clock") { m.push(("Mở thông báo Windows".into(), Pa::Key("notify"))); }
        if u.cfg.replace && !id.as_deref().map_or(false, is_app) { m.push(("Hiện taskbar gốc 15 giây".into(), Pa::Peek)); }
        if !id.as_deref().map_or(false, is_app) { m.push(("Tùy chỉnh dock…".into(), Pa::Settings)); } let mut p = Self::mk(K::Menu(m), "menu"); p.at = Some(id.map_or(x, |i| u.center(&i))); p
    }
    pub fn tick(&mut self, dt: f32, mv: bool) -> bool { if self.a >= 1. { return false; } self.a = if mv { (self.a + dt * 6.).min(1.) } else { 1. }; true }
    pub fn wants_text(&self) -> bool { self.typing }
}
struct B<'a, 'b> { c: &'b mut Cv<'a>, hits: Vec<(f32, f32, f32, f32, Pa)>, mouse: Option<(f32, f32)>, acc: String }
impl B<'_, '_> {
    fn over(&self, x: f32, y: f32, w: f32, h: f32) -> bool { self.mouse.map_or(false, |m| m.0 >= x && m.0 <= x + w && m.1 >= y && m.1 <= y + h) }
    fn hit(&mut self, x: f32, y: f32, w: f32, h: f32, p: Pa) -> bool { self.hits.push((x, y, w, h, p)); self.over(x, y, w, h) }
    fn btn(&mut self, t: &str, x: f32, y: f32, p: Pa) -> f32 { let w = text_w(t, 1, 13.) + 26.; let h = self.hit(x, y, w, 34., p); self.c.rr(x, y, w, 34., 11., white(if h { 0.19 } else { 0.11 })); self.c.text(t, x + 13., y + 17., 1, 13., white(1.)); w }
    fn seg(&mut self, o: &[(String, Pa, bool)], right: f32, y: f32) {
        let ws: Vec<f32> = o.iter().map(|q| (text_w(&q.0, 1, 13.) + 20.).max(32.)).collect(); let tot = ws.iter().sum::<f32>() + 6.; let mut x = right - tot; self.c.rr(x, y, tot, 32., 10., white(0.08)); x += 3.;
        for (q, w) in o.iter().zip(ws) { let h = self.hit(x, y, w, 32., q.1.clone()); if q.2 { self.c.rr(x, y + 3., w, 26., 8., col(&self.acc, 1.)); } else if h { self.c.rr(x, y + 3., w, 26., 8., white(0.1)); } self.c.text_c(&q.0, x + w / 2., y + 16., 1, 13., if q.2 { col("#17191f", 1.) } else { white(1.) }); x += w; }
    }
    fn sw(&mut self, t: &str, hint: &str, on: bool, x: f32, w: f32, y: f32, p: Pa) -> f32 {
        let h = if hint.is_empty() { 36. } else { 48. }; let hv = self.hit(x, y, w, h, p); let m = y + h / 2.; if hint.is_empty() { self.c.text(t, x, m, 0, 13., white(1.)); } else { self.c.text(t, x, m - 8.5, 0, 13., white(1.)); self.c.text(hint, x, m + 9., 0, 12., white(0.65)); }
        let sx = x + w - 38.; self.c.rr(sx, m - 11., 38., 22., 11., if on { col(&self.acc, 1.) } else { white(if hv { 0.24 } else { 0.17 }) }); self.c.rr(sx + if on { 19. } else { 3. }, m - 8., 16., 16., 8., if on { col("#17191f", 1.) } else { white(1.) }); y + h
    }
}
impl Ui {
    pub fn pop_accent(&self) -> String { let a = &self.pal().accent; a.clone() }
    /// Đo và chuẩn bị nội dung. Trả về bề rộng, cao (logic, theo dpi) gồm cả lề bóng.
    pub fn pop_size(&mut self) -> (f32, f32) {
        let Some(mut p) = self.pop.take() else { return (0., 0.) };
        if matches!(p.kind, K::Settings) && p.thumbs.is_empty() { p.thumbs = scene::THEMES.iter().map(|t| thumb(t.0, self.dpi)).collect(); }
        let mut c = Cv::measure(); let (w, h, hits) = self.build(&p, &mut c); p.w = w; p.full_h = h; p.h = h.min(MAX_H); p.hits = hits; p.scroll = p.scroll.clamp(0., h - p.h); let r = (p.w + M * 2., p.h + M * 2.); self.pop = Some(p); r
    }
    /// Vị trí tâm mong muốn, px so với giữa màn hình.
    pub fn pop_x(&self) -> f32 { let Some(p) = &self.pop else { return 0. }; if p.owner == "settings" { return 0.; } p.at.unwrap_or_else(|| self.center(&p.owner)) * self.s }
    pub fn draw_pop(&mut self, pm: &mut PixmapMut) {
        let Some(mut p) = self.pop.take() else { return }; let s = self.dpi; p.dirty = false;
        let (w, h) = (p.w, p.h); let need = ((w * s).ceil() as u32, (p.full_h * s).ceil() as u32); let mut inner = p.cache.take().filter(|c| (c.width(), c.height()) == need).unwrap_or_else(|| Pixmap::new(need.0, need.1).unwrap());
        inner.fill(col("#1c2029", 1.)); { let mut c = Cv::new(inner.as_mut(), s); let (_, _, hits) = self.build(&p, &mut c); p.hits = hits; }
        pm.fill(resvg::tiny_skia::Color::TRANSPARENT); let mut c = Cv::new(re(pm), s);
        for i in 0..8 { let e = 14. - i as f32 * 1.8; c.rr(M - e, M - e + 4., w + e * 2., h + e * 2. - 2., 18. + e, col("#000000", 0.045)); }
        // nội dung cuộn, cắt theo khung bo góc
        let mut mask = Pixmap::new((w * s).ceil() as u32, (h * s).ceil() as u32).unwrap(); blit(&mut mask.as_mut(), &inner, 0, -(p.scroll * s).round() as i32, 1.); c.image_at(&mask, M, M, w, h, 18.); c.rr_line(M, M, w, h, 18., 1., white(0.11));
        if p.full_h > h + 1. { let bh = h * h / p.full_h; c.rr(M + w - 7., M + 8. + (h - bh - 16.) * p.scroll / (p.full_h - h), 3., bh, 1.5, white(0.3)); }
        p.cache = Some(inner); self.pop = Some(p);
    }
    fn build(&self, p: &Pop, c: &mut Cv) -> (f32, f32, Vec<(f32, f32, f32, f32, Pa)>) {
        let mut b = B { c, hits: vec![], mouse: p.mouse.map(|m| (m.0, m.1 + p.scroll)), acc: self.pal().accent.clone() }; let (w, h);
        match &p.kind {
            K::Menu(m) => { w = m.iter().map(|q| text_w(&q.0, 0, 13.)).fold(150., f32::max) + 34.; let mut y = 6.; let mut line = false; for q in m { let red = matches!(q.1, Pa::Close(_) | Pa::Kill(_)); if red && !std::mem::replace(&mut line, true) { b.c.rr(14., y + 3., w - 28., 1., 0.5, white(0.14)); y += 7.; } if b.hit(6., y, w - 12., 34., q.1.clone()) { b.c.rr(6., y, w - 12., 34., 10., if red { col("#d64545", 0.85) } else { white(0.09) }); b.c.text(&q.0, 17., y + 17., 0, 13., white(1.)); } else { b.c.text(&q.0, 17., y + 17., 0, 13., if red { col("#ff9d94", 1.) } else { white(1.) }); } y += 34.; } h = y + 6.; }
            K::Wins(ws) => { w = ws.iter().map(|q| text_w(&q.title, 0, 13.)).fold(170., f32::max).min(290.) + 66.; let mut y = 6.; for q in ws { let hv = b.over(6., y, w - 12., 34.); if b.hit(w - 38., y + 5., 24., 24., Pa::CloseOne(q.h)) { b.c.rr(w - 38., y + 5., 24., 24., 7., white(0.2)); } b.hit(6., y, w - 12., 34., Pa::Show(q.h)); if hv { b.c.rr(6., y, w - 12., 34., 10., white(0.09)); } b.c.text(&elide(&q.title, 0, 13., w - 66.), 17., y + 17., 0, 13., white(1.)); b.c.icon(X, w - 32.5, y + 10.5, 13. / 18., 0.8); y += 34.; } h = y + 6.; }
            K::Profs => {
                let v = self.prof_split().1; let two = v.len() > 7; let cw = 214.; w = if two { cw * 2. + 18. } else { cw + 12. }; let rows = if two { (v.len() + 1) / 2 } else { v.len() };
                b.c.text("Profile Chrome khác", 16., 24., 2, 14., white(1.)); for (i, p) in v.iter().enumerate() {
                    let (x, y) = (6. + (i / rows.max(1)) as f32 * (cw + 6.), 42. + (i % rows.max(1)) as f32 * 42.); let hv = b.over(x, y, cw, 40.); if hv { b.c.rr(x, y, cw, 40., 11., white(0.09)); if b.hit(x + cw - 34., y + 6., 28., 28., Pa::ProfMove(p.dir.clone(), true)) { b.c.rr(x + cw - 34., y + 6., 28., 28., 8., white(0.2)); } b.c.icon(PIN_OUT, x + cw - 29., y + 11., 1., 0.9); } b.hit(x, y, cw, 40., Pa::Prof(p.dir.clone()));
                    match &p.pic { Some(im) => b.c.image(im, x + 8., y + 5., 30., 15., 1.), None => letter(b.c, &p.name, x + 8., y + 5., 30., 15., 1.) } let open = self.chrome_wins(&p.dir).next().is_some(); b.c.text(&elide(&p.name, 0, 13., if hv { cw - 90. } else { cw - 68. }), x + 48., y + 20., 0, 13., white(1.)); if open && !hv { b.c.rr(x + cw - 16., y + 17., 6., 6., 3., col(&b.acc.clone(), 1.)); }
                } h = 42. + rows as f32 * 42. + 6.;
            }
            K::Apps => {
                let v = self.folded(); let n = v.len().clamp(1, 5); let cw = 84.; w = n as f32 * cw + 16.; for (i, id) in v.iter().enumerate() { let Some((name, wins, on, key, _)) = self.info(id) else { continue }; let (x, y) = (8. + (i % n) as f32 * cw, 8. + (i / n) as f32 * 84.); if b.hit(x, y, cw, 82., Pa::App(id.clone())) { b.c.rr(x, y, cw, 82., 12., white(0.09)); }
                    match self.icons.get(&key) { Some(im) => b.c.image(im, x + 22., y + 8., 40., 0., 1.), None => letter(b.c, &name, x + 23., y + 9., 38., 10., 1.) } b.c.text_c(&elide(&name, 0, 11.5, cw - 8.), x + cw / 2., y + 60., 0, 11.5, white(1.)); if !wins.is_empty() { let l = if on { 14. } else { 5. }; b.c.rr(x + cw / 2. - l / 2., y + 73., l, 3.5, 1.7, if on { col(&b.acc.clone(), 1.) } else { white(0.7) }); } }
                h = 16. + ((v.len() + n - 1) / n).max(1) as f32 * 84.;
            }
            K::Cal(off) => {
                w = 7. * 40. + 26.; let n = self.now; let mi = n.y * 12 + n.m - 1 + off; let (y0, m0) = (mi.div_euclid(12), mi.rem_euclid(12) + 1); let first = lunar::jd(1, m0, y0); let st = (lunar::weekday(first) + 6) % 7; let next = lunar::jd(1, if m0 == 12 { 1 } else { m0 + 1 }, if m0 == 12 { y0 + 1 } else { y0 }); let rows = (st + next - first + 6) / 7; let today = lunar::jd(n.d, n.m, n.y); let l = lunar::lunar(n.d, n.m, n.y);
                b.c.text(&format!("Tháng {m0}, {y0}"), 15., 30., 2, 15., white(1.)); for (t, x, d) in [("‹", w - 82., -1), ("›", w - 45., 1)] { let hv = b.hit(x, 14., 32., 32., Pa::Month(d)); b.c.rr(x, 14., 32., 32., 10., white(if hv { 0.19 } else { 0.11 })); b.c.text_c(t, x + 16., 29., 1, 16., white(1.)); }
                b.c.text(&format!("Hôm nay âm lịch {}/{}{}, năm {}", l.d, l.m, if l.leap { " nhuận" } else { "" }, lunar::canchi(l.y)), 15., 57., 0, 12., white(0.68));
                for (i, t) in ["T2", "T3", "T4", "T5", "T6", "T7", "CN"].iter().enumerate() { b.c.text_c(t, 33. + i as f32 * 40., 82., 0, 11.5, white(0.6)); }
                for i in 0..rows * 7 { let j = first - st + i; let (d, m, y) = lunar::from_jd(j); let q = lunar::lunar(d, m, y); let (x, yy) = (33. + (i % 7) as f32 * 40., 97. + (i / 7) as f32 * 40.); let now = j == today; if now { b.c.rr(x - 18., yy, 36., 37., 10., col(&b.acc.clone(), 1.)); } let a = if m == m0 { 1. } else { 0.35 }; let k = |a: f32| if now { col("#17191f", a) } else { white(a) }; b.c.text_c(&d.to_string(), x, yy + 13., 1, 13., k(a)); b.c.text_c(&if q.d == 1 { format!("1/{}", q.m) } else { q.d.to_string() }, x, yy + 27.5, 0, 10., k(0.68 * a)); }
                h = 97. + rows as f32 * 40. + 10.;
            }
            K::Weather => { w = 290.; match &self.wx { None => { b.c.text("Chưa lấy được thời tiết.", 16., 26., 1, 13., white(1.)); b.c.text("Kiểm tra mạng, dock sẽ tự thử lại.", 16., 46., 0, 12., white(0.68)); h = 64.; } Some(x) => {
                b.c.icon(&wx_icon(wx_name(x.code).1, x.day), 14., 12., 46. / 26., 1.); b.c.text(&elide(&format!("{}, {}°", x.city, x.temp.round()), 2, 15., 200.), 74., 27., 2, 15., white(1.)); b.c.text(&format!("{}, cảm giác {}°, ẩm {}%", wx_name(x.code).0, x.feels.round(), x.hum), 74., 46., 0, 12., white(0.68));
                let mut y = 88.; for d in &x.days { b.c.text(&d.0, 16., y, 0, 13., white(1.)); b.c.icon(&wx_icon(wx_name(d.1).1, true), 84., y - 12., 24. / 26., 1.); b.c.text(&format!("{}° đến {}°", d.2.round(), d.3.round()), 122., y, 0, 13., white(1.)); let t = format!("mưa {}%", d.4); b.c.text(&t, w - 16. - text_w(&t, 0, 12.), y, 0, 12., white(0.68)); y += 32.; } if !x.at.is_empty() { b.c.text(&format!("Dự báo lúc {}. Đổi nơi trong Tùy chỉnh dock.", x.at), 16., y - 2., 0, 11., white(0.5)); y += 20.; } h = y - 6.; } } }
            K::Volume => { w = 264.; h = 56.; let (v, mt) = self.vol.unwrap_or((50, false)); if b.hit(12., 12., 32., 32., Pa::Mute) { b.c.rr(12., 12., 32., 32., 9., white(0.12)); } b.c.icon(if mt || v == 0 { MUTE } else { VOL }, 19., 19., 1., 1.); b.hit(46., 6., 164., 44., Pa::Vol); b.c.rr(54., 25., 148., 6., 3., white(0.18)); let k = 148. * v as f32 / 100.; b.c.rr(54., 25., k.max(6.), 6., 3., col(&b.acc.clone(), if mt { 0.4 } else { 1. })); b.c.rr(54. + k - 8., 20., 16., 16., 8., white(1.)); let t = format!("{v}%"); b.c.text(&t, w - 14. - text_w(&t, 1, 13.), 28., 1, 13., white(1.)); }
            K::Amb => { w = 290.; h = 84.; let (v, on) = (self.cfg.snd_vol, self.cfg.snd); b.c.text("Tiếng sông nước", 16., 22., 1, 13., white(1.)); let acc = b.acc.clone(); b.hit(w - 60., 6., 54., 32., Pa::AmbFlip); let sx = w - 52.; b.c.rr(sx, 11., 38., 22., 11., if on { col(&acc, 1.) } else { white(0.17) }); b.c.rr(sx + if on { 19. } else { 3. }, 14., 16., 16., 8., if on { col("#17191f", 1.) } else { white(1.) });
                b.hit(6., 40., 232., 40., Pa::AmbVol); b.c.rr(16., 57., 210., 6., 3., white(0.18)); let k = 210. * v as f32 / 100.; b.c.rr(16., 57., k.max(6.), 6., 3., col(&acc, if on { 1. } else { 0.4 })); b.c.rr(16. + k - 8., 52., 16., 16., 8., white(1.)); let t = format!("{v}%"); b.c.text(&t, w - 14. - text_w(&t, 1, 13.), 60., 1, 13., white(1.)); }
            K::Settings => { w = 470.; h = self.settings_body(p, &mut b, w); }
        }
        (w.round(), h.round(), b.hits)
    }
    fn settings_body(&self, p: &Pop, b: &mut B, w: f32) -> f32 {
        let g = &self.cfg; let (x, r) = (18., w - 18.); let iw = w - 36.; let mut y = 30.; b.c.text("Tùy chỉnh dock", x, y, 2, 15., white(1.)); y = 50.;
        let row = |b: &mut B, y: &mut f32, t: &str, o: Vec<(String, Pa, bool)>| { b.c.text(t, x, *y + 16., 0, 13., white(1.)); b.seg(&o, r, *y); *y += 40.; }; let hd = |b: &mut B, y: &mut f32, t: &str| { *y += 12.; b.c.text(t, x, *y + 8., 1, 12.5, white(0.72)); *y += 24.; };
        row(b, &mut y, "Số đảo", (2..=4).map(|n| (n.to_string(), Pa::Count(n), g.islands.len() == n)).collect());
        row(b, &mut y, "Cỡ dock", [("s", "Nhỏ"), ("m", "Vừa"), ("l", "Lớn")].iter().map(|q| (q.1.into(), Pa::Size(q.0), g.size == q.0)).collect());
        row(b, &mut y, "Chuyển động", [("max", "60 hình"), ("full", "Đầy đủ"), ("light", "Nhẹ"), ("off", "Tắt")].iter().map(|q| (q.1.into(), Pa::Motion(q.0), g.motion == q.0)).collect());
        row(b, &mut y, "Ánh sáng", [("auto", "Giờ thật"), ("day", "Ngày"), ("dusk", "Chiều"), ("night", "Đêm")].iter().map(|q| (q.1.into(), Pa::Light(q.0), g.light == q.0)).collect());
        hd(b, &mut y, "Chủ đề miền Tây"); let tw = (iw - 16.) / 3.; let cur = self.theme();
        for (i, t) in scene::THEMES.iter().enumerate() { let (tx, ty) = (x + (i % 3) as f32 * (tw + 8.), y + (i / 3) as f32 * 94.); let hv = b.hit(tx, ty, tw, 86., Pa::Theme(t.0)); if let Some(im) = p.thumbs.get(i) { b.c.image_at(im, tx, ty, tw, 86., 13.); } b.c.text(t.1, tx + 10., ty + 72., 1, 13., white(1.)); if cur == t.0 { b.c.rr_line(tx - 3., ty - 3., tw + 6., 92., 15., 2.5, col(&b.acc.clone(), 1.)); } else if hv { b.c.rr_line(tx, ty, tw, 86., 13., 2., white(0.6)); } }
        y += 284.; y = b.sw("Mỗi ngày một chủ đề", "", g.daily, x, iw, y, Pa::Flip("daily")); y = b.sw("Hiện sông nước", "Có cửa sổ phóng to thì bờ sông chìm, nước vẫn chảy", g.scene, x, iw, y, Pa::Flip("scene")); y = b.sw("Mưa theo thời tiết thật", "Ngoài trời đang mưa thì trên sông cũng mưa", g.rain, x, iw, y, Pa::Flip("rain"));
        hd(b, &mut y, "Tính năng nằm ở đảo nào"); b.c.text("Hoặc kéo thẳng trên dock. Kéo lên cao rồi thả để bỏ.", x, y + 4., 0, 12., white(0.65)); y += 20.;
        for f in FEATS { let at = g.islands.iter().position(|a| a.iter().any(|i| i == f.0)).map_or(-1, |i| i as i32); let mut o = vec![("Ẩn".to_string(), Pa::Feat(f.0, -1), at < 0)]; for i in 0..g.islands.len() as i32 { o.push(((i + 1).to_string(), Pa::Feat(f.0, i), at == i)); } row(b, &mut y, f.1, o); y -= 3.; }
        if self.profiles.len() > 4 { row(b, &mut y, "Số profile Chrome hiện sẵn", [(4, "4"), (5, "5"), (6, "6"), (8, "8"), (99, "Hết")].iter().map(|q| (q.1.into(), Pa::Profs(q.0), g.profs == q.0)).collect()); }
        y += 8.; let bw = b.btn("Ghim thêm app…", x, y, Pa::Add); b.btn("Lấy lại app từ taskbar gốc", x + bw + 8., y, Pa::Import); y += 38.; b.c.text("Hoặc kéo icon, file, thư mục từ ngoài thả vào ghe.", x, y + 9., 0, 12., white(0.65)); y += 20.;
        hd(b, &mut y, "Windows"); y = b.sw("Hình nền cùng tông với dock", "Tự đổi theo giờ và chủ đề. Tắt là trả hình nền cũ", g.wall, x, iw, y, Pa::Flip("wall")); y = b.sw("Ẩn taskbar của Windows", "Dock thay chỗ taskbar. Thoát dock là taskbar hiện lại", g.replace, x, iw, y, Pa::Flip("replace")); y = b.sw("Chừa chỗ cho dock", "Cửa sổ phóng to dừng trên dock. Tắt là dock nằm đè lên", g.reserve, x, iw, y, Pa::Flip("reserve")); y = b.sw("Tự ẩn khi có cửa sổ phóng to", "Không chiếm chỗ nào. Đưa chuột xuống đáy màn hình là hiện", g.hide, x, iw, y, Pa::Flip("hide")); y = b.sw("Mở cùng Windows", "", g.autostart, x, iw, y, Pa::Flip("autostart"));
        hd(b, &mut y, "Thời tiết ở"); let bw = text_w("Đổi", 1, 13.) + 26.; b.hit(x, y, iw - bw - 8., 34., Pa::CityBox); b.c.rr(x, y, iw - bw - 8., 34., 10., white(0.09)); if p.typing { b.c.rr_line(x, y, iw - bw - 8., 34., 10., 1.5, col(&b.acc.clone(), 1.)); } let e = b.c.text(&p.input, x + 11., y + 17., 0, 13., white(1.)); if p.typing { b.c.rr(x + 12. + e, y + 9., 1.5, 16., 0.7, col(&b.acc.clone(), 1.)); } b.btn("Đổi", r - bw, y, Pa::CityGo); y += 52.;
        b.btn("Thoát dock", x, y, Pa::Quit); y + 52.
    }

    /* ---------- Thao tác ---------- */
    pub fn pop_move(&mut self, x: f32, y: f32) { let Some(p) = &mut self.pop else { return }; let m = Some((x - M, y - M)); if p.mouse != m { p.mouse = m; p.dirty = true; } if p.sliding { if matches!(p.kind, K::Amb) { let v = ((x - M - 16.) / 210. * 100.).round() as i32; return self.snd_set(v.max(1)); } let v = ((x - M - 54.) / 148. * 100.).round() as i32; self.set_vol(v); } }
    pub fn pop_leave(&mut self) { if let Some(p) = &mut self.pop { p.mouse = None; p.dirty = true; } }
    pub fn pop_wheel(&mut self, up: bool) { let Some(p) = &mut self.pop else { return }; if matches!(p.kind, K::Volume) { return self.set_vol(self.vol.map_or(50, |v| v.0) + if up { 4 } else { -4 }); } if matches!(p.kind, K::Amb) { let v = self.cfg.snd_vol + if up { 5 } else { -5 }; return self.snd_set(v); } p.scroll = (p.scroll + if up { -56. } else { 56. }).clamp(0., p.full_h - p.h); p.dirty = true; }
    pub fn pop_char(&mut self, c: char) {
        let Some(p) = &mut self.pop else { return }; if c == '\u{1b}' { return self.close_pop(); } if !p.typing { return; } p.dirty = true;
        match c { '\u{8}' => { p.input.pop(); } '\r' => return self.pop_do(Pa::CityGo), c if !c.is_control() && p.input.chars().count() < 40 => p.input.push(c), _ => {} }
    }
    pub fn pop_up(&mut self) { if let Some(p) = &mut self.pop { p.sliding = false; } }
    pub fn pop_down(&mut self, x: f32, y: f32) {
        self.pop_move(x, y); let Some(p) = &mut self.pop else { return }; let (x, y) = (x - M, y - M); if x < 0. || y < 0. || x > p.w || y > p.h { return; } let y = y + p.scroll; p.typing = false; p.dirty = true;
        let Some(a) = p.hits.iter().find(|h| x >= h.0 && x <= h.0 + h.2 && y >= h.1 && y <= h.1 + h.3).map(|h| h.4.clone()) else { return }; self.pop_do(a);
    }
    pub fn pop_do(&mut self, a: Pa) {
        let mut done = true;
        match a {
            Pa::None => done = false, Pa::New(i) => { self.close_pop(); self.launch(&i) } Pa::Close(h) => for h in h { self.out.push(Act::Close(h)) }, Pa::Unpin(i) => self.remove(&i), Pa::Pin(k, n) => { self.pin_run(&k, n); self.save() }
            Pa::Kill(i) => if let Some((n, w, ..)) = self.info(&i) { let p = self.exe_of(&i).unwrap_or_default(); self.out.push(Act::Kill(w.iter().map(|w| w.h).collect(), p, n)) },
            Pa::Show(h) => { self.close_pop(); self.out.push(Act::Activate(h)) } Pa::CloseOne(h) => { self.out.push(Act::Close(h)); if let Some(Pop { kind: K::Wins(w), dirty, .. }) = &mut self.pop { w.retain(|w| w.h != h); *dirty = true; done = w.is_empty(); } }
            Pa::Prof(d) => { let w: Vec<Win> = self.chrome_wins(&d).map(|w| w.0.clone()).collect(); self.close_pop(); match w.len() { 0 => self.out.push(Act::Profile(d)), 1 => self.out.push(Act::Activate(w[0].h)), _ => { self.open_pop(Pop::wins("more", w)); return; } } }
            Pa::App(id) => { let w = self.info(&id).map(|i| i.1).unwrap_or_default(); self.close_pop(); match w.len() { 0 => self.launch(&id), 1 => self.out.push(Act::Activate(w[0].h)), _ => { self.open_pop(Pop::wins("moreapps", w)); return; } } }
            Pa::ProfMove(d, f) => self.prof_move(&d, f),
            Pa::Settings => { self.close_pop(); return self.settings(); }
            Pa::Minutes(m) => { self.cfg.minutes = m; self.timer = Timer { left: m as f32 * 60., on: false }; self.save() } Pa::ResetTimer => self.timer = Timer { left: self.cfg.minutes as f32 * 60., on: false },
            Pa::Bin => self.out.push(Act::OpenBin), Pa::Empty => self.out.push(Act::EmptyBin), Pa::Quit => self.out.push(Act::Quit), Pa::Peek => self.out.push(Act::Peek), Pa::Add => self.out.push(Act::PickApp), Pa::Key(k) => self.out.push(Act::Keys(k)), Pa::Task => self.out.push(Act::TaskMgr),
            Pa::Admin(i) => { let p = i.strip_prefix("app:").and_then(|k| self.cfg.pins.get(k).cloned()).or_else(|| self.wins.iter().find(|a| Some(a.key.as_str()) == i.strip_prefix("run:")).map(|a| Pin { key: a.path.to_lowercase(), launch: a.path.clone(), name: a.name.clone(), ..Default::default() })); if let Some(p) = p { self.out.push(Act::Admin(p)); } } Pa::Import => self.out.push(Act::Import),
            _ => { done = false; self.pop_set(a) }
        }
        if done { self.close_pop(); } self.dirty = true;
    }
    fn pop_set(&mut self, a: Pa) {
        if let Some(p) = &mut self.pop { p.dirty = true; } let g = &mut self.cfg;
        match a {
            Pa::Month(d) => { if let Some(Pop { kind: K::Cal(o), .. }) = &mut self.pop { *o += d; } return; } Pa::Mute => { if let Some(v) = &mut self.vol { v.1 = !v.1; } self.out.push(Act::Mute); return; }
            Pa::Vol => { let p = self.pop.as_mut().unwrap(); p.sliding = true; let x = p.mouse.unwrap_or((54., 0.)).0; return self.set_vol(((x - 54.) / 148. * 100.).round() as i32); }
            Pa::AmbFlip => return self.snd_flip(), Pa::AmbVol => { let p = self.pop.as_mut().unwrap(); p.sliding = true; let x = p.mouse.unwrap_or((16., 0.)).0; return self.snd_set((((x - 16.) / 210. * 100.).round() as i32).max(1)); }
            Pa::CityBox => { self.pop.as_mut().unwrap().typing = true; return; } Pa::CityGo => { let s = self.pop.as_ref().unwrap().input.trim().to_string(); if !s.is_empty() { self.out.push(Act::City(s)); } return; }
            Pa::Count(n) => { while g.islands.len() > n { let l = g.islands.pop().unwrap(); g.islands.last_mut().unwrap().extend(l); } while g.islands.len() < n { let (i, _) = g.islands.iter().enumerate().max_by_key(|(_, a)| a.len()).unwrap(); let k = g.islands[i].len(); let t = g.islands[i].split_off((k + 1) / 2); g.islands.insert(i + 1, t); } }
            Pa::Size(s) => g.size = s.into(), Pa::Profs(n) => g.profs = n, Pa::Motion(m) => g.motion = m.into(), Pa::Light(m) => g.light = m.into(), Pa::Theme(t) => { g.theme = t.into(); g.daily = false; }
            Pa::Feat(f, n) => { for a in &mut g.islands { a.retain(|i| i != f); } if n >= 0 { g.islands[n as usize].push(f.into()); } }
            Pa::Flip(k) => { let v = match k { "daily" => &mut g.daily, "scene" => &mut g.scene, "rain" => &mut g.rain, "replace" => &mut g.replace, "reserve" => &mut g.reserve, "hide" => &mut g.hide, "wall" => &mut g.wall, _ => &mut g.autostart }; *v = !*v; if k == "wall" { let v = *v; self.out.push(Act::Wall(v)); } else if k == "autostart" { let v = *v; self.out.push(Act::Autostart(v)); } }
            _ => return,
        }
        self.save(); self.out.push(Act::System);
    }
    pub fn city_found(&mut self, c: Option<City>) { match c { Some(c) => { if let Some(p) = &mut self.pop { p.input = c.name.clone(); p.typing = false; p.dirty = true; } self.cfg.city = c; self.out.push(Act::Save); self.out.push(Act::Weather); } None => self.toast("Không tìm thấy nơi này, hoặc đang mất mạng") } }
}
impl Cv<'_> {
    /// Ảnh đúng tỉ lệ px, đặt vào khung bo góc.
    pub fn image_at(&mut self, im: &Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32) {
        use resvg::tiny_skia::*; let (px, py) = self.px(x, y); let s = self.s; let Some(pm) = &mut self.pm else { return };
        let sh = Pattern::new(im.as_ref(), SpreadMode::Pad, FilterQuality::Nearest, 1., Transform::from_translate(px as f32, py as f32)); let p = Paint { shader: sh, anti_alias: true, ..Default::default() };
        if let Some(q) = rr_path(px as f32, py as f32, w * s, h * s, r * s) { pm.fill_path(&q, &p, FillRule::Winding, Transform::identity(), None); }
    }
}
fn thumb(id: &str, s: f32) -> Pixmap {
    let (w, h) = (139., 86.); let mut pm = Pixmap::new((w * s).ceil() as u32 + 1, (h * s) as u32 + 1).unwrap(); let k = s * 0.72; let mut sc = Scene::new(id, k, Light::DAY); let pw = w / 0.72 + 2. * scene::EDGE; sc.fit(pw);
    pm.fill(col("#cfe8ee", 1.)); sc.back(&mut pm.as_mut(), -scene::EDGE, 50. / 0.72, 1., 9., false, 0.); let mut c = Cv::new(pm.as_mut(), s); c.rr(-2., 58., w + 4., 40., 0., col("#1b1009", 0.45)); let _ = (PixmapPaint::default(), Transform::identity()); pm
}
const PIN_OUT: &str = "<path d=\"M9 14V4.500M5 8.500L9 4.500l4 4\" fill=\"none\" stroke=\"#fff\" stroke-width=\"1.700\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>";
