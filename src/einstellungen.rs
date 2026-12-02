//! Einstellungen in %APPDATA%\Quack\tasten.txt (Linux: ~/.config/Quack/tasten.txt)
//!
//! Format ab Version 3 – beliebig viele Sounds:
//!   lautstaerke: 80
//!
//!   [sound]
//!   name: Ente
//!   quelle: eingebaut:ente        (oder: datei:sounds/meinsound.mp3)
//!   quelle: datei:sounds/ding.wav (mehrere Quellen = zufällig eine davon)
//!   tasten: q space ctrl+z        (auch Tastenkombis)
//!   alle: nein                    (ja = bei allen Tasten ohne eigenen Sound)
//!   pegel: 100                    (Lautstärke dieses Sounds in %)
//!   modus: zufall                 (zufall / reihe / mischen – bei mehreren Varianten)
//!   art: zufall                   (nur beim Zufalls-Sound: spielt einen anderen Sound)
//!   im_zufall: ja                 (macht dieser Sound beim Zufalls-Sound mit?)
//!   wartezeit: 0.0                (Sekunden, bevor der Sound wieder kommen darf)
//!
//! Dazu oben: pause_kombi: ctrl+alt+q   (oder: aus)
//!
//! Ältere Dateien (Version 1/2) werden beim Laden automatisch umgewandelt.

use std::collections::{BTreeSet, HashSet};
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

/// In welcher Reihenfolge Varianten (bzw. beim Zufalls-Sound: Sounds) drankommen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Modus {
    /// zufällig, aber nie zweimal hintereinander dasselbe
    Zufall,
    /// immer der Reihe nach
    Reihe,
    /// jeder einmal in zufälliger Reihenfolge, dann neu mischen
    Mischen,
}

impl Modus {
    pub const ALLE: [Modus; 3] = [Modus::Zufall, Modus::Reihe, Modus::Mischen];

    fn id(self) -> &'static str {
        match self {
            Modus::Zufall => "zufall",
            Modus::Reihe => "reihe",
            Modus::Mischen => "mischen",
        }
    }
    fn aus_id(t: &str) -> Modus {
        Modus::ALLE.into_iter().find(|m| m.id() == t.trim()).unwrap_or(Modus::Zufall)
    }
    pub fn name(self) -> &'static str {
        match self {
            Modus::Zufall => "Zufällig",
            Modus::Reihe => "Der Reihe nach",
            Modus::Mischen => "Gemischt (jeder einmal)",
        }
    }
    pub fn erklaerung(self) -> &'static str {
        match self {
            Modus::Zufall => "Jedes Mal zufällig – aber nie zweimal hintereinander dasselbe.",
            Modus::Reihe => "Immer schön der Reihe nach, dann wieder von vorn.",
            Modus::Mischen => "Jeder kommt einmal dran, in zufälliger Reihenfolge – dann wird neu gemischt.",
        }
    }
}

/// Normaler Sound oder Zufalls-Sound (spielt zufällig einen der anderen Sounds).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Art {
    Normal,
    ZufallAusSounds,
}

#[derive(Clone, PartialEq, Debug)]
pub struct SoundEintrag {
    pub name: String,
    /// Eine oder mehrere Sounddateien – bei mehreren kommt zufällig eine davon.
    pub quellen: Vec<Quelle>,
    /// Einzelne Tasten ("q") und Tastenkombis ("ctrl+z")
    pub tasten: HashSet<String>,
    /// Kommt bei allen Tasten, die keinen eigenen Sound haben.
    pub alle: bool,
    /// Lautstärke dieses Sounds (1.0 = 100 %), wird mit der Gesamtlautstärke verrechnet.
    pub pegel: f32,
    /// So viele Sekunden muss der Sound warten, bevor er wieder abgespielt wird.
    pub wartezeit: f32,
    pub art: Art,
    /// Reihenfolge der Varianten (beim Zufalls-Sound: der Sounds)
    pub modus: Modus,
    /// Macht dieser Sound beim Zufalls-Sound mit?
    pub im_zufall: bool,
}

impl SoundEintrag {
    pub fn neu(name: impl Into<String>, quelle: Quelle) -> Self {
        SoundEintrag {
            name: name.into(),
            quellen: vec![quelle],
            tasten: HashSet::new(),
            alle: false,
            pegel: 1.0,
            wartezeit: 0.0,
            art: Art::Normal,
            modus: Modus::Zufall,
            im_zufall: true,
        }
    }

    /// Ein Zufalls-Sound: spielt bei seiner Taste zufällig einen der anderen Sounds.
    pub fn neu_zufall() -> Self {
        let mut s = SoundEintrag::neu("Zufall", Quelle::Eingebaut(Eingebaut::Ente));
        s.quellen.clear();
        s.art = Art::ZufallAusSounds;
        s.modus = Modus::Mischen;
        s.im_zufall = false;
        s
    }

    pub fn ist_zufall(&self) -> bool {
        self.art == Art::ZufallAusSounds
    }
}

/// Eine Tastenkombination wie Strg + Alt + Q.
/// Zusatztasten: "ctrl", "alt" (nur linke Alt-Taste), "altgr", "shift", "meta".
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Kombi {
    pub zusatz: BTreeSet<String>,
    pub taste: String,
}

pub const ZUSATZ_REIHENFOLGE: [&str; 5] = ["ctrl", "alt", "altgr", "shift", "meta"];

impl Kombi {
    pub fn standard() -> Kombi {
        Kombi { zusatz: ["ctrl", "alt"].iter().map(|s| s.to_string()).collect(), taste: "q".into() }
    }

    /// Zu welcher Zusatztaste gehört dieser Tastenname? (z. B. "leftctrl" -> "ctrl")
    pub fn zusatz_von(name: &str) -> Option<&'static str> {
        match name {
            "leftctrl" | "rightctrl" => Some("ctrl"),
            "leftalt" => Some("alt"),
            "rightalt" => Some("altgr"),
            "leftshift" | "rightshift" => Some("shift"),
            "leftmeta" | "rightmeta" => Some("meta"),
            _ => None,
        }
    }

    pub fn als_text(&self) -> String {
        let mut teile: Vec<String> = ZUSATZ_REIHENFOLGE
            .iter()
            .filter(|z| self.zusatz.contains(**z))
            .map(|z| z.to_string())
            .collect();
        teile.push(self.taste.clone());
        teile.join("+")
    }

    pub fn aus_text(t: &str) -> Option<Kombi> {
        let teile: Vec<&str> = t.split('+').map(str::trim).filter(|s| !s.is_empty()).collect();
        let (taste, zusatz) = teile.split_last()?;
        let zusatz: BTreeSet<String> = zusatz
            .iter()
            .map(|z| z.to_lowercase())
            .filter(|z| ZUSATZ_REIHENFOLGE.contains(&z.as_str()))
            .collect();
        Some(Kombi { zusatz, taste: normalisieren(taste) })
    }

    /// Schöne Anzeige, z. B. "Strg + Alt + Q".
    pub fn anzeige(&self) -> String {
        let mut teile: Vec<String> = ZUSATZ_REIHENFOLGE
            .iter()
            .filter(|z| self.zusatz.contains(**z))
            .map(|z| match *z {
                "ctrl" => "Strg".to_string(),
                "alt" => "Alt".to_string(),
                "altgr" => "AltGr".to_string(),
                "shift" => "Shift".to_string(),
                _ => "Windows".to_string(),
            })
            .collect();
        teile.push(crate::tastatur::anzeigename(&self.taste));
        teile.join(" + ")
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Einstellungen {
    pub sounds: Vec<SoundEintrag>,
    /// 0.0 bis 1.0
    pub lautstaerke: f32,
    /// Tastenkombi zum Pausieren/Fortsetzen (None = aus)
    pub pause_kombi: Option<Kombi>,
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
        Einstellungen { sounds: vec![ente, clip], lautstaerke: 0.8, pause_kombi: Some(Kombi::standard()) }
    }

    pub fn als_text(&self) -> String {
        let mut t = String::from("# Quack-Einstellungen\n");
        t += &format!("lautstaerke: {}\n", (self.lautstaerke * 100.0).round() as i32);
        t += &format!(
            "pause_kombi: {}\n",
            self.pause_kombi.as_ref().map(|k| k.als_text()).unwrap_or_else(|| "aus".into())
        );
        for s in &self.sounds {
            t += "\n[sound]\n";
            t += &format!("name: {}\n", s.name.replace('\n', " "));
            for q in &s.quellen {
                t += &format!("quelle: {}\n", q.als_text());
            }
            t += &format!("tasten: {}\n", liste(&s.tasten, " "));
            t += &format!("alle: {}\n", if s.alle { "ja" } else { "nein" });
            t += &format!("pegel: {}\n", (s.pegel * 100.0).round() as i32);
            t += &format!("wartezeit: {:.1}\n", s.wartezeit);
            t += &format!("modus: {}\n", s.modus.id());
            if s.ist_zufall() {
                t += "art: zufall\n";
            } else {
                t += &format!("im_zufall: {}\n", if s.im_zufall { "ja" } else { "nein" });
            }
        }
        t
    }

    /// Welcher Sound ist genau dieser Taste/Kombi zugewiesen? (ohne "alle anderen Tasten")
    pub fn sound_fuer_genau(&self, taste: &str) -> Option<usize> {
        self.sounds.iter().position(|s| s.tasten.contains(taste))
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
    let mut e = Einstellungen { sounds: Vec::new(), lautstaerke: 0.8, pause_kombi: Some(Kombi::standard()) };
    for zeile in text.lines().map(str::trim) {
        if zeile.is_empty() || zeile.starts_with('#') {
            continue;
        }
        if zeile.eq_ignore_ascii_case("[sound]") {
            let mut neu = SoundEintrag::neu("Sound", Quelle::Eingebaut(Eingebaut::Ente));
            neu.quellen.clear(); // wird mit den "quelle:"-Zeilen gefüllt
            e.sounds.push(neu);
            continue;
        }
        if e.sounds.is_empty() {
            if let Some(v) = wert(zeile, "lautstaerke") {
                if let Ok(v) = v.parse::<f32>() {
                    e.lautstaerke = (v / 100.0).clamp(0.0, 1.0);
                }
            } else if let Some(v) = wert(zeile, "pause_kombi") {
                e.pause_kombi = if v.eq_ignore_ascii_case("aus") { None } else { Kombi::aus_text(v) };
            }
            continue;
        }
        let Some(s) = e.sounds.last_mut() else { continue };
        if let Some(v) = wert(zeile, "name") {
            s.name = v.to_string();
        } else if let Some(v) = zeile.strip_prefix("quelle:") {
            s.quellen.push(Quelle::aus_text(v.trim()));
        } else if let Some(v) = wert(zeile, "tasten") {
            s.tasten = v.split_whitespace().map(normalisieren).collect();
        } else if let Some(v) = wert(zeile, "alle") {
            s.alle = v.eq_ignore_ascii_case("ja");
        } else if let Some(v) = wert(zeile, "pegel") {
            if let Ok(v) = v.parse::<f32>() {
                s.pegel = (v / 100.0).clamp(0.0, 2.0);
            }
        } else if let Some(v) = wert(zeile, "wartezeit") {
            if let Ok(v) = v.replace(',', ".").parse::<f32>() {
                s.wartezeit = v.clamp(0.0, 60.0);
            }
        } else if let Some(v) = wert(zeile, "modus") {
            s.modus = Modus::aus_id(v);
        } else if let Some(v) = wert(zeile, "art") {
            if v.eq_ignore_ascii_case("zufall") {
                s.art = Art::ZufallAusSounds;
                s.im_zufall = false;
            }
        } else if let Some(v) = wert(zeile, "im_zufall") {
            s.im_zufall = !v.eq_ignore_ascii_case("nein");
        }
    }
    // Sicherheitshalber: eine Taste nur bei einem Sound, nur ein "alle", mind. eine Quelle
    let mut gesehen = HashSet::new();
    let mut alle_vergeben = false;
    for s in &mut e.sounds {
        if s.ist_zufall() {
            s.quellen.clear();
        } else if s.quellen.is_empty() {
            s.quellen.push(Quelle::Eingebaut(Eingebaut::Ente));
        }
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
    Einstellungen { sounds: vec![s1, s2], lautstaerke, pause_kombi: Some(Kombi::standard()) }
}

pub fn speichern(e: &Einstellungen) -> std::io::Result<()> {
    std::fs::create_dir_all(ordner())?;
    std::fs::write(pfad(), e.als_text())?;
    aufraeumen(e);
    Ok(())
}

/// Löscht Sounddateien, die keiner der gespeicherten Sounds mehr benutzt.
fn aufraeumen(e: &Einstellungen) {
    let benutzt: HashSet<PathBuf> = e.sounds.iter().flat_map(|s| s.quellen.iter()).filter_map(|q| q.pfad()).collect();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speichern_und_laden_ergibt_dasselbe() {
        let mut e = Einstellungen::standard();
        e.sounds[0].pegel = 1.3;
        e.sounds[1].wartezeit = 2.5;
        e.pause_kombi = Some(Kombi::aus_text("ctrl+alt+p").unwrap());
        e.sounds[1].quellen.push(Quelle::Eingebaut(Eingebaut::Synth));
        e.sounds[0].tasten.insert("ctrl+z".into());
        e.sounds[0].modus = Modus::Reihe;
        e.sounds[1].im_zufall = false;
        let mut z = SoundEintrag::neu_zufall();
        z.tasten.insert("r".into());
        e.sounds.push(z);
        let zurueck = laden_neu(&e.als_text());
        assert_eq!(zurueck, e);
        let mut aus = e.clone();
        aus.pause_kombi = None;
        assert_eq!(laden_neu(&aus.als_text()), aus);
    }

    #[test]
    fn kombi_text_und_anzeige() {
        let k = Kombi::standard();
        assert_eq!(k.als_text(), "ctrl+alt+q");
        assert_eq!(k.anzeige(), "Strg + Alt + Q");
        assert_eq!(Kombi::zusatz_von("rightalt"), Some("altgr"));
    }
}
