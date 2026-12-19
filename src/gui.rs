//! Das Quack-Fenster: alles einstellen, ohne Konsole.

use std::collections::HashMap;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{self, pos2, vec2, Color32, RichText, Rounding, Sense, Stroke};
use rodio::{OutputStream, OutputStreamHandle};

mod brett;
mod seiten;
mod werkzeuge;

use crate::auswahl::{Auswahl, Zufall};
use crate::einstellungen::{self, Eingebaut, Einstellungen, Kombi, Modus, Quelle, SoundEintrag};
use crate::klang::{self, Klang};
use crate::system::{self, Status};
use crate::tastatur::{self, anzeigename, normalisieren};

// ---------- Farben ----------
const HINTERGRUND: Color32 = Color32::from_rgb(0xEE, 0xF7, 0xFF);
const HIMMEL: Color32 = Color32::from_rgb(0xCF, 0xEB, 0xFF);
const KARTE: Color32 = Color32::WHITE;
const LINIE: Color32 = Color32::from_rgb(0xD6, 0xE4, 0xF0);
const TINTE: Color32 = Color32::from_rgb(0x10, 0x26, 0x3D);
const GRAU: Color32 = Color32::from_rgb(0x5A, 0x6E, 0x83);
const GELB: Color32 = Color32::from_rgb(0xFF, 0xC9, 0x28);
const GELB_DUNKEL: Color32 = Color32::from_rgb(0xF2, 0xA9, 0x00);
const PINK: Color32 = Color32::from_rgb(0xFF, 0x5F, 0xA2);
const ORANGE: Color32 = Color32::from_rgb(0xFF, 0x8A, 0x1F);
const WASSER: Color32 = Color32::from_rgb(0x3A, 0xA6, 0xC9);
const GRUEN: Color32 = Color32::from_rgb(0x1F, 0x9D, 0x55);
const ROT: Color32 = Color32::from_rgb(0xC6, 0x28, 0x28);

pub fn starten() {
    let optionen = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Quack")
            .with_app_id("quack")
            .with_inner_size([540.0, 760.0])
            .with_min_inner_size([420.0, 480.0])
            .with_icon(egui::IconData { rgba: crate::bild::ente_rgba(64, false), width: 64, height: 64 }),
        ..Default::default()
    };
    let _ = eframe::run_native("Quack", optionen, Box::new(|cc| Ok(Box::new(App::neu(cc)))));
}

struct Meldung {
    text: String,
    fehler: bool,
    seit: Instant,
}

struct App {
    e: Einstellungen,
    /// Stand der Datei – alles, was davon abweicht, ist noch nicht gespeichert.
    gespeichert: Einstellungen,
    frage_schliessen: bool,
    schliessen_ok: bool,
    status: Status,
    /// Wartet das Fenster gerade auf eine Tastenkombi (für Pause oder einen Sound)?
    kombi_ziel: Option<KombiZiel>,
    /// Beim Anhören dieselbe Reihenfolge wie Quack selbst (Zufall, Reihe, Gemischt)
    seite: Seite,
    statistik: Option<(Instant, crate::statistik::Statistik)>,
    stat_reset_frage: bool,
    profil_loeschen_frage: bool,
    /// Änderungszeit der Einstellungsdatei (um Profilwechsel per Tastenkombi mitzubekommen)
    datei_zeit: Option<std::time::SystemTime>,
    datei_pruefen_ab: Instant,
    aufnahme_fenster: Option<werkzeuge::AufnahmeFenster>,
    schnitt: Option<werkzeuge::Schnitt>,
    mikrofon: Option<String>,
    immer_oben: bool,
    vorschau_varianten: Vec<Auswahl>,
    vorschau_sounds: Vec<Auswahl>,
    zufall: Zufall,
    /// Neuere Version auf GitHub (z. B. "2.3"), falls gefunden
    update: Arc<Mutex<Option<String>>>,
    status_pruefen_ab: Instant,
    aufnahme: Option<usize>,
    loeschen_frage: Option<usize>,
    rx: Option<mpsc::Receiver<tastatur::Ereignis>>,
    audio: Option<(OutputStream, OutputStreamHandle)>,
    klang_cache: HashMap<Quelle, Option<Klang>>,
    autostart: bool,
    meldung: Option<Meldung>,
    hops: Option<Instant>,
    /// Liefert der globale Tastatur-Hook Tasten? Sonst nehmen wir die Tasten aus dem Fenster.
    hook_liefert: bool,
    mods_vorher: egui::Modifiers,
    aufnahme_anzahl: usize,
    /// Soundboard im eigenen Fenster
    brett: Arc<Mutex<brett::Brett>>,
    icon: Arc<egui::IconData>,
    /// Linux: Ist /dev/input lesbar?
    tastatur_ok: bool,
}

/// So kommt man unter Linux in die Gruppe "input".
const EINGABE_BEFEHL: &str = "sudo usermod -aG input $USER";

impl App {
    fn neu(cc: &eframe::CreationContext) -> Self {
        stil(&cc.egui_ctx);
        let e = match einstellungen::laden() {
            Some(e) => e,
            None => {
                let e = Einstellungen::standard();
                let _ = einstellungen::speichern(&e);
                e
            }
        };
        let audio = OutputStream::try_default().ok();
        App {
            gespeichert: e.clone(),
            e,
            frage_schliessen: false,
            schliessen_ok: false,
            status: system::status(),
            kombi_ziel: None,
            seite: Seite::Einstellungen,
            statistik: None,
            stat_reset_frage: false,
            profil_loeschen_frage: false,
            datei_zeit: einstellungen::zeit(),
            datei_pruefen_ab: Instant::now(),
            aufnahme_fenster: None,
            schnitt: None,
            mikrofon: None,
            immer_oben: false,
            vorschau_varianten: Vec::new(),
            vorschau_sounds: Vec::new(),
            zufall: Zufall::neu(),
            update: crate::update::im_hintergrund_pruefen(),
            status_pruefen_ab: Instant::now() + Duration::from_millis(800),
            aufnahme: None,
            loeschen_frage: None,
            rx: None,
            klang_cache: HashMap::new(),
            autostart: system::AUTOSTART_MOEGLICH && system::autostart_ist_an(),
            meldung: None,
            hops: None,
            hook_liefert: false,
            mods_vorher: egui::Modifiers::NONE,
            aufnahme_anzahl: 0,
            brett: Arc::new(Mutex::new(brett::Brett::neu(audio.as_ref().map(|(_, h)| h.clone())))),
            icon: Arc::new(egui::IconData { rgba: crate::bild::ente_rgba(64, false), width: 64, height: 64 }),
            tastatur_ok: tastatur::lesbar(),
            audio,
        }
    }

    fn melden(&mut self, text: impl Into<String>, fehler: bool) {
        self.meldung = Some(Meldung { text: text.into(), fehler, seit: Instant::now() });
    }

    fn geaendert(&self) -> bool {
        self.e != self.gespeichert
    }

    /// Speichert und startet Quack im Hintergrund neu, damit alles sofort gilt.
    fn speichern_und_uebernehmen(&mut self) {
        self.aufnahme = None;
        if let Err(err) = einstellungen::speichern(&self.e) {
            self.melden(format!("Speichern fehlgeschlagen: {err}"), true);
            return;
        }
        self.gespeichert = self.e.clone();
        self.datei_zeit = einstellungen::zeit();
        let lief = self.status != Status::Aus;
        std::thread::spawn(system::neu_starten);
        self.status = Status::Aktiv;
        self.status_pruefen_ab = Instant::now() + Duration::from_millis(2500);
        self.melden(
            if lief {
                "Gespeichert! Quack nutzt jetzt die neuen Einstellungen."
            } else {
                "Gespeichert! Quack läuft jetzt im Hintergrund."
            },
            false,
        );
    }

    fn verwerfen(&mut self) {
        self.aufnahme = None;
        self.loeschen_frage = None;
        self.e = self.gespeichert.clone();
        self.melden("Änderungen verworfen.", false);
    }

    fn klang(&mut self, q: &Quelle) -> Option<Klang> {
        if !self.klang_cache.contains_key(q) {
            self.klang_cache.insert(q.clone(), Klang::laden(q));
        }
        self.klang_cache.get(q).cloned().flatten()
    }

    fn anhoeren(&mut self, idx: usize) {
        let n = self.e.sounds.len();
        if idx >= n {
            return;
        }
        self.vorschau_varianten.resize(n, Auswahl::default());
        self.vorschau_sounds.resize(n, Auswahl::default());
        // Zufalls-Sound: erst einen der mitmachenden Sounds auswählen
        let (ziel, extra) = if self.e.sounds[idx].ist_zufall() {
            let kandidaten = self.zufall_kandidaten();
            let modus = self.e.sounds[idx].modus;
            match self.vorschau_sounds[idx].naechste(kandidaten.len(), modus, &mut self.zufall) {
                Some(k) => (kandidaten[k], self.e.sounds[idx].pegel),
                None => {
                    self.melden("Hak beim Zufalls-Sound mindestens einen Sound an.", true);
                    return;
                }
            }
        } else {
            (idx, 1.0)
        };
        let s = &self.e.sounds[ziel];
        let (anzahl, modus) = (s.quellen.len(), s.modus);
        if let Some(v) = self.vorschau_varianten[ziel].naechste(anzahl, modus, &mut self.zufall) {
            self.anhoeren_variante_mit(ziel, v, extra);
        }
    }

    /// Spielt bearbeitete Samples ab (Aufnahme, Schnitt-Vorschau).
    fn samples_abspielen(&mut self, s: &crate::bearbeitung::Samples) {
        use rodio::Source;
        match &self.audio {
            Some((_, handle)) => {
                let buf = rodio::buffer::SamplesBuffer::new(1, s.rate, s.daten.clone());
                let _ = handle.play_raw(buf.amplify(self.e.lautstaerke));
                self.hops = Some(Instant::now());
            }
            None => self.melden("Kein Lautsprecher gefunden.", true),
        }
    }

    /// Indizes der Sounds, die beim Zufalls-Sound mitmachen.
    fn zufall_kandidaten(&self) -> Vec<usize> {
        self.e
            .sounds
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.ist_zufall() && s.im_zufall)
            .map(|(i, _)| i)
            .collect()
    }

    fn anhoeren_variante(&mut self, idx: usize, v: usize) {
        self.anhoeren_variante_mit(idx, v, 1.0);
    }

    fn anhoeren_variante_mit(&mut self, idx: usize, v: usize, extra: f32) {
        let Some(s) = self.e.sounds.get(idx) else { return };
        let Some(q) = s.quellen.get(v).cloned() else { return };
        let pegel = s.pegel * extra;
        let Some(k) = self.klang(&q) else {
            self.melden("Diese Sounddatei fehlt oder ist kaputt.", true);
            return;
        };
        match &self.audio {
            Some((_, handle)) => {
                k.abspielen(handle, self.e.lautstaerke * pegel);
                self.hops = Some(Instant::now());
            }
            None => self.melden("Kein Lautsprecher gefunden.", true),
        }
    }

    fn aufnahme_starten(&mut self, idx: usize) {
        if self.rx.is_none() {
            let (tx, rx) = mpsc::channel();
            // Klappt der globale Hook nicht, nehmen wir die Tasten direkt aus dem Fenster.
            if tastatur::starten(tx) {
                self.rx = Some(rx);
            }
        }
        // alte Tastendrücke wegwerfen
        if let Some(rx) = &self.rx {
            while rx.try_recv().is_ok() {}
        }
        self.aufnahme = Some(idx);
        self.aufnahme_anzahl = 0;
    }

    fn datei_waehlen(titel: &str) -> Option<std::path::PathBuf> {
        rfd::FileDialog::new()
            .set_title(titel)
            .add_filter("Sounds (WAV, MP3)", klang::ENDUNGEN)
            .pick_file()
    }

    /// Neuer Sound aus einer eigenen Datei.
    fn sound_hinzufuegen_datei(&mut self) {
        let Some(datei) = Self::datei_waehlen("Neuen Sound auswählen") else { return };
        match klang::datei_hinzufuegen(&datei) {
            Ok(q) => {
                let name = datei
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "Neuer Sound".into());
                self.sound_anhaengen(SoundEintrag::neu(name, q));
            }
            Err(err) => self.melden(err, true),
        }
    }

    fn sound_anhaengen(&mut self, s: SoundEintrag) {
        let name = s.name.clone();
        self.e.sounds.push(s);
        let idx = self.e.sounds.len() - 1;
        self.anhoeren(idx);
        self.aufnahme_starten(idx);
        self.melden(format!("„{name}“ hinzugefügt. Drück jetzt die Tasten dafür."), false);
    }

    /// Weitere Datei für einen Sound – dann kommt zufällig eine der Varianten.
    fn variante_datei(&mut self, idx: usize) {
        let Some(datei) = Self::datei_waehlen("Weitere Sounddatei auswählen") else { return };
        match klang::datei_hinzufuegen(&datei) {
            Ok(q) => {
                self.e.sounds[idx].quellen.push(q);
                let v = self.e.sounds[idx].quellen.len() - 1;
                self.anhoeren_variante(idx, v);
                self.melden("Variante hinzugefügt. Klick unten auf Speichern.", false);
            }
            Err(err) => self.melden(err, true),
        }
    }

    fn sound_loeschen(&mut self, idx: usize) {
        if idx < self.e.sounds.len() {
            let name = self.e.sounds.remove(idx).name;
            self.aufnahme = None;
            self.kombi_ziel = None;
            self.melden(format!("„{name}“ entfernt. Klick unten auf Speichern."), false);
        }
        self.loeschen_frage = None;
    }

    fn quelle_text(q: &Quelle) -> String {
        match q {
            Quelle::Eingebaut(e) => format!("eingebaut: {}", e.name()),
            Quelle::Datei(d) | Quelle::Pfad(d) => format!(
                "Datei: {}",
                std::path::Path::new(d).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
            ),
        }
    }

    // ================= Bereiche =================

    fn kopf(&mut self, ui: &mut egui::Ui) {
        egui::Frame::none()
            .fill(HIMMEL)
            .rounding(Rounding::same(18.0))
            .inner_margin(egui::Margin::same(16.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let hops = self
                        .hops
                        .map(|t| t.elapsed().as_secs_f32())
                        .filter(|t| *t < 0.35)
                        .map(|t| (t / 0.35 * std::f32::consts::PI).sin() * 12.0)
                        .unwrap_or(0.0);
                    let (rect, antwort) = ui.allocate_exact_size(vec2(84.0, 70.0), Sense::click());
                    ente_malen(ui.painter(), rect, hops);
                    if antwort.on_hover_text("Klick mich!").clicked() {
                        self.anhoeren(0);
                    }
                    ui.vertical(|ui| {
                        ui.add_space(6.0);
                        ui.label(RichText::new("Quack").size(30.0).strong().color(TINTE));
                        ui.label(RichText::new("Dein PC quakt bei deinen Tasten.").color(GRAU));
                    });
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    let (punkt, text) = match self.status {
                        Status::Aktiv => (GRUEN, "Quack läuft"),
                        Status::Pausiert => (ORANGE, "Quack ist pausiert"),
                        Status::Aus => (GRAU, "Quack ist aus"),
                    };
                    let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 6.0, punkt);
                    ui.label(RichText::new(text).strong().color(TINTE));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        match self.status {
                            Status::Aus => {
                                if knopf(ui, "Starten", GELB).clicked() {
                                    match system::im_hintergrund_starten() {
                                        Ok(()) => {
                                            self.status = Status::Aktiv;
                                            self.status_pruefen_ab = Instant::now() + Duration::from_millis(1500);
                                        }
                                        Err(err) => self.melden(format!("Konnte Quack nicht starten: {err}"), true),
                                    }
                                }
                            }
                            laufend => {
                                if knopf(ui, "Stoppen", KARTE).clicked() {
                                    std::thread::spawn(system::stoppen_sicher);
                                    self.status = Status::Aus;
                                    self.status_pruefen_ab = Instant::now() + Duration::from_millis(1200);
                                }
                                let (text, fill) = if laufend == Status::Pausiert {
                                    ("Fortsetzen", GELB)
                                } else {
                                    ("Pausieren", KARTE)
                                };
                                let tipp = match &self.gespeichert.pause_kombi {
                                    Some(k) => format!("Geht auch mit {}", k.anzeige()),
                                    None => "Quack kurz stumm schalten".to_string(),
                                };
                                if knopf(ui, text, fill).on_hover_text(tipp).clicked() {
                                    system::pause_umschalten();
                                    self.status = if laufend == Status::Pausiert { Status::Aktiv } else { Status::Pausiert };
                                    self.status_pruefen_ab = Instant::now() + Duration::from_millis(600);
                                }
                            }
                        }
                    });
                });
            });
        ui.add_space(14.0);

        // Linux: Darf Quack die Tastatur lesen?
        if !self.tastatur_ok {
            egui::Frame::none()
                .fill(Color32::from_rgb(0xFD, 0xE8, 0xE8))
                .stroke(Stroke::new(1.5_f32, ROT))
                .rounding(Rounding::same(14.0))
                .inner_margin(egui::Margin::same(14.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Quack kann deine Tastatur noch nicht lesen.").strong().color(TINTE));
                    ui.label(
                        RichText::new(
                            "Dafür musst du einmal in die Gruppe „input“. Führ diesen Befehl im Terminal aus \
                             und melde dich danach einmal ab und wieder an:",
                        )
                        .size(13.5)
                        .color(GRAU),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(EINGABE_BEFEHL).monospace().color(TINTE));
                        if knopf(ui, "Kopieren", KARTE).clicked() {
                            ui.ctx().copy_text(EINGABE_BEFEHL.to_string());
                            self.melden("Befehl kopiert. Jetzt im Terminal einfügen (Strg+Umschalt+V).", false);
                        }
                        if knopf(ui, "Nochmal prüfen", KARTE).clicked() {
                            self.tastatur_ok = tastatur::lesbar();
                            if self.tastatur_ok {
                                self.melden("Super, Quack kann die Tastatur jetzt lesen!", false);
                            } else {
                                self.melden("Noch nicht. Hast du dich nach dem Befehl ab- und wieder angemeldet?", true);
                            }
                        }
                    });
                });
            ui.add_space(14.0);
        }

        // Neue Version auf GitHub?
        let neu = self.update.lock().ok().and_then(|g| g.clone());
        if let Some(v) = neu {
            egui::Frame::none()
                .fill(Color32::from_rgb(0xE3, 0xF6, 0xEA))
                .stroke(Stroke::new(1.5_f32, GRUEN))
                .rounding(Rounding::same(14.0))
                .inner_margin(egui::Margin::same(14.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(format!("Neue Version {v} ist da!")).strong().color(TINTE));
                        if knopf(ui, "Herunterladen", GELB).clicked() {
                            system::oeffnen(crate::update::RELEASES_SEITE);
                        }
                    });
                    ui.label(
                        RichText::new(if cfg!(windows) {
                            "Lad das neue Setup herunter und installier es einfach über die alte Version."
                        } else {
                            "Lad das neue Linux-Paket herunter und starte installieren.sh einfach nochmal."
                        })
                            .size(13.5)
                            .color(GRAU),
                    );
                });
            ui.add_space(14.0);
        }
    }

    fn sound_karte(&mut self, ui: &mut egui::Ui, idx: usize) {
        let (farbe, hell) = farben(idx);
        let quellen = self.e.sounds[idx].quellen.clone();
        let ist_zufall = self.e.sounds[idx].ist_zufall();
        let fehlen: Vec<bool> = quellen.iter().map(|q| self.klang(q).is_none()).collect();
        let mut aktion: Option<Aktion> = None;

        karte(ui, |ui| {
            // Titelzeile: Farbe, Name (änderbar), Quelle
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                ui.painter().rect_filled(r, Rounding::same(5.0), farbe);
                let name = &mut self.e.sounds[idx].name;
                ui.add(
                    egui::TextEdit::singleline(name)
                        .font(egui::FontId::proportional(19.0))
                        .desired_width((ui.available_width() - 4.0).min(260.0))
                        .hint_text("Name des Sounds"),
                )
                .on_hover_text("Klick zum Umbenennen");
            });
            if ist_zufall {
                // Zufalls-Sound: welche Sounds machen mit?
                ui.label(
                    RichText::new("🎲 Spielt bei seiner Taste einen deiner anderen Sounds. Diese machen mit:")
                        .size(14.0)
                        .color(GRAU),
                );
                let andere: Vec<(usize, String, bool)> = self
                    .e
                    .sounds
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| !t.ist_zufall())
                    .map(|(j, t)| (j, t.name.clone(), t.im_zufall))
                    .collect();
                if andere.is_empty() {
                    ui.label(RichText::new("Du hast noch keine anderen Sounds.").italics().color(GRAU));
                }
                ui.horizontal_wrapped(|ui| {
                    for (j, name, an) in andere {
                        let mut an_neu = an;
                        let anzeige = if name.trim().is_empty() { format!("Sound {}", j + 1) } else { name };
                        if ui.checkbox(&mut an_neu, anzeige).changed() {
                            aktion = Some(Aktion::ImZufall(j, an_neu));
                        }
                    }
                });
            } else {
                // Sounddateien (Varianten)
                for (v, q) in quellen.iter().enumerate() {
                    ui.horizontal(|ui| {
                        let text = if fehlen[v] {
                            RichText::new(format!("{} – Datei fehlt!", Self::quelle_text(q))).color(ROT)
                        } else {
                            RichText::new(Self::quelle_text(q)).color(GRAU)
                        };
                        ui.add(egui::Label::new(text.size(14.0)).truncate());
                        if !fehlen[v] && ui.small_button("✂").on_hover_text("Zuschneiden: Anfang und Ende festlegen").clicked() {
                            aktion = Some(Aktion::Schneiden(v));
                        }
                        if quellen.len() > 1 {
                            if ui.small_button("▶").on_hover_text("Diese Variante anhören").clicked() {
                                aktion = Some(Aktion::VarianteAnhoeren(v));
                            }
                            if ui.small_button("×").on_hover_text("Diese Variante entfernen").clicked() {
                                aktion = Some(Aktion::VarianteWeg(v));
                            }
                        }
                    });
                }
            }

            // Reihenfolge (bei mehreren Varianten bzw. beim Zufalls-Sound)
            if ist_zufall || quellen.len() > 1 {
                let modus = self.e.sounds[idx].modus;
                ui.horizontal(|ui| {
                    ui.label(if ist_zufall { "Reihenfolge der Sounds" } else { "Reihenfolge der Varianten" });
                    egui::ComboBox::from_id_salt(("modus", idx))
                        .selected_text(modus.name())
                        .show_ui(ui, |ui| {
                            for m in Modus::ALLE {
                                if ui.selectable_label(m == modus, m.name()).on_hover_text(m.erklaerung()).clicked() {
                                    aktion = Some(Aktion::Modus(m));
                                }
                            }
                        });
                });
                ui.label(RichText::new(modus.erklaerung()).size(13.0).color(GRAU));
            }

            // Tasten als Chips
            let mut tasten: Vec<String> = self.e.sounds[idx].tasten.iter().cloned().collect();
            tasten.sort();
            let alle = self.e.sounds[idx].alle;
            ui.horizontal_wrapped(|ui| {
                if alle {
                    chip(ui, "Alle anderen Tasten", hell, false);
                }
                for t in &tasten {
                    if chip(ui, &anzeigename(t), hell, true) {
                        aktion = Some(Aktion::TasteWeg(t.clone()));
                    }
                }
                if tasten.is_empty() && !alle {
                    ui.label(RichText::new("Noch keine Taste").italics().color(GRAU));
                }
            });

            // Aufnehmen
            if self.aufnahme == Some(idx) {
                egui::Frame::none()
                    .fill(hell)
                    .stroke(Stroke::new(2.0_f32, farbe))
                    .rounding(Rounding::same(12.0))
                    .inner_margin(egui::Margin::same(12.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let puls = (ui.input(|i| i.time) * 4.0).sin() as f32 * 0.5 + 0.5;
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                            ui.painter().circle_filled(r.center(), 4.0 + puls * 2.5, ROT);
                            ui.label(RichText::new("Aufnahme läuft").strong().color(TINTE));
                        });
                        ui.label(
                            RichText::new(
                                "Drück jetzt auf deiner Tastatur alle Tasten für diesen Sound. Sie erscheinen sofort oben.",
                            )
                            .color(TINTE),
                        );
                        ui.label(
                            RichText::new(format!("Erkannte Tastendrücke: {}", self.aufnahme_anzahl))
                                .size(14.0)
                                .color(GRAU),
                        );
                        if knopf(ui, "Fertig", farbe).clicked() {
                            aktion = Some(Aktion::AufnahmeFertig);
                        }
                    });
            } else if self.kombi_ziel == Some(KombiZiel::Sound(idx)) {
                egui::Frame::none()
                    .fill(hell)
                    .stroke(Stroke::new(2.0_f32, farbe))
                    .rounding(Rounding::same(12.0))
                    .inner_margin(egui::Margin::same(12.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("Drück jetzt die Tastenkombi, z. B. Strg + Z oder Alt + 1. Mit Esc brichst du ab.")
                                .color(TINTE),
                        );
                        if knopf(ui, "Abbrechen", KARTE).clicked() {
                            aktion = Some(Aktion::KombiAbbrechen);
                        }
                    });
            } else {
                ui.horizontal_wrapped(|ui| {
                    if knopf(ui, "+ Tasten aufnehmen", hell).clicked() {
                        aktion = Some(Aktion::Aufnehmen);
                    }
                    if knopf(ui, "+ Tastenkombi", hell)
                        .on_hover_text("z. B. Strg + Z – der Sound kommt nur bei genau dieser Kombi")
                        .clicked()
                    {
                        aktion = Some(Aktion::Kombi);
                    }
                    if !tasten.is_empty() && knopf(ui, "Alle entfernen", KARTE).clicked() {
                        aktion = Some(Aktion::TastenLeeren);
                    }
                });
            }
            let mut alle_neu = alle;
            if ui
                .checkbox(&mut alle_neu, "Bei allen anderen Tasten")
                .on_hover_text("Dieser Sound kommt bei jeder Taste, die keinen eigenen Sound hat. Geht nur bei einem Sound.")
                .changed()
            {
                aktion = Some(Aktion::Alle(alle_neu));
            }

            // Lautstärke und Wartezeit dieses Sounds
            egui::Grid::new(("regler", idx)).num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                let s = &mut self.e.sounds[idx];
                ui.label("Lautstärke");
                let mut prozent = (s.pegel * 100.0).round();
                ui.spacing_mut().slider_width = (ui.available_width() - 80.0).max(100.0);
                let antwort = ui
                    .add(egui::Slider::new(&mut prozent, 0.0..=150.0).suffix(" %").integer())
                    .on_hover_text("Lautstärke nur für diesen Sound (100 % = normal)");
                if antwort.changed() {
                    s.pegel = prozent / 100.0;
                }
                if antwort.drag_stopped() || (antwort.changed() && !antwort.dragged()) {
                    aktion = Some(Aktion::Anhoeren);
                }
                ui.end_row();

                ui.label("Wartezeit");
                ui.spacing_mut().slider_width = (ui.available_width() - 80.0).max(100.0);
                ui.add(
                    egui::Slider::new(&mut s.wartezeit, 0.0..=10.0)
                        .step_by(0.1)
                        .fixed_decimals(1)
                        .suffix(" s"),
                )
                .on_hover_text(
                    "So lange kommt der Sound nach dem Abspielen nicht nochmal – auch wenn du die Taste öfter drückst. 0 = immer.",
                );
                ui.end_row();

                if !s.ist_zufall() {
                    ui.label("Tonhöhe variieren");
                    let mut prozent = (s.tonhoehe * 100.0).round();
                    ui.spacing_mut().slider_width = (ui.available_width() - 80.0).max(100.0);
                    let antwort = ui
                        .add(egui::Slider::new(&mut prozent, 0.0..=30.0).prefix("± ").suffix(" %").integer())
                        .on_hover_text(
                            "Jedes Abspielen klingt ein bisschen höher oder tiefer – dadurch wirkt es weniger roboterhaft. 0 = immer gleich.",
                        );
                    if antwort.changed() {
                        s.tonhoehe = prozent / 100.0;
                    }
                    if antwort.drag_stopped() || (antwort.changed() && !antwort.dragged()) {
                        aktion = Some(Aktion::Anhoeren);
                    }
                    ui.end_row();
                }
            });

            ui.add_space(4.0);
            ui.separator();
            if self.loeschen_frage == Some(idx) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Diesen Sound wirklich löschen?").strong().color(ROT));
                    if knopf(ui, "Ja, löschen", Color32::from_rgb(0xFF, 0xD6, 0xD6)).clicked() {
                        aktion = Some(Aktion::Loeschen);
                    }
                    if knopf(ui, "Nein", KARTE).clicked() {
                        aktion = Some(Aktion::LoeschenAbbrechen);
                    }
                });
            } else {
                ui.horizontal_wrapped(|ui| {
                    if knopf(ui, "▶ Anhören", KARTE).clicked() {
                        aktion = Some(Aktion::Anhoeren);
                    }
                    if !ist_zufall {
                    ui.menu_button(RichText::new("+ Variante …").strong().color(TINTE), |ui| {
                        ui.label(RichText::new("Mehrere Varianten = zufällig eine davon").size(13.0).color(GRAU));
                        if ui.button("Eigene Datei (WAV/MP3) …").clicked() {
                            aktion = Some(Aktion::VarianteDatei);
                            ui.close_menu();
                        }
                        if ui.button("Mit dem Mikrofon aufnehmen …").clicked() {
                            aktion = Some(Aktion::VarianteAufnehmen);
                            ui.close_menu();
                        }
                        for e in Eingebaut::ALLE {
                            if ui.button(format!("Eingebaut: {}", e.name())).clicked() {
                                aktion = Some(Aktion::VarianteEingebaut(e));
                                ui.close_menu();
                            }
                        }
                    })
                    .response
                    .on_hover_text("Weitere Sounddatei hinzufügen – dann kommt bei jedem Drücken eine davon");
                    }
                    if knopf(ui, "Löschen", KARTE).on_hover_text("Diesen Sound entfernen").clicked() {
                        aktion = Some(Aktion::LoeschenFragen);
                    }
                });
            }
        });

        match aktion {
            Some(Aktion::TasteWeg(t)) => {
                self.e.sounds[idx].tasten.remove(&t);
            }
            Some(Aktion::TastenLeeren) => self.e.sounds[idx].tasten.clear(),
            Some(Aktion::Aufnehmen) => self.aufnahme_starten(idx),
            Some(Aktion::AufnahmeFertig) => {
                self.aufnahme = None;
                self.melden("Tasten übernommen. Klick unten auf Speichern.", false);
            }
            Some(Aktion::Alle(an)) => self.e.alle_setzen(idx, an),
            Some(Aktion::Anhoeren) => self.anhoeren(idx),
            Some(Aktion::VarianteDatei) => self.variante_datei(idx),
            Some(Aktion::VarianteEingebaut(e)) => {
                self.e.sounds[idx].quellen.push(Quelle::Eingebaut(e));
                let v = self.e.sounds[idx].quellen.len() - 1;
                self.anhoeren_variante(idx, v);
            }
            Some(Aktion::VarianteAnhoeren(v)) => self.anhoeren_variante(idx, v),
            Some(Aktion::VarianteWeg(v)) => {
                if self.e.sounds[idx].quellen.len() > 1 {
                    self.e.sounds[idx].quellen.remove(v);
                }
            }
            Some(Aktion::Kombi) => {
                self.aufnahme = None;
                self.kombi_ziel = Some(KombiZiel::Sound(idx));
            }
            Some(Aktion::KombiAbbrechen) => self.kombi_ziel = None,
            Some(Aktion::Modus(m)) => self.e.sounds[idx].modus = m,
            Some(Aktion::Schneiden(v)) => self.schnitt_oeffnen(idx, v),
            Some(Aktion::VarianteAufnehmen) => self.aufnahme_oeffnen(Some(idx)),
            Some(Aktion::ImZufall(j, an)) => {
                if let Some(t) = self.e.sounds.get_mut(j) {
                    t.im_zufall = an;
                }
            }
            Some(Aktion::LoeschenFragen) => self.loeschen_frage = Some(idx),
            Some(Aktion::LoeschenAbbrechen) => self.loeschen_frage = None,
            Some(Aktion::Loeschen) => self.sound_loeschen(idx),
            None => {}
        }
    }

    fn neuer_sound_karte(&mut self, ui: &mut egui::Ui) {
        let mut eingebaut: Option<Eingebaut> = None;
        let mut datei = false;
        let mut zufall_sound = false;
        let mut aufnehmen = false;
        egui::Frame::none()
            .stroke(Stroke::new(2.0_f32, LINIE))
            .rounding(Rounding::same(16.0))
            .inner_margin(egui::Margin::same(16.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Neuer Sound").size(20.0).strong().color(TINTE));
                ui.label(RichText::new("Füg so viele Sounds hinzu, wie du willst – jeder mit eigenen Tasten.").color(GRAU));
                ui.horizontal_wrapped(|ui| {
                    if knopf(ui, "+ Eigene Datei (WAV/MP3) …", GELB).clicked() {
                        datei = true;
                    }
                    ui.menu_button(RichText::new("+ Eingebauter Sound …").strong().color(TINTE), |ui| {
                        for e in Eingebaut::ALLE {
                            if ui.button(e.name()).clicked() {
                                eingebaut = Some(e);
                                ui.close_menu();
                            }
                        }
                    });
                    if knopf(ui, "+ Aufnehmen (Mikrofon)", KARTE)
                        .on_hover_text("Einen eigenen Sound mit dem Mikrofon aufnehmen")
                        .clicked()
                    {
                        aufnehmen = true;
                    }
                    if knopf(ui, "🎲 + Zufalls-Sound", KARTE)
                        .on_hover_text("Ein Sound, der bei seiner Taste zufällig einen deiner anderen Sounds spielt")
                        .clicked()
                    {
                        zufall_sound = true;
                    }
                });
            });
        ui.add_space(14.0);
        if datei {
            self.sound_hinzufuegen_datei();
        }
        if let Some(e) = eingebaut {
            self.sound_anhaengen(SoundEintrag::neu(e.name(), Quelle::Eingebaut(e)));
        }
        if zufall_sound {
            self.sound_anhaengen(SoundEintrag::neu_zufall());
        }
        if aufnehmen {
            self.aufnahme_oeffnen(None);
        }
    }

    /// Zeile für eine Tastenkombi (Pause oder Profilwechsel): an/aus, anzeigen, ändern.
    fn kombi_zeile(&mut self, ui: &mut egui::Ui, ziel: KombiZiel, titel: &str, erklaerung: &str) {
        ui.label(RichText::new(titel).strong().color(TINTE));
        if self.kombi_ziel == Some(ziel) {
            egui::Frame::none()
                .fill(Color32::from_rgb(0xFF, 0xF1, 0xC2))
                .stroke(Stroke::new(2.0_f32, GELB))
                .rounding(Rounding::same(12.0))
                .inner_margin(egui::Margin::same(12.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("Drück jetzt die neue Tastenkombi, z. B. Strg + Alt + P. Mit Esc brichst du ab.")
                            .color(TINTE),
                    );
                    if knopf(ui, "Abbrechen", KARTE).clicked() {
                        self.kombi_ziel = None;
                    }
                });
            return;
        }
        let (aktuell, standard) = match ziel {
            KombiZiel::Profil => (self.e.profil_kombi.clone(), Kombi::profil_standard()),
            _ => (self.e.pause_kombi.clone(), Kombi::standard()),
        };
        let mut neu: Option<Option<Kombi>> = None;
        ui.horizontal_wrapped(|ui| {
            let mut an = aktuell.is_some();
            if ui.checkbox(&mut an, "An").on_hover_text("Tastenkombi an/aus").changed() {
                neu = Some(if an { Some(standard.clone()) } else { None });
            }
            match &aktuell {
                Some(k) => {
                    chip(ui, &k.anzeige(), Color32::from_rgb(0xFF, 0xF1, 0xC2), false);
                    if knopf(ui, "Ändern", KARTE).clicked() {
                        self.kombi_ziel = Some(ziel);
                        self.aufnahme = None;
                    }
                }
                None => {
                    ui.label(RichText::new("aus").color(GRAU));
                }
            }
        });
        ui.label(RichText::new(erklaerung).size(13.5).color(GRAU));
        if let Some(n) = neu {
            match ziel {
                KombiZiel::Profil => self.e.profil_kombi = n,
                _ => self.e.pause_kombi = n,
            }
        }
    }

    fn allgemein_karte(&mut self, ui: &mut egui::Ui) {
        karte(ui, |ui| {
            ui.label(RichText::new("Allgemein").size(20.0).strong().color(TINTE));
            ui.horizontal(|ui| {
                ui.label("Gesamtlautstärke");
                let mut prozent = (self.e.lautstaerke * 100.0).round();
                ui.spacing_mut().slider_width = (ui.available_width() - 90.0).max(100.0);
                let antwort = ui.add(egui::Slider::new(&mut prozent, 0.0..=100.0).suffix(" %").integer());
                if antwort.changed() {
                    self.e.lautstaerke = prozent / 100.0;
                }
                if antwort.drag_stopped() || (antwort.changed() && !antwort.dragged()) {
                    self.anhoeren(0);
                }
            });

            ui.add_space(4.0);
            self.kombi_zeile(
                ui,
                KombiZiel::Pause,
                "Pausieren per Tastenkombi",
                "Schaltet Quack stumm und wieder an – überall, ohne das Fenster zu öffnen. Ein kurzer Ton sagt dir, ob Quack gerade an oder aus ist.",
            );
            ui.add_space(4.0);
            self.kombi_zeile(
                ui,
                KombiZiel::Profil,
                "Profil wechseln per Tastenkombi",
                "Springt zum nächsten Profil – mit einem kurzen Ton. Geht auch über die Ente in der Taskleiste.",
            );

            if system::AUTOSTART_MOEGLICH {
                ui.add_space(4.0);
                let mut an = self.autostart;
                if ui
                    .checkbox(
                        &mut an,
                        if cfg!(windows) {
                            "Mit Windows starten (unsichtbar im Hintergrund)"
                        } else {
                            "Beim Anmelden starten (unsichtbar im Hintergrund)"
                        },
                    )
                    .changed()
                {
                    match system::autostart_setzen(an) {
                        Ok(()) => {
                            self.autostart = an;
                            self.melden(if an { "Autostart ist an." } else { "Autostart ist aus." }, false);
                        }
                        Err(err) => self.melden(format!("Autostart konnte nicht geändert werden: {err}"), true),
                    }
                }
            }
        });
    }

    fn fuss(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Tipp: Mit Strg+S speicherst du auch.").size(14.0).color(GRAU));
        });
        ui.horizontal_wrapped(|ui| {
            if ui.link("Anleitung öffnen").clicked() {
                let lokal = std::env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().map(|d| d.join("Anleitung.html")))
                    .filter(|p| p.exists());
                match lokal {
                    Some(p) => system::oeffnen(&p.to_string_lossy()),
                    None => system::oeffnen("https://github.com/keininternet11/Quack"),
                }
            }
            ui.label(RichText::new("·").color(GRAU));
            if ui.link("Quack auf GitHub").clicked() {
                system::oeffnen("https://github.com/keininternet11/Quack");
            }
            ui.label(RichText::new(format!("· Version {}", env!("CARGO_PKG_VERSION"))).size(13.0).color(GRAU));
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Läuft Quack im Hintergrund?
        if Instant::now() >= self.status_pruefen_ab {
            self.status = system::status();
            self.status_pruefen_ab = Instant::now() + Duration::from_millis(1000);
        }

        // Wurden die Einstellungen von außen geändert (z. B. Profilwechsel per Tastenkombi)?
        if Instant::now() >= self.datei_pruefen_ab {
            self.datei_pruefen_ab = Instant::now() + Duration::from_millis(1000);
            let zeit = einstellungen::zeit();
            if zeit != self.datei_zeit {
                self.datei_zeit = zeit;
                if !self.geaendert() {
                    if let Some(neu) = einstellungen::laden() {
                        if neu != self.gespeichert {
                            let profil_vorher = self.gespeichert.profil_name().to_string();
                            self.e = neu.clone();
                            self.gespeichert = neu;
                            if self.e.profil_name() != profil_vorher {
                                let text = format!("Profil gewechselt: {}", self.e.profil_name());
                                self.melden(text, false);
                            }
                        }
                    }
                }
            }
        }

        // Tastenkombi aufnehmen (aus den Tasten, die das Fenster bekommt)
        if let Some(ziel) = self.kombi_ziel {
            let gefunden = ctx.input(|i| {
                i.events.iter().find_map(|e| match e {
                    egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } => Some((*key, *modifiers)),
                    // Strg+C/X/V kommen bei manchen Systemen nur als Kopieren/Ausschneiden/Einfügen an
                    egui::Event::Copy => Some((egui::Key::C, egui::Modifiers::CTRL)),
                    egui::Event::Cut => Some((egui::Key::X, egui::Modifiers::CTRL)),
                    egui::Event::Paste(_) => Some((egui::Key::V, egui::Modifiers::CTRL)),
                    _ => None,
                })
            });
            ctx.input_mut(|i| {
                i.events.retain(|e| {
                    !matches!(
                        e,
                        egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_)
                    )
                })
            });
            if let Some((key, m)) = gefunden {
                let braucht_strg_alt = matches!(ziel, KombiZiel::Pause | KombiZiel::Profil);
                if key == egui::Key::Escape {
                    self.kombi_ziel = None;
                } else if braucht_strg_alt && !(m.ctrl || m.alt) {
                    self.melden("Bitte mit Strg oder Alt zusammen drücken, z. B. Strg + Alt + P.", true);
                } else if !(m.ctrl || m.alt || m.shift) {
                    self.melden("Bitte mit Strg, Alt oder Shift zusammen drücken, z. B. Strg + Z.", true);
                } else {
                    let mut zusatz = std::collections::BTreeSet::new();
                    if m.ctrl {
                        zusatz.insert("ctrl".to_string());
                    }
                    if m.alt {
                        zusatz.insert("alt".to_string());
                    }
                    if m.shift {
                        zusatz.insert("shift".to_string());
                    }
                    let k = Kombi { zusatz, taste: normalisieren(&egui_taste(key)) };
                    match ziel {
                        KombiZiel::Pause => {
                            self.melden(format!("Neue Pause-Kombi: {}. Klick unten auf Speichern.", k.anzeige()), false);
                            self.e.pause_kombi = Some(k);
                        }
                        KombiZiel::Profil => {
                            if self.e.pause_kombi.as_ref() == Some(&k) {
                                self.melden(format!("{} ist schon die Pause-Kombi.", k.anzeige()), true);
                            } else {
                                self.melden(format!("Neue Profil-Kombi: {}. Klick unten auf Speichern.", k.anzeige()), false);
                                self.e.profil_kombi = Some(k);
                            }
                        }
                        KombiZiel::Sound(i) if i < self.e.sounds.len() => {
                            if self.e.pause_kombi.as_ref() == Some(&k) || self.e.profil_kombi.as_ref() == Some(&k) {
                                self.melden(format!("{} ist schon für Pause oder Profilwechsel vergeben.", k.anzeige()), true);
                            } else {
                                self.melden(format!("{} hinzugefügt. Klick unten auf Speichern.", k.anzeige()), false);
                                self.e.zuweisen(&k.als_text(), i);
                            }
                        }
                        KombiZiel::Sound(_) => {}
                    }
                    self.kombi_ziel = None;
                }
            }
        }

        // Gedrückte Tasten (nur während einer Aufnahme)
        let vom_hook: Vec<String> = self
            .rx
            .as_ref()
            .map(|rx| rx.try_iter().filter(|e| e.gedrueckt).map(|e| e.name).collect())
            .unwrap_or_default();
        if let Some(nr) = self.aufnahme.filter(|i| *i < self.e.sounds.len()) {
            // Zweiter Weg: Tasten, die das Fenster selbst bekommt (falls der Hook nichts liefert)
            let mut vom_fenster: Vec<String> = ctx.input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| match e {
                        egui::Event::Key { key, pressed: true, repeat: false, .. } => Some(egui_taste(*key)),
                        _ => None,
                    })
                    .collect()
            });
            let m = ctx.input(|i| i.modifiers);
            if m.shift && !self.mods_vorher.shift {
                vom_fenster.push("leftshift".into());
            }
            if m.ctrl && !self.mods_vorher.ctrl {
                vom_fenster.push("leftctrl".into());
            }
            if m.alt && !self.mods_vorher.alt {
                vom_fenster.push("leftalt".into());
            }
            self.mods_vorher = m;

            // Tastendrücke nicht zusätzlich an Knöpfe im Fenster geben
            ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_))));

            if !vom_hook.is_empty() {
                self.hook_liefert = true;
            }
            let neue = if self.hook_liefert { vom_hook } else { vom_fenster };
            if !neue.is_empty() {
                for n in neue {
                    let n = normalisieren(&n);
                    if !n.is_empty() {
                        self.e.zuweisen(&n, nr);
                        self.aufnahme_anzahl += 1;
                    }
                }
            }
        } else {
            self.mods_vorher = ctx.input(|i| i.modifiers);
        }

        let schnell = self.aufnahme.is_some()
            || self.kombi_ziel.is_some()
            || self.aufnahme_fenster.is_some()
            || self.hops.map_or(false, |t| t.elapsed().as_secs_f32() < 0.4);
        ctx.request_repaint_after(Duration::from_millis(if schnell { 33 } else { 500 }));

        // Strg+S = Speichern
        if self.aufnahme.is_none()
            && self.kombi_ziel.is_none()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S))
        {
            self.speichern_und_uebernehmen();
        }

        // Fenster schließen mit ungespeicherten Änderungen? -> nachfragen
        if ctx.input(|i| i.viewport().close_requested()) && self.geaendert() && !self.schliessen_ok {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.frage_schliessen = true;
        }
        if self.frage_schliessen {
            egui::Window::new("Änderungen speichern?")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .show(ctx, |ui| {
                    ui.label("Du hast Änderungen, die noch nicht gespeichert sind.");
                    ui.horizontal(|ui| {
                        if knopf(ui, "Speichern", GELB).clicked() {
                            self.speichern_und_uebernehmen();
                            self.schliessen_ok = true;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if knopf(ui, "Nicht speichern", KARTE).clicked() {
                            self.schliessen_ok = true;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if knopf(ui, "Abbrechen", KARTE).clicked() {
                            self.frage_schliessen = false;
                        }
                    });
                });
        }

        // Feste Leiste unten mit dem Speichern-Knopf
        egui::TopBottomPanel::bottom("speichern")
            .frame(
                egui::Frame::none()
                    .fill(KARTE)
                    .stroke(Stroke::new(1.0_f32, LINIE))
                    .inner_margin(egui::Margin::symmetric(18.0, 12.0)),
            )
            .show(ctx, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let geaendert = self.geaendert();
                    let speichern = ui.add_enabled(
                        geaendert,
                        egui::Button::new(RichText::new("Speichern").strong().size(17.0).color(TINTE))
                            .fill(if geaendert { GELB } else { Color32::from_rgb(0xE3, 0xEC, 0xF5) })
                            .stroke(Stroke::new(1.0_f32, if geaendert { GELB_DUNKEL } else { LINIE }))
                            .rounding(Rounding::same(10.0))
                            .min_size(vec2(130.0, 42.0)),
                    );
                    if speichern.on_hover_text("Speichert und übernimmt die Änderungen sofort (Strg+S)").clicked() {
                        self.speichern_und_uebernehmen();
                    }
                    if geaendert && knopf(ui, "Verwerfen", KARTE).clicked() {
                        self.verwerfen();
                    }
                    // Links daneben: Meldung oder Status (wird bei Platzmangel gekürzt)
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let frische_meldung = self
                            .meldung
                            .as_ref()
                            .filter(|m| m.seit.elapsed() < Duration::from_secs(5))
                            .map(|m| (m.text.clone(), m.fehler));
                        if let Some((text, fehler)) = frische_meldung {
                            ui.add(
                                egui::Label::new(RichText::new(text).strong().color(if fehler { ROT } else { GRUEN }))
                                    .truncate(),
                            );
                        } else if geaendert {
                            let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                            ui.painter().circle_filled(r.center(), 5.0, ORANGE);
                            ui.add(
                                egui::Label::new(RichText::new("Nicht gespeicherte Änderungen").strong().color(TINTE))
                                    .truncate(),
                            );
                        } else {
                            ui.label(RichText::new("✔ Alles gespeichert").color(GRUEN));
                        }
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(HINTERGRUND).inner_margin(egui::Margin::same(18.0)))
            .show(ctx, |ui| {
                let seite_id = match self.seite {
                    Seite::Einstellungen => "seite-einstellungen",
                    Seite::Soundboard => "seite-soundboard",
                    Seite::Statistik => "seite-statistik",
                };
                egui::ScrollArea::vertical().id_salt(seite_id).auto_shrink([false, false]).show(ui, |ui| {
                    egui::Frame::none()
                        .inner_margin(egui::Margin { left: 0.0, right: 12.0, top: 0.0, bottom: 0.0 })
                        .show(ui, |ui| {
                            self.kopf(ui);
                            self.seiten_leiste(ui);
                            match self.seite {
                                Seite::Einstellungen => {
                                    self.profil_leiste(ui);
                                    ui.label(RichText::new("Deine Sounds").size(22.0).strong().color(TINTE));
                                    let mut i = 0;
                                    while i < self.e.sounds.len() {
                                        self.sound_karte(ui, i);
                                        i += 1;
                                    }
                                    if self.e.sounds.is_empty() {
                                        ui.label(
                                            RichText::new("In diesem Profil gibt es noch keinen Sound. Füg unten einen hinzu!")
                                                .color(GRAU),
                                        );
                                        ui.add_space(8.0);
                                    }
                                    self.neuer_sound_karte(ui);
                                    self.allgemein_karte(ui);
                                }
                                Seite::Soundboard => self.soundboard_seite(ui),
                                Seite::Statistik => self.statistik_seite(ui),
                            }
                            self.fuss(ui);
                        });
                });
            });

        self.aufnahme_fenster_zeigen(ctx);
        self.schnitt_fenster_zeigen(ctx);
        self.brett_zeigen(ctx);
    }
}

// ================= Bausteine =================

#[derive(Clone, Copy, PartialEq)]
enum Seite {
    Einstellungen,
    Soundboard,
    Statistik,
}

#[derive(Clone, Copy, PartialEq)]
enum KombiZiel {
    Pause,
    Profil,
    Sound(usize),
}

enum Aktion {
    TasteWeg(String),
    TastenLeeren,
    Aufnehmen,
    AufnahmeFertig,
    Alle(bool),
    Anhoeren,
    VarianteDatei,
    VarianteEingebaut(Eingebaut),
    VarianteAnhoeren(usize),
    VarianteWeg(usize),
    Kombi,
    KombiAbbrechen,
    Modus(Modus),
    ImZufall(usize, bool),
    Schneiden(usize),
    VarianteAufnehmen,
    LoeschenFragen,
    LoeschenAbbrechen,
    Loeschen,
}

/// Farbe (kräftig, hell) für den Sound an Stelle `idx`.
fn farben(idx: usize) -> (Color32, Color32) {
    const PALETTE: [Color32; 6] = [
        GELB,
        PINK,
        Color32::from_rgb(0x4D, 0xA3, 0xFF),
        Color32::from_rgb(0x3D, 0xBE, 0x7A),
        Color32::from_rgb(0x9B, 0x6B, 0xFF),
        ORANGE,
    ];
    let c = PALETTE[idx % PALETTE.len()];
    let hell = |x: u8| x + ((255 - x) as f32 * 0.78) as u8;
    (c, Color32::from_rgb(hell(c.r()), hell(c.g()), hell(c.b())))
}

fn stil(ctx: &egui::Context) {
    let mut v = egui::Visuals::light();
    v.panel_fill = HINTERGRUND;
    v.window_fill = KARTE;
    v.override_text_color = Some(TINTE);
    v.hyperlink_color = Color32::from_rgb(0x1D, 0x6F, 0xB8);
    v.selection.bg_fill = GELB;
    v.selection.stroke = Stroke::new(1.0_f32, TINTE);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
        w.rounding = Rounding::same(10.0);
    }
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, LINIE);
    v.widgets.hovered.bg_stroke = Stroke::new(1.5_f32, GRAU);
    v.widgets.active.bg_stroke = Stroke::new(1.5_f32, TINTE);
    v.widgets.inactive.bg_fill = Color32::from_rgb(0xE3, 0xEC, 0xF5);
    v.widgets.hovered.bg_fill = Color32::from_rgb(0xD5, 0xE3, 0xF0);
    ctx.set_visuals(v);

    let mut s = (*ctx.style()).clone();
    s.text_styles = [
        (egui::TextStyle::Heading, egui::FontId::proportional(26.0)),
        (egui::TextStyle::Body, egui::FontId::proportional(16.0)),
        (egui::TextStyle::Button, egui::FontId::proportional(15.5)),
        (egui::TextStyle::Small, egui::FontId::proportional(13.0)),
        (egui::TextStyle::Monospace, egui::FontId::monospace(14.0)),
    ]
    .into();
    s.spacing.item_spacing = vec2(10.0, 10.0);
    s.spacing.button_padding = vec2(14.0, 8.0);
    s.spacing.interact_size.y = 34.0;
    s.spacing.icon_width = 20.0;
    ctx.set_style(s);
}

fn karte<R>(ui: &mut egui::Ui, inhalt: impl FnOnce(&mut egui::Ui) -> R) {
    egui::Frame::none()
        .fill(KARTE)
        .stroke(Stroke::new(1.0_f32, LINIE))
        .rounding(Rounding::same(16.0))
        .inner_margin(egui::Margin::same(16.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            inhalt(ui);
        });
    ui.add_space(14.0);
}

fn knopf(ui: &mut egui::Ui, text: &str, fill: Color32) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(TINTE).strong())
            .fill(fill)
            .stroke(Stroke::new(1.0_f32, if fill == KARTE { LINIE } else { fill.gamma_multiply(0.85) }))
            .rounding(Rounding::same(10.0))
            .min_size(vec2(0.0, 36.0)),
    )
}

/// Ein Tasten-Chip. Gibt `true` zurück, wenn auf das × geklickt wurde.
fn chip(ui: &mut egui::Ui, text: &str, fill: Color32, entfernbar: bool) -> bool {
    let mut weg = false;
    egui::Frame::none()
        .fill(fill)
        .rounding(Rounding::same(9.0))
        .inner_margin(egui::Margin { left: 10.0, right: if entfernbar { 4.0 } else { 10.0 }, top: 4.0, bottom: 4.0 })
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.horizontal(|ui| {
                ui.label(RichText::new(text).strong().color(TINTE));
                if entfernbar {
                    let x = ui.add(
                        egui::Button::new(RichText::new("×").size(17.0).color(GRAU))
                            .frame(false)
                            .min_size(vec2(24.0, 24.0)),
                    );
                    if x.on_hover_text("Taste entfernen").clicked() {
                        weg = true;
                    }
                }
            });
        });
    weg
}

fn ente_malen(p: &egui::Painter, r: egui::Rect, hops: f32) {
    let unten = r.bottom() - 8.0;
    p.rect_filled(
        egui::Rect::from_center_size(pos2(r.center().x, unten + 2.0), vec2(r.width() - 6.0, 8.0)),
        Rounding::same(4.0),
        WASSER,
    );
    let c = pos2(r.center().x - 6.0, unten - 16.0 - hops);
    // Schwanz
    p.add(egui::Shape::convex_polygon(
        vec![c + vec2(-24.0, -2.0), c + vec2(-32.0, -16.0), c + vec2(-14.0, -8.0)],
        GELB_DUNKEL,
        Stroke::NONE,
    ));
    // Körper
    p.circle_filled(c + vec2(-8.0, 2.0), 17.0, GELB);
    p.circle_filled(c + vec2(8.0, 3.0), 16.0, GELB);
    // Flügel
    p.circle_filled(c + vec2(-2.0, 2.0), 9.0, GELB_DUNKEL);
    // Kopf
    p.circle_filled(c + vec2(16.0, -18.0), 13.0, GELB);
    // Schnabel
    p.add(egui::Shape::convex_polygon(
        vec![c + vec2(26.0, -21.0), c + vec2(40.0, -16.0), c + vec2(26.0, -12.0)],
        ORANGE,
        Stroke::NONE,
    ));
    // Auge
    p.circle_filled(c + vec2(19.0, -21.0), 2.8, TINTE);
    p.circle_filled(c + vec2(20.0, -22.0), 1.0, Color32::WHITE);
}

/// Name einer Taste, die das Fenster selbst bekommen hat – so wie der Tastatur-Hook sie nennt.
fn egui_taste(key: egui::Key) -> String {
    let n = key.name();
    let fest = match n {
        "Space" => "space",
        "Enter" => "enter",
        "Escape" => "esc",
        "Tab" => "tab",
        "Backspace" => "backspace",
        "Delete" => "delete",
        "Insert" => "insert",
        "Home" => "home",
        "End" => "end",
        "PageUp" => "pageup",
        "PageDown" => "pagedown",
        "Up" | "ArrowUp" => "up",
        "Down" | "ArrowDown" => "down",
        "Left" | "ArrowLeft" => "left",
        "Right" | "ArrowRight" => "right",
        "Minus" => "minus",
        "Comma" => "comma",
        "Period" => "dot",
        "Plus" | "Equals" => "equal",
        "Semicolon" => "semicolon",
        "Slash" => "slash",
        "Backslash" => "backslash",
        "Backtick" => "backquote",
        "OpenBracket" => "leftbracket",
        "CloseBracket" => "rightbracket",
        "Quote" => "quote",
        _ => "",
    };
    if !fest.is_empty() {
        return fest.to_string();
    }
    let n = n.strip_prefix("Num").unwrap_or(n);
    n.to_lowercase()
}
