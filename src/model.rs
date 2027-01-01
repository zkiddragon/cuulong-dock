use resvg::tiny_skia::Pixmap;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, rc::Rc};

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Pin { pub key: String, pub name: String, pub launch: String, pub icon: String, #[serde(skip_serializing_if = "String::is_empty")] pub aumid: String, #[serde(skip_serializing_if = "String::is_empty")] pub dir: String, #[serde(skip_serializing_if = "String::is_empty")] pub exe: String }
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct City { pub name: String, pub lat: f64, pub lon: f64 }
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Cfg { pub v: u32, pub theme: String, pub daily: bool, pub size: String, pub motion: String, pub scene: bool, pub light: String, pub rain: bool, pub replace: bool, pub reserve: bool, pub hide: bool, pub snd: bool, pub snd_vol: i32, pub autostart: bool, pub minutes: u32, pub profs: usize, pub wall: bool, pub wall_old: String, pub prof_order: Vec<String>, pub city: City, pub pins: BTreeMap<String, Pin>, pub islands: Vec<Vec<String>> }
impl Default for Cfg {
    fn default() -> Self { Cfg { v: 6, theme: "chonoi".into(), daily: false, size: "m".into(), motion: "full".into(), scene: true, light: "auto".into(), rain: true, replace: true, reserve: true, hide: false, snd: false, snd_vol: 45, autostart: false, minutes: 25, profs: 6, wall: false, wall_old: String::new(), prof_order: vec![], city: City { name: "Cần Thơ".into(), lat: 10.03, lon: 105.78 }, pins: BTreeMap::new(), islands: vec![] } }
}
impl Cfg {
    /// Đảo app chính, đảo profile Chrome, đảo nhạc.
    pub fn first(pins: Vec<Pin>, chrome: bool) -> Cfg {
        let mut c = Cfg::default(); let mut a = vec!["start".to_string(), "taskview".into()];
        for p in pins { if chrome && p.key.ends_with("\\chrome.exe") { continue; } a.push(format!("app:{}", p.key)); c.pins.insert(p.key.clone(), p); }
        a.extend(["running".into(), "trash".into()]); c.islands.push(a); if chrome { c.islands.push(vec!["chrome".into()]); }
        c.islands.push(["music", "volume", "weather", "clock", "amb", "tray", "quick"].map(String::from).to_vec()); c
    }
    /// v3: dock thay hẳn taskbar gốc. v4: nút mở khay hệ thống. v5: nút xem tất cả cửa sổ.
    pub fn upgrade(&mut self) -> bool {
        if self.v >= 6 { return false; } if self.v < 3 { self.replace = true; } self.v = 6; self.snd = true;
        // Bản trước tìm "Long An" ra một xã trùng tên ở tỉnh khác
        if let Some(c) = crate::places::find(&self.city.name) { self.city = c; }
        if !self.islands.iter().flatten().any(|i| i == "amb") { let n = self.islands.iter().position(|a| a.iter().any(|i| i == "volume")).unwrap_or(self.islands.len().saturating_sub(1)); if let Some(a) = self.islands.get_mut(n) { let at = a.iter().position(|i| i == "volume").map_or(a.len(), |i| i + 1); a.insert(at, "amb".into()); } }
        if !self.islands.iter().flatten().any(|i| i == "taskview") { if let Some(a) = self.islands.iter_mut().find(|a| a.iter().any(|i| i == "start")) { let at = a.iter().position(|i| i == "start").unwrap() + 1; a.insert(at, "taskview".into()); } }
        if !self.islands.iter().flatten().any(|i| i == "tray") { let n = self.islands.iter().position(|a| a.iter().any(|i| i == "quick")).unwrap_or(self.islands.len().saturating_sub(1)); if let Some(a) = self.islands.get_mut(n) { let at = a.iter().position(|i| i == "quick").unwrap_or(a.len()); a.insert(at, "tray".into()); } } true
    }
    pub fn clean(&mut self) {
        self.islands.truncate(4); while self.islands.len() < 2 { self.islands.push(vec![]); }
        let mut seen = std::collections::HashSet::new(); let pins = &self.pins;
        for a in &mut self.islands { a.retain(|i| (FEATS.iter().any(|f| f.0 == i) || i.strip_prefix("app:").map_or(false, |k| pins.contains_key(k))) && seen.insert(i.clone())); }
        self.minutes = self.minutes.clamp(1, 180);
    }
}
pub const FEATS: [(&str, &str); 16] = [("start", "Nút Start"), ("taskview", "Xem tất cả cửa sổ"), ("running", "App đang mở (chưa ghim)"), ("chrome", "Các profile Chrome"), ("music", "Nhạc đang phát"), ("volume", "Âm lượng"), ("amb", "Tiếng sông nước"), ("clock", "Giờ, ngày, âm lịch"), ("weather", "Thời tiết"), ("timer", "Hẹn giờ tập trung"), ("stats", "CPU và RAM"), ("tray", "App chạy ẩn (Zalo, Unikey…)"), ("quick", "Wi-Fi, pin, cài đặt nhanh"), ("notify", "Thông báo Windows"), ("desktop", "Hiện màn hình chính"), ("trash", "Thùng rác")];

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Win { pub h: isize, pub title: String, pub prof: String }
#[derive(Clone, Debug, PartialEq, Default)]
pub struct App { pub key: String, pub path: String, pub aumid: String, pub name: String, pub active: isize, pub wins: Vec<Win>, pub icon: String, pub cmd: String }
#[derive(Clone)]
pub struct Profile { pub dir: String, pub name: String, pub pic: Option<Rc<Pixmap>> }
#[derive(Clone)]
pub struct Media { pub title: String, pub artist: String, pub playing: bool, pub art: Option<Rc<Pixmap>> }
#[derive(Clone, Debug, Default)]
pub struct Weather { pub city: String, pub temp: f64, pub feels: f64, pub hum: i64, pub code: i64, pub day: bool, pub cloud: i64, pub at: String, pub days: Vec<(String, i64, f64, f64, i64)> }
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Now { pub h: i32, pub mi: i32, pub d: i32, pub m: i32, pub y: i32 }

pub fn parse_weather(city: &str, s: &str) -> Option<Weather> {
    let v: serde_json::Value = serde_json::from_str(s).ok()?; let c = &v["current"]; let d = &v["daily"];
    let days = d["time"].as_array()?.iter().enumerate().map(|(i, t)| {
        let p: Vec<i32> = t.as_str().unwrap_or("").split('-').filter_map(|x| x.parse().ok()).collect(); let w = if p.len() == 3 { crate::lunar::weekday(crate::lunar::jd(p[2], p[1], p[0])) } else { 0 };
        (if i == 0 { "Hôm nay".into() } else { DOW[w as usize].to_string() }, d["weather_code"][i].as_i64().unwrap_or(0), d["temperature_2m_min"][i].as_f64().unwrap_or(0.), d["temperature_2m_max"][i].as_f64().unwrap_or(0.), d["precipitation_probability_max"][i].as_i64().unwrap_or(0))
    }).collect();
    let cloud = c["cloud_cover"].as_i64().unwrap_or(-1);
    Some(Weather { city: city.into(), temp: c["temperature_2m"].as_f64()?, feels: c["apparent_temperature"].as_f64().unwrap_or(0.), hum: c["relative_humidity_2m"].as_i64().unwrap_or(0), code: sane(c["weather_code"].as_i64()?, c["precipitation"].as_f64(), cloud), cloud, at: c["time"].as_str().and_then(|t| t.split('T').nth(1)).unwrap_or("").into(), day: c["is_day"].as_i64() == Some(1), days })
}
/// Mô hình thời tiết hay báo "mưa phùn" khi chỉ có chút hơi ẩm, không đủ ướt đất. Mưa dưới ngưỡng thấy được thì tả theo mây.
pub fn sane(code: i64, mm: Option<f64>, cloud: i64) -> i64 {
    let Some(mm) = mm else { return code }; let low = match code { 51 | 53 | 55 => 0.3, 61 | 80 => 0.15, _ => return code }; if mm >= low { return code; }
    match cloud { i64::MIN..=-1 => 3, 0..=15 => 0, 16..=70 => 2, _ => 3 }
}
pub const DOW: [&str; 7] = ["CN", "T2", "T3", "T4", "T5", "T6", "T7"];
/// `Local State` của Chrome → (thư mục, tên hiển thị). Tên ưu tiên tên người dùng tự đặt.
pub fn parse_profiles(s: &str) -> Vec<(String, String)> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(s) else { return vec![] }; let Some(m) = v["profile"]["info_cache"].as_object() else { return vec![] };
    let order: Vec<&str> = v["profile"]["profiles_order"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
    let mut r: Vec<(String, String)> = m.iter().filter(|(_, p)| p["is_ephemeral"] != true).map(|(k, p)| { let n = p["name"].as_str().filter(|n| !n.is_empty()).unwrap_or(k); (k.clone(), n.to_string()) }).collect();
    r.sort_by_key(|(k, _)| (order.iter().position(|o| o == k).unwrap_or(999), k != "Default", k.len(), k.clone())); r
}
/// Cửa sổ Chrome thuộc profile nào, suy từ AppUserModelID mà Chrome gắn cho từng cửa sổ.
pub fn profile_of(aumid: &str, dirs: &[String]) -> String {
    if aumid.contains("_crx_") { return String::new(); }
    let id = |d: &str| d.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>();
    dirs.iter().find(|d| aumid.ends_with(&format!(".UserData.{}", id(d)))).or_else(|| if aumid.contains(".UserData.") { None } else { dirs.iter().find(|d| *d == "Default") }).cloned().unwrap_or_default()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn nang_cap() { let mut c = Cfg { v: 3, replace: false, islands: vec![vec!["start".into()], vec!["clock".into(), "quick".into()]], ..Default::default() }; assert!(c.upgrade()); assert!(!c.replace); assert_eq!(c.islands[1], ["clock", "tray", "quick", "amb"]); assert_eq!(c.islands[0], ["start", "taskview"]); assert!(!c.upgrade()); }
    #[test] fn mua_phun() { assert_eq!(sane(51, Some(0.1), 40), 2); assert_eq!(sane(51, Some(0.1), 95), 3); assert_eq!(sane(51, Some(0.6), 95), 51); assert_eq!(sane(63, Some(0.), 95), 63); assert_eq!(sane(95, Some(0.), 9), 95); let c = crate::places::find("long an").unwrap(); assert!((c.lat - 10.54).abs() < 0.02 && (c.lon - 106.41).abs() < 0.02); assert_eq!(crate::places::find("TP Hồ Chí Minh").unwrap().name, "TP Hồ Chí Minh"); assert!(crate::places::find("Paris").is_none()); }
    #[test] fn chrome() {
        let p = parse_profiles(r#"{"profile":{"info_cache":{"Profile 10":{"name":"Shop"},"Default":{"name":"Chính"},"Profile 2":{"name":"Việc"}}}}"#);
        assert_eq!(p.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["Default", "Profile 2", "Profile 10"]); let d: Vec<String> = p.iter().map(|x| x.0.clone()).collect();
        assert_eq!(profile_of("Chrome.UserData.Profile2", &d), "Profile 2"); assert_eq!(profile_of("Chrome.UserData.Profile10", &d), "Profile 10"); assert_eq!(profile_of("Chrome", &d), "Default"); assert_eq!(profile_of("Chrome._crx_abc", &d), "");
    }
}
