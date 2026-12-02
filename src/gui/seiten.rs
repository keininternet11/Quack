//! Seiten im Quack-Fenster: Leiste oben, Profile, Soundboard, Statistik.

use super::*;
use crate::paket;
use crate::statistik::Statistik;

impl App {
    /// Umschalter zwischen den Seiten.
    pub(super) fn seiten_leiste(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for (seite, text) in [
                (Seite::Einstellungen, "⚙ Einstellungen"),
                (Seite::Soundboard, "▶ Soundboard"),
                (Seite::Statistik, "📊 Statistik"),
            ] {
                let aktiv = self.seite == seite;
                let k = ui.add(
                    egui::Button::new(RichText::new(text).strong().size(16.0).color(TINTE))
                        .fill(if aktiv { GELB } else { KARTE })
                        .stroke(Stroke::new(1.0_f32, if aktiv { GELB_DUNKEL } else { LINIE }))
                        .rounding(Rounding::same(20.0))
                        .min_size(vec2(0.0, 38.0)),
                );
                if k.clicked() {
                    self.seite = seite;
                    self.aufnahme = None;
                    self.kombi_ziel = None;
                }
            }
        });
        ui.add_space(12.0);
    }

    /// Profil wählen, anlegen, umbenennen, löschen – und Sound-Pakete.
    pub(super) fn profil_leiste(&mut self, ui: &mut egui::Ui) {
        let mut wechsel: Option<usize> = None;
        let mut neu_leer = false;
        let mut neu_kopie = false;
        let mut loeschen = false;
        let mut exportieren = false;
        let mut importieren = false;

        karte(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Profil").size(20.0).strong().color(TINTE));
                let namen: Vec<String> = self.e.profile.iter().map(|p| p.name.clone()).collect();
                egui::ComboBox::from_id_salt("profil")
                    .selected_text(RichText::new(self.e.profil_name()).strong())
                    .width(180.0)
                    .show_ui(ui, |ui| {
                        for (k, n) in namen.iter().enumerate() {
                            if ui.selectable_label(k == self.e.aktiv, n).clicked() {
                                wechsel = Some(k);
                            }
                        }
                    });
                ui.menu_button(RichText::new("+ Neues Profil …").strong().color(TINTE), |ui| {
                    if ui.button("Leeres Profil").clicked() {
                        neu_leer = true;
                        ui.close_menu();
                    }
                    if ui.button(format!("Kopie von „{}“", self.e.profil_name())).clicked() {
                        neu_kopie = true;
                        ui.close_menu();
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.label("Name");
                let k = self.e.aktiv;
                if let Some(p) = self.e.profile.get_mut(k) {
                    ui.add(egui::TextEdit::singleline(&mut p.name).desired_width(200.0));
                }
                if self.e.profile.len() > 1 && !self.profil_loeschen_frage && knopf(ui, "Löschen", KARTE).clicked() {
                    self.profil_loeschen_frage = true;
                }
            });
            if self.profil_loeschen_frage {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("Profil „{}“ mit allen Sounds löschen?", self.e.profil_name()))
                            .strong()
                            .color(ROT),
                    );
                    if knopf(ui, "Ja, löschen", Color32::from_rgb(0xFF, 0xD6, 0xD6)).clicked() {
                        loeschen = true;
                    }
                    if knopf(ui, "Nein", KARTE).clicked() {
                        self.profil_loeschen_frage = false;
                    }
                });
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Sound-Paket").color(TINTE));
                if knopf(ui, "Exportieren …", KARTE)
                    .on_hover_text("Dieses Profil mit allen Sounds als eine Datei speichern – zum Weitergeben")
                    .clicked()
                {
                    exportieren = true;
                }
                if knopf(ui, "Importieren …", KARTE)
                    .on_hover_text("Ein Sound-Paket (.quackpack) als neues Profil hinzufügen")
                    .clicked()
                {
                    importieren = true;
                }
            });
            if self.e.profile.len() > 1 {
                let tipp = match &self.e.profil_kombi {
                    Some(k) => format!("Wechseln geht auch mit {} oder über die Ente in der Taskleiste.", k.anzeige()),
                    None => "Wechseln geht auch über die Ente in der Taskleiste.".to_string(),
                };
                ui.label(RichText::new(tipp).size(13.0).color(GRAU));
            }
        });

        if let Some(k) = wechsel {
            self.e.profil_wechseln(k);
            self.aufnahme = None;
            self.kombi_ziel = None;
            self.loeschen_frage = None;
            self.profil_loeschen_frage = false;
        }
        if neu_leer {
            self.e.profil_neu("Neues Profil", Vec::new());
            self.melden("Neues Profil angelegt. Füg Sounds hinzu und klick auf Speichern.", false);
        }
        if neu_kopie {
            let name = format!("{} Kopie", self.e.profil_name());
            let sounds = self.e.sounds.clone();
            self.e.profil_neu(&name, sounds);
            self.melden("Profil kopiert. Klick unten auf Speichern.", false);
        }
        if loeschen {
            self.e.profil_loeschen();
            self.profil_loeschen_frage = false;
            self.melden("Profil gelöscht. Klick unten auf Speichern.", false);
        }
        if exportieren {
            self.paket_exportieren();
        }
        if importieren {
            self.paket_importieren();
        }
    }

    fn paket_exportieren(&mut self) {
        let name = self.e.profil_name().to_string();
        let Some(ziel) = rfd::FileDialog::new()
            .set_title("Sound-Paket speichern")
            .set_file_name(format!("{name}.quackpack"))
            .add_filter("Quack-Sound-Paket", &["quackpack"])
            .save_file()
        else {
            return;
        };
        match paket::exportieren(&name, &self.e.sounds, &ziel) {
            Ok(()) => self.melden(format!("Paket „{name}“ gespeichert."), false),
            Err(e) => self.melden(e, true),
        }
    }

    fn paket_importieren(&mut self) {
        let Some(datei) = rfd::FileDialog::new()
            .set_title("Sound-Paket öffnen")
            .add_filter("Quack-Sound-Paket", &["quackpack"])
            .pick_file()
        else {
            return;
        };
        match paket::importieren(&datei) {
            Ok((name, sounds)) => {
                let anzahl = sounds.len();
                self.e.profil_neu(&name, sounds);
                self.melden(
                    format!("Paket mit {anzahl} Sounds als Profil „{}“ hinzugefügt. Klick auf Speichern.", self.e.profil_name()),
                    false,
                );
            }
            Err(e) => self.melden(e, true),
        }
    }

    /// Große Knöpfe für alle Sounds zum Draufklicken.
    pub(super) fn soundboard_seite(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("Soundboard · {}", self.e.profil_name())).size(22.0).strong().color(TINTE));
        });
        ui.label(RichText::new("Klick auf einen Sound, um ihn abzuspielen.").color(GRAU));
        let mut oben = self.immer_oben;
        if ui
            .checkbox(&mut oben, "Fenster immer im Vordergrund")
            .on_hover_text("Praktisch beim Streamen: das Soundboard bleibt über allen anderen Fenstern")
            .changed()
        {
            self.immer_oben = oben;
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::WindowLevel(if oben {
                egui::WindowLevel::AlwaysOnTop
            } else {
                egui::WindowLevel::Normal
            }));
        }
        ui.add_space(8.0);

        if self.e.sounds.is_empty() {
            ui.label(RichText::new("In diesem Profil gibt es noch keine Sounds.").italics().color(GRAU));
            return;
        }

        let abstand = 10.0;
        let breite = ui.available_width();
        let spalten = ((breite + abstand) / 170.0).floor().max(1.0) as usize;
        let w = (breite - abstand * (spalten as f32 - 1.0)) / spalten as f32;
        let h = 92.0;
        let mut abspielen: Option<usize> = None;

        let indizes: Vec<usize> = (0..self.e.sounds.len()).collect();
        for reihe in indizes.chunks(spalten) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = abstand;
                for &i in reihe {
                    let (farbe, hell) = farben(i);
                    let (rect, antwort) = ui.allocate_exact_size(vec2(w, h), Sense::click());
                    let gedrueckt = antwort.is_pointer_button_down_on();
                    let fill = if gedrueckt { farbe } else if antwort.hovered() { farbe.gamma_multiply(0.85) } else { hell };
                    let p = ui.painter();
                    p.rect(rect, Rounding::same(16.0), fill, Stroke::new(2.0_f32, farbe));
                    let s = &self.e.sounds[i];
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
                        abspielen = Some(i);
                    }
                }
            });
            ui.add_space(abstand);
        }
        if let Some(i) = abspielen {
            self.anhoeren(i);
        }
    }

    /// Wie oft wurde gequakt?
    pub(super) fn statistik_seite(&mut self, ui: &mut egui::Ui) {
        let neu_laden = self.statistik.as_ref().map_or(true, |(t, _)| t.elapsed() > Duration::from_secs(2));
        if neu_laden {
            self.statistik = Some((Instant::now(), Statistik::laden()));
        }
        ui.ctx().request_repaint_after(Duration::from_secs(2));
        let st = self.statistik.as_ref().map(|(_, s)| s.clone()).unwrap_or_default();

        ui.label(RichText::new("Statistik").size(22.0).strong().color(TINTE));
        ui.label(RichText::new("Gezählt wird, solange Quack im Hintergrund läuft.").color(GRAU));
        ui.add_space(6.0);

        // Drei große Zahlen
        ui.columns(3, |spalten| {
            for (ui, (titel, wert)) in spalten.iter_mut().zip([
                ("Heute", format_zahl(st.heute_aktuell())),
                ("Insgesamt", format_zahl(st.gesamt)),
                ("Gezählt seit", datum_deutsch(&st.seit)),
            ]) {
                egui::Frame::none()
                    .fill(KARTE)
                    .stroke(Stroke::new(1.0_f32, LINIE))
                    .rounding(Rounding::same(16.0))
                    .inner_margin(egui::Margin::same(12.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(titel).color(GRAU));
                        let gross = if titel == "Gezählt seit" { 19.0 } else { 28.0 };
                        ui.add(egui::Label::new(RichText::new(wert).size(gross).strong().color(TINTE)).wrap_mode(egui::TextWrapMode::Extend));
                    });
            }
        });
        ui.add_space(14.0);

        let balken_liste = |ui: &mut egui::Ui, titel: &str, eintraege: Vec<(String, u64)>, farbe: Color32| {
            karte(ui, |ui| {
                ui.label(RichText::new(titel).size(18.0).strong().color(TINTE));
                if eintraege.is_empty() {
                    ui.label(RichText::new("Noch nichts gezählt.").italics().color(GRAU));
                    return;
                }
                let max = eintraege.iter().map(|(_, n)| *n).max().unwrap_or(1).max(1);
                for (name, n) in eintraege {
                    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(rect, Rounding::same(8.0), Color32::from_rgb(0xF1, 0xF6, 0xFB));
                    let mut voll = rect;
                    voll.set_width((rect.width() * n as f32 / max as f32).max(6.0));
                    p.rect_filled(voll, Rounding::same(8.0), farbe);
                    p.text(rect.left_center() + vec2(10.0, 0.0), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(14.5), TINTE);
                    p.text(
                        rect.right_center() - vec2(10.0, 0.0),
                        egui::Align2::RIGHT_CENTER,
                        format_zahl(n),
                        egui::FontId::proportional(14.5),
                        TINTE,
                    );
                }
            });
        };

        let mut tasten: Vec<(String, u64)> = st.tasten.iter().map(|(k, n)| (anzeigename(k), *n)).collect();
        tasten.sort_by(|a, b| b.1.cmp(&a.1));
        tasten.truncate(10);
        balken_liste(ui, "Meistgedrückte Tasten", tasten, GELB);

        let mut sounds: Vec<(String, u64)> = st.sounds.iter().map(|(k, n)| (k.clone(), *n)).collect();
        sounds.sort_by(|a, b| b.1.cmp(&a.1));
        sounds.truncate(10);
        balken_liste(ui, "Sounds", sounds, PINK.gamma_multiply(0.6));

        if self.stat_reset_frage {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Statistik wirklich auf 0 setzen?").strong().color(ROT));
                if knopf(ui, "Ja, zurücksetzen", Color32::from_rgb(0xFF, 0xD6, 0xD6)).clicked() {
                    system::statistik_zuruecksetzen();
                    self.stat_reset_frage = false;
                    self.statistik = None;
                    self.melden("Statistik zurückgesetzt.", false);
                }
                if knopf(ui, "Nein", KARTE).clicked() {
                    self.stat_reset_frage = false;
                }
            });
        } else if knopf(ui, "Statistik zurücksetzen", KARTE).clicked() {
            self.stat_reset_frage = true;
        }
        ui.add_space(8.0);
    }
}

/// 12345 -> "12.345"
fn format_zahl(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// "2026-12-02" -> "02.12.2026"
fn datum_deutsch(d: &str) -> String {
    let t: Vec<&str> = d.split('-').collect();
    if t.len() == 3 { format!("{}.{}.{}", t[2], t[1], t[0]) } else { d.to_string() }
}
