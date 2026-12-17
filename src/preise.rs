//! Lokale Preisbibliothek mit unveränderlichen Revisionen und expliziter Übernahme ins LV.
use crate::{design::WARNUNG, fach::*, kalkulation::Tarif, plan::Plan};
use eframe::egui::*;
use rusqlite::{params, Connection, TransactionBehavior};
use std::collections::{BTreeMap, BTreeSet};

fn db() -> Ergebnis<Connection> {
    let path = crate::app::einstellung()
        .ok_or("Persönlicher Ordner fehlt.")?
        .with_file_name("preise.sqlite");
    std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    let c = Connection::open(path).map_err(|e| e.to_string())?;
    schema(&c)?;
    Ok(c)
}
fn schema(c: &Connection) -> Ergebnis<()> {
    c.execute_batch("PRAGMA trusted_schema=OFF; CREATE TABLE IF NOT EXISTS preise (nr INTEGER PRIMARY KEY,kennung TEXT NOT NULL,inhalt TEXT NOT NULL,archiv INTEGER NOT NULL) STRICT;").map_err(|e|e.to_string())
}
#[derive(Default)]
pub struct Bestand {
    nr: i64,
    pub aktiv: BTreeMap<String, Tarif>,
    index: BTreeMap<(String, String), Vec<String>>,
    historisch: Vec<(Tarif, bool)>,
}
impl Bestand {
    fn lesen(c: &Connection) -> Ergebnis<Self> {
        let mut b = Self::default();
        let mut q = c
            .prepare("SELECT nr,kennung,inhalt,archiv FROM preise ORDER BY nr")
            .map_err(|e| e.to_string())?;
        let rows = q
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, bool>(3)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        for row in rows {
            let (nr, key, data, archiv) = row.map_err(|e| e.to_string())?;
            let t: Tarif = serde_json::from_str(&data).map_err(|e| e.to_string())?;
            t.pruefen()?;
            if t.schluessel() != key {
                return Err("Preiskennung weicht vom gespeicherten Stand ab.".into());
            }
            if archiv {
                b.aktiv.remove(&key);
            } else {
                b.aktiv.insert(key, t.clone());
            }
            b.historisch.push((t, archiv));
            b.nr = nr;
        }
        for (k, t) in &b.aktiv {
            b.index
                .entry((t.code.clone(), t.gewerk.clone()))
                .or_default()
                .push(k.clone())
        }
        Ok(b)
    }
    fn aktuell(&self) -> Ergebnis<()> {
        let nr: i64 = db()?
            .query_row("SELECT COALESCE(MAX(nr),0) FROM preise", [], |row| {
                row.get(0)
            })
            .map_err(|e| e.to_string())?;
        if nr != self.nr {
            return Err("Preise wurden parallel geändert. Bibliothek neu laden.".into());
        }
        Ok(())
    }
    fn buchen(
        &mut self,
        c: &mut Connection,
        werte: &[(Tarif, bool)],
        ersetzen: bool,
    ) -> Ergebnis<usize> {
        let tx = c
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let aktuell: i64 = tx
            .query_row("SELECT COALESCE(MAX(nr),0) FROM preise", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        if aktuell != self.nr {
            return Err(
                "Bibliothek wurde parallel geändert. Neu laden und Änderungen vergleichen.".into(),
            );
        }
        let mut gesehen = BTreeSet::new();
        let mut n = 0;
        for (t, archiv) in werte {
            t.pruefen()?;
            let k = t.schluessel();
            if !gesehen.insert(k.clone()) {
                return Err(format!("{} · Doppelte Preisversion im Import.", t.code));
            }
            if let Some(alt) = self.aktiv.get(&k) {
                if !archiv && alt.identisch(t) {
                    continue;
                }
                if !ersetzen {
                    return Err(format!(
                        "{} · Korrektur des bestehenden Stands erst bestätigen.",
                        t.code
                    ));
                }
            } else if *archiv {
                return Err("Eintrag nicht mehr aktuell.".into());
            }
            let data = serde_json::to_string(t).map_err(|e| e.to_string())?;
            tx.execute(
                "INSERT INTO preise(kennung,inhalt,archiv) VALUES(?1,?2,?3)",
                params![k, data, archiv],
            )
            .map_err(|e| e.to_string())?;
            n += 1
        }
        tx.commit().map_err(|e| e.to_string())?;
        *self = Self::lesen(c)?;
        Ok(n)
    }
    fn passend(&self, z: &Position, region: &str, tag: &str) -> Vec<Tarif> {
        let serie = z.c.quelle.as_ref().map(Tarif::serie);
        let key =
            z.c.quelle
                .as_ref()
                .map(|t| (t.code.clone(), t.gewerk.clone()))
                .unwrap_or_else(|| (z.code.clone(), z.gewerk.clone()));
        let mut v = self
            .index
            .get(&key)
            .into_iter()
            .flatten()
            .map(|k| &self.aktiv[k])
            .filter(|t| {
                t.passt(z, region, tag).is_ok()
                    && if let Some(ref id) = serie {
                        t.serie() == *id
                    } else {
                        t.code == z.code && t.gewerk == z.gewerk
                    }
            })
            .cloned()
            .collect::<Vec<_>>();
        v.sort_by(|a, b| b.stand.cmp(&a.stand));
        v
    }
    fn neuester(&self, z: &Position, region: &str, tag: &str) -> Ergebnis<Tarif> {
        if z.preisfix {
            return Err("fixiert".into());
        }
        let v = self.passend(z, region, tag);
        let t = v.first().ok_or("kein passender Preis")?;
        if v.iter().any(|a| a.serie() != t.serie()) {
            return Err("mehrere Anbieter".into());
        }
        if z.c.quelle.as_ref().is_some_and(|a| a.id() == t.id()) || t.stand < z.c.stand {
            return Err("kein neuerer Stand".into());
        }
        Ok(t.clone())
    }
}
#[derive(Default)]
pub struct Bibliothek {
    pub daten: Option<Bestand>,
    pub offen: bool,
    pub import: Vec<Tarif>,
    pub meldung: String,
    entwurf: Tarif,
    vorlage: Option<Tarif>,
    filter: String,
    korrektur: bool,
    auswahl: BTreeSet<String>,
    index: String,
    datum: String,
    bis: String,
    beleg: String,
    seite: usize,
    editor: bool,
    archiv: bool,
    alle: bool,
}
fn feld(ui: &mut Ui, label: &str, s: &mut String) {
    ui.label(label);
    ui.add(TextEdit::singleline(s).desired_width(230.).char_limit(512));
    ui.end_row();
}
fn formulare(ui: &mut Ui, t: &mut Tarif) {
    Grid::new("preisformular").show(ui, |ui| {
        feld(ui, "Region", &mut t.region);
        feld(ui, "Code", &mut t.code);
        feld(ui, "Gewerk", &mut t.gewerk);
        feld(ui, "Leistung", &mut t.name);
        feld(ui, "Einheit", &mut t.einheit);
        feld(ui, "EUR netto je Einheit", &mut t.preis);
        feld(ui, "Stand (JJJJ-MM-TT)", &mut t.stand);
        feld(ui, "Gültig bis", &mut t.bis);
        feld(ui, "Beleg", &mut t.beleg);
        feld(ui, "Anbieter (optional)", &mut t.firma);
    });
}
impl Bibliothek {
    pub fn laden(&mut self) -> Ergebnis<()> {
        self.daten = Some(Bestand::lesen(&db()?)?);
        self.auswahl.clear();
        self.korrektur = false;
        Ok(())
    }
    pub fn importieren(&mut self, v: Vec<Tarif>) -> Ergebnis<()> {
        self.laden()?;
        self.import = v;
        self.offen = true;
        self.meldung.clear();
        Ok(())
    }
    fn speichern(&mut self, v: &[(Tarif, bool)]) -> Ergebnis<usize> {
        self.daten
            .as_mut()
            .ok_or("Bibliothek laden.")?
            .buchen(&mut db()?, v, self.korrektur)
    }
    fn aendern(&mut self, t: Tarif, vorlage: bool) {
        self.entwurf = t.clone();
        self.vorlage = vorlage.then_some(t);
        self.editor = true;
        self.korrektur = false;
        self.index.clear();
        self.datum.clear();
        self.bis.clear();
        self.beleg.clear();
        self.meldung.clear();
    }
    fn formular(&mut self, ui: &mut Ui) {
        ui.strong("Eigener Einheitspreis · EUR netto");
        formulare(ui, &mut self.entwurf);
        if let Some(t) = &self.vorlage {
            ui.label(format!(
                "Ausgangswert {} EUR/{} · {} · {}",
                t.preis, t.einheit, t.stand, t.beleg
            ));
            ui.collapsing("Prozentuale Fortschreibung", |ui| {
                Grid::new("index").show(ui, |ui| {
                    feld(ui, "Änderung in %", &mut self.index);
                    feld(ui, "Neuer Stand", &mut self.datum);
                    feld(ui, "Gültig bis", &mut self.bis);
                    feld(ui, "Index oder Nachweis", &mut self.beleg);
                });
                match t.fortschreiben(&self.index, &self.datum, &self.bis, &self.beleg) {
                    Ok(neu) => {
                        ui.label(&neu.rechnung);
                        if ui
                            .button(format!("{} EUR ins Formular übernehmen", neu.preis))
                            .clicked()
                        {
                            self.entwurf = neu
                        }
                    }
                    Err(e) => {
                        ui.label(e);
                    }
                }
            });
        }
        let alt = self
            .daten
            .as_ref()
            .and_then(|b| b.aktiv.get(&self.entwurf.schluessel()));
        if let Some(alt) = alt {
            ui.label(format!(
                "Schon vorhanden · {} EUR · {} · {}",
                alt.preis, alt.stand, alt.beleg
            ));
            ui.checkbox(
                &mut self.korrektur,
                "Diesen Stand korrigieren und Vorgänger behalten",
            );
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("In Bibliothek speichern").clicked() {
                let mut t = self.entwurf.clone();
                if let Some(a) = &self.vorlage {
                    if !a.identisch(&t) {
                        t.vorgaenger = a.id();
                        if !t.rechnung.is_empty()
                            && a.fortschreiben(&self.index, &self.datum, &self.bis, &self.beleg)
                                .map_or(true, |n| n.preis != t.preis || n.stand != t.stand)
                        {
                            t.rechnung.clear()
                        }
                        t.herkunft = "Eigene Bearbeitung".into();
                    }
                }
                match self.speichern(&[(t, false)]) {
                    Ok(n) => {
                        self.meldung = format!("{n} Preisversionen gespeichert.");
                        self.editor = false;
                        self.korrektur = false
                    }
                    Err(e) => self.meldung = e,
                }
            }
            if ui.button("Verwerfen").clicked() {
                self.editor = false;
                self.korrektur = false;
                self.meldung.clear()
            }
        });
    }
    fn import_ui(&mut self, ui: &mut Ui) {
        let b = self.daten.as_ref().unwrap();
        let mut konflikte = 0;
        let mut gleich = 0;
        for t in &self.import {
            if let Some(alt) = b.aktiv.get(&t.schluessel()) {
                if alt.identisch(t) {
                    gleich += 1
                } else {
                    konflikte += 1
                }
            }
        }
        ui.label(format!(
            "{} Zeilen · {} identisch · {} Konflikte",
            self.import.len(),
            gleich,
            konflikte
        ));
        ScrollArea::vertical()
            .id_salt("preisimport")
            .max_height(240.)
            .show(ui, |ui| {
                for t in &self.import {
                    if let Some(a) = b.aktiv.get(&t.schluessel()).filter(|a| !a.identisch(t)) {
                        ui.colored_label(
                            WARNUNG,
                            format!(
                                "{} · {} · {} · {} EUR ({}) → {} EUR ({})",
                                t.code, t.firma, t.stand, a.preis, a.beleg, t.preis, t.beleg
                            ),
                        );
                    } else {
                        ui.label(format!(
                            "{} · {} · {} · {} EUR/{} · {}",
                            t.region, t.code, t.firma, t.preis, t.einheit, t.stand
                        ));
                    }
                }
            });
        if konflikte > 0 {
            ui.checkbox(
                &mut self.korrektur,
                "Alle angezeigten Korrekturen als neue Versionen speichern",
            );
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Preisliste übernehmen").clicked() {
                let v = self
                    .import
                    .iter()
                    .cloned()
                    .map(|t| (t, false))
                    .collect::<Vec<_>>();
                match self.speichern(&v) {
                    Ok(n) => {
                        self.import.clear();
                        self.korrektur = false;
                        self.meldung = format!("{n} neue Preisstände gespeichert.")
                    }
                    Err(e) => self.meldung = e,
                }
            }
            if ui.button("Abbrechen").clicked() {
                self.import.clear();
                self.korrektur = false
            }
        });
    }
    fn abgleich(&mut self, ui: &mut Ui, f: &mut Fach) {
        let Some(b) = &self.daten else { return };
        ui.label("Gleiche Preisreihe oder passender Code und Gewerk. Nur gültige Preise der Projektregion. Jede Änderung einzeln auswählen.");
        let mut erledigt = vec![];
        ScrollArea::vertical()
            .id_salt("abgleich")
            .max_height(245.)
            .show(ui, |ui| {
                for (i, z) in f.positionen.iter().enumerate() {
                    match b.neuester(z, &f.region, &f.stichtag) {
                        Ok(t) => {
                            let id = crate::kalkulation::kennung(&(&z.code, &z.c, t.id()));
                            let mut ja = self.auswahl.contains(&id);
                            let mut probe = z.clone();
                            probe.c = t.ansatz(z.c.menge.clone());
                            ui.checkbox(
                                &mut ja,
                                format!(
                                    "{} · {} → {} EUR/{} · {} · {} · C {}",
                                    z.code,
                                    z.c.preis,
                                    t.preis,
                                    t.einheit,
                                    t.stand,
                                    t.beleg,
                                    euro(probe.projektwerte(&f.stichtag, &f.region).c)
                                ),
                            );
                            if ja {
                                self.auswahl.insert(id);
                                erledigt.push((i, t))
                            } else {
                                self.auswahl.remove(&id);
                            }
                        }
                        Err(e) => {
                            ui.label(format!("{} · {e}", z.code));
                        }
                    }
                }
            });
        if !erledigt.is_empty() {
            let mut neu = f.clone();
            for (i, t) in &erledigt {
                if let Err(e) = neu.preisvorschau(*i, t) {
                    self.meldung = e;
                    return;
                }
            }
            let s = neu.summe();
            ui.label(format!(
                "C {} → {} · {} offene Angaben",
                euro(f.summe().c),
                euro(s.c),
                s.offen.len()
            ));
            if ui.button("Ausgewählte Preise in C übernehmen").clicked() {
                if let Err(e) = b.aktuell() {
                    self.meldung = e;
                    return;
                }
                *f = neu;
                self.auswahl.clear();
                self.alle = false
            }
        }
    }
    pub fn zeigen(&mut self, ui: &mut Ui, f: &mut Fach, p: &Plan, i: &mut usize) {
        if ui
            .selectable_label(self.offen, "Eigene Preisbibliothek")
            .clicked()
        {
            self.offen = !self.offen;
            if self.offen && self.daten.is_none() {
                if let Err(e) = self.laden() {
                    self.meldung = e
                }
            }
        }
        if !self.offen {
            return;
        }
        ui.label("Lokal für alle Projekte · ältere Preisstände bleiben erhalten. Projektpreise ändern sich nur durch Übernahme.");
        if !self.meldung.is_empty() {
            ui.label(&self.meldung);
        }
        if ui.button("Bibliothek neu laden").clicked() {
            match self.laden() {
                Ok(()) => self.meldung.clear(),
                Err(e) => self.meldung = e,
            }
        }
        if self.daten.is_none() {
            return;
        }
        if !self.import.is_empty() {
            self.import_ui(ui);
            return;
        }
        if self.editor {
            self.formular(ui);
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Neuer Preis").clicked() {
                self.aendern(
                    Tarif {
                        region: f.region.clone(),
                        ..Default::default()
                    },
                    false,
                )
            }
            if let Some(z) = f.positionen.get(*i) {
                if ui.button("Aus LV übernehmen").clicked() {
                    self.aendern(
                        Tarif {
                            region: f.region.clone(),
                            code: z.code.clone(),
                            gewerk: z.gewerk.clone(),
                            name: z.name.clone(),
                            einheit: z.preiseinheit.clone(),
                            preis: z.c.preis.clone(),
                            stand: z.c.stand.clone(),
                            bis: z.c.bis.clone(),
                            beleg: z.c.beleg.clone(),
                            herkunft: format!("{} · {}", p.name, z.code),
                            ..Default::default()
                        },
                        false,
                    )
                }
            }
            ui.toggle_value(&mut self.alle, "Preise fortschreiben");
            ui.toggle_value(&mut self.archiv, "Verlauf");
        });
        if self.alle {
            self.abgleich(ui, f);
            return;
        }
        if ui
            .add(
                TextEdit::singleline(&mut self.filter)
                    .desired_width(350.)
                    .hint_text("Region, Code, Anbieter, Gewerk oder Leistung"),
            )
            .changed()
        {
            self.seite = 0
        }
        let q = self.filter.to_lowercase();
        let b = self.daten.as_ref().unwrap();
        let mut rows: Vec<_> = if self.archiv {
            b.historisch.iter().rev().map(|(t, a)| (t, *a)).collect()
        } else {
            b.aktiv.values().map(|t| (t, false)).collect()
        };
        rows.retain(|(t, _)| {
            let s = format!(
                "{} {} {} {} {} {}",
                t.region, t.code, t.firma, t.gewerk, t.name, t.beleg
            )
            .to_lowercase();
            q.split_whitespace().all(|w| s.contains(w))
        });
        if !self.archiv {
            rows.sort_by_key(|(t, _)| (&t.region, &t.code, std::cmp::Reverse(&t.stand)))
        }
        let mut aktion = None;
        let ende = rows.len().saturating_sub(1) / 50;
        self.seite = self.seite.min(ende);
        ui.horizontal_wrapped(|ui| {
            ui.label(format!(
                "{} Einträge · Seite {} von {}",
                rows.len(),
                self.seite + 1,
                ende + 1
            ));
            if ui
                .add_enabled(self.seite > 0, Button::new("Zurück"))
                .clicked()
            {
                self.seite -= 1
            }
            if ui
                .add_enabled(self.seite < ende, Button::new("Weiter"))
                .clicked()
            {
                self.seite += 1
            }
        });
        ScrollArea::vertical()
            .id_salt("preise")
            .max_height(300.)
            .show(ui, |ui| {
                for (j, (t, archiv)) in rows.into_iter().enumerate().skip(self.seite * 50).take(50)
                {
                    ui.push_id((j, t.id()), |ui| {
                        ui.strong(format!(
                            "{} · {} · {} · {} EUR/{}",
                            t.region, t.code, t.name, t.preis, t.einheit
                        ));
                        ui.label(format!(
                            "{} · {} bis {} · {} · {} {}",
                            t.gewerk,
                            t.stand,
                            t.bis,
                            t.beleg,
                            t.firma,
                            if archiv { "archiviert" } else { "" }
                        ));
                        if !t.rechnung.is_empty() {
                            ui.label(&t.rechnung);
                        }
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .button(if self.archiv {
                                    "Wiederherstellen …"
                                } else {
                                    "Bearbeiten …"
                                })
                                .clicked()
                            {
                                aktion = Some((t.clone(), 0))
                            }
                            if !self.archiv {
                                if ui.button("Archivieren").clicked() {
                                    aktion = Some((t.clone(), 1))
                                }
                                if let Some(z) = f.positionen.get(*i) {
                                    let ok = t.passt(z, &f.region, &f.stichtag);
                                    if ui
                                        .add_enabled(
                                            ok.is_ok() && !z.preisfix,
                                            Button::new(format!("Preis für {} in C", z.code)),
                                        )
                                        .on_disabled_hover_text(
                                            ok.err().unwrap_or("Preis fixiert.".into()),
                                        )
                                        .clicked()
                                    {
                                        aktion = Some((t.clone(), 2))
                                    }
                                    if !t.firma.is_empty()
                                        && t.code == z.code
                                        && ui.button("Als Angebot vergleichen").clicked()
                                    {
                                        aktion = Some((t.clone(), 3))
                                    }
                                }
                                if ui
                                    .add_enabled(
                                        !f.buch.fixiert()
                                            && !f.positionen.iter().any(|z| z.code == t.code)
                                            && f.positionen.len() < 1000
                                            && f.region == t.region,
                                        Button::new("Neue LV-Position"),
                                    )
                                    .clicked()
                                {
                                    aktion = Some((t.clone(), 4))
                                }
                            }
                        });
                        ui.separator();
                    });
                }
            });
        if let Some((t, cmd)) = aktion {
            self.meldung.clear();
            if cmd >= 2 {
                if let Err(e) = b.aktuell() {
                    self.meldung = e;
                    return;
                }
            }
            match cmd {
                0 => self.aendern(t, true),
                1 => {
                    self.korrektur = true;
                    if let Err(e) = self.speichern(&[(t, true)]) {
                        self.meldung = e
                    }
                    self.korrektur = false
                }
                2 => {
                    if let Err(e) = f.preisvorschau(*i, &t) {
                        self.meldung = e
                    }
                }
                3 => {
                    if let Err(e) = f.positionen[*i].offerte(t) {
                        self.meldung = e
                    }
                }
                _ => {
                    let a = t.ansatz(String::new());
                    *i = f.positionen.len();
                    f.basis.get_or_insert_with(|| p.bezug.clone());
                    f.positionen.push(Position {
                        code: t.code.clone(),
                        name: t.name.clone(),
                        gewerk: t.gewerk.clone(),
                        einheit: t.einheit.clone(),
                        preiseinheit: t.einheit.clone(),
                        datei: "Eigene Preisliste".into(),
                        waehrung: "EUR".into(),
                        b: a.clone(),
                        c: a,
                        ..Default::default()
                    });
                }
            }
        }
        ui.separator();
    }
}

#[derive(Default)]
pub struct Vergleich {
    pub editor: Option<Tarif>,
    pub ziel: Option<String>,
    pub nr: String,
    pub tag: String,
    pub menge: String,
    pub meldung: String,
    pub code: String,
}
fn feld_menge(ui: &mut Ui, t: &mut Tarif) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Angebotsmenge · leer für mengenunabhängigen Preis");
        ui.text_edit_singleline(&mut t.angebotsmenge);
    });
}
impl Vergleich {
    pub fn zeigen(&mut self, ui: &mut Ui, f: &mut Fach, i: usize) {
        let Some(z) = f.positionen.get(i) else { return };
        if self.code != z.code {
            *self = Self {
                code: z.code.clone(),
                ..Default::default()
            }
        }
        let tag = f.stichtag.clone();
        let region = f.region.clone();
        let mut preis = None;
        CollapsingHeader::new(format!("Preisspiegel · {} Angebote · {}",z.offerten.len(),z.code)).id_salt(("angebote",i)).show(ui,|ui|{
 let z=&mut f.positionen[i];
 if ui.button("Angebot erfassen").clicked(){
 self.editor=Some(Tarif{code:z.code.clone(),name:z.name.clone(),gewerk:z.gewerk.clone(),region:region.clone(),einheit:z.einheit.clone(),angebotsmenge:z.c.menge.clone(),herkunft:"Manuelle Angebotserfassung".into(),..Default::default()});
 }
 if let Some(t)=&mut self.editor{
 formulare(ui,t);feld_menge(ui,t);
 let mut schliessen=false;
 ui.horizontal_wrapped(|ui|{
 if ui.button("Angebot hinzufügen").clicked(){match z.offerte(t.clone()){
 Ok(neu)=>{schliessen=true;self.meldung=if neu{"Angebot erfasst."}else{"Bereits vorhanden."}.into()},
 Err(e)=>self.meldung=e}}
 schliessen|=ui.button("Abbrechen").clicked();
 });
 if schliessen{self.editor=None}
 }
 let mut rows=z.offerten.clone();
 rows.sort_by_key(|t|dezimal(&t.preis,2));
 for t in rows{
 let id=t.id();
 ui.push_id(&id,|ui|{
 let gesamt=dezimal(&z.c.menge,3).zip(dezimal(&t.preis,2)).and_then(|(q,r)|betrag(q,r));
 ui.strong(format!("{} · {} · {} EUR/{} · {}",t.firma,t.beleg,t.preis,t.einheit,euro(gesamt)));
 ui.label(format!("{} · {} bis {} · {}",t.region,t.stand,t.bis,t.herkunft));
 let ok=t.passt(z,&region,&tag);
 if let Err(e)=&ok{ui.colored_label(WARNUNG,e);}
 ui.horizontal_wrapped(|ui|{
 if ui.add_enabled(ok.is_ok()&&!z.preisfix,Button::new("In C einsetzen")).clicked(){preis=Some(t.clone())}
 if ui.button("Revision erfassen").clicked(){let mut neu=t.clone();neu.vorgaenger=id.clone();neu.angebotsmenge=z.c.menge.clone();neu.name=z.name.clone();neu.gewerk=z.gewerk.clone();neu.beleg.clear();neu.herkunft="Angebotsrevision".into();self.editor=Some(neu)}
 if !z.posten.iter().any(|b|b.angebot.as_ref()==Some(&t))&&ui.button("Bestehenden Auftrag zuordnen").clicked(){
 self.ziel=Some(id.clone());self.menge=z.c.menge.clone();self.tag=tag.clone();self.nr.clear()
 }
 });
 if self.ziel.as_ref()==Some(&id){
 ui.label("Erfasst einen bereits vergebenen Auftrag. Es wird nichts bestellt oder versendet.");
 Grid::new(("zuordnung",&id)).show(ui,|ui|{feld(ui,"Auftragsnummer",&mut self.nr);feld(ui,"Datum",&mut self.tag);feld(ui,"Auftragsmenge",&mut self.menge);});
 let sum=dezimal(&self.menge,3).zip(dezimal(&t.preis,2)).and_then(|(q,r)|betrag(q,r));
 if ui.button(format!("Auftrag über {} erfassen",euro(sum))).clicked(){
 match z.aus_angebot(&t,&region,&self.nr,&self.tag,&self.menge){
 Ok(())=>{self.ziel=None;self.meldung=format!("Auftrag {} erfasst.",self.nr)},Err(e)=>self.meldung=e
 }
 }
 if ui.button("Zuordnung abbrechen").clicked(){self.ziel=None}
 }
 ui.separator();
 });
 }
 if !self.meldung.is_empty(){ui.label(&self.meldung);}
 });
        if let Some(t) = preis {
            if let Err(e) = f.preisvorschau(i, &t) {
                self.meldung = e
            }
        }
    }
}

#[cfg(test)]
#[test]
fn preisversionen_index_und_parallelzugriff() {
    let mut db = Connection::open_in_memory().unwrap();
    schema(&db).unwrap();
    let mut b = Bestand::lesen(&db).unwrap();
    let mut alt = Bestand::lesen(&db).unwrap();
    let t = Tarif {
        region: "Tirol".into(),
        code: "11".into(),
        gewerk: "Holz".into(),
        name: "Boden".into(),
        einheit: "m²".into(),
        preis: "10.10".into(),
        stand: "2026-01-01".into(),
        bis: "2026-12-31".into(),
        beleg: "K1".into(),
        ..Default::default()
    };
    let neu = t
        .fortschreiben("5", "2026-07-01", "2027-01-01", "K2")
        .unwrap();
    assert_eq!(neu.preis, "10.61");
    assert_eq!(b.buchen(&mut db, &[(t.clone(), false)], false).unwrap(), 1);
    assert!(alt.buchen(&mut db, &[(neu.clone(), false)], false).is_err());
    assert_eq!(
        b.buchen(&mut db, &[(t.clone(), false), (neu.clone(), false)], false)
            .unwrap(),
        1
    );
    let z = Position {
        einheit: "m2".into(),
        preiseinheit: "m²".into(),
        waehrung: "EUR".into(),
        c: t.ansatz("2".into()),
        ..Default::default()
    };
    assert_eq!(b.neuester(&z, "Tirol", "2026-10-01").unwrap(), neu);
    let mut k = neu.clone();
    k.preis = "12".into();
    assert!(b.buchen(&mut db, &[(k.clone(), false)], false).is_err());
    b.buchen(&mut db, &[(k, false)], true).unwrap();
    assert_eq!(b.historisch.len(), 3);
    assert_eq!(z.c.preis, "10.10");
}
