//! Bút vẽ: hình bo góc, chữ, ảnh SVG. Trên Windows mọi thứ được vẽ thẳng theo thứ tự BGRA để khỏi đổi màu mỗi khung hình.
use ab_glyph::{Font, FontRef, GlyphId, PxScale, ScaleFont};
use resvg::{tiny_skia::*, usvg};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

pub const BGRA: bool = cfg!(windows);
pub fn col(hex: &str, a: f32) -> Color {
    let v = u32::from_str_radix(&hex[1..], 16).unwrap_or(0); let (r, g, b) = ((v >> 16) as u8, (v >> 8) as u8, v as u8);
    let (r, b) = if BGRA { (b, r) } else { (r, b) }; Color::from_rgba8(r, g, b, (a.clamp(0., 1.) * 255.) as u8)
}
pub fn white(a: f32) -> Color { Color::from_rgba8(255, 255, 255, (a.clamp(0., 1.) * 255.) as u8) }

/// Ảnh đã vẽ sẵn, kèm độ lệch (px) so với gốc toạ độ của nó.
pub struct Spr { pub pm: Pixmap, pub ox: i32, pub oy: i32 }
pub fn svg(frag: &str, s: f32) -> Option<Spr> {
    let src = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"4000\" height=\"600\" viewBox=\"0 0 4000 600\"><g transform=\"translate(300 300)\">{frag}</g></svg>");
    let tree = usvg::Tree::from_str(&src, &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
    let b = tree.root().abs_stroke_bounding_box()?;
    let (x0, y0) = (((b.left() - 300.) * s).floor() as i32 - 1, ((b.top() - 300.) * s).floor() as i32 - 1);
    let (w, h) = (((b.right() - 300.) * s).ceil() as i32 + 1 - x0, ((b.bottom() - 300.) * s).ceil() as i32 + 1 - y0);
    let mut pm = Pixmap::new(w.clamp(1, 8000) as u32, h.clamp(1, 4000) as u32)?;
    resvg::render(&tree, Transform::from_translate(-300., -300.).post_scale(s, s).post_translate(-x0 as f32, -y0 as f32), &mut pm.as_mut());
    if BGRA { swap(pm.data_mut()); }
    Some(Spr { pm, ox: x0, oy: y0 })
}
pub fn swap(d: &mut [u8]) { for p in d.chunks_exact_mut(4) { p.swap(0, 2); } }

/// Chồng ảnh ở vị trí nguyên. Đường nóng nhất của cảnh nên viết tay.
pub fn blit(dst: &mut PixmapMut, src: &Pixmap, x: i32, y: i32, alpha: f32) {
    let (dw, dh, sw, sh) = (dst.width() as i32, dst.height() as i32, src.width() as i32, src.height() as i32);
    let (x0, y0, x1, y1) = (x.max(0), y.max(0), (x + sw).min(dw), (y + sh).min(dh)); if x0 >= x1 || y0 >= y1 || alpha <= 0. { return; }
    let k = (alpha.min(1.) * 256.) as u32; let d = dst.data_mut(); let s = src.data();
    for yy in y0..y1 {
        let di = ((yy * dw + x0) * 4) as usize; let si = (((yy - y) * sw + x0 - x) * 4) as usize; let n = ((x1 - x0) * 4) as usize;
        for (dp, sp) in d[di..di + n].chunks_exact_mut(4).zip(s[si..si + n].chunks_exact(4)) {
            let mut sv = u32::from_le_bytes([sp[0], sp[1], sp[2], sp[3]]); if sv >> 24 == 0 { continue; }
            if k < 256 { sv = ((sv & 0xff00ff) * k >> 8 & 0xff00ff) | ((sv >> 8 & 0xff00ff) * k & 0xff00ff00); }
            let ia = 256 - ((sv >> 24) + (sv >> 31));
            if ia == 0 { dp.copy_from_slice(&sv.to_le_bytes()); continue; }
            let dv = u32::from_le_bytes([dp[0], dp[1], dp[2], dp[3]]);
            let o = sv.wrapping_add(((dv & 0xff00ff) * ia >> 8 & 0xff00ff) | ((dv >> 8 & 0xff00ff) * ia & 0xff00ff00));
            dp.copy_from_slice(&o.to_le_bytes());
        }
    }
}
/// Chồng dải cột [x0,x1) của ảnh cùng bề ngang, mỗi cột lệch dọc `y0 + k·(x-cx)` px (số lẻ), chỉ các hàng [r0,r1).
/// Nội suy bậc ba theo chiều dọc: chuyển động mịn dưới mức pixel mà chữ vẫn nét.
pub fn warp(dst: &mut PixmapMut, src: &Pixmap, (x0, x1): (i32, i32), (r0, r1): (i32, i32), cx: f32, y0: f32, k: f32) {
    let (w, h, sh) = (dst.width() as i32, dst.height() as i32, src.height() as i32); if src.width() as i32 != w { return; } let (x0, x1) = (x0.max(0), x1.min(w)); if x0 >= x1 { return; }
    let cols: Vec<(i32, [i32; 4])> = (x0..x1).map(|x| { let d = -(y0 + k * (x as f32 - cx)); let i = d.floor(); let f = d - i; let q = [f * (-0.5 + f * (1. - 0.5 * f)), 1. + f * f * (-2.5 + 1.5 * f), f * (0.5 + f * (2. - 1.5 * f)), f * f * (-0.5 + 0.5 * f)].map(|v| (v * 256.).round() as i32); (i as i32, [q[0], 256 - q[0] - q[2] - q[3], q[2], q[3]]) }).collect();
    let (d, s) = (dst.data_mut(), src.data()); let row = (w * 4) as usize;
    for y in r0.max(2)..r1.min(h) { let a = y as usize * row + (x0 * 4) as usize;
        for (j, dp) in d[a..a + ((x1 - x0) * 4) as usize].chunks_exact_mut(4).enumerate() {
            let (iy, q) = &cols[j]; let sy = y + iy; if sy < 1 || sy + 2 >= sh { continue; } let b = sy as usize * row + ((x0 + j as i32) * 4) as usize; let g = |o: usize| u32::from_le_bytes([s[o], s[o + 1], s[o + 2], s[o + 3]]); let p = [g(b - row), g(b), g(b + row), g(b + 2 * row)];
            if (p[0] | p[1] | p[2] | p[3]) >> 24 == 0 { continue; } let ch = |n: u32| -> i32 { (p[0] >> n & 255) as i32 * q[0] + (p[1] >> n & 255) as i32 * q[1] + (p[2] >> n & 255) as i32 * q[2] + (p[3] >> n & 255) as i32 * q[3] + 128 >> 8 };
            let sa = if p[0] & p[1] & p[2] & p[3] >= 0xff000000 { 255 } else { ch(24).clamp(0, 255) }; if sa == 0 { continue; } let ia = 256 - (sa + (sa >> 7)); for n in 0..3 { dp[n] = (ch(n as u32 * 8).clamp(0, sa) + (dp[n] as i32 * ia >> 8)).min(255) as u8; } dp[3] = (sa + (dp[3] as i32 * ia >> 8)).min(255) as u8;
        } }
}
#[inline(always)] fn mixp(a: u32, b: u32, f: u32) -> u32 { let g = 256 - f; ((a & 0xff00ff) * g + (b & 0xff00ff) * f >> 8 & 0xff00ff) | ((a >> 8 & 0xff00ff) * g + (b >> 8 & 0xff00ff) * f & 0xff00ff00) }
/// Chồng ảnh qua phép xoay/co bất kỳ, lấy mẫu song tuyến bằng số nguyên.
pub fn blit_tf(dst: &mut PixmapMut, s: &Spr, t: Transform, alpha: f32) {
    if alpha <= 0.004 { return; } let Some(inv) = t.invert() else { return }; let (sw, sh) = (s.pm.width() as i32, s.pm.height() as i32); let (dw, dh) = (dst.width() as i32, dst.height() as i32);
    let mut q = [(0, 0), (sw, 0), (0, sh), (sw, sh)].map(|(x, y)| Point::from_xy((s.ox + x) as f32, (s.oy + y) as f32)); t.map_points(&mut q);
    let lo = |f: fn(&Point) -> f32| q.iter().map(f).fold(f32::MAX, f32::min).floor() as i32; let hi = |f: fn(&Point) -> f32| q.iter().map(f).fold(f32::MIN, f32::max).ceil() as i32;
    let (x0, x1, y0, y1) = (lo(|p| p.x).max(0), hi(|p| p.x).min(dw), lo(|p| p.y).max(0), hi(|p| p.y).min(dh)); if x0 >= x1 || y0 >= y1 { return; }
    let k = (alpha.min(1.) * 256.) as u32; let src: &[u8] = s.pm.data(); let at = |x: i32, y: i32| -> u32 { if x < 0 || y < 0 || x >= sw || y >= sh { 0 } else { let i = ((y * sw + x) * 4) as usize; u32::from_le_bytes([src[i], src[i + 1], src[i + 2], src[i + 3]]) } };
    let (du, dv) = ((inv.sx * 65536.) as i64, (inv.ky * 65536.) as i64); let d = dst.data_mut();
    for y in y0..y1 {
        let (fx, fy) = (x0 as f32 + 0.5, y as f32 + 0.5); let mut u = ((inv.sx * fx + inv.kx * fy + inv.tx - s.ox as f32 - 0.5) * 65536.) as i64; let mut v = ((inv.ky * fx + inv.sy * fy + inv.ty - s.oy as f32 - 0.5) * 65536.) as i64;
        // chỉ đi qua đoạn thật sự cắt ảnh
        let (mut a, mut b) = (0i64, (x1 - x0) as i64); for (p, dp, lim) in [(u, du, sw), (v, dv, sh)] { let (l, h) = (-65536i64, (lim as i64) << 16); if dp == 0 { if p <= l || p >= h { b = 0; } } else { let (m, n) = ((l - p) / dp, (h - p) / dp); a = a.max(m.min(n)); b = b.min(m.max(n) + 1); } } if a >= b { continue; } u += du * a; v += dv * a;
        let i0 = ((y as i64 * dw as i64 + x0 as i64 + a) * 4) as usize; let n = ((b - a) * 4) as usize;
        for dp in d[i0..i0 + n].chunks_exact_mut(4) {
            let (ix, iy) = ((u >> 16) as i32, (v >> 16) as i32); let (fu, fv) = ((u >> 8 & 255) as u32, (v >> 8 & 255) as u32); u += du; v += dv;
            let (p00, p10, p01, p11) = if ix >= 0 && iy >= 0 && ix + 1 < sw && iy + 1 < sh { let i = ((iy * sw + ix) * 4) as usize; let j = i + (sw * 4) as usize; let g = |i: usize| u32::from_le_bytes([src[i], src[i + 1], src[i + 2], src[i + 3]]); (g(i), g(i + 4), g(j), g(j + 4)) } else { (at(ix, iy), at(ix + 1, iy), at(ix, iy + 1), at(ix + 1, iy + 1)) };
            if p00 | p10 | p01 | p11 == 0 { continue; } let mut sv = mixp(mixp(p00, p10, fu), mixp(p01, p11, fu), fv); if k < 256 { sv = mixp(0, sv, k); } let sa = sv >> 24; if sa == 0 { continue; } let ia = 256 - (sa + (sa >> 7));
            if ia == 0 { dp.copy_from_slice(&sv.to_le_bytes()); continue; } let dv = u32::from_le_bytes([dp[0], dp[1], dp[2], dp[3]]); dp.copy_from_slice(&sv.wrapping_add(((dv & 0xff00ff) * ia >> 8 & 0xff00ff) | ((dv >> 8 & 0xff00ff) * ia & 0xff00ff00)).to_le_bytes());
        }
    }
}

/* ---------- Chữ ---------- */
static F: [&[u8]; 3] = [include_bytes!("../assets/BVP-Medium.ttf"), include_bytes!("../assets/BVP-SemiBold.ttf"), include_bytes!("../assets/BVP-Bold.ttf")];
pub struct Fonts { main: [FontRef<'static>; 3], extra: RefCell<Vec<FontRef<'static>>>, tried: RefCell<bool> }
impl Fonts {
    pub fn new() -> Self { Fonts { main: F.map(|b| FontRef::try_from_slice(b).unwrap()), extra: RefCell::new(vec![]), tried: RefCell::new(false) } }
    /// Chữ Nhật, Hàn, Trung, ký hiệu... chỉ mở font hệ thống khi thật sự gặp.
    fn load_extra(&self) {
        if self.tried.replace(true) { return; }
        let dir = std::env::var("SystemRoot").map(|r| r + "\\Fonts\\").unwrap_or("/usr/share/fonts/".into());
        for f in ["segoeui.ttf", "seguisym.ttf", "msyh.ttc", "YuGothM.ttc", "malgun.ttf", "seguiemj.ttf"] {
            let Ok(file) = std::fs::File::open(format!("{dir}{f}")) else { continue };
            let Ok(m) = (unsafe { memmap2::Mmap::map(&file) }) else { continue };
            let b: &'static [u8] = Box::leak(Box::new(m)); if let Ok(f) = FontRef::try_from_slice_and_index(b, 0) { self.extra.borrow_mut().push(f); }
        }
    }
    fn pick(&self, w: usize, c: char) -> (Option<usize>, GlyphId) {
        let g = self.main[w].glyph_id(c); if g.0 != 0 || c == ' ' || c.is_control() { return (None, g); }
        self.load_extra(); for (i, f) in self.extra.borrow().iter().enumerate() { let g = f.glyph_id(c); if g.0 != 0 { return (Some(i), g); } }
        (None, g)
    }
    fn run(&self, t: &str, w: usize, px: f32, mut f: impl FnMut(&FontRef<'static>, GlyphId, PxScale, f32)) -> f32 {
        let mut x = 0.; let mut prev: Option<GlyphId> = None; let ex = |f: &FontRef<'static>| PxScale::from(px * f.height_unscaled() / f.units_per_em().unwrap_or(1000.));
        for c in t.chars() {
            if c.is_control() || ('\u{fe00}'..='\u{fe0f}').contains(&c) || c == '\u{200b}' { continue; }
            let (e, g) = self.pick(w, c); let b; let font = match e { None => &self.main[w], Some(i) => { b = self.extra.borrow(); &b[i].clone() } };
            let sc = ex(font); let sf = font.as_scaled(sc); if e.is_none() { if let Some(p) = prev { x += sf.kern(p, g); } prev = Some(g); } else { prev = None; }
            let adv = if c.is_ascii_digit() && e.is_none() { ('0'..='9').map(|d| sf.h_advance(font.glyph_id(d))).fold(0., f32::max) } else { sf.h_advance(g) };
            f(font, g, sc, x + (adv - sf.h_advance(g)) / 2.); x += adv;
        }
        x
    }
}
thread_local! { static FONTS: Fonts = Fonts::new(); static ICONS: RefCell<HashMap<(String, u32), Rc<Spr>>> = RefCell::new(HashMap::new()); }
pub fn text_w(t: &str, w: usize, size: f32) -> f32 { FONTS.with(|f| f.run(t, w, size * 4., |_, _, _, _| ())) / 4. }
pub fn elide(t: &str, w: usize, size: f32, max: f32) -> String {
    if text_w(t, w, size) <= max { return t.into(); }
    let mut s: Vec<char> = t.chars().take(200).collect(); while !s.is_empty() { s.pop(); let q: String = s.iter().collect::<String>().trim_end().to_string() + "…"; if text_w(&q, w, size) <= max { return q; } } "…".into()
}

/// Mượn lại cùng một vùng ảnh.
pub fn re<'b>(pm: &'b mut PixmapMut) -> PixmapMut<'b> { let (w, h) = (pm.width(), pm.height()); PixmapMut::from_bytes(pm.data_mut(), w, h).unwrap() }

/// Mặt vẽ theo toạ độ logic. `pm = None` thì chỉ đo, không vẽ.
pub struct Cv<'a> { pub pm: Option<PixmapMut<'a>>, pub s: f32, pub ox: f32, pub oy: f32 }
pub fn rr_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w / 2.).min(h / 2.).max(0.); if r < 0.3 { return Some(PathBuilder::from_rect(Rect::from_xywh(x, y, w, h)?)); }
    let k = r * 0.4477; let mut p = PathBuilder::new(); let (a, b) = (x + w, y + h);
    p.move_to(x + r, y); p.line_to(a - r, y); p.cubic_to(a - k, y, a, y + k, a, y + r); p.line_to(a, b - r); p.cubic_to(a, b - k, a - k, b, a - r, b);
    p.line_to(x + r, b); p.cubic_to(x + k, b, x, b - k, x, b - r); p.line_to(x, y + r); p.cubic_to(x, y + k, x + k, y, x + r, y); p.close(); p.finish()
}
impl<'a> Cv<'a> {
    pub fn new(pm: PixmapMut<'a>, s: f32) -> Self { Cv { pm: Some(pm), s, ox: 0., oy: 0. } }
    pub fn measure() -> Cv<'static> { Cv { pm: None, s: 1., ox: 0., oy: 0. } }
    fn tf(&self) -> Transform { Transform::from_translate(self.ox, self.oy).post_scale(self.s, self.s) }
    pub fn px(&self, x: f32, y: f32) -> (i32, i32) { (((x + self.ox) * self.s).round() as i32, ((y + self.oy) * self.s).round() as i32) }
    pub fn rr(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
        let t = self.tf(); let Some(pm) = &mut self.pm else { return }; if w <= 0. || h <= 0. || c.alpha() <= 0. { return; }
        let mut p = Paint::default(); p.set_color(c); p.anti_alias = true; if let Some(q) = rr_path(x, y, w, h, r) { pm.fill_path(&q, &p, FillRule::Winding, t, None); }
    }
    /// Vệt ngang/dọc nhỏ, không cần bo góc: tô thẳng cho nhanh.
    pub fn dash(&mut self, x: f32, y: f32, w: f32, h: f32, c: Color) {
        let (s, ox, oy) = (self.s, self.ox, self.oy); let Some(pm) = &mut self.pm else { return }; let q = c.premultiply(); let (x0, y0, x1, y1) = ((x + ox) * s, (y + oy) * s, (x + w + ox) * s, (y + h + oy) * s); let (dw, dh) = (pm.width() as i32, pm.height() as i32); let d = pm.data_mut();
        for yy in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(dh) { let cy = (y1.min(yy as f32 + 1.) - y0.max(yy as f32)).clamp(0., 1.); for xx in (x0.floor() as i32).max(0)..(x1.ceil() as i32).min(dw) { let k = cy * (x1.min(xx as f32 + 1.) - x0.max(xx as f32)).clamp(0., 1.); let i = ((yy * dw + xx) * 4) as usize; let ia = 1. - q.alpha() * k; for (j, v) in [q.red(), q.green(), q.blue(), q.alpha()].iter().enumerate() { d[i + j] = (v * k * 255. + d[i + j] as f32 * ia).min(255.) as u8; } } }
    }
    pub fn rr_line(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, lw: f32, c: Color) {
        let t = self.tf(); let Some(pm) = &mut self.pm else { return }; let mut p = Paint::default(); p.set_color(c); p.anti_alias = true;
        if let Some(q) = rr_path(x + lw / 2., y + lw / 2., w - lw, h - lw, r - lw / 2.) { pm.stroke_path(&q, &p, &Stroke { width: lw, ..Default::default() }, t, None); }
    }
    pub fn arc(&mut self, cx: f32, cy: f32, r: f32, frac: f32, lw: f32, c: Color) {
        let t = self.tf(); let Some(pm) = &mut self.pm else { return }; if frac <= 0.001 { return; }
        let mut b = PathBuilder::new(); let n = 64; for i in 0..=n { let a = (i as f32 / n as f32 * frac - 0.25) * std::f32::consts::TAU; let (x, y) = (cx + r * a.cos(), cy + r * a.sin()); if i == 0 { b.move_to(x, y) } else { b.line_to(x, y) } }
        let mut p = Paint::default(); p.set_color(c); p.anti_alias = true; if let Some(q) = b.finish() { pm.stroke_path(&q, &p, &Stroke { width: lw, line_cap: LineCap::Round, ..Default::default() }, t, None); }
    }
    /// `y` là tâm dọc của dòng chữ.
    pub fn text(&mut self, t: &str, x: f32, y: f32, weight: usize, size: f32, c: Color) -> f32 {
        let (s, ox, oy) = (self.s, self.ox, self.oy); let Some(pm) = &mut self.pm else { return text_w(t, weight, size) };
        let (pw, ph) = (pm.width() as i32, pm.height() as i32); let (bx, by) = ((x + ox) * s, ((y + oy + size * 0.355) * s).round()); let q = c.premultiply().to_color_u8(); let q = [q.red() as f32, q.green() as f32, q.blue() as f32, q.alpha() as f32]; let d = pm.data_mut();
        FONTS.with(|f| f.run(t, weight, size * s, |font, g, sc, gx| {
            let Some(o) = font.outline_glyph(g.with_scale_and_position(sc, ab_glyph::point(bx + gx, by))) else { return }; let b = o.px_bounds();
            o.draw(|u, v, a| {
                let (xx, yy) = (b.min.x as i32 + u as i32, b.min.y as i32 + v as i32); if xx < 0 || yy < 0 || xx >= pw || yy >= ph { return; }
                let a = a.min(1.).powf(0.85); let i = ((yy * pw + xx) * 4) as usize; let ia = 1. - q[3] / 255. * a; for k in 0..4 { d[i + k] = (q[k] * a + d[i + k] as f32 * ia).min(255.) as u8; }
            });
        })) / s
    }
    pub fn text_c(&mut self, t: &str, cx: f32, y: f32, w: usize, size: f32, c: Color) { self.text(t, cx - text_w(t, w, size) / 2., y, w, size, c); }
    /// Biểu tượng SVG, vẽ một lần rồi nhớ lại.
    pub fn icon(&mut self, frag: &str, x: f32, y: f32, scale: f32, alpha: f32) {
        let k = self.s * scale; let (px, py) = self.px(x, y); let Some(pm) = &mut self.pm else { return };
        let key = (frag.to_string(), (k * 100.) as u32);
        let Some(sp) = ICONS.with(|m| { let mut m = m.borrow_mut(); if m.len() > 160 { m.clear(); } if let Some(v) = m.get(&key) { return Some(v.clone()); } let v = Rc::new(svg(frag, k)?); m.insert(key, v.clone()); Some(v) }) else { return };
        blit(pm, &sp.pm, px + sp.ox, py + sp.oy, alpha);
    }
    /// Ảnh co giãn vào ô vuông `size`, tuỳ chọn bo tròn.
    pub fn image(&mut self, im: &Pixmap, x: f32, y: f32, size: f32, round: f32, alpha: f32) {
        let t = self.tf(); let Some(pm) = &mut self.pm else { return }; let k = size / im.width().max(im.height()) as f32;
        let m = Transform::from_scale(k, k).post_translate(x + (size - im.width() as f32 * k) / 2., y + (size - im.height() as f32 * k) / 2.);
        let sh = Pattern::new(im.as_ref(), SpreadMode::Pad, FilterQuality::Bicubic, alpha, m); let p = Paint { shader: sh, anti_alias: true, ..Default::default() };
        if let Some(q) = rr_path(x, y, size, size, round) { pm.fill_path(&q, &p, FillRule::Winding, t, None); }
    }
}
/// Thu nhỏ ảnh lớn thành cạnh `n` px (trung bình vùng) để giữ nét và đỡ RAM.
pub fn shrink(im: &Pixmap, n: u32) -> Pixmap {
    let (w, h) = (im.width(), im.height()); if w <= n && h <= n { return im.clone(); }
    let k = w.max(h) as f32 / n as f32; let (nw, nh) = (((w as f32 / k) as u32).max(1), ((h as f32 / k) as u32).max(1)); let mut o = Pixmap::new(nw, nh).unwrap(); let s = im.data(); let d = o.data_mut();
    for y in 0..nh { for x in 0..nw {
        let (x0, x1, y0, y1) = ((x as f32 * k) as u32, (((x + 1) as f32 * k).ceil() as u32).min(w), (y as f32 * k) as u32, (((y + 1) as f32 * k).ceil() as u32).min(h)); let mut a = [0u32; 4]; let mut c = 0;
        for yy in y0..y1 { for xx in x0..x1 { let i = ((yy * w + xx) * 4) as usize; for q in 0..4 { a[q] += s[i + q] as u32; } c += 1; } }
        let i = ((y * nw + x) * 4) as usize; for q in 0..4 { d[i + q] = (a[q] / c.max(1)) as u8; }
    } }
    o
}
