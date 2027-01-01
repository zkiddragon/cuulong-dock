//! Sông nước miền Tây: mỗi đảo là một chiếc ghe, phía sau là bờ sông, trước mũi là sóng và lục bình.
//! Ánh sáng tính theo giờ mặt trời mọc lặn thật ở nơi người dùng chọn.
use crate::draw::*;
use resvg::tiny_skia::*;
use serde_json::Value;
use std::{collections::HashMap, f32::consts::{PI, TAU}, rc::Rc};

static DATA: &str = include_str!("../assets/scenes.json");
pub const THEMES: [(&str, &str); 7] = [("chonoi", "Chợ nổi"), ("dongsen", "Đồng sen"), ("rungtram", "Rừng tràm"), ("mietvuon", "Miệt vườn"), ("nuocnoi", "Mùa nước nổi"), ("donglua", "Đồng lúa"), ("rungduoc", "Rừng đước")];
pub const UP: f32 = 92.; const LAND: f32 = 10.; pub const EDGE: f32 = 160.; pub const DEEP: f32 = 86.;
/// Vòng sóng do chuột chạm: (x, tuổi giây, mạnh).
pub type Ring = (f32, f32, f32);

/* ---------- Ánh sáng theo giờ ---------- */
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Light { pub tint: [f32; 3], pub dark: f32, pub mist: f32, pub sun: f32, pub night: f32, pub moon: i32, pub sky: [[f32; 3]; 2], pub cloud: f32 }
pub const VOICES: usize = 7;
/// Tiếng trong cảnh: nước, chim, dế, ghe chèo, ghe máy, ễnh ương bên trái, ễnh ương bên phải.
#[derive(Clone, Copy)] pub enum V { Nuoc, Chim, De, Ghe, May, Enh, Uong }
fn sm(x: f32) -> f32 { let x = x.clamp(0., 1.); x * x * (3. - 2. * x) }
/// Độ rõ của mặt nước: `d` cách mép bao xa, `y` cách be ghe bao nhiêu. Càng lên cao càng thu vào, nên hai đầu thoai thoải như vạt nước chứ không đứt ngang.
fn shore(d: f32, y: f32) -> f32 { let k = ((86. - y) / 77.).clamp(0., 1.); sm((d - 112. * k.powf(0.75)) / 62.) }
impl Light {
    pub const DAY: Light = Light { tint: [1., 1., 1.], dark: 0., mist: 0., sun: 0.3, night: -1., moon: 15, sky: [[104., 196., 196.], [48., 138., 134.]], cloud: 0. };
    /// `min`: phút trong ngày; `rise`,`set`: phút mặt trời mọc, lặn; `moon`: ngày âm.
    pub fn at(min: f32, rise: f32, set: f32, moon: i32) -> Light {
        const N: [f32; 3] = [0.47, 0.53, 0.80]; const D: [f32; 3] = [1., 1., 1.];
        let k: [(f32, [f32; 3], f32); 10] = [(rise - 70., N, 1.), (rise - 25., [0.58, 0.55, 0.76], 0.75), (rise + 5., [1., 0.76, 0.68], 0.25), (rise + 55., [1., 0.94, 0.84], 0.), (rise + 120., D, 0.), (set - 110., D, 0.), (set - 45., [1., 0.88, 0.68], 0.), (set - 5., [1., 0.66, 0.5], 0.2), (set + 22., [0.66, 0.5, 0.68], 0.65), (set + 60., N, 1.)];
        let (mut tint, mut dark) = (N, 1.); for w in k.windows(2) { if min >= w[0].0 && min < w[1].0 { let f = (min - w[0].0) / (w[1].0 - w[0].0); tint = [0, 1, 2].map(|i| w[0].1[i] + (w[1].1[i] - w[0].1[i]) * f); dark = w[0].2 + (w[1].2 - w[0].2) * f; } }
        let nl = 1440. - (set - rise); let since = if min >= set { min - set } else { min + 1440. - set }; let mist = (1. - ((min - rise - 10.) / 75.).abs()).max(0.);
        // Màu trời in xuống sông: [xa bờ, gần ghe]
        let w: [(f32, [[f32; 3]; 2]); 10] = [(rise - 70., [[40., 54., 104.], [20., 30., 66.]]), (rise - 25., [[104., 104., 158.], [62., 66., 112.]]), (rise + 5., [[246., 172., 146.], [170., 112., 118.]]), (rise + 55., [[214., 204., 178.], [122., 152., 146.]]), (rise + 120., DAY.sky), (set - 110., DAY.sky), (set - 45., [[238., 196., 132.], [150., 134., 104.]]), (set - 5., [[250., 146., 92.], [168., 84., 74.]]), (set + 22., [[148., 98., 140.], [78., 56., 100.]]), (set + 60., [[40., 54., 104.], [20., 30., 66.]])]; const DAY: Light = Light::DAY;
        let mut sky = w[0].1; for q in w.windows(2) { if min >= q[0].0 && min < q[1].0 { let f = (min - q[0].0) / (q[1].0 - q[0].0); sky = [0, 1].map(|j| [0, 1, 2].map(|i| q[0].1[j][i] + (q[1].1[j][i] - q[0].1[j][i]) * f)); } }
        Light { sky, cloud: 0., tint, dark, mist, sun: (min - rise) / (set - rise), night: if min > rise && min < set { -1. } else { since / nl }, moon }
    }
    /// Giờ mặt trời mọc/lặn (phút, GMT+7) đủ đúng trong vài phút.
    pub fn sun_times(doy: f32, lat: f32, lon: f32) -> (f32, f32) {
        let g = TAU / 365. * (doy - 1.); let eq = 229.18 * (0.000075 + 0.001868 * g.cos() - 0.032077 * g.sin() - 0.014615 * (2. * g).cos() - 0.040849 * (2. * g).sin()); let dec = 0.006918 - 0.399912 * g.cos() + 0.070257 * g.sin() - 0.006758 * (2. * g).cos() + 0.000907 * (2. * g).sin();
        let la = lat.to_radians(); let h = (((90.833f32).to_radians().cos() / (la.cos() * dec.cos())) - la.tan() * dec.tan()).clamp(-1., 1.).acos().to_degrees(); let noon = 720. - 4. * lon - eq + 420.; (noon - 4. * h, noon + 4. * h)
    }
    fn hex(&self, c: &str, k: f32) -> String { let p = |i: usize| u8::from_str_radix(&c[1 + i * 2..3 + i * 2], 16).unwrap() as f32; let v = [0, 1, 2].map(|i| (p(i) * (1. - k + k * self.tint[i])).min(255.) as u8); format!("#{:02x}{:02x}{:02x}", v[0], v[1], v[2]) }
    /// Nước sông: phù sa của từng vùng pha với màu trời lúc đó. Trời mây, mưa thì xám và sẫm đi.
    fn water(&self, c: &str, i: usize) -> String {
        let h = self.hex(c, 1.); let p = |k: usize| u8::from_str_radix(&h[1 + k * 2..3 + k * 2], 16).unwrap() as f32; let k = [0.64, 0.58][i] + 0.16 * self.dark; let mut v = [0, 1, 2].map(|j| p(j) * (1. - k) + self.sky[i][j] * k);
        if self.cloud > 0. { let g = (v[0] + v[1] + v[2]) / 3.; let q = 0.6 * self.cloud; for (j, x) in v.iter_mut().enumerate() { *x = (*x * (1. - q) + g * [0.95, 1.01, 1.05][j] * q) * (1. - 0.14 * self.cloud); } } format!("#{:02x}{:02x}{:02x}", v[0] as u8, v[1] as u8, v[2] as u8)
    }
    fn apply(&self, p: &mut Pixmap) { if self.tint == [1., 1., 1.] { return; } let mut m = self.tint.map(|v| (v * 256.) as u32); if BGRA { m.swap(0, 2); } for q in p.data_mut().chunks_exact_mut(4) { if q[3] != 0 { for i in 0..3 { q[i] = (q[i] as u32 * m[i] >> 8) as u8; } } } }
}

#[derive(Clone, Copy, PartialEq)] enum A { Still, Sway, Flap, Glow, Smoke }
struct Lay { a: A, spr: Vec<Spr>, o: (f32, f32), amp: f32, per: f32, d: f32, c: Vec<[f32; 3]> }
struct Sprite { w: f32, lays: Vec<Lay> }
struct Mover { sp: Rc<Sprite>, name: String, speed: f32, d: f32, flip: bool }
#[derive(Clone)] pub struct Pal { pub accent: String, pub cell: String, pub water: String }
pub struct Scene { pub id: String, pub pal: Pal, pub light: Light, s: f32, v: Value, sprites: HashMap<String, Rc<Sprite>>, swim: Vec<Mover>, fly: Vec<Mover>, drift: Vec<Mover>, deck: Vec<Mover>, fish: Option<Rc<Sprite>>, bat: Option<Rc<Sprite>>, halo: Option<Spr>, fly_dot: Option<Spr>, mist: Option<Spr>, sky: Option<Spr>, disc: Option<Spr>, pano: Option<Pano>, hulls: Vec<Option<(i32, Spr)>> }
struct Pano { still: std::cell::RefCell<(i32, Pixmap)>, w: f32, base: Pixmap, water: Pixmap, low: Pixmap, items: Vec<(Rc<Sprite>, f32, f32)> }

fn rnd(seed: u32) -> impl FnMut() -> f32 { let mut s = seed.wrapping_mul(2654435761).wrapping_add(1013904223); move || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; (s >> 8) as f32 / 16777216. } }
fn osc(t: f32, per: f32) -> f32 { (t / per * TAU).sin() }
fn smooth(x: f32) -> f32 { let x = x.clamp(0., 1.); x * x * (3. - 2. * x) }
fn about(o: (f32, f32), s: f32, m: Transform) -> Transform { Transform::from_translate(-o.0 * s, -o.1 * s).post_concat(m).post_translate(o.0 * s, o.1 * s) }
fn radial(r: f32, c: &str, a: f32, s: f32) -> Option<Spr> { svg(&format!("<defs><radialGradient id=\"r\"><stop stop-color=\"{c}\" stop-opacity=\"{a}\"/><stop offset=\".45\" stop-color=\"{c}\" stop-opacity=\"{}\"/><stop offset=\"1\" stop-color=\"{c}\" stop-opacity=\"0\"/></radialGradient></defs><circle r=\"{r}\" fill=\"url(#r)\"/>", a * 0.35), s) }

fn sprite(v: &Value, s: f32, li: &Light) -> Rc<Sprite> {
    let lays = v["l"].as_array().unwrap().iter().map(|l| {
        let f = |k: &str| l[k].as_f64().unwrap_or(0.) as f32; let o = |i: usize| l["o"][i].as_f64().unwrap_or(0.) as f32; let a = match l["a"].as_str().unwrap() { "sway" => A::Sway, "flap" => A::Flap, "glow" => A::Glow, "smoke" => A::Smoke, _ => A::Still };
        let c = l["c"].as_array().map(|c| c.iter().map(|q| [0, 1, 2].map(|i| q[i].as_f64().unwrap_or(0.) as f32)).collect()).unwrap_or_default();
        let mut spr: Vec<Spr> = if a == A::Smoke { radial(3.2, "#ffffff", 0.75, s) } else { svg(l["svg"].as_str().unwrap(), s) }.into_iter().collect(); if a != A::Glow { for p in &mut spr { li.apply(&mut p.pm); } }
        Lay { a, spr, o: (o(0), o(1)), amp: f("amp"), per: f("per").max(0.05), d: f("d"), c }
    }).collect();
    Rc::new(Sprite { w: v["w"].as_f64().unwrap() as f32, lays })
}

pub fn palette(id: &str) -> Pal { let v: Value = serde_json::from_str(DATA).unwrap(); pal(v["themes"].as_array().unwrap().iter().find(|t| t["id"] == id).unwrap_or(&v["themes"][0])) }
fn pal(t: &Value) -> Pal { Pal { accent: t["accent"].as_str().unwrap().into(), cell: "#22130a".into(), water: t["water"][1].as_str().unwrap().into() } }
fn list(v: &Value) -> impl Iterator<Item = &str> { v.as_array().into_iter().flatten().filter_map(|x| x.as_str()) }

impl Scene {
    pub fn new(id: &str, s: f32, light: Light) -> Scene {
        let mut v: Value = serde_json::from_str(DATA).unwrap(); let i = THEMES.iter().position(|t| t.0 == id).unwrap_or(0); let t = v["themes"][i].take(); let (sj, mj) = (v["sprites"].take(), v["movers"].take());
        let mut sprites = HashMap::new(); for n in list(&t["row"]) { if !sprites.contains_key(n) { sprites.insert(n.to_string(), sprite(&sj[n], s, &light)); } }
        let mut cache: HashMap<String, Rc<Sprite>> = HashMap::new(); let mut mv = |k: &str, seed: f32| -> Vec<Mover> { list(&t[k]).enumerate().map(|(i, n)| { let sp = cache.entry(n.into()).or_insert_with(|| sprite(&mj[n], s, &light)).clone(); let speed = match n { "volai" => 58., "xuongcheo" => 13., "casau" => 7., "trauboi" => 6., "cobay" => 30., "seubay" => 24., "chuonchuon" => 20., "buom" => 11., "lucbinh" | "lucbinh2" | "beoTam" => 7., "bakhia" => 9., _ => 9. }; Mover { sp, name: n.into(), speed, d: seed + i as f32 * 97., flip: i % 2 == 1 } }).collect() };
        let (swim, fly) = (mv("swim", 11.), mv("fly", 5.)); let (deck, drift) = mv("drift", 3.).into_iter().partition(|m: &Mover| m.name == "thoiloi" || m.name == "bakhia");
        let day = light.night < 0.; let low = (light.sun * PI).sin(); let sc = if low < 0.25 { "#ff7a3c" } else if low < 0.55 { "#ffb545" } else { "#ffd75e" };
        let sky = if day { radial(44., sc, 0.55, s) } else { radial(34., "#dfe8ff", 0.3, s) }; let disc = svg(&if day { format!("<circle r=\"12\" fill=\"{sc}\"/><circle r=\"8.5\" cx=\"-1\" cy=\"-1\" fill=\"{}\"/>", if low < 0.25 { "#ff9a55" } else { "#ffe58a" }) } else { moon(light.moon) }, s);
        Scene { id: THEMES[i].0.into(), pal: pal(&t), light, s, sprites, swim, fly, drift, deck, fish: (t["fish"].as_i64() > Some(0)).then(|| sprite(&mj["ca"], s, &light)), bat: (light.dark > 0.5).then(|| sprite(&mj["doi"], s, &light)), halo: (light.dark > 0.05).then(|| radial(17., "#ffc75a", 0.6, s)).flatten(), fly_dot: (light.dark > 0.4).then(|| radial(5., "#e6ff7a", 1., s)).flatten(), mist: (light.mist > 0.02).then(|| radial(16., "#ffffff", 0.8, s)).flatten(), sky, disc, pano: None, hulls: vec![], v: t }
    }
    pub fn scale(&self) -> f32 { self.s }
    /// Dựng bờ sông rộng `w`.
    pub fn fit(&mut self, w: f32) {
        let w = (w / 10.).round() * 10.; if self.pano.as_ref().map_or(false, |p| p.w == w) { return; } let s = self.s; let (pw, ph) = ((w * s).ceil() as u32 + 2, ((UP + LAND + 4.) * s).ceil() as u32); let mut base = Pixmap::new(pw, ph).unwrap(); let y0 = UP + LAND - 64.;
        if let Some(mut b) = svg(self.v["bg"].as_str().unwrap(), s) { self.light.apply(&mut b.pm); blit(&mut base.as_mut(), &b.pm, (-60. * s) as i32 + b.ox, (y0 * s).round() as i32 + b.oy, 0.85); }
        let row: Vec<&str> = list(&self.v["row"]).collect(); let mut r = rnd(17); let mut items = vec![]; let mut x = EDGE * 0.5; let mut i = 0; let dense = matches!(self.id.as_str(), "rungtram" | "mietvuon"); let end = w - EDGE * 0.5; let mut miss = 0;
        while miss < 4 && i < 60 { let n = row[i % row.len()]; i += 1; let sp = self.sprites[n].clone(); if x + sp.w > end { miss += 1; continue; } let plant = !matches!(n, "nhala" | "nhabe" | "beo" | "caukhi" | "vo" | "ga"); let sz = if plant { 0.86 + 0.16 * r() } else { 1. }; let w = sp.w; items.push((sp, x, sz)); x += w * sz + if dense { -2. + r() * 14. } else { 6. + r() * 26. }; }
        // dồn khoảng trống còn dư thành khoảng cách đều
        let slack = (end - x).max(0.); let k = items.len().max(1) as f32; for (j, it) in items.iter_mut().enumerate() { it.1 += slack * (j as f32 + 0.5) / k; }
        for (sp, x, z) in &items { let t = Transform::from_scale(*z, *z).post_translate(x * s, (y0 + 64. * (1. - z)) * s); for l in &sp.lays { if l.a != A::Still { break; } if let Some(p) = l.spr.first() { if *z == 1. { blit(&mut base.as_mut(), &p.pm, t.tx.round() as i32 + p.ox, t.ty.round() as i32 + p.oy, 1.) } else { blit_tf(&mut base.as_mut(), p, t, 1.) } } } }
        fade(&mut base, s, |d, _| sm((d - 56.) / 100.)); let li = &self.light; let c = |i: usize| li.water(self.v["water"][i].as_str().unwrap(), i); let mut water = Pixmap::new(pw, ((DEEP - 8.) * s).ceil() as u32).unwrap();
        if let Some(q) = svg(&format!("<defs><linearGradient id=\"w\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop stop-color=\"{}\"/><stop offset=\"1\" stop-color=\"{}\"/></linearGradient></defs><rect width=\"{w}\" height=\"{}\" fill=\"url(#w)\"/>", c(0), c(1), DEEP - 8.), s) { blit(&mut water.as_mut(), &q.pm, q.ox, q.oy, 0.97); } let mut low = water.clone(); fade(&mut water, s, |d, y| shore(d, y + 9.)); fade(&mut low, s, |d, y| shore(d, y + 9.) * sm((y - 2.) / 26.)); self.pano = Some(Pano { still: std::cell::RefCell::new((-1, Pixmap::new(pw, ph).unwrap())), w, base, water, low, items });
    }
    fn ground(&self, dx: f32, y: f32, z: f32, flip: Option<f32>) -> Transform { let s = self.s; match flip { Some(w) => Transform::from_row(-1., 0., 0., 1., w * s, 0.), None => Transform::identity() }.post_scale(z, z).post_translate(dx * s, y * s) }
    fn sprite(&self, pm: &mut PixmapMut, sp: &Sprite, base: Transform, t: f32, alpha: f32, skip: bool) {
        let s = self.s; let mut lead = skip; let plain = base.sx == 1. && base.kx == 0.;
        for l in &sp.lays { if lead && l.a == A::Still { continue; } lead = false; let t = t + l.d; let Some(p) = l.spr.first() else { continue };
            match l.a {
                A::Still => if plain { blit(pm, &p.pm, base.tx.round() as i32 + p.ox, base.ty.round() as i32 + p.oy, alpha) } else { blit_tf(pm, p, base, alpha) },
                A::Sway => blit_tf(pm, p, about(l.o, s, Transform::from_rotate(l.amp * osc(t, l.per))).post_concat(base), alpha),
                A::Flap => blit_tf(pm, p, about(l.o, s, Transform::from_scale(1., 0.12 + 0.88 * osc(t, l.per))).post_concat(base), alpha),
                A::Glow => { let k = self.light.dark; if k > 0.03 { let mut q = Point::from_xy(p.ox as f32 + p.pm.width() as f32 / 2., p.oy as f32 + p.pm.height() as f32 / 2.); base.map_point(&mut q); if let Some(h) = &self.halo { blit(pm, &h.pm, q.x as i32 + h.ox, q.y as i32 + h.oy, alpha * k * (0.9 + 0.1 * osc(t, 2.3))); } } blit_tf(pm, p, base, alpha * (0.25 + 0.75 * k)); }
                A::Smoke => for (i, c) in l.c.iter().enumerate() { let k = (t / 5. + i as f32 * 0.5).fract(); let a = (k * 5.).min(1.) * (1. - k) * 0.6; let z = 0.7 + k * 1.2; blit_tf(pm, p, Transform::from_scale(z, z).post_translate((c[0] + 12. * k) * s, (c[1] - 24. * k) * s).post_concat(base), alpha * a) },
            } }
    }
    /// Mọi thứ phía sau ghe. `ox`: mép trái dải bờ sông, `top`: y của mép trên ghe, `up`: 1 = cảnh nổi hẳn.
    pub fn back(&self, pm: &mut PixmapMut, ox: f32, top: f32, up: f32, t: f32, live: bool, rain: f32) {
        let Some(p) = &self.pano else { return }; let s = self.s; let w = p.w; let li = &self.light; let a = smooth(up * 1.3); let sink = 74. * (1. - up); let at = |x: f32| sm((x.min(w - x) - 56.) / 100.); let wa = |x: f32, y: f32| shore(x.min(w - x), y); let px = |v: f32| (v * s).round() as i32;
        if up > 0.01 {
            if li.night >= 0. { let mut c = Cv::new(re(pm), s); let mut r = rnd(77); for i in 0..18 { let (x, y) = (20. + r() * (w - 40.), 4. + r() * 46.); let k = 0.4 + 0.6 * osc(t + i as f32 * 1.7, 3.5 + r() * 2.).abs(); let z = 0.9 + r() * 0.7; c.dash(ox + x, top - UP + y, z, z, white(0.9 * k * li.dark * a)); } }
            let f = if li.night < 0. { li.sun } else { li.night }.clamp(0.02, 0.98); let (bx, by) = (ox + 60. + f * (w - 120.), top - 16. - 56. * (f * PI).sin() + sink); for q in [&self.sky, &self.disc] { if let Some(q) = q { blit(pm, &q.pm, px(bx) + q.ox, px(by) + q.oy, a * if li.night >= 0. { li.dark.max(0.3) } else { 1. } * if rain > 0. { 0.18 } else { 1. }); } }
            { let mut c = p.still.borrow_mut(); let k = (t * 10.) as i32; if c.0 != k { c.0 = k; let (_, pm) = &mut *c; pm.data_mut().copy_from_slice(p.base.data()); let y0 = UP + LAND - 64.; let mut m = pm.as_mut(); for (sp, x, z) in &p.items { self.sprite(&mut m, sp, self.ground(*x, y0 + 64. * (1. - z), *z, None), t, at(x + sp.w / 2.), true); } } blit(pm, &c.1, px(ox), px(top - UP + sink), a); }
            if live { let bats = [Mover { sp: match &self.bat { Some(b) => b.clone(), None => Rc::new(Sprite { w: 0., lays: vec![] }) }, name: "doi".into(), speed: 34., d: 40., flip: false }]; let set: &[Mover] = if li.dark > 0.6 { &bats } else { &self.fly };
                for (i, m) in set.iter().enumerate() { let bug = matches!(m.name.as_str(), "buom" | "chuonchuon"); let span = w + if bug { 60. } else { 420. }; let k = ((t + m.d) * m.speed / span).fract(); let mut x = k * span - 40.; let flip = m.flip; if flip { x = w - x - m.sp.w; } let y = if bug { 14. + 12. * osc(t + m.d, 3.1) + 5. * osc(t, 1.3) } else { -22. + i as f32 * 7. + 6. * osc(t + m.d, 7.) }; let z = if bug { 1. } else { 0.72 }; let al = a * at(x + m.sp.w / 2.); if al > 0. { let n = if m.name == "cobay" { 3 } else if m.name == "doi" { 4 } else { 1 }; for j in 0..n { let q = j as f32; self.sprite(pm, &m.sp, self.ground(ox + x - q * 24. * if flip { -1. } else { 1. }, top - UP + 46. + y + 9. * (q * 1.7).sin() + sink, z * (1. - q * 0.07), flip.then_some(m.sp.w)), t + q * 0.31, al * at(x - q * 24.), false); } } } }
        }
        if up > 0.02 { blit(pm, &p.water, px(ox), px(top + 9.), up); } if up < 0.98 { blit(pm, &p.low, px(ox), px(top + 9.), 1. - up); } { let mut c = Cv::new(re(pm), s); let mut r = rnd(5); let gl = if li.night < 0. { li.hex("#fff0cf", 1.) } else { "#a9bdf0".into() }; for i in 0..(w / 26.) as i32 { let (x, y, l) = (r() * w, 13. + r() * 40., 9. + r() * 24.); let xx = (x + t * (2. + (i % 3) as f32 * 1.5)).rem_euclid(w); let k = 0.5 + 0.5 * osc(t + i as f32, 4. + r() * 3.); c.dash(ox + xx - l / 2., top + y, l * (0.7 + 0.3 * k), 1.2, col(&gl, (0.10 + 0.20 * k) * wa(xx, y))); }
            // vệt nắng / vệt trăng trên nước
            if up > 0.3 && rain == 0. { let f = if li.night < 0. { li.sun } else { li.night }.clamp(0.02, 0.98); let bx = ox + 60. + f * (w - 120.); for i in 0..9 { let y = 11. + i as f32 * 5.; let l = 8. + i as f32 * 2.6 + 6. * osc(t + i as f32 * 0.8, 2.6); c.dash(bx - l / 2. + 2. * osc(t + i as f32, 1.9), top + y, l, 1.5, col(if li.night < 0. { "#fff3c9" } else { "#e6edff" }, 0.38 * up * wa(bx - ox, 30.))); } } }
        if live && up > 0.3 { for m in &self.swim { let x = cross(m, t, w + rest(m), -90., w); let al = a * at(x + m.sp.w / 2.); if al > 0. { self.sprite(pm, &m.sp, self.ground(ox + x, top + LAND - 62. + 0.8 * osc(t + m.d, 3.), 1., m.flip.then_some(m.sp.w)), t, al, false); } } }
    }
    /// Tiếng của cảnh lúc này: mỗi tiếng (to nhỏ 0..1, trái -1 .. phải 1). Ghe và chim vang theo đúng chỗ đang đứng, hiện dần rồi tắt dần.
    pub fn sounds(&self, ox: f32, screen: f32, up: f32, t: f32, live: bool) -> [(f32, f32); VOICES] {
        let mut o = [(0., 0.); VOICES]; let li = &self.light; o[V::Nuoc as usize] = (0.30, 0.); o[V::De as usize] = (0.22 * li.dark.powi(2), 0.);
        // Ễnh ương: hai đám hai bên bờ, đêm xuống mới kêu. Lúc rộ lúc thưa, bên này ngớt thì bên kia lên; trời mưa thì kêu rần.
        let e = sm((li.dark - 0.45) / 0.35) * (0.17 + 0.13 * li.cloud); let rise = |p: f32, d: f32| 0.12 + 0.88 * sm(0.5 + 0.9 * osc(t + d, p)); o[V::Enh as usize] = (e * rise(47., 9.), -0.75); o[V::Uong as usize] = (e * 0.8 * rise(61., 41.), 0.7); let Some(p) = &self.pano else { return o }; if !live || up < 0.05 { return o; } let w = p.w;
        let mut put = |v: V, g: f32, x: f32| { let q = &mut o[v as usize]; if g > q.0 { *q = (g, ((ox + x) / screen * 2. - 1.).clamp(-1., 1.)); } }; let env = |x: f32| sm(x.min(w - x) / (w * 0.3));
        for m in &self.swim { let v = match m.name.as_str() { "volai" => V::May, "xuongcheo" => V::Ghe, _ => continue }; let x = cross(m, t, w + rest(m), -90., w) + m.sp.w / 2.; if x > 0. && x < w { put(v, up * env(x) * if matches!(v, V::May) { 0.62 } else { 1. }, x); } }
        if li.dark <= 0.6 { for m in &self.fly { if !matches!(m.name.as_str(), "cobay" | "seubay") { continue; } let x = cross(m, t, w + 420., -40., w) + m.sp.w / 2.; if x > 0. && x < w { put(V::Chim, up * env(x) * 0.8, x); } } } o
    }
    /// Chiếc ghe thứ `i`, khoang hàng rộng `w`.
    pub fn hull(&mut self, pm: &mut PixmapMut, i: usize, x: f32, top: f32, w: f32) {
        let s = self.s; let k = (w * s).round() as i32; while self.hulls.len() <= i { self.hulls.push(None); }
        if self.hulls[i].as_ref().map_or(true, |h| h.0 != k) {
            let l = Light { tint: self.light.tint.map(|v| 0.35 + 0.65 * v), ..self.light }; let h = |c: &str| l.hex(c, 1.); let (a, b, band, bow) = [("#8f5a33", "#5c351d", "#e0b04a", "#b5302a"), ("#3f7f78", "#24504d", "#f0dfb0", "#b5302a"), ("#a2543a", "#662d1f", "#f2c86a", "#245c78"), ("#47739a", "#27455f", "#f0dfb0", "#b5302a")][i % 4];
            let top = format!("M-20 -9Q-10 3 6 3L{} 3Q{} 2 {} -21", w - 14., w + 8., w + 27.); let body = format!("{top}Q{} 30 {} 58Q{w} 62 {} 62L8 62Q-10 60 -16 30Q-19 10 -20 -9Z", w + 24., w + 4., w - 12.);
            let mut g = format!("<defs><linearGradient id=\"h\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop stop-color=\"{}\"/><stop offset=\"1\" stop-color=\"{}\"/></linearGradient><clipPath id=\"c\"><path d=\"{body}\"/></clipPath></defs><path d=\"{body}\" fill=\"url(#h)\"/><g clip-path=\"url(#c)\">", h(a), h(b));
            for y in [17., 31., 45.] { g += &format!("<path d=\"M-22 {}Q-8 {y} 6 {y}H{}Q{} {} {} {}\" fill=\"none\" stroke=\"#000\" stroke-opacity=\".2\" stroke-width=\"1.1\"/><path d=\"M-22 {}Q-8 {} 6 {}H{}\" fill=\"none\" stroke=\"#fff\" stroke-opacity=\".08\"/>", y - 7., w - 8., w + 10., y - 3., w + 26., y - 20., y - 5.8, y + 1.2, y + 1.2, w - 8.); }
            let mut r = rnd(i as u32 + 9); for _ in 0..(w / 34.) as i32 { let (x, y) = (r() * w, [9., 24., 38., 51.][(r() * 4.) as usize % 4]); g += &format!("<path d=\"M{x} {y}h{}\" stroke=\"#000\" stroke-opacity=\".1\" stroke-width=\"1\" stroke-linecap=\"round\"/>", 8. + r() * 16.); }
            g += &format!("<path d=\"M{} -30H{}V70H{}Q{} 34 {} -30Z\" fill=\"{}\"/><path d=\"M{} 66Q{} 34 {} -30\" fill=\"none\" stroke=\"{}\" stroke-width=\"2\"/>", w + 4., w + 40., w - 6., w + 8., w + 4., h(bow), w - 6., w + 8., w + 4., h(band));
            g += &format!("<path d=\"{top}\" fill=\"none\" stroke=\"{}\" stroke-width=\"6\"/><path d=\"{top}\" transform=\"translate(0 4.5)\" fill=\"none\" stroke=\"#000\" stroke-opacity=\".22\" stroke-width=\"1.4\"/></g>", h(band));
            // mắt ghe
            g += &format!("<g transform=\"translate({} 7) rotate(-34)\"><ellipse rx=\"7.4\" ry=\"4.9\" fill=\"{}\" stroke=\"#1c1210\" stroke-width=\"1.3\"/><circle cx=\"1.2\" r=\"3.1\" fill=\"#1c1210\"/><circle cx=\"2.2\" cy=\"-1.1\" r=\"1\" fill=\"#fff\"/></g>", w + 13.5, h("#fffaf0"));
            // bánh xe chống va ở lái
            g += &format!("<path d=\"M-11 1V13\" stroke=\"{}\" stroke-width=\"1.3\"/><circle cx=\"-10.5\" cy=\"20\" r=\"6\" fill=\"none\" stroke=\"#26211f\" stroke-width=\"4\"/><circle cx=\"-10.5\" cy=\"20\" r=\"6\" fill=\"none\" stroke=\"#fff\" stroke-opacity=\".14\" stroke-width=\"1\"/>", h("#d9c48a")); self.hulls[i] = svg(&g, s).map(|q| (k, q));
        }
        if let Some((_, q)) = &self.hulls[i] { blit(pm, &q.pm, (x * s).round() as i32 + q.ox, (top * s).round() as i32 + q.oy, 1.); }
    }
    /// Mặt nước trước ghe, lục bình, cá quẫy, con vật trên be ghe, đom đóm, sương, mưa. `boats`: (trái, rộng, màu) của từng ghe.
    pub fn front(&self, pm: &mut PixmapMut, ox: f32, top: f32, up: f32, t: f32, live: bool, rain: f32, boats: &[(f32, f32)], rings: &[Ring]) {
        let Some(p) = &self.pano else { return }; let s = self.s; let w = p.w; let li = &self.light; let at = |x: f32| sm((x.min(w - x) - 56.) / 100.); let wa = |x: f32, y: f32| shore(x.min(w - x), y);
        if live {
            if let Some(f) = &self.fish { let c = t / 5.5; let n = c as usize; let k = c.fract() * 3.4; if k < 1. && !boats.is_empty() { let g = n * 7 % (boats.len() + 1); let x = if g == 0 { boats[0].0 - 44. } else if g == boats.len() { let b = boats[g - 1]; b.0 + b.1 + 42. } else { boats[g].0 - 27. }; let y = top + 44. - 70. * (4. * k * (1. - k)) * 0.8; let dx = (k - 0.5) * 22.; let r = -62. + 124. * k; self.sprite(pm, f, about((9., 60.), s, Transform::from_rotate(r)).post_translate((x - 9. + dx) * s, (y - 60.) * s), t, 1., false); if k < 0.25 || k > 0.8 { let q = if k < 0.25 { k * 4. } else { (k - 0.8) * 5. }; let mut c = Cv::new(re(pm), s); let xx = x + if k < 0.25 { -11. } else { 11. }; for j in [-1., 0., 1.] { c.rr(xx + j * 6. * q - 1., top + 42. - 9. * q * (1. - q) * (4. - j * j), 2., 2., 1., white(0.8 * (1. - q))); } } } }
            if up > 0.3 { for (i, m) in self.deck.iter().enumerate() { if let Some(b) = boats.get(i % boats.len().max(1)) { let span = (b.1 - m.sp.w - 16.).max(10.); let c = (t + m.d) * m.speed / span; let back = c as i32 % 2 == 1; let k = c.fract(); let x = b.0 + 4. + span * if back { 1. - k } else { k }; let hop = if m.name == "thoiloi" { 5. * osc(t, 1.2).max(0.) } else { 0. }; self.sprite(pm, &m.sp, self.ground(x, top + 1. - 65. - hop, 1., back.then_some(m.sp.w)), t, smooth(up), false); } } }
        }
        // sóng ôm lấy đáy ghe
        let wave = |c: &str, y: f32, h: f32, v: f32, l: f32, y1: f32, pm: &mut PixmapMut| {
            let q = col(c, 1.).premultiply().to_color_u8(); let q = [q.red(), q.green(), q.blue(), 255u8]; let (dw, dh) = (pm.width() as i32, pm.height() as i32); let (x0, x1) = (((ox * s) as i32).max(0), (((ox + w) * s) as i32).min(dw)); if x0 >= x1 { return; } let yb = (((top + y1) * s) as i32).min(dh); let d = pm.data_mut();
            let edge: Vec<(f32, f32)> = (x0..x1).map(|x| { let u = x as f32 / s - ox; ((top + y + h * ((u / l * TAU + t * v).sin() + 0.4 * (u / l * 2.7 + t * v * 0.6).sin())) * s, u.min(w - u)) }).collect(); let ya = (((top + y - h * 1.5) * s) as i32).max(0);
            for yy in ya..yb { let lg = yy as f32 / s - top; let row = &mut d[((yy * dw + x0) * 4) as usize..((yy * dw + x1) * 4) as usize]; for (p, e) in row.chunks_exact_mut(4).zip(&edge) { let k = (yy as f32 + 1. - e.0).clamp(0., 1.) * if e.1 > 164. { 1. } else { shore(e.1, lg) }; if k >= 1. { p.copy_from_slice(&q); } else if k > 0. { let k = (k * 256.) as u32; for i in 0..4 { p[i] = ((q[i] as u32 * k + p[i] as u32 * (256 - k)) >> 8) as u8; } } } }
        };
        let c = |i: usize, k: f32| { let h = li.water(self.v["water"][i].as_str().unwrap(), i); mix(&h, if k < 0. { "#000000" } else { "#ffffff" }, k.abs()) };
        // lớp 1: bọt trắng viền đáy ghe, rồi mặt nước chính
        wave(&c(0, 0.62), 54.6, 1.9, 1.7, 52., 64., pm); wave(&c(0, 0.18), 56.2, 1.9, 1.7, 52., 70., pm); wave(&c(0, 0.), 59.5, 1.6, 1.35, 44., DEEP, pm);
        {
            let mut q = Cv::new(re(pm), s);
            // bóng ghe lung linh dưới nước
            for (i, b) in boats.iter().enumerate() { let h = ["#5c351d", "#1f4a47", "#5c281b", "#22405c"][i % 4]; let h = li.hex(h, 0.8); for j in 0..6 { let f = j as f32; let y = 61.5 + f * 3.4; let sq = 0.9 - f * 0.09; let dx = 5. * osc(t * 1.15 + f * 0.55 + i as f32, 3.1); let n = 3 + j % 3; let seg = b.1 * sq / n as f32; for m in 0..n { let l = seg * (0.72 + 0.2 * osc(t + m as f32 * 1.9 + f, 2.3)); let x = b.0 + b.1 * (1. - sq) / 2. + seg * m as f32 + (seg - l) / 2. + dx; q.rr(x, top + y, l, 2.1, 1., col(&h, 0.34 - f * 0.045)); } } }
        }
        // cá bơi dưới nước, thấy mờ
        if live { if let Some(f) = &self.fish { for i in 0..5 { let g = i as f32; let span = w + 120.; let k = ((t * (9. + g * 3.) + g * 331.) / span).fract(); let back = i % 2 == 1; let x = if back { w + 40. - k * span } else { k * span - 60. }; self.sprite(pm, f, self.ground(ox + x, top + 8. + (i % 3) as f32 * 5. + 1.5 * osc(t + g, 2.7), 0.95, back.then_some(18.)), t, 0.42 * at(x + 9.), false); } } }
        for m in &self.drift { let span = w + 80.; let k = ((t + m.d) * m.speed / span).fract(); let x = k * span - 50.; let al = wa(x + m.sp.w / 2., 46.); if al > 0. { self.sprite(pm, &m.sp, self.ground(ox + x, top + 3. + 1.3 * osc(t + m.d, 3.2), 1., None), t, al, false); } }
        // lớp 2, 3: sóng gần, chảy nhanh chậm khác nhau
        wave(&c(1, 0.24), 69.2, 1.9, -1.15, 61., 74., pm); wave(&c(1, 0.05), 70.8, 1.9, -1.15, 61., DEEP, pm); wave(&c(1, -0.12), 78.6, 1.7, 1.9, 39., DEEP, pm);
        {
            let mut q = Cv::new(re(pm), s); let gl = if li.night < 0. { li.hex("#fff4d6", 0.7) } else { "#c3d3ff".into() };
            // ánh lấp lánh trôi theo dòng
            let mut r = rnd(41); for i in 0..(w / 15.) as i32 { let (x, y, l, v) = (r() * w, 60. + r() * 23., 5. + r() * 15., 7. + r() * 14.); let xx = (x + t * v).rem_euclid(w); let k = osc(t + i as f32 * 1.37, 1.5 + r() * 1.9).max(0.); q.rr(ox + xx - l / 2., top + y + 0.8 * osc(t + x, 2.), l * (0.5 + 0.5 * k), 1.3, 0.6, col(&gl, 0.62 * k * wa(xx, y))); }
            // nước rẽ hai bên mũi và lái
            for (i, b) in boats.iter().enumerate() { for (x0, d) in [(b.0 + b.1 + 3., 1.), (b.0 - 12., -1.)] { for j in 0..4 { let k = (t * 0.55 + j as f32 * 0.25 + i as f32 * 0.3).fract(); let l = 5. + 9. * k; let x = x0 + d * (2. + 17. * k) - l / 2.; q.rr(x, top + 56.5 + 3.5 * k, l, 1.5, 0.7, white(0.6 * (1. - k) * wa(x - ox, 57.))); } } }
            // vòng sóng theo chuột
            for (x, a, z) in rings { let k = a / 1.3; if k >= 1. { continue; } for m in [0., 0.22] { let k = k - m; if k <= 0. { continue; } let rx = (6. + 46. * k) * z; let al = 0.8 * (1. - k).powi(2); let y = top + 66.; let n = (rx * 1.5).max(18.) as i32; for j in 0..n { let g = j as f32 / n as f32 * TAU; let (px, py) = (x + rx * g.cos(), y + rx * 0.22 * g.sin()); if py > top + 56. && py < top + DEEP - 1. { q.rr(px - 2.2, py - 0.6, 4.4, 1.3, 0.6, white(al)); } } } if *z > 1. && *a < 0.5 { let k = a / 0.5; for j in 0..7 { let g = -PI * (0.18 + 0.64 * j as f32 / 6.); let sp = 24. + (j * 7 % 5) as f32 * 4.; q.rr(x + g.cos() * sp * k * 1.2 - 1.2, top + 60. + g.sin() * sp * k * 1.3 + 34. * k * k, 2.4, 2.4, 1.2, white(0.9 * (1. - k))); } } }
        }
        if up > 0.3 && live { let a = smooth(up);
            if let Some(m) = &self.mist { for i in 0..9 { let f = i as f32; let x = ((f * 0.13 + t * 0.004) % 1.) * w; blit_tf(pm, m, Transform::from_scale(5., 0.75).post_translate((ox + x) * s, (top - 2. - (i % 3) as f32 * 9.) * s), a * li.mist * 0.55 * at(x)); } }
            if let Some(d) = &self.fly_dot { for i in 0..16 { let f = i as f32; let x = (f * 0.618).fract() * (w - 80.) + 40. + 20. * osc(t + f * 3., 11. + f % 5.); let y = -58. + (f * 0.37).fract() * 58. + 8. * osc(t + f, 6. + f % 3.); let k = osc(t + f * 1.9, 2.4 + (f * 0.7) % 2.).max(0.).powi(2); blit(pm, &d.pm, ((ox + x) * s) as i32 + d.ox, ((top + y) * s) as i32 + d.oy, a * k * li.dark); } }
            if rain > 0. { let mut c = Cv::new(re(pm), s); let n = (w / 13. * rain) as i32; for i in 0..n { let f = i as f32; let k = (t * (1.5 + (f * 0.37).fract() * 0.5) + (f * 0.618).fract()).fract(); let x = (f * 0.7548).fract() * w - 14. * k; let y = -UP + k * (UP + 50.); if !boats.iter().any(|b| x + ox > b.0 - 4. && x + ox < b.0 + b.1 + 4. && y > -8.) { c.dash(ox + x, top + y, 1.1, 12., white(0.55 * at(x))); } if k > 0.9 { c.dash(ox + x - 3., top + 62. + (f * 0.29).fract() * 20., 6., 1.2, white(0.6 * at(x))); } } }
        }
    }
}
/// Vị trí mép trái của vật đang băng ngang cảnh.
fn cross(m: &Mover, t: f32, span: f32, from: f32, w: f32) -> f32 { let x = ((t + m.d) * m.speed / span).fract() * span + from; if m.flip { w - x - m.sp.w } else { x } }
/// Quãng nghỉ giữa hai chuyến. Ghe máy lâu lâu mới chạy qua một lần.
fn rest(m: &Mover) -> f32 { match m.name.as_str() { "volai" => 3000., "xuongcheo" => 700., _ => 260. } }
fn mix(a: &str, b: &str, t: f32) -> String { let p = |h: &str, i: usize| u8::from_str_radix(&h[1 + i * 2..3 + i * 2], 16).unwrap() as f32; let m = |i| (p(a, i) + (p(b, i) - p(a, i)) * t) as u8; format!("#{:02x}{:02x}{:02x}", m(0), m(1), m(2)) }
fn fade(p: &mut Pixmap, s: f32, m: impl Fn(f32, f32) -> f32) { let w = p.width() as usize; for (i, q) in p.data_mut().chunks_exact_mut(4).enumerate() { let x = (i % w) as f32; let d = x.min(w as f32 - x) / s; if d > 170. { continue; } let f = m(d, (i / w) as f32 / s); if f < 1. { for c in q { *c = (*c as f32 * f) as u8; } } } }
/// Trăng theo ngày âm: mùng 1 không trăng, rằm tròn, cuối tháng khuyết.
pub fn moon(d: i32) -> String {
    let p = (d.clamp(1, 30) - 1) as f32 / 29.; let r = 10.5; let k = (p * TAU).cos(); let wax = p < 0.5; let rx = r * k.abs(); let (o, i) = if wax { (1, if k > 0. { 0 } else { 1 }) } else { (0, if k > 0. { 1 } else { 0 }) };
    format!("<circle r=\"{r}\" fill=\"#8a97c4\" opacity=\".22\"/><path d=\"M0 {}A{r} {r} 0 0 {o} 0 {r}A{rx} {r} 0 0 {i} 0 {}Z\" fill=\"#fff6d8\"/>", -r, -r)
}
#[cfg(test)] mod tests { use super::*; #[test] fn sun() { let (r, s) = Light::sun_times(365., 10.03, 105.78); assert!((r - 368.).abs() < 8. && (s - 1062.).abs() < 8., "{r} {s}"); assert!(Light::at(720., r, s, 1).dark == 0. && Light::at(60., r, s, 1).dark == 1.); } }
