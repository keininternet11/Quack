//! Einstellungen in %APPDATA%\Quack\tasten.txt (Linux: ~/.config/Quack/tasten.txt)
//!
//! Format (ältere Dateien mit nur der ersten Zeile funktionieren weiter):
//!   q space                 <- Tasten für Sound 1 (oder --all)
//!   sound2: backspace       <- Tasten für Sound 2
//!   lautstaerke: 80         <- 0 bis 100
//!   name1: ente.mp3         <- Name des eigenen Sounds (nur zur Anzeige)
//!   name2: clip.wav

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::SystemTime;

use crate::tastatur::normalisieren;

pub const STANDARD_TASTEN: &[&str] = &["q", "space"];
pub const STANDARD_TASTEN2: &[&str] = &["backspace"];

#[derive(Clone, PartialEq, Debug)]
pub struct Einstellungen {
    pub alle: bool,
    pub tasten: HashSet<String>,
    pub tasten2: HashSet<String>,
    /// 0.0 bis 1.0
    pub lautstaerke: f32,
    pub name1: Option<String>,
    pub name2: Option<String>,
}

pub fn liste(set: &HashSet<String>, trenner: &str) -> String {
    let mut v: Vec<_> = set.iter().cloned().collect();
    v.sort();
    v.join(trenner)
}

impl Einstellungen {
    pub fn standard() -> Self {
        Einstellungen {
            alle: false,
            tasten: STANDARD_TASTEN.iter().map(|t| normalisieren(t)).collect(),
            tasten2: STANDARD_TASTEN2.iter().map(|t| normalisieren(t)).collect(),
            lautstaerke: 0.8,
            name1: None,
            name2: None,
        }
    }

    pub fn als_text(&self) -> String {
        let zeile1 = if self.alle { "--all".to_string() } else { liste(&self.tasten, " ") };
        let mut t = format!(
            "{zeile1}\nsound2: {}\nlautstaerke: {}\n",
            liste(&self.tasten2, " "),
            (self.lautstaerke * 100.0).round() as i32
        );
        if let Some(n) = &self.name1 {
            t += &format!("name1: {n}\n");
        }
        if let Some(n) = &self.name2 {
            t += &format!("name2: {n}\n");
        }
        t
    }

    /// Welcher Sound gehört zu dieser Taste? 0 = keiner
    pub fn sound_fuer(&self, taste: &str) -> u8 {
        if self.tasten2.contains(taste) {
            2
        } else if self.alle || self.tasten.contains(taste) {
            1
        } else {
            0
        }
    }

    /// Gibt einer Taste einen Sound (1 oder 2) – sie verliert dabei den anderen.
    pub fn zuweisen(&mut self, taste: &str, sound: u8) {
        if sound == 2 {
            self.tasten.remove(taste);
            self.tasten2.insert(taste.to_string());
        } else {
            self.tasten2.remove(taste);
            self.tasten.insert(taste.to_string());
        }
    }

    pub fn beschreibung1(&self) -> String {
        if self.alle {
            if self.tasten2.is_empty() { "jede Taste".into() } else { "jede andere Taste".into() }
        } else if self.tasten.is_empty() {
            "(keine)".into()
        } else {
            liste(&self.tasten, ", ")
        }
    }

    pub fn beschreibung2(&self) -> String {
        if self.tasten2.is_empty() { "(keine)".into() } else { liste(&self.tasten2, ", ") }
    }
}

pub fn ordner() -> PathBuf {
    #[cfg(windows)]
    let basis = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let basis = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    basis.unwrap_or_else(|| PathBuf::from(".")).join("Quack")
}

pub fn pfad() -> PathBuf {
    ordner().join("tasten.txt")
}

pub fn laden() -> Option<Einstellungen> {
    let text = std::fs::read_to_string(pfad()).ok()?;
    let mut e = Einstellungen {
        alle: false,
        tasten: HashSet::new(),
        tasten2: HashSet::new(),
        lautstaerke: 0.8,
        name1: None,
        name2: None,
    };
    let mut hat_sound2_zeile = false;
    for zeile in text.lines() {
        let zeile = zeile.trim();
        let klein = zeile.to_lowercase();
        let wert = |praefix: &str| zeile[praefix.len()..].trim().to_string();
        if klein.starts_with("sound2:") {
            hat_sound2_zeile = true;
            for w in wert("sound2:").split_whitespace() {
                e.tasten2.insert(normalisieren(w));
            }
        } else if klein.starts_with("lautstaerke:") {
            if let Ok(v) = wert("lautstaerke:").parse::<f32>() {
                e.lautstaerke = (v / 100.0).clamp(0.0, 1.0);
            }
        } else if klein.starts_with("name1:") {
            e.name1 = Some(wert("name1:")).filter(|s| !s.is_empty());
        } else if klein.starts_with("name2:") {
            e.name2 = Some(wert("name2:")).filter(|s| !s.is_empty());
        } else {
            for w in zeile.split_whitespace() {
                if w == "--all" {
                    e.alle = true;
                } else {
                    e.tasten.insert(normalisieren(w));
                }
            }
        }
    }
    // Ältere Datei ohne "sound2:"-Zeile -> Standard für Sound 2 (Backspace)
    if !hat_sound2_zeile {
        e.tasten2 = STANDARD_TASTEN2
            .iter()
            .map(|t| normalisieren(t))
            .filter(|t| !e.tasten.contains(t))
            .collect();
    }
    Some(e)
}

pub fn speichern(e: &Einstellungen) -> std::io::Result<()> {
    std::fs::create_dir_all(ordner())?;
    std::fs::write(pfad(), e.als_text())
}

pub fn zeit() -> Option<SystemTime> {
    std::fs::metadata(pfad()).and_then(|m| m.modified()).ok()
}
