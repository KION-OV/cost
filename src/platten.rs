//! PLAN-Format 2. Die Kennungen kommen aus other, die Geometrie aus book.house.
use crate::plan::Pt;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
pub struct Eintrag {
    pub slot: String,
    pub kind: String,
    pub token: String,
}
#[derive(Deserialize, Default)]
pub struct Hausdaten {
    #[serde(default)]
    levels: Vec<Ebene>,
    roof: Option<Profil>,
    #[serde(default)]
    stairs: Vec<Treppe>,
}
#[derive(Deserialize)]
struct Ebene {
    clear: Option<f64>,
    plate: Option<Profil>,
}
#[derive(Deserialize)]
struct Profil {
    #[serde(default)]
    outline: Vec<Pt>,
    slab: Option<f64>,
    finish: Option<f64>,
    top: Option<f64>,
    screed: Option<f64>,
}
#[derive(Deserialize)]
struct Treppe {
    lower: usize,
    start: Pt,
    end: Pt,
    width: f64,
    rises: usize,
    covered: usize,
    margin: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Ausschnitt {
    pub token: String,
    pub von: Pt,
    pub bis: Pt,
    pub flaeche: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Platte {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grenzen: Option<[f64; 4]>,
    pub id: String,
    pub slot: String,
    pub geschoss: usize,
    pub ebene: String,
    pub art: String,
    pub kontur: String,
    pub brutto: Option<f64>,
    pub loch: Option<Ausschnitt>,
    pub netto: Option<f64>,
    pub dicke: Option<f64>,
    pub ok: Option<f64>,
    pub uk: Option<f64>,
    pub ffb: Option<f64>,
    pub lichte_hoehe: Option<f64>,
    pub belag: Option<f64>,
    pub estrich: Option<f64>,
    pub hinweis: String,
}
impl Platte {
    pub fn mass(&self, einheit: &str) -> Option<f64> {
        let n = self.netto?;
        let wert = match crate::kalkulation::einheit(einheit) {
            "m²" => n,
            "m³" => n * self.dicke?,
            _ => return None,
        };
        (wert >= 0.0005 && wert <= 10000000.).then_some(wert)
    }
    pub fn text(&self) -> String {
        let fmt = |x: Option<f64>| {
            x.map(|v| format!("{v:.3}"))
                .unwrap_or_else(|| "offen".into())
        };
        let abzug = self
            .loch
            .as_ref()
            .map(|a| format!(" − {:.3} m² Treppe {}", a.flaeche, a.token))
            .unwrap_or_default();
        let schichten = if self.slot.starts_with("floor/") {
            format!(
                " · Belag {} m · Estrich {} m",
                fmt(self.belag),
                fmt(self.estrich)
            )
        } else {
            String::new()
        };
        format!(
            "{} · {} · {} m²{} = {} m² × {} m = {} m³ · OK FFB {} m · UK {} m · OK {} m{} {}",
            self.art,
            self.id,
            fmt(self.brutto),
            abzug,
            fmt(self.netto),
            fmt(self.dicke),
            fmt(self.mass("m³")),
            fmt(self.ffb),
            fmt(self.uk),
            fmt(self.ok),
            schichten,
            self.hinweis
        )
    }
}
#[derive(Default)]
pub struct Bestand {
    pub z: Vec<Option<f64>>,
    pub teile: Vec<Platte>,
    pub offen: Vec<String>,
}
const EPS: f64 = 1e-8;
pub fn kanten(p: &[Pt]) -> impl Iterator<Item = (Pt, Pt)> + '_ {
    p.iter().copied().zip(p.iter().copied().cycle().skip(1))
}
fn seite(a: Pt, b: Pt, c: Pt) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}
fn trifft(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    if a.x.min(b.x) > c.x.max(d.x) + EPS
        || c.x.min(d.x) > a.x.max(b.x) + EPS
        || a.y.min(b.y) > c.y.max(d.y) + EPS
        || c.y.min(d.y) > a.y.max(b.y) + EPS
    {
        return false;
    }
    let getrennt = |a, b, c, d| {
        let x = seite(a, b, c);
        let y = seite(a, b, d);
        x > EPS && y > EPS || x < -EPS && y < -EPS
    };
    !getrennt(a, b, c, d) && !getrennt(c, d, a, b)
}
pub fn flaeche(p: &[Pt]) -> Option<f64> {
    let n = p.len();
    if !(3..=256).contains(&n) || p.iter().any(|v| v.x.abs() > 100000. || v.y.abs() > 100000.) {
        return None;
    }
    let mut sum = 0.;
    for (i, (a, b)) in kanten(p).enumerate() {
        let c = p[(i + 2) % n];
        if (a.x - b.x).hypot(a.y - b.y) <= EPS
            || seite(a, b, c).abs() <= EPS
                && (a.x - b.x) * (c.x - b.x) + (a.y - b.y) * (c.y - b.y) > 0.
        {
            return None;
        }
        for (j, (u, v)) in kanten(p).enumerate().skip(i + 2) {
            if !(i == 0 && j == n - 1) && trifft(a, b, u, v) {
                return None;
            }
        }
        sum += seite(p[0], a, b);
    }
    (sum.abs() > EPS).then_some(sum.abs() / 2.)
}
impl Treppe {
    fn loch(&self, p: &[Pt], token: String) -> Option<Ausschnitt> {
        let dx = self.end.x - self.start.x;
        let dy = self.end.y - self.start.y;
        let len = dx.hypot(dy);
        if !(3..=48).contains(&self.rises)
            || self.covered > self.rises - 2
            || !(0.4..=4.).contains(&self.width)
            || !(0.0..=0.4).contains(&self.margin)
            || dx.abs().min(dy.abs()) > EPS
            || !(0.5..=24.).contains(&len)
            || !(0.04..=1.5).contains(&(len / (self.rises - 1) as f64))
        {
            return None;
        }
        let t = self.covered as f64 / (self.rises - 1) as f64;
        let r = (self.width / 2. + self.margin) / len;
        let a = Pt {
            x: self.start.x + t * dx + dy * r,
            y: self.start.y + t * dy - dx * r,
        };
        let b = Pt {
            x: self.end.x - dy * r,
            y: self.end.y + dx * r,
        };
        let von = Pt {
            x: a.x.min(b.x),
            y: a.y.min(b.y),
        };
        let bis = Pt {
            x: a.x.max(b.x),
            y: a.y.max(b.y),
        };
        let rand = [
            von,
            Pt { x: bis.x, y: von.y },
            bis,
            Pt { x: von.x, y: bis.y },
        ];
        let mut innen = false;
        for (u, v) in kanten(p) {
            if kanten(&rand).any(|(a, b)| trifft(u, v, a, b)) {
                return None;
            }
            if (u.y > von.y) != (v.y > von.y)
                && u.x + (von.y - u.y) * (v.x - u.x) / (v.y - u.y) > von.x
            {
                innen = !innen
            }
        }
        innen.then_some(Ausschnitt {
            token,
            von,
            bis,
            flaeche: (bis.x - von.x) * (bis.y - von.y),
        })
    }
}

pub fn lesen(
    h: &Hausdaten,
    other: &[Eintrag],
    n: usize,
    ground: usize,
    offset: f64,
    mut ids: BTreeSet<String>,
) -> Result<Bestand, String> {
    let mut out = Bestand::default();
    let mut slots = BTreeMap::new();
    for e in other {
        let platz = e.slot.split('/').next().unwrap_or("");
        let historisch = matches!(platz, "storey" | "slab" | "floor" | "stair")
            && e.token.split_once('/').is_some_and(|(r, v)| {
                r == platz
                    && v.parse::<usize>()
                        .is_ok_and(|j| j < 512 && j.to_string() == v)
            });
        let fest = e.token.len() == 41
            && e.token.starts_with('k')
            && e.token[1..]
                .bytes()
                .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f'));
        if e.token != e.slot && !historisch && !fest {
            return Err(format!("PLAN-Kennung passt nicht zum Platz {}.", e.slot));
        }
        if e.token.trim().is_empty()
            || !ids.insert(e.token.clone())
            || slots.insert(e.slot.as_str(), e).is_some()
        {
            return Err(format!(
                "PLAN-Kennung oder Platz doppelt bzw. leer · {}",
                e.slot
            ));
        }
    }
    let token = |slot: &str, typ: &str| {
        slots
            .get(slot)
            .filter(|e| e.kind == typ)
            .map(|e| e.token.clone())
    };
    if n == 0 || h.levels.len() != n || ground >= n {
        out.offen
            .push("PLAN-Geschosse und Plattendaten sind unvollständig.".into());
        return Ok(out);
    }
    if h.stairs.iter().any(|t| t.lower >= n - 1) {
        return Err("Treppenzuordnung außerhalb der Geschosse.".into());
    }
    let clear = |i: usize| h.levels[i].clear.filter(|c| (0.5..=100.).contains(c));
    let schritt = |i: usize| -> Option<f64> {
        let p = h.levels[i + 1].plate.as_ref()?;
        Some(
            clear(i)?
                + p.slab.filter(|v| (0.12..=0.35).contains(v))?
                + p.finish.filter(|v| *v >= 0.)?,
        )
    };
    let mut z = vec![None; n];
    z[ground] = Some(offset);
    for i in ground + 1..n {
        z[i] = z[i - 1].zip(schritt(i - 1)).map(|(a, b)| a + b)
    }
    for i in (0..ground).rev() {
        z[i] = z[i + 1].zip(schritt(i)).map(|(a, b)| a - b)
    }
    out.z = z.clone();
    for k in 0..=n {
        let dach = k == n;
        let i = k.min(n - 1);
        let Some(ebene) = token(&format!("storey/{i}"), "BUILDINGSTOREY") else {
            out.offen
                .push(format!("Geschossindex {i} · PLAN-Geschosskennung fehlt."));
            continue;
        };
        let Some(p) = (if dach {
            h.roof.as_ref()
        } else {
            h.levels[i].plate.as_ref()
        }) else {
            out.offen.push(format!(
                "{ebene} · {} fehlt.",
                if dach { "Dachplatte" } else { "Geschossplatte" }
            ));
            continue;
        };
        let brutto = flaeche(&p.outline);
        let mut netto = brutto;
        let mut hinweis = String::new();
        let mut loch = None;
        if brutto.is_none() {
            hinweis = "Kontur prüfen.".into()
        }
        if !dach && i > 0 && brutto.is_some() {
            let mut treppen = h.stairs.iter().filter(|t| t.lower == i - 1);
            if let Some(t) = treppen.next() {
                loch = token(&format!("stair/{}", t.lower), "STAIR")
                    .and_then(|id| t.loch(&p.outline, id));
                netto = brutto
                    .zip(loch.as_ref())
                    .map(|(b, l)| b - l.flaeche)
                    .filter(|v| *v > 0.);
                if treppen.next().is_some() {
                    netto = None;
                    loch = None
                }
                if netto.is_none() {
                    hinweis = "Treppenöffnung oder Zuordnung prüfen.".into()
                }
            }
        }
        let slab = p.slab.filter(|v| (0.12..=0.35).contains(v));
        let finish = p.finish.filter(|v| *v >= 0.);
        for boden in [false, true] {
            if boden && (dach || finish == Some(0.)) {
                continue;
            }
            let (slot, kind, art) = if dach {
                ("roof-slab".to_string(), "SLAB", "Dachplatte")
            } else if boden {
                (format!("floor/{i}"), "COVERING", "Fußbodenaufbau")
            } else {
                (
                    format!("slab/{i}"),
                    "SLAB",
                    if i == 0 {
                        "Bodenplatte"
                    } else {
                        "Geschossdecke"
                    },
                )
            };
            let Some(id) = token(&slot, kind) else {
                out.offen
                    .push(format!("{slot} · eindeutige PLAN-Zuordnung fehlt."));
                continue;
            };
            let dicke = if boden { finish } else { slab };
            let (uk, ok) = if dach {
                let u = z[i].zip(clear(i)).map(|(a, b)| a + b);
                (u, u.zip(slab).map(|(a, b)| a + b))
            } else {
                let roh = z[i].zip(finish).map(|(a, b)| a - b);
                if boden {
                    (roh, z[i])
                } else {
                    (roh.zip(slab).map(|(a, b)| a - b), roh)
                }
            };
            let mut grund = hinweis.clone();
            if dicke.is_none() {
                grund.push_str(" Dicke offen.")
            }
            if dach && p.finish.is_some_and(|v| v != 0.) {
                grund.push_str(" Dachaufbau widerspricht Rohdecke.");
                netto = None
            }
            out.teile.push(Platte {
                grenzen: crate::bim::grenzen(&p.outline),
                id,
                slot,
                geschoss: i,
                ebene: ebene.clone(),
                art: art.into(),
                kontur: crate::kalkulation::kennung(&p.outline),
                brutto,
                loch: loch.clone(),
                netto,
                dicke,
                ok,
                uk,
                ffb: z[i],
                lichte_hoehe: clear(i),
                belag: if boden { p.top } else { None },
                estrich: if boden { p.screed } else { None },
                hinweis: grund,
            });
        }
    }
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        fach::{Fach, Position},
        plan::Plan,
    };
    use serde_json::{json, Value};
    pub fn kopf() -> Value {
        let platte = json!({"outline":[{"x":0.0,"y":0.0},{"x":10.0,"y":0.0},{"x":10.0,"y":6.0},{"x":0.0,"y":6.0}],"slab":0.2,"finish":0.1,"screed":0.06,"top":0.02});
        let mut dach = platte.clone();
        for k in ["finish", "screed", "top"] {
            dach[k] = json!(0.0)
        }
        let mut other = vec![];
        for (slot, kind, token) in [
            ("storey/0", "BUILDINGSTOREY", "storey/1"),
            ("storey/1", "BUILDINGSTOREY", "storey/0"),
            ("slab/0", "SLAB", "slab/1"),
            ("slab/1", "SLAB", "slab/0"),
            ("floor/0", "COVERING", "floor/1"),
            ("floor/1", "COVERING", "floor/0"),
            ("stair/0", "STAIR", "stair/0"),
            ("roof-slab", "SLAB", "roof-slab"),
            ("roof", "ROOF", "roof"),
        ] {
            other.push(json!({"slot":slot,"kind":kind,"token":token}))
        }
        json!({"book":{"meta":{"project":"Leseprobe","uid":"LOCAL-1","revision":"D"},"house":{"active":0,"datum":{"ground":1,"offset":0.4},"levels":[{"clear":3.0,"plate":platte},{"clear":2.7,"plate":platte}],"roof":dach,"stairs":[{"lower":0,"start":{"x":2.0,"y":2.0},"end":{"x":6.0,"y":2.0},"width":1.0,"rises":17,"covered":4,"margin":0.05}]}},"levels":[[1],[]],"other":other})
    }
    pub fn daten(k: &Value) -> Result<Bestand, String> {
        lesen(
            &serde_json::from_value(k["book"]["house"].clone()).unwrap(),
            &serde_json::from_value::<Vec<Eintrag>>(k["other"].clone()).unwrap(),
            2,
            1,
            0.4,
            BTreeSet::new(),
        )
    }
    #[test]
    fn mengenwechsel_und_zuordnung() {
        let mut k = kopf();
        let mut p = Plan::lokal("Test".into(), "L".into());
        p.platten = daten(&k).unwrap();
        let mut f = Fach {
            basis: Some(p.bezug.clone()),
            ..Default::default()
        };
        for u in ["m²", "m³"] {
            let mut z = Position {
                code: u.into(),
                einheit: u.into(),
                ..Default::default()
            };
            z.objektmenge(&p, "slab/0", true);
            f.positionen.push(z);
        }
        f.validieren(&p).unwrap();
        let mut doppelt = f.positionen[0].clone();
        doppelt.code = "Z".into();
        doppelt.einheit = "m2".into();
        doppelt.objektmenge(&p, "slab/0", true);
        f.positionen.push(doppelt);
        assert!(f.validieren(&p).is_err());
        f.positionen.pop();
        f.positionen[1].c.menge = "12".into();
        f.positionen[1].manuell = true;
        k["book"]["house"]["levels"][1]["plate"]["slab"] = json!(0.25);
        p.platten = daten(&k).unwrap();
        p.bezug.revision = "Neu".into();
        assert_eq!(f.revision(&p), 1);
        assert!(f.positionen[1].konflikt);
        assert_eq!(f.positionen[1].c.menge, "12");
        assert_eq!(f.positionen[1].planwert(), Some("14.175"));
        assert_eq!(f.revision(&p), 0);
        k["book"]["house"]["stairs"][0]["end"]["x"] = json!(12.);
        assert!(daten(&k).unwrap().teile[2].netto.is_none());
        k["other"][0]["token"] = json!("storey/0");
        assert!(daten(&k).is_err());
    }
}
