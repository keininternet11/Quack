//! Werkzeug-Fenster: mit dem Mikrofon aufnehmen und Sounds zuschneiden.

use super::*;
use crate::aufnahme::{self, Aufnahme};
use crate::bearbeitung::{self, Samples};

/// Wohin kommt die Aufnahme? `None` = neuer Sound, `Some(i)` = Variante von Sound i.
pub(super) struct AufnahmeFenster {
    ziel: Option<usize>,
    zustand: AZustand,
    mikrofone: Vec<String>,
}

enum AZustand {
    Bereit,
    Countdown(Instant),
    Laeuft(Aufnahme),
    Fertig(Samples),
    Fehler(String),
}

pub(super) struct Schnitt {
    idx: usize,
    variante: usize,
    samples: Samples,
    start: usize,
    ende: usize,
    angleichen: bool,
    /// welcher Griff gerade gezogen wird: 0 = Start, 1 = Ende
    griff: Option<u8>,
}

impl App {
    pub(super) fn aufnahme_oeffnen(&mut self, ziel: Option<usize>) {
        self.aufnahme = None;
        let mikrofone = aufnahme::mikrofone();
        if self.mikrofon.is_none() {
            self.mikrofon = aufnahme::standard_mikrofon();
        }
        self.aufnahme_fenster = Some(AufnahmeFenster { ziel, zustand: AZustand::Bereit, mikrofone });
    }

    pub(super) fn schnitt_oeffnen(&mut self, idx: usize, variante: usize) {
        let Some(q) = self.e.sounds.get(idx).and_then(|s| s.quellen.get(variante)).cloned() else { return };
        let Some(samples) = self.klang(&q).and_then(|k| bearbeitung::dekodieren(&k)) else {
            self.melden("Dieser Sound lässt sich nicht öffnen.", true);
            return;
        };
        let ende = samples.daten.len();
        self.schnitt = Some(Schnitt { idx, variante, samples, start: 0, ende, angleichen: true, griff: None });
    }

    pub(super) fn aufnahme_fenster_zeigen(&mut self, ctx: &egui::Context) {
        let Some(mut f) = self.aufnahme_fenster.take() else { return };
        let mut offen = true;
        let mut speichern: Option<Samples> = None;
        let mut anhoeren: Option<Samples> = None;

        // Zustandswechsel, die von der Zeit abhängen
        f.zustand = match std::mem::replace(&mut f.zustand, AZustand::Bereit) {
            AZustand::Countdown(t) if t.elapsed() >= Duration::from_secs(3) => {
                match aufnahme::starten(self.mikrofon.as_deref()) {
                    Ok(a) => AZustand::Laeuft(a),
                    Err(e) => AZustand::Fehler(e),
                }
            }
            AZustand::Laeuft(a) if a.voll() => aufnahme_beenden(a),
            anders => anders,
        };

        let titel = match f.ziel {
            Some(i) => format!("Variante für „{}“ aufnehmen", self.e.sounds.get(i).map(|s| s.name.as_str()).unwrap_or("Sound")),
            None => "Neuen Sound aufnehmen".to_string(),
        };
        egui::Window::new(titel)
            .collapsible(false)
            .resizable(false)
            .default_width(fensterbreite(ctx, 440.0))
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .open(&mut offen)
            .show(ctx, |ui| {
                ui.set_width(fensterbreite(ctx, 440.0));
                let mut neuer_zustand: Option<AZustand> = None;
                match &f.zustand {
                    AZustand::Bereit => {
                        ui.horizontal(|ui| {
                            ui.label("Mikrofon");
                            let anzeige = self.mikrofon.clone().unwrap_or_else(|| "Standard".into());
                            egui::ComboBox::from_id_salt("mikrofon")
                                .selected_text(anzeige)
                                .width(fensterbreite(ctx, 440.0) - 110.0)
                                .show_ui(ui, |ui| {
                                    for m in &f.mikrofone {
                                        if ui.selectable_label(self.mikrofon.as_deref() == Some(m), m).clicked() {
                                            self.mikrofon = Some(m.clone());
                                        }
                                    }
                                });
                        });
                        if f.mikrofone.is_empty() {
                            ui.label(RichText::new("Kein Mikrofon gefunden – ist eins angeschlossen?").color(ROT));
                        }
                        ui.label(
                            RichText::new(format!(
                                "Nach einem Countdown nimmt Quack bis zu {} Sekunden auf. Stille am Anfang und Ende wird automatisch abgeschnitten.",
                                aufnahme::MAX_SEKUNDEN as u32
                            ))
                            .color(GRAU),
                        );
                        if knopf(ui, "Aufnahme starten", Color32::from_rgb(0xFF, 0xD6, 0xD6)).clicked() {
                            neuer_zustand = Some(AZustand::Countdown(Instant::now()));
                        }
                    }
                    AZustand::Countdown(t) => {
                        let rest = 3 - t.elapsed().as_secs().min(2);
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new("Gleich geht's los …").color(GRAU));
                            ui.label(RichText::new(rest.to_string()).size(64.0).strong().color(ROT));
                        });
                    }
                    AZustand::Laeuft(a) => {
                        let puls = (ui.input(|i| i.time) * 4.0).sin() as f32 * 0.5 + 0.5;
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                            ui.painter().circle_filled(r.center(), 5.0 + puls * 3.0, ROT);
                            ui.label(
                                RichText::new(format!("Aufnahme läuft … {:.1} s von {} s", a.sekunden(), aufnahme::MAX_SEKUNDEN as u32))
                                    .strong()
                                    .color(TINTE),
                            );
                        });
                        // Pegelanzeige
                        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 14.0), Sense::hover());
                        ui.painter().rect_filled(r, Rounding::same(7.0), Color32::from_rgb(0xE3, 0xEC, 0xF5));
                        let mut voll = r;
                        voll.set_width(r.width() * a.pegel().clamp(0.0, 1.0).sqrt());
                        ui.painter().rect_filled(voll, Rounding::same(7.0), GRUEN);
                        if knopf(ui, "Stopp", KARTE).clicked() {
                            neuer_zustand = Some(AZustand::Bereit); // Platzhalter, wird unten ersetzt
                        }
                    }
                    AZustand::Fertig(s) => {
                        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 90.0), Sense::hover());
                        wellenform_malen(ui.painter(), r, &s.daten, None);
                        ui.label(RichText::new(format!("Länge: {:.2} s", s.dauer())).color(GRAU));
                        ui.horizontal_wrapped(|ui| {
                            if knopf(ui, "▶ Anhören", KARTE).clicked() {
                                anhoeren = Some(s.clone());
                            }
                            if knopf(ui, "Neu aufnehmen", KARTE).clicked() {
                                neuer_zustand = Some(AZustand::Bereit);
                            }
                            let text = if f.ziel.is_some() { "Als Variante speichern" } else { "Als neuen Sound speichern" };
                            if knopf(ui, text, GELB).clicked() {
                                speichern = Some(s.clone());
                            }
                        });
                    }
                    AZustand::Fehler(e) => {
                        ui.label(RichText::new(e).strong().color(ROT));
                        ui.label(
                            RichText::new(if cfg!(windows) {
                                "Tipp: Unter Windows-Einstellungen > Datenschutz > Mikrofon muss „Desktop-Apps den Zugriff erlauben“ an sein."
                            } else {
                                "Tipp: Prüf in den Systemeinstellungen unter Audio, ob das Mikrofon an und nicht stumm ist."
                            })
                            .size(13.5)
                            .color(GRAU),
                        );
                        if knopf(ui, "Nochmal versuchen", KARTE).clicked() {
                            neuer_zustand = Some(AZustand::Bereit);
                        }
                    }
                }
                if let Some(z) = neuer_zustand {
                    f.zustand = match (std::mem::replace(&mut f.zustand, AZustand::Bereit), z) {
                        // Stopp gedrückt: Aufnahme beenden und aufbereiten
                        (AZustand::Laeuft(a), AZustand::Bereit) => aufnahme_beenden(a),
                        (_, z) => z,
                    };
                }
            });

        if let Some(s) = anhoeren {
            self.samples_abspielen(&s);
        }
        if let Some(s) = speichern {
            match bearbeitung::als_wav_speichern(&s, "aufnahme") {
                Ok(q) => match f.ziel {
                    Some(i) if i < self.e.sounds.len() => {
                        self.e.sounds[i].quellen.push(q);
                        self.melden("Aufnahme als Variante hinzugefügt. Klick unten auf Speichern.", false);
                    }
                    _ => {
                        let n = self.e.sounds.iter().filter(|s| s.name.starts_with("Aufnahme")).count() + 1;
                        self.sound_anhaengen(SoundEintrag::neu(format!("Aufnahme {n}"), q));
                    }
                },
                Err(e) => self.melden(format!("Speichern fehlgeschlagen: {e}"), true),
            }
            return; // Fenster schließen
        }
        if offen {
            self.aufnahme_fenster = Some(f);
        }
    }

    pub(super) fn schnitt_fenster_zeigen(&mut self, ctx: &egui::Context) {
        let Some(mut sch) = self.schnitt.take() else { return };
        let mut offen = true;
        let mut anhoeren: Option<Samples> = None;
        let mut uebernehmen = false;
        let n = sch.samples.daten.len().max(1);
        let rate = sch.samples.rate.max(1) as f32;
        let name = self.e.sounds.get(sch.idx).map(|s| s.name.clone()).unwrap_or_default();

        egui::Window::new(format!("✂ „{name}“ zuschneiden"))
            .collapsible(false)
            .resizable(false)
            .default_width(fensterbreite(ctx, 520.0))
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .open(&mut offen)
            .show(ctx, |ui| {
                ui.set_width(fensterbreite(ctx, 520.0));
                ui.label(RichText::new("Zieh die gelben Griffe auf Anfang und Ende des Sounds.").color(GRAU));
                let (rect, antwort) = ui.allocate_exact_size(vec2(ui.available_width(), 150.0), Sense::click_and_drag());
                wellenform_malen(ui.painter(), rect, &sch.samples.daten, Some((sch.start, sch.ende)));

                let x_zu_index = |x: f32| (((x - rect.left()) / rect.width()).clamp(0.0, 1.0) * n as f32) as usize;
                let index_zu_x = |i: usize| rect.left() + rect.width() * i as f32 / n as f32;
                if let Some(pos) = antwort.interact_pointer_pos() {
                    if antwort.drag_started() || antwort.clicked() {
                        let d_start = (pos.x - index_zu_x(sch.start)).abs();
                        let d_ende = (pos.x - index_zu_x(sch.ende)).abs();
                        sch.griff = Some(if d_start <= d_ende { 0 } else { 1 });
                    }
                    let mindest = (rate * 0.02) as usize;
                    let i = x_zu_index(pos.x);
                    match sch.griff {
                        Some(0) => sch.start = i.min(sch.ende.saturating_sub(mindest)),
                        Some(_) => sch.ende = i.max(sch.start + mindest).min(n),
                        None => {}
                    }
                }
                if antwort.drag_stopped() || antwort.clicked() {
                    sch.griff = None;
                }

                ui.label(
                    RichText::new(format!(
                        "Anfang {:.2} s  ·  Ende {:.2} s  ·  Länge {:.2} s",
                        sch.start as f32 / rate,
                        sch.ende as f32 / rate,
                        (sch.ende - sch.start) as f32 / rate
                    ))
                    .color(TINTE),
                );
                ui.horizontal_wrapped(|ui| {
                    if knopf(ui, "▶ Auswahl anhören", KARTE).clicked() {
                        anhoeren = Some(bearbeitung::ausschnitt(&sch.samples, sch.start, sch.ende, sch.angleichen));
                    }
                    if knopf(ui, "Stille wegschneiden", KARTE)
                        .on_hover_text("Setzt Anfang und Ende automatisch dorthin, wo der Sound wirklich anfängt und aufhört")
                        .clicked()
                    {
                        let (a, b) = bearbeitung::stille_grenzen(&sch.samples);
                        sch.start = a;
                        sch.ende = b;
                    }
                    if knopf(ui, "Alles", KARTE).clicked() {
                        sch.start = 0;
                        sch.ende = n;
                    }
                });
                ui.checkbox(&mut sch.angleichen, "Lautstärke angleichen (so laut wie die anderen Sounds)");
                ui.horizontal(|ui| {
                    if knopf(ui, "Übernehmen", GELB).clicked() {
                        uebernehmen = true;
                    }
                });
            });

        if let Some(s) = anhoeren {
            self.samples_abspielen(&s);
        }
        if uebernehmen {
            let neu = bearbeitung::ausschnitt(&sch.samples, sch.start, sch.ende, sch.angleichen);
            match bearbeitung::als_wav_speichern(&neu, &format!("{name}-geschnitten")) {
                Ok(q) => {
                    if let Some(v) = self.e.sounds.get_mut(sch.idx).and_then(|s| s.quellen.get_mut(sch.variante)) {
                        *v = q;
                    }
                    self.melden("Zugeschnitten. Klick unten auf Speichern.", false);
                    self.anhoeren_variante(sch.idx, sch.variante);
                }
                Err(e) => self.melden(format!("Speichern fehlgeschlagen: {e}"), true),
            }
            return;
        }
        if offen {
            self.schnitt = Some(sch);
        }
    }
}

/// Aufnahme stoppen, Stille abschneiden und Lautstärke angleichen.
fn aufnahme_beenden(a: Aufnahme) -> AZustand {
    let roh = a.beenden();
    let spitze = roh.daten.iter().fold(0.0_f32, |m, x| m.max(x.abs()));
    if roh.daten.len() < (roh.rate as usize / 10) || spitze < 0.01 {
        return AZustand::Fehler("Es kam nichts an – ist das Mikrofon an und nicht stummgeschaltet?".into());
    }
    let (a, b) = bearbeitung::stille_grenzen(&roh);
    AZustand::Fertig(bearbeitung::ausschnitt(&roh, a, b, true))
}

/// Wellenform zeichnen, optional mit Auswahl (Start, Ende).
pub(super) fn wellenform_malen(p: &egui::Painter, r: egui::Rect, daten: &[f32], auswahl: Option<(usize, usize)>) {
    p.rect_filled(r, Rounding::same(10.0), Color32::from_rgb(0xF1, 0xF6, 0xFB));
    let spalten = r.width().max(1.0) as usize;
    let mitte = r.center().y;
    let hoehe = r.height() * 0.45;
    let n = daten.len().max(1);
    for (i, (lo, hi)) in bearbeitung::spitzen(daten, spalten).into_iter().enumerate() {
        let x = r.left() + i as f32 + 0.5;
        let idx = i * n / spalten;
        let drin = auswahl.map_or(true, |(a, b)| idx >= a && idx < b);
        let farbe = if drin { TINTE } else { Color32::from_rgb(0xB8, 0xC6, 0xD4) };
        p.line_segment([pos2(x, mitte - hi * hoehe), pos2(x, mitte - lo * hoehe)], Stroke::new(1.0_f32, farbe));
    }
    if let Some((a, b)) = auswahl {
        for (i, beschriftung, ausrichtung, versatz) in
            [(a, "Anfang", egui::Align2::LEFT_CENTER, 6.0), (b, "Ende", egui::Align2::RIGHT_CENTER, -6.0)]
        {
            let x = r.left() + r.width() * i as f32 / n as f32;
            p.line_segment([pos2(x, r.top()), pos2(x, r.bottom())], Stroke::new(3.0_f32, GELB_DUNKEL));
            p.circle_filled(pos2(x, r.top() + 8.0), 7.0, GELB);
            p.text(pos2(x + versatz, r.bottom() - 10.0), ausrichtung, beschriftung, egui::FontId::proportional(11.0), GRAU);
        }
    }
}

/// Breite für Werkzeug-Fenster: höchstens `wunsch`, aber nie breiter als das Hauptfenster.
fn fensterbreite(ctx: &egui::Context, wunsch: f32) -> f32 {
    (ctx.screen_rect().width() - 60.0).clamp(300.0, wunsch)
}
