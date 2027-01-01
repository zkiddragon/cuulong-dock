//! Vẽ ảnh cho README: cargo run --release --example readme
use dock_core::{draw::*, model::*, ui::*};
use resvg::tiny_skia::*;

const ICONS: [(&str, &str); 6] = [
    ("Tập tin", r##"<rect width="24" height="24" rx="6" fill="#ffd25e"/><path d="M4 8.2C4 7.5 4.5 7 5.200 7h4l1.800 2h7.800c.7 0 1.200.5 1.200 1.200v6.600c0 .7-.5 1.200-1.200 1.200H5.200C4.500 18 4 17.500 4 16.800z" fill="#c9801a"/><rect x="4" y="10.500" width="16" height="7.500" rx="1.200" fill="#fff3d0"/>"##),
    ("Trình duyệt", r##"<rect width="24" height="24" rx="6" fill="#2f86d6"/><circle cx="12" cy="12" r="6.600" fill="none" stroke="#fff" stroke-width="1.500"/><ellipse cx="12" cy="12" rx="2.800" ry="6.600" fill="none" stroke="#fff" stroke-width="1.300"/><path d="M5.400 12h13.200" stroke="#fff" stroke-width="1.300"/>"##),
    ("Viết code", r##"<rect width="24" height="24" rx="6" fill="#23303f"/><path d="M9 8l-4 4 4 4M15 8l4 4-4 4M13 7l-2 10" fill="none" stroke="#7fe3c0" stroke-width="1.700" stroke-linecap="round" stroke-linejoin="round"/>"##),
    ("Vẽ", r##"<rect width="24" height="24" rx="6" fill="#e8604c"/><path d="M6 18l1-4 8.500-8.500 3 3L10 17z" fill="#fff"/><path d="M6 18l1-4 3 3z" fill="#ffd9a0"/>"##),
    ("Tin nhắn", r##"<rect width="24" height="24" rx="6" fill="#35a978"/><path d="M5 11c0-3 3-5 7-5s7 2 7 5-3 5-7 5c-.8 0-1.500 0-2.200-.2L6.500 18l.4-3C5.700 14 5 12.600 5 11z" fill="#fff"/>"##),
    ("Nghe nhạc", r##"<rect width="24" height="24" rx="6" fill="#7d55c7"/><path d="M10 16V7l7-1.500v9" fill="none" stroke="#fff" stroke-width="1.600"/><circle cx="8.300" cy="16" r="2" fill="#fff"/><circle cx="15.300" cy="14.500" r="2" fill="#fff"/>"##),
];
fn setup(theme: &str, sw: f32, s: f32) -> Ui {
    let pins = ICONS.map(|(n, _)| Pin { key: format!("c:\\{n}.exe"), name: n.into(), launch: "x".into(), icon: n.into(), ..Default::default() }).to_vec();
    let mut c = Cfg::first(pins, true); c.theme = theme.into(); c.rain = false; c.snd = true;
    let mut u = Ui::new(c, sw, s);
    u.profiles = [("Default", "An"), ("Profile 1", "Bình"), ("Profile 2", "Mai"), ("Profile 3", "Tâm")].map(|p| Profile { dir: p.0.into(), name: p.1.into(), pic: None }).to_vec();
    let w = |n: &str, act: bool| App { key: format!("c:\\{}.exe", n), path: format!("C:\\{n}.exe"), name: n.into(), active: act as isize, wins: vec![Win { h: 1, title: n.into(), prof: String::new() }], ..Default::default() };
    u.set_wins(vec![w("Viết code", true), w("Tin nhắn", false)]);
    u.set_media(Some(Media { title: "Chiều trên sông".into(), artist: "Bài mẫu".into(), playing: true, art: None }));
    u.vol = Some((60, false)); u.bin = 2;
    u.set_wx(parse_weather("Cần Thơ", r#"{"current":{"temperature_2m":29.2,"apparent_temperature":31,"relative_humidity_2m":70,"weather_code":1,"is_day":1},"daily":{"time":["2026-12-31","2027-01-01","2027-01-02"],"temperature_2m_max":[31,31,30],"temperature_2m_min":[23,22,22],"weather_code":[1,2,61],"precipitation_probability_max":[5,10,60]}}"#).unwrap());
    u.layout();
    for _ in 0..4 { let mut asks = vec![]; for a in u.out.drain(..) { if let Act::Icon(k, src) = a { asks.push((k, src)); } } for (k, src) in asks { if let Some((_, f)) = ICONS.iter().find(|i| k.to_lowercase().contains(&i.0.to_lowercase()) || src.contains(i.0)) { if let Some(p) = icon(f, 96) { u.set_icon(k, p); } } } }
    u
}
fn icon(f: &str, n: u32) -> Option<Pixmap> { let t = resvg::usvg::Tree::from_str(&format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="{n}" height="{n}">{f}</svg>"#), &Default::default(), &Default::default()).ok()?; let mut p = Pixmap::new(n, n)?; resvg::render(&t, Transform::identity(), &mut p.as_mut()); Some(p) }
fn at(u: &mut Ui, min: i32) { let k = std::mem::replace(&mut u.cfg.motion, "off".into()); u.second(Now { h: min / 60, mi: min % 60, d: 24, m: 12, y: 2026 }, 1.); u.cfg.motion = k; }
fn run(u: &mut Ui, sec: f32) { for _ in 0..(sec * 60.) as i32 { u.tick(1. / 60.); } }
/// Màu trời phía sau theo phút trong ngày.
fn sky(m: f32) -> [[f32; 3]; 2] {
    let k = [(0., 0x101935, 0x26355e), (315., 0x1c2750, 0x5a5f92), (355., 0x7c86b8, 0xf6c3a4), (420., 0x8fc6e6, 0xfbe3c6), (540., 0x8fd0ee, 0xd9f0f4), (940., 0x8accec, 0xe0f0ea), (1010., 0x86a9d6, 0xffd29a), (1050., 0x6a5d9c, 0xff9f6e), (1085., 0x33366e, 0xb8688a), (1130., 0x141d40, 0x39406f), (1440., 0x101935, 0x26355e)];
    let c = |h: i32| [(h >> 16 & 255) as f32, (h >> 8 & 255) as f32, (h & 255) as f32]; let mix = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t);
    for w in k.windows(2) { if m <= w[1].0 { let t = (m - w[0].0) / (w[1].0 - w[0].0); return [mix(c(w[0].1), c(w[1].1), t), mix(c(w[0].2), c(w[1].2), t)]; } } [c(k[0].1), c(k[0].2)]
}
/// Vẽ dock (và bảng đang mở) trên nền trời, cao `up` tính từ đáy, cắt quanh `cx` rộng `cw` (đơn vị logic).
fn shot(u: &mut Ui, m: i32, up: f32, cx: f32, cw: f32) -> Pixmap {
    let s = u.s; let pw = (u.screen_w * u.dpi) as u32; let full = pw as f32 / s; let ph = (up * s) as u32; let mut o = Pixmap::new(pw, ph).unwrap();
    let [a, b] = sky(m as f32); for (i, p) in o.pixels_mut().iter_mut().enumerate() { let t = (i as u32 / pw) as f32 / ph as f32; let v = [0, 1, 2].map(|k| (a[k] + (b[k] - a[k]) * t + ((i * 7919 % 97) as f32 / 97. - 0.5)) as u8); *p = PremultipliedColorU8::from_rgba(v[0], v[1], v[2], 255).unwrap(); }
    let hh = ((UP_DRAG + DOWN) * s) as u32; let mut b = Pixmap::new(pw, hh).unwrap(); u.draw_dock(&mut b.as_mut(), full, UP_DRAG); let mut a = Pixmap::new(pw, hh).unwrap(); u.draw_scene(&mut a.as_mut(), &b, full, UP_DRAG);
    blit(&mut o.as_mut(), &a, 0, ph as i32 - hh as i32, 1.);
    if u.pop.is_some() { let (w, h) = u.pop_size(); let mut p = Pixmap::new((w * u.dpi) as u32, (h * u.dpi) as u32).unwrap(); u.draw_pop(&mut p.as_mut()); let y = ph as i32 - ((DOWN + 14.) * s) as i32 - p.height() as i32 + (dock_core::pop::M * u.dpi) as i32; blit(&mut o.as_mut(), &p, pw as i32 / 2 + u.pop_x() as i32 - p.width() as i32 / 2, y, 1.); }
    let cw = ((cw * s) as u32).min(pw); let x = ((pw as f32 / 2. + cx * s) as i32 - cw as i32 / 2).clamp(0, (pw - cw) as i32); let mut c = Pixmap::new(cw, ph).unwrap(); blit(&mut c.as_mut(), &o, -x, 0, 1.); c
}
fn main() {
    let dir = std::env::args().nth(1).unwrap_or("/tmp/readme".into()); std::fs::create_dir_all(format!("{dir}/f")).unwrap(); let save = |p: Pixmap, n: String| p.save_png(format!("{dir}/{n}.png")).unwrap();
    for (i, (th, m)) in [("chonoi", 1040), ("dongsen", 390), ("rungtram", 560), ("mietvuon", 720), ("nuocnoi", 1010), ("donglua", 1060), ("rungduoc", 1290)].iter().enumerate() { let mut u = setup(th, 1536., 1.25); at(&mut u, *m); u.layout(); run(&mut u, 9.6 + i as f32 * 2.); let w = u.total() + 130.; save(shot(&mut u, *m, w * 0.15, 0., w), format!("t{i}")); }
    { let mut u = setup("chonoi", 1536., 1.5); at(&mut u, 1048); u.layout(); run(&mut u, 10.); let w = u.total() + 150.; save(shot(&mut u, 1048, w / 2., 0., w), "banner".into()); }
    for i in 0..3 {
        let m = [1040, 560, 390, 1290][i]; let mut u = setup(["chonoi", "mietvuon", "dongsen", "chonoi"][i], 1536., 1.5); at(&mut u, m);
        if i == 1 { let n = ["An", "Bán hàng", "Công việc", "Phim", "Nhạc", "Học tập", "Gia đình", "Du lịch", "Dự án 1", "Dự án 2", "Mua sắm", "Khách", "Sách", "Ảnh", "Game", "Nấu ăn"]; u.profiles = n.iter().enumerate().map(|(i, n)| Profile { dir: if i == 0 { "Default".into() } else { format!("Profile {i}") }, name: n.to_string(), pic: None }).collect(); }
        u.layout(); run(&mut u, 4.); let id = ["clock", "more", "", "media"][i]; let x = if i == 2 { u.settings(); 0. } else { let x = u.center(id); u.mouse_down(x, 30.); u.mouse_up(x, 30.); x }; run(&mut u, 0.5); let _ = x; let (pw, ph) = u.pop_size(); let k = u.dpi / u.s; let c = u.pop_x() / u.s; let h = if i == 2 { ph * k + 85. } else { 505. }; let w = pw * k + if i == 2 { 40. } else { 90. }; save(shot(&mut u, m, h, c, w), format!("p{i}"));
    }
    // Một ngày trên sông, 5h đến 23h
    let n = 180; let mut u = setup("chonoi", 1536., 0.9); at(&mut u, 300); run(&mut u, 6.);
    for i in 0..n { let m = 300 + 1080 * i / n; at(&mut u, m / 5 * 5); u.layout(); for _ in 0..4 { u.tick(1. / 60.); } let w = u.total() + 130.; save(shot(&mut u, m, w * 0.17, 0., w), format!("f/{i:03}")); }
}
