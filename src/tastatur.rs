//! Tastatur abhören (global) und Tastennamen vereinheitlichen.

use std::sync::mpsc;

/// Bringt Tastennamen von Linux (KEY_SPACE), Windows (Space, KeyQ, Return …)
/// und Eingaben auf eine gemeinsame Form, z. B. "space", "q", "enter".
pub fn normalisieren(roh: &str) -> String {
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

/// Schöner Name für die Oberfläche, z. B. "space" -> "Leertaste".
pub fn anzeigename(n: &str) -> String {
    if n.contains('+') {
        if let Some(k) = crate::einstellungen::Kombi::aus_text(n) {
            return k.anzeige();
        }
    }
    let fest = match n {
        "space" => "Leertaste",
        "backspace" => "Rücktaste",
        "enter" | "kpenter" => "Enter",
        "esc" => "Esc",
        "tab" => "Tab",
        "delete" => "Entf",
        "insert" => "Einfg",
        "capslock" => "Feststelltaste",
        "leftshift" => "Shift links",
        "rightshift" => "Shift rechts",
        "leftctrl" => "Strg links",
        "rightctrl" => "Strg rechts",
        "leftalt" => "Alt",
        "rightalt" => "AltGr",
        "leftmeta" | "rightmeta" => "Windows-Taste",
        "up" => "Pfeil hoch",
        "down" => "Pfeil runter",
        "left" => "Pfeil links",
        "right" => "Pfeil rechts",
        "home" => "Pos1",
        "end" => "Ende",
        "pageup" => "Bild hoch",
        "pagedown" => "Bild runter",
        _ => "",
    };
    if !fest.is_empty() {
        return fest.to_string();
    }
    if n.chars().count() == 1 || (n.starts_with('f') && n[1..].chars().all(|c| c.is_ascii_digit()) && n.len() > 1) {
        return n.to_uppercase();
    }
    n.to_string()
}

/// Ein Tastendruck (gedrueckt = true) oder Loslassen (false), Name noch nicht vereinheitlicht.
pub struct Ereignis {
    pub name: String,
    pub gedrueckt: bool,
}

// ================= Linux: evdev (/dev/input) =================
/// Kann Quack mindestens eine Tastatur lesen? (Linux: Gruppe "input" nötig)
#[cfg(target_os = "linux")]
pub fn lesbar() -> bool {
    evdev::enumerate().any(|(_, d)| d.supported_keys().map_or(false, |k| k.contains(evdev::Key::KEY_A)))
}

#[cfg(not(target_os = "linux"))]
pub fn lesbar() -> bool {
    true
}

/// Startet das Abhören. Gibt `false` zurück, wenn keine Tastatur lesbar ist.
#[cfg(target_os = "linux")]
pub fn starten(tx: mpsc::Sender<Ereignis>) -> bool {
    use evdev::{EventType, Key};

    let tastaturen: Vec<_> = evdev::enumerate()
        .map(|(_, d)| d)
        .filter(|d| d.supported_keys().map_or(false, |k| k.contains(Key::KEY_A)))
        .collect();

    if tastaturen.is_empty() {
        return false;
    }

    for mut dev in tastaturen {
        let tx = tx.clone();
        std::thread::spawn(move || loop {
            let Ok(events) = dev.fetch_events() else { break };
            for ev in events {
                // value 1 = gedrückt, 0 = losgelassen, 2 = gehalten/Wiederholung
                if ev.event_type() == EventType::KEY && (ev.value() == 1 || ev.value() == 0) {
                    let name = format!("{:?}", Key::new(ev.code()));
                    let _ = tx.send(Ereignis { name, gedrueckt: ev.value() == 1 });
                }
            }
        });
    }
    true
}

// ================= Windows / macOS: rdev =================
#[cfg(not(target_os = "linux"))]
pub fn starten(tx: mpsc::Sender<Ereignis>) -> bool {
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
                    let _ = tx.send(Ereignis { name, gedrueckt: true });
                }
            }
            EventType::KeyRelease(k) => {
                let name = format!("{:?}", k);
                gedrueckt.lock().unwrap().remove(&name);
                let _ = tx.send(Ereignis { name, gedrueckt: false });
            }
            _ => {}
        });
        if let Err(e) = res {
            eprintln!("Tastatur-Hook fehlgeschlagen: {e:?}");
        }
    });
    true
}
