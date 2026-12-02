//! Einstellungen in %APPDATA%\Quack\tasten.txt (Linux: ~/.config/Quack/tasten.txt)
//!
//! Format ab Version 3 – beliebig viele Sounds:
//!   lautstaerke: 80
//!
//!   [sound]
//!   name: Ente
//!   quelle: eingebaut:ente        (oder: datei:sounds/meinsound.mp3)
//!   tasten: q space
//!   alle: nein                    (ja = bei allen Tasten ohne eigenen Sound)
//!
//! Ältere Dateien (Version 1/2) werden beim Laden automatisch umgewandelt.

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::SystemTime;

use crate::tastatur::normalisieren;

/// Eingebaute Sounds, die immer zur Verfügung stehen.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Eingebaut {
    Ente,
    Clip,
    Synth,
}

impl Eingebaut {
    pub const ALLE: [Eingebaut; 3] = [Eingebaut::Ente, Eingebaut::Clip, Eingebaut::Synth];

    pub fn id(self) -> &'static str {
        match self {
            Eingebaut::Ente => "ente",
            Eingebaut::Clip => "clip",
            Eingebaut::Synth => "synth",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Eingebaut::Ente => "Ente",
            Eingebaut::Clip => "Kann es sein …",
            Eingebaut::Synth => "Synth-Quak",
        }
    }
    fn aus_id(id: &str) -> Option<Eingebaut> {
        Eingebaut::ALLE.into_iter().find(|e| e.id() == id)
    }
}

/// Woher ein Sound kommt.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Quelle {
    Eingebaut(Eingebaut),
    /// Datei im Einstellungsordner (relativer Pfad, z. B. "sounds/ding.mp3")
    Datei(String),
    /// Absoluter Pfad (nur Kommandozeile, wird nicht gespeichert)
    Pfad(String),
}

impl Quelle {
    fn als_text(&self) -> String {
        match self {
            Quelle::Eingebaut(e) => format!("eingebaut:{}", e.id()),
            Quelle::Datei(d) => format!("datei:{d}"),
            Quelle::Pfad(p) => format!("datei:{p}"),
        }
    }
    fn aus_text(t: &str) -> Quelle {
        if let Some(id) = t.strip_prefix("eingebaut:") {
            if let Some(e) = Eingebaut::aus_id(id.trim()) {
                return Quelle::Eingebaut(e);
            }
        }
        if let Some(d) = t.strip_prefix("datei:") {
            return Quelle::Datei(d.trim().to_string());
        }
        Quelle::Eingebaut(Eingebaut::Ente)
    }
    /// Vollständiger Pfad einer Datei-Quelle.
    pub fn pfad(&self) -> Option<PathBuf> {
        match self {
            Quelle::Datei(d) => Some(ordner().join(d)),
            Quelle::Pfad(p) => Some(PathBuf::from(p)),
            Quelle::Eingebaut(_) => None,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct SoundEintrag {
    pub name: String,
    pub quelle: Quelle,
    pub tasten: HashSet<String>,
    /// Kommt bei allen Tasten, die keinen eigenen Sound haben.
    pub alle: bool,
}

impl SoundEintrag {
    pub fn neu(name: impl Into<String>, quelle: Quelle) -> Self {
        SoundEintrag { name: name.into(), quelle, tasten: HashSet::new(), alle: false }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Einstellungen {
    pub sounds: Vec<SoundEintrag>,
    /// 0.0 bis 1.0
    pub lautstaerke: f32,
}

pub fn liste(set: &HashSet<String>, trenner: &str) -> String {
    let mut v: Vec<_> = set.iter().cloned().collect();
    v.sort();
    v.join(trenner)
}

fn tasten(namen: &[&str]) -> HashSet<String> {
    namen.iter().map(|t| normalisieren(t)).collect()
}

impl Einstellungen {
    pub fn standard() -> Self {
        let mut ente = SoundEintrag::neu("Ente", Quelle::Eingebaut(Eingebaut::Ente));
        ente.tasten = tasten(&["q", "space"]);
        let mut clip = SoundEintrag::neu(Eingebaut::Clip.name(), Quelle::Eingebaut(Eingebaut::Clip));
        clip.tasten = tasten(&["backspace"]);
        Einstellungen { sounds: vec![ente, clip], lautstaerke: 0.8 }
    }

    pub fn als_text(&self) -> String {
        let mut t = String::from("# Quack-Einstellungen\n");
        t += &format!("lautstaerke: {}\n", (self.lautstaerke * 100.0).round() as i32);
        for s in &self.sounds {
            t += "\n[sound]\n";
            t += &format!("name: {}\n", s.name.replace('\n', " "));
            t += &format!("quelle: {}\n", s.quelle.als_text());
            t += &format!("tasten: {}\n", liste(&s.tasten, " "));
            t += &format!("alle: {}\n", if s.alle { "ja" } else { "nein" });
        }
        t
    }

    /// Welcher Sound gehört zu dieser Taste? (Index in `sounds`)
    pub fn sound_fuer(&self, taste: &str) -> Option<usize> {
        self.sounds
            .iter()
            .position(|s| s.tasten.contains(taste))
            .or_else(|| self.sounds.iter().position(|s| s.alle))
    }

    /// Gibt einer Taste einen Sound – alle anderen Sounds verlieren sie.
    pub fn zuweisen(&mut self, taste: &str, idx: usize) {
        for (i, s) in self.sounds.iter_mut().enumerate() {
            if i == idx {
                s.tasten.insert(taste.to_string());
            } else {
                s.tasten.remove(taste);
            }
        }
    }

    /// Nur ein Sound kann "bei allen anderen Tasten" kommen.
    pub fn alle_setzen(&mut self, idx: usize, an: bool) {
        for (i, s) in self.sounds.iter_mut().enumerate() {
            s.alle = an && i == idx;
        }
    }

    pub fn beschreibung(&self, idx: usize) -> String {
        let s = &self.sounds[idx];
        let mut teile = Vec::new();
        if !s.tasten.is_empty() {
            teile.push(liste(&s.tasten, ", "));
        }
        if s.alle {
            teile.push("alle anderen Tasten".into());
        }
        if teile.is_empty() { "(keine Tasten)".into() } else { teile.join(" + ") }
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

pub fn sounds_ordner() -> PathBuf {
    ordner().join("sounds")
}

pub fn pfad() -> PathBuf {
    ordner().join("tasten.txt")
}

pub fn laden() -> Option<Einstellungen> {
    let text = std::fs::read_to_string(pfad()).ok()?;
    if text.lines().any(|z| z.trim().eq_ignore_ascii_case("[sound]")) {
        Some(laden_neu(&text))
    } else {
        Some(laden_alt(&text))
    }
}

fn wert<'a>(zeile: &'a str, schluessel: &str) -> Option<&'a str> {
    let (k, v) = zeile.split_once(':')?;
    k.trim().eq_ignore_ascii_case(schluessel).then(|| v.trim())
}

fn laden_neu(text: &str) -> Einstellungen {
    let mut e = Einstellungen { sounds: Vec::new(), lautstaerke: 0.8 };
    for zeile in text.lines().map(str::trim) {
        if zeile.is_empty() || zeile.starts_with('#') {
            continue;
        }
        if zeile.eq_ignore_ascii_case("[sound]") {
            e.sounds.push(SoundEintrag::neu("Sound", Quelle::Eingebaut(Eingebaut::Ente)));
            continue;
        }
        if let Some(v) = wert(zeile, "lautstaerke") {
            if let Ok(v) = v.parse::<f32>() {
                e.lautstaerke = (v / 100.0).clamp(0.0, 1.0);
            }
            continue;
        }
        let Some(s) = e.sounds.last_mut() else { continue };
        if let Some(v) = wert(zeile, "name") {
            s.name = v.to_string();
        } else if let Some(v) = zeile.strip_prefix("quelle:") {
            s.quelle = Quelle::aus_text(v.trim());
        } else if let Some(v) = wert(zeile, "tasten") {
            s.tasten = v.split_whitespace().map(normalisieren).collect();
        } else if let Some(v) = wert(zeile, "alle") {
            s.alle = v.eq_ignore_ascii_case("ja");
        }
    }
    // Sicherheitshalber: eine Taste nur bei einem Sound, nur ein "alle"
    let mut gesehen = HashSet::new();
    let mut alle_vergeben = false;
    for s in &mut e.sounds {
        s.tasten.retain(|t| gesehen.insert(t.clone()));
        if s.alle {
            if alle_vergeben { s.alle = false } else { alle_vergeben = true }
        }
    }
    e
}

/// Liest die Einstellungen von Quack 1.x/2.x (zwei feste Sounds).
fn laden_alt(text: &str) -> Einstellungen {
    let mut tasten1 = HashSet::new();
    let mut tasten2 = HashSet::new();
    let mut alle = false;
    let mut lautstaerke = 0.8;
    let mut name1: Option<String> = None;
    let mut name2: Option<String> = None;
    let mut hat_sound2_zeile = false;

    for zeile in text.lines().map(str::trim) {
        if let Some(v) = wert(zeile, "sound2") {
            hat_sound2_zeile = true;
            tasten2 = v.split_whitespace().map(normalisieren).collect();
        } else if let Some(v) = wert(zeile, "lautstaerke") {
            if let Ok(v) = v.parse::<f32>() {
                lautstaerke = (v / 100.0).clamp(0.0, 1.0);
            }
        } else if let Some(v) = wert(zeile, "name1") {
            name1 = Some(v.to_string()).filter(|s| !s.is_empty());
        } else if let Some(v) = wert(zeile, "name2") {
            name2 = Some(v.to_string()).filter(|s| !s.is_empty());
        } else {
            for w in zeile.split_whitespace() {
                if w == "--all" { alle = true } else { tasten1.insert(normalisieren(w)); }
            }
        }
    }
    if !hat_sound2_zeile {
        tasten2 = tasten(&["backspace"]);
    }
    tasten2.retain(|t| !tasten1.contains(t));

    // Eigene Sounds der alten Version lagen als sound1.* / sound2.* im Einstellungsordner
    let alte_datei = |nr: u8| {
        ["wav", "mp3"]
            .iter()
            .map(|e| format!("sound{nr}.{e}"))
            .find(|f| ordner().join(f).exists())
    };
    let anzeigename = |n: Option<String>| {
        n.map(|n| {
            std::path::Path::new(&n).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or(n)
        })
    };

    let (q1, n1) = match alte_datei(1) {
        Some(f) => (Quelle::Datei(f), anzeigename(name1).unwrap_or_else(|| "Sound 1".into())),
        None => (Quelle::Eingebaut(Eingebaut::Ente), "Ente".into()),
    };
    let (q2, n2) = match alte_datei(2) {
        Some(f) => (Quelle::Datei(f), anzeigename(name2).unwrap_or_else(|| "Sound 2".into())),
        None => (Quelle::Eingebaut(Eingebaut::Clip), Eingebaut::Clip.name().to_string()),
    };

    let mut s1 = SoundEintrag::neu(n1, q1);
    s1.tasten = tasten1;
    s1.alle = alle;
    let mut s2 = SoundEintrag::neu(n2, q2);
    s2.tasten = tasten2;
    Einstellungen { sounds: vec![s1, s2], lautstaerke }
}

pub fn speichern(e: &Einstellungen) -> std::io::Result<()> {
    std::fs::create_dir_all(ordner())?;
    std::fs::write(pfad(), e.als_text())?;
    aufraeumen(e);
    Ok(())
}

/// Löscht Sounddateien, die keiner der gespeicherten Sounds mehr benutzt.
fn aufraeumen(e: &Einstellungen) {
    let benutzt: HashSet<PathBuf> = e.sounds.iter().filter_map(|s| s.quelle.pfad()).collect();
    let mut kandidaten: Vec<PathBuf> = std::fs::read_dir(sounds_ordner())
        .map(|d| d.filter_map(|f| f.ok().map(|f| f.path())).collect())
        .unwrap_or_default();
    for nr in [1, 2] {
        for endung in ["wav", "mp3"] {
            kandidaten.push(ordner().join(format!("sound{nr}.{endung}")));
        }
    }
    for k in kandidaten {
        if k.is_file() && !benutzt.contains(&k) {
            let _ = std::fs::remove_file(k);
        }
    }
}

pub fn zeit() -> Option<SystemTime> {
    std::fs::metadata(pfad()).and_then(|m| m.modified()).ok()
}
