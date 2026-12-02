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

mod einstellungen;
mod gui;
mod klang;
mod system;
mod tastatur;

use std::collections::HashSet;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use rodio::OutputStream;

use einstellungen::{Eingebaut, Einstellungen, Quelle, SoundEintrag};
use klang::Klang;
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
    // Nur eine Quack-Instanz gleichzeitig (sonst quakt es doppelt)
    let _sperre = if learn {
        None
    } else {
        match system::sperre_holen() {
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

    let (tx, rx) = mpsc::channel::<String>();
    if !tastatur::starten(tx) {
        eprintln!(
            "Keine Tastatur lesbar! Du musst in der Gruppe 'input' sein:\n  \
             sudo usermod -aG input $USER\nund dich danach einmal ab- und wieder anmelden."
        );
        return;
    }

    if learn {
        println!("Lern-Modus: Drück Tasten, ich zeig dir ihre Namen. (Strg+C zum Beenden)");
    } else if !hintergrund {
        for (i, s) in aktuell.sounds.iter().enumerate() {
            println!("🦆 {} bei: {}", s.name, aktuell.beschreibung(i));
        }
        println!("   (Strg+C zum Beenden)");
    }

    let mut letzte_zeit = einstellungen::zeit();
    let mut letzter_check = Instant::now();

    loop {
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(name) => {
                let name = normalisieren(&name);
                if learn {
                    println!("Taste: {name}");
                    if let Some(k) = klaenge.first() {
                        k.abspielen(&handle, aktuell.lautstaerke);
                    }
                } else if let Some(k) = aktuell.sound_fuer(&name).and_then(|i| klaenge.get(i)) {
                    k.abspielen(&handle, aktuell.lautstaerke);
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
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
                    aktuell = neu;
                }
            }
        }
    }
}
