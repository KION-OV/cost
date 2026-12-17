//! Mengen- und Preiseffekt für eine Fassadenposition in ganzzahligen Eurocent.
use crate::{anzeige::*, design::*, plan::Plan};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
const ALT: i64 = 400;
const PREIS: i64 = 180;
const SUMME: i64 = 847000;
const BUDGET: i64 = 840000;
fn euro(x: i64) -> String {
    format!("{} €", zahl(x as f64 / 100., 0))
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Fach {
    menge: i64,
    preis: i64,
    uebernommen: bool,
}
impl Default for Fach {
    fn default() -> Self {
        Self {
            menge: 440,
            preis: 180,
            uebernommen: false,
        }
    }
}
impl Fach {
    fn mengenanteil(&self) -> i64 {
        (self.menge - ALT) * PREIS * 100
    }
    fn preisanteil(&self) -> i64 {
        (self.preis - PREIS) * self.menge * 100
    }
    fn differenz(&self) -> i64 {
        self.mengenanteil() + self.preisanteil()
    }
    fn prognose(&self) -> i64 {
        SUMME * 100 + self.differenz()
    }
    fn stand(&self) -> i64 {
        if self.uebernommen {
            self.prognose()
        } else {
            SUMME * 100
        }
    }
    pub fn gueltig(&self) -> bool {
        (0..=5000).contains(&self.menge) && (0..=5000).contains(&self.preis)
    }
    pub fn vorschlag(&self) -> Self {
        Self {
            uebernommen: true,
            ..self.clone()
        }
    }
    pub fn empfehlung(&self) -> String {
        format!("Die neue Fläche trägt {} zur Änderung bei, der Preis weitere {}. Ich setze die Position mit {} m² an. Die Prognose im Entwurf liegt dann bei {}.",euro(self.mengenanteil()),euro(self.preisanteil()),self.menge,euro(self.prognose()))
    }
    pub fn fakten(&self) -> Vec<(&'static str, String)> {
        vec![
            ("Bezug", "HF-03".into()),
            ("Bisher", format!("{} m² × {} €", ALT, PREIS)),
            ("Netto neu", euro(self.preis * self.menge * 100)),
            ("Im Entwurf", euro(self.stand())),
        ]
    }
    pub fn zeigen(&mut self, ui: &mut Ui, _: &Plan) {
        let diff = self.prognose() - BUDGET * 100;
        werte(
            ui,
            &[
                ("Budget", euro(BUDGET * 100)),
                ("Bisher", euro(SUMME * 100)),
                ("Variante", euro(self.prognose())),
                ("Zum Budget", euro(diff)),
            ],
        );
        band(ui, "Holzfassade · Kosten der Position");
        let (p, r, _) = flaeche(ui, (flaechenhoehe(ui) - 64.).max(196.), false);
        let rows = [
            ("Bisher", ALT * PREIS, NAVY),
            (
                "Neue Fläche",
                self.menge * PREIS,
                Color32::from_rgb(79, 116, 140),
            ),
            ("Mit neuem Preis", self.menge * self.preis, TEAL),
        ];
        let m = rows.iter().map(|t| t.1).max().unwrap() as f32;
        let x = r.left() + 8.;
        let w = (r.width() - 16.) / m;
        let h = r.height() / 3.;
        for (i, (name, euros, col)) in rows.into_iter().enumerate() {
            let y = r.top() + i as f32 * h + h * 0.5;
            p.text(pos2(x, y - 5.), Align2::LEFT_BOTTOM, name, sem(13.), INK);
            p.text(
                pos2(r.right() - 8., y - 5.),
                Align2::RIGHT_BOTTOM,
                euro(euros * 100),
                sem(13.),
                INK,
            );
            p.rect_filled(Rect::from_min_size(pos2(x, y), vec2(w * m, 16.)), 4, EDGE);
            if euros > 0 {
                p.rect_filled(
                    Rect::from_min_size(pos2(x, y), vec2(w * euros as f32, 16.)),
                    4,
                    col,
                );
            }
        }
        let alt = (self.menge, self.preis);
        ui.horizontal_wrapped(|ui| {
            ui.label("Neue Fläche");
            ui.add(
                DragValue::new(&mut self.menge)
                    .range(0..=5000)
                    .suffix(" m²"),
            );
            ui.label("Einheitspreis");
            ui.add(
                DragValue::new(&mut self.preis)
                    .range(0..=5000)
                    .suffix(" €/m²"),
            );
            if ui.button("Ausgangswerte").clicked() {
                self.menge = ALT;
                self.preis = PREIS;
            }
        });
        if alt != (self.menge, self.preis) {
            self.uebernommen = false;
        }
        textzeile(ui, "Mengeneffekt", &euro(self.mengenanteil()));
        textzeile(ui, "Preiseffekt", &euro(self.preisanteil()));
        textzeile(ui, "Änderung gesamt", &euro(self.differenz()));
        if diff > 0 {
            ui.colored_label(
                WARNUNG,
                format!("Die Variante liegt {} über dem Budget.", euro(diff)),
            );
        } else {
            ui.colored_label(
                GUT,
                format!(
                    "Verbleibender Spielraum im Beispielbudget · {}",
                    euro(-diff)
                ),
            );
        }
    }
}
pub fn pruefe(p: &Plan) -> String {
    let l: f64 = p
        .teile
        .iter()
        .filter(|v| v.art == "Wand")
        .map(|v| v.laenge())
        .sum();
    format!("{} m Wandachsen aus {} Wänden. Für die Fassadenmenge fehlen Zuordnung, Öffnungsabzug und Preisquelle.",zahl(l,2),p.anzahl("Wand"))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preis_und_menge_einmal_rechnen() {
        let mut f = Fach::default();
        assert_eq!(f.differenz(), 720000);
        assert_eq!(f.stand(), 84700000);
        assert_eq!(f.vorschlag().stand(), 85420000);
        f.preis = 220;
        assert_eq!(f.differenz(), (440 * 220 - 400 * 180) * 100);
        f.menge = 0;
        assert_eq!(f.differenz(), -7200000);
        f.preis = -1;
        assert!(!f.gueltig());
    }
}
