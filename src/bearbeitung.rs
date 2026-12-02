//! Sounds bearbeiten: in Samples umwandeln, Stille abschneiden, Lautstärke angleichen, als WAV speichern.

use std::io::Cursor;

use rodio::{Decoder, Source};

use crate::einstellungen::{self, Quelle};
use crate::klang::{Klang, SAMPLE_RATE};

/// Ein Sound als einzelne Kanal-Samples (-1.0 … 1.0) plus Abtastrate.
#[derive(Clone)]
pub struct Samples {
    pub daten: Vec<f32>,
    pub rate: u32,
}

impl Samples {
    pub fn dauer(&self) -> f32 {
        self.daten.len() as f32 / self.rate.max(1) as f32
    }
}

/// Wandelt einen Sound in Mono-Samples um.
pub fn dekodieren(k: &Klang) -> Option<Samples> {
    match k {
        Klang::Synth(s) => Some(Samples { daten: s.as_ref().clone(), rate: SAMPLE_RATE }),
        Klang::Datei(bytes) => {
            let d = Decoder::new(Cursor::new(bytes.as_ref().clone())).ok()?;
            let kanaele = d.channels().max(1) as usize;
            let rate = d.sample_rate();
            let alle: Vec<f32> = d.convert_samples::<f32>().collect();
            let daten = alle.chunks(kanaele).map(|c| c.iter().sum::<f32>() / kanaele as f32).collect();
            Some(Samples { daten, rate })
        }
    }
}

/// Wo fängt der eigentliche Sound an und wo hört er auf? (ohne Stille)
pub fn stille_grenzen(s: &Samples) -> (usize, usize) {
    let n = s.daten.len();
    let spitze = s.daten.iter().fold(0.0_f32, |m, x| m.max(x.abs()));
    if n == 0 || spitze < 1e-4 {
        return (0, n);
    }
    let schwelle = (spitze * 0.04).max(0.004);
    let erster = s.daten.iter().position(|x| x.abs() > schwelle).unwrap_or(0);
    let letzter = s.daten.iter().rposition(|x| x.abs() > schwelle).unwrap_or(n - 1);
    let vor = (s.rate as f32 * 0.015) as usize; // 15 ms Luft davor
    let nach = (s.rate as f32 * 0.06) as usize; // 60 ms Ausklang danach
    (erster.saturating_sub(vor), (letzter + nach).min(n))
}

/// Lauteste Stelle auf `ziel` bringen (z. B. 0.9).
pub fn lautstaerke_angleichen(daten: &mut [f32], ziel: f32) {
    let spitze = daten.iter().fold(0.0_f32, |m, x| m.max(x.abs()));
    if spitze > 1e-4 {
        let f = ziel / spitze;
        daten.iter_mut().for_each(|x| *x *= f);
    }
}

/// Kurz ein- und ausblenden, damit es an den Schnittkanten nicht knackt.
pub fn kanten_glaetten(daten: &mut [f32], rate: u32) {
    let n = ((rate as f32 * 0.005) as usize).min(daten.len() / 2);
    for i in 0..n {
        let f = i as f32 / n as f32;
        daten[i] *= f;
        let j = daten.len() - 1 - i;
        daten[j] *= f;
    }
}

/// Ausschnitt nehmen, optional Lautstärke angleichen, Kanten glätten.
pub fn ausschnitt(s: &Samples, start: usize, ende: usize, angleichen: bool) -> Samples {
    let ende = ende.min(s.daten.len());
    let start = start.min(ende);
    let mut daten = s.daten[start..ende].to_vec();
    if angleichen {
        lautstaerke_angleichen(&mut daten, 0.9);
    }
    kanten_glaetten(&mut daten, s.rate);
    Samples { daten, rate: s.rate }
}

/// Speichert als WAV (16 Bit, Mono) im Quack-Ordner und gibt die neue Quelle zurück.
pub fn als_wav_speichern(s: &Samples, stamm: &str) -> Result<Quelle, String> {
    if s.daten.is_empty() {
        return Err("Der Sound ist leer.".into());
    }
    let ordner = einstellungen::sounds_ordner();
    std::fs::create_dir_all(&ordner).map_err(|e| e.to_string())?;
    let name = freier_name(stamm, "wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: s.rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(ordner.join(&name), spec).map_err(|e| e.to_string())?;
    for x in &s.daten {
        w.write_sample((x.clamp(-1.0, 1.0) * 32_767.0) as i16).map_err(|e| e.to_string())?;
    }
    w.finalize().map_err(|e| e.to_string())?;
    Ok(Quelle::Datei(format!("sounds/{name}")))
}

/// Ein Dateiname im Sounds-Ordner, den es noch nicht gibt.
pub fn freier_name(stamm: &str, endung: &str) -> String {
    let stamm: String = stamm
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .take(40)
        .collect();
    let stamm = if stamm.is_empty() { "sound".to_string() } else { stamm };
    let ordner = einstellungen::sounds_ordner();
    let mut name = format!("{stamm}.{endung}");
    let mut n = 2;
    while ordner.join(&name).exists() {
        name = format!("{stamm}-{n}.{endung}");
        n += 1;
    }
    name
}

/// Für die Wellenform: pro Spalte das Minimum und Maximum.
pub fn spitzen(s: &[f32], spalten: usize) -> Vec<(f32, f32)> {
    if s.is_empty() || spalten == 0 {
        return Vec::new();
    }
    (0..spalten)
        .map(|i| {
            let a = i * s.len() / spalten;
            let b = ((i + 1) * s.len() / spalten).max(a + 1).min(s.len());
            s[a..b].iter().fold((0.0_f32, 0.0_f32), |(lo, hi), x| (lo.min(*x), hi.max(*x)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stille_wird_erkannt() {
        let rate = 1000;
        let mut daten = vec![0.0; 1000];
        daten.extend((0..500).map(|i| ((i as f32) * 0.3).sin() * 0.5));
        daten.extend(vec![0.0; 1000]);
        let (a, b) = stille_grenzen(&Samples { daten, rate });
        assert!(a > 950 && a <= 1000, "Anfang {a}");
        assert!(b >= 1490 && b < 1600, "Ende {b}");
    }

    #[test]
    fn lautstaerke_wird_angeglichen() {
        let mut d = vec![0.1, -0.2, 0.05];
        lautstaerke_angleichen(&mut d, 0.9);
        assert!((d[1] + 0.9).abs() < 1e-6);
    }
}
