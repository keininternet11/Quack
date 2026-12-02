//! Quack – dein PC quakt, wenn du bestimmte Tasten drückst. 🦆
//!
//! Benutzung:
//!   quack                     -> öffnet das Quack-Fenster (Einstellungen, Start/Stopp)
//!   quack --hintergrund       -> läuft unsichtbar im Hintergrund (für Autostart)
//!   quack --stoppen           -> beendet ein laufendes Quack
//!   quack q space enter f     -> quakt bei Q, Leertaste, Enter und F (ignoriert Einstellungen)
//!   quack --all               -> quakt bei JEDER Taste
//!   quack --learn             -> zeigt nur die Namen gedrückter Tasten an
//!   quack --sound ente.wav    -> eigene Sounddatei (wav/mp3) für Sound 1
//!   quack --sound2 kuh.mp3    -> eigene Sounddatei für Sound 2

// Unter Windows ohne schwarzes Konsolenfenster starten
#![cfg_attr(windows, windows_subsystem = "windows")]

mod bild;
mod einstellungen;
mod gui;
mod klang;
mod system;
mod tastatur;
#[cfg(any(windows, target_os = "linux"))]
mod tray;

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rodio::OutputStream;

use einstellungen::{Eingebaut, Einstellungen, Kombi, Quelle, SoundEintrag};
use klang::Klang;
use system::Befehl;
use tastatur::normalisieren;

fn main() {
    let mut learn = false;
    let mut all = false;
    let mut hintergrund = false;
    let mut sound_pfad: Option<String> = None;
    let mut sound2_pfad: Option<String> = None;
    let mut cli_tasten: HashSet<String> = HashSet::new();

    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--learn" | "-l" => learn = true,
            "--all" | "-a" => all = true,
            "--einstellen" | "--settings" | "-e" => {} // öffnet das Fenster (Standard)
            "--hintergrund" | "--background" | "-b" => hintergrund = true,
            "--stoppen" | "--stop" => {
                system::stoppen();
                return;
            }
            "--sound" | "-s" => sound_pfad = args.next(),
            "--sound2" => sound2_pfad = args.next(),
            "--help" | "-h" | "/?" => {
                system::konsole_anhaengen();
                println!("quack [--hintergrund] [--stoppen] [--learn] [--all] [--sound datei] [--sound2 datei] [tasten...]");
                println!("Ohne Angaben öffnet sich das Quack-Fenster.");
                return;
            }
            t => {
                cli_tasten.insert(normalisieren(t));
            }
        }
    }

    let kommandozeile = learn || all || !cli_tasten.is_empty() || sound_pfad.is_some() || sound2_pfad.is_some();

    if !hintergrund && !kommandozeile {
        gui::starten();
        return;
    }

    if kommandozeile {
        system::konsole_anhaengen();
    }

    let nutzt_config = cli_tasten.is_empty() && !all && !learn;
    let mut einstellungen = if nutzt_config {
        einstellungen::laden().unwrap_or_else(Einstellungen::standard)
    } else {
        let mut ente = SoundEintrag::neu("Ente", Quelle::Eingebaut(Eingebaut::Ente));
        ente.tasten = cli_tasten;
        ente.alle = all;
        Einstellungen { sounds: vec![ente], ..Einstellungen::standard() }
    };
    // --sound / --sound2 ersetzen die Datei des ersten bzw. zweiten Sounds
    let ueberschreiben = vec![sound_pfad, sound2_pfad];
    let ueberschreiben_anwenden = move |e: &mut Einstellungen| {
        for (i, p) in ueberschreiben.iter().enumerate() {
            if let (Some(p), Some(s)) = (p, e.sounds.get_mut(i)) {
                s.quelle = Quelle::Pfad(p.clone());
            }
        }
    };
    ueberschreiben_anwenden(&mut einstellungen);

    quaken_lassen(einstellungen, nutzt_config, learn, hintergrund, ueberschreiben_anwenden);
}

/// Der eigentliche Quak-Motor: hört auf die Tastatur und spielt die Sounds.
fn quaken_lassen(
    mut aktuell: Einstellungen,
    nutzt_config: bool,
    learn: bool,
    hintergrund: bool,
    ueberschreiben: impl Fn(&mut Einstellungen),
) {
    let pausiert = Arc::new(AtomicBool::new(false));
    let (befehl_tx, befehl_rx) = mpsc::channel::<Befehl>();

    // Nur eine Quack-Instanz gleichzeitig (sonst quakt es doppelt)
    let _sperre = if learn {
        None
    } else {
        match system::sperre_holen(befehl_tx.clone(), pausiert.clone()) {
            Some(s) => Some(s),
            None => {
                if !hintergrund {
                    println!("Quack läuft schon! Öffne das Quack-Fenster, um etwas zu ändern.");
                }
                return;
            }
        }
    };

    let Ok((_stream, handle)) = OutputStream::try_default() else {
        eprintln!("Kein Audio-Ausgabegerät gefunden.");
        return;
    };
    // Fehlt eine Datei, nehmen wir die Ente, damit die Taste trotzdem quakt.
    let lade = |e: &Einstellungen| -> Vec<Klang> {
        e.sounds
            .iter()
            .map(|s| Klang::laden(&s.quelle).unwrap_or_else(|| Klang::eingebaut(Eingebaut::Ente)))
            .collect()
    };
    let mut klaenge = lade(&aktuell);
    let mut zuletzt_gespielt: Vec<Option<Instant>> = vec![None; aktuell.sounds.len()];

    let (tx, rx) = mpsc::channel::<tastatur::Ereignis>();
    if !tastatur::starten(tx) {
        eprintln!(
            "Keine Tastatur lesbar! Du musst in der Gruppe 'input' sein:\n  \
             sudo usermod -aG input $USER\nund dich danach einmal ab- und wieder anmelden."
        );
        return;
    }

    // Taskleisten-Symbol (nur Windows, nur im Hintergrund-Betrieb)
    #[cfg(windows)]
    if hintergrund {
        tray::starten(befehl_tx.clone(), pausiert.clone());
    }

    if learn {
        println!("Lern-Modus: Drück Tasten, ich zeig dir ihre Namen. (Strg+C zum Beenden)");
    } else if !hintergrund {
        for (i, s) in aktuell.sounds.iter().enumerate() {
            println!("🦆 {} bei: {}", s.name, aktuell.beschreibung(i));
        }
        if let Some(k) = &aktuell.pause_kombi {
            println!("   Pausieren/Fortsetzen: {}", k.anzeige());
        }
        println!("   (Strg+C zum Beenden)");
    }

    let mut letzte_zeit = einstellungen::zeit();
    let mut letzter_check = Instant::now();
    // Welche Tasten gerade gedrückt gehalten werden (für Tastenkombis)
    let mut gehalten: HashSet<String> = HashSet::new();

    let umschalten = |pausiert: &AtomicBool| {
        let jetzt_pausiert = !pausiert.load(Ordering::SeqCst);
        pausiert.store(jetzt_pausiert, Ordering::SeqCst);
        klang::piep(!jetzt_pausiert).abspielen(&handle, 0.8);
    };

    loop {
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(ev) => {
                let name = normalisieren(&ev.name);
                if !ev.gedrueckt {
                    gehalten.remove(&name);
                } else {
                    gehalten.insert(name.clone());
                    // Pause-Tastenkombi?
                    let kombi_getroffen = aktuell.pause_kombi.as_ref().map_or(false, |k| {
                        let zusatz: std::collections::BTreeSet<String> = gehalten
                            .iter()
                            .filter_map(|t| Kombi::zusatz_von(t))
                            .map(String::from)
                            .collect();
                        k.taste == name && k.zusatz == zusatz
                    });
                    if kombi_getroffen && !learn {
                        umschalten(&pausiert);
                    } else if learn {
                        println!("Taste: {name}");
                        if let Some(k) = klaenge.first() {
                            k.abspielen(&handle, aktuell.lautstaerke);
                        }
                    } else if !pausiert.load(Ordering::SeqCst) {
                        if let Some(i) = aktuell.sound_fuer(&name) {
                            let s = &aktuell.sounds[i];
                            let frei = zuletzt_gespielt[i]
                                .map_or(true, |t| t.elapsed().as_secs_f32() >= s.wartezeit);
                            if frei {
                                if let Some(k) = klaenge.get(i) {
                                    k.abspielen(&handle, aktuell.lautstaerke * s.pegel);
                                    zuletzt_gespielt[i] = Some(Instant::now());
                                }
                            }
                        }
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }

        // Befehle von außen (Fenster, Taskleiste)
        while let Ok(b) = befehl_rx.try_recv() {
            match b {
                Befehl::PauseUmschalten => umschalten(&pausiert),
                Befehl::Beenden => std::process::exit(0),
            }
        }

        // Einstellungen geändert (z. B. im Quack-Fenster)? -> sofort übernehmen
        if nutzt_config && letzter_check.elapsed() >= Duration::from_millis(700) {
            letzter_check = Instant::now();
            let zeit = einstellungen::zeit();
            if zeit != letzte_zeit {
                letzte_zeit = zeit;
                if let Some(mut neu) = einstellungen::laden() {
                    ueberschreiben(&mut neu);
                    klaenge = lade(&neu);
                    zuletzt_gespielt = vec![None; neu.sounds.len()];
                    aktuell = neu;
                }
            }
        }
    }
}
