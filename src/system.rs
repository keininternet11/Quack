//! Alles rund ums Betriebssystem: Hintergrund-Prozess, Autostart, Konsole, Links öffnen.

use std::net::UdpSocket;
use std::time::Duration;

/// Lokaler Port, der als "Quack läuft schon"-Sperre und Stopp-Kanal dient.
/// Nur 127.0.0.1 – keine Verbindung nach außen.
pub const SPERR_PORT: u16 = 47_831;
const STOPP_NACHRICHT: &[u8] = b"quack-stopp";

pub fn laeuft() -> bool {
    UdpSocket::bind(("127.0.0.1", SPERR_PORT)).is_err()
}

/// Holt sich die Sperre. `None` = Quack läuft schon.
/// Hört außerdem auf eine Stopp-Nachricht und beendet dann das Programm.
pub fn sperre_holen() -> Option<UdpSocket> {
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
                    Ok((n, _)) if &buf[..n] == STOPP_NACHRICHT => std::process::exit(0),
                    Ok(_) => {}
                    Err(_) => std::thread::sleep(Duration::from_millis(200)),
                }
            }
        });
    }
    Some(s)
}

/// Bittet ein laufendes Quack, sich zu beenden.
pub fn stoppen() {
    if let Ok(s) = UdpSocket::bind(("127.0.0.1", 0)) {
        let _ = s.send_to(STOPP_NACHRICHT, ("127.0.0.1", SPERR_PORT));
    }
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

#[cfg(not(windows))]
fn andere_quacks_beenden() {}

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

#[cfg(not(windows))]
pub fn autostart_ist_an() -> bool {
    false
}

#[cfg(not(windows))]
pub fn autostart_setzen(_an: bool) -> Result<(), String> {
    Err("Autostart gibt es nur unter Windows".into())
}

pub const AUTOSTART_MOEGLICH: bool = cfg!(windows);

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
