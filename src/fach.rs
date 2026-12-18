//! Mengen in Tausendsteln, Geld in Cent. Erst die Position runden, dann summieren.
use crate::{
    anzeige::zahl,
    plan::{Bezug, Plan},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
pub type Ergebnis<T> = Result<T, String>;
#[cfg(test)]
pub const MUSTER: &str = include_str!("../beispiele/kosten.csv");
pub const KOPF: [&str; 12] = [
    "Code",
    "Gewerk",
    "Position",
    "Budget",
    "MengeB",
    "PreisB",
    "Einheit",
    "Preiseinheit",
    "Waehrung",
    "Preisstand",
    "GueltigBis",
    "Beleg",
];
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct Ansatz {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quelle: Option<crate::kalkulation::Tarif>,
    pub menge: String,
    pub preis: String,
    pub stand: String,
    pub bis: String,
    pub beleg: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Mass {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<String>,
    pub id: String,
    pub wand: Option<String>,
    pub geschoss: usize,
    pub breite: f64,
    pub hoehe: f64,
    pub abzug: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Aufmass {
    pub quelle: Bezug,
    pub teile: Vec<Mass>,
    pub brutto: f64,
    pub abzug: f64,
    pub netto: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Position {
    #[serde(skip_serializing_if = "crate::abrechnung::Akte::leer")]
    pub abrechnung: crate::abrechnung::Akte,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub varianten: Vec<crate::einheitspreis::Variante>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub preisstaende: Vec<crate::einheitspreis::Version>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub restgrund: String,
    pub offerten: Vec<crate::kalkulation::Tarif>,
    pub restkosten: String,
    pub import_verlauf: Vec<String>,
    pub messung: Option<Messung>,
    pub phase: String,
    pub brutto: bool,
    pub mengenbeleg: String,
    pub preisfix: bool,
    pub angebot: Option<crate::projekt::Angebot>,
    pub posten: Vec<crate::projekt::Posten>,
    pub import_hash: String,
    pub datei: String,
    pub zeile: usize,
    pub code: String,
    pub gewerk: String,
    pub name: String,
    pub budget: String,
    pub einheit: String,
    pub preiseinheit: String,
    pub waehrung: String,
    pub b: Ansatz,
    pub c: Ansatz,
    pub waende: BTreeSet<String>,
    pub regel: Option<Aufmass>,
    pub manuell: bool,
    pub konflikt: bool,
    pub objekt: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Fach {
    #[serde(default)]
    pub region: String,
    #[serde(default)]
    pub wechsel: Vec<crate::kalkulation::Wechsel>,
    #[serde(default)]
    pub buch: crate::projekt::Buch,
    pub positionen: Vec<Position>,
    pub stichtag: String,
    pub basis: Option<Bezug>,
    pub auftrag: Option<crate::transfer::Auftrag>,
    pub uebernommen: bool,
    pub erledigt: std::collections::BTreeMap<String, String>,
}
#[derive(Default, Debug, Serialize, PartialEq)]
pub struct Werte {
    pub kalkuliert: Option<i64>,
    pub auftragseffekt: Option<i64>,
    pub budget: Option<i64>,
    pub b: Option<i64>,
    pub c: Option<i64>,
    pub menge: Option<i64>,
    pub preis: Option<i64>,
    pub offen: Vec<String>,
}
pub fn euro(x: Option<i64>) -> String {
    x.map_or("offen".into(), |n| {
        format!(
            "{} €",
            zahl(n as f64 / 100., if n % 100 == 0 { 0 } else { 2 })
        )
    })
}
pub fn dezimal(s: &str, n: usize) -> Option<i64> {
    let s = s.trim();
    let (a, b) = s.split_once([',', '.']).unwrap_or((s, ""));
    if a.is_empty() || b.len() > n || !a.bytes().chain(b.bytes()).all(|v| v.is_ascii_digit()) {
        return None;
    }
    format!("{a}{b:0<n$}")
        .parse::<i64>()
        .ok()
        .filter(|v| *v <= 10_000_000_000)
}
pub fn datum(s: &str) -> bool {
    if !s.is_ascii() || s.len() != 10 || &s[4..5] != "-" || &s[7..8] != "-" {
        return false;
    }
    let num = |s: &str| s.parse::<u32>().unwrap_or(0);
    let (y, m, d) = (num(&s[..4]), num(&s[5..7]), num(&s[8..]));
    let feb = if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) {
        29
    } else {
        28
    };
    y >= 1000
        && m > 0
        && m <= 12
        && d > 0
        && d <= [0, 31, feb, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][m as usize]
}
pub fn betrag(q: i64, r: i64) -> Option<i64> {
    let n = (q as i128 * r as i128 + 500) / 1000;
    (n <= 1_000_000_000_000).then_some(n as i64)
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Messung {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platte: Option<crate::platten::Platte>,
    pub bezug: Bezug,
    pub id: String,
    pub art: String,
    pub geschoss: usize,
    pub einheit: String,
    pub wert: Option<String>,
}
impl Messung {
    fn lesen(p: &Plan, id: &str, einheit: &str) -> Self {
        let mut m = Self {
            bezug: p.bezug.clone(),
            id: id.into(),
            art: String::new(),
            geschoss: 0,
            einheit: einheit.into(),
            wert: None,
            platte: None,
            form: None,
        };
        if let Some(t) = p.platte(id) {
            m.art = t.art.clone();
            m.geschoss = t.geschoss;
            m.wert = t.mass(einheit).map(|v| format!("{v:.3}"));
            m.platte = Some(t.clone());
        } else if let Some(i) = p.index(id) {
            let v = &p.teile[i];
            m.form = v.form.as_ref().map(|g| g.pruefwert.clone());
            m.art = v
                .form
                .as_ref()
                .map_or_else(|| v.art.clone(), |g| g.hinweis.clone());
            m.geschoss = v.geschoss;
            let x = match einheit {
                "Stk" | "St" | "Stück" => 1.,
                "m" if matches!(v.art.as_str(), "Wand" | "Linie" | "Fenster" | "Tür") => {
                    v.laenge()
                }
                "m²" if matches!(v.art.as_str(), "Fenster" | "Tür") && v.hoehe > 0. => {
                    v.laenge() * v.hoehe
                }
                "m³" if v.art == "Wand" && v.hoehe > 0. && v.dicke > 0. => v
                    .form
                    .as_ref()
                    .map_or(v.laenge() * v.hoehe * v.dicke, |g| g.volumen.unwrap_or(0.)),
                _ => 0.,
            };
            if x > 0. {
                m.wert = Some(format!("{x:.3}"))
            }
        }
        m
    }
}
impl Position {
    pub fn objektmenge(&mut self, p: &Plan, id: &str, wahl: bool) -> bool {
        let mut neu = Messung::lesen(p, id, &self.einheit);
        if !wahl {
            if let Some(alt) = &self.messung {
                neu.bezug = alt.bezug.clone();
                if let (Some(v), Some(a)) = (&mut neu.platte, &alt.platte) {
                    if a.grenzen.is_none() {
                        v.grenzen = None
                    }
                }
                if *alt == neu {
                    return false;
                }
                neu.bezug = p.bezug.clone();
                // Lage, Höhen und neu sortierte Geschosse im Beleg fortführen, ohne Korrekturen zu verlieren.
                if let (Some(a), Some(b)) = (&alt.platte, &neu.platte) {
                    if a.ebene == b.ebene
                        && a.slot.split('/').next() == b.slot.split('/').next()
                        && a.kontur == b.kontur
                        && a.loch == b.loch
                        && alt.einheit == neu.einheit
                        && alt.wert == neu.wert
                        && (crate::kalkulation::einheit(&self.einheit) != "m³"
                            || a.dicke == b.dicke)
                    {
                        self.messung = Some(neu);
                        return false;
                    }
                }
            }
        }
        let versetzt = !wahl
            && self
                .messung
                .as_ref()
                .and_then(|m| m.platte.as_ref())
                .zip(neu.platte.as_ref())
                .is_some_and(|(a, b)| {
                    a.ebene != b.ebene || a.slot.split('/').next() != b.slot.split('/').next()
                });
        if (self.manuell || versetzt || self.konflikt) && !wahl {
            self.manuell = true;
            self.konflikt = true
        } else {
            self.manuell = false;
            self.konflikt = false;
            self.mengenbeleg.clear();
            self.c.menge = neu.wert.clone().unwrap_or_default()
        }
        if neu.platte.is_some() {
            self.brutto = false;
        }
        self.objekt = Some(id.into());
        self.messung = Some(neu);
        self.regel = None;
        self.waende.clear();
        true
    }
    pub fn loesen(&mut self) {
        self.objekt = None;
        self.messung = None;
        self.waende.clear();
        self.regel = None;
        self.manuell = false;
        self.konflikt = false;
        self.mengenbeleg.clear();
        self.c.menge = self.b.menge.clone();
    }
}
impl Position {
    pub fn projektwerte(&self, tag: &str, region: &str) -> Werte {
        let mut w = self.werte(tag);
        if let Some(t) = &self.c.quelle {
            if t.region != region || !t.angebotsbasis_passt(self) || self.eigenpreis_fremd() {
                w.c = None;
                w.preis = None;
                w.kalkuliert = None;
                w.auftragseffekt = None;
                w.offen.push(
                    "Preisregion, Leistung oder Angebotsbasis geändert. Preis neu prüfen.".into(),
                );
            }
        }
        w
    }
    pub fn werte(&self, tag: &str) -> Werte {
        let mut w = Werte::default();
        if self.name.trim().is_empty()
            || self.gewerk.trim().is_empty()
            || self.code.trim().is_empty()
        {
            w.offen.push("Positionsdaten fehlen".into())
        }
        if self.angebot.is_some() {
            w.offen.push("Neues Blatt prüfen".into())
        }
        let bindung = self.bindung();
        let mut nachlauf = false;
        if self.abrechnung.entwurf.is_some() {
            w.offen.push("Abrechnungsentwurf prüfen.".into())
        }
        if self.journal_vorhanden() {
            if let Ok(m) = self.abrechnungen() {
                for (nr, s) in m {
                    if s.nachlauf && self.restkosten.trim().is_empty() {
                        nachlauf = true;
                        w.offen.push(format!("Auftrag {nr} · Mengenbezug nach Schlussrechnung geändert. Weitere Restkosten oder ausdrücklich 0 mit Begründung angeben."))
                    }
                    if s.schluss
                        && (s.aufmass_cent != s.ist || s.aufmass_milli != s.abgerechnet_milli)
                    {
                        w.offen.push(format!(
                            "Auftrag {nr} · Aufmaß nach Schlussstand korrigieren."
                        ))
                    }
                    if s.offen() < 0 {
                        w.offen.push(format!("Auftrag {nr} · Überzahlung prüfen."))
                    }
                }
            }
        }
        if let Err(e) = &bindung {
            w.offen.push(e.clone())
        }
        if !self.c.quelle_passt()
            || self.c.quelle.as_ref().is_some_and(|t| {
                crate::kalkulation::einheit(&t.einheit)
                    != crate::kalkulation::einheit(&self.einheit)
            })
        {
            w.offen
                .push("Preisquelle und Bezugseinheit passen nicht.".into());
            return w;
        }
        if self.nach_stichtag(tag) {
            w.offen
                .push("Beleg liegt nach dem Prognosestichtag.".into())
        }

        if self.waehrung != "EUR" {
            w.offen.push("Währung muss EUR sein".into());
            return w;
        }
        w.budget = dezimal(&self.budget, 2);
        if w.budget.is_none() {
            w.offen.push("Budget offen".into())
        }
        if self.einheit.is_empty()
            || self.einheit == "%"
            || crate::kalkulation::einheit(&self.einheit)
                != crate::kalkulation::einheit(&self.preiseinheit)
            || (!self.waende.is_empty() && self.einheit != "m²")
        {
            w.offen.push(format!(
                "Einheiten prüfen · {} und €/{}",
                self.einheit, self.preiseinheit
            ));
            return w;
        }
        let alt = dezimal(&self.b.preis, 2);
        w.b = dezimal(&self.b.menge, 3)
            .zip(alt)
            .and_then(|(q, r)| betrag(q, r));
        if w.b.is_none() {
            w.offen
                .push("Menge oder Preis in B offen oder zu groß".into())
        }
        if self
            .messung
            .as_ref()
            .is_some_and(|m| m.wert.is_none() || m.einheit != self.einheit)
        {
            w.offen
                .push("Objekt, Geometrie oder Einheit offen. Mengenbeleg prüfen.".into());
            return w;
        }
        if self.konflikt {
            w.offen.push("PLAN und Korrektur vergleichen".into());
            return w;
        }
        if !self.waende.is_empty() && self.regel.as_ref().and_then(|a| a.netto.as_ref()).is_none() {
            w.offen.push("Wand oder Öffnungsmaß prüfen".into());
            return w;
        }
        if !datum(tag)
            || !datum(&self.c.stand)
            || !datum(&self.c.bis)
            || tag < self.c.stand.as_str()
            || tag > self.c.bis.as_str()
            || self.c.beleg.trim().is_empty()
        {
            w.offen
                .push("Preisbeleg oder Gültigkeit am Stichtag prüfen".into());
            return w;
        }
        let q = dezimal(&self.c.menge, 3);
        w.c = q
            .zip(dezimal(&self.c.preis, 2))
            .and_then(|(q, r)| betrag(q, r));
        if w.c.is_none() {
            w.offen
                .push("Menge oder Preis in C offen oder zu groß".into())
        }
        if let Some(mid) = q.zip(alt).and_then(|(q, r)| betrag(q, r)) {
            w.menge = w.b.map(|b| mid - b);
            w.preis = w.c.map(|c| c - mid);
        } else if w.b.is_some() && w.c.is_some() {
            w.offen.push("Zwischenbetrag zu groß".into())
        }
        w.kalkuliert = w.c;
        if nachlauf || bindung.is_err() || self.nach_stichtag(tag) {
            w.c = None;
            return w;
        }
        if let (Ok(b), Some(k)) = (bindung, w.kalkuliert) {
            let gebunden = b.ist + b.rest;
            let c = if self.posten.is_empty() {
                if !self.restkosten.is_empty() {
                    w.offen
                        .push("Restkosten ohne Auftrag oder Eigenkostenbeleg prüfen.".into())
                }
                k
            } else if self.restkosten.trim().is_empty() {
                if b.abgeschlossen {
                    gebunden
                } else {
                    gebunden.max(k)
                }
            } else if let Some(r) = dezimal(&self.restkosten, 2) {
                gebunden + r
            } else {
                w.offen.push("Offene Restkosten prüfen.".into());
                w.c = None;
                return w;
            };
            w.auftragseffekt = Some(c - k);
            w.c = Some(c);
        }
        w
    }
    pub fn aktualisieren(&mut self, p: &Plan, wahl: bool) -> bool {
        if self.messung.is_some() {
            if let Some(id) = self.objekt.clone() {
                return self.objektmenge(p, &id, wahl);
            }
        }
        if self.waende.is_empty() {
            return false;
        }
        let mut teile = Vec::new();
        for v in &p.teile {
            let abzug = matches!(v.art.as_str(), "Tür" | "Fenster")
                && !self.brutto
                && v.bezug.as_ref().is_some_and(|id| self.waende.contains(id));
            if abzug || (v.art == "Wand" && self.waende.contains(&v.token)) {
                teile.push(Mass {
                    form: v.form.as_ref().map(|g| g.pruefwert.clone()),
                    id: v.token.clone(),
                    wand: v.bezug.clone(),
                    geschoss: v.geschoss,
                    breite: v.laenge(),
                    hoehe: v.form.as_ref().map_or(v.hoehe, |g| g.hoehe.unwrap_or(0.)),
                    abzug,
                });
            }
        }
        if !wahl && self.regel.as_ref().is_some_and(|a| a.teile == teile) {
            return false;
        }
        let sum = |abzug| {
            teile
                .iter()
                .filter(|m| m.abzug == abzug)
                .map(|m| m.breite * m.hoehe)
                .sum::<f64>()
        };
        let brutto = sum(false);
        let abzug = sum(true);
        let ok = teile.iter().filter(|m| !m.abzug).count() == self.waende.len()
            && teile.iter().all(|m| m.breite > 0. && m.hoehe > 0.)
            && brutto >= abzug;
        let ok = ok
            && teile.iter().filter(|m| !m.abzug).all(|wall| {
                let openings = teile
                    .iter()
                    .filter(|m| m.abzug && m.wand.as_ref() == Some(&wall.id));
                openings
                    .clone()
                    .all(|m| m.breite <= wall.breite && m.hoehe <= wall.hoehe)
                    && openings.map(|m| m.breite * m.hoehe).sum::<f64>() <= wall.breite * wall.hoehe
            });
        let netto = ok.then(|| format!("{:.3}", brutto - abzug));
        if self.manuell && !wahl {
            self.konflikt = true
        } else {
            self.manuell = false;
            self.konflikt = false;
            self.c.menge = if self.brutto && ok {
                format!("{brutto:.3}")
            } else {
                netto.clone().unwrap_or_default()
            };
            self.mengenbeleg.clear()
        }
        self.regel = Some(Aufmass {
            quelle: p.bezug.clone(),
            teile,
            brutto,
            abzug,
            netto,
        });
        true
    }
    pub fn quelle(&self) -> String {
        if self.manuell {
            if self.mengenbeleg.is_empty() {
                "Manuelle Korrektur".into()
            } else {
                self.mengenbeleg.clone()
            }
        } else if let Some(a) = &self.regel {
            format!(
                "PLAN · {} · {} v1",
                a.quelle.revision,
                if self.brutto { "Brutto" } else { "Netto" }
            )
        } else if let Some(id) = &self.objekt {
            if self
                .messung
                .as_ref()
                .and_then(|m| m.platte.as_ref())
                .is_some_and(|t| t.mehrschichtig())
            {
                return format!("PLAN · lokaler Schichtbezug {id}");
            }
            format!("PLAN · {id}")
        } else {
            format!("{} · Zeile {}", self.datei, self.zeile)
        }
    }
}
impl Fach {
    pub fn neu(_p: &Plan) -> Self {
        #[cfg(test)]
        if _p.bezug.beispiel {
            let mut f = Self::default();
            f.import("kosten.csv", MUSTER, _p).unwrap();
            let d: serde_json::Value = serde_json::from_str(crate::plan::BEISPIEL).unwrap();
            let a =
                crate::transfer::Auftrag::lesen(include_str!("../beispiele/uebergabe.json"), _p)
                    .unwrap();
            let obj = d["base"]["objects"]
                .as_array()
                .unwrap()
                .iter()
                .find(|o| o["id"] == a.focus[0])
                .unwrap();
            let z = &mut f.positionen[2];
            z.objekt = Some(a.focus[0].clone());
            z.c.menge = obj["areaM2"].to_string();
            f.stichtag = z.b.bis.clone();
            f.auftrag = Some(a);
            return f;
        }
        Self::default()
    }
    #[cfg(test)]
    pub fn import(&mut self, datei: &str, text: &str, p: &Plan) -> Ergebnis<()> {
        crate::lv::Blatt::lesen(datei.into(), text)?.einlesen(self, p)
    }
    pub fn revision(&mut self, p: &Plan) -> usize {
        self.uebernommen = false;
        self.auftrag = None;
        self.buch.geprueft = None;
        if self
            .basis
            .as_ref()
            .is_some_and(|b| b.revision == "Kostenprojekt")
        {
            self.basis = Some(p.bezug.clone())
        }
        let mut count = 0;
        for z in &mut self.positionen {
            let alt = z.c.menge.clone();
            let alt_beleg = z.regel.clone();
            let alt_objekt = z.messung.clone();
            let vorher = z.planwert().map(str::to_owned);
            let quelle = alt_beleg
                .as_ref()
                .map(|r| r.quelle.clone())
                .or_else(|| alt_objekt.as_ref().map(|m| m.bezug.clone()));
            if z.aktualisieren(p, false) {
                if let Some(quelle) = quelle {
                    let nachher = z.planwert().map(str::to_owned);
                    self.wechsel.push(crate::kalkulation::Wechsel {
                        code: z.code.clone(),
                        alt: quelle,
                        neu: p.bezug.clone(),
                        vorher,
                        nachher: nachher.clone(),
                        eingabe: alt.clone(),
                        einheit: z.einheit.clone(),
                        entscheidung: if z.konflikt || nachher.is_none() {
                            "offen"
                        } else {
                            "PLAN übernommen"
                        }
                        .into(),
                        alt_beleg,
                        alt_objekt,
                    });
                }
                count += 1;
                self.buch.protokoll.push(format!(
                    "{} · {} → {} {} · {}",
                    z.code,
                    alt,
                    z.c.menge,
                    z.einheit,
                    if z.konflikt {
                        "Konflikt"
                    } else {
                        "neu berechnet"
                    }
                ));
            }
        }
        count
    }
    pub fn deckenkonflikte(&self) -> BTreeSet<String> {
        let gruppen: Vec<_> = self
            .positionen
            .iter()
            .filter_map(|z| z.messung.as_ref()?.platte.as_ref().map(|t| (z, t)))
            .collect();
        let mut konflikt = BTreeSet::new();
        for (i, (a, t)) in gruppen.iter().enumerate() {
            for (b, u) in &gruppen[..i] {
                if t.kollidiert(u) {
                    konflikt.insert(a.code.clone());
                    konflikt.insert(b.code.clone());
                }
            }
        }
        konflikt
    }
    pub fn summe(&self) -> Werte {
        let konflikte = self.deckenkonflikte();
        let mut s = Werte::default();
        if let Err(e) = self.rechnungssummen() {
            s.offen.push(e)
        }
        let mut vals = [0; 7];
        let mut counts = [0; 7];
        for z in &self.positionen {
            let mut w = z.projektwerte(&self.stichtag, &self.region);
            if konflikte.contains(&z.code) {
                w.c = None;
                w.menge = None;
                w.preis = None;
                w.auftragseffekt = None;
                w.kalkuliert = None;
                w.offen.push(
                    "Mögliche Doppelzählung der Decken. Quellen prüfen und Zuordnung lösen.".into(),
                )
            }
            for (i, n) in [
                w.budget,
                w.b,
                w.c,
                w.menge,
                w.preis,
                w.kalkuliert,
                w.auftragseffekt,
            ]
            .into_iter()
            .enumerate()
            {
                if let Some(n) = n {
                    vals[i] += n;
                    counts[i] += 1
                }
            }

            for e in w.offen {
                s.offen.push(format!("{} · {e}", z.code))
            }
        }
        [
            s.budget,
            s.b,
            s.c,
            s.menge,
            s.preis,
            s.kalkuliert,
            s.auftragseffekt,
        ] = std::array::from_fn(|i| (counts[i] > 0).then_some(vals[i]));
        s
    }
    pub fn gueltig(&self) -> bool {
        self.positionen.len() <= 1000
            && self
                .positionen
                .iter()
                .map(|z| &z.code)
                .collect::<BTreeSet<_>>()
                .len()
                == self.positionen.len()
    }
    pub fn empfehlung(&self, i: usize) -> String {
        let Some(z) = self.positionen.get(i) else {
            return "Zuerst ein Kostenblatt importieren.".into();
        };
        let w = z.projektwerte(&self.stichtag, &self.region);
        let s = self.summe();
        if !w.offen.is_empty() {
            return format!("{} · {}", z.code, w.offen.join(" · "));
        }
        format!("{} · {}. {} → {} {}. Die Menge ändert den Betrag um {}, der Preis um {}. Auftragseffekt {}. {} Positionen ergeben {} netto{}.",z.code,z.quelle(),z.b.menge,z.c.menge,z.einheit,euro(w.menge),euro(w.preis),euro(w.auftragseffekt),self.positionen.len(),euro(s.c),if s.offen.is_empty(){""}else{" (vorläufig)"})
    }
}
pub fn pruefe(p: &Plan) -> String {
    if p.eigen() {
        return "Ein LV importieren oder eine Position anlegen. Ein Modell kann später angebunden werden.".into();
    }
    format!("{} Wände. Für eine Nettofläche in der Kostenprognose die Fassadenwände auswählen. Zugehörige Türen und Fenster werden abgezogen.",p.anzahl("Wand"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn budget_import_und_rueckgabe() {
        let mut p = Plan::beispiel();
        let mut f = Fach::neu(&p);
        let original = f.clone();
        f.import("erneut.csv", MUSTER, &p).unwrap();
        assert_eq!(f, original);
        let s = f.summe();
        assert_eq!(
            (s.budget, s.b, s.c, s.menge, s.preis),
            (
                Some(84000000),
                Some(84700000),
                Some(85420000),
                Some(720000),
                Some(0)
            )
        );
        f.anwenden(&p).unwrap();
        let e = f.export(&p, true).unwrap();
        let payload = &e["result"]["payload"];
        assert_eq!(e["result"]["undoRef"], e["request"]["operationId"]);
        assert_eq!(e["result"]["type"], "cost.variance");
        assert_eq!(
            payload["positionen"]
                .as_array()
                .unwrap()
                .iter()
                .map(|z| z["cent"]["c"].as_i64().unwrap())
                .sum::<i64>(),
            85420000
        );
        f.positionen[2].c.preis = "220".into();
        assert!(f.anwenden(&p).is_err());
        assert!(f.export(&p, true).is_err());
        assert_eq!(f.summe().preis, Some(1760000));
        p.bezug.revision = "P28".into();
        assert!(f.validieren(&p).is_err());
        let z = &mut f.positionen[2];
        z.c.preis.clear();
        assert_eq!(z.projektwerte(&f.stichtag, &f.region).c, None);
        z.c.preis = "0".into();
        assert_eq!(z.projektwerte(&f.stichtag, &f.region).c, Some(0));
        z.einheit = "m³".into();
        assert_eq!(z.projektwerte(&f.stichtag, &f.region).c, None);
        assert!(f.export(&Plan::beispiel(), false).unwrap()["vorlaeufig"] == true);
        assert_eq!(betrag(1250, 2), Some(3));
    }
    #[test]
    fn nur_zugeordnete_oeffnungen_und_geaenderte_mengen() {
        use crate::plan::{Bauteil, Pt};
        let mut p = Plan::beispiel();
        let mut f = Fach::neu(&p);
        let teil = |id: &str, typ: &str, len: f64, h: f64, host: Option<&str>| Bauteil {
            form: None,
            token: id.into(),
            art: typ.into(),
            geschoss: 0,
            a: Pt::default(),
            b: Pt { x: len, y: 0. },
            dicke: 0.,
            hoehe: h,
            bezug: host.map(str::to_string),
        };
        p.teile = vec![
            teil("W", "Wand", 10., 3., None),
            teil("F", "Fenster", 2., 1., Some("W")),
            teil("X", "Fenster", 3., 1., Some("Andere")),
        ];
        let z = &mut f.positionen[2];
        z.objekt = None;
        z.waende.insert("W".into());
        z.aktualisieren(&p, true);
        assert_eq!(z.c.menge, "28.000");
        p.bezug.revision = "P28".into();
        assert_eq!(f.revision(&p), 0);
        p.teile[1].hoehe = 2.;
        assert_eq!(f.revision(&p), 1);
        assert_eq!(f.positionen[2].c.menge, "26.000");
        f.positionen[2].manuell = true;
        f.positionen[2].c.menge = "25".into();
        p.teile[0].hoehe = 4.;
        assert_eq!(f.revision(&p), 1);
        assert!(f.positionen[2].konflikt);
        assert_eq!(f.positionen[2].c.menge, "25");
        assert_eq!(f.positionen[2].projektwerte(&f.stichtag, &f.region).c, None);
    }
}
