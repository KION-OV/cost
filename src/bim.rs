//! PLAN BIM-12 und BIM-10. Die Konturprüfung bleibt dieselbe wie für Rohplatten.
use crate::{
    kalkulation::kennung,
    plan::Pt,
    platten::{flaeche, kanten, Bestand, Eintrag, Platte},
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
type R<T> = Result<T, String>;
#[derive(Deserialize, Default)]
pub struct Decken {
    #[serde(default)]
    liste: BTreeMap<u32, Value>,
}
#[derive(Deserialize)]
struct Decke {
    id: u32,
    ebene: usize,
    typ: Typ,
    kontur: Vec<Pt>,
    unterkante: f64,
    #[serde(default)]
    gefaelle: Vec<Neigung>,
    #[serde(default)]
    oeffnungen: Vec<Loch>,
    #[serde(default)]
    raender: Vec<Rand>,
}
#[derive(Deserialize)]
struct Typ {
    id: String,
    name: String,
    schichten: Vec<Schicht>,
}
#[derive(Deserialize)]
struct Schicht {
    rolle: String,
    stoff: String,
    dicke: f64,
}
#[derive(Deserialize)]
struct Loch {
    id: u32,
    kontur: Vec<Pt>,
    schichten: Option<Vec<usize>>,
}
#[derive(Deserialize)]
struct Neigung {
    schicht: usize,
    tiefpunkt: Pt,
    richtung: Pt,
    neigung: f64,
}
#[derive(Deserialize)]
struct Rand {
    kante: usize,
    schicht: usize,
    art: Value,
}
fn diff(a: Pt, b: Pt) -> Pt {
    Pt {
        x: a.x - b.x,
        y: a.y - b.y,
    }
}
fn plus(a: Pt, b: Pt, s: f64) -> Pt {
    Pt {
        x: a.x + b.x * s,
        y: a.y + b.y * s,
    }
}
fn cross(a: Pt, b: Pt) -> f64 {
    a.x * b.y - a.y * b.x
}
fn signed(p: &[Pt]) -> f64 {
    kanten(p).map(|(a, b)| cross(a, b)).sum::<f64>() / 2.
}
fn umriss(d: &Decke, i: usize) -> R<Vec<Pt>> {
    let n = d.kontur.len();
    let mut shift = vec![0.; n];
    let mut belegt = BTreeSet::new();
    for r in &d.raender {
        if r.kante >= n || r.schicht >= d.typ.schichten.len() {
            return Err("Unbekannter Schicht- oder Kantenbezug.".into());
        }
        if r.schicht != i {
            continue;
        }
        if !belegt.insert(r.kante) {
            return Err("Doppelter Randanschluss.".into());
        }
        let a = &r.art;
        let (betrag, vorzeichen) = match a["art"].as_str() {
            Some("buendig") => (0., 1.),
            Some("ruecksprung") => (a["abstand"].as_f64().ok_or("Randabstand fehlt.")?, 1.),
            Some("randstreifen") => (a["dicke"].as_f64().ok_or("Randdicke fehlt.")?, 1.),
            Some("ueberstand") => (a["mass"].as_f64().ok_or("Überstand fehlt.")?, -1.),
            _ => return Err("Unbekannter Randanschluss.".into()),
        };
        if !(0.0..=0.5).contains(&betrag) {
            return Err("Randanschluss außerhalb des PLAN-Bereichs.".into());
        }
        shift[r.kante] = betrag * vorzeichen;
    }
    let sinn = signed(&d.kontur).signum();
    let linien = kanten(&d.kontur)
        .enumerate()
        .map(|(j, (a, b))| {
            let t = diff(b, a);
            let l = t.x.hypot(t.y);
            let u = Pt {
                x: t.x / l,
                y: t.y / l,
            };
            let v = Pt {
                x: -u.y * sinn,
                y: u.x * sinn,
            };
            (plus(a, v, shift[j]), u, v)
        })
        .collect::<Vec<_>>();
    let mut ring = vec![];
    for j in 0..n {
        let k = (j + n - 1) % n;
        let (a, u, norm) = linien[k];
        let (b, v, _) = linien[j];
        let det = cross(u, v);
        if det.abs() < 1e-9 {
            ring.push(plus(d.kontur[j], norm, shift[k]));
            if (shift[j] - shift[k]).abs() > 1e-8 {
                ring.push(b)
            }
        } else {
            ring.push(plus(a, u, cross(diff(b, a), v) / det))
        }
    }
    if flaeche(&ring).is_none() || signed(&ring) * sinn <= 1e-8 {
        return Err("Randversatz erzeugt ungültige Schichtkontur.".into());
    }
    Ok(ring)
}
// In jedem Streifen zwischen Eckpunkten und Schnittpunkten sind die Grenzen linear.
// Zwei Gaußpunkte integrieren Fläche und lineares Gefälle einschließlich Lochvereinigung.
fn integral(ringe: &[&[Pt]], hoehe: impl Fn(Pt) -> f64) -> R<(f64, f64)> {
    let edges = ringe
        .iter()
        .enumerate()
        .flat_map(|(j, r)| kanten(r).map(move |(a, b)| (a, b, j)))
        .collect::<Vec<_>>();
    if edges.len() > 1500 {
        return Err("Zu komplexe Kontur für den lokalen Mengennachweis.".into());
    }
    let mut xs = edges.iter().map(|e| e.0.x).collect::<Vec<_>>();
    for (i, &(a, b, g)) in edges.iter().enumerate() {
        let u = diff(b, a);
        for &(c, d, h) in &edges[..i] {
            if g == h {
                continue;
            }
            let v = diff(d, c);
            let det = cross(u, v);
            if det.abs() < 1e-14 {
                continue;
            }
            let t = cross(diff(c, a), v) / det;
            let s = cross(diff(c, a), u) / det;
            if t > 0. && t < 1. && s > 0. && s < 1. {
                xs.push(a.x + t * u.x);
                if xs.len() > 4096 {
                    return Err("Zu viele Konturschnitte.".into());
                }
            }
        }
    }
    xs.sort_by(f64::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 1e-10);
    let (mut area, mut volumen) = (0., 0.);
    for w in xs.windows(2) {
        let h = (w[1] - w[0]) * 0.5;
        for sign in [-1., 1.] {
            let x = w[0] + h + sign * h / 3f64.sqrt();
            let mut ys = vec![];
            for &(a, b, g) in &edges {
                if (a.x > x) != (b.x > x) {
                    ys.push((a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x), g))
                }
            }
            ys.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut inside = vec![false; ringe.len()];
            let mut holes = 0i32;
            for paar in ys.windows(2) {
                let (y, g) = paar[0];
                inside[g] = !inside[g];
                if g > 0 {
                    holes += if inside[g] { 1 } else { -1 }
                }
                if inside[0] && holes == 0 {
                    let a = h * (paar[1].0 - y);
                    area += a;
                    volumen += a * hoehe(Pt {
                        x,
                        y: (y + paar[1].0) / 2.,
                    })
                }
            }
        }
    }
    if area <= 1e-8 || !volumen.is_finite() || volumen <= 0. {
        return Err("Keine positive Nettofläche oder kein positives Volumen.".into());
    }
    Ok((area, volumen))
}
impl Decke {
    fn aufmass(&self, id: u32, pid: &str, other: &[Eintrag], b: &Bestand) -> R<Vec<Platte>> {
        let n = self.typ.schichten.len();
        if self.id != id
            || n == 0
            || n > 16
            || flaeche(&self.kontur).is_none()
            || self.oeffnungen.len() > 64
        {
            return Err("Kennung, Schichten oder Kontur prüfen.".into());
        }
        let slot = format!("decke/{id}");
        let token = other
            .iter()
            .find(|e| e.slot == slot)
            .map(|e| e.token.clone());
        let key = token
            .clone()
            .unwrap_or_else(|| format!("lokal/{pid}/{slot}"));
        let ebene = other
            .iter()
            .find(|e| e.slot == format!("storey/{}", self.ebene) && e.kind == "BUILDINGSTOREY")
            .ok_or("Geschossbezug fehlt.")?;
        let z = b.z.get(self.ebene).ok_or("Geschoss fehlt.")?;
        let mut ids = BTreeSet::new();
        for l in &self.oeffnungen {
            if !ids.insert(l.id)
                || flaeche(&l.kontur).is_none()
                || l.schichten
                    .as_ref()
                    .is_some_and(|s| s.is_empty() || s.iter().any(|j| *j >= n))
            {
                return Err("Öffnungsgeometrie oder Schichtwahl ungültig.".into());
            }
        }
        let mut richtung = vec![None; n];
        for g in &self.gefaelle {
            let l = g.richtung.x.hypot(g.richtung.y);
            if g.schicht >= n
                || l < 1e-8
                || richtung[g.schicht].is_some()
                || !(0.0..=0.05).contains(&g.neigung)
            {
                return Err("Gefälle oder Schichtbezug ungültig.".into());
            }
            richtung[g.schicht] = Some((g.tiefpunkt, g.richtung, g.neigung / l));
        }
        let dicke = |i: usize, p: Pt| {
            self.typ.schichten[i].dicke
                + richtung[i].map_or(0., |(t, u, f)| {
                    let r = diff(p, t);
                    (r.x * u.x + r.y * u.y) * f
                })
        };
        let mut out = vec![];
        for (i, s) in self.typ.schichten.iter().enumerate() {
            let kontur = umriss(self, i)?;
            let mut ringe = vec![kontur.as_slice()];
            let mut loecher = vec![];
            for l in &self.oeffnungen {
                if l.schichten.as_ref().is_none_or(|a| a.contains(&i)) {
                    ringe.push(&l.kontur);
                    loecher.push(l.id)
                }
            }
            let (min, max) = match s.rolle.as_str() {
                "unterdecke" => (0.005, 0.40),
                "tragschicht" => (0.01, 0.5),
                "trittschall" => (0.005, 0.20),
                "estrich" => (0.025, 0.15),
                "belag" => (0.002, 0.05),
                _ => return Err("Unbekannte Schichtrolle.".into()),
            };
            if s.stoff.trim().is_empty()
                || kontur
                    .iter()
                    .any(|&p| dicke(i, p) < min - 1e-9 || dicke(i, p) > max + 1e-9)
            {
                return Err("Material oder Schichtdicke im Gefälle prüfen.".into());
            }
            let (a, v) = integral(&ringe, |p| dicke(i, p))?;
            let unten = |p| self.unterkante + (0..i).map(|j| dicke(j, p)).sum::<f64>();
            let uk = kontur
                .iter()
                .map(|&p| unten(p))
                .fold(f64::INFINITY, f64::min);
            let ok = kontur
                .iter()
                .map(|&p| unten(p) + dicke(i, p))
                .fold(f64::NEG_INFINITY, f64::max);
            let brutto = flaeche(&kontur).unwrap();
            let bezug = format!("{key}/schicht/{i}/{}/{}/{}", self.typ.id, s.rolle, s.stoff);
            let art = format!(
                "BIM-12 · {} · {} · {} {}",
                self.typ.name,
                i + 1,
                s.rolle,
                s.stoff
            );
            let hinweis=format!("{} · Öffnungen {:?} · Abzug {:.3} m² · mittlere Dicke · Höhen als Hüllgrenzen · Gefälle {:.2} %",if token.is_none(){"lokale Fachreferenz"}else{"PLAN-Schichtbezug"},loecher,brutto-a,self.gefaelle.iter().find(|g|g.schicht==i).map_or(0.,|g|g.neigung*100.));
            out.push(Platte {
                grenzen: grenzen(&kontur),
                id: bezug,
                slot: slot.clone(),
                geschoss: self.ebene,
                ebene: ebene.token.clone(),
                art,
                kontur: kennung(&(&ringe, richtung[i], &loecher, s.dicke)),
                brutto: Some(brutto),
                loch: None,
                netto: Some(a),
                dicke: Some(v / a),
                ok: z.map(|x| x + ok),
                uk: z.map(|x| x + uk),
                ffb: *z,
                lichte_hoehe: None,
                belag: None,
                estrich: None,
                hinweis,
            });
        }
        Ok(out)
    }
}
impl Decken {
    pub fn lesen(&self, pid: &str, other: &[Eintrag], b: &mut Bestand) -> R<()> {
        for (&id, v) in &self.liste {
            let r = serde_json::from_value::<Decke>(v.clone())
                .map_err(|e| e.to_string())
                .and_then(|d| d.aufmass(id, pid, other, b));
            match r {
                Ok(teile) => b.teile.extend(teile),
                Err(e) => b.offen.push(format!(
                    "BIM-12 · decke/{id} · {e} Manuelles Aufmaß erforderlich."
                )),
            }
        }
        let mut ids = BTreeSet::new();
        if b.teile.iter().any(|t| !ids.insert(&t.id)) {
            return Err("Mehrdeutige Deckenzuordnung.".into());
        }
        Ok(())
    }
}

#[derive(Default, Deserialize)]
pub struct Volumes {
    #[serde(default)]
    pub forms: BTreeMap<u32, Value>,
}
#[derive(Debug, Clone)]
pub struct Form {
    pub pruefwert: String,
    pub laenge: Option<f64>,
    pub hoehe: Option<f64>,
    pub volumen: Option<f64>,
    pub hinweis: String,
}
impl Form {
    pub fn lesen(v: &Value, key: &str, l: f64, h: f64, d: f64) -> Self {
        let mut result = Form {
            pruefwert: kennung(v),
            laenge: None,
            hoehe: None,
            volumen: None,
            hinweis: "BIM-10 · Profil oder Kennung unklar. Manuelles Aufmaß erforderlich.".into(),
        };
        let (Some(bow), Some(lean)) = (v["bow"].as_f64(), v["lean"].as_f64()) else {
            return result;
        };
        if v["key"].as_str() != Some(key) || l < 0.04 || bow.abs() > 0.49 * l {
            return result;
        }
        let achse = if bow.abs() < 1e-8 {
            l
        } else {
            4. * (2. * bow / l).atan() * (l * l + 4. * bow * bow) / (8. * bow)
        };
        result.laenge = Some(achse);
        if !v["head"].is_null() || lean.abs() > 1e-8 {
            result.hinweis="BIM-10 · Dachverschnitt oder Neigung. Nur die Achslänge ist belegt. Fläche und Volumen manuell nachweisen.".into();
            return result;
        }
        if ["end_height", "end_depth"]
            .iter()
            .any(|&f| !v[f].is_null() && !v[f].is_number())
        {
            return result;
        }
        let h1 = v["end_height"].as_f64().unwrap_or(h);
        let d1 = v["end_depth"].as_f64().unwrap_or(d);
        if !(0.05..=100.).contains(&h1) || !(0.025..=3.).contains(&d1) {
            return result;
        }
        result.volumen = Some(achse * (2. * h * d + h * d1 + h1 * d + 2. * h1 * d1) / 6.);
        result.hinweis = format!(
            "BIM-10 · Achse {:.3} m · Höhe {:.3} → {:.3} m · Dicke {:.3} → {:.3} m",
            achse, h, h1, d, d1
        );
        if v["openings"].as_object().is_some_and(|o| !o.is_empty()) || bow.abs() > 1e-8 {
            result
                .hinweis
                .push_str(" · Bogen oder Laibung. Fassadenfläche manuell nachweisen.");
        } else {
            result.hoehe = Some((h + h1) / 2.)
        }
        result
    }
}
impl Platte {
    pub fn mehrschichtig(&self) -> bool {
        self.slot.starts_with("decke/")
    }
    pub fn kollidiert(&self, b: &Self) -> bool {
        if self.ebene != b.ebene
            || self.slot == b.slot
            || (!self.mehrschichtig() && !b.mehrschichtig())
        {
            return false;
        }
        if let (Some(x), Some(y), Some(a), Some(c)) = (self.uk, self.ok, b.uk, b.ok) {
            if y <= a + 1e-8 || c <= x + 1e-8 {
                return false;
            }
        }
        match (self.grenzen, b.grenzen) {
            (Some([x, y, u, v]), Some([a, c, d, e])) => x < d && a < u && y < e && c < v,
            _ => true,
        }
    }
}
pub fn grenzen(p: &[Pt]) -> Option<[f64; 4]> {
    let a = p.first()?;
    let mut r = [a.x, a.y, a.x, a.y];
    for a in p {
        r = [r[0].min(a.x), r[1].min(a.y), r[2].max(a.x), r[3].max(a.y)]
    }
    Some(r)
}

#[cfg(test)]
#[test]
fn gefaelle_oeffnungen_und_wand() {
    use serde_json::json;
    let rechteck = |x: f64, y: f64, u: f64, v: f64| json!([{"x":x,"y":y},{"x":u,"y":y},{"x":u,"y":v},{"x":x,"y":v}]);
    let d:Decken=serde_json::from_value(json!({"liste":{"7":{
 "id":7,"ebene":0,"unterkante":-0.3,"kontur":rechteck(0.,0.,4.,3.),
 "typ":{"id":"D","name":"Schichten","schichten":[{"rolle":"tragschicht","stoff":"B","dicke":0.2},{"rolle":"estrich","stoff":"S","dicke":0.04}]},
 "gefaelle":[{"schicht":1,"tiefpunkt":{"x":0.,"y":0.},"richtung":{"x":1.,"y":0.},"neigung":0.01}],
 "oeffnungen":[{"id":1,"kontur":rechteck(1.,1.,2.,2.),"schichten":[1]},{"id":2,"kontur":rechteck(1.5,1.,2.5,2.),"schichten":[1]}],
 "raender":[{"kante":0,"schicht":0,"art":{"art":"ruecksprung","abstand":0.1}}]
 }}})).unwrap();
    let mut b = Bestand {
        z: vec![Some(0.)],
        ..Default::default()
    };
    d.lesen(
        "P",
        &[Eintrag {
            slot: "storey/0".into(),
            kind: "BUILDINGSTOREY".into(),
            token: "EG".into(),
        }],
        &mut b,
    )
    .unwrap();
    assert!(b.offen.is_empty(), "{:?}", b.offen);
    assert!((b.teile[0].mass("m²").unwrap() - 11.6).abs() < 1e-8);
    assert!((b.teile[1].mass("m³").unwrap() - (12. * 0.06 - 1.5 * 0.0575)).abs() < 1e-8);
    let mut v = json!({"key":"W","bow":0.0,"lean":0.0,"end_depth":0.3,"end_height":4.});
    let f = Form::lesen(&v, "W", 6., 2., 0.2);
    assert_eq!(f.hoehe, Some(3.));
    assert!((f.volumen.unwrap() - 4.6).abs() < 1e-8);
    v["head"] = json!({"roof":"R","gap":0.});
    assert!(Form::lesen(&v, "W", 6., 2., 0.2).volumen.is_none());
}
