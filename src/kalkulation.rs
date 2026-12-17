//! Preisbelege sind Momentaufnahmen. Nur eine bewusste Auswahl ändert den Ansatz.
use crate::{
    fach::*,
    projekt::{Art, Posten},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub fn kennung<T: Serialize>(v: &T) -> String {
    format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(v).expect("serialisierbarer Kostendatensatz"))
    )
}
pub fn geld(cent: i64) -> String {
    format!("{}.{:02}", cent / 100, cent % 100)
}
pub fn einheit(s: &str) -> &str {
    match s.trim() {
        "m2" | "qm" => "m²",
        "m3" | "cbm" => "m³",
        "Stk" | "Stk." | "St." | "Stück" => "St",
        x => x,
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tarif {
    pub region: String,
    pub code: String,
    pub gewerk: String,
    pub name: String,
    pub einheit: String,
    pub preis: String,
    pub stand: String,
    pub bis: String,
    pub beleg: String,
    #[serde(default)]
    pub firma: String,
    #[serde(default)]
    pub herkunft: String,
    #[serde(default)]
    pub vorgaenger: String,
    #[serde(default)]
    pub rechnung: String,
    #[serde(default)]
    pub angebotsmenge: String,
}
impl Tarif {
    pub fn pruefen(&self) -> Ergebnis<()> {
        if [
            &self.region,
            &self.code,
            &self.gewerk,
            &self.name,
            &self.einheit,
            &self.beleg,
        ]
        .iter()
        .any(|s| s.trim().is_empty())
        {
            return Err(
                "Region, Code, Gewerk, Bezeichnung, Einheit und Beleg sind erforderlich.".into(),
            );
        }
        if !self.angebotsmenge.is_empty() && dezimal(&self.angebotsmenge, 3).is_none() {
            return Err("Angebotsmenge prüfen.".into());
        }
        if self.einheit.trim() == "%" || dezimal(&self.preis, 2).is_none() {
            return Err("Nettopreis in EUR mit bis zu zwei Dezimalstellen angeben. Prozentwerte getrennt kalkulieren.".into());
        }
        if !datum(&self.stand) || !datum(&self.bis) || self.stand > self.bis {
            return Err("Preisstand und Gültigkeit als JJJJ-MM-TT prüfen.".into());
        }
        Ok(())
    }
    pub fn id(&self) -> String {
        kennung(self)
    }
    pub fn serie(&self) -> String {
        kennung(&(
            &self.region,
            &self.code,
            &self.gewerk,
            einheit(&self.einheit),
            &self.firma,
        ))
    }
    pub fn schluessel(&self) -> String {
        kennung(&(self.serie(), &self.stand))
    }
    pub fn identisch(&self, other: &Self) -> bool {
        let mut a = self.clone();
        let mut b = other.clone();
        a.herkunft.clear();
        b.herkunft.clear();
        a == b
    }
    pub fn angebotsbasis_passt(&self, z: &Position) -> bool {
        self.angebotsmenge.is_empty()
            || self.code == z.code
                && self.name == z.name
                && self.gewerk == z.gewerk
                && dezimal(&self.angebotsmenge, 3)
                    .is_some_and(|q| Some(q) == dezimal(&z.c.menge, 3))
    }
    pub fn passt(&self, z: &Position, region: &str, tag: &str) -> Ergebnis<()> {
        self.pruefen()?;
        if !self.angebotsbasis_passt(z) {
            return Err(
                "Leistung oder Menge geändert. Angebot neu prüfen und Revision erfassen.".into(),
            );
        }
        if region != self.region {
            return Err(format!(
                "Projektregion und Preisregion {} stimmen nicht überein.",
                self.region
            ));
        }
        if z.waehrung != "EUR"
            || einheit(&self.einheit) != einheit(&z.einheit)
            || einheit(&z.preiseinheit) != einheit(&self.einheit)
        {
            return Err("Währung oder Bezugseinheit weichen ab.".into());
        }
        if !datum(tag) || tag < self.stand.as_str() || tag > self.bis.as_str() {
            return Err("Am Projektstichtag nicht gültig.".into());
        }
        Ok(())
    }
    pub fn ansatz(&self, menge: String) -> Ansatz {
        Ansatz {
            preis: self.preis.clone(),
            stand: self.stand.clone(),
            bis: self.bis.clone(),
            beleg: format!(
                "{} · {} · {} · {} · {}",
                self.region,
                self.code,
                self.firma,
                self.beleg,
                &self.id()[..12]
            ),
            menge,
            quelle: Some(self.clone()),
        }
    }
    pub fn fortschreiben(
        &self,
        prozent: &str,
        stand: &str,
        bis: &str,
        beleg: &str,
    ) -> Ergebnis<Self> {
        self.pruefen()?;
        let basis = dezimal(&self.preis, 2).unwrap();
        let s = prozent.trim();
        let pkt =
            dezimal(s.strip_prefix(['-', '+']).unwrap_or(s), 2).ok_or("Prozentsatz prüfen.")?;
        if pkt > 1000000 || s.starts_with('-') && pkt > 10000 {
            return Err("Anpassung außerhalb des Bereichs −100 bis 10.000 %.".into());
        }
        if stand <= self.stand.as_str() {
            return Err("Der neue Preisstand muss später liegen.".into());
        }
        let faktor = if s.starts_with('-') {
            10000 - pkt
        } else {
            10000 + pkt
        };
        let mut neu = self.clone();
        neu.preis = geld((basis * faktor + 5000) / 10000);
        neu.vorgaenger = self.id();
        neu.rechnung = format!(
            "{} EUR/{} × {} / 10000 · {} %",
            self.preis, self.einheit, faktor, s
        );
        neu.stand = stand.into();
        neu.bis = bis.into();
        neu.beleg = beleg.into();
        neu.herkunft = "Eigene Fortschreibung".into();
        neu.pruefen()?;
        Ok(neu)
    }
}
impl Ansatz {
    pub fn quelle_passt(&self) -> bool {
        self.quelle
            .as_ref()
            .is_none_or(|t| t.ansatz(self.menge.clone()) == *self)
    }
}
impl Position {
    pub fn tarif(&mut self, t: &Tarif, region: &str, tag: &str) -> Ergebnis<()> {
        t.passt(self, region, tag)?;
        if self.preisfix {
            return Err("Der Preis ist fixiert.".into());
        }
        self.c = t.ansatz(self.c.menge.clone());
        Ok(())
    }
    pub fn offerte(&mut self, t: Tarif) -> Ergebnis<bool> {
        t.pruefen()?;
        if !t.angebotsbasis_passt(self) {
            return Err("Angebotsmenge oder Leistungsbezeichnung weicht vom LV ab.".into());
        }
        if t.firma.trim().is_empty()
            || t.code != self.code
            || t.gewerk != self.gewerk
            || einheit(&t.einheit) != einheit(&self.einheit)
            || self.waehrung != "EUR"
        {
            return Err(format!(
                "{} · Anbieter, Code, Gewerk, EUR und Einheit prüfen.",
                self.code
            ));
        }
        if let Some(alt) = self
            .offerten
            .iter()
            .find(|x| x.schluessel() == t.schluessel() && x.beleg == t.beleg)
        {
            if alt.identisch(&t) {
                return Ok(false);
            }
            return Err(format!("{} · {} hat für Beleg {} am {} bereits {} EUR/{} angeboten. Neuer Wert {}. Eigene Belegrevision angeben.",self.code,t.firma,t.beleg,t.stand,alt.preis,t.einheit,t.preis));
        }
        self.offerten.push(t);
        Ok(true)
    }
    pub fn aus_angebot(
        &mut self,
        t: &Tarif,
        region: &str,
        nummer: &str,
        tag: &str,
        menge: &str,
    ) -> Ergebnis<()> {
        t.passt(self, region, tag)?;
        if !self.offerten.contains(t)
            || t.code != self.code
            || t.gewerk != self.gewerk
            || t.firma.trim().is_empty()
        {
            return Err("Angebot ist dieser Position nicht zugeordnet.".into());
        }
        if self.posten.iter().any(|x| x.angebot.as_ref() == Some(t)) {
            return Err("Dieses Angebot wurde bereits als Auftrag erfasst.".into());
        }
        let betrag = dezimal(menge, 3)
            .zip(dezimal(&t.preis, 2))
            .and_then(|(q, r)| betrag(q, r))
            .ok_or("Auftragsmenge und Betrag prüfen.")?;
        let mut neu = self.clone();
        neu.posten.push(Posten {
            aufwand: None,
            art: Art::Auftrag,
            nummer: nummer.trim().to_owned(),
            auftrag: String::new(),
            datum: tag.into(),
            firma: t.firma.clone(),
            betrag: geld(betrag),
            angebot: Some(t.clone()),
            menge: menge.into(),
        });
        neu.bindung()?;
        *self = neu;
        Ok(())
    }
    pub fn planwert(&self) -> Option<&str> {
        self.messung
            .as_ref()
            .and_then(|m| m.wert.as_deref())
            .or_else(|| self.regel.as_ref().and_then(|r| r.netto.as_deref()))
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wechsel {
    pub code: String,
    pub alt: crate::plan::Bezug,
    pub neu: crate::plan::Bezug,
    pub vorher: Option<String>,
    pub nachher: Option<String>,
    pub eingabe: String,
    pub einheit: String,
    pub entscheidung: String,
    pub alt_beleg: Option<Aufmass>,
    pub alt_objekt: Option<Messung>,
}
impl Fach {
    pub fn preisvorschau(&mut self, i: usize, t: &Tarif) -> Ergebnis<()> {
        let z = self.positionen.get_mut(i).ok_or("Position fehlt.")?;
        let alt = z.c.clone();
        z.tarif(t, &self.region, &self.stichtag)?;
        if alt != z.c {
            self.buch.protokoll.push(format!(
                "{} · {} → {} EUR/{} · {} → {}",
                z.code, alt.preis, t.preis, z.einheit, alt.beleg, z.c.beleg
            ))
        }
        Ok(())
    }
    pub fn abgleich(&mut self) {
        for z in &mut self.positionen {
            for a in [&mut z.c, &mut z.b] {
                if !a.quelle_passt() {
                    if a.quelle
                        .as_ref()
                        .is_some_and(|t| t.ansatz(String::new()).beleg == a.beleg)
                    {
                        a.beleg.clear()
                    }
                    a.quelle = None
                }
            }
            if !z.konflikt && (z.planwert().is_some() || z.waende.is_empty() && z.objekt.is_none())
            {
                for w in self
                    .wechsel
                    .iter_mut()
                    .rev()
                    .filter(|w| w.code == z.code && w.entscheidung == "offen")
                {
                    w.entscheidung = if z.manuell {
                        format!("Korrektur {} beibehalten", z.c.menge)
                    } else {
                        format!("{} · {}", z.quelle(), z.c.menge)
                    };
                }
            }
        }
    }
}
