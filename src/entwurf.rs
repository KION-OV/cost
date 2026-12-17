//! Lokale, an Projekt und Revisionsprüfwert gebundene Facharbeit.
use crate::{
    fach::Fach,
    plan::{Bezug, Plan},
    profil,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
};
const LIMIT: u64 = 32 * 1024 * 1024;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Stand {
    pub fach: Fach,
    pub notiz: String,
    pub markierung: Option<String>,
    pub vorschlag: Option<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Datei {
    #[serde(default)]
    lokal: Option<String>,
    format: String,
    modul: String,
    quelle: Bezug,
    entwurf: Stand,
}
fn pruefen(p: &Plan, s: &Stand) -> Result<(), String> {
    if p.bezug.projekt_id.trim().is_empty() {
        return Err("Zuerst ein Kostenprojekt anlegen.".into());
    }
    if s.notiz.len() > 60_000 || s.vorschlag.as_ref().is_some_and(|s| s.len() > 60_000) {
        return Err("Der Text umfasst mehr als 60.000 Bytes.".into());
    }
    if s.markierung.as_ref().is_some_and(|k| p.index(k).is_none()) {
        return Err("Die Objektkennung fehlt im geladenen Modell.".into());
    }
    s.fach.validieren(p)?;
    Ok(())
}
pub fn lesen(path: &Path, p: &Plan) -> Result<Stand, String> {
    let (neu, s) = laden(path, p)?;
    if neu.is_some_and(|n| n.bezug != p.bezug) {
        return Err("Projekt weicht ab.".into());
    }
    Ok(s)
}
pub fn laden(path: &Path, p: &Plan) -> Result<(Option<Plan>, Stand), String> {
    oeffnen(path, p, false)
}
pub fn oeffnen(path: &Path, p: &Plan, weiter: bool) -> Result<(Option<Plan>, Stand), String> {
    let f = fs::File::open(path).map_err(|e| e.to_string())?;
    if !f.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("Bitte eine reguläre Datei wählen.".into());
    }
    let mut b = Vec::new();
    f.take(LIMIT + 1)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    if b.len() as u64 > LIMIT {
        return Err("Der Fachentwurf ist größer als 32 MiB.".into());
    }
    let mut data: Datei = serde_json::from_slice(&b)
        .map_err(|_| format!("Kein gültiger {}-Entwurf.", profil::NAME))?;
    if data.format != "kionov.fach/1" || data.modul != profil::ID {
        return Err("Der Entwurf gehört zu einer anderen Anwendung oder Formatversion.".into());
    }
    if weiter {
        if data.lokal.is_some() || !p.enthaelt(&data.quelle) {
            return Err(
                "Dieser Entwurf gehört nicht zu einem Vorgänger des geöffneten Modells.".into(),
            );
        }
        let n = data.entwurf.fach.revision(p);
        data.entwurf.markierung = None;
        data.entwurf.vorschlag = None;
        data.entwurf.fach.buch.protokoll.push(format!(
            "{} → {} · {} Mengen neu",
            data.quelle.revision, p.bezug.revision, n
        ));
        data.quelle = p.bezug.clone();
    }
    let neu = data
        .lokal
        .map(|name| Plan::lokal(name, data.quelle.projekt_id.clone()));
    let p = neu.as_ref().unwrap_or(p);
    if p.bezug != data.quelle {
        return Err(
            "Projekt oder Revision weichen ab. Öffne zuerst den zugehörigen PLAN-Stand.".into(),
        );
    }
    pruefen(p, &data.entwurf)?;
    Ok((neu, data.entwurf))
}
pub fn speichern(path: &Path, p: &Plan, s: &Stand) -> Result<(), String> {
    if !path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("json"))
    {
        return Err("Bitte einen neuen Dateinamen mit der Endung .json verwenden.".into());
    }
    pruefen(p, s)?;
    let data = Datei {
        lokal: p.eigen().then(|| p.name.clone()),
        format: "kionov.fach/1".into(),
        modul: profil::ID.into(),
        quelle: p.bezug.clone(),
        entwurf: s.clone(),
    };
    let b = serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?;
    if b.len() as u64 > LIMIT {
        return Err("Der Entwurf ist zu groß.".into());
    }
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("Bitte einen neuen Namen wählen. {e}"))?;
    let result = f.write_all(&b).and_then(|_| f.sync_all());
    drop(f);
    result.map_err(|e| {
        format!("Speichern fehlgeschlagen. Die neue Datei kann unvollständig sein. {e}")
    })?;
    if &lesen(path, p)? != s {
        return Err("Beim Wiederlesen ist eine Abweichung aufgefallen.".into());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn getrennte_entwuerfe() {
        let mut p = Plan::beispiel();
        let file = std::env::temp_dir().join(format!(
            "{}-{}-{:?}.json",
            profil::ID,
            std::process::id(),
            std::thread::current().id()
        ));
        let mut s = Stand {
            notiz: "Außenwand – Handnotiz".into(),
            markierung: Some("UZ-04".into()),
            ..Default::default()
        };
        s.fach = Fach::neu(&p);
        s.fach.anwenden(&p).unwrap();
        speichern(&file, &p, &s).unwrap();
        assert_eq!(lesen(&file, &p).unwrap(), s);
        assert!(speichern(&file, &p, &Stand::default()).is_err());
        let mut bad = s.clone();
        bad.markierung = Some("fehlt".into());
        assert!(pruefen(&p, &bad).is_err());
        p.bezug.revision = "P28".into();
        assert!(lesen(&file, &p).is_err());
        fs::remove_file(file).unwrap()
    }
}
