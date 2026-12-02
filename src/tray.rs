//! Kleine Ente unten rechts in der Taskleiste (neben der Uhr).
//! Rechtsklick: Fenster öffnen, Pausieren/Fortsetzen, Beenden.

#![cfg_attr(not(windows), allow(dead_code))]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIconBuilder};

use crate::bild;
use crate::system::{self, Befehl};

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
    let profil_text = |p: &str| {
        if p.is_empty() { "Profil wechseln".to_string() } else { format!("Profil wechseln (jetzt: {p})") }
    };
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
#[cfg(windows)]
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

#[cfg(not(windows))]
fn nachrichten_verarbeiten() {}
