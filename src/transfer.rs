use crate::{
    fach::{Ergebnis, Fach},
    plan::Plan,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs, io::Write, path::Path};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Auftrag {
    schema_version: String,
    source: String,
    app_id: String,
    project_id: String,
    model_id: String,
    revision_id: String,
    snapshot_hash: String,
    scope: String,
    pub focus: Vec<String>,
    tool: String,
    pub operation_id: String,
}
impl Auftrag {
    pub fn lesen(text: &str, p: &Plan) -> Ergebnis<Self> {
        let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let input = if v["fixtureOnly"] == true && p.bezug.beispiel {
            v["request"].clone()
        } else {
            v.clone()
        };
        let a: Self =
            serde_json::from_value(input).map_err(|e| format!("PLAN-Auftrag ungültig. {e}"))?;
        a.pruefen(p)?;
        if !p.bezug.beispiel && a != Self::aktiv(p)? {
            return Err("Auftrag ist nicht mehr aktiv.".into());
        }
        if v["fixtureOnly"] == true
            && (v["expected"] != a.kopf() || v.as_object().unwrap().len() != 3)
        {
            return Err("Erwartete Rückgabe passt nicht.".into());
        }
        Ok(a)
    }
    fn kopf(&self) -> Value {
        json!({"type":"cost.variance","baseRevision":self.revision_id,"undoRef":self.operation_id,"automaticApproval":false,"automaticPublication":false})
    }
    fn pruefen(&self, p: &Plan) -> Ergebnis<()> {
        if self.schema_version != "kionov.plan-handoff/1"
            || self.source != "KIONOV.plan"
            || self.app_id != "cost"
            || self.scope != "quantities"
            || self.tool != "previewForecast"
            || self.operation_id.trim().is_empty()
        {
            return Err("Kein gültiger COST-Auftrag.".into());
        }
        if !p.bezug.beispiel {
            let b = &p.bezug;
            if p.eigen()
                || self.project_id != b.projekt_id
                || self.model_id.trim().is_empty()
                || self.revision_id != b.revision
                || self.snapshot_hash
                    != crate::planauftrag::snapshot(
                        &b.projekt_id,
                        &self.model_id,
                        &b.revision,
                        &b.digest,
                    )
                || self.focus.iter().collect::<BTreeSet<_>>().len() != self.focus.len()
                || self.focus.iter().any(|id| !p.hat_objekt(id))
            {
                return Err(
                    "PLAN-Auftrag, Fokus und geöffneter Stand stimmen nicht überein.".into(),
                );
            }
            return Ok(());
        }
        #[cfg(not(test))]
        return Err("Testauftrag außerhalb des Tests.".into());
        #[cfg(test)]
        {
            let d: Value = serde_json::from_str(crate::plan::BEISPIEL).unwrap();
            if self.project_id != p.bezug.projekt_id
                || self.model_id != d["base"]["modelId"].as_str().unwrap()
                || self.revision_id != p.bezug.revision
                || self.snapshot_hash != p.bezug.digest
                || self.snapshot_hash != d["snapshotHash"]
                || self.focus.iter().collect::<BTreeSet<_>>().len() != self.focus.len()
                || self.focus.iter().any(|id| {
                    !d["base"]["objects"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|o| o["id"] == *id)
                })
            {
                return Err("Projekt, Modell, Revision, Snapshot oder Auswahl weichen ab.".into());
            }
            Ok(())
        }
    }
    pub fn aktiv(p: &Plan) -> Ergebnis<Self> {
        p.aktuell()?;
        let b = &p.bezug;
        let v = crate::planauftrag::auftrag("cost", &b.projekt_id, &b.revision, &b.digest)?;
        let a: Self = serde_json::from_value(v).map_err(|e| e.to_string())?;
        a.pruefen(p)?;
        Ok(a)
    }
}
impl Fach {
    pub fn validieren(&self, p: &Plan) -> Ergebnis<()> {
        self.pruefe_buch()?;
        for z in self
            .positionen
            .iter()
            .chain(self.buch.staende.iter().flat_map(|s| &s.zeilen))
        {
            z.pruefe_preisstaende()?;
            if z.journal_vorhanden() {
                z.bindung()?;
                z.journal_pruefen(p)?;
            }
            if z.posten
                .iter()
                .any(|b| b.aufwand.is_some() || b.art == crate::projekt::Art::Eigenkosten)
            {
                z.bindung()?;
            }
        }
        for z in &self.positionen {
            for t in z
                .offerten
                .iter()
                .chain(z.c.quelle.iter())
                .chain(z.b.quelle.iter())
            {
                t.pruefen()?
            }
            if z.offerten
                .iter()
                .any(|t| t.firma.trim().is_empty() || t.code != z.code)
            {
                return Err("Angebotsbezug ungültig.".into());
            }
        }
        if !self.gueltig()
            || self.basis.as_ref().is_some_and(|b| {
                b.projekt_id != p.bezug.projekt_id || b.beispiel != p.bezug.beispiel
            })
            || self.positionen.is_empty() != self.basis.is_none()
        {
            return Err("Kostenbasis oder Positionen passen nicht zum Projekt.".into());
        }
        if let Some(a) = &self.auftrag {
            a.pruefen(p)?
        }
        let mut verwendet = BTreeSet::new();
        let mut objekte = BTreeSet::new();
        for z in &self.positionen {
            if let Some(id) = &z.objekt {
                if !objekte.insert((id, crate::kalkulation::einheit(&z.einheit))) {
                    return Err(format!(
                        "{} · Objekt mehrfach mit derselben Einheit verknüpft.",
                        z.code
                    ));
                }
            }

            if z.waende.iter().any(|id| !verwendet.insert(id)) {
                return Err("Doppelte Wandzuordnung.".into());
            }
            if !p.bezug.beispiel {
                if z.objekt.is_some() != z.messung.is_some() {
                    return Err("Objektbezug unvollständig.".into());
                }
                if let Some(m) = &z.messung {
                    let mut test = z.clone();
                    if m.bezug.projekt_id != p.bezug.projekt_id
                        || m.bezug.beispiel
                        || z.objekt.as_ref() != Some(&m.id)
                        || !z.waende.is_empty()
                        || test.aktualisieren(p, false)
                        || test.messung != z.messung
                        || (!z.manuell && m.wert.as_deref().unwrap_or_default() != z.c.menge)
                    {
                        return Err("Objektbezug oder Menge passt nicht zum PLAN-Stand.".into());
                    }
                }
            }
            if z.waende.is_empty() != z.regel.is_none() {
                return Err("Wandzuordnung fehlt.".into());
            }
            if let Some(r) = &z.regel {
                let mut copy = z.clone();
                copy.aktualisieren(p, true);
                let mut neu = copy.regel.unwrap();
                neu.quelle = r.quelle.clone();
                if neu != *r
                    || r.quelle.projekt_id != p.bezug.projekt_id
                    || r.quelle.beispiel != p.bezug.beispiel
                    || (!z.manuell && copy.c.menge != z.c.menge)
                {
                    return Err(format!("{} · Aufmaß erneut prüfen.", z.code));
                }
            }
        }
        Ok(())
    }
    fn payload(&self, p: &Plan, gekoppelt: bool) -> Value {
        let s = self.summe();
        let rows: Vec<_> = self
            .positionen
            .iter()
            .map(|z| if gekoppelt{
 json!({"code":z.code,"gewerk":z.gewerk,"position":z.name,"phase":z.phase,"elemente":z.waende,"objekt":z.objekt.as_ref().filter(|id|p.hat_objekt(id)),"fachreferenz":z.messung.as_ref().and_then(|m|m.platte.as_ref()).filter(|t|t.mehrschichtig()).map(|t|&t.id),"messung":z.messung,"manuell":z.manuell,"aufmass":z.regel,"brutto":z.brutto,"mengeB":z.b.menge,"mengeC":z.c.menge,"einheit":z.einheit,"preisB":z.b.preis,"preisC":z.c.preis,"preisstand":z.c.stand,"gueltigBis":z.c.bis,"preisreferenz":z.c.quelle.as_ref().map(|t|t.id()),"bindungCent":z.bindung().ok(),"weitereKosten":z.restkosten,"cent":z.projektwerte(&self.stichtag,&self.region)})
 }else{json!({"position":z,"eigenkalkulation":z.kalkulationsdaten(),"kostenvergleich":z.kostenvergleich(&self.stichtag,&self.region),"cent":z.projektwerte(&self.stichtag,&self.region),"bindungCent":z.bindung().ok()})})
            .collect();
        let mut v = json!({"projekt":p.name,"quelle":p.bezug,"basis":self.basis,"fixtureOnly":p.bezug.beispiel,"status":"Entwurf","netto":true,"waehrung":"EUR","stichtag":self.stichtag,"regel":"Wandachse × Höhe, bei Netto v1 abzüglich Türen und Fenster, auf 0,001 m². Platten netto aus Kontur abzüglich PLAN-Treppenaustritt, Volumen je Schicht mit ungerundeter Nettofläche. Position auf Cent kaufmännisch gerundet. Menge vor Preis.","positionen":rows,"vorlaeufig":!s.offen.is_empty(),"summenCent":s});
        v["region"] = json!(self.region);
        v["prognoseregel"]=json!("Ist und Restbindung bilden die Untergrenze. Ohne Restkosteneingabe gilt bis zum Schlussstand aller Aufträge der höhere Wert aus Kalkulation und Untergrenze. Nach Schlussstand aller Aufträge gilt das Ist. Sonst Untergrenze plus eingegebene Restkosten.");
        if !gekoppelt {
            v["rechnungen"] = json!(self.rechnungssummen().ok());
            v["kontrolle"] = json!(self.kontrolle());
            v["mengenwechsel"] = json!(self.wechsel);
            v["status"] = json!(if self.buch.geprueft.is_some() {
                "geprüft"
            } else if self.uebernommen {
                "übernommen"
            } else {
                "Entwurf"
            });
            v["buch"] = json!(self.buch)
        }
        v
    }
    fn schluessel(&self, p: &Plan) -> String {
        format!(
            "{:x}",
            Sha256::digest(json!([self.auftrag, self.payload(p, true)]).to_string())
        )
    }
    pub fn anwenden(&mut self, p: &Plan) -> Ergebnis<()> {
        self.validieren(p)?;
        if self.positionen.is_empty() || !self.summe().offen.is_empty() {
            return Err("Vor der Übernahme alle offenen Positionen prüfen.".into());
        }
        if let Some(a) = &self.auftrag {
            let key = self.schluessel(p);
            if let Some(old) = self.erledigt.get(&a.operation_id) {
                if *old != key {
                    return Err("Geänderter Inhalt für dieselbe Vorgangskennung. Neuen Auftrag laden oder die Übernahme rückgängig machen.".into());
                }
            }
            self.erledigt.insert(a.operation_id.clone(), key);
        }
        self.uebernommen = true;
        Ok(())
    }
    pub fn export(&self, p: &Plan, gekoppelt: bool) -> Ergebnis<Value> {
        self.validieren(p)?;
        if self.positionen.is_empty() {
            return Err("Kostenblatt fehlt.".into());
        }
        let payload = self.payload(p, gekoppelt);
        if !gekoppelt {
            return Ok(payload);
        }
        let a = self
            .auftrag
            .as_ref()
            .ok_or("Bestätigter PLAN-Auftrag fehlt.")?;
        if !self.uebernommen || self.erledigt.get(&a.operation_id) != Some(&self.schluessel(p)) {
            return Err("Aktuellen Entwurf zuerst über Astra übernehmen.".into());
        }
        p.aktuell()?;
        if !p.bezug.beispiel {
            if !self.summe().offen.is_empty() {
                return Err("Vor der Rückgabe offene Positionen klären.".into());
            }
            return crate::planauftrag::rueckgabe(&json!(a), &p.bezug.digest, payload);
        }
        let mut result = a.kopf();
        result["payload"] = payload;
        Ok(json!({"request":a,"result":result}))
    }
}
pub fn schreiben(path: &Path, v: &Value) -> Ergebnis<()> {
    if !path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("json"))
    {
        return Err("Neue JSON-Datei wählen.".into());
    }
    let bytes = serde_json::to_vec_pretty(v).map_err(|e| e.to_string())?;
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    f.write_all(&bytes)
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())?;
    drop(f);
    if fs::read(path).map_err(|e| e.to_string())? != bytes {
        return Err("Export weicht beim Wiederlesen ab.".into());
    }
    Ok(())
}
