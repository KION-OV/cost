use crate::{
    design::WARNUNG,
    fach::*,
    plan::{Bezug, Plan},
};
use eframe::egui::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Angebot {
    pub hash: String,
    pub quelle: String,
    pub ansatz: Ansatz,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Default)]
pub enum Art {
    #[default]
    Auftrag,
    Nachtrag,
    Minderung,
    Rechnung,
    Gutschrift,
    Eigenkosten,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Posten {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aufwand: Option<crate::einheitspreis::Aufwand>,
    #[serde(default)]
    pub angebot: Option<crate::kalkulation::Tarif>,
    #[serde(default)]
    pub menge: String,
    pub art: Art,
    pub nummer: String,
    pub auftrag: String,
    pub datum: String,
    pub firma: String,
    pub betrag: String,
}
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Bindung {
    #[serde(skip)]
    pub abgeschlossen: bool,
    pub vergeben: i64,
    pub ist: i64,
    pub rest: i64,
    pub ueberhang: i64,
}
impl Position {
    pub fn bindung(&self) -> Ergebnis<Bindung> {
        let mut eigen = 0;
        let mut ids = std::collections::BTreeSet::new();
        let mut orders = std::collections::BTreeMap::new();
        let mut auftragstage = std::collections::BTreeMap::new();
        for x in &self.posten {
            let n = dezimal(&x.betrag, 2).ok_or("Nettobetrag prüfen.")?;
            if !datum(&x.datum)
                || x.nummer.trim().is_empty()
                || !ids.insert((x.art as u8, x.nummer.trim()))
            {
                return Err("Datum oder eindeutige Belegnummer prüfen.".into());
            }
            if let Some(a) = &x.aufwand {
                if x.art != Art::Eigenkosten || a.cent()? != n {
                    return Err("Eigenkostensatz und Belegbetrag stimmen nicht überein.".into());
                }
            }
            if let Some(t) = &x.angebot {
                if !self.offerten.contains(t)
                    || x.art != Art::Auftrag
                    || x.firma != t.firma
                    || x.datum < t.stand
                    || x.datum > t.bis
                    || crate::kalkulation::einheit(&self.einheit)
                        != crate::kalkulation::einheit(&t.einheit)
                    || dezimal(&x.menge, 3)
                        .zip(dezimal(&t.preis, 2))
                        .and_then(|(q, r)| betrag(q, r))
                        != Some(n)
                {
                    return Err("Auftrag und Angebotsbeleg stimmen nicht überein.".into());
                }
            }
            if x.art == Art::Eigenkosten {
                if x.firma.trim().is_empty() || !x.auftrag.is_empty() {
                    return Err("Eigenkosten mit Leistung und ohne Auftragsnummer erfassen.".into());
                }
                eigen += n;
            } else if x.art == Art::Auftrag {
                if x.firma.trim().is_empty() {
                    return Err("Auftragnehmer fehlt.".into());
                }
                orders.insert(x.nummer.trim(), (n, 0i64));
                auftragstage.insert(x.nummer.trim(), x.datum.as_str());
            } else {
                let (s, i) = orders
                    .get_mut(x.auftrag.trim())
                    .ok_or("Zuerst den zugehörigen Auftrag erfassen.")?;
                if auftragstage[x.auftrag.trim()] > x.datum.as_str() {
                    return Err("Beleg liegt vor dem Auftrag.".into());
                }
                match x.art {
                    Art::Nachtrag => *s += n,
                    Art::Minderung => *s -= n,
                    Art::Rechnung => *i += n,
                    Art::Gutschrift => *i -= n,
                    _ => {}
                }
                if *s < 0 || *i < 0 {
                    return Err("Minderung oder Gutschrift übersteigt den Betrag.".into());
                }
            }
        }
        let mut b = Bindung {
            ist: eigen,
            ..Default::default()
        };
        let journal = self.abrechnungen()?;
        b.abgeschlossen = !orders.is_empty()
            && orders
                .keys()
                .all(|nr| journal.get(*nr).is_some_and(|s| s.schluss));
        for (nr, (s, i)) in &orders {
            let stand = journal.get(*nr);
            let s = stand.map_or(*s, |v| v.soll);
            let i = stand.map_or(*i, |v| v.ist);
            b.vergeben += s;
            b.ist += i;
            if !stand.is_some_and(|v| v.schluss) {
                b.rest += (s - i).max(0);
            }
            b.ueberhang += (i - s).max(0)
        }
        Ok(b)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Stand {
    pub name: String,
    pub datum: String,
    pub person: String,
    pub quelle: Bezug,
    pub tag: String,
    #[serde(default)]
    pub region: String,
    pub zeilen: Vec<Position>,
    pub beschluss: bool,
    pub basis: Option<String>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Buch {
    pub staende: Vec<Stand>,
    pub fix: Option<String>,
    pub geprueft: Option<String>,
    pub protokoll: Vec<String>,
}
impl Buch {
    pub fn fixiert(&self) -> bool {
        self.fix.is_some()
    }
}
#[derive(Default)]
pub struct Editor {
    pub code: String,
    pub nummer: String,
    pub person: String,
    pub datum: String,
    pub beleg: Posten,
    pub meldung: String,
    pub loeschen: bool,
    pub edit: Option<usize>,
    pub bezug: String,
}
impl Fach {
    pub fn festhalten(&mut self, p: &Plan, e: &Editor, beschluss: bool) -> Ergebnis<()> {
        if e.nummer.trim().is_empty()
            || e.person.trim().is_empty()
            || !datum(&e.datum)
            || self.buch.staende.iter().any(|s| s.name == e.nummer)
        {
            return Err("Eindeutigen Namen, Datum und verantwortliche Person angeben.".into());
        }
        if self.positionen.is_empty() {
            return Err("Das LV ist leer.".into());
        }
        if beschluss {
            if self.buch.fixiert() {
                return Err("Das Budget ist bereits fixiert.".into());
            }
            if self.positionen.iter().any(|z| {
                let w = z.projektwerte(&self.stichtag, &self.region);
                w.budget.is_none()
                    || w.b.is_none()
                    || z.name.trim().is_empty()
                    || z.gewerk.trim().is_empty()
            }) {
                return Err("LV, Budget und B vor dem Fixieren vervollständigen.".into());
            }
        } else if !self.summe().offen.is_empty() {
            return Err("Offene Angaben vor dem Festhalten klären.".into());
        }
        p.aktuell()?;
        self.validieren(p)?;
        self.buch.staende.push(Stand {
            name: e.nummer.clone(),
            person: e.person.clone(),
            datum: e.datum.clone(),
            quelle: p.bezug.clone(),
            tag: self.stichtag.clone(),
            region: self.region.clone(),
            zeilen: self.positionen.clone(),
            beschluss,
            basis: self.buch.fix.clone(),
        });
        if beschluss {
            self.buch.fix = Some(e.nummer.clone())
        }
        Ok(())
    }
    pub fn pruefe_buch(&self) -> Ergebnis<()> {
        if let Some(id) = &self.buch.fix {
            let s = self
                .buch
                .staende
                .iter()
                .find(|s| s.name == *id && s.beschluss)
                .ok_or("Budgetbeschluss fehlt.")?;
            if s.zeilen.len() != self.positionen.len()
                || s.zeilen.iter().zip(&self.positionen).any(|(a, b)| {
                    a.code != b.code
                        || a.budget != b.budget
                        || a.b != b.b
                        || a.einheit != b.einheit
                        || a.preiseinheit != b.preiseinheit
                        || a.waehrung != b.waehrung
                        || a.gewerk != b.gewerk
                        || a.name != b.name
                })
            {
                return Err("Budget oder B weichen vom Beschluss ab.".into());
            }
        }
        Ok(())
    }
}
fn field(ui: &mut Ui, name: &str, s: &mut String) -> bool {
    ui.label(name);
    let r = ui.add(TextEdit::singleline(s).desired_width(185.).char_limit(180));
    ui.end_row();
    r.changed()
}
impl Editor {
    pub fn kopf(&mut self, ui: &mut Ui, f: &mut Fach, p: &Plan, i: &mut usize) {
        if !f.buch.fixiert() {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    TextEdit::singleline(&mut self.code)
                        .desired_width(132.)
                        .hint_text("Neuer Code"),
                );
                if ui.button("+ Position").clicked() {
                    let code = self.code.trim().to_owned();
                    if code.is_empty()
                        || f.positionen.iter().any(|z| z.code == code)
                        || f.positionen.len() >= 1000
                    {
                        self.meldung =
                            "Eindeutigen Code eingeben. Bis zu 1.000 Zeilen sind möglich.".into()
                    } else {
                        f.basis.get_or_insert_with(|| p.bezug.clone());
                        *i = f.positionen.len();
                        f.positionen.push(Position {
                            code,
                            datei: "Eigene Eingabe".into(),
                            zeile: *i + 1,
                            waehrung: "EUR".into(),
                            ..Default::default()
                        });
                        self.code.clear();
                        self.meldung.clear();
                    }
                }
            });
        }
        if !self.meldung.is_empty() {
            ui.colored_label(WARNUNG, &self.meldung);
        }
        if f.positionen.is_empty() {
            return;
        }
        ui.collapsing(format!("Budget und Prognosen · {} · {} Stände",f.buch.fix.as_deref().unwrap_or("Basis in Bearbeitung"),f.buch.staende.len()),|ui|{
 ui.label("Ein Beschluss dokumentiert eine bereits vorliegende Entscheidung der Projektleitung. Eine Prognose speichert den aktuellen Vergleich.");
 Grid::new("freigabe").show(ui,|ui|{
 field(ui,"Beschluss / Variante",&mut self.nummer);field(ui,"Datum (JJJJ-MM-TT)",&mut self.datum);field(ui,"Person und Rolle",&mut self.person);
 });
 if f.buch.fixiert(){
 if ui.button("Neuen Budgetentwurf beginnen").clicked(){f.buch.fix=None;self.meldung.clear()}
 }else if ui.button("Beschluss erfassen und Basis sperren").clicked(){self.meldung=f.festhalten(p,self,true).err().unwrap_or_default()}
 if ui.button("Prognose festhalten").clicked(){self.meldung=f.festhalten(p,self,false).err().unwrap_or_default()}
 if let Some(status)=&f.buch.geprueft{ui.label(format!("Fachlich geprüft · {status}"));}
 let mut laden=None;
 for (j,s) in f.buch.staende.iter().enumerate(){
 let alt=Fach{positionen:s.zeilen.clone(),stichtag:s.tag.clone(),region:s.region.clone(),..Default::default()}.summe();
 ui.collapsing(format!("{} · {} · {}",s.name,s.datum,s.person),|ui|{
 ui.label(format!("{} · Budget {} · B {} · C {}",s.quelle.revision,euro(alt.budget),euro(alt.b),euro(alt.c)));
 for z in &s.zeilen{
 let w=z.projektwerte(&s.tag,&s.region);let diff=f.positionen.iter().find(|r|r.code==z.code).and_then(|r|r.projektwerte(&f.stichtag,&f.region).c).zip(w.c).map(|(x,y)|x-y);
 ui.label(format!("{} · {} · C {} · Änderung {}",z.code,z.name,euro(w.c),euro(diff)));
 }
 if s.region==f.region&&s.quelle==p.bezug&&s.zeilen.len()==f.positionen.len()&&s.zeilen.iter().zip(&f.positionen).all(|(a,b)|a.code==b.code&&a.einheit==b.einheit&&a.waehrung==b.waehrung&&(!b.preisfix||a.c.preis==b.c.preis))&&ui.button("Als neue Vorschau verwenden").clicked(){laden=Some(j)}
 });
 }
 if let Some(j)=laden{let s=&f.buch.staende[j];f.stichtag=s.tag.clone();for (z,a) in f.positionen.iter_mut().zip(&s.zeilen){
 z.restgrund=a.restgrund.clone();z.restkosten=a.restkosten.clone();for v in &a.preisstaende{if !z.preisstaende.contains(v){z.preisstaende.push(v.clone())}}z.c=a.c.clone();z.waende=a.waende.clone();z.regel=a.regel.clone();z.brutto=a.brutto;z.objekt=a.objekt.clone();z.messung=a.messung.clone();z.manuell=a.manuell;z.mengenbeleg=a.mengenbeleg.clone();z.konflikt=a.konflikt;z.preisfix|=a.preisfix;
 }}
 });
        ui.collapsing("Vergabe und Ist-Kosten · EUR netto", |ui| {
            match f.rechnungssummen() {
                Ok(rows) => {
                    for r in rows {
                        ui.label(r.text());
                    }
                }
                Err(e) => {
                    ui.colored_label(WARNUNG, e);
                }
            }
            let mut total = Bindung::default();
            for z in &f.positionen {
                if let Ok(b) = z.bindung() {
                    total.vergeben += b.vergeben;
                    total.ist += b.ist;
                    total.rest += b.rest;
                    total.ueberhang += b.ueberhang;
                    if !z.posten.is_empty() {
                        ui.label(format!(
                            "{} · {} vergeben · {} Ist · {} Restbindung",
                            z.code,
                            euro(Some(b.vergeben)),
                            euro(Some(b.ist)),
                            euro(Some(b.rest))
                        ));
                    }
                }
            }
            ui.strong(format!(
                "Ist {} + Restbindung {} = {}",
                euro(Some(total.ist)),
                euro(Some(total.rest)),
                euro(Some(total.ist + total.rest))
            ));
            if total.ueberhang > 0 {
                ui.colored_label(
                    WARNUNG,
                    format!("Über Auftragssumme · {}", euro(Some(total.ueberhang))),
                );
            }
        });
    }
    pub fn position(&mut self, ui: &mut Ui, f: &mut Fach, i: usize) -> bool {
        let fix = f.buch.fixiert();
        let z = &mut f.positionen[i];
        if self.bezug != z.code {
            self.bezug = z.code.clone();
            self.beleg = Posten::default();
            self.edit = None;
            self.loeschen = false
        }
        let mut entfernen = false;
        CollapsingHeader::new(if fix {
            "LV und gesperrte Basis"
        } else {
            "LV, Budget und Prognose B"
        })
        .id_salt(("lv", &z.code))
        .default_open(z.name.is_empty())
        .show(ui, |ui| {
            Grid::new(("stamm", i)).show(ui, |ui| {
                field(ui, "Bauphase", &mut z.phase);
                if !fix {
                    field(ui, "Gewerk", &mut z.gewerk);
                    field(ui, "Bezeichnung", &mut z.name);
                    if !z.journal_vorhanden() {
                        field(ui, "Währung", &mut z.waehrung);
                    }
                    if !z.journal_vorhanden() {
                        if field(ui, "Mengeneinheit", &mut z.einheit)
                            && (z.objekt.is_some() || !z.waende.is_empty())
                        {
                            z.loesen();
                        }
                        field(ui, "Preiseinheit", &mut z.preiseinheit);
                    } else {
                        ui.label("Abrechnungseinheit");
                        ui.label(&z.einheit);
                        ui.end_row();
                    }
                    field(ui, "Budget netto", &mut z.budget);
                    let vorher = z.b.clone();
                    field(ui, "Menge B", &mut z.b.menge);
                    field(ui, "Preis B", &mut z.b.preis);
                    field(ui, "Beleg B", &mut z.b.beleg);
                    field(ui, "Preisstand B", &mut z.b.stand);
                    field(ui, "Gültig bis B", &mut z.b.bis);
                    if !z.manuell
                        && z.objekt.is_none()
                        && z.waende.is_empty()
                        && z.c.menge == vorher.menge
                    {
                        z.c.menge = z.b.menge.clone()
                    }
                    if !z.preisfix
                        && z.c.preis == vorher.preis
                        && z.c.stand == vorher.stand
                        && z.c.bis == vorher.bis
                        && z.c.beleg == vorher.beleg
                    {
                        z.c = Ansatz {
                            menge: z.c.menge.clone(),
                            ..z.b.clone()
                        }
                    }
                }
            });
            if !fix && z.posten.is_empty() && z.abrechnung.leer() {
                ui.checkbox(&mut self.loeschen, "Position entfernen");
                entfernen = self.loeschen && ui.button("Entfernen bestätigen").clicked();
            }
        });
        if entfernen {
            f.positionen.remove(i);
            if f.positionen.is_empty() {
                f.basis = None
            }
            return true;
        }
        let z = &mut f.positionen[i];
        if let Some(a) = z.angebot.clone() {
            ui.group(|ui| {
                ui.strong("Neue Quelle prüfen");
                ui.label(&a.quelle);
                ui.label(format!(
                    "Menge {} → {} {} · Preis {} → {} · {} bis {} · {}",
                    z.c.menge,
                    a.ansatz.menge,
                    z.einheit,
                    z.c.preis,
                    a.ansatz.preis,
                    a.ansatz.stand,
                    a.ansatz.bis,
                    a.ansatz.beleg
                ));
                if !a.ansatz.menge.is_empty()
                    && ui.button("Blattmenge statt bisheriger Quelle").clicked()
                {
                    z.waende.clear();
                    z.regel = None;
                    z.objekt = None;
                    z.messung = None;
                    z.c.menge = a.ansatz.menge.clone();
                    z.manuell = true;
                    z.konflikt = false;
                    z.mengenbeleg = a.quelle.clone()
                }
                if !a.ansatz.preis.is_empty()
                    && ui
                        .add_enabled(!z.preisfix, Button::new("Preis und Beleg einsetzen"))
                        .clicked()
                {
                    z.c = Ansatz {
                        menge: z.c.menge.clone(),
                        ..a.ansatz.clone()
                    };
                    if !a.ansatz.beleg.trim().is_empty() {
                        z.c.beleg = format!("{} · {}", a.ansatz.beleg, a.quelle)
                    }
                }
                if ui
                    .button("Vergleich abschließen und aktuelle Werte behalten")
                    .clicked()
                {
                    z.import_verlauf.push(z.import_hash.clone());
                    z.import_hash = a.hash;
                    z.angebot = None
                }
            });
        }
        ui.checkbox(&mut z.preisfix, "Preis C fixieren");
        ui.collapsing("Aufträge, Nachträge, Rechnungen und Eigenkosten", |ui| {
            ui.label("Je Position nur den zugehörigen Nettoteil eines Belegs erfassen. Eigenkosten zählen direkt zum Ist. Bereits abgerechnete Leistungen hier kein zweites Mal erfassen.");
            let mut remove = None;
            for (j, x) in z.posten.iter().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!(
                        "{:?} {} · {} · {} · {} · {} €",
                        x.art, x.nummer, x.auftrag, x.firma, x.datum, x.betrag
                    ));
                    if let Some(a)=&x.aufwand{ui.label(a.ist_text());}
                    if ui.small_button("Korrigieren").clicked() {
                        self.beleg = x.clone();
                        self.edit = Some(j)
                    }
                    if ui.small_button("Entfernen").clicked() {
                        remove = Some(j)
                    }
                });
            }
            if let Some(j) = remove {
                let mut probe = z.clone();
                probe.posten.remove(j);
                match probe.bindung() {
                    Ok(_) => {
                        *z = probe;
                        self.edit = None;
                        self.beleg = Posten::default()
                    }
                    Err(e) => self.meldung = e,
                }
            }
            let b = &mut self.beleg;
            if let Some(t) = &b.angebot {
                ui.label(format!(
                    "Angebot {} · {} {} zu {} EUR",
                    t.beleg, b.menge, t.einheit, t.preis
                ));
                if ui
                    .button("Angebotsbezug für manuelle Korrektur lösen")
                    .clicked()
                {
                    b.angebot = None;
                    b.menge.clear()
                }
            }
            ui.horizontal_wrapped(|ui| {
                for a in [
                    Art::Auftrag,
                    Art::Nachtrag,
                    Art::Minderung,
                    Art::Rechnung,
                    Art::Gutschrift,Art::Eigenkosten,
                ] {
                    if ui.selectable_value(&mut b.art, a, format!("{a:?}")).changed(){
 b.auftrag.clear();b.firma.clear();if b.aufwand.take().is_some(){b.betrag.clear()}
 }
                }
            });
            Grid::new(("auftrag", i)).show(ui, |ui| {
                field(ui, "Nummer", &mut b.nummer);
                if b.art==Art::Eigenkosten{
 field(ui,"Leistung / Kostenstelle",&mut b.firma);
 }else if b.art == Art::Auftrag {
                    field(ui, "Auftragnehmer", &mut b.firma);
                } else {
                    field(ui, "Zu Auftrag Nr.", &mut b.auftrag);
                }
                field(ui, "Datum", &mut b.datum);
                if b.art==Art::Eigenkosten{
 let mut rechnen=b.aufwand.is_some();
 if ui.checkbox(&mut rechnen,"Aus Ist-Menge und Satz berechnen").changed(){b.betrag.clear();b.aufwand=rechnen.then(crate::einheitspreis::Aufwand::ist_neu)}
 ui.end_row();
 }
 if let Some(a)=&mut b.aufwand{
 a.ist_eingabe(ui);
 match a.cent(){Ok(n)=>{b.betrag=crate::kalkulation::geld(n);ui.label("Betrag netto");ui.label(euro(Some(n)));},Err(e)=>{b.betrag.clear();ui.colored_label(WARNUNG,e);}}
 ui.end_row();
 }else{field(ui, "Betrag netto", &mut b.betrag);}
            });
            if self.edit.is_some() && ui.button("Korrektur abbrechen").clicked() {
                self.edit = None;
                *b = Posten::default()
            }
            if ui
                .button(if self.edit.is_some() {
                    "Korrektur speichern"
                } else {
                    "Eintrag prüfen und hinzufügen"
                })
                .clicked()
            {
                let mut probe = z.clone();
                if let Some(x) = self.edit.and_then(|j| probe.posten.get_mut(j)) {
                    *x = b.clone()
                } else {
                    probe.posten.push(b.clone())
                }
                match probe.bindung() {
                    Ok(_) => {
                        *z = probe;
                        *b = Posten::default();
                        self.edit = None;
                        self.meldung.clear()
                    }
                    Err(e) => self.meldung = e,
                }
            }
            ui.label(&self.meldung);
        });
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{entwurf, lv::Blatt};
    #[test]
    fn freies_projekt_beschluss_belege_und_lv_rundlauf() {
        let p = Plan::lokal("Wohnhaus".into(), "privat-19".into());
        let mut s = entwurf::Stand::default();
        let f = &mut s.fach;
        let csv="Code;Position;Gewerk;Einheit;Preiseinheit;Waehrung;Budget;MengeB;PreisB;Preisstand;GueltigBis;Beleg\nD-4;\"Dach; Nord\";Dach;m²;m²;EUR;1000;10,250;80;2026-01-01;2026-12-31;LV";
        Blatt::lesen("input.csv".into(), csv)
            .unwrap()
            .einlesen(f, &p)
            .unwrap();
        f.stichtag = "2026-03-01".into();
        let e = Editor {
            nummer: "A1".into(),
            person: "Projektleitung".into(),
            datum: f.stichtag.clone(),
            ..Default::default()
        };
        f.festhalten(&p, &e, true).unwrap();
        let z = &mut f.positionen[0];
        z.c.menge = "12".into();
        z.manuell = true;
        for (art, nummer, betrag) in [
            (Art::Auftrag, "V", "900"),
            (Art::Nachtrag, "N", "60"),
            (Art::Rechnung, "R", "400"),
        ] {
            z.posten.push(Posten {
                angebot: None,
                aufwand: None,
                menge: String::new(),
                art,
                nummer: nummer.into(),
                betrag: betrag.into(),
                firma: "Handwerk".into(),
                auftrag: "V".into(),
                datum: e.datum.clone(),
            });
        }
        assert_eq!(z.bindung().unwrap().rest, 56000);
        assert_eq!(f.summe().c, Some(96000));
        assert_eq!(f.summe().b, Some(82000));
        let mut kopie = f.clone();
        kopie.positionen[0].budget = "0".into();
        assert!(kopie.validieren(&p).is_err());
        f.anwenden(&p).unwrap();
        let file = std::env::temp_dir().join(format!("cost-lv-{}.json", std::process::id()));
        entwurf::speichern(&file, &p, &s).unwrap();
        let (neu, stand) =
            entwurf::laden(&file, &Plan::lokal(String::new(), String::new())).unwrap();
        assert_eq!(neu.unwrap().name, p.name);
        assert_eq!(s, stand);
        std::fs::remove_file(&file).unwrap();
        let path = file.with_extension("csv");
        crate::lv::csv(&stand.fach, &path).unwrap();
        let mut ziel = Fach::default();
        Blatt::lesen(
            "export.csv".into(),
            &std::fs::read_to_string(&path).unwrap(),
        )
        .unwrap()
        .einlesen(&mut ziel, &p)
        .unwrap();
        assert_eq!(ziel.positionen[0].name, "Dach; Nord");
        assert_eq!(ziel.summe().b, Some(96000));
        std::fs::remove_file(path).unwrap();
    }
}
