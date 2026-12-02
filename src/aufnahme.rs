//! Mit dem Mikrofon aufnehmen.

use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::bearbeitung::Samples;

/// Höchstens so lange wird aufgenommen (Sekunden).
pub const MAX_SEKUNDEN: f32 = 15.0;

pub struct Aufnahme {
    _stream: cpal::Stream,
    puffer: Arc<Mutex<Vec<f32>>>,
    pub rate: u32,
}

/// Namen aller Mikrofone.
pub fn mikrofone() -> Vec<String> {
    cpal::default_host()
        .input_devices()
        .map(|d| d.filter_map(|g| g.name().ok()).collect())
        .unwrap_or_default()
}

pub fn standard_mikrofon() -> Option<String> {
    cpal::default_host().default_input_device().and_then(|g| g.name().ok())
}

/// Startet eine Aufnahme mit dem gewählten (oder dem Standard-)Mikrofon.
pub fn starten(name: Option<&str>) -> Result<Aufnahme, String> {
    let host = cpal::default_host();
    let geraet = match name {
        Some(n) => host
            .input_devices()
            .map_err(|e| e.to_string())?
            .find(|g| g.name().map(|x| x == n).unwrap_or(false)),
        None => None,
    }
    .or_else(|| host.default_input_device())
    .ok_or("Kein Mikrofon gefunden.")?;

    let config = geraet.default_input_config().map_err(|e| format!("Mikrofon lässt sich nicht öffnen: {e}"))?;
    let format = config.sample_format();
    let config: cpal::StreamConfig = config.into();
    let kanaele = config.channels.max(1) as usize;
    let rate = config.sample_rate.0;

    let puffer = Arc::new(Mutex::new(Vec::<f32>::new()));
    let max = (rate as f32 * MAX_SEKUNDEN) as usize;
    let fehler = |e| eprintln!("Aufnahmefehler: {e}");

    // Mehrere Kanäle zu einem zusammenmischen und anhängen
    fn anhaengen(p: &Arc<Mutex<Vec<f32>>>, daten: impl Iterator<Item = f32>, kanaele: usize, max: usize) {
        let alle: Vec<f32> = daten.collect();
        if let Ok(mut p) = p.lock() {
            for c in alle.chunks(kanaele) {
                if p.len() >= max {
                    break;
                }
                p.push(c.iter().sum::<f32>() / kanaele as f32);
            }
        }
    }

    let p = puffer.clone();
    let stream = match format {
        cpal::SampleFormat::F32 => geraet.build_input_stream(
            &config,
            move |d: &[f32], _: &cpal::InputCallbackInfo| anhaengen(&p, d.iter().copied(), kanaele, max),
            fehler,
            None,
        ),
        cpal::SampleFormat::I16 => geraet.build_input_stream(
            &config,
            move |d: &[i16], _: &cpal::InputCallbackInfo| {
                anhaengen(&p, d.iter().map(|x| *x as f32 / 32_768.0), kanaele, max)
            },
            fehler,
            None,
        ),
        cpal::SampleFormat::U16 => geraet.build_input_stream(
            &config,
            move |d: &[u16], _: &cpal::InputCallbackInfo| {
                anhaengen(&p, d.iter().map(|x| (*x as f32 - 32_768.0) / 32_768.0), kanaele, max)
            },
            fehler,
            None,
        ),
        andere => return Err(format!("Dieses Mikrofon-Format wird nicht unterstützt ({andere:?}).")),
    }
    .map_err(|e| format!("Aufnahme lässt sich nicht starten: {e}"))?;
    stream.play().map_err(|e| format!("Aufnahme lässt sich nicht starten: {e}"))?;

    Ok(Aufnahme { _stream: stream, puffer, rate })
}

impl Aufnahme {
    pub fn sekunden(&self) -> f32 {
        self.puffer.lock().map(|p| p.len()).unwrap_or(0) as f32 / self.rate as f32
    }

    pub fn voll(&self) -> bool {
        self.sekunden() >= MAX_SEKUNDEN - 0.05
    }

    /// Aktueller Pegel 0…1 (für die Pegelanzeige)
    pub fn pegel(&self) -> f32 {
        let p = self.puffer.lock();
        let Ok(p) = p else { return 0.0 };
        let n = (self.rate as usize / 20).min(p.len());
        p[p.len() - n..].iter().fold(0.0_f32, |m, x| m.max(x.abs()))
    }

    pub fn beenden(self) -> Samples {
        let daten = self.puffer.lock().map(|p| p.clone()).unwrap_or_default();
        Samples { daten, rate: self.rate }
    }
}
