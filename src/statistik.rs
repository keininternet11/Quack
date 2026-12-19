//! Zählt, wie oft gequakt wurde (gespeichert in %APPDATA%\Quack\statistik.txt).

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::einstellungen;

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Statistik {
    pub gesamt: u64,
    /// Datum (JJJJ-MM-TT), zu dem `heute` gehört
    pub tag: String,
    pub heute: u64,
    pub seit: String,
    pub tasten: BTreeMap<String, u64>,
    pub sounds: BTreeMap<String, u64>,
}

pub fn pfad() -> PathBuf {
    einstellungen::ordner().join("statistik.txt")
}

impl Statistik {
    pub fn laden() -> Statistik {
        let mut s = Statistik { seit: heute_text(), ..Default::default() };
        let Ok(text) = std::fs::read_to_string(pfad()) else { return s };
        for zeile in text.lines() {
            let Some((k, v)) = zeile.split_once(':') else { continue };
            let v = v.trim();
            match k.trim() {
                "gesamt" => s.gesamt = v.parse().unwrap_or(0),
                "tag" => s.tag = v.to_string(),
                "heute" => s.heute = v.parse().unwrap_or(0),
                "seit" => s.seit = v.to_string(),
                "taste" | "sound" => {
                    if let Some((name, n)) = v.rsplit_once(' ') {
                        let ziel = if k.trim() == "taste" { &mut s.tasten } else { &mut s.sounds };
                        ziel.insert(name.trim().to_string(), n.parse().unwrap_or(0));
                    }
                }
                _ => {}
            }
        }
        s
    }

    pub fn speichern(&self) {
        let mut t = String::from("# Quack-Statistik\n");
        t += &format!("gesamt: {}\ntag: {}\nheute: {}\nseit: {}\n", self.gesamt, self.tag, self.heute, self.seit);
        for (k, n) in &self.tasten {
            t += &format!("taste: {k} {n}\n");
        }
        for (k, n) in &self.sounds {
            t += &format!("sound: {} {n}\n", k.replace('\n', " "));
        }
        let _ = std::fs::create_dir_all(einstellungen::ordner());
        let _ = std::fs::write(pfad(), t);
    }

    pub fn zaehlen(&mut self, taste: &str, sound: &str) {
        let heute = heute_text();
        if self.tag != heute {
            self.tag = heute;
            self.heute = 0;
        }
        self.gesamt += 1;
        self.heute += 1;
        *self.tasten.entry(taste.to_string()).or_default() += 1;
        *self.sounds.entry(sound.to_string()).or_default() += 1;
    }

    /// Quaks von heute (0, wenn das gespeicherte Datum nicht heute ist).
    pub fn heute_aktuell(&self) -> u64 {
        if self.tag == heute_text() { self.heute } else { 0 }
    }

    pub fn zuruecksetzen() {
        Statistik { seit: heute_text(), tag: heute_text(), ..Default::default() }.speichern();
    }
}

/// Heutiges Datum als "JJJJ-MM-TT" in der Zeitzone des PCs (Linux: UTC).
pub fn heute_text() -> String {
    let jetzt = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let tage = (jetzt + zeitzone_sekunden()).div_euclid(86_400);
    let (j, m, t) = datum_aus_tagen(tage);
    format!("{j:04}-{m:02}-{t:02}")
}

/// Tage seit 1970-01-01 -> (Jahr, Monat, Tag)  (Algorithmus von Howard Hinnant)
fn datum_aus_tagen(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(windows)]
fn zeitzone_sekunden() -> i64 {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetTimeZoneInformation(info: *mut u8) -> u32;
    }
    // TIME_ZONE_INFORMATION: Bias@0, StandardBias@84, DaylightBias@168 (je i32), 172 Bytes
    let mut buf = [0u8; 172];
    let art = unsafe { GetTimeZoneInformation(buf.as_mut_ptr()) };
    let lies = |o: usize| i32::from_le_bytes([buf[o], buf[o + 1], buf[o + 2], buf[o + 3]]) as i64;
    let bias = match art {
        1 => lies(0) + lies(84),
        2 => lies(0) + lies(168),
        0 => lies(0),
        _ => 0,
    };
    -bias * 60
}

/// Linux: Zeitverschiebung über `date +%z` (z. B. "+0100"), einmal gemerkt.
#[cfg(not(windows))]
fn zeitzone_sekunden() -> i64 {
    static WERT: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *WERT.get_or_init(|| {
        let text = std::process::Command::new("date")
            .arg("+%z")
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default();
        zeitzone_aus_text(&text)
    })
}

#[cfg_attr(windows, allow(dead_code))]
fn zeitzone_aus_text(t: &str) -> i64 {
    let (vorzeichen, rest) = match t.chars().next() {
        Some('+') => (1, &t[1..]),
        Some('-') => (-1, &t[1..]),
        _ => return 0,
    };
    if rest.len() != 4 || !rest.chars().all(|c| c.is_ascii_digit()) {
        return 0;
    }
    let h: i64 = rest[..2].parse().unwrap_or(0);
    let m: i64 = rest[2..].parse().unwrap_or(0);
    vorzeichen * (h * 3600 + m * 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zeitzone_lesen() {
        assert_eq!(zeitzone_aus_text("+0100"), 3600);
        assert_eq!(zeitzone_aus_text("-0530"), -(5 * 3600 + 30 * 60));
        assert_eq!(zeitzone_aus_text("quatsch"), 0);
    }

    #[test]
    fn datum_stimmt() {
        assert_eq!(datum_aus_tagen(0), (1970, 1, 1));
        assert_eq!(datum_aus_tagen(20_424), (2025, 12, 2));
        assert_eq!(datum_aus_tagen(11_016), (2000, 2, 29));
    }
}
