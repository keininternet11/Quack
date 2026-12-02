//! Sounds laden und abspielen.

use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

use rodio::{buffer::SamplesBuffer, Decoder, OutputStreamHandle, Source};

use crate::einstellungen::{self, Eingebaut, Quelle};

pub const SAMPLE_RATE: u32 = 44_100;
/// Eingebaute Sounds – werden beim Bauen direkt in die exe gepackt.
const ENTE: &[u8] = include_bytes!("../quack.wav");
const CLIP: &[u8] = include_bytes!("../quack2.wav");
pub const ENDUNGEN: &[&str] = &["wav", "mp3"];

#[derive(Clone)]
pub enum Klang {
    Datei(Arc<Vec<u8>>),
    Synth(Arc<Vec<f32>>),
}

impl Klang {
    pub fn eingebaut(e: Eingebaut) -> Klang {
        match e {
            Eingebaut::Ente => Klang::Datei(Arc::new(ENTE.to_vec())),
            Eingebaut::Clip => Klang::Datei(Arc::new(CLIP.to_vec())),
            Eingebaut::Synth => Klang::Synth(Arc::new(quak_erzeugen())),
        }
    }

    /// Lädt einen Sound. `None`, wenn die Datei fehlt oder kaputt ist.
    pub fn laden(q: &Quelle) -> Option<Klang> {
        match q {
            Quelle::Eingebaut(e) => Some(Klang::eingebaut(*e)),
            _ => {
                let bytes = std::fs::read(q.pfad()?).ok()?;
                Klang::ist_gueltig(&bytes).then(|| Klang::Datei(Arc::new(bytes)))
            }
        }
    }

    pub fn abspielen(&self, handle: &OutputStreamHandle, lautstaerke: f32) {
        self.abspielen_mit(handle, lautstaerke, 1.0);
    }

    /// Mit Tempo/Tonhöhe: 1.0 = normal, 1.1 = 10 % höher (und etwas schneller).
    pub fn abspielen_mit(&self, handle: &OutputStreamHandle, lautstaerke: f32, tempo: f32) {
        match self {
            Klang::Datei(bytes) => match Decoder::new(Cursor::new(bytes.as_ref().clone())) {
                Ok(src) => {
                    let _ = handle.play_raw(src.convert_samples::<f32>().amplify(lautstaerke).speed(tempo));
                }
                Err(e) => eprintln!("Sounddatei kaputt: {e}"),
            },
            Klang::Synth(samples) => {
                let buf = SamplesBuffer::new(1, SAMPLE_RATE, samples.as_ref().clone());
                let _ = handle.play_raw(buf.amplify(lautstaerke).speed(tempo));
            }
        }
    }

    /// Prüft, ob sich eine Datei überhaupt als Sound abspielen lässt.
    pub fn ist_gueltig(bytes: &[u8]) -> bool {
        Decoder::new(Cursor::new(bytes.to_vec())).is_ok()
    }
}

/// Kurzer Hinweiston beim Pausieren (tief) und Fortsetzen (hoch).
pub fn piep(hoch: bool) -> Klang {
    let sr = SAMPLE_RATE as f32;
    let toene: [f32; 2] = if hoch { [660.0, 990.0] } else { [990.0, 660.0] };
    let mut out = Vec::new();
    for f in toene {
        let n = (sr * 0.09) as usize;
        for i in 0..n {
            let t = i as f32 / sr;
            let huelle = (i as f32 / 200.0).min(1.0) * (1.0 - i as f32 / n as f32).powf(0.6);
            out.push((t * f * std::f32::consts::TAU).sin() * huelle * 0.35);
        }
    }
    Klang::Synth(Arc::new(out))
}

/// Kopiert eine Sounddatei in den Quack-Ordner (sounds\) und gibt die neue Quelle zurück.
pub fn datei_hinzufuegen(quelle: &Path) -> Result<Quelle, String> {
    let bytes = std::fs::read(quelle).map_err(|e| format!("Datei lässt sich nicht lesen: {e}"))?;
    if !Klang::ist_gueltig(&bytes) {
        return Err("Das ist keine abspielbare WAV- oder MP3-Datei.".into());
    }
    let endung = quelle
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .filter(|e| ENDUNGEN.contains(&e.as_str()))
        .unwrap_or_else(|| "wav".into());
    let stamm: String = quelle
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "sound".into())
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .take(40)
        .collect();
    let ordner = einstellungen::sounds_ordner();
    std::fs::create_dir_all(&ordner).map_err(|e| e.to_string())?;
    let mut name = format!("{stamm}.{endung}");
    let mut n = 2;
    while ordner.join(&name).exists() {
        name = format!("{stamm}-{n}.{endung}");
        n += 1;
    }
    std::fs::write(ordner.join(&name), bytes).map_err(|e| format!("Speichern fehlgeschlagen: {e}"))?;
    Ok(Quelle::Datei(format!("sounds/{name}")))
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

