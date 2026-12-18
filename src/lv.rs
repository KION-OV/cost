//! LV-Import mit expliziter Spaltenzuordnung. Eine Vorschau verändert das Projekt nicht.
use crate::{fach::*, plan::Plan, projekt::Angebot};
use eframe::egui::*;
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, io::Write, path::Path};

pub struct Blatt {
    datei: String,
    kopf: Vec<String>,
    daten: Vec<(usize, Vec<String>)>,
    map: [Option<usize>; 12],
    hash: String,
}
pub(crate) fn felder(line: &str, trenner: char) -> Ergebnis<Vec<String>> {
    let mut out = vec![];
    let mut s = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            if quoted && chars.peek() == Some(&'"') {
                s.push('"');
                chars.next();
            } else {
                quoted = !quoted
            }
        } else if !quoted && c == trenner {
            out.push(s.trim().to_owned());
            s.clear()
        } else {
            s.push(c)
        }
    }
    if quoted {
        return Err("Zeilenumbruch oder offenes Anführungszeichen in einem Feld.".into());
    }
    out.push(s.trim().to_owned());
    Ok(out)
}
impl Blatt {
    pub fn lesen(datei: String, text: &str) -> Ergebnis<Self> {
        let mut lines = text.trim_start_matches('\u{feff}').lines();
        let h = lines.next().ok_or("Datei ist leer.")?;
        let sep = if h.contains('\t') {
            '\t'
        } else if h.contains(';') {
            ';'
        } else {
            ','
        };
        let kopf = felder(h, sep)?;
        let map = KOPF.map(|k| kopf.iter().position(|v| v.eq_ignore_ascii_case(k)));
        let mut daten = vec![];
        for (n, line) in lines.enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let row = felder(line, sep)?;
            if row.len() != kopf.len() {
                return Err(format!("Zeile {} hat eine andere Spaltenzahl.", n + 2));
            }
            daten.push((n + 2, row));
        }
        if daten.is_empty() || daten.len() > 1000 {
            return Err("1 bis 1.000 LV-Zeilen wählen.".into());
        }
        Ok(Self {
            datei,
            kopf,
            daten,
            map,
            hash: format!("{:x}", Sha256::digest(text.as_bytes())),
        })
    }
    pub fn einlesen(&self, f: &mut Fach, p: &Plan) -> Ergebnis<()> {
        if self.map[0].is_none() {
            return Err("Positionscode zuordnen.".into());
        }
        if self.map.iter().flatten().collect::<BTreeSet<_>>().len()
            != self.map.iter().flatten().count()
        {
            return Err("Jede Spalte nur einmal zuordnen.".into());
        }
        let mut codes = BTreeSet::new();
        for (zeile, row) in &self.daten {
            let s = |i: usize| self.map[i].map(|j| row[j].clone()).unwrap_or_default();
            let code = s(0);
            if code.is_empty() || !codes.insert(code.clone()) {
                return Err(format!("Code fehlt oder ist doppelt in Zeile {zeile}."));
            }
            let b = Ansatz {
                quelle: None,
                menge: s(4),
                preis: s(5),
                stand: s(9),
                bis: s(10),
                beleg: s(11),
            };
            if !p.bezug.beispiel
                && self.datei.eq_ignore_ascii_case("kosten.csv")
                && b.beleg.starts_with("Beispiel ")
            {
                return Err("Keine Testpreise in Projektdateien übernehmen.".into());
            }
            let hash = format!(
                "{:x}",
                Sha256::digest(serde_json::to_vec(&(row, self.map)).unwrap())
            );
            if let Some(z) = f.positionen.iter_mut().find(|z| z.code == code) {
                if z.import_hash == hash || z.import_verlauf.contains(&hash) {
                    continue;
                }
                if (!s(1).is_empty() && s(1) != z.gewerk)
                    || (!s(6).is_empty() && s(6) != z.einheit)
                    || (!s(7).is_empty() && s(7) != z.preiseinheit)
                    || (!s(8).is_empty() && s(8) != z.waehrung)
                {
                    return Err(format!(
                        "{code} · Gewerk, Einheit oder Währung weichen ab. Zuordnung prüfen."
                    ));
                }
                if z.angebot.as_ref().is_some_and(|a| a.hash != hash) {
                    return Err(format!("{code} · Zuerst das offene Angebot bearbeiten."));
                }
                if (!b.menge.is_empty() && (s(6).is_empty() || s(6) != z.einheit))
                    || (!b.preis.is_empty() && (s(7).is_empty() || s(8) != "EUR"))
                {
                    return Err(format!("{code} · Vor einem Vergleich Mengen- und Preiseinheit sowie Währung zuordnen."));
                }
                z.angebot = Some(Angebot {
                    hash,
                    quelle: format!("{} · Zeile {} · {}", self.datei, zeile, self.hash),
                    ansatz: b,
                });
            } else {
                if f.buch.fixiert() {
                    return Err("Für weitere Positionen einen neuen Budgetentwurf beginnen.".into());
                }
                f.positionen.push(Position {
                    phase: self
                        .kopf
                        .iter()
                        .position(|h| h == "Phase")
                        .map(|j| row[j].clone())
                        .unwrap_or_default(),
                    datei: self.datei.clone(),
                    zeile: *zeile,
                    code,
                    gewerk: s(1),
                    name: s(2),
                    budget: s(3),
                    einheit: s(6),
                    preiseinheit: s(7),
                    waehrung: s(8),
                    b: b.clone(),
                    c: b,
                    import_hash: hash,
                    ..Default::default()
                });
            }
        }
        if f.positionen.len() > 1000 {
            return Err("Mehr als 1.000 Positionen.".into());
        }
        f.basis.get_or_insert_with(|| p.bezug.clone());
        Ok(())
    }
    pub fn zeigen(&mut self, ui: &mut Ui, f: &mut Fach, p: &Plan) -> bool {
        ui.strong(format!("{} · {} Zeilen", self.datei, self.daten.len()));
        ui.label("Neue Codes ergänzen das LV. Für bekannte Codes werden Menge und Preis zum Vergleich angeboten. Budget und B bleiben erhalten.");
        Grid::new("mapping").striped(true).show(ui, |ui| {
            for (i, key) in KOPF.iter().enumerate() {
                ui.label(*key);
                ComboBox::from_id_salt(("spalte", i))
                    .selected_text(self.map[i].map_or("offen", |j| self.kopf[j].as_str()))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.map[i], None, "offen");
                        for (j, h) in self.kopf.iter().enumerate() {
                            ui.selectable_value(
                                &mut self.map[i],
                                Some(j),
                                format!("{} · {}", j + 1, h),
                            );
                        }
                    });
                ui.label(self.map[i].map_or("", |j| self.daten[0].1[j].as_str()));
                ui.end_row();
            }
        });
        let mut fertig = false;
        if ui.button("Zuordnung bestätigen").clicked() {
            let mut neu = f.clone();
            match self.einlesen(&mut neu, p) {
                Ok(()) => {
                    *f = neu;
                    fertig = true
                }
                Err(e) => {
                    ui.colored_label(crate::design::WARNUNG, &e);
                    ui.data_mut(|d| d.insert_temp(Id::new("lv-error"), e));
                }
            }
        }
        if let Some(e) = ui.data(|d| d.get_temp::<String>(Id::new("lv-error"))) {
            ui.label(e);
        }
        fertig |= ui.button("Abbrechen").clicked();
        if fertig {
            ui.data_mut(|d| d.remove::<String>(Id::new("lv-error")));
        }
        fertig
    }
}
pub fn csv(f: &Fach, path: &Path) -> Ergebnis<()> {
    if f.positionen.is_empty()
        || !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("csv"))
    {
        return Err("LV und neuen CSV-Dateinamen wählen.".into());
    }
    let mut text = format!(
        "\u{feff}{};BudgetCent;PrognoseBCent;PrognoseCCent;Offen;Phase;Mengenbeleg;Status;Region;KalkulationCent;AuftragseffektCent;IstCent;RestbindungCent;WeitereKostenEUR;Preisreferenz;RestkostenCent;RestkostenGrund;Kalkulationsgrund;EinbehaltCent;ZahlungenCent;ZahlungOffenCent\r\n",
        KOPF.join(";")
    );
    let status = if f.summe().offen.is_empty() {
        "Entwurf netto"
    } else {
        "Vorläufig netto"
    };
    for z in &f.positionen {
        let w = z.projektwerte(&f.stichtag, &f.region);
        let mut row = vec![
            &z.code,
            &z.gewerk,
            &z.name,
            &z.budget,
            &z.c.menge,
            &z.c.preis,
            &z.einheit,
            &z.preiseinheit,
            &z.waehrung,
            &z.c.stand,
            &z.c.bis,
            &z.c.beleg,
        ]
        .into_iter()
        .cloned()
        .collect::<Vec<_>>();
        row.extend([w.budget, w.b, w.c].map(|n| n.map(|x| x.to_string()).unwrap_or_default()));
        row.extend([
            w.offen.join(" · "),
            z.phase.clone(),
            z.quelle(),
            status.into(),
            f.region.clone(),
            w.kalkuliert.map(|n| n.to_string()).unwrap_or_default(),
            w.auftragseffekt.map(|n| n.to_string()).unwrap_or_default(),
            z.bindung().map(|b| b.ist.to_string()).unwrap_or_default(),
            z.bindung().map(|b| b.rest.to_string()).unwrap_or_default(),
            z.restkosten.clone(),
            z.c.quelle.as_ref().map(|t| t.id()).unwrap_or_default(),
            w.c.zip(z.bindung().ok())
                .map(|(c, b)| (c - b.ist).to_string())
                .unwrap_or_default(),
            z.restgrund.clone(),
            z.preisgrund(),
        ]);
        row.extend(z.zahlungen()?.map(|n| n.to_string()));
        if row.iter().any(|s| {
            (s.trim_start().starts_with(['=', '+', '-', '@']) && s.parse::<i64>().is_err())
                || s.contains(['\n', '\r'])
        }) {
            return Err(format!(
                "{} · Formelzeichen am Feldanfang oder Zeilenumbruch prüfen.",
                z.code
            ));
        }
        text.push_str(
            &row.iter()
                .map(|s| format!("\"{}\"", s.replace('"', "\"\"")))
                .collect::<Vec<_>>()
                .join(";"),
        );
        text.push_str("\r\n");
    }
    let mut file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    file.write_all(text.as_bytes())
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())?;
    drop(file);
    if std::fs::read(path).map_err(|e| e.to_string())? != text.as_bytes() {
        return Err("CSV konnte nicht bestätigt werden.".into());
    }
    Ok(())
}
