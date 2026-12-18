//! Eigenkalkulation in EUR netto. Keine Fließkommarechnung für Preise oder Zuschläge.
use crate::{
    fach::*,
    kalkulation::{geld, kennung, Tarif},
};
use eframe::egui::*;
use serde::{Deserialize, Serialize};

const QUELLE: &str = "Eigenkalkulation v1";
pub const REGEL:&str="Aufwand × Satz je Bezugslos. Minuten durch 60 teilen. Jede Zeile und jeden Zuschlag kaufmännisch auf Cent runden. Lossumme durch Losmenge teilen und auf Cent runden. Erst dann mit der aktuellen LV-Menge multiplizieren und auf Cent runden.";

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Art {
    Material,
    Personal,
    Gerät,
    Fremdleistung,
}
const ARTEN: [Art; 4] = [Art::Material, Art::Personal, Art::Gerät, Art::Fremdleistung];
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Aufwand {
    art: Art,
    name: String,
    menge: String,
    einheit: String,
    satz: String,
    beleg: String,
}
impl Aufwand {
    pub fn ist_neu() -> Self {
        Self::neu(Art::Personal)
    }
    pub fn ist_text(&self) -> String {
        format!(
            "{:?} · {} · {} {}{} × {} EUR/{} · {}",
            self.art,
            self.name,
            self.menge,
            self.einheit,
            if self.zeit() { " / 60" } else { "" },
            self.satz,
            self.bezug(),
            self.beleg
        )
    }
    pub fn ist_eingabe(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            for a in [Art::Material, Art::Personal, Art::Gerät] {
                ui.selectable_value(&mut self.art, a, format!("{a:?}"));
            }
        });
        ui.end_row();
        eingabe(ui, "Bezeichnung", &mut self.name);
        eingabe(ui, "Ist-Menge", &mut self.menge);
        eingabe(ui, "Einheit (Zeit h / min)", &mut self.einheit);
        eingabe(ui, &format!("EUR je {}", self.bezug()), &mut self.satz);
        eingabe(ui, "Herkunft", &mut self.beleg);
    }
    fn neu(art: Art) -> Self {
        Self {
            art,
            name: String::new(),
            menge: String::new(),
            einheit: if art == Art::Personal {
                "h".into()
            } else {
                String::new()
            },
            satz: String::new(),
            beleg: String::new(),
        }
    }
    fn zeit(&self) -> bool {
        matches!(self.art, Art::Personal | Art::Gerät) && self.einheit.trim() == "min"
    }
    fn bezug(&self) -> &str {
        if self.zeit() {
            "h"
        } else {
            self.einheit.trim()
        }
    }
    pub fn cent(&self) -> Ergebnis<i64> {
        if self.name.trim().is_empty() || self.beleg.trim().is_empty() {
            return Err("Bezeichnung und Herkunft des Satzes angeben.".into());
        }
        if self.bezug().is_empty()
            || self.bezug() == "%"
            || self.art == Art::Personal && self.bezug() != "h"
        {
            return Err("Aufwandseinheit prüfen. Personal in h oder min.".into());
        }
        let q = dezimal(&self.menge, 4)
            .filter(|x| *x > 0)
            .ok_or("Positiven Aufwand mit maximal vier Nachkommastellen angeben.")?;
        let r = dezimal(&self.satz, 4).ok_or(
            "Nettosatz mit maximal vier Nachkommastellen angeben. Null ausdrücklich eintragen.",
        )?;
        let c = runde(
            q as i128 * r as i128,
            if self.zeit() { 60_000_000 } else { 1_000_000 },
        )?;
        if c == 0 && r > 0 {
            return Err("Zeilenwert unter einem halben Cent. Größere Bezugsmenge und entsprechenden Aufwand wählen.".into());
        }
        Ok(c)
    }
}
fn runde(zaehler: i128, nenner: i128) -> Ergebnis<i64> {
    let n = (zaehler + nenner / 2) / nenner;
    if !(0..=1_000_000_000_000).contains(&n) {
        return Err("Betrag außerhalb des Rechenbereichs.".into());
    }
    Ok(n as i64)
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
enum Basis {
    Gruppe(Art),
    Direkt,
    Zwischensumme,
}
impl Basis {
    fn text(self) -> String {
        match self {
            Self::Gruppe(a) => format!("{a:?}"),
            Self::Direkt => "Alle Einzelkosten".into(),
            Self::Zwischensumme => "Zwischensumme inkl. bisheriger Zuschläge".into(),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Zuschlag {
    name: String,
    basis: Basis,
    prozent: String,
}
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
pub struct Variante {
    name: String,
    los: String,
    einheit: String,
    region: String,
    stand: String,
    bis: String,
    grund: String,
    aufwand: Vec<Aufwand>,
    zuschlaege: Vec<Zuschlag>,
    vorgaenger: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Version {
    blatt: Variante,
    tarif: Tarif,
}
#[derive(Serialize)]
pub struct Rechnung {
    zeilen_cent: Vec<i64>,
    gruppen_cent: [i64; 4],
    einzelkosten_cent: i64,
    zuschlaege_basis_und_cent: Vec<(i64, i64)>,
    lossumme_cent: i64,
    einheitspreis_cent: i64,
}
impl Variante {
    fn rechnen(&self) -> Ergebnis<Rechnung> {
        if self.aufwand.is_empty() {
            return Err("Mindestens einen Aufwand erfassen.".into());
        }
        let los = dezimal(&self.los, 3)
            .filter(|n| *n > 0)
            .ok_or("Bezugsmenge größer null mit höchstens drei Nachkommastellen angeben.")?;
        if self.einheit.trim().is_empty() || self.einheit.trim() == "%" {
            return Err("LV-Einheit fehlt oder ist ungeeignet.".into());
        }
        let mut zeilen_cent = vec![];
        let mut gruppen_cent = [0i64; 4];
        let mut sum = 0;
        for (i, a) in self.aufwand.iter().enumerate() {
            let n = a.cent().map_err(|e| format!("Zeile {} · {e}", i + 1))?;
            sum = runde(sum as i128 + n as i128, 1)?;
            zeilen_cent.push(n);
            gruppen_cent[a.art as usize] += n;
        }
        let einzelkosten_cent = sum;
        let mut zuschlaege_basis_und_cent = vec![];
        for (i, z) in self.zuschlaege.iter().enumerate() {
            if z.name.trim().is_empty() {
                return Err(format!("Zuschlag {} benennen.", i + 1));
            }
            let b = match z.basis {
                Basis::Direkt => einzelkosten_cent,
                Basis::Zwischensumme => sum,
                Basis::Gruppe(a) => {
                    if !self.aufwand.iter().any(|r| r.art == a) {
                        return Err(format!("{} · Basis {a:?} fehlt.", z.name));
                    }
                    gruppen_cent[a as usize]
                }
            };
            let p=dezimal(&z.prozent,2).filter(|v|*v<=1000000).ok_or_else(||format!("{} · Zuschlag von 0 bis 10.000 % mit höchstens zwei Nachkommastellen eintragen.",z.name))?;
            let n = runde(b as i128 * p as i128, 10000)?;
            sum = runde(sum as i128 + n as i128, 1)?;
            zuschlaege_basis_und_cent.push((b, n))
        }
        let ep = runde(sum as i128 * 1000, los as i128)?;
        if ep > 10_000_000_000 || ep == 0 && sum > 0 {
            return Err("Einheitspreis zu groß oder unterhalb der Cent-Auflösung.".into());
        }
        Ok(Rechnung {
            zeilen_cent,
            gruppen_cent,
            einzelkosten_cent,
            zuschlaege_basis_und_cent,
            lossumme_cent: sum,
            einheitspreis_cent: ep,
        })
    }
    fn tarif(&self, code: &str, gewerk: &str, name: &str) -> Ergebnis<Tarif> {
        if self.name.trim().is_empty() || self.grund.trim().is_empty() {
            return Err("Variantenname und Begründung angeben.".into());
        }
        let r = self.rechnen()?;
        let t = Tarif {
            code: code.into(),
            gewerk: gewerk.into(),
            name: name.into(),
            region: self.region.clone(),
            einheit: self.einheit.clone(),
            preis: geld(r.einheitspreis_cent),
            stand: self.stand.clone(),
            bis: self.bis.clone(),
            beleg: format!("{} · {}", QUELLE, self.name),
            herkunft: QUELLE.into(),
            rechnung: format!(
                "{} EUR / {} {} · {}",
                geld(r.lossumme_cent),
                self.los,
                self.einheit,
                kennung(self)
            ),
            vorgaenger: self.vorgaenger.clone(),
            ..Default::default()
        };
        t.pruefen()?;
        Ok(t)
    }
    fn details(&self) -> Vec<String> {
        let mut out = vec![format!(
            "{} · {} · {} bis {} · {}",
            self.name, self.region, self.stand, self.bis, self.grund
        )];
        let r = match self.rechnen() {
            Ok(r) => r,
            Err(e) => {
                out.push(e);
                return out;
            }
        };
        for (a, c) in self.aufwand.iter().zip(&r.zeilen_cent) {
            out.push(format!(
                "{:?} · {} · {} {}{} × {} EUR/{} = {} · {}",
                a.art,
                a.name,
                a.menge,
                a.einheit,
                if a.zeit() { " / 60" } else { "" },
                a.satz,
                a.bezug(),
                euro(Some(*c)),
                a.beleg
            ));
        }
        out.push(format!("Einzelkosten {}", euro(Some(r.einzelkosten_cent))));
        for (z, (b, c)) in self.zuschlaege.iter().zip(&r.zuschlaege_basis_und_cent) {
            out.push(format!(
                "{} · {} · {} % von {} = {}",
                z.name,
                z.basis.text(),
                z.prozent,
                euro(Some(*b)),
                euro(Some(*c))
            ));
        }
        out.push(format!(
            "{} / {} {} = {} je {}",
            euro(Some(r.lossumme_cent)),
            self.los,
            self.einheit,
            euro(Some(r.einheitspreis_cent)),
            self.einheit
        ));
        out
    }
}
impl Position {
    fn probe(&self, v: &Variante, region: &str, tag: &str) -> Ergebnis<Self> {
        let t = v.tarif(&self.code, &self.gewerk, &self.name)?;
        if !v.vorgaenger.is_empty()
            && !self
                .preisstaende
                .iter()
                .any(|a| a.tarif.id() == v.vorgaenger && a.tarif.stand <= v.stand)
        {
            return Err("Vorgänger fehlt oder Preisstand liegt vor dem Vorgänger.".into());
        }
        let mut neu = self.clone();
        neu.tarif(&t, region, tag)?;
        if !neu.preisstaende.iter().any(|s| s.tarif == t) {
            neu.preisstaende.push(Version {
                blatt: v.clone(),
                tarif: t,
            })
        }
        Ok(neu)
    }
    pub fn pruefe_preisstaende(&self) -> Ergebnis<()> {
        let mut ids = std::collections::BTreeSet::new();
        for s in &self.preisstaende {
            let t = &s.tarif;
            if t.code != self.code
                || s.blatt.tarif(&t.code, &t.gewerk, &t.name)? != *t
                || !ids.insert(t.id())
                || !t.vorgaenger.is_empty() && !ids.contains(&t.vorgaenger)
            {
                return Err(format!(
                    "{} · Preisstand oder Vorgänger stimmt nicht mit der Kalkulation überein.",
                    self.code
                ));
            }
        }
        if self
            .c
            .quelle
            .iter()
            .chain(self.b.quelle.iter())
            .any(|t| t.herkunft == QUELLE && !self.preisstaende.iter().any(|s| s.tarif == *t))
        {
            return Err("Die verknüpfte Eigenkalkulation fehlt.".into());
        }
        Ok(())
    }
    pub fn preisgrund(&self) -> String {
        self.preisstaende
            .iter()
            .find(|s| Some(&s.tarif) == self.c.quelle.as_ref())
            .map(|s| s.blatt.grund.clone())
            .unwrap_or_default()
    }
    pub fn eigenpreis_fremd(&self) -> bool {
        self.c.quelle.as_ref().is_some_and(|t| {
            t.herkunft == QUELLE
                && (t.name != self.name || t.gewerk != self.gewerk || t.code != self.code)
        })
    }
    pub fn kostenvergleich(&self, tag: &str, region: &str) -> String {
        let w = self.projektwerte(tag, region);
        let b = self.bindung().ok().filter(|_| !self.nach_stichtag(tag));
        let ist = b.as_ref().map(|b| b.ist);
        format!("Soll B {} · Kalkulation {} · Ist {} · Restkosten {} (davon gebunden {}) · C {} · C zu B {}",euro(w.b),euro(w.kalkuliert),euro(ist),euro(w.c.zip(ist).map(|(c,i)|c-i)),euro(b.map(|b|b.rest)),euro(w.c),euro(w.c.zip(w.b).map(|(c,s)|c-s)))
    }
    pub fn preisbericht(&self) -> Vec<String> {
        let mut text = vec![];
        if !self.preisstaende.is_empty() || !self.varianten.is_empty() {
            text.push(REGEL.into())
        }
        for (j, s) in self.preisstaende.iter().enumerate() {
            text.push(format!(
                "Preisstand {} · {} · {} · Vorgänger {}",
                j + 1,
                if self.c.quelle.as_ref() == Some(&s.tarif) {
                    "in C"
                } else {
                    "historisch"
                },
                s.tarif.id(),
                if s.tarif.vorgaenger.is_empty() {
                    "ohne"
                } else {
                    &s.tarif.vorgaenger
                }
            ));
            text.extend(s.blatt.details());
        }
        for v in &self.varianten {
            text.push("Arbeitsvariante · nicht verbindlich".into());
            text.extend(v.details())
        }
        for b in &self.posten {
            if let Some(x) = &b.aufwand {
                text.push(format!(
                    "Eigenkosten {} · {} = {} EUR",
                    b.nummer,
                    x.ist_text(),
                    b.betrag
                ))
            }
        }
        if !self.restgrund.is_empty() {
            text.push(format!("Restkosten · {}", self.restgrund))
        }
        text
    }
    pub fn kalkulationsdaten(&self) -> serde_json::Value {
        let berechnung = |v: &Variante| match v.rechnen() {
            Ok(r) => serde_json::json!(r),
            Err(e) => serde_json::json!({"offen":e}),
        };
        serde_json::json!({"regel":REGEL,"gruppen":["Material","Personal","Gerät","Fremdleistung"],"staende":self.preisstaende.iter().map(|s|serde_json::json!({"referenz":s.tarif.id(),"rechnung":berechnung(&s.blatt)})).collect::<Vec<_>>(),"varianten":self.varianten.iter().map(berechnung).collect::<Vec<_>>()})
    }
}

fn eingabe(ui: &mut Ui, label: &str, s: &mut String) {
    ui.label(label);
    ui.add(TextEdit::singleline(s).desired_width(200.).char_limit(320));
    ui.end_row();
}
fn bearbeiten(ui: &mut Ui, v: &mut Variante) {
    Grid::new("kopfdaten").show(ui, |ui| {
        eingabe(ui, "Variante", &mut v.name);
        eingabe(ui, "Begründung", &mut v.grund);
        eingabe(ui, "Bezugsmenge", &mut v.los);
        eingabe(ui, "LV-Einheit", &mut v.einheit);
        eingabe(ui, "Region", &mut v.region);
        eingabe(ui, "Preisstand", &mut v.stand);
        eingabe(ui, "Gültig bis", &mut v.bis);
    });
    ui.label("Alle Aufwände für die gesamte Bezugsmenge eintragen. Zeit in h oder min wird mit dem Stundensatz berechnet.");
    ui.horizontal_wrapped(|ui| {
        for a in ARTEN {
            if ui.button(format!("+ {a:?}")).clicked() {
                v.aufwand.push(Aufwand::neu(a))
            }
        }
    });
    let mut entfernen = None;
    for (j, x) in v.aufwand.iter_mut().enumerate() {
        ui.push_id(("aufwand", j), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!("{} · {}", j + 1, euro(x.cent().ok())));
                ComboBox::from_id_salt("art")
                    .selected_text(format!("{:?}", x.art))
                    .show_ui(ui, |ui| {
                        for a in ARTEN {
                            ui.selectable_value(&mut x.art, a, format!("{a:?}"));
                        }
                    });
                if ui.small_button("Zeile entfernen").clicked() {
                    entfernen = Some(j)
                }
            });
            Grid::new("ansatz").show(ui, |ui| {
                eingabe(ui, "Leistung", &mut x.name);
                eingabe(ui, "Aufwand", &mut x.menge);
                eingabe(ui, "Einheit", &mut x.einheit);
                let label = format!("EUR netto je {}", x.bezug());
                eingabe(ui, &label, &mut x.satz);
                eingabe(ui, "Beleg / Quelle", &mut x.beleg);
            });
            ui.separator();
        });
    }
    if let Some(j) = entfernen {
        v.aufwand.remove(j);
    }
    if ui.button("+ Zuschlag").clicked() {
        v.zuschlaege.push(Zuschlag {
            name: String::new(),
            basis: Basis::Direkt,
            prozent: String::new(),
        })
    }
    let mut aktion = None;
    for (j, x) in v.zuschlaege.iter_mut().enumerate() {
        ui.push_id(("zuschlag", j), |ui| {
            Grid::new("zuschlagdaten").show(ui, |ui| {
                eingabe(ui, "Zuschlag", &mut x.name);
                eingabe(ui, "Prozent", &mut x.prozent);
            });
            ui.horizontal_wrapped(|ui| {
                ComboBox::from_id_salt("basis")
                    .selected_text(x.basis.text())
                    .show_ui(ui, |ui| {
                        for b in ARTEN
                            .map(Basis::Gruppe)
                            .into_iter()
                            .chain([Basis::Direkt, Basis::Zwischensumme])
                        {
                            ui.selectable_value(&mut x.basis, b, b.text());
                        }
                    });
                if j > 0 && ui.small_button("Nach oben").clicked() {
                    aktion = Some((j, true))
                }
                if ui.small_button("Zuschlag entfernen").clicked() {
                    aktion = Some((j, false))
                }
            });
        });
    }
    if let Some((j, hoch)) = aktion {
        if hoch {
            v.zuschlaege.swap(j, j - 1)
        } else {
            v.zuschlaege.remove(j);
        }
    }
}
pub fn zeigen(ui: &mut Ui, f: &mut Fach, i: usize) {
    let fix = f.buch.fixiert();
    let z = &mut f.positionen[i];
    let tag = &f.stichtag;
    let region = &f.region;
    let mut log = None;
    CollapsingHeader::new(format!(
        "Eigene Einheitspreise · {} Varianten · {} Preisstände",
        z.varianten.len(),
        z.preisstaende.len()
    ))
    .id_salt(("eigenpreis", &z.code))
    .show(ui, |ui| {
        ui.label(REGEL);
        ui.label(format!(
            "{} · {} {} · {}",
            z.code,
            z.c.menge,
            z.einheit,
            z.quelle()
        ));
        ui.label(z.kostenvergleich(tag, region));
        if !fix
            && !z.preisgrund().is_empty()
            && !z.eigenpreis_fremd()
            && z.c
                .quelle
                .as_ref()
                .is_some_and(|t| t.passt(z, region, tag).is_ok())
            && z.c.quelle != z.b.quelle
            && ui
                .button("Eigenpreis auch für B einsetzen · Menge B behalten")
                .clicked()
        {
            z.b = Ansatz {
                menge: z.b.menge.clone(),
                ..z.c.clone()
            };
            log = Some(format!(
                "{} · Eigenpreis {} EUR für B · {}",
                z.code,
                z.b.preis,
                z.preisgrund()
            ));
        }
        if ui.button("Neue Kalkulation").clicked() {
            z.varianten.push(Variante {
                einheit: z.einheit.clone(),
                region: region.clone(),
                ..Default::default()
            });
        }
        let mut kopie = None;
        let mut weg = None;
        let mut nutzen = None;
        for (j, s) in z.preisstaende.iter().enumerate().rev() {
            let aktiv = z.c.quelle.as_ref() == Some(&s.tarif);
            CollapsingHeader::new(format!(
                "Stand {} · {} · {} EUR/{} · {} {}",
                j + 1,
                s.blatt.name,
                s.tarif.preis,
                s.tarif.einheit,
                s.tarif.stand,
                if aktiv { "in C" } else { "" }
            ))
            .id_salt(("epstand", i, j))
            .show(ui, |ui| {
                for t in s.blatt.details() {
                    ui.label(t);
                }
                if ui.button("Als neue Variante fortschreiben").clicked() {
                    let mut v = s.blatt.clone();
                    v.vorgaenger = s.tarif.id();
                    v.grund.clear();
                    v.stand.clear();
                    v.bis.clear();
                    kopie = Some(v)
                }
                if !aktiv && ui.button("Übernahme erneut prüfen").clicked() {
                    kopie = Some(s.blatt.clone())
                }
            });
        }
        for j in 0..z.varianten.len() {
            let v = &z.varianten[j];
            CollapsingHeader::new(format!(
                "Variante {} · {} · {} je {}",
                j + 1,
                v.name,
                euro(v.rechnen().ok().map(|r| r.einheitspreis_cent)),
                v.einheit
            ))
            .id_salt(("epvariante", i, j))
            .default_open(true)
            .show(ui, |ui| {
                ui.push_id(("preisblatt", i, j), |ui| {
                    bearbeiten(ui, &mut z.varianten[j]);
                    let v = &z.varianten[j];
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Variante kopieren").clicked() {
                            kopie = Some(v.clone())
                        }
                        if ui.button("Arbeitsvariante entfernen").clicked() {
                            weg = Some(j)
                        }
                    });
                    if let Ok(r) = v.rechnen() {
                        for (a, n) in ARTEN.iter().zip(r.gruppen_cent) {
                            if v.aufwand.iter().any(|x| x.art == *a) {
                                ui.label(format!("{a:?} · {}", euro(Some(n))));
                            }
                        }
                        for t in v.details().into_iter().skip(1 + v.aufwand.len()) {
                            ui.label(t);
                        }
                    }
                    match z.probe(v, region, tag) {
                        Err(e) => {
                            ui.colored_label(crate::design::WARNUNG, e);
                        }
                        Ok(neu) => {
                            ui.label(neu.kostenvergleich(tag, region));
                            let w = neu.projektwerte(tag, region);
                            let alt = z.projektwerte(tag, region);
                            ui.label(format!(
                                "Änderung zu bisherigem C · {}",
                                euro(w.c.zip(alt.c).map(|(a, b)| a - b))
                            ));
                            for e in w.offen {
                                ui.colored_label(crate::design::WARNUNG, e);
                            }
                            if ui
                                .add_enabled(
                                    neu.c != z.c,
                                    Button::new("Preisstand sichern und in C einsetzen"),
                                )
                                .clicked()
                            {
                                log = Some(format!(
                                    "{} · {} → {} EUR/{} · {} · {}",
                                    z.code, z.c.preis, neu.c.preis, z.einheit, v.name, v.grund
                                ));
                                nutzen = Some((j, neu))
                            }
                        }
                    }
                });
            });
        }
        if let Some((j, neu)) = nutzen {
            *z = neu;
            z.varianten.remove(j);
        } else if let Some(j) = weg {
            z.varianten.remove(j);
        }
        if let Some(v) = kopie {
            z.varianten.push(v)
        }
    });
    if let Some(e) = log {
        f.buch.protokoll.push(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        entwurf,
        plan::Plan,
        projekt::{Art as Beleg, Posten},
    };
    fn muster() -> Variante {
        let mut v = Variante {
            name: "Prüfvariante".into(),
            los: "10".into(),
            einheit: "m²".into(),
            region: "Test".into(),
            stand: "2026-01-01".into(),
            bis: "2026-12-31".into(),
            grund: "Test <Los>".into(),
            ..Default::default()
        };
        for (art, q, u, p) in [
            (Art::Material, "2,5", "kg", "4.002"),
            (Art::Personal, "30", "min", "50"),
            (Art::Gerät, "15", "min", "60"),
            (Art::Fremdleistung, "1", "St", "9.99"),
        ] {
            v.aufwand.push(Aufwand {
                art,
                name: format!("{art:?}"),
                menge: q.into(),
                einheit: u.into(),
                satz: p.into(),
                beleg: "Testbeleg".into(),
            })
        }
        v.zuschlaege.push(Zuschlag {
            name: "Verschnitt".into(),
            basis: Basis::Gruppe(Art::Material),
            prozent: "10".into(),
        });
        v.zuschlaege.push(Zuschlag {
            name: "Gemeinkosten".into(),
            basis: Basis::Zwischensumme,
            prozent: "5".into(),
        });
        v
    }
    #[test]
    fn los_und_rundung() {
        let mut v = muster();
        let r = v.rechnen().unwrap();
        assert_eq!(r.gruppen_cent, [1001, 2500, 1500, 999]);
        assert_eq!(r.lossumme_cent, 6405);
        assert_eq!(r.einheitspreis_cent, 641);
        v.aufwand[0].satz.clear();
        assert!(v.rechnen().is_err());
        v.aufwand[0].satz = "0".into();
        assert_eq!(v.rechnen().unwrap().gruppen_cent[0], 0);
        v.aufwand[1].einheit = "kg".into();
        assert!(v.rechnen().is_err());
    }
    #[test]
    fn plan_variante_fortschreibung_ist_und_export() {
        let mut p = Plan::beispiel();
        let mut f = Fach::neu(&p);
        f.region = "Test".into();
        let v = muster();
        let mut z = f.positionen[2].probe(&v, &f.region, &f.stichtag).unwrap();
        assert_eq!(z.c.menge, "440");
        assert_eq!(z.projektwerte(&f.stichtag, &f.region).c, Some(282040));
        assert_eq!(z.b.preis, "180");
        let mut neu = v.clone();
        neu.grund = "Neuer Lohn".into();
        neu.stand = "2026-06-01".into();
        neu.aufwand[1].satz = "54".into();
        neu.vorgaenger = z.preisstaende[0].tarif.id();
        z.preisfix = true;
        assert!(z.probe(&neu, &f.region, &f.stichtag).is_err());
        z.preisfix = false;
        z = z.probe(&neu, &f.region, &f.stichtag).unwrap();
        assert_eq!(z.c.preis, "6.62");
        assert_eq!(z.preisstaende.len(), 2);
        z.varianten.push(Variante::default());
        z.posten.push(Posten {
            art: Beleg::Eigenkosten,
            nummer: "E1".into(),
            firma: "Montage".into(),
            datum: "2026-05-01".into(),
            aufwand: Some(v.aufwand[1].clone()),
            betrag: "25".into(),
            ..Default::default()
        });
        z.restkosten = "120".into();
        z.restgrund = "Noch ausstehende Montage".into();
        assert_eq!(z.bindung().unwrap().ist, 2500);
        assert_eq!(z.projektwerte(&f.stichtag, &f.region).c, Some(14500));
        f.positionen[2] = z;
        let s = entwurf::Stand {
            fach: f,
            ..Default::default()
        };
        let path = std::env::temp_dir().join(format!("cost-ep-{}.json", std::process::id()));
        entwurf::speichern(&path, &p, &s).unwrap();
        let mut loaded = entwurf::lesen(&path, &p).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(loaded, s);
        assert_eq!(loaded.fach.kontrolle().ist_cent, Some(2500));
        let j = loaded.fach.export(&p, false).unwrap();
        assert_eq!(
            j["positionen"][2]["eigenkalkulation"]["staende"][1]["rechnung"]["einheitspreis_cent"],
            662
        );
        assert!(crate::austausch::bericht(&p, &loaded.fach)
            .unwrap()
            .contains("&lt;Los&gt;"));
        loaded.fach.positionen[2].preisstaende[0].blatt.los = "20".into();
        assert!(loaded.fach.validieren(&p).is_err());
        p.platten = crate::platten::tests::daten(&crate::platten::tests::kopf()).unwrap();
        let mut f = s.fach;
        let z = &mut f.positionen[2];
        z.restkosten.clear();
        z.objektmenge(&p, "slab/0", true);
        assert_eq!(z.projektwerte(&f.stichtag, &f.region).c, Some(37535));
        let mut k = crate::platten::tests::kopf();
        k["book"]["house"]["stairs"] = serde_json::json!([]);
        p.platten = crate::platten::tests::daten(&k).unwrap();
        assert_eq!(f.revision(&p), 1);
        assert_eq!(
            f.positionen[2].projektwerte(&f.stichtag, &f.region).c,
            Some(39720)
        );
    }
}

#[derive(Default, Serialize)]
pub struct Kontrolle {
    pub soll_cent: Option<i64>,
    pub ist_cent: Option<i64>,
    pub restbindung_cent: Option<i64>,
    pub restkosten_cent: Option<i64>,
    pub prognose_cent: Option<i64>,
    pub differenz_cent: Option<i64>,
}
impl Fach {
    pub fn kontrolle(&self) -> Kontrolle {
        let mut k = Kontrolle::default();
        if self.positionen.is_empty() {
            return k;
        }
        let mut b = Some(0);
        let mut c = Some(0);
        let mut ist = Some(0);
        let mut rest = Some(0);
        for z in &self.positionen {
            let w = z.projektwerte(&self.stichtag, &self.region);
            b = b.zip(w.b).map(|(x, y)| x + y);
            c = c.zip(w.c).map(|(x, y)| x + y);
            let s = z
                .bindung()
                .ok()
                .filter(|_| !z.nach_stichtag(&self.stichtag) && z.waehrung == "EUR");
            ist = ist.zip(s.as_ref()).map(|(x, y)| x + y.ist);
            rest = rest.zip(s).map(|(x, y)| x + y.rest);
        }
        if !self.deckenkonflikte().is_empty() {
            c = None
        }
        k.soll_cent = b;
        k.prognose_cent = c;
        k.ist_cent = ist;
        k.restbindung_cent = rest;
        k.restkosten_cent = c.zip(ist).map(|(x, y)| x - y);
        k.differenz_cent = c.zip(b).map(|(x, y)| x - y);
        k
    }
}
impl Kontrolle {
    pub fn text(&self) -> String {
        format!(
            "Gesamt · Soll B {} · Ist {} · Restkosten {} (davon gebunden {}) · C {} · C zu B {}",
            euro(self.soll_cent),
            euro(self.ist_cent),
            euro(self.restkosten_cent),
            euro(self.restbindung_cent),
            euro(self.prognose_cent),
            euro(self.differenz_cent)
        )
    }
}
