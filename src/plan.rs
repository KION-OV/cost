//! Eingaben kommen entweder aus dem mitgelieferten Teststand oder aus genau einer .kplan.
//! Das Original wird nie als Fachentwurf verwendet oder verändert.
use crate::kplan;
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Bezug {
    pub projekt_id: String,
    pub revision: String,
    pub digest: String,
    pub beispiel: bool,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Pt {
    pub x: f64,
    pub y: f64,
}
#[derive(Debug)]
pub struct Bauteil {
    pub form: Option<crate::bim::Form>,
    pub token: String,
    pub art: String,
    pub geschoss: usize,
    pub a: Pt,
    pub b: Pt,
    pub dicke: f64,
    pub hoehe: f64,
    pub bezug: Option<String>,
}
impl Bauteil {
    pub fn laenge(&self) -> f64 {
        let l = (self.b.x - self.a.x).hypot(self.b.y - self.a.y);
        self.form.as_ref().map_or(l, |f| f.laenge.unwrap_or(0.))
    }
    pub fn label(&self) -> String {
        format!("{} · {}", self.art, self.token)
    }
}
pub struct Plan {
    pub raummodell: ansicht3d::plan::Grundlage,
    pub raumkennung: String,
    pfad: Option<std::path::PathBuf>,
    nummer: u64,
    pub name: String,
    pub bezug: Bezug,
    pub teile: Vec<Bauteil>,
    pub ebenen: Vec<String>,
    pub aktiv: usize,
    pub platten: crate::platten::Bestand,
}
#[derive(Deserialize)]
struct Header {
    #[serde(rename = "modelId")]
    modell: Option<String>,
    #[serde(default)]
    other: Vec<crate::platten::Eintrag>,
    book: Book,
    levels: Vec<Vec<u32>>,
}
#[derive(Deserialize)]
struct Book {
    #[serde(default)]
    decken: crate::bim::Decken,
    #[serde(default)]
    volumes: crate::bim::Volumes,
    meta: Meta,
    #[serde(default)]
    house: Option<Haus>,
}
#[derive(Deserialize)]
struct Meta {
    #[serde(rename = "modelId")]
    model_id: Option<String>,
    project: String,
    uid: String,
    revision: String,
}
#[derive(Deserialize)]
struct Haus {
    #[serde(flatten)]
    daten: crate::platten::Hausdaten,
    active: usize,
    #[serde(default)]
    datum: Datum,
}
#[derive(Deserialize, Default)]
struct Datum {
    #[serde(default)]
    offset: f64,
    #[serde(default)]
    ground: usize,
    #[serde(default)]
    names: std::collections::BTreeMap<usize, String>,
}
#[derive(Deserialize)]
struct Teil {
    item: Element,
}
#[derive(Deserialize)]
struct Element {
    id: u32,
    kind: String,
    a: Pt,
    b: Pt,
    thick: f64,
    height: f64,
    host: u32,
}
fn art(klasse: &str) -> (&str, &str) {
    match klasse {
        "WALL" => ("wall", "Wand"),
        "DOOR" => ("door", "Tür"),
        "WINDOW" => ("window", "Fenster"),
        "LINE" => ("line", "Linie"),
        "DIM" => ("dim", "Maß"),
        "CIRCLE" => ("circle", "Kreis"),
        "AIRTERMINAL" => ("air", "Luftauslass"),
        "LIGHTFIXTURE" => ("light", "Leuchte"),
        _ => ("", "Unbekannt"),
    }
}
#[cfg(test)]
pub const BEISPIEL: &str = include_str!("../beispiele/PLAN-P27.json");
impl Plan {
    pub fn lokal(name: String, id: String) -> Self {
        use sha2::{Digest, Sha256};
        let digest = format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&("cost-local/1", &id, &name)).unwrap())
        );
        Self {
            raummodell: Default::default(),
            raumkennung: String::new(),
            pfad: None,
            nummer: 0,
            name,
            bezug: Bezug {
                projekt_id: id,
                revision: "Kostenprojekt".into(),
                digest,
                beispiel: false,
            },
            teile: vec![],
            ebenen: vec!["Ohne Modell".into()],
            aktiv: 0,
            platten: Default::default(),
        }
    }
    pub fn eigen(&self) -> bool {
        self.pfad.is_none() && !self.bezug.beispiel && self.bezug.revision == "Kostenprojekt"
    }
    #[cfg(test)]
    pub fn beispiel() -> Self {
        let d: serde_json::Value = serde_json::from_str(BEISPIEL).expect("PLAN-Beispiel");
        let s = &d["base"]["structure"];
        let mut teile = Vec::new();
        for (k, art) in [
            ("columns", "Stütze"),
            ("beams", "Träger"),
            ("roof", "Dachstab"),
            ("walls", "Wand"),
            ("slabs", "Decke"),
        ] {
            for o in s[k].as_array().expect("Baugruppe") {
                let slab = k == "slabs";
                let wert = |v: &serde_json::Value| v.as_f64().unwrap_or_default();
                let punkt = |p: &str| Pt {
                    x: wert(&o[p][0]),
                    y: wert(&o[p][1]),
                };
                let z = if slab {
                    wert(&o["topM"])
                } else {
                    wert(&o["a"][2])
                };
                let geschoss = if k == "columns" {
                    usize::from(z > 0.)
                } else {
                    usize::from(z > 4.)
                };
                teile.push(Bauteil {
                    form: None,
                    token: o["id"].as_str().unwrap().into(),
                    art: art.into(),
                    geschoss,
                    a: punkt(if slab { "from" } else { "a" }),
                    b: punkt(if slab { "to" } else { "b" }),
                    dicke: if slab {
                        wert(&o["topM"]) - wert(&o["bottomM"])
                    } else {
                        wert(&o["bM"]).max(wert(&o["thicknessM"]))
                    },
                    hoehe: wert(&o["hM"]).max(wert(&o["topM"]) * f64::from(k == "walls")),
                    bezug: None,
                });
            }
        }
        Self {
            raummodell: ansicht3d::plan::Grundlage::beispiel(BEISPIEL),
            raumkennung: d["base"]["modelId"].as_str().unwrap_or_default().into(),
            pfad: None,
            nummer: 0,
            name: "Campus Lindenhof".into(),
            bezug: Bezug {
                projekt_id: d["base"]["projectId"].as_str().unwrap().into(),
                revision: d["base"]["revisionId"].as_str().unwrap().into(),
                digest: d["snapshotHash"].as_str().unwrap().into(),
                beispiel: true,
            },
            teile,
            ebenen: vec!["EG".into(), "1. OG".into()],
            aktiv: 0,
            platten: Default::default(),
        }
    }
    pub fn oeffnen(path: &Path, stop: &AtomicBool) -> Result<Self, String> {
        let (bild, rev) = kplan::load(path, stop)?;
        // Das geprüfte Abbild wird genau einmal gelesen. Die Ansicht hat
        // keinen eigenen Dateizugriff und erhält nur die Objektgeometrie.
        let raummodell = ansicht3d::plan::Grundlage::kplan(
            &bild.project,
            bild.rows.iter().map(|(token, row)| ansicht3d::plan::Zeile {
                token,
                geschoss: row.floor,
                lokal: row.local,
                klasse: &row.class,
                wand: row.host.as_deref(),
                daten: &row.payload,
            }),
            rev.number,
            &rev.digest,
        );
        let h: Header = serde_json::from_slice(&bild.project)
            .map_err(|e| format!("Projektkopf unbekannt. {e}"))?;
        let raumkennung = h
            .modell
            .as_ref()
            .or(h.book.meta.model_id.as_ref())
            .unwrap_or(&h.book.meta.uid)
            .clone();
        let n = h.levels.len();
        if !(1..=512).contains(&n) || h.book.meta.uid.trim().is_empty() {
            return Err("Projekt- oder Geschosskennung fehlt.".into());
        }
        let mut platten = if let Some(b) = &h.book.house {
            crate::platten::lesen(
                &b.daten,
                &h.other,
                n,
                b.datum.ground,
                b.datum.offset,
                bild.rows.keys().cloned().collect(),
            )?
        } else {
            Default::default()
        };
        if h.book.house.is_none() && n == 1 {
            platten.z = vec![Some(0.)]
        }
        h.book
            .decken
            .lesen(&h.book.meta.uid, &h.other, &mut platten)?;
        let (aktiv, datum) = h
            .book
            .house
            .map(|b| (b.active, b.datum))
            .unwrap_or_default();
        if aktiv >= n || datum.ground >= n {
            return Err("Unbekanntes aktives Geschoss.".into());
        }
        let ebenen = (0..n)
            .map(|i| {
                datum
                    .names
                    .get(&i)
                    .cloned()
                    .unwrap_or_else(|| match i.cmp(&datum.ground) {
                        std::cmp::Ordering::Equal => "EG".into(),
                        std::cmp::Ordering::Less => format!("{}. UG", datum.ground - i),
                        std::cmp::Ordering::Greater => format!("{}. OG", i - datum.ground),
                    })
            })
            .collect();
        let mut ids = std::collections::HashSet::new();
        for (i, level) in h.levels.iter().enumerate() {
            for id in level {
                if !ids.insert((i, *id)) {
                    return Err("Doppelte Objektkennung im Geschoss.".into());
                }
            }
        }
        let mut teile = Vec::with_capacity(bild.rows.len());
        for (token, row) in &bild.rows {
            if stop.load(Ordering::Relaxed) {
                return Err("Öffnen abgebrochen.".into());
            }
            let e = serde_json::from_slice::<Teil>(&row.payload)
                .map_err(|err| format!("Objekt {token} ist unlesbar. {err}"))?
                .item;
            let (kind, typ) = art(&row.class);
            if kind.is_empty()
                || kind != e.kind
                || row.local != e.id
                || !ids.remove(&(row.floor as usize, row.local))
                || [e.a.x, e.a.y, e.b.x, e.b.y, e.height, e.thick]
                    .iter()
                    .any(|v| !v.is_finite() || v.abs() > 100_000.)
            {
                return Err(format!(
                    "Die Zuordnung oder Geometrie von {token} stimmt nicht."
                ));
            }
            if matches!(kind, "door" | "window") {
                let wall = row
                    .host
                    .as_ref()
                    .and_then(|k| bild.rows.get(k))
                    .ok_or_else(|| format!("Wand fehlt für {token}."))?;
                if wall.floor != row.floor || wall.class != "WALL" || wall.local != e.host {
                    return Err(format!("Widersprüchliche Wand für {token}."));
                }
            }
            let form = if kind == "wall" {
                h.book.volumes.forms.get(&e.id).map(|v| {
                    crate::bim::Form::lesen(
                        v,
                        token,
                        (e.a.x - e.b.x).hypot(e.a.y - e.b.y),
                        e.height,
                        e.thick,
                    )
                })
            } else {
                None
            };
            if let Some(g) = &form {
                platten.offen.push(format!("{} · {}", token, g.hinweis));
            }
            teile.push(Bauteil {
                form,
                token: token.clone(),
                art: typ.into(),
                geschoss: row.floor as usize,
                a: e.a,
                b: e.b,
                dicke: e.thick,
                hoehe: e.height,
                bezug: row.host.clone(),
            })
        }
        if !ids.is_empty() {
            return Err("Der Plan enthält unaufgelöste Referenzen.".into());
        }
        for id in h.book.volumes.forms.keys() {
            if !bild
                .rows
                .values()
                .any(|r| r.local == *id && r.class == "WALL")
            {
                platten
                    .offen
                    .push(format!("BIM-10 · Wand {id} fehlt. Zuordnung prüfen."));
            }
        }
        let meta = h.book.meta;
        Ok(Self {
            raummodell,
            raumkennung,
            pfad: Some(path.into()),
            nummer: rev.number,
            name: meta.project,
            bezug: Bezug {
                projekt_id: meta.uid,
                revision: format!("{} · Stand {}", meta.revision, rev.number),
                digest: rev.digest,
                beispiel: false,
            },
            ebenen,
            aktiv,
            platten,
            teile,
        })
    }
    pub fn aktuell(&self) -> Result<(), String> {
        if let Some(path) = &self.pfad {
            let live = Self::oeffnen(path, &AtomicBool::new(false))?;
            if live.bezug != self.bezug {
                return Err("PLAN hat sich geändert. Neue Revision prüfen.".into());
            }
        }
        Ok(())
    }
    pub fn enthaelt(&self, alt: &Bezug) -> bool {
        if alt.beispiel || self.bezug.projekt_id != alt.projekt_id {
            return false;
        }
        let Some(path) = &self.pfad else { return false };
        let Some(n) = alt
            .revision
            .rsplit_once(" · Stand ")
            .and_then(|(_, v)| v.parse::<u64>().ok())
        else {
            return false;
        };
        if n >= self.nummer || self.aktuell().is_err() {
            return false;
        }
        rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .and_then(|db| {
                db.query_row("SELECT digest FROM revisions WHERE number=?1", [n], |row| {
                    row.get::<_, String>(0)
                })
            })
            .is_ok_and(|hash| hash == alt.digest)
    }
    pub fn nachfolger(&self, p: &Self) -> bool {
        !self.bezug.beispiel
            && !p.bezug.beispiel
            && self.bezug.projekt_id == p.bezug.projekt_id
            && p.nummer > self.nummer
            && p.enthaelt(&self.bezug)
    }
    pub fn anzahl(&self, typ: &str) -> usize {
        self.teile.iter().filter(|v| v.art == typ).count()
    }
    pub fn platte(&self, id: &str) -> Option<&crate::platten::Platte> {
        self.platten.teile.iter().find(|t| t.id == id)
    }
    pub fn hat_objekt(&self, id: &str) -> bool {
        self.index(id).is_some() || self.platte(id).is_some_and(|t| !t.mehrschichtig())
    }
    pub fn index(&self, token: &str) -> Option<usize> {
        self.teile.iter().position(|v| v.token == token)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gemeinsamer_stand() {
        let p = Plan::beispiel();
        assert_eq!(p.bezug.revision, "P27");
        assert_eq!(p.teile.len(), 111);
        assert_eq!(p.anzahl("Wand"), 2);
        assert_eq!(p.teile[p.index("UZ-04").unwrap()].laenge(), 6.);
        let request: serde_json::Value =
            serde_json::from_str(include_str!("../beispiele/uebergabe.json")).unwrap();
        assert_eq!(request["request"]["snapshotHash"], p.bezug.digest);
        assert_eq!(request["request"]["appId"], crate::profil::ID);
    }
}
