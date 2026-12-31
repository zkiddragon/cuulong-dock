//! Âm lịch Việt Nam (thuật toán Hồ Ngọc Đức, GMT+7).
use std::f64::consts::PI;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lunar { pub d: i32, pub m: i32, pub y: i32, pub leap: bool }

pub fn jd(d: i32, m: i32, y: i32) -> i32 {
    let a = (14 - m) / 12; let y = y + 4800 - a; let m = m + 12 * a - 3;
    d + (153 * m + 2) / 5 + 365 * y + y / 4 - y / 100 + y / 400 - 32045
}
/// Ngày dương từ số ngày Julius.
pub fn from_jd(j: i32) -> (i32, i32, i32) {
    let a = j + 32044; let b = (4 * a + 3) / 146097; let c = a - b * 146097 / 4;
    let d = (4 * c + 3) / 1461; let e = c - 1461 * d / 4; let m = (5 * e + 2) / 153;
    (e - (153 * m + 2) / 5 + 1, m + 3 - 12 * (m / 10), b * 100 + d - 4800 + m / 10)
}
/// 0 = Chủ nhật.
pub fn weekday(j: i32) -> i32 { (j + 1).rem_euclid(7) }
fn new_moon(k: i32) -> i32 {
    let k = k as f64; let t = k / 1236.85; let (t2, t3) = (t * t, t * t * t); let s = |x: f64| (x * PI / 180.).sin();
    let j = 2415020.75933 + 29.53058868 * k + 0.0001178 * t2 - 0.000000155 * t3 + 0.00033 * s(166.56 + 132.87 * t - 0.009173 * t2);
    let m = 359.2242 + 29.10535608 * k - 0.0000333 * t2 - 0.00000347 * t3;
    let n = 306.0253 + 385.81691806 * k + 0.0107306 * t2 + 0.00001236 * t3;
    let f = 21.2964 + 390.67050646 * k - 0.0016528 * t2 - 0.00000239 * t3;
    let c = (0.1734 - 0.000393 * t) * s(m) + 0.0021 * s(2. * m) - 0.4068 * s(n) + 0.0161 * s(2. * n) - 0.0004 * s(3. * n) + 0.0104 * s(2. * f)
        - 0.0051 * s(m + n) - 0.0074 * s(m - n) + 0.0004 * s(2. * f + m) - 0.0004 * s(2. * f - m) - 0.0006 * s(2. * f + n) + 0.001 * s(2. * f - n) + 0.0005 * s(2. * n + m);
    let dt = if t < -11. { 0.001 + 0.000839 * t + 0.0002261 * t2 - 0.00000845 * t3 - 0.000000081 * t * t3 } else { -0.000278 + 0.000265 * t + 0.000262 * t2 };
    (j + c - dt + 0.5 + 7. / 24.).floor() as i32
}
fn sun(n: i32) -> i32 {
    let t = (n as f64 - 2451545.5 - 7. / 24.) / 36525.; let r = PI / 180.; let m = 357.5291 + 35999.0503 * t - 0.0001559 * t * t;
    let l = 280.46645 + 36000.76983 * t + 0.0003032 * t * t + (1.9146 - 0.004817 * t) * (r * m).sin() + 0.019993 * (2. * r * m).sin() + 0.00029 * (3. * r * m).sin();
    (l.rem_euclid(360.) / 30.).floor() as i32
}
fn month11(y: i32) -> i32 { let k = ((jd(31, 12, y) - 2415021) as f64 / 29.530588853) as i32; let n = new_moon(k); if sun(n) >= 9 { new_moon(k - 1) } else { n } }
pub fn lunar(d: i32, m: i32, y: i32) -> Lunar {
    let n = jd(d, m, y); let k = ((n as f64 - 2415021.076998695) / 29.530588853) as i32;
    let mut s = new_moon(k + 1); if s > n { s = new_moon(k); }
    let (mut a, mut b) = (month11(y), month11(y)); let mut ly;
    if a >= s { ly = y; a = month11(y - 1); } else { ly = y + 1; b = month11(y + 1); }
    let diff = (s - a) / 29; let mut mo = diff + 11; let mut leap = false;
    if b - a > 365 {
        let kk = ((a as f64 - 2415021.076998695) / 29.530588853 + 0.5) as i32; let mut i = 1; let mut arc = sun(new_moon(kk + 1));
        loop { let last = arc; i += 1; arc = sun(new_moon(kk + i)); if arc == last || i >= 14 { break; } }
        let off = i - 1; if diff >= off { mo = diff + 10; leap = diff == off; }
    }
    if mo > 12 { mo -= 12; } if mo >= 11 && diff < 4 { ly -= 1; }
    Lunar { d: n - s + 1, m: mo, y: ly, leap }
}
pub fn canchi(y: i32) -> String {
    let c = ["Giáp", "Ất", "Bính", "Đinh", "Mậu", "Kỷ", "Canh", "Tân", "Nhâm", "Quý"]; let i = ["Tý", "Sửu", "Dần", "Mão", "Thìn", "Tỵ", "Ngọ", "Mùi", "Thân", "Dậu", "Tuất", "Hợi"];
    format!("{} {}", c[((y + 6) % 10) as usize], i[((y + 8) % 12) as usize])
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn tet() {
        for (d, m, y, ld, lm) in [(17, 2, 2026, 1, 1), (6, 2, 2027, 1, 1), (29, 1, 2025, 1, 1), (26, 1, 2028, 1, 1), (31, 12, 2026, 23, 11)] { let l = lunar(d, m, y); assert_eq!((l.d, l.m), (ld, lm)); }
        assert!(lunar(25, 7, 2025).leap); assert_eq!(from_jd(jd(29, 2, 2028)), (29, 2, 2028)); assert_eq!(weekday(jd(31, 12, 2026)), 4); assert_eq!(canchi(2026), "Bính Ngọ");
    }
}
