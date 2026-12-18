use crate::{anzeige::*, design::*, fach::*, plan::Plan};
use eframe::egui::*;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Ansicht {
    pub eingang: Option<crate::austausch::Eingang>,
    pub vergleich: crate::preise::Vergleich,
    pub index: usize,
    pub verlauf: bool,
    pub import: Option<crate::lv::Blatt>,
    pub editor: crate::projekt::Editor,
    pub filter: String,
}
fn feld(ui: &mut Ui, name: &str, s: &mut String) -> bool {
    ui.label(name);
    let r = ui.add(TextEdit::singleline(s).desired_width(160.).char_limit(180));
    ui.end_row();
    r.changed()
}
fn delta(a: Option<i64>, b: Option<i64>) -> Option<i64> {
    a.zip(b).map(|(a, b)| a - b)
}
impl Ansicht {
    pub fn neu(f: &Fach) -> Self {
        Self {
            index: f
                .positionen
                .iter()
                .position(|z| z.objekt.is_some() || z.b != z.c)
                .unwrap_or(0),
            ..Default::default()
        }
    }
    pub fn zeigen(&mut self, ui: &mut Ui, f: &mut Fach, p: &Plan) -> Ergebnis<()> {
        if let Some(e) = &self.eingang {
            if e.zeigen(ui, f, p) {
                self.eingang = None
            }
            return Ok(());
        }
        if let Some(blatt) = &mut self.import {
            if blatt.zeigen(ui, f, p) {
                self.import = None
            }
            return Ok(());
        }
        if !f.wechsel.is_empty() {
            ui.collapsing(
                format!("PLAN · {} Mengenänderungen", f.wechsel.len()),
                |ui| {
                    for w in f.wechsel.iter().rev() {
                        ui.label(format!(
                            "{} · {} → {} · {} → {} {} · bisher im LV {} · {}",
                            w.code,
                            w.alt.revision,
                            w.neu.revision,
                            w.vorher.as_deref().unwrap_or("offen"),
                            w.nachher.as_deref().unwrap_or("offen"),
                            w.einheit,
                            w.eingabe,
                            w.entscheidung
                        ));
                        if let Some(i) = f.positionen.iter().position(|z| z.code == w.code) {
                            if ui.small_button(format!("{} prüfen", w.code)).clicked() {
                                self.index = i
                            }
                        }
                    }
                },
            );
        }
        self.editor.kopf(ui, f, p, &mut self.index);
        if f.positionen.is_empty() {
            ui.label("Lege eine Position an oder importiere ein LV. Fehlende Angaben kannst du direkt an der Position ergänzen.");
            ui.label(KOPF.join(" · "));
            ui.label(pruefe(p));
            return Ok(());
        }
        self.index = self.index.min(f.positionen.len() - 1);
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.verlauf, false, "Gewerke");
            ui.selectable_value(&mut self.verlauf, true, "Abweichungen");
            ui.label(txt(if f.uebernommen {
                "C im Entwurf"
            } else {
                "C als Vorschau"
            }));
        });
        let s = f.summe();
        let komplett = s.offen.is_empty();
        if !komplett {
            ui.colored_label(
                WARNUNG,
                "Vorläufig · Summen enthalten nur berechenbare Werte je Spalte.",
            );
            ui.collapsing(format!("{} offene Angaben", s.offen.len()), |ui| {
                for msg in &s.offen {
                    ui.label(msg);
                }
            });
        }
        werte(
            ui,
            &[
                ("Budget", euro(s.budget)),
                ("Prognose B", euro(s.b)),
                ("Prognose C", euro(s.c)),
                (
                    "C zum Budget",
                    euro(if komplett { delta(s.c, s.budget) } else { None }),
                ),
            ],
        );
        ui.label(f.kontrolle().text());
        if self.verlauf {
            band(ui, "Vom Budget zur Prognose · netto");
            if komplett {
                for (label, n) in [
                    ("Budget", s.budget),
                    ("Bisherige Abweichung", delta(s.b, s.budget)),
                    ("Prognose B", s.b),
                    ("Mengenänderung", s.menge),
                    ("Preisänderung", s.preis),
                    ("Aufträge und Restkosten", s.auftragseffekt),
                    ("Prognose C", s.c),
                ] {
                    textzeile(ui, label, &euro(n))
                }
            } else {
                ui.label("Die vollständige Abweichung ist noch offen.");
            }
        }
        let mut groups = BTreeMap::<&str, Vec<usize>>::new();
        for (i, z) in f.positionen.iter().enumerate() {
            groups.entry(&z.gewerk).or_default().push(i)
        }
        let mut groups: Vec<_> = groups.into_iter().collect();
        groups.sort_by_key(|(_, ids)| &f.positionen[ids[0]].code);
        ScrollArea::both()
            .id_salt("positionen")
            .max_height(284.)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                Grid::new("kosten")
                    .striped(true)
                    .spacing([14., 7.])
                    .show(ui, |ui| {
                        let labels = if self.verlauf {
                            [
                                "Gewerk / Position",
                                "B zum Budget",
                                "Menge",
                                "Preis",
                                "Auftragseffekt",
                                "C zu B",
                            ]
                        } else {
                            [
                                "Gewerk / Position",
                                "Budget",
                                "B",
                                "Kalkuliert",
                                "C",
                                "C zum Budget",
                            ]
                        };
                        for label in labels {
                            ui.label(bold(label, 13.));
                        }
                        ui.end_row();
                        for (name, ids) in groups {
                            if ids.len() > 1 {
                                let id = ui.id().with(("gruppe", name));
                                let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(true);
                                if ui
                                    .button(format!("{} {name}", if open { "−" } else { "+" }))
                                    .clicked()
                                {
                                    open = !open;
                                    ui.data_mut(|d| d.insert_temp(id, open))
                                }
                                ui.end_row();
                                if !open {
                                    continue;
                                }
                            }
                            for i in ids {
                                let z = &f.positionen[i];
                                let w = z.projektwerte(&f.stichtag, &f.region);
                                let active = self.index == i;
                                let label = format!(
                                    "{}  {}{}",
                                    z.code,
                                    z.name,
                                    if w.offen.is_empty() { "" } else { " · offen" }
                                );
                                if ui
                                    .selectable_label(active, label)
                                    .on_hover_text(name)
                                    .clicked()
                                {
                                    self.index = i
                                }
                                let cols = if self.verlauf {
                                    [
                                        delta(w.b, w.budget),
                                        w.menge,
                                        w.preis,
                                        w.auftragseffekt,
                                        delta(w.c, w.b),
                                    ]
                                } else {
                                    [w.budget, w.b, w.kalkuliert, w.c, delta(w.c, w.budget)]
                                };
                                for n in cols {
                                    ui.colored_label(if active { TEAL } else { INK }, euro(n));
                                }
                                ui.end_row();
                            }
                        }
                    });
            });
        let i = self.index;
        if self.editor.position(ui, f, i) {
            self.index = i.saturating_sub(1);
            return Ok(());
        }
        crate::abrechnung::zeigen(ui, f, i, p);
        self.vergleich.zeigen(ui, f, i);
        crate::einheitspreis::zeigen(ui, f, i);
        let belegt: std::collections::BTreeSet<_> = f
            .positionen
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .flat_map(|(_, z)| z.waende.iter().cloned())
            .collect();
        let gebunden: std::collections::BTreeSet<_> = f
            .positionen
            .iter()
            .enumerate()
            .filter(|(j, z)| {
                *j != i
                    && crate::kalkulation::einheit(&z.einheit)
                        == crate::kalkulation::einheit(&f.positionen[i].einheit)
            })
            .filter_map(|(_, z)| z.objekt.clone())
            .collect();
        let andere: Vec<_> = f
            .positionen
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .filter_map(|(_, z)| z.messung.as_ref()?.platte.as_ref())
            .cloned()
            .collect();
        let z = &mut f.positionen[i];
        let w = z.projektwerte(&f.stichtag, &f.region);
        ui.separator();
        band(
            ui,
            &format!("{} · {} / {} · {}", z.code, z.gewerk, z.name, z.quelle()),
        );
        ui.label(format!(
            "B   {} {} × {} €/{}   ·   {}    →    C   {}",
            z.b.menge,
            z.einheit,
            z.b.preis,
            z.preiseinheit,
            euro(w.b),
            euro(w.c)
        ));
        ui.label(format!(
            "Mengeneffekt {}    ·    Preiseffekt {}",
            euro(w.menge),
            euro(w.preis)
        ));
        if !z.posten.is_empty() || !z.restkosten.is_empty() {
            if let Ok(b) = z.bindung() {
                ui.label(format!(
                    "Kalkuliert {} · Ist {} · Restbindung {} · Auftragseffekt {}",
                    euro(w.kalkuliert),
                    euro(Some(b.ist)),
                    euro(Some(b.rest)),
                    euro(w.auftragseffekt)
                ));
            }
            ui.label("Leer lässt die Kalkulation bis zur Schlussabrechnung aller Aufträge als Untergrenze bestehen. 0 bedeutet keine weiteren Kosten über Ist und Restbindung hinaus.");
            Grid::new(("rest", i)).show(ui, |ui| {
                feld(ui, "Weitere Restkosten (€)", &mut z.restkosten);
                feld(ui, "Begründung", &mut z.restgrund);
            });
        }
        if let Some(t) = &z.c.quelle {
            ui.label(format!(
                "{} · {} · {} · {}",
                t.region, t.beleg, t.herkunft, t.rechnung
            ));
        }
        for msg in w.offen {
            ui.colored_label(WARNUNG, msg);
        }
        Grid::new(("ansatz", i)).show(ui, |ui| {
            if feld(ui, &format!("Menge C ({})", z.einheit), &mut z.c.menge) {
                z.manuell = true;
                z.mengenbeleg.clear()
            }
            if z.manuell {
                feld(ui, "Mengenbeleg", &mut z.mengenbeleg);
            }
            if !z.preisfix
                && feld(
                    ui,
                    &format!("Preis C ({}/{})", z.waehrung, z.preiseinheit),
                    &mut z.c.preis,
                )
            {
                z.c.beleg.clear()
            } else if z.preisfix {
                ui.label("Preis fixiert");
                ui.label(&z.c.preis);
                ui.end_row();
            }
        });
        CollapsingHeader::new(format!(
            "Preisbeleg · {} · {} bis {}",
            z.c.beleg, z.c.stand, z.c.bis
        ))
        .id_salt(("preisbeleg", i))
        .show(ui, |ui| {
            Grid::new(("beleg", i)).show(ui, |ui| {
                feld(ui, "Beleg", &mut z.c.beleg);
                feld(ui, "Preisstand", &mut z.c.stand);
                feld(ui, "Gültig bis", &mut z.c.bis);
            });
            ui.label(format!(
                "B · {} · {} bis {} · {} Zeile {}",
                z.b.beleg, z.b.stand, z.b.bis, z.datei, z.zeile
            ));
            if !z.preisfix && ui.button("Preis aus B einsetzen").clicked() {
                z.c = Ansatz {
                    menge: z.c.menge.clone(),
                    ..z.b.clone()
                }
            }
        });
        if z.konflikt {
            ui.label(format!(
                "Korrektur {} · PLAN {}",
                z.c.menge,
                z.regel
                    .as_ref()
                    .and_then(|a| a.netto.as_deref())
                    .or_else(|| z.messung.as_ref().and_then(|m| m.wert.as_deref()))
                    .unwrap_or("offen")
            ));
            if ui.button("Korrektur behalten").clicked() {
                z.konflikt = false
            }
        }
        if let Some(a) = &z.regel {
            ui.label(format!(
                "Brutto {:.3} − Öffnungen {:.3} = {} m² · {}",
                a.brutto,
                a.abzug,
                a.netto.as_deref().unwrap_or("offen"),
                a.quelle.revision
            ));
        }
        if let Some(m) = &z.messung {
            if let Some(t) = &m.platte {
                ui.label(format!(
                    "{} · {} · {}",
                    p.ebenen
                        .get(t.geschoss)
                        .map(String::as_str)
                        .unwrap_or("offen"),
                    m.bezug.revision,
                    t.text()
                ));
            }
        }
        ui.collapsing("Mengenbeleg und Quelle wählen",|ui|{
 ui.label(format!("{} · Zeile {} · {} {}",z.datei,z.zeile,z.b.menge,z.einheit));
 if ui.button("Menge aus Kostenblatt verwenden").clicked(){z.loesen()}
 if p.eigen(){ui.label("Über Modell anbinden lässt sich ein PLAN-Stand ergänzen.");return}
 if p.bezug.beispiel{return}
 if (z.objekt.is_some()||!z.waende.is_empty())&&ui.button("Zuordnung lösen und eigenes Aufmaß eingeben").clicked(){
 let vorher=z.quelle();let alt=z.c.menge.clone();z.loesen();z.manuell=true;z.c.menge=alt;z.mengenbeleg=format!("Eigenes Aufmaß zu {vorher}");}
 for e in &p.platten.offen{ui.colored_label(WARNUNG,e);}
 ui.add(TextEdit::singleline(&mut self.filter).hint_text("Kennung, Geschoss oder Objektart"));
 let q=self.filter.trim().to_lowercase();
 if matches!(crate::kalkulation::einheit(&z.einheit),"m²"|"m³")&&(!p.platten.teile.is_empty()||!p.platten.offen.is_empty()){
 ui.strong("Platten · Nettofläche oder Schichtvolumen");
 ui.label("Bei Geschossplatten wird die Treppe am oberen Austritt abgezogen. BIM-12 verwendet nur die jeweils zugeordneten Öffnungen.");
 ScrollArea::vertical().id_salt("plattenwahl").max_height(220.).auto_shrink([false,true]).show(ui,|ui|{
 for t in &p.platten.teile{
 let text=format!("{} · {}",p.ebenen[t.geschoss],t.text());
 if !text.to_lowercase().contains(&q){continue}
 ui.label(text);
 let wert=t.mass(&z.einheit);
 if andere.iter().any(|a|t.kollidiert(a)){ui.colored_label(WARNUNG,"Mögliche Überschneidung mit bereits zugeordneter Platte. Quelle oder manuelles Teilaufmaß prüfen.");continue}
 let doppelt=gebunden.contains(&t.id);
 let titel=if doppelt{"Schon in derselben Einheit zugeordnet".into()}else if let Some(x)=wert{format!("{x:.3} {} für {} einsetzen",z.einheit,z.code)}else{"Menge offen".into()};
 if ui.add_enabled(!doppelt&&wert.is_some(),Button::new(titel)).clicked(){z.objektmenge(p,&t.id,true);}
 ui.separator();
 }
 });
 }
 let passt=|v:&crate::plan::Bauteil|q.is_empty()||format!("{} {}",v.label(),p.ebenen[v.geschoss]).to_lowercase().contains(&q);
 if matches!(z.einheit.as_str(),"St"|"Stk"|"Stück"|"m"|"m²"|"m³"){
 ui.label("Einzelobjekt · Stück, Achslänge, Öffnungsfläche oder Bruttovolumen der Wand. Die Auswahl ersetzt die aktuelle Mengenquelle.");
 if let Some(m)=&z.messung{ui.label(format!("{} · {} · {} {}",m.id,m.bezug.revision,m.wert.as_deref().unwrap_or("offen"),m.einheit));if ui.add_enabled(m.wert.is_some(),Button::new("Objektmenge einsetzen")).clicked(){z.aktualisieren(p,true);}}
 ScrollArea::vertical().id_salt("einzelobjekte").max_height(122.).auto_shrink([false,true]).show(ui,|ui|{
 for v in p.teile.iter().filter(|v|!gebunden.contains(&v.token)&&passt(v)&&match z.einheit.as_str(){"m²"=>matches!(v.art.as_str(),"Fenster"|"Tür"),"m³"=>v.art=="Wand","m"=>matches!(v.art.as_str(),"Wand"|"Linie"|"Tür"|"Fenster"),_=>true}).collect::<Vec<_>>(){
 if v.form.as_ref().is_some_and(|g|match z.einheit.as_str(){"m³"=>g.volumen.is_none(),"m"=>g.laenge.is_none(),_=>false}){continue}
 if ui.selectable_label(z.objekt.as_ref()==Some(&v.token),format!("{} · {}",v.label(),p.ebenen[v.geschoss])).clicked(){z.objektmenge(p,&v.token,true);}
 }
 });
 }
 if z.einheit!="m²"{return}
 ui.label("Wandachse × Höhe. Netto zieht zugehörige rechteckige Fenster und Türen ab. Auswahl ersetzt die Menge in C.");
 if !z.waende.is_empty()&&ui.checkbox(&mut z.brutto,"Brutto ohne Wandabzug übernehmen").changed(){z.aktualisieren(p,true);}
 let fehlend:Vec<_>=z.waende.iter().filter(|id|p.index(id).is_none()).cloned().collect();
 for id in fehlend{if ui.button(format!("Fehlende Wand {id} lösen")).clicked(){z.waende.remove(&id);if z.waende.is_empty(){z.regel=None;z.c.menge.clear();z.manuell=false;z.konflikt=false}else{z.aktualisieren(p,true);}}}
 if let Some(a)=&z.regel{
 for m in &a.teile{ui.label(format!("{} {} · {} · {:.3} × {:.3} m",if m.abzug{"−"}else{"+"},m.id,p.ebenen.get(m.geschoss).map(String::as_str).unwrap_or("offen"),m.breite,m.hoehe));}
 }
 if !z.waende.is_empty()&&ui.button("PLAN-Menge übernehmen").clicked(){z.aktualisieren(p,true);}
 for v in p.teile.iter().filter(|v|v.art=="Wand"&&passt(v)){
 let mut on=z.waende.contains(&v.token);
 if ui.add_enabled(!belegt.contains(&v.token)&&(on||!v.form.as_ref().is_some_and(|g|g.hoehe.is_none())),Checkbox::new(&mut on,format!("{} · {} · {:.3} × {:.3} m",p.ebenen[v.geschoss],v.token,v.laenge(),v.form.as_ref().map_or(v.hoehe,|g|g.hoehe.unwrap_or(0.))))).changed(){
 if on{z.objekt=None;z.messung=None;z.waende.insert(v.token.clone());}else{z.waende.remove(&v.token);}
 if z.waende.is_empty(){z.regel=None;z.c.menge.clear();z.manuell=false;z.konflikt=false}else{z.aktualisieren(p,true);}
 }
 }
 });
        Ok(())
    }
}
