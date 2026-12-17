//! Südtirol · lokaler Katalog, getrennt von Projekt und LV.
use crate::{
    design::{TEAL, WARNUNG},
    fach::{dezimal, euro, Ansatz, Ergebnis, Fach, Position},
    plan::Plan,
};
use eframe::egui::*;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::PathBuf,
    process::Command,
    sync::mpsc,
};

const URL:&str="https://assets-eu-01.kc-usercontent.com/e9919b4d-1ae9-0168-4763-5ecd5c8178f0/29bd4ce2-95bf-47cf-a63b-5796c91fd7fc/Richtpreisverzeichnis-Positionen-2026.csv";
const SEITE:&str="https://contratti-pubblici.provincia.bz.it/de/informationssystem-offentliche-vertraege/richtpreisverzeichnis-2026";
const DATEI: &str = "Richtpreisverzeichnis-Positionen-2026.csv";
const HASH: &str = "4fe35d5eb7bf9f32de9dc7e2c4c9871fe994ac410334c2f4f7ddbb5bf0390c1d";
const STAND: &str = "2026-06-30";
const BIS: &str = "2026-12-31";

fn gewerk(k: &str) -> &'static str {
    match k {
        "01" => "Elementarpreise",
        "02" => "Baumeister",
        "03" => "Schlosser",
        "04" => "Maler und Trockenbau",
        "05" => "Fliesen und Keramik",
        "06" => "Bodenbeläge und Parkett",
        "07" => "Zimmerei und Dachdeckung",
        "08" => "Spengler",
        "09" => "Tischler",
        "10" => "Natur- und Betonwerkstein",
        "12" => "Verglasung",
        "13" => "Heizung und Kühlung",
        "14" => "Sanitär",
        "15" => "Elektro",
        "16" => "Aufzüge",
        "17" => "Restaurierung",
        "19" => "Hafner",
        "20" => "Fenster und Fenstertüren",
        "21" => "Absturzsicherung",
        "25" => "Interne Sanierungen",
        "52" => "Baustellenlasten",
        "53" => "Vorbereitung und Abschluss",
        "54" => "Erdbewegung und Abbruch",
        "55" => "Wasserhaltung und Brunnen",
        "56" => "Graben- und Böschungsschutz",
        "57" => "Spezialgründung",
        "59" => "Natursteinmauerwerk",
        "61" => "Betonfertigteile",
        "63" => "Brückenstahlbau",
        "70" => "Abdichtung und Oberflächenschutz",
        "75" => "Rohrleitungen",
        "76" => "Rohrsanierung",
        "77" => "Schächte",
        "78" => "Abdeckungen, Einläufe und Roste",
        "80" => "Wasserleitungszubehör",
        "81" => "Kanalisationszubehör",
        "85" => "Belagsarbeiten",
        "86" => "Straßenzubehör und Beschilderung",
        "88" => "Straßeninstandhaltung",
        "90" => "Untertagebau",
        "97" => "Erdgasversorgung",
        _ => "Weitere Leistungen",
    }
}
fn norm(u: &str) -> &str {
    match u.trim() {
        "m2" => "m²",
        "m3" => "m³",
        "Stück" | "Stk" | "St." => "St",
        x => x,
    }
}
struct Eintrag {
    code: String,
    zeile: usize,
    kapitel: String,
    muk: bool,
    gruppe: String,
    titel: String,
    text: String,
    einheit: String,
    preis: String,
    suche: String,
}
impl Eintrag {
    fn lesen(line: &str, zeile: usize) -> Ergebnis<Self> {
        let r = crate::lv::felder(line, '|')?;
        if r.len() != 19
            || !r[0].starts_with("BOL26_")
            || r[0].get(6..8).is_none()
            || (!r[9].is_empty() && dezimal(&r[9], 2).is_none())
        {
            return Err(format!("Ungültige Katalogzeile {zeile}."));
        }
        let k = &r[0][6..8];
        let kapitel = format!("{k} · {}", gewerk(k));
        let suche = format!("{} {} {} {} {}", r[0], kapitel, r[4], r[5], r[6]).to_lowercase();
        Ok(Self {
            code: r[0].clone(),
            zeile,
            kapitel,
            muk: r[1] == "MUK",
            gruppe: r[4].clone(),
            titel: r[5].clone(),
            text: r[6].clone(),
            einheit: norm(&r[7]).to_owned(),
            preis: r[9].clone(),
            suche,
        })
    }
    fn preistext(&self) -> String {
        if self.preis.is_empty() {
            format!("offen · {}", self.einheit)
        } else if self.einheit == "%" {
            format!("{} %", self.preis)
        } else {
            format!("{} / {}", euro(dezimal(&self.preis, 2)), self.einheit)
        }
    }
    fn ansatz(&self, menge: String) -> Ansatz {
        if self.preis.is_empty() || self.einheit.is_empty() || self.einheit == "%" {
            return Ansatz {
                menge,
                ..Default::default()
            };
        }
        crate::kalkulation::Tarif {
            region: "Südtirol".into(),
            code: self.code.clone(),
            gewerk: self.kapitel.clone(),
            name: format!(
                "{} · {}",
                self.code,
                self.titel.chars().take(180).collect::<String>()
            ),
            einheit: self.einheit.clone(),
            preis: self.preis.clone(),
            stand: STAND.into(),
            bis: BIS.into(),
            beleg: format!(
                "Autonome Provinz Bozen · RPV 2026 · Zeile {} · SHA256 {HASH}",
                self.zeile
            ),
            herkunft: DATEI.into(),
            ..Default::default()
        }
        .ansatz(menge)
    }
    fn passt(&self, z: &Position) -> bool {
        !z.preisfix
            && z.waehrung == "EUR"
            && !self.preis.is_empty()
            && self.einheit != "%"
            && norm(&z.einheit) == self.einheit
            && norm(&z.preiseinheit) == self.einheit
    }
    fn anwenden(&self, f: &mut Fach, p: &Plan, i: &mut usize, neu: bool) -> Ergebnis<()> {
        if self.einheit == "%" {
            return Err("Prozentansätze erfordern eine gesonderte Bezugsgröße.".into());
        }
        if !f.region.is_empty() && f.region != "Südtirol" {
            return Err(
                "Südtiroler Preise nur für die entsprechende Projektregion übernehmen.".into(),
            );
        }
        if neu {
            if f.buch.fixiert() || f.positionen.len() >= 1000 {
                return Err("Das LV kann nicht erweitert werden.".into());
            }
            if f.positionen.iter().any(|z| z.code == self.code) {
                return Err("Dieser Code ist im LV vorhanden.".into());
            }
            let b = self.ansatz(String::new());
            let kurz = |s: &str| {
                if s.chars().count() > 84 {
                    format!("{}…", s.chars().take(83).collect::<String>())
                } else {
                    s.to_owned()
                }
            };
            let name = format!("{} · {}", kurz(&self.titel), kurz(&self.text));
            *i = f.positionen.len();
            f.positionen.push(Position {
                code: self.code.clone(),
                datei: DATEI.into(),
                zeile: self.zeile,
                gewerk: self.kapitel.clone(),
                name,
                einheit: self.einheit.clone(),
                preiseinheit: self.einheit.clone(),
                waehrung: "EUR".into(),
                b: b.clone(),
                c: b,
                ..Default::default()
            });
            f.basis.get_or_insert_with(|| p.bezug.clone());
        } else {
            let z = f
                .positionen
                .get_mut(*i)
                .ok_or("Bitte eine LV-Position wählen.")?;
            if !self.passt(z) {
                return Err("Preis fehlt, ist fixiert oder die Einheiten passen nicht.".into());
            }
            z.c = self.ansatz(z.c.menge.clone());
        }
        f.region = "Südtirol".into();
        f.buch.protokoll.push(format!(
            "RPV Südtirol · {} → {} · {}",
            self.code,
            f.positionen[*i].code,
            self.preistext()
        ));
        Ok(())
    }
}
struct Daten {
    zeilen: Vec<Eintrag>,
    gruppen: BTreeMap<String, usize>,
}
fn pfad() -> Ergebnis<PathBuf> {
    crate::app::einstellung()
        .map(|p| p.with_file_name(DATEI))
        .ok_or_else(|| "Lokales Datenverzeichnis fehlt.".into())
}
fn laden(download: bool) -> Ergebnis<Daten> {
    let path = pfad()?;
    let bytes = if download {
        #[cfg(windows)]
        let mut cmd = {
            use std::os::windows::process::CommandExt;
            let mut cmd = Command::new(
                PathBuf::from(std::env::var_os("SystemRoot").ok_or("Windows-Verzeichnis fehlt.")?)
                    .join("System32/curl.exe"),
            );
            cmd.creation_flags(0x08000000);
            cmd
        };
        #[cfg(not(windows))]
        let mut cmd = Command::new("curl");
        let r = cmd
            .args([
                "-q",
                "--proto",
                "=https",
                "--max-filesize",
                "61000000",
                "--max-time",
                "180",
                "-fsS",
                URL,
            ])
            .output()
            .map_err(|e| e.to_string())?;
        if !r.status.success() {
            return Err("Download fehlgeschlagen. Verbindung oder Landesportal prüfen.".into());
        }
        r.stdout
    } else {
        if fs::metadata(&path).map_err(|e| e.to_string())?.len() != 60049435 {
            return Err(format!(
                "Dateigröße stimmt nicht. Bitte lokale Datei prüfen · {}",
                path.display()
            ));
        }
        fs::read(&path).map_err(|e| e.to_string())?
    };
    if format!("{:x}", Sha256::digest(&bytes)) != HASH {
        return Err("Der Katalog weicht vom geprüften Stand ab. Keine Preise übernommen.".into());
    }
    let text = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
    let mut zeilen = Vec::new();
    let mut gruppen = BTreeMap::new();
    let mut ids = BTreeSet::new();
    for (i, line) in text.lines().enumerate().skip(1) {
        let line = line.trim_start_matches('\r');
        if line.is_empty() {
            continue;
        }
        let e = Eintrag::lesen(line, i + 1)?;
        if !ids.insert(e.code.clone()) {
            return Err("Doppelte Preiskennung.".into());
        }
        *gruppen.entry(e.kapitel.clone()).or_default() += 1;
        zeilen.push(e);
    }
    if zeilen.len() != 21681
        || gruppen.len() != 41
        || zeilen.iter().filter(|e| !e.preis.is_empty()).count() != 16161
    {
        return Err("Katalog unvollständig.".into());
    }
    if download {
        fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&path)
            .map_err(|e| e.to_string())?;
        file.write_all(&bytes)
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
    }
    Ok(Daten { zeilen, gruppen })
}
#[derive(Default, Clone, PartialEq)]
struct Suche {
    wort: String,
    gruppe: String,
    einheit: String,
    preise: bool,
    muk: bool,
}
#[derive(Default)]
pub struct Katalog {
    daten: Option<Daten>,
    lauf: Option<mpsc::Receiver<Ergebnis<Daten>>>,
    fehler: String,
    filter: Suche,
    zuletzt: Option<Suche>,
    treffer: Vec<usize>,
    wahl: Option<usize>,
    offen: bool,
}
impl Katalog {
    fn start(&mut self, download: bool) {
        let (tx, rx) = mpsc::channel();
        self.lauf = Some(rx);
        self.fehler.clear();
        std::thread::spawn(move || {
            let _ = tx.send(laden(download));
        });
    }
    pub fn zeigen(&mut self, ui: &mut Ui, f: &mut Fach, p: &Plan, i: &mut usize) {
        if ui
            .selectable_label(self.offen, "Richtpreise · Südtirol 2026")
            .clicked()
        {
            self.offen = !self.offen
        }
        if !self.offen {
            return;
        }
        ui.hyperlink_to(
            "Autonome Provinz Bozen · Landesrichtpreisverzeichnis 2026",
            SEITE,
        );
        if let Some(rx) = &self.lauf {
            match rx.try_recv() {
                Ok(Ok(d)) => {
                    self.daten = Some(d);
                    self.lauf = None
                }
                Ok(Err(e)) => {
                    self.fehler = e;
                    self.lauf = None
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.fehler = "Einlesen unterbrochen.".into();
                    self.lauf = None
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ui.label("Katalog wird geladen und geprüft …");
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(120));
                    return;
                }
            }
        }
        if !self.fehler.is_empty() {
            ui.colored_label(WARNUNG, &self.fehler);
        }
        let Some(d) = &self.daten else {
            let vorhanden = pfad().is_ok_and(|p| p.is_file());
            if vorhanden && self.fehler.is_empty() {
                self.start(false);
                ui.ctx().request_repaint()
            } else if ui
                .button(if vorhanden {
                    "Lokale Datei erneut prüfen"
                } else {
                    "Original vom Land laden · 60 MB"
                })
                .clicked()
            {
                self.start(!vorhanden);
                ui.ctx().request_repaint()
            }
            return;
        };
        ui.label(
            "41 Kapitel · 21.681 Positionen · 16.161 mit Wert · netto · 30.06. bis 31.12.2026",
        );
        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.filter.wort)
                    .desired_width(245.)
                    .hint_text("Code oder Suchbegriffe"),
            );
            ComboBox::from_id_salt("rpv-gewerk")
                .selected_text(if self.filter.gruppe.is_empty() {
                    "Alle Kapitel"
                } else {
                    &self.filter.gruppe
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.filter.gruppe, String::new(), "Alle Kapitel");
                    for (k, n) in &d.gruppen {
                        ui.selectable_value(
                            &mut self.filter.gruppe,
                            k.clone(),
                            format!("{k} ({n})"),
                        );
                    }
                });
            ui.checkbox(&mut self.filter.preise, "Nur mit Wert");
            ui.checkbox(&mut self.filter.muk, "MUK");
            if let Some(z) = f.positionen.get(*i).filter(|z| !z.einheit.is_empty()) {
                if ui
                    .selectable_label(
                        !self.filter.einheit.is_empty(),
                        format!("Nur {}", z.einheit),
                    )
                    .clicked()
                {
                    self.filter.einheit = if self.filter.einheit.is_empty() {
                        norm(&z.einheit).into()
                    } else {
                        String::new()
                    }
                }
                if !self.filter.einheit.is_empty() {
                    self.filter.einheit = norm(&z.einheit).into()
                }
            } else {
                self.filter.einheit.clear()
            }
            if ui.button("Zurücksetzen").clicked() {
                self.filter = Suche::default()
            }
        });
        if self.zuletzt.as_ref() != Some(&self.filter) {
            let q = self.filter.wort.to_lowercase();
            let w: Vec<_> = q.split_whitespace().collect();
            self.treffer = d
                .zeilen
                .iter()
                .enumerate()
                .filter(|(_, e)| {
                    (self.filter.gruppe.is_empty() || e.kapitel == self.filter.gruppe)
                        && (self.filter.einheit.is_empty() || e.einheit == self.filter.einheit)
                        && (!self.filter.muk || e.muk)
                        && (!self.filter.preise || !e.preis.is_empty())
                        && w.iter().all(|wort| e.suche.contains(*wort))
                })
                .map(|(i, _)| i)
                .collect();
            self.wahl = self.treffer.first().copied();
            self.zuletzt = Some(self.filter.clone())
        }
        ui.label(format!("{} Treffer", self.treffer.len()));
        ScrollArea::vertical()
            .id_salt((
                "rpv",
                &self.filter.wort,
                &self.filter.gruppe,
                self.filter.preise,
                self.filter.muk,
                &self.filter.einheit,
            ))
            .max_height(172.)
            .show_rows(ui, 23., self.treffer.len(), |ui, range| {
                for j in range {
                    let n = self.treffer[j];
                    let e = &d.zeilen[n];
                    ui.horizontal(|ui| {
                        ui.colored_label(TEAL, e.preistext());
                        let label = format!("{} · {} · {}", e.code, e.titel, e.text);
                        if ui
                            .add(Button::new(label).selected(self.wahl == Some(n)).truncate())
                            .clicked()
                        {
                            self.wahl = Some(n)
                        }
                    });
                }
            });
        if let Some(n) = self.wahl {
            let e = &d.zeilen[n];
            ui.strong(format!("{} · {} · {}", e.kapitel, e.code, e.preistext()));
            ScrollArea::vertical()
                .id_salt(("langtext", n))
                .max_height(128.)
                .show(ui, |ui| {
                    ui.label(&e.gruppe);
                    ui.label(&e.titel);
                    ui.label(&e.text);
                });
            if e.einheit == "%" {
                ui.label("Prozentansatz · Bezugsbetrag gesondert kalkulieren.");
                return;
            }
            if !e.preis.is_empty() && (f.stichtag.as_str() < STAND || f.stichtag.as_str() > BIS) {
                ui.colored_label(WARNUNG,"Projektstichtag fehlt oder liegt außerhalb des Preisstands. Die Berechnung bleibt bis zur Klärung offen.");
            }
            if e.preis.is_empty() {
                ui.colored_label(
                    WARNUNG,
                    "Kein amtlicher Preis. Eigenen Preis samt Beleg ergänzen.",
                );
            }
            let mut aktion = None;
            ui.horizontal_wrapped(|ui| {
                if let Some(z) = f.positionen.get(*i) {
                    if ui
                        .add_enabled(
                            e.passt(z),
                            Button::new(format!("Preis für {} in C einsetzen", z.code)),
                        )
                        .on_disabled_hover_text(
                            "Preisfixierung, Einheit, EUR und Verfügbarkeit prüfen",
                        )
                        .clicked()
                    {
                        aktion = Some(false)
                    }
                }
                if ui
                    .add_enabled(
                        !f.buch.fixiert()
                            && f.positionen.len() < 1000
                            && !f.positionen.iter().any(|z| z.code == e.code),
                        Button::new("Als LV-Position anlegen"),
                    )
                    .on_disabled_hover_text("Budget gesperrt, LV voll oder Code bereits vorhanden")
                    .clicked()
                {
                    aktion = Some(true)
                }
            });
            if let Some(neu) = aktion {
                match e.anwenden(f, p, i, neu) {
                    Ok(()) => {
                        self.offen = false;
                        self.fehler.clear()
                    }
                    Err(e) => self.fehler = e,
                }
            }
        }
        ui.separator();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preisquelle_einheit_und_fixierung() {
        let p = Plan::lokal("Wohnbau".into(), "Bau".into());
        let mut i = 0;
        let mut f = Fach {
            stichtag: "2026-10-01".into(),
            ..Default::default()
        };
        let neu = |wert: &str| {
            Eintrag::lesen(
                &format!("BOL26_02.TEST||Text|||Bauteil|\"Typ | A\"|m2|1.00|{wert}|||||||||"),
                2,
            )
            .unwrap()
        };
        let e = neu("25.10");
        e.anwenden(&mut f, &p, &mut i, true).unwrap();
        assert!(e.anwenden(&mut f, &p, &mut i, true).is_err());
        let z = &mut f.positionen[0];
        assert_eq!(z.einheit, "m²");
        assert_eq!(z.c.menge, "");
        z.b.menge = "2".into();
        z.c.menge = "3".into();
        z.budget = "80".into();
        z.preisfix = true;
        assert!(!e.passt(z));
        z.preisfix = false;
        z.einheit = "m³".into();
        assert!(!e.passt(z));
        z.einheit = "m²".into();
        assert!(!neu("").passt(z));
        neu("31.00").anwenden(&mut f, &p, &mut i, false).unwrap();
        let s = f.summe();
        assert_eq!((s.budget, s.b, s.c), (Some(8000), Some(5020), Some(9300)));
        f.stichtag = "2027-01-01".into();
        assert_eq!(f.summe().c, None);
    }
    #[test]
    #[ignore = "benötigt den lokal geladenen amtlichen Katalog"]
    fn originaldatei() {
        let d = laden(false).unwrap();
        let e = d
            .zeilen
            .iter()
            .find(|e| e.code == "BOL26_13.01.01.79.A")
            .unwrap();
        assert_eq!(e.preis, "16792.42");
        assert_eq!(
            d.zeilen
                .iter()
                .filter(|e| e.einheit == "%" && !e.preis.is_empty())
                .count(),
            7
        );
        assert_eq!(d.zeilen.iter().filter(|e| e.muk).count(), 160);
    }
}
