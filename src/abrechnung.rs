//! Aufmaß und Abrechnung je LV-Position und Auftrag. Alle Beträge netto in Cent.
use crate::{
    fach::*,
    kalkulation::{einheit, kennung},
    plan::{Bezug, Plan},
    projekt::{Art, Posten},
};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Typ {
    #[default]
    Aufmaß,
    Nachtrag,
    Minderung,
    Teilrechnung,
    Schlussrechnung,
    Korrektur,
    Einbehaltsabbau,
    Zahlung,
    Rückzahlung,
    Storno,
}
impl Typ {
    fn rechnung(self) -> bool {
        matches!(
            self,
            Self::Teilrechnung | Self::Schlussrechnung | Self::Korrektur
        )
    }
    fn label(self) -> String {
        match self {
            Self::Einbehaltsabbau => "Einbehalt reduziert".into(),
            Self::Zahlung => "Zahlung erhalten / geleistet".into(),
            _ => format!("{self:?}"),
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Zeile {
    ort: String,
    abzug: bool,
    faktoren: Vec<String>,
}
impl Zeile {
    fn menge(&self, u: &str) -> Ergebnis<i64> {
        if self.ort.trim().is_empty() {
            return Err("Ort oder Bauteil ergänzen.".into());
        }
        let n = self.faktoren.len();
        if n != 1
            && n != match einheit(u) {
                "m" => 2,
                "m²" => 3,
                "m³" => 4,
                _ => 1,
            }
        {
            return Err("Rechenansatz passt nicht zur Einheit.".into());
        }
        let mut wert = 1i128;
        for (i, s) in self.faktoren.iter().enumerate() {
            let x = dezimal(s, 3)
                .filter(|x| *x > 0)
                .ok_or("Positive Maße mit maximal drei Nachkommastellen eingeben.")?;
            if i == 0 && n > 1 && x % 1000 != 0 {
                return Err("Stückzahl muss ganzzahlig sein.".into());
            }
            wert = wert.checked_mul(x as i128).ok_or("Rechenansatz zu groß.")?;
        }
        let d = 1000i128.pow((n - 1) as u32);
        let q = (wert + d / 2) / d;
        if !(1..=10_000_000_000).contains(&q) {
            return Err("Menge zu groß oder unterhalb der Auflösung.".into());
        }
        Ok(if self.abzug { -(q as i64) } else { q as i64 })
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Vorgang {
    typ: Typ,
    auftrag: String,
    nr: String,
    tag: String,
    grund: String,
    quelle: String,
    zeilen: Vec<Zeile>,
    preis: String,
    wert: String,
    prozent: bool,
    bezug: String,
    plan: Option<Bezug>,
    objekt: String,
    planmenge: String,
    einheit: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Akte {
    pub entwurf: Option<Vorgang>,
    verlauf: Vec<Eintrag>,
}
impl Akte {
    pub fn leer(&self) -> bool {
        self.entwurf.is_none() && self.verlauf.is_empty()
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Eintrag {
    v: Vorgang,
    basis: String,
    stand: Saldo,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Saldo {
    #[serde(skip)]
    pub nachlauf: bool,
    pub soll: i64,
    pub ist: i64,
    pub einbehalt: i64,
    pub bezahlt: i64,
    pub schluss: bool,
    pub aufmass_milli: i64,
    pub aufmass_cent: i64,
    pub abgerechnet_milli: i64,
    differenz_cent: i64,
    zahlbetrag_cent: i64,
}
impl Saldo {
    pub fn offen(&self) -> i64 {
        self.ist - self.einbehalt - self.bezahlt
    }
    fn text(&self, u: &str) -> String {
        format!("Auftrag {} · Aufmaß {} {} = {} · abgerechnet {} {} = {} · Einbehalt {} · bezahlt {} · {} {}{}",eur(self.soll),mass(self.aufmass_milli),u,eur(self.aufmass_cent),mass(self.abgerechnet_milli),u,eur(self.ist),eur(self.einbehalt),eur(self.bezahlt),if self.offen()<0{"Überzahlung"}else{"Zahlung offen"},eur(self.offen().abs()),if self.schluss{" · Schlussstand"}else{""})
    }
}
fn eur(c: i64) -> String {
    euro(Some(c))
}
fn mass(x: i64) -> String {
    format!(
        "{}{}.{:03}",
        if x < 0 { "−" } else { "" },
        x.abs() / 1000,
        x.abs() % 1000
    )
}
#[derive(Clone, Default)]
struct Positionsteil {
    ep: Option<i64>,
    menge: i64,
    grenze: Option<i64>,
}
#[derive(Clone, Default)]
struct Konto {
    rechnungsstand: (String, String),
    saldo: Saldo,
    teile: BTreeMap<String, Positionsteil>,
    letzte_rechnung: String,
    letztes_blatt: usize,
}
impl Vorgang {
    fn menge(&self) -> Ergebnis<i64> {
        if self.zeilen.is_empty() {
            return Err("Aufmaßzeilen fehlen.".into());
        }
        self.zeilen
            .iter()
            .enumerate()
            .try_fold(0i64, |sum, (j, z)| {
                let q = z
                    .menge(&self.einheit)
                    .map_err(|e| format!("Zeile {} · {e}", j + 1))?;
                sum.checked_add(q)
                    .ok_or_else(|| "Menge außerhalb des Bereichs.".into())
            })
    }
    fn betrag(&self) -> Ergebnis<i64> {
        dezimal(&self.wert, 2)
            .filter(|v| *v > 0)
            .ok_or("Positiven Belegbetrag in EUR angeben.".into())
    }
}
impl Konto {
    fn weiter(&mut self, v: &Vorgang, index: usize) -> Ergebnis<()> {
        let s = &mut self.saldo;
        s.differenz_cent = 0;
        s.zahlbetrag_cent = 0;
        if s.schluss
            && matches!(
                v.typ,
                Typ::Nachtrag | Typ::Minderung | Typ::Schlussrechnung | Typ::Teilrechnung
            )
        {
            return Err("Schlussrechnung liegt vor. Änderungen als Korrektur erfassen.".into());
        }
        match v.typ {
            Typ::Nachtrag | Typ::Minderung => {
                if v.zeilen.is_empty() {
                    let n = v.betrag()?;
                    s.soll += if v.typ == Typ::Nachtrag { n } else { -n };
                } else {
                    let q = v.menge()?;
                    if q <= 0 {
                        return Err("Nachtragsmenge muss positiv sein.".into());
                    }
                    let ep = dezimal(&v.preis, 2).ok_or("Vertraglichen Nachtragspreis angeben.")?;
                    let n = betrag(q, ep).ok_or("Nachtragsbetrag zu hoch.")?;
                    if v.typ == Typ::Minderung {
                        s.soll -= n
                    } else {
                        s.soll += n;
                        self.teile.insert(
                            v.nr.clone(),
                            Positionsteil {
                                ep: Some(ep),
                                menge: 0,
                                grenze: Some(q),
                            },
                        );
                    }
                }
                if s.soll < 0 {
                    return Err("Minderung übersteigt den Auftrag.".into());
                }
            }
            Typ::Aufmaß => {
                let q = v.menge()?;
                if q == 0 {
                    return Err("Das Blatt verändert die Menge nicht.".into());
                }
                let t = self
                    .teile
                    .get_mut(&v.quelle)
                    .ok_or("Auftrag oder Nachtragsleistung fehlt.")?;
                let ep = dezimal(&v.preis, 2).ok_or("Vertraglichen Einheitspreis angeben.")?;
                if t.ep.is_some_and(|p| p != ep) {
                    return Err("Einheitspreis weicht von der Vertragsleistung ab. Preisänderung als Nachtrag erfassen.".into());
                }
                t.ep = Some(ep);
                t.menge += q;
                if !(0..=10_000_000_000).contains(&t.menge) {
                    return Err("Abzug größer als Leistung oder Menge zu groß.".into());
                }
                s.aufmass_milli = 0;
                s.aufmass_cent = 0;
                for x in self.teile.values() {
                    s.aufmass_milli += x.menge;
                    s.aufmass_cent +=
                        betrag(x.menge, x.ep.unwrap_or_default()).ok_or("Ergebnis zu groß.")?;
                }
                self.letztes_blatt = index;
            }
            Typ::Teilrechnung | Typ::Schlussrechnung | Typ::Korrektur => {
                if self.letztes_blatt == 0 {
                    return Err("Zuerst mindestens ein Aufmaßblatt festhalten.".into());
                }
                if v.typ == Typ::Korrektur
                    && (self.letzte_rechnung.is_empty() || v.bezug != self.letzte_rechnung)
                {
                    return Err(
                        "Korrektur muss sich auf den letzten Rechnungsstand beziehen.".into(),
                    );
                }
                let delta = s.aufmass_cent - s.ist;
                if v.typ == Typ::Teilrechnung && delta <= 0 {
                    return Err(
                        "Keine neue positive Leistung. Bei Abzügen Korrektur wählen.".into(),
                    );
                }
                if delta < 0 && v.typ != Typ::Korrektur {
                    return Err(
                        "Rücknahme von Leistungen zuerst als Korrektur dokumentieren.".into(),
                    );
                }
                let e = dezimal(&v.wert, 2).ok_or(
                    "Kumulierten Einbehalt angeben. Ohne Einbehalt ausdrücklich 0 eintragen.",
                )?;
                let einbehalt = if v.prozent {
                    if e > 10000 {
                        return Err("Einbehalt über 100 %.".into());
                    }
                    ((s.aufmass_cent as i128 * e as i128 + 5000) / 10000) as i64
                } else {
                    e
                };
                if einbehalt > s.aufmass_cent {
                    return Err("Einbehalt übersteigt die Leistung.".into());
                }
                if v.typ == Typ::Korrektur
                    && delta == 0
                    && einbehalt == s.einbehalt
                    && s.aufmass_milli == s.abgerechnet_milli
                {
                    return Err("Keine Änderung zur letzten Rechnung.".into());
                }
                s.differenz_cent = delta;
                s.zahlbetrag_cent = delta + s.einbehalt - einbehalt;
                s.ist = s.aufmass_cent;
                s.abgerechnet_milli = s.aufmass_milli;
                s.einbehalt = einbehalt;
                s.schluss |= v.typ == Typ::Schlussrechnung;
                self.rechnungsstand = (v.objekt.clone(), v.planmenge.clone());
                self.letzte_rechnung = v.nr.clone()
            }
            Typ::Einbehaltsabbau => {
                let n = v.betrag()?;
                if n > s.einbehalt {
                    return Err("Betrag übersteigt den Einbehalt.".into());
                }
                s.einbehalt -= n;
                s.zahlbetrag_cent = n;
            }
            Typ::Zahlung | Typ::Rückzahlung => {
                let n = v.betrag()?;
                if v.typ == Typ::Zahlung {
                    if n > s.offen() {
                        return Err("Betrag übersteigt den offenen Anteil nach Einbehalt.".into());
                    }
                    s.bezahlt += n;
                } else {
                    if n > s.bezahlt {
                        return Err(
                            "Rückzahlung übersteigt den dokumentierten Zahlungsstand.".into()
                        );
                    }
                    s.bezahlt -= n;
                }
            }
            Typ::Storno => return Err("Stornobezug fehlt.".into()),
        }
        Ok(())
    }
}
fn zugeordnet<'a>(z: &'a Position, nr: &str) -> Vec<&'a Posten> {
    z.posten
        .iter()
        .filter(|x| match x.art {
            Art::Eigenkosten => false,
            Art::Auftrag => x.nummer.trim() == nr,
            _ => x.auftrag.trim() == nr,
        })
        .collect()
}
impl Position {
    pub fn nach_stichtag(&self, tag: &str) -> bool {
        self.posten.iter().any(|b| b.datum.as_str() > tag)
            || self
                .abrechnung
                .verlauf
                .iter()
                .any(|e| e.v.tag.as_str() > tag)
    }
    fn konto(
        &self,
        nr: &str,
        probe: Option<&Vorgang>,
    ) -> Ergebnis<(Konto, String, Option<String>)> {
        let posten = zugeordnet(self, nr);
        let a = posten
            .iter()
            .find(|x| x.art == Art::Auftrag)
            .ok_or("Auftrag fehlt.")?;
        let mut k = Konto::default();
        let mut datum_alt = a.datum.as_str();
        let mut nummern = BTreeSet::new();
        for x in &posten {
            let n = dezimal(&x.betrag, 2).ok_or("Auftragsbetrag prüfen.")?;
            match x.art {
                Art::Auftrag | Art::Nachtrag => k.saldo.soll += n,
                Art::Minderung => k.saldo.soll -= n,
                Art::Rechnung => k.saldo.ist += n,
                Art::Gutschrift => k.saldo.ist -= n,
                _ => {}
            }
            if x.datum.as_str() > datum_alt {
                datum_alt = &x.datum
            }
            if x.art != Art::Auftrag {
                nummern.insert(x.nummer.trim());
            }
        }
        k.teile.insert(
            String::new(),
            Positionsteil {
                ep: a.angebot.as_ref().and_then(|t| dezimal(&t.preis, 2)),
                grenze: dezimal(&a.menge, 3),
                menge: 0,
            },
        );
        let mut hash = kennung(&(&self.code, einheit(&self.einheit), &self.waehrung, &posten));
        let mut stapel: Vec<(String, Konto)> = vec![];
        let mut vorher = hash.clone();
        for (j, (v, alt)) in self
            .abrechnung
            .verlauf
            .iter()
            .filter(|e| e.v.auftrag == nr)
            .map(|e| (&e.v, Some(e)))
            .chain(probe.map(|v| (v, None)))
            .enumerate()
        {
            if j >= 4096 {
                return Err("Mehr als 4096 Vorgänge je Auftrag und Position.".into());
            }
            if v.auftrag != nr
                || v.nr.trim().is_empty()
                || v.nr != v.nr.trim()
                || !nummern.insert(&v.nr)
                || !datum(&v.tag)
                || v.tag.as_str() < datum_alt
                || v.grund.trim().is_empty()
            {
                return Err("Eindeutige Belegnummer, Begründung und chronologisches Datum ab Auftrag bzw. letztem Beleg angeben.".into());
            }
            if self.waehrung != "EUR"
                || self.einheit.trim().is_empty()
                || einheit(&self.einheit) != einheit(&v.einheit)
                || einheit(&self.preiseinheit) != einheit(&v.einheit)
            {
                return Err(
                    "Abrechnung benötigt übereinstimmende LV- und Preiseinheiten in EUR.".into(),
                );
            }
            if alt.is_some_and(|e| e.basis != hash) {
                return Err("Bestehende Abrechnung bindet den Auftrag und frühere Belege. Neue Änderungen im Abrechnungsjournal erfassen.".into());
            }
            datum_alt = &v.tag;
            vorher = hash;
            if v.typ == Typ::Storno {
                let Some((id, kopie)) = stapel.pop() else {
                    return Err("Kein aktiver Vorgang zum Stornieren.".into());
                };
                if v.bezug != id {
                    return Err("Nur den letzten aktiven Vorgang stornieren.".into());
                }
                k = kopie;
            } else {
                stapel.push((v.nr.clone(), k.clone()));
                k.weiter(v, j + 1)?;
            }
            if alt.is_some_and(|e| e.stand != k.saldo) {
                return Err("Gespeicherte Abrechnung weicht vom Rechenweg ab.".into());
            }
            hash = kennung(&(&vorher, v, &k.saldo));
        }
        Ok((k, vorher, stapel.last().map(|(id, _)| id.clone())))
    }
    pub fn abrechnungen(&self) -> Ergebnis<BTreeMap<String, Saldo>> {
        let mut m = BTreeMap::new();
        for nr in self
            .abrechnung
            .verlauf
            .iter()
            .map(|x| &x.v.auftrag)
            .collect::<BTreeSet<_>>()
        {
            let mut k = self.konto(nr, None)?.0;
            k.saldo.nachlauf = k.saldo.schluss
                && (k.rechnungsstand.0 != self.quelle()
                    || dezimal(&k.rechnungsstand.1, 3)
                        != dezimal(self.planwert().unwrap_or(&self.c.menge), 3));
            m.insert(nr.clone(), k.saldo);
        }
        Ok(m)
    }
    fn vorschau(&self, v: &Vorgang, p: &Plan, tag: &str) -> Ergebnis<Eintrag> {
        if !datum(tag) || v.tag.as_str() > tag {
            return Err("Projektstichtag und Belegdatum prüfen.".into());
        }
        if v.plan.as_ref() != Some(&p.bezug)
            || v.objekt != self.quelle()
            || v.planmenge != self.planwert().unwrap_or(&self.c.menge)
        {
            return Err(
                "PLAN-Stand geändert. Aufmaß und Eingaben prüfen und Stand neu zuordnen.".into(),
            );
        }
        let (k, basis, _) = self.konto(&v.auftrag, Some(v))?;
        Ok(Eintrag {
            v: v.clone(),
            basis,
            stand: k.saldo,
        })
    }
}

impl Position {
    pub fn journal_vorhanden(&self) -> bool {
        !self.abrechnung.verlauf.is_empty()
    }
    pub fn zahlungen(&self) -> Ergebnis<[i64; 3]> {
        let mut v = [0; 3];
        for s in self.abrechnungen()?.values() {
            v[0] += s.einbehalt;
            v[1] += s.bezahlt;
            v[2] += s.offen()
        }
        Ok(v)
    }
    fn starten(&self, p: &Plan, nr: &str, typ: Typ) -> Ergebnis<Vorgang> {
        let (k, _, letzte) = self.konto(nr, None)?;
        let mut v = Vorgang {
            auftrag: nr.into(),
            typ,
            plan: Some(p.bezug.clone()),
            objekt: self.quelle(),
            planmenge: self.planwert().unwrap_or(&self.c.menge).into(),
            einheit: self.einheit.clone(),
            ..Default::default()
        };
        if typ == Typ::Storno {
            v.bezug = letzte.ok_or("Nichts zu stornieren.")?
        }
        if typ == Typ::Korrektur {
            v.bezug = k.letzte_rechnung
        }
        if typ == Typ::Aufmaß {
            v.preis = k.teile[""]
                .ep
                .map(crate::kalkulation::geld)
                .unwrap_or_default()
        }
        Ok(v)
    }
    fn festhalten(&mut self, v: Vorgang, p: &Plan, tag: &str) -> Ergebnis<()> {
        let eintrag = self.vorschau(&v, p, tag)?;
        self.abrechnung.verlauf.push(eintrag);
        if let Err(e) = self.bindung() {
            self.abrechnung.verlauf.pop();
            return Err(e);
        }
        self.abrechnung.entwurf = None;
        Ok(())
    }
    pub fn journaltext(&self) -> Vec<String> {
        let mut out = vec![];
        if self.journal_vorhanden() {
            out.push("Aufmaß je Zeile auf 0,001 gerundet. Je Vertragsleistung kumulierte Menge × Einheitspreis kaufmännisch auf Cent. Abzüglich bisher abgerechneter Leistung.".into());
        }
        for e in &self.abrechnung.verlauf {
            let v = &e.v;
            out.push(format!(
                "Auftrag {} · {} {} · {} · {} · Bezug {} · {}",
                v.auftrag,
                v.typ.label(),
                v.nr,
                v.tag,
                v.grund,
                v.bezug,
                v.plan
                    .as_ref()
                    .map(|b| b.revision.as_str())
                    .unwrap_or("offen")
            ));
            if !v.zeilen.is_empty() {
                out.push(format!(
                    "{} · Mengenstand {} {} · {} · Preis {} EUR/{}",
                    v.objekt,
                    v.planmenge,
                    v.einheit,
                    if v.quelle.is_empty() {
                        "Hauptleistung"
                    } else {
                        &v.quelle
                    },
                    v.preis,
                    v.einheit
                ));
                for z in &v.zeilen {
                    out.push(format!(
                        "{} · {}{} = {} {}",
                        z.ort,
                        if z.abzug { "− " } else { "" },
                        z.faktoren.join(" × "),
                        z.menge(&v.einheit)
                            .map(mass)
                            .unwrap_or_else(|_| "offen".into()),
                        v.einheit
                    ))
                }
            }
            if !v.zeilen.is_empty() {
                if let Ok(q) = v.menge() {
                    out.push(format!("Blattsumme {} {}", mass(q), v.einheit))
                }
            }
            if v.typ.rechnung() {
                out.push(format!("Leistungsdifferenz {} · kumulierter Einbehalt {} {} · Änderung nach Einbehalt {}",eur(e.stand.differenz_cent),v.wert,if v.prozent{"%"}else{"EUR"},eur(e.stand.zahlbetrag_cent)))
            } else if !v.wert.is_empty() {
                out.push(format!("Belegbetrag {} EUR", v.wert))
            }
            out.push(e.stand.text(&v.einheit));
        }
        out
    }
}
fn feld(ui: &mut Ui, name: &str, text: &mut String) {
    ui.label(name);
    ui.add(
        TextEdit::singleline(text)
            .desired_width(200.)
            .char_limit(260),
    );
    ui.end_row();
}
fn zeilen(ui: &mut Ui, v: &mut Vorgang) {
    let dim = match einheit(&v.einheit) {
        "m" => 1,
        "m²" => 2,
        "m³" => 3,
        _ => 0,
    };
    ui.horizontal_wrapped(|ui| {
        if ui.button("+ Direktmenge").clicked() {
            v.zeilen.push(Zeile {
                faktoren: vec![String::new()],
                ..Default::default()
            })
        }
        if dim > 0 && ui.button("+ Maße multiplizieren").clicked() {
            let mut f = vec![String::new(); dim + 1];
            f[0] = "1".into();
            v.zeilen.push(Zeile {
                faktoren: f,
                ..Default::default()
            });
        }
    });
    let mut weg = None;
    for (j, x) in v.zeilen.iter_mut().enumerate() {
        ui.push_id(("mass", j), |ui| {
            Grid::new("faktoren").show(ui, |ui| {
                feld(ui, "Ort / Bauteil", &mut x.ort);
                let direkt = x.faktoren.len() == 1;
                for (i, q) in x.faktoren.iter_mut().enumerate() {
                    feld(
                        ui,
                        if direkt {
                            &v.einheit
                        } else {
                            ["Anzahl", "Länge (m)", "Breite (m)", "Höhe (m)"]
                                .get(i)
                                .copied()
                                .unwrap_or("Maß")
                        },
                        q,
                    );
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut x.abzug, "Abziehen");
                if let Ok(q) = x.menge(&v.einheit) {
                    ui.label(format!("{} {}", mass(q), v.einheit));
                }
                if ui.small_button("Zeile entfernen").clicked() {
                    weg = Some(j)
                }
            });
        });
    }
    if let Some(j) = weg {
        v.zeilen.remove(j);
    }
    if let Ok(q) = v.menge() {
        ui.strong(format!("Blattsumme {} {}", mass(q), v.einheit));
    }
}
fn eingabe(ui: &mut Ui, z: &Position, v: &mut Vorgang, p: &Plan, k: &Konto) {
    ui.strong(format!(
        "{} · Auftrag {} · {}",
        z.code,
        v.auftrag,
        v.typ.label()
    ));
    if !v.bezug.is_empty() {
        ui.label(format!("Bezug {}", v.bezug));
    }
    if v.plan.as_ref() != Some(&p.bezug)
        || v.objekt != z.quelle()
        || v.planmenge != z.planwert().unwrap_or(&z.c.menge)
    {
        ui.colored_label(
            crate::design::WARNUNG,
            format!(
                "Mengenstand geändert. Bisher {} {}, jetzt {} {}. Blatt prüfen.",
                v.planmenge,
                v.einheit,
                z.planwert().unwrap_or(&z.c.menge),
                z.einheit
            ),
        );
        if ui
            .button("Bezug aktualisieren · Eingaben behalten")
            .clicked()
        {
            v.plan = Some(p.bezug.clone());
            v.objekt = z.quelle();
            v.planmenge = z.planwert().unwrap_or(&z.c.menge).into();
        }
    }
    Grid::new("belegkopf").show(ui, |ui| {
        feld(ui, "Belegnummer", &mut v.nr);
        feld(ui, "Datum JJJJ-MM-TT", &mut v.tag);
        feld(ui, "Begründung / Beleg", &mut v.grund);
    });
    let nachtrag = matches!(v.typ, Typ::Nachtrag | Typ::Minderung);
    if v.typ == Typ::Aufmaß {
        ui.horizontal_wrapped(|ui| {
            for (nr, t) in &k.teile {
                if ui
                    .selectable_label(
                        v.quelle == *nr,
                        if nr.is_empty() {
                            "Hauptleistung".into()
                        } else {
                            format!("Nachtrag {nr}")
                        },
                    )
                    .clicked()
                {
                    v.quelle = nr.clone();
                    v.preis = t.ep.map(crate::kalkulation::geld).unwrap_or_default()
                }
            }
        });
        if let Some(t) = k.teile.get(&v.quelle) {
            ui.label(format!(
                "Bisher {} {} · Vertrag {}",
                mass(t.menge),
                v.einheit,
                t.grenze.map(mass).unwrap_or("Menge offen".into())
            ));
        }
        if let Some(q) = z.planwert().and_then(|s| dezimal(s, 3)).filter(|_| {
            !z.konflikt
                && z.posten.iter().filter(|x| x.art == Art::Auftrag).count() == 1
                && v.quelle.is_empty()
        }) {
            let delta = q - k.saldo.aufmass_milli;
            if delta != 0
                && v.zeilen.is_empty()
                && ui
                    .button(format!(
                        "Differenz zum PLAN-Stand ansetzen · {} {}",
                        mass(delta),
                        v.einheit
                    ))
                    .clicked()
            {
                v.zeilen.push(Zeile {
                    ort: z.quelle(),
                    faktoren: vec![mass(delta.abs())],
                    abzug: delta < 0,
                })
            }
        }
    }
    if nachtrag || v.typ == Typ::Aufmaß {
        zeilen(ui, v);
        if !nachtrag || !v.zeilen.is_empty() {
            v.wert.clear();
            Grid::new("ep").show(ui, |ui| {
                feld(
                    ui,
                    &format!("Vertragspreis EUR/{}", v.einheit),
                    &mut v.preis,
                );
            });
            if v.typ == Typ::Aufmaß && ui.button("Preis aus C zur Prüfung einsetzen").clicked() {
                v.preis = z.c.preis.clone()
            }
        } else {
            ui.label("Pauschaler Nachtrag oder Minderung in EUR. Für eine Mengenleistung oben Zeilen hinzufügen.");
            Grid::new("pauschal").show(ui, |ui| {
                feld(ui, "Nettobetrag", &mut v.wert);
            });
        }
    } else if v.typ.rechnung() {
        ui.label(format!(
            "Kumulierte Leistung {} − bisher {} = {}",
            eur(k.saldo.aufmass_cent),
            eur(k.saldo.ist),
            eur(k.saldo.aufmass_cent - k.saldo.ist)
        ));
        if ui
            .checkbox(&mut v.prozent, "Kumulierten Einbehalt in Prozent angeben")
            .changed()
        {
            v.wert.clear()
        }
        Grid::new("einbehalt").show(ui, |ui| {
            feld(
                ui,
                if v.prozent {
                    "Einbehalt %"
                } else {
                    "Einbehalt EUR"
                },
                &mut v.wert,
            );
        });
    } else if v.typ != Typ::Storno {
        Grid::new("betrag").show(ui, |ui| {
            feld(ui, "Betrag netto EUR", &mut v.wert);
        });
    }
}
pub fn zeigen(ui: &mut Ui, f: &mut Fach, i: usize, p: &Plan) {
    let z = &mut f.positionen[i];
    let tag = &f.stichtag;
    let mut log = None;
    CollapsingHeader::new(format!("Bauabrechnung · {} Vorgänge{}",z.abrechnung.verlauf.len(),if z.abrechnung.entwurf.is_some(){" · Entwurf offen"}else{""})).id_salt(("abrechnen",&z.code)).show(ui,|ui|{
 ui.label("EUR netto je LV-Position. Nur dokumentieren. Keine Freigabe, Buchung oder Zahlung. Rechnung erfasst den gesamten bisherigen Leistungsstand. Einbehalt und Zahlungen ändern das Ist nicht.");
 ui.label("Maße auf 0,001 je Zeile, anschließend je Vertragsleistung die kumulierte Menge × Preis auf Cent runden.");
 let mut start=None;
 if let Ok(m)=z.abrechnungen(){
 let q=m.values().map(|s|s.aufmass_milli).sum::<i64>();
 if !m.is_empty(){
 ui.label(format!("Alle Aufträge · {} {} erfasst · Mengenbeleg {}",mass(q),z.einheit,z.quelle()));
 if let Some(q0)=dezimal(&z.c.menge,3){ui.label(format!("Restmenge zu C {} {}",mass(q0-q),z.einheit));if q>q0{ui.colored_label(crate::design::WARNUNG,"Aufmaß über LV-Menge. Mehrmenge und doppelte Zuordnungen prüfen.");}}
 }
 }
 for a in z.posten.iter().filter(|x|x.art==Art::Auftrag){
 let nr=a.nummer.trim();
 ui.strong(format!("{} · {} · {} {}",nr,a.firma,z.c.menge,z.einheit));
 match z.konto(nr,None){
 Err(e)=>{ui.colored_label(crate::design::WARNUNG,e);},
 Ok((k,_,letzte))=>{
 ui.label(k.saldo.text(&z.einheit));
 if let Some(q)=z.planwert().and_then(|s|dezimal(s,3)){
 ui.label(format!("PLAN {} {} · Differenz zum Aufmaß dieses Auftrags {} {}",mass(q),z.einheit,mass(q-k.saldo.aufmass_milli),z.einheit));
 }
 if z.abrechnung.entwurf.is_none(){
 ui.horizontal_wrapped(|ui|{
 for typ in [Typ::Aufmaß,Typ::Nachtrag,Typ::Minderung,Typ::Teilrechnung,Typ::Schlussrechnung,Typ::Korrektur,Typ::Einbehaltsabbau,Typ::Zahlung,Typ::Rückzahlung,Typ::Storno]{
 let sichtbar=match typ{Typ::Storno=>letzte.is_some(),Typ::Korrektur=>!k.letzte_rechnung.is_empty(),Typ::Einbehaltsabbau=>k.saldo.einbehalt>0,Typ::Zahlung=>k.saldo.offen()>0,Typ::Rückzahlung=>k.saldo.bezahlt>0,Typ::Aufmaß=>true,_=>!k.saldo.schluss};
 if sichtbar&&ui.button(typ.label()).clicked(){start=Some((nr.to_owned(),typ))}
 }
 });
 }
 }
 }
 }
 if !z.posten.iter().any(|a|a.art==Art::Auftrag){ui.label("Zuerst einen Auftrag zu dieser LV-Position erfassen.");}
 if let Some((nr,typ))=start{match z.starten(p,&nr,typ){Ok(v)=>z.abrechnung.entwurf=Some(v),Err(e)=>{ui.label(e);}}}
 if let Some(mut v)=z.abrechnung.entwurf.take(){
 let mut behalten=true;
 if let Ok((k,_,_))=z.konto(&v.auftrag,None){
 eingabe(ui,z,&mut v,p,&k);
 match z.vorschau(&v,p,tag){
 Err(e)=>{ui.colored_label(crate::design::WARNUNG,e);},
 Ok(e)=>{
 ui.label(format!("Vorschau · {}",e.stand.text(&z.einheit)));
 if v.typ.rechnung(){ui.strong(format!("Änderung Ist {} · nach Einbehalt {}",eur(e.stand.differenz_cent),eur(e.stand.zahlbetrag_cent)));}
 if e.stand.aufmass_cent>e.stand.soll{ui.colored_label(crate::design::WARNUNG,"Aufmaß über Auftragssumme. Nachtrag prüfen.");}
 if ui.button("Geprüften Vorgang festhalten").clicked(){
 match p.aktuell().and_then(|_|z.festhalten(v.clone(),p,tag)){
 Ok(())=>{log=Some(format!("{} · {} {} · {}",z.code,v.typ.label(),v.nr,v.grund));behalten=false},
 Err(e)=>{ui.colored_label(crate::design::WARNUNG,e);}
 }
 }
 }
 }
 }else{ui.label("Auftrag fehlt. Entwurf prüfen.");}
 if behalten&&!ui.button("Belegentwurf verwerfen").clicked(){z.abrechnung.entwurf=Some(v)}
 }
 if z.journal_vorhanden(){ui.collapsing("Prüfverlauf mit Rechenansätzen",|ui|{for line in z.journaltext(){ui.label(line);}});}
 });
    if let Some(l) = log {
        f.buch.protokoll.push(l)
    }
}

#[derive(Default, Serialize)]
pub struct Summe {
    auftrag: String,
    firma: String,
    nr: String,
    tag: String,
    art: String,
    positionen: Vec<String>,
    leistung_cent: i64,
    zahlbetrag_cent: i64,
}
impl Summe {
    pub fn text(&self) -> String {
        format!("{} · Auftrag {} · {} {} vom {} · LV {} · Leistungsdifferenz {} · Änderung nach Einbehalt {}",self.firma,self.auftrag,self.art,self.nr,self.tag,self.positionen.join(", "),eur(self.leistung_cent),eur(self.zahlbetrag_cent))
    }
}
impl Position {
    pub fn journal_pruefen(&self, p: &Plan) -> Ergebnis<()> {
        for e in &self.abrechnung.verlauf {
            if e.v.plan.as_ref().is_none_or(|b| {
                b.projekt_id != p.bezug.projekt_id || b.beispiel != p.bezug.beispiel
            }) {
                return Err("Abrechnungsbeleg gehört zu einem anderen Projekt.".into());
            }
        }
        Ok(())
    }
}
impl Fach {
    pub fn rechnungssummen(&self) -> Ergebnis<Vec<Summe>> {
        let mut alle = BTreeMap::new();
        for z in &self.positionen {
            let storniert = z
                .abrechnung
                .verlauf
                .iter()
                .filter(|e| e.v.typ == Typ::Storno)
                .map(|e| (&e.v.auftrag, &e.v.bezug))
                .collect::<BTreeSet<_>>();
            for e in &z.abrechnung.verlauf {
                let v = &e.v;
                if !v.typ.rechnung() || storniert.contains(&(&v.auftrag, &v.nr)) {
                    continue;
                }
                let a = z
                    .posten
                    .iter()
                    .find(|x| x.art == Art::Auftrag && x.nummer.trim() == v.auftrag)
                    .ok_or("Auftrag fehlt.")?;
                let key = (a.firma.trim(), v.auftrag.as_str(), v.nr.as_str());
                let sum = alle.entry(key).or_insert_with(|| Summe {
                    auftrag: v.auftrag.clone(),
                    firma: a.firma.clone(),
                    nr: v.nr.clone(),
                    tag: v.tag.clone(),
                    art: v.typ.label(),
                    ..Default::default()
                });
                if sum.tag != v.tag || sum.art != v.typ.label() {
                    return Err(format!(
                        "{} · Rechnungsdatum oder Art widersprechen sich zwischen Positionen.",
                        v.nr
                    ));
                }
                sum.positionen.push(z.code.clone());
                sum.leistung_cent += e.stand.differenz_cent;
                sum.zahlbetrag_cent += e.stand.zahlbetrag_cent;
            }
        }
        Ok(alle.into_values().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{austausch, entwurf};
    fn haus() -> (Plan, Fach) {
        let p = Plan::lokal("Wohnbau".into(), "L-24".into());
        let mut f = Fach {
            stichtag: "2026-10-31".into(),
            ..Default::default()
        };
        f.import("LV.csv","Code;Gewerk;Position;Budget;MengeB;PreisB;Einheit;Preiseinheit;Waehrung;Preisstand;GueltigBis;Beleg\nD;Dach;Decke;120;10;12;m²;m²;EUR;2026-01-01;2026-12-31;K",&p).unwrap();
        f.positionen[0].posten.push(Posten {
            art: Art::Auftrag,
            nummer: "V1".into(),
            datum: "2026-01-01".into(),
            firma: "Prüfbetrieb".into(),
            betrag: "120".into(),
            ..Default::default()
        });
        (p, f)
    }
    fn schritt(p: &Plan, z: &mut Position, typ: Typ, nr: &str, wert: &str) -> Ergebnis<()> {
        let mut v = z.starten(p, "V1", typ)?;
        v.nr = nr.into();
        v.grund = "Leistung geprüft".into();
        v.tag = "2026-02-01".into();
        if typ == Typ::Aufmaß {
            v.preis = "12".into();
            v.zeilen.push(Zeile {
                ort: "Feld A".into(),
                abzug: wert.starts_with('-'),
                faktoren: wert
                    .trim_start_matches('-')
                    .split('*')
                    .map(str::to_string)
                    .collect(),
            });
        } else {
            v.wert = wert.into();
            v.prozent = typ == Typ::Teilrechnung;
        }
        z.festhalten(v, p, "2026-10-31")
    }
    #[test]
    fn abschlag_korrektur_und_schluss() {
        use Typ::*;
        let (p, mut f) = haus();
        let z = &mut f.positionen[0];
        schritt(&p, z, Aufmaß, "M1", "2*1.333*1.5").unwrap();
        schritt(&p, z, Teilrechnung, "T1", "5").unwrap();
        assert_eq!(z.zahlungen().unwrap(), [240, 0, 4559]);
        assert!(schritt(&p, z, Zahlung, "Z1", "45.60").is_err());
        schritt(&p, z, Zahlung, "Z1", "45.59").unwrap();
        schritt(&p, z, Nachtrag, "N", "20").unwrap();
        schritt(&p, z, Aufmaß, "M2", "5.001").unwrap();
        schritt(&p, z, Teilrechnung, "T2", "5").unwrap();
        assert_eq!(z.bindung().unwrap().ist, 10800);
        assert_eq!(z.bindung().unwrap().rest, 3200);
        assert_eq!(
            z.abrechnung.verlauf.last().unwrap().stand.differenz_cent,
            6001
        );
        assert!(schritt(&p, z, Aufmaß, "M1", "1").is_err());
        schritt(&p, z, Aufmaß, "M3", "-1").unwrap();
        schritt(&p, z, Korrektur, "K1", "4.80").unwrap();
        schritt(&p, z, Schlussrechnung, "S1", "4.80").unwrap();
        assert_eq!(z.zahlungen().unwrap(), [480, 4559, 4561]);
        assert_eq!(z.bindung().unwrap().rest, 0);
        schritt(&p, z, Einbehaltsabbau, "E", "4.80").unwrap();
        schritt(&p, z, Zahlung, "Z2", "50.41").unwrap();
        assert_eq!(z.zahlungen().unwrap(), [0, 9600, 0]);
        schritt(&p, z, Storno, "ST", "").unwrap();
        assert_eq!(z.zahlungen().unwrap(), [0, 4559, 5041]);
        assert!(schritt(&p, z, Teilrechnung, "T3", "0").is_err());
        assert_eq!(f.summe().c, Some(9600));
        assert_eq!(
            f.rechnungssummen()
                .unwrap()
                .iter()
                .map(|s| s.leistung_cent)
                .sum::<i64>(),
            9600
        );
        let file =
            std::env::temp_dir().join(format!("cost-abrechnung-{}.json", std::process::id()));
        entwurf::speichern(
            &file,
            &p,
            &entwurf::Stand {
                fach: f.clone(),
                ..Default::default()
            },
        )
        .unwrap();
        let mut neu = entwurf::lesen(&file, &p).unwrap().fach;
        std::fs::remove_file(file).unwrap();
        assert_eq!(neu, f);
        assert!(austausch::bericht(&p, &neu).unwrap().contains("Feld A"));
        neu.positionen[0].posten[0].betrag = "200".into();
        assert!(neu.validieren(&p).is_err());
    }
    #[test]
    fn eingabe_mit_maus_und_tastatur() {
        let (p, mut f) = haus();
        let ctx = Context::default();
        ctx.style_mut(|s| s.animation_time = 0.);
        let mut frame = |events: Vec<Event>| {
            let mut texte = vec![];
            let output = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1100., 900.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| {
                        zeigen(ui, &mut f, 0, &p);
                    });
                },
            );
            for shape in output.shapes {
                if let eframe::egui::Shape::Text(t) = shape.shape {
                    texte.push((t.galley.text().to_owned(), t.pos + t.galley.size() * 0.5))
                }
            }
            texte
        };
        let mut click = |label: &str, wert: &str| {
            let _ = frame(vec![]);
            let text = frame(vec![]);
            let mut pos = text
                .iter()
                .find(|(t, _)| t.starts_with(label))
                .unwrap_or_else(|| panic!("{label} fehlt in {text:?}"))
                .1;
            if !wert.is_empty() {
                pos.x = text
                    .iter()
                    .find(|(t, p)| t.is_empty() && (p.y - pos.y).abs() < 2.)
                    .expect("Eingabefeld")
                    .1
                    .x
                    + 6.;
            }
            frame(vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ]);
            }
            if !wert.is_empty() {
                assert!(
                    ctx.wants_keyboard_input(),
                    "Feld {label} ohne Fokus bei {pos:?}"
                );
                frame(vec![Event::Text(wert.into())]);
                assert!(
                    frame(vec![]).iter().any(|(t, _)| t == wert),
                    "Feld {label} blieb leer"
                );
            }
        };
        click("Bauabrechnung", "");
        click("Aufmaß", "");
        click("Belegnummer", "BL-100");
        click("Datum JJJJ", "2026-04-04");
        click("Begründung /", "Handaufmaß");
        click("+ Direktmenge", "");
        click("Ort /", "Dach A");
        click("m²", "2.555");
        click("Vertragspreis", "12");
        click("Geprüften Vorgang", "");
        assert_eq!(
            f.positionen[0].abrechnungen().unwrap()["V1"].aufmass_cent,
            3066
        );
    }
}
