//! Sounds laden und abspielen.
//!
//! Reihenfolge für Sound N:
//!   1. --sound / --sound2 auf der Kommandozeile
//!   2. eigener Sound aus der Oberfläche: %APPDATA%\Quack\soundN.(wav|mp3)
//!   3. quack.wav / quack2.wav (oder .mp3) neben der exe bzw. im aktuellen Ordner
//!   4. eingebaut: Sound 1 = Ente, Sound 2 = Synth-Quaken

use std::io::Cursor;
use std::path::PathBuf;
use std::sync::Arc;

use rodio::{buffer::SamplesBuffer, Decoder, OutputStreamHandle, Source};

use crate::einstellungen;

pub const SAMPLE_RATE: u32 = 44_100;
/// Der Entensound wird beim Bauen direkt in die exe eingebaut (quack.wav im Projektordner).
const EINGEBAUTER_SOUND: &[u8] = include_bytes!("../quack.wav");
pub const ENDUNGEN: &[&str] = &["wav", "mp3"];

#[derive(Clone)]
pub enum Klang {
    Datei(Arc<Vec<u8>>),
    Synth(Arc<Vec<f32>>),
}

/// Woher ein Sound kommt (für die Anzeige in der Oberfläche).
#[derive(Clone, Copy, PartialEq)]
pub enum Herkunft {
    Eigener,
    NebenExe,
    Eingebaut,
}

impl Klang {
    pub fn eingebaut(nr: u8) -> Klang {
        if nr == 1 {
            Klang::Datei(Arc::new(EINGEBAUTER_SOUND.to_vec()))
        } else {
            Klang::Synth(Arc::new(quak_erzeugen()))
        }
    }

    pub fn laden(nr: u8, cli_pfad: Option<&str>) -> (Klang, Herkunft) {
        if let Some(b) = cli_pfad.and_then(|p| std::fs::read(p).ok()) {
            return (Klang::Datei(Arc::new(b)), Herkunft::Eigener);
        }
        if let Some(b) = eigene_datei(nr).and_then(|p| std::fs::read(p).ok()) {
            return (Klang::Datei(Arc::new(b)), Herkunft::Eigener);
        }
        let name = if nr == 1 { "quack" } else { "quack2" };
        if let Some(b) = sound_suchen(name).and_then(|p| std::fs::read(p).ok()) {
            return (Klang::Datei(Arc::new(b)), Herkunft::NebenExe);
        }
        (Klang::eingebaut(nr), Herkunft::Eingebaut)
    }

    pub fn abspielen(&self, handle: &OutputStreamHandle, lautstaerke: f32) {
        match self {
            Klang::Datei(bytes) => match Decoder::new(Cursor::new(bytes.as_ref().clone())) {
                Ok(src) => {
                    let _ = handle.play_raw(src.convert_samples::<f32>().amplify(lautstaerke));
                }
                Err(e) => eprintln!("Sounddatei kaputt: {e}"),
            },
            Klang::Synth(samples) => {
                let buf = SamplesBuffer::new(1, SAMPLE_RATE, samples.as_ref().clone());
                let _ = handle.play_raw(buf.amplify(lautstaerke));
            }
        }
    }

    /// Prüft, ob sich eine Datei überhaupt als Sound abspielen lässt.
    pub fn ist_gueltig(bytes: &[u8]) -> bool {
        Decoder::new(Cursor::new(bytes.to_vec())).is_ok()
    }
}

/// Der eigene Sound N, den man in der Oberfläche ausgewählt hat.
pub fn eigene_datei(nr: u8) -> Option<PathBuf> {
    ENDUNGEN
        .iter()
        .map(|e| einstellungen::ordner().join(format!("sound{nr}.{e}")))
        .find(|p| p.exists())
}

/// Entfernt den eigenen Sound N (zurück zum Standard).
pub fn eigene_datei_loeschen(nr: u8) {
    for e in ENDUNGEN {
        let _ = std::fs::remove_file(einstellungen::ordner().join(format!("sound{nr}.{e}")));
    }
}

/// Kopiert eine Sounddatei als eigenen Sound N in den Einstellungsordner.
pub fn eigene_datei_setzen(nr: u8, quelle: &std::path::Path) -> Result<(), String> {
    let bytes = std::fs::read(quelle).map_err(|e| format!("Datei lässt sich nicht lesen: {e}"))?;
    if !Klang::ist_gueltig(&bytes) {
        return Err("Das ist keine abspielbare WAV- oder MP3-Datei.".into());
    }
    let endung = quelle
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .filter(|e| ENDUNGEN.contains(&e.as_str()))
        .unwrap_or_else(|| "wav".into());
    std::fs::create_dir_all(einstellungen::ordner()).map_err(|e| e.to_string())?;
    eigene_datei_loeschen(nr);
    std::fs::write(einstellungen::ordner().join(format!("sound{nr}.{endung}")), bytes)
        .map_err(|e| format!("Speichern fehlgeschlagen: {e}"))
}

/// Sucht <name>.wav bzw. <name>.mp3 im aktuellen Ordner und neben der exe.
fn sound_suchen(name: &str) -> Option<PathBuf> {
    let mut ordner = vec![PathBuf::from(".")];
    if let Some(exe_dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
        ordner.push(exe_dir);
    }
    for o in ordner {
        for endung in ENDUNGEN {
            let p = o.join(format!("{name}.{endung}"));
            if p.exists() {
                return Some(p);
            }
        }
    }
    None
}

/// Synthetisiert ein Enten-Quaken: nasaler Sägezahn mit fallender Tonhöhe,
/// durch zwei Resonanzfilter ("Schnabel-Formanten") geschickt.
fn quak_erzeugen() -> Vec<f32> {
    let dauer = 0.28_f32;
    let n = (SAMPLE_RATE as f32 * dauer) as usize;
    let sr = SAMPLE_RATE as f32;

    let mut f1 = Biquad::bandpass(1100.0, 4.0, sr);
    let mut f2 = Biquad::bandpass(2600.0, 6.0, sr);

    let mut phase = 0.0_f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / sr;
        let p = t / dauer; // 0..1

        // Tonhöhe: kurz hoch, dann runter, etwas Wackeln
        let freq = 520.0 - 180.0 * p + 25.0 * (t * 2.0 * std::f32::consts::PI * 28.0).sin();
        phase = (phase + freq / sr) % 1.0;
        let saege = 2.0 * phase - 1.0;

        // Lautstärke: schneller Anstieg, dann abklingen
        let huelle = (p / 0.06).min(1.0) * (1.0 - p).powf(1.6);

        let x = saege * huelle;
        let y = f1.process(x) * 1.0 + f2.process(x) * 0.5 + x * 0.15;
        out.push(y);
    }

    // auf angenehme Lautstärke normieren
    let max = out.iter().fold(0.0_f32, |m, v| m.max(v.abs())).max(1e-6);
    out.iter_mut().for_each(|v| *v = *v / max * 0.7);
    out
}

struct Biquad {
    b0: f32, b1: f32, b2: f32, a1: f32, a2: f32,
    x1: f32, x2: f32, y1: f32, y2: f32,
}

impl Biquad {
    fn bandpass(freq: f32, q: f32, sr: f32) -> Self {
        let w = 2.0 * std::f32::consts::PI * freq / sr;
        let alpha = w.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        Biquad {
            b0: alpha / a0, b1: 0.0, b2: -alpha / a0,
            a1: -2.0 * w.cos() / a0, a2: (1.0 - alpha) / a0,
            x1: 0.0, x2: 0.0, y1: 0.0, y2: 0.0,
        }
    }
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1 - self.a2 * self.y2;
        self.x2 = self.x1; self.x1 = x;
        self.y2 = self.y1; self.y1 = y;
        y
    }
}

