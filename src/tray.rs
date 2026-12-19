//! Kleine Ente in der Taskleiste (Windows: neben der Uhr, Linux/KDE: im Systemabschnitt).
//! Rechtsklick: Fenster öffnen, Pausieren/Fortsetzen, Profil wechseln, Beenden.

#[cfg(windows)]
pub use windows::starten;
#[cfg(target_os = "linux")]
pub use linux::starten;

fn profil_text(p: &str) -> String {
    if p.is_empty() { "Profil wechseln".to_string() } else { format!("Profil wechseln (jetzt: {p})") }
}

// ================= Windows: tray-icon =================
#[cfg(windows)]
mod windows {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::Sender;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, TrayIconBuilder};

    use crate::bild;
    use crate::system::{self, Befehl};
    use super::profil_text;

    /// Startet das Taskleisten-Symbol in einem eigenen Thread.
    pub fn starten(befehle: Sender<Befehl>, pausiert: Arc<AtomicBool>, profil: Arc<Mutex<String>>) {
        std::thread::spawn(move || {
            if let Err(e) = laufen(befehle, pausiert, profil) {
                eprintln!("Taskleisten-Symbol geht nicht: {e}");
            }
        });
    }

    fn icon(grau: bool) -> Result<Icon, Box<dyn std::error::Error>> {
        Ok(Icon::from_rgba(bild::ente_rgba(32, grau), 32, 32)?)
    }

    fn laufen(
        befehle: Sender<Befehl>,
        pausiert: Arc<AtomicBool>,
        profil: Arc<Mutex<String>>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut profil_vorher = profil.lock().map(|p| p.clone()).unwrap_or_default();
        let oeffnen = MenuItem::new("Quack-Fenster öffnen", true, None);
        let pause = MenuItem::new("Pausieren", true, None);
        let profil_punkt = MenuItem::new(profil_text(&profil_vorher), !profil_vorher.is_empty(), None);
        let beenden = MenuItem::new("Quack beenden", true, None);
        let menu = Menu::new();
        menu.append_items(&[&oeffnen, &pause, &profil_punkt, &PredefinedMenuItem::separator(), &beenden])?;

        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Quack – läuft")
            .with_icon(icon(false)?)
            .build()?;

        let mut war_pausiert = false;
        loop {
            nachrichten_verarbeiten();

            while let Ok(ev) = MenuEvent::receiver().try_recv() {
                if ev.id == *oeffnen.id() {
                    system::fenster_oeffnen();
                } else if ev.id == *pause.id() {
                    let _ = befehle.send(Befehl::PauseUmschalten);
                } else if ev.id == *profil_punkt.id() {
                    let _ = befehle.send(Befehl::NaechstesProfil);
                } else if ev.id == *beenden.id() {
                    let _ = befehle.send(Befehl::Beenden);
                }
            }

            let jetzt = profil.lock().map(|p| p.clone()).unwrap_or_default();
            if jetzt != profil_vorher {
                profil_punkt.set_text(profil_text(&jetzt));
                profil_punkt.set_enabled(!jetzt.is_empty());
                profil_vorher = jetzt;
            }

            let p = pausiert.load(Ordering::SeqCst);
            if p != war_pausiert {
                war_pausiert = p;
                pause.set_text(if p { "Fortsetzen" } else { "Pausieren" });
                tray.set_icon(Some(icon(p)?))?;
                tray.set_tooltip(Some(if p { "Quack – pausiert" } else { "Quack – läuft" }))?;
            }

            std::thread::sleep(Duration::from_millis(40));
        }
    }

    /// Windows braucht eine Nachrichtenschleife, damit das Symbol auf Klicks reagiert.
    fn nachrichten_verarbeiten() {
        use std::ffi::c_void;

        #[repr(C)]
        struct Msg {
            hwnd: *mut c_void,
            message: u32,
            wparam: usize,
            lparam: isize,
            time: u32,
            pt_x: i32,
            pt_y: i32,
            reserviert: [u32; 4],
        }
        #[link(name = "user32")]
        extern "system" {
            fn PeekMessageW(msg: *mut Msg, hwnd: *mut c_void, min: u32, max: u32, entfernen: u32) -> i32;
            fn TranslateMessage(msg: *const Msg) -> i32;
            fn DispatchMessageW(msg: *const Msg) -> isize;
        }
        const PM_REMOVE: u32 = 0x0001;
        unsafe {
            let mut m: Msg = std::mem::zeroed();
            while PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }
}

// ================= Linux: StatusNotifierItem (KDE Plasma & Co.) =================
// Läuft über D-Bus, braucht kein GTK und keine Zusatz-Bibliothek.
#[cfg(target_os = "linux")]
mod linux {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::Sender;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use ksni::blocking::TrayMethods;

    use super::profil_text;
    use crate::bild;
    use crate::system::{self, Befehl};

    struct Ente {
        befehle: Sender<Befehl>,
        pausiert: bool,
        profil: String,
    }

    /// Ente als ARGB-Bilder in mehreren Größen.
    fn bilder(grau: bool) -> Vec<ksni::Icon> {
        [22u32, 32, 64]
            .iter()
            .map(|&g| {
                let rgba = bild::ente_rgba(g, grau);
                let mut data = Vec::with_capacity(rgba.len());
                for px in rgba.chunks_exact(4) {
                    data.extend_from_slice(&[px[3], px[0], px[1], px[2]]);
                }
                ksni::Icon { width: g as i32, height: g as i32, data }
            })
            .collect()
    }

    impl ksni::Tray for Ente {
        fn id(&self) -> String {
            "quack".into()
        }
        fn title(&self) -> String {
            "Quack".into()
        }
        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            bilder(self.pausiert)
        }
        fn tool_tip(&self) -> ksni::ToolTip {
            ksni::ToolTip {
                title: if self.pausiert { "Quack – pausiert" } else { "Quack – läuft" }.into(),
                ..Default::default()
            }
        }
        /// Linksklick öffnet das Quack-Fenster.
        fn activate(&mut self, _x: i32, _y: i32) {
            system::fenster_oeffnen();
        }
        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            use ksni::menu::StandardItem;
            // Unterstriche wären sonst Tastenkürzel im Menü
            let profil = profil_text(&self.profil).replace('_', "__");
            vec![
                StandardItem {
                    label: "Quack-Fenster öffnen".into(),
                    activate: Box::new(|_: &mut Self| system::fenster_oeffnen()),
                    ..Default::default()
                }
                .into(),
                StandardItem {
                    label: if self.pausiert { "Fortsetzen" } else { "Pausieren" }.into(),
                    activate: Box::new(|t: &mut Self| {
                        let _ = t.befehle.send(Befehl::PauseUmschalten);
                    }),
                    ..Default::default()
                }
                .into(),
                StandardItem {
                    label: profil,
                    enabled: !self.profil.is_empty(),
                    activate: Box::new(|t: &mut Self| {
                        let _ = t.befehle.send(Befehl::NaechstesProfil);
                    }),
                    ..Default::default()
                }
                .into(),
                ksni::MenuItem::Separator,
                StandardItem {
                    label: "Quack beenden".into(),
                    activate: Box::new(|t: &mut Self| {
                        let _ = t.befehle.send(Befehl::Beenden);
                    }),
                    ..Default::default()
                }
                .into(),
            ]
        }
    }

    /// Startet die Ente in einem eigenen Thread.
    pub fn starten(befehle: Sender<Befehl>, pausiert: Arc<AtomicBool>, profil: Arc<Mutex<String>>) {
        std::thread::spawn(move || {
            let lies_profil = || profil.lock().map(|p| p.clone()).unwrap_or_default();
            let mut war_pausiert = pausiert.load(Ordering::SeqCst);
            let mut profil_vorher = lies_profil();
            let ente = Ente { befehle, pausiert: war_pausiert, profil: profil_vorher.clone() };
            // Beim Autostart ist die Kontrollleiste evtl. noch nicht da: dann meldet
            // sich die Ente an, sobald sie auftaucht.
            let handle = match ente.assume_sni_available(true).spawn() {
                Ok(h) => h,
                Err(e) => {
                    eprintln!("Taskleisten-Symbol geht nicht: {e}");
                    return;
                }
            };
            loop {
                std::thread::sleep(Duration::from_millis(200));
                if handle.is_closed() {
                    break;
                }
                let p = pausiert.load(Ordering::SeqCst);
                let pr = lies_profil();
                if p != war_pausiert || pr != profil_vorher {
                    let neu = pr.clone();
                    handle.update(move |t| {
                        t.pausiert = p;
                        t.profil = neu;
                    });
                    war_pausiert = p;
                    profil_vorher = pr;
                }
            }
        });
    }
}
