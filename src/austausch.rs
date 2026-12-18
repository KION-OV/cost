//! Austausch von Nettopreisen und Angebotsblättern. Keine automatische Vergabe.
use crate::{
    fach::*,
    kalkulation::{kennung, Tarif},
    plan::Plan,
};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fs, io::Write, path::Path};
const KOPF: [&str; 17] = [
    "Region",
    "Code",
    "Gewerk",
    "Position",
    "Einheit",
    "Waehrung",
    "Netto",
    "Preis",
    "Preisstand",
    "GueltigBis",
    "Beleg",
    "Firma",
    "Menge",
    "Basis",
    "Herkunft",
    "Vorgaenger",
    "Rechnung",
];
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Liste {
    format: String,
    waehrung: String,
    netto: bool,
    preise: Vec<Tarif>,
}
fn basis(p: &Plan, z: &Position) -> String {
    kennung(&(
        &p.bezug,
        &z.code,
        &z.gewerk,
        &z.name,
        &z.einheit,
        &z.c.menge,
        &z.phase,
        &z.waehrung,
    ))
}
fn zeile(v: &[&str]) -> Ergebnis<String> {
    if v.iter()
        .any(|s| s.contains(['\n', '\r']) || s.trim_start().starts_with(['=', '+', '-', '@']))
    {
        return Err(
            "Zeilenumbrüche und führende Formelzeichen sind in CSV-Feldern nicht erlaubt.".into(),
        );
    }
    Ok(v.iter()
        .map(|s| format!("\"{}\"", s.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(";")
        + "\r\n")
}
fn preis_csv(werte: &[Tarif]) -> Ergebnis<String> {
    let mut out = format!("\u{feff}{}\r\n", KOPF.join(";"));
    for t in werte {
        out.push_str(&zeile(&[
            &t.region,
            &t.code,
            &t.gewerk,
            &t.name,
            &t.einheit,
            "EUR",
            "ja",
            &t.preis,
            &t.stand,
            &t.bis,
            &t.beleg,
            &t.firma,
            "",
            "",
            &t.herkunft,
            &t.vorgaenger,
            &t.rechnung,
        ])?)
    }
    Ok(out)
}
pub fn anfrage(f: &Fach, p: &Plan) -> Ergebnis<String> {
    if f.positionen.is_empty() || f.region.trim().is_empty() {
        return Err("Zuerst Projektregion und LV angeben.".into());
    }
    let mut out = format!("\u{feff}{}\r\n", KOPF.join(";"));
    for z in &f.positionen {
        if z.gewerk.trim().is_empty()
            || z.name.trim().is_empty()
            || z.waehrung != "EUR"
            || z.einheit.is_empty()
            || z.konflikt
            || dezimal(&z.c.menge, 3).is_none()
        {
            return Err(format!(
                "{} · Vor der Anfrage Leistung, Menge, Konflikte und Einheit prüfen.",
                z.code
            ));
        }
        out.push_str(&zeile(&[
            &f.region,
            &z.code,
            &z.gewerk,
            &z.name,
            &z.einheit,
            "EUR",
            "ja",
            "",
            "",
            "",
            "",
            "",
            &z.c.menge,
            &basis(p, z),
            "",
            "",
            "",
        ])?);
    }
    Ok(out)
}
pub fn schreiben(path: &Path, text: &str, ext: &str) -> Ergebnis<()> {
    if !path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case(ext))
    {
        return Err(format!("Eine neue .{ext}-Datei wählen."));
    }
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    file.write_all(text.as_bytes())
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())?;
    drop(file);
    if fs::read(path).map_err(|e| e.to_string())? != text.as_bytes() {
        return Err("Ausgabe weicht beim Wiederlesen ab.".into());
    }
    Ok(())
}
pub fn preise(path: &Path, werte: Vec<Tarif>) -> Ergebnis<()> {
    if werte.is_empty() {
        return Err("Keine aktiven Preise vorhanden.".into());
    }
    if path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("json"))
    {
        let text = serde_json::to_string_pretty(&Liste {
            format: "kionov.cost.preise/1".into(),
            waehrung: "EUR".into(),
            netto: true,
            preise: werte,
        })
        .map_err(|e| e.to_string())?;
        schreiben(path, &text, "json")
    } else {
        schreiben(path, &preis_csv(&werte)?, "csv")
    }
}
fn csv(text: &str, name: &str, angebot: bool) -> Ergebnis<Vec<(Tarif, String, String)>> {
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    let h = lines.next().ok_or("Datei ist leer.")?;
    let sep = if h.contains('\t') {
        '\t'
    } else if h.contains(';') {
        ';'
    } else {
        ','
    };
    let kopf = crate::lv::felder(h, sep)?;
    let map = KOPF.map(|s| kopf.iter().position(|k| k.eq_ignore_ascii_case(s)));
    if map[..11].iter().any(Option::is_none)
        || kopf
            .iter()
            .map(|s| s.to_lowercase())
            .collect::<BTreeSet<_>>()
            .len()
            != kopf.len()
    {
        return Err(format!(
            "Spalten prüfen. Erwartet werden {}",
            KOPF.join(", ")
        ));
    }
    let mut out = vec![];
    let hash = kennung(&text);
    for (n, line) in lines.enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let row = crate::lv::felder(line, sep)?;
        if row.len() != kopf.len() {
            return Err(format!("Spalten in Zeile {} prüfen.", n + 2));
        }
        let s = |i: usize| map[i].map(|j| row[j].clone()).unwrap_or_default();
        if angebot && s(7).is_empty() {
            continue;
        }
        if s(5) != "EUR" || !s(6).eq_ignore_ascii_case("ja") {
            return Err(format!("Zeile {} · Nur EUR netto zulässig.", n + 2));
        }
        let t = Tarif {
            region: s(0),
            code: s(1),
            gewerk: s(2),
            name: s(3),
            einheit: s(4),
            preis: s(7),
            stand: s(8),
            bis: s(9),
            beleg: s(10),
            firma: s(11),
            herkunft: format!("{} · {} Zeile {} · {}", s(14), name, n + 2, &hash[..16]),
            vorgaenger: s(15),
            rechnung: s(16),
            angebotsmenge: if angebot { s(12) } else { String::new() },
        };
        t.pruefen().map_err(|e| format!("Zeile {} · {e}", n + 2))?;
        out.push((t, s(12), s(13)));
    }
    if out.is_empty() || out.len() > 50000 {
        return Err("Erwartet werden 1 bis 50.000 bepreiste Zeilen.".into());
    }
    Ok(out)
}
fn lesen(path: &Path) -> Ergebnis<String> {
    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > 32 * 1024 * 1024 {
        return Err("Reguläre Textdatei bis 32 MiB wählen.".into());
    }
    fs::read_to_string(path).map_err(|e| e.to_string())
}
pub fn preise_lesen(path: &Path) -> Ergebnis<Vec<Tarif>> {
    let text = lesen(path)?;
    if path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("json"))
    {
        let l: Liste = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        if l.preise.iter().any(|t| !t.angebotsmenge.is_empty()) {
            return Err("Mengengebundene Angebote über das Angebotsblatt einlesen.".into());
        }
        if l.format != "kionov.cost.preise/1"
            || !l.netto
            || l.waehrung != "EUR"
            || l.preise.is_empty()
            || l.preise.len() > 50000
        {
            return Err("Keine gültige Nettopreisliste.".into());
        }
        for t in &l.preise {
            t.pruefen()?
        }
        Ok(l.preise)
    } else {
        Ok(csv(
            &text,
            &path.file_name().unwrap_or_default().to_string_lossy(),
            false,
        )?
        .into_iter()
        .map(|(t, _, _)| t)
        .collect())
    }
}
pub struct Eingang {
    werte: Vec<(Tarif, String, String)>,
}
impl Eingang {
    pub fn laden(path: &Path) -> Ergebnis<Self> {
        Ok(Self {
            werte: csv(
                &lesen(path)?,
                &path.file_name().unwrap_or_default().to_string_lossy(),
                true,
            )?,
        })
    }
    fn pruefen(&self, f: &Fach, p: &Plan) -> Ergebnis<(Fach, usize)> {
        let mut neu = f.clone();
        let mut n = 0;
        for (t, menge, b) in &self.werte {
            let z = neu
                .positionen
                .iter_mut()
                .find(|z| z.code == t.code)
                .ok_or_else(|| format!("{} fehlt im LV.", t.code))?;
            if z.konflikt
                || dezimal(menge, 3).is_none()
                || b.is_empty()
                || *b != basis(p, z)
                || t.name != z.name
                || dezimal(menge, 3) != dezimal(&z.c.menge, 3)
                || t.region != f.region
            {
                return Err(format!("{} · Angebotsbasis {} weicht von {} ab. Blatt {} {}, aktuell {} {} · {}. Neues Blatt anfordern oder Angebot manuell prüfen.",t.code,b.chars().take(12).collect::<String>(),&basis(p,z)[..12],menge,t.einheit,z.c.menge,z.einheit,p.bezug.revision));
            }
            if z.offerte(t.clone())? {
                n += 1
            }
        }
        Ok((neu, n))
    }
    pub fn zeigen(&self, ui: &mut Ui, f: &mut Fach, p: &Plan) -> bool {
        ui.strong("Angebotsvergleich · vor der Übernahme prüfen");
        ScrollArea::vertical()
            .id_salt("eingang")
            .max_height(240.)
            .show(ui, |ui| {
                for (t, q, _) in &self.werte {
                    ui.label(format!(
                        "{} · {} · {} {} × {} EUR · {} bis {} · {}",
                        t.code, t.firma, q, t.einheit, t.preis, t.stand, t.bis, t.beleg
                    ));
                }
            });
        match self.pruefen(f, p) {
            Ok((neu, n)) => {
                ui.label(format!(
                    "{n} neue Angebote · {} bereits vorhanden",
                    self.werte.len() - n
                ));
                if n > 0 && ui.button("In den Preisspiegel übernehmen").clicked() {
                    *f = neu;
                    return true;
                }
            }
            Err(e) => {
                ui.colored_label(crate::design::WARNUNG, e);
            }
        }
        ui.button("Schließen").clicked()
    }
}
fn html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
pub fn bericht(p: &Plan, f: &Fach) -> Ergebnis<String> {
    f.validieren(p)?;
    if f.positionen.is_empty() {
        return Err("LV fehlt.".into());
    }
    let s = f.summe();
    let mut out=String::from("<!doctype html><html lang=de><meta charset=utf-8><title>KIONOV.cost · Kostenvergleich</title><style>@page{size:A4 landscape;margin:12mm}body{font:14px system-ui;color:#112033;max-width:1280px;margin:auto;padding:2em}h2{color:#176965}table{width:100%;border-collapse:collapse;font-variant-numeric:tabular-nums}th,td{text-align:right;padding:7px;border-bottom:1px solid #ccd6da}th:first-child,td:first-child{text-align:left}th{background:#edf3f4}section{break-inside:avoid;border-top:2px solid #b9d1d2;margin-top:1.6em}p,td{overflow-wrap:anywhere}strong{color:#875020}</style>");
    out.push_str(&format!("<h1>{} · Kostenvergleich</h1><p>KIONOV.cost · {} · {} · {} · EUR netto · {} · {}</p><p>Projekt {} · Prüfwert {}</p>",html(&p.name),html(&f.region),html(&p.bezug.revision),html(&f.stichtag),if s.offen.is_empty(){"Entwurf"}else{"Vorläufiger Entwurf"},html(f.buch.geprueft.as_deref().unwrap_or("Prüfung offen")),html(&p.bezug.projekt_id),html(&p.bezug.digest)));
    out.push_str("<table><thead><tr><th>Leistung</th><th>Budget</th><th>B</th><th>Mengendifferenz €</th><th>Preisdifferenz €</th><th>Auftragseffekt</th><th>C</th></tr></thead><tbody>");
    let row = |name: &str, w: &Werte| {
        format!(
            "<tr><td>{}</td>{}</tr>",
            html(name),
            [w.budget, w.b, w.menge, w.preis, w.auftragseffekt, w.c]
                .iter()
                .map(|v| format!("<td>{}</td>", euro(*v)))
                .collect::<String>()
        )
    };
    for z in &f.positionen {
        out.push_str(&row(
            &format!("{} · {}", z.code, z.name),
            &z.projektwerte(&f.stichtag, &f.region),
        ))
    }
    out.push_str(&row(
        if s.offen.is_empty() {
            "Summe"
        } else {
            "Vorläufige Teilsummen"
        },
        &s,
    ));
    out.push_str("</tbody></table><p>Pro Position auf Cent gerundet. Zuerst Menge zum bisherigen Preis, danach Preis zur neuen Menge. C deckt mindestens Ist und Restbindung. Offene Werte fehlen in der jeweiligen Teilsumme.</p>");
    out.push_str(&format!("<p>{}</p>", html(&f.kontrolle().text())));
    for r in f.rechnungssummen().unwrap_or_default() {
        out.push_str(&format!("<p>{}</p>", html(&r.text())));
    }
    for msg in &s.offen {
        out.push_str(&format!("<p><strong>{}</strong></p>", html(msg)))
    }
    for z in &f.positionen {
        let w = z.projektwerte(&f.stichtag, &f.region);
        out.push_str(&format!("<section><h2>{} · {} · {}</h2><p>B {} {} × {} EUR · C {} {} × {} EUR = {} · Prognose {}</p><p>Menge {} · LV {} / {} · Preis {} · {} bis {}</p>",html(&z.code),html(&z.gewerk),html(&z.name),html(&z.b.menge),html(&z.einheit),html(&z.b.preis),html(&z.c.menge),html(&z.einheit),html(&z.c.preis),euro(w.kalkuliert),euro(w.c),html(&z.quelle()),html(&z.datei),z.zeile,html(&z.c.beleg),html(&z.c.stand),html(&z.c.bis)));
        out.push_str(&format!(
            "<p>{}</p>",
            html(&z.kostenvergleich(&f.stichtag, &f.region))
        ));
        for zeile in z.journaltext() {
            out.push_str(&format!("<p>{}</p>", html(&zeile)));
        }
        for zeile in z.preisbericht() {
            out.push_str(&format!("<p>{}</p>", html(&zeile)));
        }
        if let Some(t) = &z.c.quelle {
            out.push_str(&format!(
                "<p>{} · {} · {} · {}</p>",
                html(&t.herkunft),
                html(&t.rechnung),
                html(&t.beleg),
                t.id()
            ))
        }
        if let Some(m) = &z.messung {
            if let Some(t) = &m.platte {
                out.push_str(&format!(
                    "<p>PLAN · {} · {} · {} · {} · Kontur {}</p>",
                    html(&m.bezug.revision),
                    html(&t.ebene),
                    html(&t.slot),
                    html(&t.text()),
                    html(&t.kontur)
                ));
            }
        }
        if let Some(a) = &z.regel {
            out.push_str(&format!(
                "<p>Wände {} · {:.3} m² − {:.3} m² · {}</p>",
                html(&z.waende.iter().cloned().collect::<Vec<_>>().join(", ")),
                a.brutto,
                a.abzug,
                html(&a.quelle.revision)
            ))
        }
        for x in &z.offerten {
            out.push_str(&format!(
                "<p>Angebot {} · {} · {} EUR/{} · {} bis {}</p>",
                html(&x.firma),
                html(&x.beleg),
                html(&x.preis),
                html(&x.einheit),
                html(&x.stand),
                html(&x.bis)
            ))
        }
        for x in &z.posten {
            out.push_str(&format!(
                "<p>{:?} {} · {} · {} · {} · {} EUR</p>",
                x.art,
                html(&x.nummer),
                html(&x.firma),
                html(&x.auftrag),
                html(&x.datum),
                html(&x.betrag)
            ))
        }
        if let Ok(b) = z.bindung() {
            out.push_str(&format!(
                "<p>Ist {} · Restbindung {} · weitere Restkosten {}</p>",
                euro(Some(b.ist)),
                euro(Some(b.rest)),
                if z.restkosten.is_empty() {
                    "aus Kalkulation".into()
                } else {
                    euro(dezimal(&z.restkosten, 2))
                }
            ))
        }
        out.push_str("</section>");
    }
    for w in &f.wechsel {
        out.push_str(&format!(
            "<p>{} · {} → {} · {} → {} {} · {}</p>",
            html(&w.code),
            html(&w.alt.revision),
            html(&w.neu.revision),
            html(w.vorher.as_deref().unwrap_or("offen")),
            html(w.nachher.as_deref().unwrap_or("offen")),
            html(&w.einheit),
            html(&w.entscheidung)
        ))
    }
    out.push_str("</html>");
    Ok(out)
}

#[cfg(test)]
#[test]
fn angebot_zu_auftrag_und_mengenwechsel() {
    use crate::projekt::{Art, Posten};
    let p = Plan::lokal("Bau <A>".into(), "haus".into());
    let mut f = Fach {
        region: "Deutschland".into(),
        stichtag: "2026-10-01".into(),
        ..Default::default()
    };
    f.import("LV.csv","Code;Gewerk;Position;Budget;MengeB;PreisB;Einheit;Preiseinheit;Waehrung;Preisstand;GueltigBis;Beleg\nD;Dach;Dämmung;200;4;25;m²;m²;EUR;2026-01-01;2026-12-31;K1",&p).unwrap();
    let blank = anfrage(&f, &p).unwrap();
    assert!(!blank.contains("K1"));
    let mut row = crate::lv::felder(blank.lines().nth(1).unwrap(), ';').unwrap();
    for (i, s) in ["30", "2026-03-01", "2026-12-31", "A1", "Firma"]
        .into_iter()
        .enumerate()
    {
        row[i + 7] = s.into()
    }
    let text = format!("{}\n{}", KOPF.join(";"), row.join(";"));
    let eingang = Eingang {
        werte: csv(&text, "A.csv", true).unwrap(),
    };
    let (mut f, n) = eingang.pruefen(&f, &p).unwrap();
    assert_eq!(n, 1);
    assert_eq!(eingang.pruefen(&f, &p).unwrap().1, 0);
    let t = f.positionen[0].offerten[0].clone();
    let v: crate::astra::Vorschlag =
        serde_json::from_value(serde_json::json!({"grund":"Beleg A1","angebot":1})).unwrap();
    assert_eq!(v.vorschau(&f, 0).unwrap().summe().c, Some(12000));
    let z = &mut f.positionen[0];
    z.aus_angebot(&t, &f.region, "V1", "2026-04-01", "4")
        .unwrap();
    z.posten.push(Posten {
        art: Art::Rechnung,
        auftrag: "V1".into(),
        nummer: "R1".into(),
        betrag: "50".into(),
        datum: "2026-05-01".into(),
        ..Default::default()
    });
    assert_eq!(f.summe().auftragseffekt, Some(2000));
    f.positionen[0].restkosten = "10".into();
    assert_eq!(f.summe().c, Some(13000));
    assert!(bericht(&p, &f).unwrap().contains("Bau &lt;A&gt;"));
    f.preisvorschau(0, &t).unwrap();
    f.positionen[0].c.menge = "5".into();
    assert!(eingang.pruefen(&f, &p).is_err());
    assert_eq!(f.summe().c, None);
    let mut tarif = t;
    tarif.angebotsmenge.clear();
    let neu = tarif
        .fortschreiben("1,2", "2026-11-01", "2027-01-01", "A2")
        .unwrap();
    let liste = preis_csv(std::slice::from_ref(&neu)).unwrap();
    assert!(csv(&liste, "liste.csv", false).unwrap()[0]
        .0
        .identisch(&neu));
}
