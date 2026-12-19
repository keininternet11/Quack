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

mod auswahl;
mod aufnahme;
mod bearbeitung;
mod bild;
mod einstellungen;
mod gui;
mod klang;
mod paket;
mod statistik;
mod system;
mod tastatur;
#[cfg(any(windows, target_os = "linux"))]
mod tray;
mod update;

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rodio::OutputStream;

use auswahl::{Auswahl, Zufall};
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
                s.quellen = vec![Quelle::Pfad(p.clone())];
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
    // Pro Sound alle Varianten laden. Fehlt alles, nehmen wir die Ente.
    let lade = |e: &Einstellungen| -> Vec<Vec<Klang>> {
        e.sounds
            .iter()
            .map(|s| {
                let mut v: Vec<Klang> = s.quellen.iter().filter_map(Klang::laden).collect();
                if v.is_empty() && !s.ist_zufall() {
                    v.push(Klang::eingebaut(Eingebaut::Ente));
                }
                v
            })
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

    // Taskleisten-Symbol (Windows und Linux, nur im Hintergrund-Betrieb)
    let profil_anzeige = Arc::new(Mutex::new(profil_text(&aktuell)));
    #[cfg(any(windows, target_os = "linux"))]
    if hintergrund {
        tray::starten(befehl_tx.clone(), pausiert.clone(), profil_anzeige.clone());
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
    let mut zufall = Zufall::neu();
    // Pro Sound: welche Variante als Nächstes – und beim Zufalls-Sound: welcher Sound
    let mut varianten_auswahl: Vec<Auswahl> = vec![Auswahl::default(); aktuell.sounds.len()];
    let mut sound_auswahl: Vec<Auswahl> = vec![Auswahl::default(); aktuell.sounds.len()];

    let umschalten = |pausiert: &AtomicBool| {
        let jetzt_pausiert = !pausiert.load(Ordering::SeqCst);
        pausiert.store(jetzt_pausiert, Ordering::SeqCst);
        klang::piep(!jetzt_pausiert).abspielen(&handle, 0.8);
    };

    // Statistik: wird alle paar Sekunden gespeichert, wenn sich etwas getan hat
    let mut statistik = statistik::Statistik::laden();
    let mut statistik_geaendert = false;
    let mut statistik_gespeichert = Instant::now();
    let mut profil_wechsel_angefragt = false;

    loop {
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(ev) => {
                let name = normalisieren(&ev.name);
                if !ev.gedrueckt {
                    gehalten.remove(&name);
                } else {
                    gehalten.insert(name.clone());
                    // Welche Zusatztasten (Strg, Alt, Shift …) werden gerade gehalten?
                    let zusatz: std::collections::BTreeSet<String> = gehalten
                        .iter()
                        .filter(|t| **t != name)
                        .filter_map(|t| Kombi::zusatz_von(t))
                        .map(String::from)
                        .collect();
                    // Pause- oder Profil-Tastenkombi?
                    let trifft = |k: &Option<Kombi>| k.as_ref().map_or(false, |k| k.taste == name && k.zusatz == zusatz);
                    if trifft(&aktuell.pause_kombi) && !learn {
                        umschalten(&pausiert);
                    } else if trifft(&aktuell.profil_kombi) && nutzt_config && !learn {
                        profil_wechsel_angefragt = true;
                    } else if learn {
                        println!("Taste: {name}");
                        if let Some(k) = klaenge.first().and_then(|v| v.first()) {
                            k.abspielen(&handle, aktuell.lautstaerke);
                        }
                    } else if !pausiert.load(Ordering::SeqCst) {
                        // Erst eine passende Tastenkombi (z. B. "ctrl+z"), sonst die einzelne Taste
                        let kombi_text = (!zusatz.is_empty() && Kombi::zusatz_von(&name).is_none())
                            .then(|| Kombi { zusatz: zusatz.clone(), taste: name.clone() }.als_text());
                        let treffer = kombi_text
                            .and_then(|k| aktuell.sound_fuer_genau(&k))
                            .or_else(|| aktuell.sound_fuer(&name));
                        if let Some(i) = treffer {
                            let s = &aktuell.sounds[i];
                            let frei = zuletzt_gespielt[i]
                                .map_or(true, |t| t.elapsed().as_secs_f32() >= s.wartezeit);
                            // Zufalls-Sound: erst einen der mitmachenden Sounds auswählen
                            let ziel = if !frei {
                                None
                            } else if s.ist_zufall() {
                                let kandidaten: Vec<usize> = aktuell
                                    .sounds
                                    .iter()
                                    .enumerate()
                                    .filter(|(j, t)| !t.ist_zufall() && t.im_zufall && !klaenge[*j].is_empty())
                                    .map(|(j, _)| j)
                                    .collect();
                                sound_auswahl[i]
                                    .naechste(kandidaten.len(), s.modus, &mut zufall)
                                    .map(|k| (kandidaten[k], s.pegel))
                            } else {
                                Some((i, 1.0))
                            };
                            if let Some((j, extra)) = ziel {
                                let t = &aktuell.sounds[j];
                                if let Some(v) = varianten_auswahl[j].naechste(klaenge[j].len(), t.modus, &mut zufall) {
                                    // Tonhöhe leicht variieren, damit es nicht "roboterhaft" klingt
                                    let tempo = 1.0 + t.tonhoehe * zufall.plus_minus_eins();
                                    klaenge[j][v].abspielen_mit(&handle, aktuell.lautstaerke * t.pegel * extra, tempo);
                                    zuletzt_gespielt[i] = Some(Instant::now());
                                    statistik.zaehlen(&name, &t.name);
                                    statistik_geaendert = true;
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
                Befehl::NaechstesProfil => profil_wechsel_angefragt = nutzt_config,
                Befehl::StatistikZuruecksetzen => {
                    statistik::Statistik::zuruecksetzen();
                    statistik = statistik::Statistik::laden();
                    statistik_geaendert = false;
                }
                Befehl::Beenden => {
                    if statistik_geaendert {
                        statistik.speichern();
                    }
                    std::process::exit(0)
                }
            }
        }

        // Nächstes Profil: aus der Datei laden, umschalten, speichern (das Fenster sieht es dann auch)
        if profil_wechsel_angefragt {
            profil_wechsel_angefragt = false;
            if let Some(mut e) = einstellungen::laden() {
                if e.profile.len() > 1 {
                    e.naechstes_profil();
                    if einstellungen::speichern(&e).is_ok() {
                        klang::piep(true).abspielen(&handle, 0.8);
                        letzter_check = Instant::now() - Duration::from_secs(1); // gleich neu laden
                    }
                }
            }
        }

        if statistik_geaendert && statistik_gespeichert.elapsed() >= Duration::from_secs(5) {
            statistik.speichern();
            statistik_geaendert = false;
            statistik_gespeichert = Instant::now();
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
                    varianten_auswahl = vec![Auswahl::default(); neu.sounds.len()];
                    sound_auswahl = vec![Auswahl::default(); neu.sounds.len()];
                    *profil_anzeige.lock().unwrap() = profil_text(&neu);
                    aktuell = neu;
                }
            }
        }
    }
}

/// Für die Taskleiste: Name des aktiven Profils (leer, wenn es nur eins gibt).
fn profil_text(e: &Einstellungen) -> String {
    if e.profile.len() > 1 { e.profil_name().to_string() } else { String::new() }
}
