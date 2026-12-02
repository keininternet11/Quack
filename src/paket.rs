//! Sound-Pakete (.quackpack): ein Profil mit allen Sounddateien zum Weitergeben.
//! Eine .quackpack-Datei ist ein ZIP mit "quack-paket.txt" und dem Ordner "dateien/".

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;

use crate::bearbeitung::freier_name;
use crate::einstellungen::{self, Quelle, SoundEintrag};

const INHALT: &str = "quack-paket.txt";
const MAX_DATEI: u64 = 30 * 1024 * 1024;

/// Speichert Sounds als Paket.
pub fn exportieren(name: &str, sounds: &[SoundEintrag], ziel: &Path) -> Result<(), String> {
    let f = std::fs::File::create(ziel).map_err(|e| format!("Datei lässt sich nicht anlegen: {e}"))?;
    let mut zip = zip::ZipWriter::new(f);
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    // Dateien einpacken und im Text auf "dateien/…" umbiegen
    let mut sounds = sounds.to_vec();
    let mut verpackt: HashMap<std::path::PathBuf, String> = HashMap::new();
    for s in &mut sounds {
        for q in &mut s.quellen {
            let Some(pfad) = q.pfad() else { continue };
            let im_paket = match verpackt.get(&pfad) {
                Some(n) => n.clone(),
                None => {
                    let bytes = std::fs::read(&pfad)
                        .map_err(|e| format!("„{}“ fehlt: {e}", pfad.display()))?;
                    let basis = pfad.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "sound.wav".into());
                    let mut n = format!("dateien/{basis}");
                    let mut i = 2;
                    while verpackt.values().any(|v| *v == n) {
                        n = format!("dateien/{i}-{basis}");
                        i += 1;
                    }
                    zip.start_file(n.as_str(), opt).map_err(|e| e.to_string())?;
                    zip.write_all(&bytes).map_err(|e| e.to_string())?;
                    verpackt.insert(pfad.clone(), n.clone());
                    n
                }
            };
            *q = Quelle::Datei(im_paket);
        }
    }
    let text = format!(
        "# Quack-Sound-Paket\npaket_name: {}\n{}",
        name.replace('\n', " "),
        einstellungen::sounds_als_text(&sounds)
    );
    zip.start_file(INHALT, opt).map_err(|e| e.to_string())?;
    zip.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    zip.finish().map_err(|e| e.to_string())?;
    Ok(())
}

/// Liest ein Paket ein: kopiert die Sounds in den Quack-Ordner und gibt Name + Sounds zurück.
pub fn importieren(pfad: &Path) -> Result<(String, Vec<SoundEintrag>), String> {
    let f = std::fs::File::open(pfad).map_err(|e| format!("Datei lässt sich nicht öffnen: {e}"))?;
    let mut zip = zip::ZipArchive::new(f).map_err(|_| "Das ist kein gültiges Quack-Paket.".to_string())?;
    let mut text = String::new();
    zip.by_name(INHALT)
        .map_err(|_| "Das ist kein gültiges Quack-Paket.".to_string())?
        .take(1024 * 1024)
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;

    let name = text
        .lines()
        .find_map(|z| z.trim().strip_prefix("paket_name:").map(|v| v.trim().to_string()))
        .filter(|n| !n.is_empty())
        .or_else(|| pfad.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "Paket".into());
    let mut sounds = einstellungen::sounds_aus_text(&text);
    if sounds.is_empty() {
        return Err("Im Paket sind keine Sounds.".into());
    }

    let ordner = einstellungen::sounds_ordner();
    std::fs::create_dir_all(&ordner).map_err(|e| e.to_string())?;
    let mut entpackt: HashMap<String, Quelle> = HashMap::new();
    for s in &mut sounds {
        for q in &mut s.quellen {
            let Quelle::Datei(im_paket) = q.clone() else { continue };
            if let Some(neu) = entpackt.get(&im_paket) {
                *q = neu.clone();
                continue;
            }
            let mut eintrag = zip
                .by_name(&im_paket)
                .map_err(|_| format!("Im Paket fehlt die Datei „{im_paket}“."))?;
            let mut bytes = Vec::new();
            (&mut eintrag).take(MAX_DATEI).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
            drop(eintrag);
            // Nur der Dateiname zählt – niemals Pfade aus dem Paket benutzen
            let basis = Path::new(&im_paket)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "sound.wav".into());
            let p = Path::new(&basis);
            let stamm = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let endung = p
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .filter(|e| crate::klang::ENDUNGEN.contains(&e.as_str()))
                .unwrap_or_else(|| "wav".into());
            if !crate::klang::Klang::ist_gueltig(&bytes) {
                return Err(format!("„{basis}“ im Paket ist kein gültiger Sound."));
            }
            let datei = freier_name(&stamm, &endung);
            std::fs::write(ordner.join(&datei), &bytes).map_err(|e| e.to_string())?;
            let neu = Quelle::Datei(format!("sounds/{datei}"));
            entpackt.insert(im_paket, neu.clone());
            *q = neu;
        }
    }
    Ok((name, sounds))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::einstellungen::Eingebaut;

    #[test]
    fn paket_hin_und_zurueck() {
        let tmp = std::env::temp_dir().join(format!("quack-test-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        #[cfg(not(windows))]
        std::env::set_var("XDG_CONFIG_HOME", &tmp);
        // eine echte WAV-Datei als eigener Sound
        let wav = crate::bearbeitung::Samples { daten: vec![0.1, 0.5, -0.4, 0.0], rate: 8000 };
        let q = crate::bearbeitung::als_wav_speichern(&wav, "test").unwrap();
        let mut a = SoundEintrag::neu("Mein Sound", q);
        a.tasten.insert("ctrl+z".into());
        let mut b = SoundEintrag::neu("Ente", Quelle::Eingebaut(Eingebaut::Ente));
        b.tasten.insert("q".into());
        let ziel = tmp.join("test.quackpack");
        exportieren("Testpaket", &[a.clone(), b.clone()], &ziel).unwrap();
        let (name, sounds) = importieren(&ziel).unwrap();
        assert_eq!(name, "Testpaket");
        assert_eq!(sounds.len(), 2);
        assert_eq!(sounds[0].name, "Mein Sound");
        assert!(sounds[0].tasten.contains("ctrl+z"));
        assert!(sounds[0].quellen[0].pfad().unwrap().exists());
        assert_eq!(sounds[1].quellen[0], Quelle::Eingebaut(Eingebaut::Ente));
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
