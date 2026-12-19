//! Das Soundboard als eigenes Fenster – zum Rausziehen aus dem Quack-Fenster.
//!
//! Das Fenster läuft als eigener "Viewport": Es spielt Sounds auch dann ab,
//! wenn das Quack-Fenster minimiert ist. Deshalb hat es seine eigenen Daten
//! (Sounds, Lautstärke, Lautsprecher) und spielt selbst ab.

use super::*;

const BRETT_ID: &str = "quack-soundboard";

/// Was das Soundboard-Fenster braucht. Wird vom Quack-Fenster aktuell gehalten.
pub(super) struct Brett {
    /// Ist das eigene Fenster offen?
    pub offen: bool,
    /// Immer im Vordergrund?
    pub oben: bool,
    /// Im Fenster auf "Zurück ins Quack-Fenster" geklickt?
    pub zurueck: bool,
    pub profil: String,
    pub sounds: Vec<SoundEintrag>,
    pub lautstaerke: f32,
    handle: Option<OutputStreamHandle>,
    cache: HashMap<Quelle, Option<Klang>>,
    varianten: Vec<Auswahl>,
    wahl: Vec<Auswahl>,
    zufall: Zufall,
    meldung: Option<(String, Instant)>,
}

impl Brett {
    pub fn neu(handle: Option<OutputStreamHandle>) -> Self {
        Brett {
            offen: false,
            oben: false,
            zurueck: false,
            profil: String::new(),
            sounds: Vec::new(),
            lautstaerke: 1.0,
            handle,
            cache: HashMap::new(),
            varianten: Vec::new(),
            wahl: Vec::new(),
            zufall: Zufall::neu(),
            meldung: None,
        }
    }

    /// Spielt einen Sound so ab, wie Quack es auch tun würde
    /// (Varianten-Reihenfolge, Zufalls-Sound, Tonhöhe).
    fn spielen(&mut self, idx: usize) -> Result<(), &'static str> {
        let n = self.sounds.len();
        if idx >= n {
            return Ok(());
        }
        self.varianten.resize(n, Auswahl::default());
        self.wahl.resize(n, Auswahl::default());

        let (ziel, extra) = if self.sounds[idx].ist_zufall() {
            let kandidaten: Vec<usize> = self
                .sounds
                .iter()
                .enumerate()
                .filter(|(_, s)| !s.ist_zufall() && s.im_zufall)
                .map(|(i, _)| i)
                .collect();
            let modus = self.sounds[idx].modus;
            match self.wahl[idx].naechste(kandidaten.len(), modus, &mut self.zufall) {
                Some(k) => (kandidaten[k], self.sounds[idx].pegel),
                None => return Err("Beim Zufalls-Sound ist kein Sound angehakt."),
            }
        } else {
            (idx, 1.0)
        };

        let s = &self.sounds[ziel];
        let (anzahl, modus, tonhoehe) = (s.quellen.len(), s.modus, s.tonhoehe);
        let lautstaerke = self.lautstaerke * s.pegel * extra;
        let Some(v) = self.varianten[ziel].naechste(anzahl, modus, &mut self.zufall) else {
            return Err("Dieser Sound hat keine Datei.");
        };
        let q = self.sounds[ziel].quellen[v].clone();
        let klang = self.cache.entry(q.clone()).or_insert_with(|| Klang::laden(&q)).clone();
        let Some(k) = klang else {
            return Err("Diese Sounddatei fehlt oder ist kaputt.");
        };
        let Some(handle) = &self.handle else {
            return Err("Kein Lautsprecher gefunden.");
        };
        let tempo = 1.0 + tonhoehe * self.zufall.plus_minus_eins();
        k.abspielen_mit(handle, lautstaerke, tempo);
        Ok(())
    }
}

impl App {
    pub(super) fn brett(&self) -> std::sync::MutexGuard<'_, Brett> {
        self.brett.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(super) fn brett_offen(&self) -> bool {
        self.brett().offen
    }

    /// Soundboard in ein eigenes Fenster packen.
    pub(super) fn brett_rausziehen(&mut self, ctx: &egui::Context) {
        let oben = self.immer_oben;
        {
            let mut b = self.brett();
            b.offen = true;
            b.zurueck = false;
            b.oben = oben;
        }
        // "Immer im Vordergrund" wandert mit ins neue Fenster
        if oben {
            self.immer_oben = false;
            ctx.send_viewport_cmd_to(
                egui::ViewportId::ROOT,
                egui::ViewportCommand::WindowLevel(egui::WindowLevel::Normal),
            );
        }
    }

    /// Soundboard zurück ins Quack-Fenster holen.
    pub(super) fn brett_zurueckholen(&mut self, ctx: &egui::Context) {
        {
            let mut b = self.brett();
            b.offen = false;
            b.zurueck = false;
        }
        self.seite = Seite::Soundboard;
        ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Focus);
    }

    /// Jedes Bild im Quack-Fenster: Soundboard-Fenster zeigen und aktuell halten.
    pub(super) fn brett_zeigen(&mut self, ctx: &egui::Context) {
        if self.brett().zurueck {
            self.brett_zurueckholen(ctx);
        }
        let id = egui::ViewportId::from_hash_of(BRETT_ID);
        let (titel, oben) = {
            let mut b = self.brett();
            if !b.offen {
                return;
            }
            let mut neu_malen = false;
            if b.sounds != self.e.sounds {
                b.sounds = self.e.sounds.clone();
                b.varianten.clear();
                b.wahl.clear();
                b.cache.clear();
                neu_malen = true;
            }
            if b.profil != self.e.profil_name() {
                b.profil = self.e.profil_name().to_string();
                neu_malen = true;
            }
            b.lautstaerke = self.e.lautstaerke;
            if neu_malen {
                ctx.request_repaint_of(id);
            }
            (format!("Quack Soundboard · {}", b.profil), b.oben)
        };

        let builder = egui::ViewportBuilder::default()
            .with_title(titel)
            .with_app_id("quack")
            .with_inner_size([520.0, 420.0])
            .with_min_inner_size([300.0, 220.0])
            .with_icon(self.icon.clone())
            .with_window_level(if oben { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal });
        let brett = self.brett.clone();
        ctx.show_viewport_deferred(id, builder, move |ctx, klasse| {
            malen(ctx, klasse, &brett);
        });
    }
}

/// Inhalt des Soundboard-Fensters.
fn malen(ctx: &egui::Context, klasse: egui::ViewportClass, brett: &Arc<Mutex<Brett>>) {
    let mut b = brett.lock().unwrap_or_else(|e| e.into_inner());

    // Kann das System keine zweiten Fenster? Dann als Fenster im Quack-Fenster.
    if klasse == egui::ViewportClass::Embedded {
        let mut offen = true;
        egui::Window::new("Soundboard")
            .open(&mut offen)
            .default_size([420.0, 320.0])
            .show(ctx, |ui| inhalt(ui, &mut b, false));
        if !offen {
            b.offen = false;
        }
        return;
    }

    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(HINTERGRUND).inner_margin(egui::Margin::same(12.0)))
        .show(ctx, |ui| inhalt(ui, &mut b, true));

    if ctx.input(|i| i.viewport().close_requested()) {
        // Fenster zu = Soundboard zurück ins Quack-Fenster
        b.zurueck = true;
        ctx.request_repaint_of(egui::ViewportId::ROOT);
    }
}

fn inhalt(ui: &mut egui::Ui, b: &mut Brett, eigenes_fenster: bool) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(format!("▶ {}", b.profil)).size(18.0).strong().color(TINTE));
        ui.add_space(8.0);
        let mut oben = b.oben;
        if eigenes_fenster
            && ui
                .checkbox(&mut oben, "Immer im Vordergrund")
                .on_hover_text("Das Soundboard bleibt über allen anderen Fenstern, z. B. über dem Spiel oder OBS")
                .changed()
        {
            b.oben = oben;
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::WindowLevel(if oben {
                egui::WindowLevel::AlwaysOnTop
            } else {
                egui::WindowLevel::Normal
            }));
        }
        if knopf(ui, "Zurück ins Quack-Fenster", KARTE)
            .on_hover_text("Schließt dieses Fenster, das Soundboard ist dann wieder im Quack-Fenster")
            .clicked()
        {
            b.zurueck = true;
            ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
        }
    });
    ui.add_space(6.0);

    if let Some((text, seit)) = &b.meldung {
        if seit.elapsed() < Duration::from_secs(4) {
            ui.label(RichText::new(text).strong().color(ROT));
            ui.ctx().request_repaint_after(Duration::from_millis(500));
        }
    }

    egui::ScrollArea::vertical().id_salt("brett-extern").auto_shrink([false, false]).show(ui, |ui| {
        if b.sounds.is_empty() {
            ui.label(RichText::new("In diesem Profil gibt es noch keine Sounds.").italics().color(GRAU));
            return;
        }
        if let Some(i) = kacheln(ui, &b.sounds) {
            if let Err(text) = b.spielen(i) {
                b.meldung = Some((text.to_string(), Instant::now()));
            }
        }
    });
}

/// Die großen farbigen Knöpfe. Gibt den angeklickten Sound zurück.
pub(super) fn kacheln(ui: &mut egui::Ui, sounds: &[SoundEintrag]) -> Option<usize> {
    let abstand = 10.0;
    let breite = ui.available_width();
    let spalten = ((breite + abstand) / 170.0).floor().max(1.0) as usize;
    let w = (breite - abstand * (spalten as f32 - 1.0)) / spalten as f32;
    let h = 92.0;
    let mut geklickt: Option<usize> = None;

    let indizes: Vec<usize> = (0..sounds.len()).collect();
    for reihe in indizes.chunks(spalten) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = abstand;
            for &i in reihe {
                let (farbe, hell) = farben(i);
                let (rect, antwort) = ui.allocate_exact_size(vec2(w, h), Sense::click());
                let gedrueckt = antwort.is_pointer_button_down_on();
                let fill = if gedrueckt {
                    farbe
                } else if antwort.hovered() {
                    farbe.gamma_multiply(0.85)
                } else {
                    hell
                };
                let p = ui.painter();
                p.rect(rect, Rounding::same(16.0), fill, Stroke::new(2.0_f32, farbe));
                let s = &sounds[i];
                let name = if s.name.trim().is_empty() { format!("Sound {}", i + 1) } else { s.name.clone() };
                let titel = if s.ist_zufall() { format!("🎲 {name}") } else { name };
                p.text(
                    rect.center() - vec2(0.0, 12.0),
                    egui::Align2::CENTER_CENTER,
                    titel,
                    egui::FontId::proportional(18.0),
                    TINTE,
                );
                let mut tasten: Vec<String> = s.tasten.iter().map(|t| anzeigename(t)).collect();
                tasten.sort();
                let mut unten = tasten.join(" · ");
                if s.alle {
                    unten = if unten.is_empty() { "alle anderen Tasten".into() } else { format!("{unten} · alle anderen") };
                }
                if unten.chars().count() > 28 {
                    unten = unten.chars().take(27).collect::<String>() + "…";
                }
                p.text(
                    rect.center() + vec2(0.0, 16.0),
                    egui::Align2::CENTER_CENTER,
                    unten,
                    egui::FontId::proportional(13.0),
                    GRAU,
                );
                if antwort.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    geklickt = Some(i);
                }
            }
        });
        ui.add_space(abstand);
    }
    geklickt
}
