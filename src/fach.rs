//! Mengen in Tausendsteln, Geld in Cent. Erst die Position runden, dann summieren.
use crate::{
    anzeige::zahl,
    plan::{Bezug, Plan},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
pub type Ergebnis<T> = Result<T, String>;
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
    pub menge: String,
    pub preis: String,
    pub stand: String,
    pub bis: String,
    pub beleg: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Mass {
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
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Position {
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
    pub positionen: Vec<Position>,
    pub stichtag: String,
    pub basis: Option<Bezug>,
    pub auftrag: Option<crate::transfer::Auftrag>,
    pub uebernommen: bool,
    pub erledigt: std::collections::BTreeMap<String, String>,
}
#[derive(Default, Debug, Serialize, PartialEq)]
pub struct Werte {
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
fn dezimal(s: &str, n: usize) -> Option<i64> {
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
fn datum(s: &str) -> bool {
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
fn betrag(q: i64, r: i64) -> Option<i64> {
    let n = (q as i128 * r as i128 + 500) / 1000;
    (n <= 1_000_000_000_000).then_some(n as i64)
}
impl Position {
    pub fn werte(&self, tag: &str) -> Werte {
        let mut w = Werte::default();
        if self.waehrung != "EUR" {
            w.offen.push("Währung muss EUR sein".into());
            return w;
        }
        w.budget = dezimal(&self.budget, 2);
        if w.budget.is_none() {
            w.offen.push("Budget offen".into())
        }
        if self.einheit.is_empty()
            || self.einheit != self.preiseinheit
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
        w
    }
    pub fn aktualisieren(&mut self, p: &Plan, wahl: bool) -> bool {
        if self.waende.is_empty() {
            return false;
        }
        let mut teile = Vec::new();
        for v in &p.teile {
            let abzug = matches!(v.art.as_str(), "Tür" | "Fenster")
                && v.bezug.as_ref().is_some_and(|id| self.waende.contains(id));
            if abzug || (v.art == "Wand" && self.waende.contains(&v.token)) {
                teile.push(Mass {
                    id: v.token.clone(),
                    wand: v.bezug.clone(),
                    geschoss: v.geschoss,
                    breite: v.laenge(),
                    hoehe: v.hoehe,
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
            self.c.menge = netto.clone().unwrap_or_default()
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
            "Manuelle Korrektur".into()
        } else if let Some(a) = &self.regel {
            format!("PLAN · {} · Netto v1", a.quelle.revision)
        } else if let Some(id) = &self.objekt {
            format!("PLAN · {id}")
        } else {
            format!("{} · Zeile {}", self.datei, self.zeile)
        }
    }
}
impl Fach {
    pub fn neu(p: &Plan) -> Self {
        let mut f = Self::default();
        if p.bezug.beispiel {
            f.import("kosten.csv", MUSTER, p).unwrap();
            f.stichtag = "2026-12-17".into();
            let d: serde_json::Value = serde_json::from_str(crate::plan::BEISPIEL).unwrap();
            let obj = d["base"]["objects"]
                .as_array()
                .unwrap()
                .iter()
                .find(|o| o["id"] == "HF-03")
                .unwrap();
            let z = &mut f.positionen[2];
            z.objekt = Some("HF-03".into());
            z.c.menge = obj["areaM2"].to_string();
            f.auftrag = Some(
                crate::transfer::Auftrag::lesen(include_str!("../beispiele/uebergabe.json"), p)
                    .unwrap(),
            );
        }
        f
    }
    pub fn import(&mut self, datei: &str, text: &str, p: &Plan) -> Ergebnis<()> {
        if text.contains('"') {
            return Err("Bitte ohne CSV-Anführungszeichen exportieren.".into());
        }
        let mut lines = text.trim_start_matches('\u{feff}').lines();
        let h: Vec<_> = lines
            .next()
            .unwrap_or("")
            .split(';')
            .map(str::trim)
            .collect();
        let mut map = Vec::new();
        for k in KOPF {
            if h.iter().filter(|v| **v == k).count() != 1 {
                return Err(format!("Spalte {k} fehlt oder ist doppelt."));
            }
            map.push(h.iter().position(|v| *v == k).unwrap())
        }
        let mut rows = Vec::new();
        let mut ids = BTreeSet::new();
        for (i, line) in lines.enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let v: Vec<_> = line.split(';').map(str::trim).collect();
            if v.len() != h.len() {
                return Err(format!("Spaltenzahl in Zeile {} prüfen.", i + 2));
            }
            let s = |i: usize| v[map[i]].to_owned();
            if (0..3).any(|j| s(j).is_empty()) || !ids.insert(s(0)) {
                return Err(format!(
                    "Kennung doppelt oder Angaben fehlen in Zeile {}.",
                    i + 2
                ));
            }
            let b = Ansatz {
                menge: s(4),
                preis: s(5),
                stand: s(9),
                bis: s(10),
                beleg: s(11),
            };
            rows.push(Position {
                datei: datei.into(),
                zeile: i + 2,
                code: s(0),
                gewerk: s(1),
                name: s(2),
                budget: s(3),
                einheit: s(6),
                preiseinheit: s(7),
                waehrung: s(8),
                b: b.clone(),
                c: b,
                waende: BTreeSet::new(),
                regel: None,
                manuell: false,
                konflikt: false,
                objekt: None,
            });
        }
        if rows.is_empty() || rows.len() > 1000 {
            return Err("Erwartet werden 1 bis 1.000 Positionen.".into());
        }
        if !p.bezug.beispiel && rows.iter().any(|z| z.b.beleg.starts_with("Beispiel ")) {
            return Err("Das Beispielblatt gehört ausschließlich zum Teststand.".into());
        }
        if !self.positionen.is_empty() {
            let mut original = self.positionen.clone();
            for z in &mut original {
                z.datei = datei.into();
                z.c = z.b.clone();
                z.regel = None;
                z.waende.clear();
                z.manuell = false;
                z.konflikt = false;
                z.objekt = None
            }
            if original == rows {
                return Ok(());
            }
            return Err("Budget und B sind bereits festgelegt. Für eine andere Basis das Projekt neu öffnen.".into());
        }
        self.positionen = rows;
        self.basis = Some(p.bezug.clone());
        Ok(())
    }
    pub fn revision(&mut self, p: &Plan) -> usize {
        self.uebernommen = false;
        self.auftrag = None;
        self.positionen
            .iter_mut()
            .map(|z| usize::from(z.aktualisieren(p, false)))
            .sum()
    }
    pub fn summe(&self) -> Werte {
        let mut s = Werte::default();
        let mut vals = [0; 5];
        let mut counts = [0; 5];
        for z in &self.positionen {
            let w = z.werte(&self.stichtag);
            for (i, n) in [w.budget, w.b, w.c, w.menge, w.preis]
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
        [s.budget, s.b, s.c, s.menge, s.preis] =
            std::array::from_fn(|i| (counts[i] > 0).then_some(vals[i]));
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
        let w = z.werte(&self.stichtag);
        let s = self.summe();
        if !w.offen.is_empty() {
            return format!("{} · {}", z.code, w.offen.join(" · "));
        }
        format!("{} · {}. {} → {} {}. Die Menge ändert den Betrag um {}, der Preis um {}. {} Positionen ergeben {} netto{}.",z.code,z.quelle(),z.b.menge,z.c.menge,z.einheit,euro(w.menge),euro(w.preis),self.positionen.len(),euro(s.c),if s.offen.is_empty(){""}else{" (vorläufig)"})
    }
}
pub fn pruefe(p: &Plan) -> String {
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
        assert_eq!(z.werte(&f.stichtag).c, None);
        z.c.preis = "0".into();
        assert_eq!(z.werte(&f.stichtag).c, Some(0));
        z.einheit = "m³".into();
        assert_eq!(z.werte(&f.stichtag).c, None);
        assert!(f.export(&Plan::beispiel(), false).unwrap()["vorlaeufig"] == true);
        assert_eq!(betrag(1250, 2), Some(3));
    }
    #[test]
    fn nur_zugeordnete_oeffnungen_und_geaenderte_mengen() {
        use crate::plan::{Bauteil, Pt};
        let mut p = Plan::beispiel();
        let mut f = Fach::neu(&p);
        let teil = |id: &str, typ: &str, len: f64, h: f64, host: Option<&str>| Bauteil {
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
        assert_eq!(f.positionen[2].werte(&f.stichtag).c, None);
    }
}
