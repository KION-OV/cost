use crate::{anzeige::*, design::*, fach::*, plan::Plan};
use eframe::egui::*;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Ansicht {
    pub index: usize,
    pub verlauf: bool,
    pub import: Option<(String, String)>,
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
                .position(|z| z.code == "03.02")
                .unwrap_or(0),
            ..Default::default()
        }
    }
    pub fn zeigen(&mut self, ui: &mut Ui, f: &mut Fach, p: &Plan) -> Ergebnis<()> {
        if let Some((datei, text)) = &self.import {
            band(ui, &format!("Kostenblatt prüfen · {datei}"));
            let mut probe = f.clone();
            probe.import(datei, text, p)?;
            ui.label("Die Spalten werden nach Namen zugeordnet. Budget und Prognose B bleiben nach dem Import fest.");
            ui.label(KOPF.join(" · "));
            ui.label(format!(
                "{} Positionen · {}",
                probe.positionen.len(),
                text.lines().nth(1).unwrap_or("")
            ));
            let mut fertig = false;
            ui.horizontal_wrapped(|ui| {
                if ui.button("Zuordnung bestätigen").clicked() {
                    *f = probe;
                    fertig = true
                }
                if ui.button("Abbrechen").clicked() {
                    fertig = true
                }
            });
            if fertig {
                *self = Self::neu(f)
            }
            ui.separator();
        }
        if f.positionen.is_empty() {
            ui.label("Importiere ein Kostenblatt mit Budget und Prognose B. Die Spalten dürfen in beliebiger Reihenfolge stehen.");
            ui.label(KOPF.join(" · "));
            ui.label(pruefe(p));
            return Ok(());
        }
        self.index = self.index.min(f.positionen.len() - 1);
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.verlauf, false, "Gewerke");
            ui.selectable_value(&mut self.verlauf, true, "Abweichungen");
            ui.separator();
            ui.label("Stichtag");
            ui.add(
                TextEdit::singleline(&mut f.stichtag)
                    .hint_text("JJJJ-MM-TT")
                    .desired_width(105.),
            );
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
        if self.verlauf {
            band(ui, "Vom Budget zur Prognose · netto");
            if komplett {
                for (label, n) in [
                    ("Budget", s.budget),
                    ("Bisherige Abweichung", delta(s.b, s.budget)),
                    ("Prognose B", s.b),
                    ("Mengenänderung", s.menge),
                    ("Preisänderung", s.preis),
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
                                "C zu B",
                            ]
                        } else {
                            ["Gewerk / Position", "Budget", "B", "C", "C zum Budget"]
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
                                let w = z.werte(&f.stichtag);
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
                                    [delta(w.b, w.budget), w.menge, w.preis, delta(w.c, w.b)]
                                } else {
                                    [w.budget, w.b, w.c, delta(w.c, w.budget)]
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
        let belegt: std::collections::BTreeSet<_> = f
            .positionen
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .flat_map(|(_, z)| z.waende.iter().cloned())
            .collect();
        let z = &mut f.positionen[i];
        let w = z.werte(&f.stichtag);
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
        for msg in w.offen {
            ui.colored_label(WARNUNG, msg);
        }
        Grid::new(("ansatz", i)).show(ui, |ui| {
            if feld(ui, &format!("Menge C ({})", z.einheit), &mut z.c.menge) {
                z.manuell = true
            }
            feld(
                ui,
                &format!("Preis C ({}/{})", z.waehrung, z.preiseinheit),
                &mut z.c.preis,
            );
        });
        ui.collapsing(
            format!("Preisbeleg · {} · {} bis {}", z.c.beleg, z.c.stand, z.c.bis),
            |ui| {
                Grid::new(("beleg", i)).show(ui, |ui| {
                    feld(ui, "Beleg", &mut z.c.beleg);
                    feld(ui, "Preisstand", &mut z.c.stand);
                    feld(ui, "Gültig bis", &mut z.c.bis);
                });
                ui.label(format!(
                    "B · {} · {} bis {} · {} Zeile {}",
                    z.b.beleg, z.b.stand, z.b.bis, z.datei, z.zeile
                ));
                if ui.button("Preis aus B einsetzen").clicked() {
                    z.c = Ansatz {
                        menge: z.c.menge.clone(),
                        ..z.b.clone()
                    }
                }
            },
        );
        if z.konflikt {
            ui.label(format!(
                "Korrektur {} · PLAN {}",
                z.c.menge,
                z.regel
                    .as_ref()
                    .and_then(|a| a.netto.as_deref())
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
        ui.collapsing("Mengenbeleg und Quelle wählen",|ui|{
 ui.label(format!("{} · Zeile {} · {} {}",z.datei,z.zeile,z.b.menge,z.einheit));
 if ui.button("Menge aus Kostenblatt verwenden").clicked(){z.c.menge=z.b.menge.clone();z.waende.clear();z.regel=None;z.manuell=false;z.konflikt=false;z.objekt=None}
 if p.bezug.beispiel&&z.code=="03.02"&&ui.button("HF-03 aus P27 verwenden").clicked(){let orig=Fach::neu(p);z.c.menge=orig.positionen[2].c.menge.clone();z.objekt=Some("HF-03".into());z.manuell=false}
 if z.einheit!="m²"||p.bezug.beispiel{return}
 ui.label("Netto v1 · Wandachse × Höhe abzüglich aller zugehörigen rechteckigen Fenster und Türen. Auswahl ersetzt die Menge in C.");
 if let Some(a)=&z.regel{
 for m in &a.teile{ui.label(format!("{} {} · {} · {:.3} × {:.3} m",if m.abzug{"−"}else{"+"},m.id,p.ebenen[m.geschoss],m.breite,m.hoehe));}
 }
 if !z.waende.is_empty()&&ui.button("PLAN-Menge übernehmen").clicked(){z.aktualisieren(p,true);}
 for v in p.teile.iter().filter(|v|v.art=="Wand"){
 let mut on=z.waende.contains(&v.token);
 if ui.add_enabled(!belegt.contains(&v.token),Checkbox::new(&mut on,format!("{} · {} · {:.3} × {:.3} m",p.ebenen[v.geschoss],v.token,v.laenge(),v.hoehe))).changed(){
 if on{z.waende.insert(v.token.clone());}else{z.waende.remove(&v.token);}
 if z.waende.is_empty(){z.regel=None;z.c.menge.clear();z.manuell=false;z.konflikt=false}else{z.aktualisieren(p,true);}
 }
 }
 });
        Ok(())
    }
}
