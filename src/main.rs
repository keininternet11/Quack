//! quack – dein PC quakt, wenn du bestimmte Tasten drückst. 🦆
//!
//! Benutzung:
//!   quack                     -> quakt bei den gespeicherten Tasten (sonst Einstellungen)
//!   quack --einstellen        -> Einstellungen: Tasten für Sound 1 + 2, Autostart an/aus
//!   quack --hintergrund       -> läuft unsichtbar im Hintergrund (für Autostart)
//!   quack q space enter f     -> quakt bei Q, Leertaste, Enter und F (ignoriert Einstellungen)
//!   quack --all               -> quakt bei JEDER Taste
//!   quack --learn             -> zeigt nur die Namen gedrückter Tasten an
//!   quack --sound ente.wav    -> eigene Sounddatei (wav/mp3) für Sound 1
//!   quack --sound2 kuh.mp3    -> eigene Sounddatei für Sound 2
//!
//! Sound 1: --sound > quack.wav/quack.mp3 neben der exe > eingebaute Ente
//! Sound 2: --sound2 > quack2.wav/quack2.mp3 neben der exe > eingebautes Synth-Quaken

use std::collections::HashSet;
use std::io::{Cursor, Write};
use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use rodio::{buffer::SamplesBuffer, Decoder, OutputStream, OutputStreamHandle, Source};

const STANDARD_TASTEN: &[&str] = &["q", "space"];
const STANDARD_TASTEN2: &[&str] = &["backspace"];
const SAMPLE_RATE: u32 = 44_100;
/// Der Entensound wird beim Bauen direkt in die exe eingebaut (quack.wav im Projektordner).
const EINGEBAUTER_SOUND: &[u8] = include_bytes!("../quack.wav");
/// Lokaler Port, der nur als "Quack läuft schon"-Sperre dient (keine Verbindung nach außen).
const SPERR_PORT: u16 = 47_831;
/// Kennzeichnet in tasten.txt die Zeile mit den Tasten für Sound 2.
const SOUND2_MARKE: &str = "sound2:";

// ================= Einstellungen (Datei) =================

#[derive(Clone, PartialEq)]
struct Einstellungen {
    alle: bool,
    tasten: HashSet<String>,
    tasten2: HashSet<String>,
}

fn liste(set: &HashSet<String>, trenner: &str) -> String {
    let mut v: Vec<_> = set.iter().cloned().collect();
    v.sort();
    v.join(trenner)
}

impl Einstellungen {
    fn standard() -> Self {
        Einstellungen {
            alle: false,
            tasten: STANDARD_TASTEN.iter().map(|t| normalisieren(t)).collect(),
            tasten2: STANDARD_TASTEN2.iter().map(|t| normalisieren(t)).collect(),
        }
    }
    fn als_text(&self) -> String {
        let zeile1 = if self.alle { "--all".to_string() } else { liste(&self.tasten, " ") };
        format!("{zeile1}\n{SOUND2_MARKE} {}\n", liste(&self.tasten2, " "))
    }
    fn beschreibung1(&self) -> String {
        if self.alle {
            if self.tasten2.is_empty() { "jede Taste".into() } else { "jede andere Taste".into() }
        } else if self.tasten.is_empty() {
            "(keine)".into()
        } else {
            liste(&self.tasten, ", ")
        }
    }
    fn beschreibung2(&self) -> String {
        if self.tasten2.is_empty() { "(keine)".into() } else { liste(&self.tasten2, ", ") }
    }
    /// Welcher Sound gehört zu dieser Taste? 0 = keiner
    fn sound_fuer(&self, taste: &str) -> u8 {
        if self.tasten2.contains(taste) {
            2
        } else if self.alle || self.tasten.contains(taste) {
            1
        } else {
            0
        }
    }
}

fn config_pfad() -> PathBuf {
    #[cfg(windows)]
    let basis = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let basis = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    basis.unwrap_or_else(|| PathBuf::from(".")).join("Quack").join("tasten.txt")
}

fn config_laden() -> Option<Einstellungen> {
    let text = std::fs::read_to_string(config_pfad()).ok()?;
    let mut e = Einstellungen { alle: false, tasten: HashSet::new(), tasten2: HashSet::new() };
    let mut hat_sound2_zeile = false;
    for zeile in text.lines() {
        let zeile = zeile.trim();
        let (ziel, rest) = match zeile.to_lowercase().strip_prefix(SOUND2_MARKE) {
            Some(r) => {
                hat_sound2_zeile = true;
                (2, r.to_string())
            }
            None => (1, zeile.to_string()),
        };
        for wort in rest.split_whitespace() {
            if wort == "--all" && ziel == 1 {
                e.alle = true;
            } else if ziel == 2 {
                e.tasten2.insert(normalisieren(wort));
            } else {
                e.tasten.insert(normalisieren(wort));
            }
        }
    }
    // Ältere/neue Datei ohne "sound2:"-Zeile -> Standard für Sound 2 (Backspace)
    if !hat_sound2_zeile {
        e.tasten2 = STANDARD_TASTEN2
            .iter()
            .map(|t| normalisieren(t))
            .filter(|t| !e.tasten.contains(t))
            .collect();
    }
    Some(e)
}

fn config_speichern(e: &Einstellungen) -> std::io::Result<()> {
    let p = config_pfad();
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(p, e.als_text())
}

fn config_zeit() -> Option<SystemTime> {
    std::fs::metadata(config_pfad()).and_then(|m| m.modified()).ok()
}

fn quack_laeuft_schon() -> bool {
    std::net::UdpSocket::bind(("127.0.0.1", SPERR_PORT)).is_err()
}

// ================= Sounds =================

enum Klang {
    Datei(Arc<Vec<u8>>),
    Synth(Arc<Vec<f32>>),
}

impl Klang {
    fn laden(pfad: Option<String>, dateiname: &str, ersatz: Klang) -> Klang {
        pfad.or_else(|| sound_suchen(dateiname))
            .and_then(|p| std::fs::read(&p).ok())
            .map(|b| Klang::Datei(Arc::new(b)))
            .unwrap_or(ersatz)
    }
    fn abspielen(&self, handle: &OutputStreamHandle) {
        match self {
            Klang::Datei(bytes) => match Decoder::new(Cursor::new(bytes.as_ref().clone())) {
                Ok(src) => {
                    let _ = handle.play_raw(src.convert_samples());
                }
                Err(e) => eprintln!("Sounddatei kaputt: {e}"),
            },
            Klang::Synth(samples) => {
                let _ = handle.play_raw(SamplesBuffer::new(1, SAMPLE_RATE, samples.as_ref().clone()));
            }
        }
    }
}

// ================= main =================

fn main() {
    let mut learn = false;
    let mut all = false;
    let mut einstellen = false;
    let mut hintergrund = false;
    let mut sound_pfad: Option<String> = None;
    let mut sound2_pfad: Option<String> = None;
    let mut cli_tasten: HashSet<String> = HashSet::new();

    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--learn" | "-l" => learn = true,
            "--all" | "-a" => all = true,
            "--einstellen" | "--settings" | "-e" => einstellen = true,
            "--hintergrund" | "--background" | "-b" => hintergrund = true,
            "--sound" | "-s" => sound_pfad = args.next(),
            "--sound2" => sound2_pfad = args.next(),
            "--help" | "-h" => {
                println!("quack [--einstellen] [--hintergrund] [--learn] [--all] [--sound datei] [--sound2 datei] [tasten...]");
                return;
            }
            t => {
                cli_tasten.insert(normalisieren(t));
            }
        }
    }

    if einstellen {
        einstellungen_menue();
        return;
    }

    // Tasten kommen von der Kommandozeile – oder aus der Einstellungsdatei
    let nutzt_config = cli_tasten.is_empty() && !all && !learn;
    let mut aktuell = if nutzt_config {
        match config_laden() {
            Some(e) => e,
            None if !hintergrund => {
                println!("Willkommen bei Quack! Lass uns erst einstellen, wann es quaken soll.\n");
                einstellungen_menue();
                return;
            }
            None => Einstellungen::standard(),
        }
    } else {
        Einstellungen { alle: all, tasten: cli_tasten, tasten2: HashSet::new() }
    };

    // Nur eine Quack-Instanz gleichzeitig (sonst quakt es doppelt)
    let _sperre = if learn {
        None
    } else {
        match std::net::UdpSocket::bind(("127.0.0.1", SPERR_PORT)) {
            Ok(s) => Some(s),
            Err(_) => {
                if !hintergrund {
                    println!("Quack läuft schon! Änderungen an den Tasten machst du mit: quack --einstellen");
                    std::thread::sleep(Duration::from_secs(4));
                }
                return;
            }
        }
    };

    if hintergrund {
        konsole_verstecken();
    }

    // ---------- Sounds vorbereiten ----------
    let (_stream, handle) = OutputStream::try_default().expect("Kein Audio-Ausgabegerät gefunden");
    let sound1 = Klang::laden(sound_pfad, "quack", Klang::Datei(Arc::new(EINGEBAUTER_SOUND.to_vec())));
    let sound2 = Klang::laden(sound2_pfad, "quack2", Klang::Synth(Arc::new(quak_erzeugen())));

    // ---------- Tastatur abhören ----------
    let (tx, rx) = mpsc::channel::<String>();
    tastatur_starten(tx);

    if learn {
        println!("Lern-Modus: Drück Tasten, ich zeig dir ihre Namen. (Strg+C zum Beenden)");
    } else {
        println!("🦆 Sound 1 bei: {}", aktuell.beschreibung1());
        println!("🦆 Sound 2 bei: {}", aktuell.beschreibung2());
        println!("   (Strg+C zum Beenden)");
        if nutzt_config {
            println!("   Tasten ändern: quack --einstellen (Änderungen gelten sofort)");
        }
    }

    let mut letzte_zeit = config_zeit();
    let mut letzter_check = std::time::Instant::now();

    loop {
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(name) => {
                let name = normalisieren(&name);
                if learn {
                    println!("Taste: {name}");
                    sound1.abspielen(&handle);
                } else {
                    match aktuell.sound_fuer(&name) {
                        1 => sound1.abspielen(&handle),
                        2 => sound2.abspielen(&handle),
                        _ => {}
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }

        // Einstellungsdatei geändert? -> sofort übernehmen
        if nutzt_config && letzter_check.elapsed() >= Duration::from_secs(1) {
            letzter_check = std::time::Instant::now();
            let zeit = config_zeit();
            if zeit != letzte_zeit {
                letzte_zeit = zeit;
                if let Some(neu) = config_laden() {
                    if neu != aktuell {
                        aktuell = neu;
                        println!("🦆 Neu – Sound 1: {} | Sound 2: {}", aktuell.beschreibung1(), aktuell.beschreibung2());
                    }
                }
            }
        }
    }
}

// ================= Einstellungs-Menü =================

fn zeile_lesen() -> String {
    let mut s = String::new();
    match std::io::stdin().read_line(&mut s) {
        Ok(0) | Err(_) => std::process::exit(0), // keine Konsole mehr -> beenden
        Ok(_) => s.trim().to_string(),
    }
}

/// Nimmt gedrückte Tasten auf, bis Enter kommt.
fn tasten_aufnehmen(rx: &mpsc::Receiver<String>, sound: u8) -> HashSet<String> {
    std::thread::sleep(Duration::from_millis(150));
    while rx.try_recv().is_ok() {} // alte Tastendrücke (z. B. vom Menü) wegwerfen

    println!("\nDrück jetzt alle Tasten, bei denen Sound {sound} kommen soll.");
    println!("Fertig? Dann drück ENTER.");
    let mut neu = HashSet::new();
    for name in rx.iter() {
        let name = normalisieren(&name);
        if name == "enter" || name == "kpenter" {
            break;
        }
        if neu.insert(name.clone()) {
            println!("  + {name}");
        }
    }
    let _ = zeile_lesen(); // getippte Zeichen + Enter aus der Konsole schlucken
    neu
}

fn tasten_eintippen(sound: u8) -> HashSet<String> {
    print!("Tasten für Sound {sound} (mit Leerzeichen getrennt, leer = keine): ");
    let _ = std::io::stdout().flush();
    zeile_lesen().split_whitespace().map(normalisieren).collect()
}

fn einstellungen_menue() {
    let mut e = config_laden().unwrap_or_else(Einstellungen::standard);

    // Tastatur-Abhörer einmal starten; benutzt wird er nur beim Aufnehmen
    let (tx, rx) = mpsc::channel::<String>();
    let mut tx = Some(tx);
    let mut abhoerer_starten = || {
        if let Some(t) = tx.take() {
            tastatur_starten(t);
            std::thread::sleep(Duration::from_millis(300));
        }
    };

    loop {
        println!();
        println!("================ 🦆 Quack-Einstellungen ================");
        println!("  Sound 1 (Ente):   {}", e.beschreibung1());
        println!("  Sound 2:          {}", e.beschreibung2());
        println!("  Autostart:        {}", if autostart_ist_an() { "AN" } else { "AUS" });
        println!("--------------------------------------------------------");
        println!("  1) Tasten für Sound 1 aufnehmen (einfach drücken)");
        println!("  2) Tasten für Sound 1 eintippen (z. B. q space enter)");
        println!("  3) Sound 1 bei JEDER Taste");
        println!("  4) Tasten für Sound 2 aufnehmen (einfach drücken)");
        println!("  5) Tasten für Sound 2 eintippen");
        println!("  6) Autostart mit Windows an/aus");
        println!("  7) Speichern und Quack starten");
        println!("  8) Speichern und schließen");
        println!("  0) Abbrechen (nichts speichern)");
        print!("Deine Wahl: ");
        let _ = std::io::stdout().flush();

        match zeile_lesen().as_str() {
            w @ ("1" | "2") => {
                let neu = if w == "1" {
                    abhoerer_starten();
                    tasten_aufnehmen(&rx, 1)
                } else {
                    tasten_eintippen(1)
                };
                if neu.is_empty() && w == "1" {
                    println!("Keine Taste aufgenommen – alles bleibt wie es war.");
                } else {
                    // eine Taste kann nur einen Sound haben
                    e.tasten2.retain(|t| !neu.contains(t));
                    e.alle = false;
                    e.tasten = neu;
                    println!("Sound 1 bei: {}", e.beschreibung1());
                }
            }
            "3" => {
                e.alle = true;
                println!("Okay, Sound 1 kommt jetzt bei jeder Taste (außer den Sound-2-Tasten). 🦆🦆🦆");
            }
            w @ ("4" | "5") => {
                let neu = if w == "4" {
                    abhoerer_starten();
                    tasten_aufnehmen(&rx, 2)
                } else {
                    tasten_eintippen(2)
                };
                if neu.is_empty() && w == "4" {
                    println!("Keine Taste aufgenommen – alles bleibt wie es war.");
                } else {
                    e.tasten.retain(|t| !neu.contains(t));
                    e.tasten2 = neu;
                    println!("Sound 2 bei: {}", e.beschreibung2());
                }
            }
            "6" => {
                let neu = !autostart_ist_an();
                match autostart_setzen(neu) {
                    Ok(()) => println!("Autostart ist jetzt {}.", if neu { "AN" } else { "AUS" }),
                    Err(err) => println!("Autostart konnte nicht geändert werden: {err}"),
                }
            }
            wahl @ ("7" | "8") => {
                match config_speichern(&e) {
                    Ok(()) => println!("Gespeichert! Sound 1: {} | Sound 2: {}", e.beschreibung1(), e.beschreibung2()),
                    Err(err) => {
                        println!("Speichern fehlgeschlagen: {err}");
                        continue;
                    }
                }
                if quack_laeuft_schon() {
                    println!("Quack läuft schon und übernimmt die neuen Tasten sofort.");
                } else if wahl == "7" {
                    match im_hintergrund_starten() {
                        Ok(()) => println!("Quack läuft jetzt im Hintergrund. 🦆"),
                        Err(err) => println!("Konnte Quack nicht starten: {err}"),
                    }
                }
                std::thread::sleep(Duration::from_millis(1500));
                return;
            }
            "0" => return,
            _ => println!("Bitte 0–8 eingeben."),
        }
    }
}

fn im_hintergrund_starten() -> std::io::Result<()> {
    let exe = std::env::current_exe()?;
    let mut cmd = std::process::Command::new(&exe);
    cmd.arg("--hintergrund");
    if let Some(d) = exe.parent() {
        cmd.current_dir(d);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        cmd.creation_flags(DETACHED_PROCESS);
    }
    cmd.stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
}

// ================= Autostart & Konsole (Windows) =================

#[cfg(windows)]
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

#[cfg(windows)]
fn autostart_ist_an() -> bool {
    std::process::Command::new("reg")
        .args(["query", RUN_KEY, "/v", "Quack"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(windows)]
fn autostart_setzen(an: bool) -> Result<(), String> {
    let mut cmd = std::process::Command::new("reg");
    if an {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let wert = format!("\"{}\" --hintergrund", exe.display());
        cmd.args(["add", RUN_KEY, "/v", "Quack", "/t", "REG_SZ", "/d", wert.as_str(), "/f"]);
    } else {
        cmd.args(["delete", RUN_KEY, "/v", "Quack", "/f"]);
    }
    let status = cmd
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() { Ok(()) } else { Err("reg.exe meldet einen Fehler".into()) }
}

#[cfg(windows)]
fn konsole_verstecken() {
    #[link(name = "kernel32")]
    extern "system" {
        fn FreeConsole() -> i32;
    }
    unsafe {
        FreeConsole();
    }
}

#[cfg(not(windows))]
fn autostart_ist_an() -> bool {
    false
}

#[cfg(not(windows))]
fn autostart_setzen(_an: bool) -> Result<(), String> {
    Err("Autostart gibt es nur unter Windows".into())
}

#[cfg(not(windows))]
fn konsole_verstecken() {}
/// Sucht <name>.wav bzw. <name>.mp3 im aktuellen Ordner und neben der exe.
fn sound_suchen(name: &str) -> Option<String> {
    let mut ordner = vec![std::path::PathBuf::from(".")];
    if let Some(exe_dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
        ordner.push(exe_dir);
    }
    for o in ordner {
        for endung in ["wav", "mp3"] {
            let p = o.join(format!("{name}.{endung}"));
            if p.exists() {
                return Some(p.to_string_lossy().into_owned());
            }
        }
    }
    None
}

/// Bringt Tastennamen von Linux (KEY_SPACE), Windows (Space, KeyQ, Return …)
/// und deiner Eingabe auf eine gemeinsame Form, z. B. "space", "q", "enter".
fn normalisieren(roh: &str) -> String {
    let mut s = roh.trim().to_lowercase().replace('_', "");
    if let Some(rest) = s.strip_prefix("key") {
        if !rest.is_empty() {
            s = rest.to_string();
        }
    }
    let alias = match s.as_str() {
        "return" => "enter",
        "escape" => "esc",
        "leer" | "leertaste" => "space",
        "shiftleft" | "shift" => "leftshift",
        "shiftright" | "rightshift" => "rightshift",
        "controlleft" | "ctrl" | "strg" => "leftctrl",
        "controlright" => "rightctrl",
        "alt" => "leftalt",
        "altgr" => "rightalt",
        "metaleft" | "win" | "super" => "leftmeta",
        "metaright" => "rightmeta",
        "uparrow" => "up",
        "downarrow" => "down",
        "leftarrow" => "left",
        "rightarrow" => "right",
        _ => "",
    };
    if !alias.is_empty() {
        return alias.to_string();
    }
    // rdev nennt Ziffern "Num1" -> "1"
    if let Some(d) = s.strip_prefix("num") {
        if d.len() == 1 && d.chars().all(|c| c.is_ascii_digit()) {
            return d.to_string();
        }
    }
    s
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

// ================= Linux: evdev (/dev/input) =================
#[cfg(target_os = "linux")]
fn tastatur_starten(tx: mpsc::Sender<String>) {
    use evdev::{EventType, Key};

    let tastaturen: Vec<_> = evdev::enumerate()
        .map(|(_, d)| d)
        .filter(|d| d.supported_keys().map_or(false, |k| k.contains(Key::KEY_A)))
        .collect();

    if tastaturen.is_empty() {
        eprintln!(
            "Keine Tastatur lesbar! Du musst in der Gruppe 'input' sein:\n  \
             sudo usermod -aG input $USER\nund dich danach einmal ab- und wieder anmelden."
        );
        std::process::exit(1);
    }

    for mut dev in tastaturen {
        let tx = tx.clone();
        std::thread::spawn(move || loop {
            let Ok(events) = dev.fetch_events() else { break };
            for ev in events {
                // value 1 = gedrückt (0 = losgelassen, 2 = gehalten/Wiederholung)
                if ev.event_type() == EventType::KEY && ev.value() == 1 {
                    let _ = tx.send(format!("{:?}", Key::new(ev.code())));
                }
            }
        });
    }
}

// ================= Windows / macOS: rdev =================
#[cfg(not(target_os = "linux"))]
fn tastatur_starten(tx: mpsc::Sender<String>) {
    use rdev::{listen, EventType};
    use std::collections::HashSet;
    use std::sync::Mutex;

    std::thread::spawn(move || {
        // gehaltene Tasten merken, damit Auto-Repeat nicht dauerquakt
        let gedrueckt = Mutex::new(HashSet::new());
        let res = listen(move |ev| match ev.event_type {
            EventType::KeyPress(k) => {
                let name = format!("{:?}", k);
                if gedrueckt.lock().unwrap().insert(name.clone()) {
                    let _ = tx.send(name);
                }
            }
            EventType::KeyRelease(k) => {
                gedrueckt.lock().unwrap().remove(&format!("{:?}", k));
            }
            _ => {}
        });
        if let Err(e) = res {
            eprintln!("Tastatur-Hook fehlgeschlagen: {e:?}");
        }
    });
}
