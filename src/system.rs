//! Alles rund ums Betriebssystem: Hintergrund-Prozess, Autostart, Konsole, Links öffnen.

use std::net::UdpSocket;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::Duration;

/// Lokaler Port, der als "Quack läuft schon"-Sperre und als Kanal für Befehle dient
/// (Stoppen, Pausieren, Status). Nur 127.0.0.1 – keine Verbindung nach außen.
pub const SPERR_PORT: u16 = 47_831;
const STOPP_NACHRICHT: &[u8] = b"quack-stopp";
const PAUSE_NACHRICHT: &[u8] = b"quack-pause";
const STATUS_NACHRICHT: &[u8] = b"quack-status";
const PROFIL_NACHRICHT: &[u8] = b"quack-profil";
const STAT_RESET_NACHRICHT: &[u8] = b"quack-stat-reset";

/// Befehle an den laufenden Quak-Motor.
pub enum Befehl {
    PauseUmschalten,
    NaechstesProfil,
    StatistikZuruecksetzen,
    Beenden,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Status {
    Aus,
    Aktiv,
    Pausiert,
}

pub fn laeuft() -> bool {
    UdpSocket::bind(("127.0.0.1", SPERR_PORT)).is_err()
}

/// Holt sich die Sperre. `None` = Quack läuft schon.
/// Hört außerdem auf Befehle von außen (Fenster, "quack --stoppen").
pub fn sperre_holen(befehle: Sender<Befehl>, pausiert: Arc<AtomicBool>) -> Option<UdpSocket> {
    // ein paar Versuche, falls das Quack-Fenster gerade kurz den Status prüft
    let mut s = None;
    for _ in 0..4 {
        if let Ok(sock) = UdpSocket::bind(("127.0.0.1", SPERR_PORT)) {
            s = Some(sock);
            break;
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    let s = s?;
    if let Ok(lauscher) = s.try_clone() {
        std::thread::spawn(move || {
            let mut buf = [0u8; 32];
            loop {
                match lauscher.recv_from(&mut buf) {
                    Ok((n, absender)) => match &buf[..n] {
                        STOPP_NACHRICHT => std::process::exit(0),
                        PAUSE_NACHRICHT => {
                            let _ = befehle.send(Befehl::PauseUmschalten);
                        }
                        PROFIL_NACHRICHT => {
                            let _ = befehle.send(Befehl::NaechstesProfil);
                        }
                        STAT_RESET_NACHRICHT => {
                            let _ = befehle.send(Befehl::StatistikZuruecksetzen);
                        }
                        STATUS_NACHRICHT => {
                            let antwort: &[u8] = if pausiert.load(Ordering::SeqCst) { b"pausiert" } else { b"aktiv" };
                            let _ = lauscher.send_to(antwort, absender);
                        }
                        _ => {}
                    },
                    Err(_) => std::thread::sleep(Duration::from_millis(100)),
                }
            }
        });
    }
    Some(s)
}

fn senden(nachricht: &[u8]) -> Option<UdpSocket> {
    let s = UdpSocket::bind(("127.0.0.1", 0)).ok()?;
    s.connect(("127.0.0.1", SPERR_PORT)).ok()?;
    s.send(nachricht).ok()?;
    Some(s)
}

/// Bittet ein laufendes Quack, sich zu beenden.
pub fn stoppen() {
    let _ = senden(STOPP_NACHRICHT);
}

/// Pausiert ein laufendes Quack bzw. setzt es fort.
pub fn pause_umschalten() {
    let _ = senden(PAUSE_NACHRICHT);
}

/// Setzt die Statistik zurück (über ein laufendes Quack, sonst direkt).
pub fn statistik_zuruecksetzen() {
    if status() == Status::Aus {
        crate::statistik::Statistik::zuruecksetzen();
    } else {
        let _ = senden(STAT_RESET_NACHRICHT);
    }
}

#[allow(dead_code)]
pub fn naechstes_profil() {
    let _ = senden(PROFIL_NACHRICHT);
}

/// Fragt den laufenden Quak-Motor, wie es ihm geht.
pub fn status() -> Status {
    if let Some(s) = senden(STATUS_NACHRICHT) {
        let _ = s.set_read_timeout(Some(Duration::from_millis(250)));
        let mut buf = [0u8; 16];
        if let Ok(n) = s.recv(&mut buf) {
            return if &buf[..n] == b"pausiert" { Status::Pausiert } else { Status::Aktiv };
        }
    }
    // Keine Antwort (z. B. ältere Quack-Version): nur prüfen, ob der Port belegt ist
    if laeuft() { Status::Aktiv } else { Status::Aus }
}

/// Stoppt Quack und wartet, bis es wirklich aus ist (notfalls hart beenden).
pub fn stoppen_sicher() {
    if !laeuft() {
        return;
    }
    stoppen();
    let start = std::time::Instant::now();
    while laeuft() && start.elapsed() < Duration::from_millis(2000) {
        std::thread::sleep(Duration::from_millis(100));
    }
    if laeuft() {
        andere_quacks_beenden();
        std::thread::sleep(Duration::from_millis(400));
    }
}

/// Startet Quack im Hintergrund (neu), damit neue Einstellungen sicher gelten.
pub fn neu_starten() {
    stoppen_sicher();
    let _ = im_hintergrund_starten();
}

/// Beendet alle anderen quack.exe-Prozesse (nicht dieses Fenster).
#[cfg(windows)]
fn andere_quacks_beenden() {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let filter = format!("PID ne {}", std::process::id());
    let _ = std::process::Command::new("taskkill")
        .args(["/F", "/IM", "quack.exe", "/FI", filter.as_str()])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

/// Linux: alle anderen Prozesse namens "quack" beenden (über /proc).
#[cfg(not(windows))]
fn andere_quacks_beenden() {
    let ich = std::process::id().to_string();
    let Ok(eintraege) = std::fs::read_dir("/proc") else { return };
    for e in eintraege.flatten() {
        let pid = e.file_name().to_string_lossy().to_string();
        if pid == ich || !pid.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let name = std::fs::read_to_string(e.path().join("comm")).unwrap_or_default();
        if name.trim() == "quack" {
            let _ = std::process::Command::new("kill")
                .args(["-KILL", pid.as_str()])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status();
        }
    }
}

pub fn im_hintergrund_starten() -> std::io::Result<()> {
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

/// Öffnet das Quack-Fenster (neuer Prozess derselben exe ohne Angaben).
pub fn fenster_oeffnen() {
    if let Ok(exe) = std::env::current_exe() {
        let mut cmd = std::process::Command::new(&exe);
        if let Some(d) = exe.parent() {
            cmd.current_dir(d);
        }
        let _ = cmd.spawn();
    }
}

/// Öffnet eine Datei oder Webseite mit dem Standardprogramm.
pub fn oeffnen(ziel: &str) {
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer.exe").arg(ziel).spawn();
    #[cfg(not(windows))]
    let _ = std::process::Command::new("xdg-open").arg(ziel).spawn();
}

// ================= Autostart (Windows) =================

#[cfg(windows)]
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

#[cfg(windows)]
fn reg() -> std::process::Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut c = std::process::Command::new("reg");
    c.creation_flags(CREATE_NO_WINDOW)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    c
}

#[cfg(windows)]
pub fn autostart_ist_an() -> bool {
    reg()
        .args(["query", RUN_KEY, "/v", "Quack"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(windows)]
pub fn autostart_setzen(an: bool) -> Result<(), String> {
    let mut cmd = reg();
    if an {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let wert = format!("\"{}\" --hintergrund", exe.display());
        cmd.args(["add", RUN_KEY, "/v", "Quack", "/t", "REG_SZ", "/d", wert.as_str(), "/f"]);
    } else {
        cmd.args(["delete", RUN_KEY, "/v", "Quack", "/f"]);
    }
    let status = cmd.status().map_err(|e| e.to_string())?;
    if status.success() { Ok(()) } else { Err("reg.exe meldet einen Fehler".into()) }
}

// ================= Autostart (Linux) =================
// Eine .desktop-Datei in ~/.config/autostart startet Quack bei der Anmeldung
// (KDE Plasma, GNOME, XFCE … machen das alle so).

#[cfg(not(windows))]
fn autostart_datei() -> Option<std::path::PathBuf> {
    let basis = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))?;
    Some(basis.join("autostart").join("quack.desktop"))
}

#[cfg(not(windows))]
pub fn autostart_ist_an() -> bool {
    autostart_datei().map_or(false, |p| p.exists())
}

#[cfg(not(windows))]
pub fn autostart_setzen(an: bool) -> Result<(), String> {
    let datei = autostart_datei().ok_or("Kein Home-Ordner gefunden")?;
    if an {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        if let Some(ordner) = datei.parent() {
            std::fs::create_dir_all(ordner).map_err(|e| e.to_string())?;
        }
        let inhalt = format!(
            "[Desktop Entry]\nType=Application\nName=Quack\nComment=Quack im Hintergrund\n\
             Exec=\"{}\" --hintergrund\nIcon=quack\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
            exe.display()
        );
        std::fs::write(&datei, inhalt).map_err(|e| e.to_string())
    } else if datei.exists() {
        std::fs::remove_file(&datei).map_err(|e| e.to_string())
    } else {
        Ok(())
    }
}

pub const AUTOSTART_MOEGLICH: bool = cfg!(any(windows, target_os = "linux"));

// ================= Konsole =================
// Die exe hat unter Windows kein Konsolenfenster. Für Kommandozeilen-Befehle
// (z. B. --learn) hängen wir uns an das Fenster an, aus dem gestartet wurde.

#[cfg(windows)]
pub fn konsole_anhaengen() {
    #[link(name = "kernel32")]
    extern "system" {
        fn AttachConsole(id: u32) -> i32;
        fn AllocConsole() -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = 0xFFFF_FFFF;
    unsafe {
        if AttachConsole(ATTACH_PARENT_PROCESS) == 0 {
            AllocConsole();
        }
    }
    println!();
}

#[cfg(not(windows))]
pub fn konsole_anhaengen() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_und_pause_ueber_udp() {
        assert!(status() == Status::Aus);
        let pausiert = Arc::new(AtomicBool::new(false));
        let (tx, rx) = std::sync::mpsc::channel();
        let _sperre = sperre_holen(tx, pausiert.clone()).expect("Sperre");
        assert!(laeuft());
        assert!(status() == Status::Aktiv);
        pause_umschalten();
        assert!(matches!(rx.recv_timeout(Duration::from_secs(1)), Ok(Befehl::PauseUmschalten)));
        pausiert.store(true, Ordering::SeqCst);
        assert!(status() == Status::Pausiert);
    }
}
