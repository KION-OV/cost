//! Arbeitsoberfläche der Fachanwendung. Quelle, Entwurf und Navigation leben getrennt.
use crate::{
    ansicht::Ansicht,
    anzeige::*,
    design::*,
    entwurf::{self, Stand},
    fach,
    plan::Plan,
    profil::*,
};
use eframe::egui::*;
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
        Arc,
    },
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seite {
    Arbeit,
    Modell,
    Projekt,
    Verlauf,
    Hilfe,
}
impl Seite {
    fn titel(self) -> &'static str {
        match self {
            Self::Arbeit => TITEL,
            Self::Modell => "Modell aus KIONOV.plan",
            Self::Projekt => "Projektstand",
            Self::Verlauf => "Bearbeitungsverlauf",
            Self::Hilfe => "Hilfe und Grenzen",
        }
    }
}
#[derive(Clone, Copy)]
enum Datei {
    Preisliste,
    PreiseCsv,
    PreiseJson,
    Anfrage,
    Angebote,
    Bericht,
    Plan,
    Entwurf,
    Speichern,
    Fortschreiben,
    Csv,
    Blatt,
    Export,
    Auftrag,
    Austausch,
    Revision,
}
#[derive(Clone)]
enum Aktion {
    Oeffnen(Datei),
    Pfad(PathBuf),
    Neu,
    Schliessen,
}
struct Arbeit {
    revision: bool,
    stop: Arc<AtomicBool>,
    result: Receiver<Result<Plan, String>>,
}
struct Schritt {
    vorher: Stand,
    titel: String,
}
#[derive(Default)]
struct Suche {
    offen: bool,
    neu: bool,
    wort: String,
    treffer: usize,
    focus: Option<Id>,
}
pub struct App {
    ui: Workspace,
    menu: Menu,
    grat: bool,
    schmal: bool,
    details: bool,
    seite: Seite,
    letzte: Seite,
    plan: Plan,
    ki: crate::astra::Astra,
    katalog: crate::richtpreise::Katalog,
    preise: crate::preise::Bibliothek,
    projektname: String,
    kosten: crate::kosten_ui::Ansicht,
    stand: Stand,
    gesichert: Stand,
    wahl: Option<String>,
    historie: Vec<Schritt>,
    wieder: Vec<Schritt>,
    ansicht: Ansicht,
    suche: Suche,
    hinweis: Option<(String, bool)>,
    auftrag: Option<Arbeit>,
    bestaetigung: Option<Aktion>,
    exit_ok: bool,
    pfad: Option<(Datei, String)>,
    pub capture: Option<PathBuf>,
    frame: u32,
}
pub(crate) fn einstellung() -> Option<PathBuf> {
    let dir = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
    };
    dir.map(|x| x.join("KIONOV").join(ID).join("navigation.json"))
}
fn startziel(p: &Plan) -> Option<String> {
    {
        p.teile
            .iter()
            .find(|v| v.geschoss == p.aktiv)
            .map(|v| v.token.clone())
    }
}
impl App {
    pub fn neu(c: &Context, p: Plan, grat: bool, capture: Option<PathBuf>) -> Self {
        style(c);
        let mut menu = Menu::Auto;
        if capture.is_none() && !cfg!(test) {
            if let Some(b) = einstellung().and_then(|path| std::fs::read(path).ok()) {
                menu = serde_json::from_slice(&b).unwrap_or_default()
            }
        }
        let seite = if p.bezug.beispiel || p.eigen() {
            Seite::Arbeit
        } else {
            Seite::Modell
        };
        let wahl = startziel(&p);
        let stand = Stand {
            fach: fach::Fach::neu(&p),
            ..Default::default()
        };
        Self {
            ui: Workspace::new(c),
            menu,
            grat,
            seite,
            letzte: seite,
            details: false,
            schmal: false,
            plan: p,
            ki: Default::default(),
            katalog: Default::default(),
            preise: Default::default(),
            projektname: String::new(),
            kosten: crate::kosten_ui::Ansicht::neu(&stand.fach),
            stand: stand.clone(),
            gesichert: stand,
            wahl,
            historie: Vec::new(),
            wieder: Vec::new(),
            ansicht: Ansicht::neu(),
            suche: Suche::default(),
            hinweis: None,
            auftrag: None,
            bestaetigung: None,
            exit_ok: false,
            pfad: None,
            capture,
            frame: 0,
        }
    }
    fn offen(&self) -> bool {
        self.stand != self.gesichert
    }
    fn melden(&mut self, text: impl Into<String>, fehler: bool) {
        self.hinweis = Some((text.into(), fehler))
    }
    pub fn plan_3d(&mut self) {
        if self.plan.raummodell.vorhanden() {
            self.weg(Seite::Modell);
            self.ansicht.liste = false;
            self.ansicht.raum = true;
        }
    }
    fn weg(&mut self, z: Seite) {
        if z != self.seite {
            self.letzte = self.seite;
            self.seite = z
        }
        self.details = false;
        self.hinweis = None;
    }
    fn merke(&mut self, vorher: Stand, titel: &str) {
        if self.stand == vorher {
            return;
        }
        if self.historie.len() == 80 {
            self.historie.remove(0);
        }
        self.historie.push(Schritt {
            vorher,
            titel: titel.into(),
        });
        self.wieder.clear();
    }
    fn rueck(&mut self, redo: bool) {
        let s = if redo {
            self.wieder.pop()
        } else {
            self.historie.pop()
        };
        if let Some(s) = s {
            let vorher = std::mem::replace(&mut self.stand, s.vorher);
            let name = s.titel;
            self.melden(
                format!(
                    "{} · {name}",
                    if redo {
                        "Wiederhergestellt"
                    } else {
                        "Zurückgenommen"
                    }
                ),
                false,
            );
            self.kosten = crate::kosten_ui::Ansicht::neu(&self.stand.fach);
            self.ki = Default::default();
            let neu = Schritt {
                vorher,
                titel: name,
            };
            if redo {
                self.historie.push(neu)
            } else {
                self.wieder.push(neu)
            }
        }
    }
    fn empfehlung(&self) -> String {
        if self.seite == Seite::Arbeit {
            self.stand.fach.empfehlung(self.kosten.index)
        } else {
            fach::pruefe(&self.plan)
        }
    }
    fn astra(&mut self) {
        let alt = self.stand.clone();
        let text = self.empfehlung();
        if self.seite == Seite::Arbeit {
            if self.stand.fach.uebernommen {
                return self.melden("C liegt bereits im Entwurf.", false);
            }
            if let Err(e) = self
                .plan
                .aktuell()
                .and_then(|_| self.stand.fach.anwenden(&self.plan))
            {
                self.melden(e, true);
                return;
            }
            self.stand
                .fach
                .buch
                .protokoll
                .push(format!("Übernommen · {}", text));
            self.stand.markierung =
                self.stand
                    .fach
                    .positionen
                    .get(self.kosten.index)
                    .and_then(|z| {
                        z.objekt
                            .clone()
                            .filter(|id| self.plan.hat_objekt(id))
                            .or_else(|| z.waende.first().cloned())
                    });
        } else {
            self.stand.markierung = self.wahl.clone()
        }
        self.stand.vorschlag = Some(text);
        self.merke(alt, "Astra · Prüfvorschlag");
        self.melden("Lokaler Entwurf. Keine Freigabe oder Übertragung.", false);
    }
    fn neuer_stand(&mut self, p: Plan) {
        let seite = if p.bezug.beispiel || p.eigen() {
            Seite::Arbeit
        } else {
            Seite::Modell
        };
        self.ki = Default::default();
        self.projektname.clear();
        self.preise = Default::default();
        self.wahl = startziel(&p);
        self.plan = p;
        self.stand = Stand {
            fach: fach::Fach::neu(&self.plan),
            ..Default::default()
        };
        self.kosten = crate::kosten_ui::Ansicht::neu(&self.stand.fach);
        self.gesichert = self.stand.clone();
        self.historie.clear();
        self.wieder.clear();
        self.ansicht = Ansicht::neu();
        self.suche = Suche::default();
        self.weg(seite);
        self.letzte = seite;
    }
    fn anfordern(&mut self, aktion: Aktion, c: &Context) {
        if self.auftrag.is_some() {
            self.melden("Bitte den laufenden Import beenden oder abbrechen.", true);
            return;
        }
        if self.offen() && !matches!(aktion, Aktion::Oeffnen(Datei::Speichern)) {
            self.bestaetigung = Some(aktion);
            return;
        }
        self.start(aktion, c)
    }
    fn start(&mut self, aktion: Aktion, c: &Context) {
        match aktion {
            Aktion::Neu => self.neuer_stand(Plan::lokal(String::new(), String::new())),
            Aktion::Schliessen => {
                self.exit_ok = true;
                c.send_viewport_cmd(ViewportCommand::Close)
            }
            Aktion::Pfad(p) => self.datei(
                if p.extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("json"))
                {
                    Datei::Entwurf
                } else {
                    Datei::Plan
                },
                &p,
                c,
            ),
            Aktion::Oeffnen(art) => {
                #[cfg(windows)]
                {
                    let picker = rfd::FileDialog::new();
                    let pfad = match art {
                        Datei::Preisliste => picker
                            .add_filter("Eigene Preise", &["csv", "tsv", "json"])
                            .pick_file(),
                        Datei::PreiseCsv => picker
                            .add_filter("Preise", &["csv"])
                            .set_file_name("Preise.csv")
                            .save_file(),
                        Datei::PreiseJson => picker
                            .add_filter("Preise", &["json"])
                            .set_file_name("Preise.json")
                            .save_file(),
                        Datei::Anfrage => picker
                            .add_filter("Angebotsblatt", &["csv"])
                            .set_file_name("Anfrage.csv")
                            .save_file(),
                        Datei::Angebote => {
                            picker.add_filter("Angebote", &["csv", "tsv"]).pick_file()
                        }
                        Datei::Bericht => picker
                            .add_filter("Kostenbericht", &["html"])
                            .set_file_name("Kostenbericht.html")
                            .save_file(),
                        Datei::Csv => picker
                            .add_filter("LV", &["csv"])
                            .set_file_name("Kosten-LV.csv")
                            .save_file(),
                        Datei::Blatt => picker
                            .add_filter("Kostenblatt", &["csv", "tsv", "txt"])
                            .pick_file(),
                        Datei::Auftrag => picker.add_filter("PLAN-Auftrag", &["json"]).pick_file(),
                        Datei::Export | Datei::Austausch => picker
                            .add_filter("JSON", &["json"])
                            .set_file_name("Kostenvergleich.json")
                            .save_file(),
                        Datei::Revision | Datei::Plan => {
                            picker.add_filter("KIONOV.plan", &["kplan"]).pick_file()
                        }
                        Datei::Fortschreiben | Datei::Entwurf => {
                            picker.add_filter("Fachentwurf", &["json"]).pick_file()
                        }
                        Datei::Speichern => picker
                            .add_filter("Fachentwurf", &["json"])
                            .set_file_name(format!("KIONOV-{ID}-Entwurf.json"))
                            .save_file(),
                    };
                    if let Some(path) = pfad {
                        self.datei(art, &path, c)
                    }
                }
                #[cfg(not(windows))]
                {
                    self.pfad = Some((art, String::new()));
                }
            }
        }
    }
    fn datei(&mut self, art: Datei, path: &Path, c: &Context) {
        match art {
            Datei::Preisliste
            | Datei::PreiseCsv
            | Datei::PreiseJson
            | Datei::Anfrage
            | Datei::Angebote
            | Datei::Bericht => {
                let result = (|| -> Result<&str, String> {
                    use crate::austausch as x;
                    match art {
                        Datei::Preisliste => {
                            self.preise.importieren(x::preise_lesen(path)?)?;
                            Ok("Preisimport prüfen und bestätigen.")
                        }
                        Datei::PreiseCsv | Datei::PreiseJson => {
                            self.preise.laden()?;
                            x::preise(
                                path,
                                self.preise
                                    .daten
                                    .as_ref()
                                    .unwrap()
                                    .aktiv
                                    .values()
                                    .cloned()
                                    .collect(),
                            )?;
                            Ok("Aktive Preise exportiert und wieder eingelesen.")
                        }
                        Datei::Anfrage => {
                            self.plan.aktuell()?;
                            x::schreiben(path, &x::anfrage(&self.stand.fach, &self.plan)?, "csv")?;
                            Ok("Leeres Angebotsblatt gespeichert. Kein Versand.")
                        }
                        Datei::Angebote => {
                            self.plan.aktuell()?;
                            self.kosten.eingang = Some(x::Eingang::laden(path)?);
                            Ok("Angebote mit aktuellem LV vergleichen.")
                        }
                        Datei::Bericht => {
                            self.plan.aktuell()?;
                            x::schreiben(path, &x::bericht(&self.plan, &self.stand.fach)?, "html")?;
                            Ok("Interner Kostenbericht gespeichert und geprüft.")
                        }
                        _ => unreachable!(),
                    }
                })();
                match result {
                    Ok(m) => self.melden(m, false),
                    Err(e) => self.melden(e, true),
                }
            }
            Datei::Speichern => match entwurf::speichern(path, &self.plan, &self.stand) {
                Ok(_) => {
                    self.gesichert = self.stand.clone();
                    self.melden("Entwurf lokal gespeichert und wieder eingelesen.", false)
                }
                Err(e) => self.melden(e, true),
            },
            Datei::Fortschreiben | Datei::Entwurf => {
                match entwurf::oeffnen(path, &self.plan, matches!(art, Datei::Fortschreiben)) {
                    Ok((neu, s)) => {
                        if let Some(p) = neu {
                            self.neuer_stand(p)
                        }
                        self.ki = Default::default();
                        self.preise = Default::default();
                        self.kosten = crate::kosten_ui::Ansicht::neu(&s.fach);
                        self.stand = s.clone();
                        self.gesichert = if matches!(art, Datei::Fortschreiben) {
                            Stand::default()
                        } else {
                            s
                        };
                        self.historie.clear();
                        self.wieder.clear();
                        self.wahl = self
                            .stand
                            .markierung
                            .clone()
                            .or_else(|| startziel(&self.plan));
                        if let Some(v) = self.auswahl() {
                            self.plan.aktiv = v.geschoss;
                        }
                        self.weg(Seite::Arbeit);
                        self.melden("Kostenprojekt geprüft und geöffnet.", false)
                    }
                    Err(e) => self.melden(e, true),
                }
            }
            Datei::Blatt | Datei::Auftrag => {
                let result = (|| -> Result<(), String> {
                    if std::fs::metadata(path).map_err(|e| e.to_string())?.len() > 1024 * 1024 {
                        return Err("Datei größer als 1 MiB.".into());
                    }
                    let t = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
                    if matches!(art, Datei::Blatt) {
                        let name = path
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_string();
                        self.kosten.import = Some(crate::lv::Blatt::lesen(name, &t)?);
                    } else {
                        let a = crate::transfer::Auftrag::lesen(&t, &self.plan)?;
                        self.verknuepfen(a)?;
                    }
                    Ok(())
                })();
                match result {
                    Ok(()) => self.melden("Quelle gelesen. Angaben prüfen.", false),
                    Err(e) => self.melden(e, true),
                }
            }
            Datei::Csv => match self
                .plan
                .aktuell()
                .and_then(|_| self.stand.fach.validieren(&self.plan))
                .and_then(|_| crate::lv::csv(&self.stand.fach, path))
            {
                Ok(()) => self.melden("LV mit C als neuer Basis gespeichert und geprüft.", false),
                Err(e) => self.melden(e, true),
            },
            Datei::Export | Datei::Austausch => {
                match self
                    .plan
                    .aktuell()
                    .and_then(|_| {
                        self.stand
                            .fach
                            .export(&self.plan, matches!(art, Datei::Austausch))
                    })
                    .and_then(|v| crate::transfer::schreiben(path, &v))
                {
                    Ok(()) => self.melden(
                        "Lokalen Export wieder eingelesen. Keine Übertragung.",
                        false,
                    ),
                    Err(e) => self.melden(e, true),
                }
            }
            Datei::Revision | Datei::Plan => {
                let (tx, result) = mpsc::channel();
                let stop = Arc::new(AtomicBool::new(false));
                let flag = stop.clone();
                let path = path.to_owned();
                let ctx = c.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(Plan::oeffnen(&path, &flag));
                    ctx.request_repaint();
                });
                self.auftrag = Some(Arbeit {
                    result,
                    stop,
                    revision: matches!(art, Datei::Revision),
                });
                self.hinweis = None;
            }
        }
    }
    fn import(&mut self) {
        if let Some(arbeit) = &self.auftrag {
            let revision = arbeit.revision;
            let stop = arbeit.stop.load(Ordering::Relaxed);
            let r = match arbeit.result.try_recv() {
                Ok(r) => r,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => Err("Import beendet.".to_owned()),
            };
            self.auftrag = None;
            if stop {
                self.melden(
                    "Import abgebrochen. Der vorherige Stand bleibt geöffnet.",
                    false,
                );
                return;
            }
            match r {
                Ok(p) => {
                    if revision {
                        if !self.plan.eigen() && !self.plan.nachfolger(&p) {
                            self.melden("Eine neuere Revision desselben Projekts wählen.", true);
                            return;
                        }
                        let mut s = self.stand.clone();
                        let n = s.fach.revision(&p);
                        s.fach.buch.protokoll.push(format!(
                            "{} → {} · {} Mengen neu",
                            self.plan.bezug.revision, p.bezug.revision, n
                        ));
                        s.vorschlag = None;
                        s.markierung = None;
                        self.neuer_stand(p);
                        self.stand = s;
                        self.kosten = crate::kosten_ui::Ansicht::neu(&self.stand.fach);
                        self.weg(Seite::Arbeit);
                        self.melden(format!("{n} Aufmaße neu berechnet. Vorschau prüfen und als neuen Entwurf sichern."),false);
                        return;
                    }
                    self.neuer_stand(p);
                    self.melden("PLAN-Stand gelesen und Prüfsumme bestätigt.", false)
                }
                Err(e) => self.melden(e, true),
            }
        }
    }
    fn auswahl(&self) -> Option<&crate::plan::Bauteil> {
        self.wahl
            .as_ref()
            .and_then(|key| self.plan.index(key))
            .map(|i| &self.plan.teile[i])
    }
    fn suchstart(&mut self, c: &Context) {
        self.suche.focus = c.memory(|m| m.focused());
        self.suche.offen = true;
        self.suche.neu = true;
        self.suche.treffer = 0;
    }
    fn suchende(&mut self, c: &Context) {
        self.suche.offen = false;
        if let Some(id) = self.suche.focus.take() {
            c.memory_mut(|m| m.request_focus(id));
        }
    }
    fn treffer(&self) -> Vec<(String, Seite, Option<usize>)> {
        let q = self.suche.wort.trim().to_lowercase();
        let mut v = Vec::new();
        let direkt = if q.is_empty() {
            None
        } else {
            self.plan
                .teile
                .iter()
                .position(|t| t.token.eq_ignore_ascii_case(&q))
        };
        if let Some(i) = direkt {
            let e = &self.plan.teile[i];
            v.push((
                format!("{} · {}", e.label(), self.plan.ebenen[e.geschoss]),
                Seite::Modell,
                Some(i),
            ));
        }
        for (titel, z) in [
            (BEREICH, Seite::Arbeit),
            ("Projektstand", Seite::Projekt),
            ("PLAN-Modell", Seite::Modell),
            ("Verlauf", Seite::Verlauf),
            ("Hilfe", Seite::Hilfe),
        ] {
            if format!("{titel} {}", z.titel()).to_lowercase().contains(&q) {
                v.push((titel.into(), z, None))
            }
        }
        if !q.is_empty() {
            for (i, z) in self.stand.fach.positionen.iter().enumerate() {
                let name = format!("{} · {} · {}", z.code, z.gewerk, z.name);
                if name.to_lowercase().contains(&q) {
                    v.push((name, Seite::Arbeit, Some(i)));
                    if v.len() >= 10 {
                        return v;
                    }
                }
            }
        }
        for (i, e) in self.plan.teile.iter().enumerate() {
            if direkt == Some(i) {
                continue;
            }
            let name = format!("{} · {}", e.label(), self.plan.ebenen[e.geschoss]);
            if q.is_empty() || name.to_lowercase().contains(&q) {
                v.push((name, Seite::Modell, Some(i)));
            }
            if v.len() == 10 {
                break;
            }
        }
        v
    }
    fn suche(&mut self, c: &Context) {
        let response = Modal::new(Id::new("Suchdialog")).show(c, |ui| {
            ui.set_width((c.screen_rect().width() - 70.).clamp(240., 500.));
            ui.label(title("Im Projekt suchen", 20.));
            ui.label(txt(
                "Bereich, Kennung oder Objektart · ↑↓ wählen · Eingabe öffnen · Esc zurück",
            ));
            let edit = ui.add_sized(
                [ui.available_width(), 40.],
                TextEdit::singleline(&mut self.suche.wort)
                    .hint_text("z. B. Wand, Projekt oder UZ-04"),
            );
            if self.suche.neu {
                edit.request_focus();
                self.suche.neu = false;
            }
            if edit.changed() {
                self.suche.treffer = 0;
            }
            let hit = self.treffer();
            let n = hit.len().max(1);
            if c.input(|i| i.key_pressed(Key::ArrowDown)) {
                self.suche.treffer = (self.suche.treffer + 1) % n
            }
            if c.input(|i| i.key_pressed(Key::ArrowUp)) {
                self.suche.treffer = (self.suche.treffer + n - 1) % n
            }
            if hit.is_empty() {
                ui.label("Keine Treffer. Verkürze die Eingabe oder suche nach einer Objektart.");
            }
            let mut action = None;
            ScrollArea::vertical()
                .max_height(c.screen_rect().height() - 230.)
                .show(ui, |ui| {
                    for (i, (s, z, idx)) in hit.iter().enumerate() {
                        let sel = i == self.suche.treffer;
                        let a =
                            ui.add_sized([ui.available_width(), 38.], SelectableLabel::new(sel, s));
                        if sel {
                            a.scroll_to_me(None);
                        }
                        if a.clicked() || sel && c.input(|q| q.key_pressed(Key::Enter)) {
                            action = Some((*z, *idx));
                        }
                    }
                });
            if let Some((z, index)) = action {
                if let Some(i) = index {
                    if z == Seite::Arbeit {
                        self.kosten.index = i
                    } else {
                        let e = &self.plan.teile[i];
                        self.wahl = Some(e.token.clone());
                        self.plan.aktiv = e.geschoss;
                        self.ansicht.zoom = 1.;
                        self.ansicht.verschiebung = Vec2::ZERO;
                        self.ansicht.liste = false
                    }
                }
                self.weg(z);
                self.suchende(c)
            }
        });
        if response.should_close() {
            self.suchende(c)
        }
    }
    fn kopf(&mut self, c: &Context) {
        let breite = c.screen_rect().width();
        TopBottomPanel::top("kopf")
            .exact_height(60.)
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .inner_margin(Margin::symmetric(12, 0)),
            )
            .show(c, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.set_height(59.);
                    if self
                        .ui
                        .control(ui, 0, "Navigation wechseln", false)
                        .clicked()
                    {
                        self.menu = self.menu.next(breite, false);
                        if !cfg!(test) && self.capture.is_none() {
                            if let Some(p) = einstellung() {
                                let saved =
                                    std::fs::create_dir_all(p.parent().unwrap()).and_then(|_| {
                                        std::fs::write(&p, serde_json::to_vec(&self.menu)?)
                                    });
                                if saved.is_err() {
                                    self.melden("Menü nur für dieses Fenster geändert.", true)
                                }
                            }
                        }
                    }
                    self.ui
                        .brand(ui, if self.grat { ID } else { ZUSATZ }, self.grat);
                    ui.add_space(if breite > 1050. { 24. } else { 4. });
                    if self
                        .ui
                        .search(ui, ((breite - 850.) * 0.72).clamp(40., 382.))
                        .clicked()
                    {
                        self.suchstart(c)
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .button(if breite < 860. {
                                "Sichern"
                            } else {
                                "Entwurf sichern"
                            })
                            .on_hover_text("Neue Fachdatei schreiben · Strg+S")
                            .clicked()
                        {
                            self.anfordern(Aktion::Oeffnen(Datei::Speichern), c)
                        }
                        ui.menu_button("Öffnen", |ui| {
                            for (s, a) in [
                                ("PLAN-Datei …", Aktion::Oeffnen(Datei::Plan)),
                                ("Kostenprojekt / Entwurf …", Aktion::Oeffnen(Datei::Entwurf)),
                                (
                                    "Älteren Entwurf fortschreiben …",
                                    Aktion::Oeffnen(Datei::Fortschreiben),
                                ),
                                ("Neues Kostenprojekt", Aktion::Neu),
                            ] {
                                if ui.button(s).clicked() {
                                    ui.close_menu();
                                    self.anfordern(a, c)
                                }
                            }
                        });
                        if self.schmal
                            && ui
                                .button(if self.details { "Zurück" } else { "Details" })
                                .clicked()
                        {
                            self.details = !self.details
                        }
                        if breite >= 1060. {
                            let text = if self.plan.eigen() {
                                "Lokales Projekt".into()
                            } else {
                                format!("KIONOV.plan  ·  {}", self.plan.bezug.revision)
                            };
                            if ui
                                .add(
                                    Label::new(RichText::new(text).font(sem(13.)).color(TEAL))
                                        .truncate()
                                        .sense(Sense::click()),
                                )
                                .on_hover_text("Projektstand anzeigen")
                                .clicked()
                            {
                                self.weg(Seite::Projekt)
                            }
                        }
                    });
                });
            });
    }
    fn fuss(&mut self, c: &Context) {
        TopBottomPanel::bottom("status")
            .exact_height(34.)
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .inner_margin(Margin::symmetric(16, 0)),
            )
            .show(c, |ui| {
                ui.horizontal_centered(|ui| {
                    let p = &self.plan;
                    let status = if self.offen() {
                        "Ungesicherter Entwurf"
                    } else if self.gesichert != Stand::default() {
                        "Lokal gesichert"
                    } else {
                        "Unverändert"
                    };
                    let quelle = if p.eigen() {
                        "Kostenprojekt"
                    } else if p.bezug.beispiel {
                        "Beispieldaten"
                    } else {
                        "KPLAN · nur lesen"
                    };
                    ui.label(RichText::new(quelle).font(sem(12.)).color(TEAL));
                    ui.separator();
                    ui.label(if self.offen() {
                        txt(status).color(WARNUNG)
                    } else {
                        txt(status)
                    });
                    ui.separator();
                    ui.add(
                        Label::new(txt(format!(
                            "{}   /   {}   /   {}",
                            p.name, p.bezug.revision, p.ebenen[p.aktiv]
                        )))
                        .truncate(),
                    );
                    if !self.schmal {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(txt("Lokal   ·   Keine Übertragung"));
                        });
                    }
                });
            });
    }
    fn nav(&mut self, c: &Context) {
        let mode = self.menu.actual(c.screen_rect().width(), false);
        if mode == Menu::Aus {
            if c.screen_rect().width() < 980. {
                TopBottomPanel::top("einklappen")
                    .exact_height(46.)
                    .frame(
                        Frame::new()
                            .fill(NAVY)
                            .inner_margin(Margin::symmetric(12, 0)),
                    )
                    .show(c, |ui| {
                        ui.horizontal_centered(|ui| {
                            ui.menu_button(RichText::new("Bereiche").color(INK), |ui| {
                                for (s, z) in [
                                    ("Projektstand", Seite::Projekt),
                                    ("PLAN-Modell", Seite::Modell),
                                    (BEREICH, Seite::Arbeit),
                                    ("Verlauf", Seite::Verlauf),
                                    ("Hilfe", Seite::Hilfe),
                                ] {
                                    if ui.selectable_label(z == self.seite, s).clicked() {
                                        self.weg(z);
                                        ui.close_menu()
                                    }
                                }
                            });
                            ui.label(
                                RichText::new(if self.details {
                                    "Auswahl und KI-Agent"
                                } else {
                                    self.seite.titel()
                                })
                                .font(sem(13.))
                                .color(WHITE),
                            );
                        });
                    });
            }
            return;
        }
        let text = mode == Menu::Text;
        SidePanel::left("bereiche")
            .resizable(false)
            .exact_width(mode.width())
            .frame(
                Frame::new()
                    .fill(NAVY)
                    .inner_margin(Margin::symmetric(12, 18)),
            )
            .show(c, |ui| {
                ScrollArea::vertical().id_salt("nav").show(ui, |ui| {
                    let groups: [(&str, &[(Seite, &'static str, &'static str, usize)]); 3] = [
                        (
                            "PROJEKT",
                            &[
                                (Seite::Projekt, "projekt", "Projektstand", 2),
                                (Seite::Modell, "modell", "PLAN-Modell", 4),
                            ],
                        ),
                        (GRUPPE, &[(Seite::Arbeit, ID, BEREICH, SYMBOL)]),
                        (
                            "ARBEIT",
                            &[
                                (Seite::Verlauf, "verlauf", "Verlauf", 10),
                                (Seite::Hilfe, "hilfe", "Hilfe", 9),
                            ],
                        ),
                    ];
                    for (group, links) in groups {
                        if text {
                            ui.horizontal(|ui| {
                                ui.add_space(10.);
                                ui.label(
                                    RichText::new(group.to_uppercase())
                                        .font(sem(11.5))
                                        .color(QUIET),
                                );
                            });
                        }
                        for &(z, id, title, icon) in links {
                            if self
                                .ui
                                .destination(
                                    ui,
                                    crate::design::Link { id, title, icon },
                                    z == self.seite,
                                    text,
                                )
                                .clicked()
                            {
                                self.weg(z)
                            }
                        }
                        ui.add_space(19.);
                    }
                });
            });
    }
    fn seitenleiste(&mut self, ui: &mut Ui) {
        ui.set_width(ui.available_width());
        ui.label(RichText::new("AUSWAHL").font(sem(11.5)).color(SUB));
        let kostenansicht = self.seite == Seite::Arbeit && !self.stand.fach.positionen.is_empty();
        if kostenansicht {
            let f = &self.stand.fach;
            if let Some(z) = f.positionen.get(self.kosten.index) {
                ui.label(title(&z.name, 19.));
                ui.label(txt(format!("{} · {} · netto", z.code, z.gewerk)));
                let w = z.projektwerte(&f.stichtag, &f.region);
                textzeile(ui, "Mengenbeleg", &z.quelle());
                textzeile(ui, "Preisbeleg", &z.c.beleg);
                textzeile(ui, "B", &fach::euro(w.b));
                textzeile(ui, "C", &fach::euro(w.c));
            }
        } else if let Some(t) = self.wahl.as_ref().and_then(|k| self.plan.platte(k)) {
            ui.label(title(&t.art, 19.));
            ui.label(txt(t.text()));
        } else if let Some(v) = self.auswahl() {
            ui.label(title(&v.art, 20.));
            ui.label(txt(&v.token));
            textzeile(ui, "Ebene", &self.plan.ebenen[v.geschoss]);
            if v.laenge() > 0. && v.art != "Decke" {
                textzeile(ui, "Länge", &format!("{} m", zahl(v.laenge(), 3)));
            }
            if v.dicke > 0. {
                textzeile(
                    ui,
                    "Breite / Dicke",
                    &format!("{} mm", zahl(1000. * v.dicke, 0)),
                );
            }
            if v.hoehe > 0. {
                textzeile(ui, "Höhe", &format!("{} m", zahl(v.hoehe, 2)));
            }
            if let Some(host) = &v.bezug {
                textzeile(ui, "Wand", host)
            }
        } else {
            ui.label(title("Projekt", 19.));
            ui.label(&self.plan.name);
        }
        textzeile(ui, "Quelle", &self.plan.bezug.revision);
        ui.add_space(6.);
        ui.separator();
        ui.add_space(7.);
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(21., 21.), Sense::hover());
            for (at, radius) in [
                (r.center() + vec2(-2., 2.), 8.),
                (r.right_top() + vec2(-4., 4.), 3.8),
            ] {
                for i in 0..4 {
                    let a = Vec2::angled(std::f32::consts::FRAC_PI_2 * i as f32);
                    let b = a.rot90();
                    ui.painter().add(Shape::convex_polygon(
                        vec![
                            at,
                            at + radius * a,
                            at + (a + b) * radius * 0.26,
                            at + radius * b,
                        ],
                        TEAL,
                        Stroke::NONE,
                    ));
                }
            }
            ui.label(title("KI-Agent", 19.));
            ui.label(txt("Lokale Vorschau"));
        });
        let frage = if self.plan.eigen() && !kostenansicht {
            "Wie beginne ich?"
        } else if kostenansicht {
            AUFTRAG
        } else {
            "Welche Daten aus PLAN kann ich hier verwenden?"
        };
        Frame::new()
            .fill(PAPER)
            .corner_radius(10)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(bold(frage, 13.));
            });
        let hint = if self.plan.bezug.projekt_id.is_empty() {
            "Lege ein Projekt an oder öffne eine Datei.".into()
        } else if kostenansicht {
            self.empfehlung()
        } else {
            fach::pruefe(&self.plan)
        };
        ui.add_space(3.);
        ui.label(&hint);
        ui.add_space(4.);
        if !self.plan.bezug.projekt_id.is_empty()
            && primary(
                ui,
                if kostenansicht {
                    AKTION
                } else {
                    "Prüfhinweis vormerken"
                },
            )
            .clicked()
        {
            if kostenansicht || self.seite != Seite::Arbeit {
                self.astra()
            } else {
                let alt = self.stand.clone();
                self.stand.vorschlag = Some(hint);
                self.stand.markierung = self.wahl.clone();
                self.merke(alt, "Astra · Modellhinweis");
            }
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!self.historie.is_empty(), Button::new("Rückgängig"))
                .on_hover_text("Letzten Schritt rückgängig machen")
                .clicked()
            {
                self.rueck(false)
            }
            if ui
                .add_enabled(!self.wieder.is_empty(), Button::new("Wiederholen"))
                .clicked()
            {
                self.rueck(true)
            }
        });
        if kostenansicht
            && self.stand.fach.uebernommen
            && ui.button("Übernahme zurücknehmen").clicked()
        {
            let alt = self.stand.clone();
            self.stand.fach.uebernommen = false;
            self.stand.fach.buch.geprueft = None;
            self.stand
                .fach
                .buch
                .protokoll
                .push("Übernahme zurückgenommen".into());
            self.stand.vorschlag = None;
            self.stand.markierung = None;
            self.merke(alt, "Astra · Übernahme zurückgenommen");
        }
        if let Some(t) = &self.stand.vorschlag {
            ui.label(RichText::new("Im Entwurf").font(sem(13.)).color(GUT));
            ui.label(txt(t));
        }
        ui.label(txt("Die Berechnung oben folgt lokalen Regeln."));
        if kostenansicht {
            if let Some((neu, grund, ziel)) =
                self.ki
                    .zeigen(ui, &self.plan, &self.stand.fach, self.kosten.index)
            {
                let alt = self.stand.clone();
                self.kosten.index = ziel;
                self.stand.fach = neu;
                self.stand.fach.abgleich();
                self.korrektur(&alt);
                self.stand
                    .fach
                    .buch
                    .protokoll
                    .push(format!("KI-Vorschau · {grund}"));
                self.stand.vorschlag = Some(grund);
                self.merke(alt, "Astra · KI-Vorschau");
            }
        }
        ui.separator();
        ui.add_space(3.);
        ui.label(bold("Eigene Notiz", 14.));
        let alt = self.stand.clone();
        let resp = ui.add(
            TextEdit::multiline(&mut self.stand.notiz)
                .desired_width(f32::INFINITY)
                .desired_rows(3)
                .char_limit(12000)
                .hint_text("Was soll als Nächstes geprüft werden?"),
        );
        if resp.changed() {
            if !self
                .historie
                .last()
                .is_some_and(|s| s.titel == "Notiz" && self.gesichert != alt)
            {
                self.merke(alt, "Notiz");
            } else {
                self.wieder.clear()
            }
        }
        if self.schmal && ui.button("Zur Arbeitsfläche").clicked() {
            self.details = false;
        }
    }
    fn auswertung(&mut self, ui: &mut Ui) {
        if let Some(i) = crate::auswertung::zeigen(ui, &self.plan) {
            self.plan.aktiv = i;
            self.ansicht = Ansicht::neu();
            self.wahl = self
                .plan
                .teile
                .iter()
                .find(|t| t.geschoss == i)
                .map(|t| t.token.clone());
            self.weg(Seite::Modell);
        }
    }
    fn verknuepfen(&mut self, a: crate::transfer::Auftrag) -> Result<(), String> {
        if self.stand.fach.auftrag.as_ref() == Some(&a) {
            return Ok(());
        }
        if self.stand.fach.erledigt.contains_key(&a.operation_id) {
            return Err("Vorgangskennung bereits verwendet.".into());
        }
        let alt = self.stand.clone();
        if let Some(id) = a.focus.first() {
            self.wahl = Some(id.clone());
            if let Some(t) = self.plan.platte(id) {
                self.plan.aktiv = t.geschoss;
            }
            if let Some(v) = self.auswahl() {
                self.plan.aktiv = v.geschoss
            }
            if let Some(i) = self
                .stand
                .fach
                .positionen
                .iter()
                .position(|z| z.waende.contains(id) || z.objekt.as_ref() == Some(id))
            {
                self.kosten.index = i
            }
        }
        self.stand.fach.auftrag = Some(a);
        self.stand.fach.uebernommen = false;
        self.stand.fach.buch.geprueft = None;
        self.stand.vorschlag = None;
        self.merke(alt, "PLAN-Auftrag");
        Ok(())
    }
    fn korrektur(&mut self, alt: &Stand) {
        self.stand.vorschlag = None;
        self.stand.fach.buch.geprueft = None;
        if alt
            .fach
            .auftrag
            .as_ref()
            .is_some_and(|a| alt.fach.erledigt.contains_key(&a.operation_id))
            && (self.stand.fach.positionen != alt.fach.positionen
                || alt.fach.stichtag != self.stand.fach.stichtag
                || self.stand.fach.region != alt.fach.region)
        {
            self.stand.fach.auftrag = None;
            self.melden(
                "Lokale Korrektur. Für die PLAN-Rückgabe einen neuen Auftrag wählen.",
                false,
            )
        }
        self.stand.fach.uebernommen = false;
    }
    fn kostenbereich(&mut self, ui: &mut Ui, c: &Context) {
        if self.plan.bezug.projekt_id.is_empty() {
            band(ui, "Kostenprojekt anlegen");
            ui.label(
                "Mit einem eigenen Leistungsverzeichnis beginnen oder ein PLAN-Modell öffnen.",
            );
            ui.add(
                TextEdit::singleline(&mut self.projektname)
                    .hint_text("Projektname")
                    .char_limit(180),
            );
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        !self.projektname.trim().is_empty(),
                        Button::new("Projekt anlegen"),
                    )
                    .clicked()
                {
                    let id = format!(
                        "cost-{}-{}",
                        std::process::id(),
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_nanos()
                    );
                    let p = Plan::lokal(self.projektname.trim().into(), id);
                    self.neuer_stand(p);
                    self.stand
                        .fach
                        .buch
                        .protokoll
                        .push("Kostenprojekt angelegt".into());
                }
                if ui.button("PLAN-Modell öffnen").clicked() {
                    self.anfordern(Aktion::Oeffnen(Datei::Plan), c)
                }
                if ui.button("Projektdatei öffnen").clicked() {
                    self.anfordern(Aktion::Oeffnen(Datei::Entwurf), c)
                }
            });
            return;
        }
        let mut cmd = None;
        ui.horizontal_wrapped(|ui| {
            for (label, art) in [
                ("Kostenblatt …", Datei::Blatt),
                (
                    if self.plan.eigen() {
                        "Modell anbinden …"
                    } else {
                        "Neue Revision …"
                    },
                    Datei::Revision,
                ),
                ("LV als CSV …", Datei::Csv),
                ("JSON …", Datei::Export),
                ("Bericht …", Datei::Bericht),
                ("Auftragsdatei …", Datei::Auftrag),
                ("Rückgabe …", Datei::Austausch),
            ] {
                if self.plan.eigen() && matches!(art, Datei::Auftrag) {
                    continue;
                }
                if matches!(art, Datei::Revision)
                    && (self.plan.bezug.beispiel || self.stand.fach.positionen.is_empty())
                {
                    continue;
                }
                if matches!(art, Datei::Austausch) && self.stand.fach.auftrag.is_none() {
                    continue;
                }
                if ui
                    .add_enabled(self.auftrag.is_none(), Button::new(label))
                    .clicked()
                {
                    cmd = Some(art)
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.menu_button("Eigene Preisdateien", |ui| {
                for (titel, art) in [
                    ("Preisliste einlesen …", Datei::Preisliste),
                    ("Aktive Preise als CSV …", Datei::PreiseCsv),
                    ("Aktive Preise als JSON …", Datei::PreiseJson),
                ] {
                    if ui.button(titel).clicked() {
                        cmd = Some(art);
                        ui.close_menu()
                    }
                }
            });
            if ui.button("Angebotsblatt erstellen …").clicked() {
                cmd = Some(Datei::Anfrage)
            }
            if ui.button("Angebote einlesen …").clicked() {
                cmd = Some(Datei::Angebote)
            }
        });
        if !self.plan.eigen() && !self.plan.bezug.beispiel {
            ui.horizontal_wrapped(|ui| {
                if ui.button("PLAN-Auftrag verknüpfen").clicked() {
                    match crate::transfer::Auftrag::aktiv(&self.plan)
                        .and_then(|a| self.verknuepfen(a))
                    {
                        Ok(()) => self.melden("Auftrag und Fokus geprüft.", false),
                        Err(e) => self.melden(e, true),
                    }
                }
                if self.stand.fach.auftrag.is_some() && ui.button("Verknüpfung lösen").clicked() {
                    let alt = self.stand.clone();
                    self.stand.fach.auftrag = None;
                    self.stand.fach.buch.geprueft = None;
                    self.stand.fach.uebernommen = false;
                    self.stand.vorschlag = None;
                    self.merke(alt, "Auftrag gelöst");
                }
            });
        }
        if let Some(a) = cmd {
            if matches!(a, Datei::Revision) && self.offen() {
                self.melden(
                    "Vor dem Revisionswechsel den bisherigen Entwurf mit Strg+S sichern.",
                    true,
                )
            } else {
                self.start(Aktion::Oeffnen(a), c)
            }
        }
        let alt = self.stand.clone();
        ui.horizontal_wrapped(|ui| {
            ui.label("Projektregion");
            ui.add(
                TextEdit::singleline(&mut self.stand.fach.region)
                    .desired_width(150.)
                    .hint_text("Region eingeben")
                    .char_limit(90),
            );
            ComboBox::from_id_salt("region")
                .selected_text("Auswählen")
                .show_ui(ui, |ui| {
                    for region in ["Südtirol", "Österreich", "Deutschland"] {
                        ui.selectable_value(&mut self.stand.fach.region, region.into(), region);
                    }
                });
            ui.label("Stichtag");
            ui.add(
                TextEdit::singleline(&mut self.stand.fach.stichtag)
                    .hint_text("JJJJ-MM-TT")
                    .desired_width(108.),
            );
        });
        if self.kosten.import.is_none() && self.kosten.eingang.is_none() {
            self.preise
                .zeigen(ui, &mut self.stand.fach, &self.plan, &mut self.kosten.index);
            self.katalog
                .zeigen(ui, &mut self.stand.fach, &self.plan, &mut self.kosten.index);
        }
        if let Err(e) = self.kosten.zeigen(ui, &mut self.stand.fach, &self.plan) {
            self.kosten.import = None;
            self.melden(e, true)
        }
        if self.stand != alt {
            self.stand.fach.abgleich();
            if self.stand.fach.region != alt.fach.region
                || self.stand.fach.positionen != alt.fach.positionen
                || self.stand.fach.stichtag != alt.fach.stichtag
                || self.stand.fach.buch.fix != alt.fach.buch.fix
            {
                self.korrektur(&alt);
            }
            self.merke(alt, "Fachwerte");
        }
        if let Some(a) = &self.stand.fach.auftrag {
            ui.label(txt(format!(
                "{} · Fokus {}",
                a.operation_id,
                a.focus.join(", ")
            )));
        }
        if self.stand.fach.uebernommen {
            ui.horizontal_wrapped(|ui| {
                let e = &mut self.kosten.editor;
                ui.add(
                    TextEdit::singleline(&mut e.person)
                        .desired_width(150.)
                        .hint_text("Geprüft von"),
                );
                ui.add(
                    TextEdit::singleline(&mut e.datum)
                        .desired_width(110.)
                        .hint_text("JJJJ-MM-TT"),
                );
                if ui
                    .add_enabled(
                        !e.person.trim().is_empty() && fach::datum(&e.datum),
                        Button::new("Prüfung vermerken"),
                    )
                    .clicked()
                {
                    let alt = self.stand.clone();
                    let text = format!("{} · {}", e.person, e.datum);
                    self.stand.fach.buch.geprueft = Some(text.clone());
                    self.stand
                        .fach
                        .buch
                        .protokoll
                        .push(format!("Prüfung · {text}"));
                    self.merke(alt, "Prüfung");
                }
            });
        }
        ui.label(txt(GRENZE));
    }
    fn inhalt(&mut self, ui: &mut Ui, c: &Context) {
        let seite = self.seite;
        ui.label(txt(format!(
            "{}    /    {}",
            self.plan.name,
            if self.plan.eigen() {
                "Lokales Kostenprojekt"
            } else if self.plan.bezug.beispiel {
                "Beispielprojekt"
            } else {
                "KIONOV.plan"
            }
        )));
        let headline = if seite == Seite::Arbeit && !self.plan.bezug.beispiel {
            BEREICH
        } else {
            seite.titel()
        };
        ui.label(title(headline, if self.schmal { 24. } else { 29. }));
        ui.add_space(10.);
        card().show(ui,|ui|{
            ui.set_width(ui.available_width());
            match seite{
                Seite::Arbeit=>{
self.kostenbereich(ui,c);
 }
 Seite::Modell if self.plan.eigen()=>{ui.label("Kein Modell angebunden. In der Kostenprognose kannst du ein PLAN-Modell mit dem LV verbinden.");if ui.button("Zur Kostenprognose").clicked(){self.weg(Seite::Arbeit)}},Seite::Modell=>self.ansicht.zeichnen(ui,&mut self.plan,&mut self.wahl),
                Seite::Projekt=>{
                    ui.label(title(&self.plan.name,21.));
                    let p=&self.plan;
                    for (n,v) in [("Quelle",if p.eigen(){"Kostenprojekt"}else if p.bezug.beispiel{"Katalogbeispiel"}else{"KIONOV.plan · Format 2"}),("Projektkennung",p.bezug.projekt_id.as_str()),("Revision",p.bezug.revision.as_str())]{textzeile(ui,n,v);}
                    ui.label(txt("Prüfwert des Stands"));ui.add(Label::new(RichText::new(&p.bezug.digest).monospace().size(12.)).wrap());
                    ui.add_space(8.);
                    ui.horizontal_wrapped(|ui|{
                       if ui.button("PLAN-Datei öffnen").clicked(){self.anfordern(Aktion::Oeffnen(Datei::Plan),c)}
                       if ui.button("Entwurf laden").clicked(){self.anfordern(Aktion::Oeffnen(Datei::Entwurf),c)}
                       if ui.button("Neues Kostenprojekt").clicked(){self.anfordern(Aktion::Neu,c)}
                    });
                    if !self.plan.eigen()&&!self.plan.bezug.beispiel{self.auswertung(ui);}
                    band(ui,"Übernahme und Rückgabe");ui.label(DATEN);
                    ui.label(RUECKGABE);
                    ui.label(txt("Die PLAN-Datei bleibt unverändert. Rückgaben bleiben Entwürfe."));
                }
                Seite::Verlauf=>{for s in self.stand.fach.buch.protokoll.iter().rev(){ui.label(s);}ui.separator();
                    ui.label("Die letzten 80 lokalen Änderungen bleiben bis zum Projektwechsel oder Schließen verfügbar.");
                    if self.historie.is_empty(){ui.label(txt("Bisher gibt es keine Änderungen im Verlauf."));}
                    for (i,s) in self.historie.iter().enumerate().rev(){ui.separator();ui.label(format!("{:02}    {}",i+1,s.titel));}
                    if ui.button("Zurück zur Arbeit").clicked(){self.weg(Seite::Arbeit)}
                }
                Seite::Hilfe=>{
                    ui.label(title(NAME,20.));ui.label(KURZ);band(ui,"Bedienung");
                    for a in ["Strg+K öffnet die Suche. Wähle mit den Pfeiltasten und bestätige mit Eingabe. Esc führt zurück.","Strg+O öffnet eine .kplan-Datei. Du kannst sie auch auf das Fenster ziehen. Zum Laden eines Fachentwurfs zuerst denselben PLAN-Stand öffnen.","Strg+S sichert eine neue .json-Datei. Vorhandene Dateien bleiben unverändert. Strg+Z nimmt einen Arbeitsschritt zurück, Strg+Y wiederholt ihn.","Die Lupe und das Menü sind auch bei schmalen Fenstern erreichbar. Details zeigt Auswahl und Astra. F1 öffnet die Hilfe."]{ui.label(a);}
                    band(ui,"Entwicklungsstand");ui.label(GRENZE);ui.label("Astra verwendet lokale Regeln und auf Wunsch ein lokales KI-Modell. Rückgaben bleiben Entwürfe. Keine automatische Freigabe und kein Versand.");
                    if ui.button("Zurück").clicked(){self.weg(self.letzte)}
                }
            }
        });
        if self.schmal {
            ui.add_space(10.);
            if primary(ui, "Auswahl und KI-Agent anzeigen").clicked() {
                self.details = true
            }
        }
    }
    fn zeichnen(&mut self, c: &Context) {
        self.import();
        self.schmal = c.screen_rect().width() < 1090.;
        if c.input(|i| i.viewport().close_requested()) && !self.exit_ok && self.offen() {
            c.send_viewport_cmd(ViewportCommand::CancelClose);
            self.bestaetigung = Some(Aktion::Schliessen);
        }
        let block = self.suche.offen
            || self.pfad.is_some()
            || self.bestaetigung.is_some()
            || self.auftrag.is_some();
        if !block {
            let command = |k| c.input_mut(|i| i.consume_key(Modifiers::COMMAND, k));
            if command(Key::K) {
                self.suchstart(c)
            }
            if command(Key::O) {
                self.anfordern(Aktion::Oeffnen(Datei::Plan), c)
            }
            if command(Key::S) {
                self.anfordern(Aktion::Oeffnen(Datei::Speichern), c)
            }
            if !c.wants_keyboard_input() {
                if command(Key::Z) {
                    self.rueck(false)
                }
                if command(Key::Y) {
                    self.rueck(true)
                }
            }
            if c.input(|i| i.key_pressed(Key::F1)) {
                self.weg(Seite::Hilfe)
            }
            if c.input(|i| i.key_pressed(Key::Escape)) {
                if self.details {
                    self.details = false
                } else if self.hinweis.is_some() {
                    self.hinweis = None
                } else {
                    self.weg(self.letzte)
                }
            }
            if let Some(p) = c.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone())) {
                self.anfordern(Aktion::Pfad(p), c)
            }
        }
        self.kopf(c);
        self.fuss(c);
        self.nav(c);
        if !self.schmal {
            self.details = false;
            SidePanel::right("auswahl")
                .resizable(false)
                .exact_width((c.screen_rect().width() * 0.247).clamp(340., 430.))
                .frame(
                    Frame::new()
                        .fill(WHITE)
                        .inner_margin(Margin::symmetric(20, 21)),
                )
                .show(c, |ui| {
                    ScrollArea::vertical()
                        .id_salt(("details", self.seite as u8))
                        .auto_shrink([false, false])
                        .show(ui, |ui| self.seitenleiste(ui));
                });
        }
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(PAPER)
                    .inner_margin(if self.schmal { 12 } else { 22 }),
            )
            .show(c, |ui| {
                if let Some((text, err)) = self.hinweis.clone() {
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .small_button("×")
                            .on_hover_text("Hinweis schließen")
                            .clicked()
                        {
                            self.hinweis = None;
                        }
                        ui.label(
                            RichText::new(text)
                                .size(13.)
                                .color(if err { RED } else { GUT }),
                        );
                    });
                }
                ScrollArea::vertical()
                    .id_salt(("arbeitsflaeche", self.seite as u8, self.details))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if self.details {
                            self.seitenleiste(ui)
                        } else {
                            self.inhalt(ui, c)
                        }
                    });
            });
        if self.suche.offen {
            self.suche(c)
        }
        if let Some(a) = self.bestaetigung.clone() {
            let ask=Modal::new(Id::new("schutz")).show(c,|ui|{
                ui.set_width(380.);ui.label(title("Ungesicherte Änderungen",20.));ui.label("Der aktuelle Entwurf enthält Änderungen. Wenn du fortfährst, gehen sie verloren.");
                ui.horizontal(|ui|{
                    if ui.button("Zurück").clicked(){self.bestaetigung=None;}
                    if ui.button("Änderungen verwerfen").clicked(){self.bestaetigung=None;self.start(a,c)}
                });
            });
            if ask.should_close() {
                self.bestaetigung = None;
            }
        }
        if let Some(job) = &self.auftrag {
            Modal::new(Id::new("laden")).show(c, |ui| {
                ui.label("PLAN-Stand wird gelesen und geprüft …");
                if ui.button("Abbrechen").clicked() || c.input(|i| i.key_pressed(Key::Escape)) {
                    job.stop.store(true, Ordering::Relaxed)
                }
            });
        }
        if let Some((art, pfad)) = &mut self.pfad {
            let art = *art;
            let response = Modal::new(Id::new("pfad")).show(c, |ui| {
                ui.set_width(460.);
                ui.label(match art {
                    Datei::Preisliste => "Preisliste (.csv, .tsv, .json)",
                    Datei::PreiseCsv => "Neue Preisliste (.csv)",
                    Datei::PreiseJson => "Neue Preisliste (.json)",
                    Datei::Anfrage => "Neues Angebotsblatt (.csv)",
                    Datei::Angebote => "Ausgefülltes Angebotsblatt (.csv oder .tsv)",
                    Datei::Bericht => "Neuer Kostenbericht (.html)",
                    Datei::Csv => "Neue LV-Datei (.csv)",
                    Datei::Blatt => "Kostenblatt (.csv)",
                    Datei::Auftrag => "PLAN-Auftrag (.json)",
                    Datei::Export | Datei::Austausch => "Neue JSON-Datei",
                    Datei::Revision | Datei::Plan => "Pfad zur .kplan-Datei",
                    Datei::Fortschreiben | Datei::Entwurf => "Pfad zur Entwurfsdatei",
                    Datei::Speichern => "Neuer Dateiname (.json)",
                });
                ui.text_edit_singleline(pfad);
                if ui.button("Bestätigen").clicked() {
                    Some(Some(PathBuf::from(pfad.trim())))
                } else if ui.button("Abbrechen").clicked() {
                    Some(None)
                } else {
                    None
                }
            });
            if response.should_close() {
                self.pfad = None
            } else if let Some(path) = response.inner {
                self.pfad = None;
                if let Some(p) = path {
                    self.datei(art, &p, c)
                }
            }
        }
    }
    fn capture(&mut self, c: &Context) {
        let Some(path) = self.capture.as_ref() else {
            return;
        };
        self.frame += 1;
        if self.frame == 5 {
            c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()))
        }
        if let Some(image) = c.input(|i| {
            i.events.iter().find_map(|e| {
                if let Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        }) {
            let bytes = image
                .pixels
                .iter()
                .flat_map(|x| x.to_array())
                .collect::<Vec<_>>();
            let mut f = std::fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(path)
                .expect("Neuer Ausgabepfad für die Sichtprobe");
            image::ImageEncoder::write_image(
                image::codecs::png::PngEncoder::new(&mut f),
                &bytes,
                image.width() as u32,
                image.height() as u32,
                image::ExtendedColorType::Rgba8,
            )
            .expect("Sichtprobe schreiben");
            self.exit_ok = true;
            self.capture = None;
            c.send_viewport_cmd(ViewportCommand::Close);
        } else if self.frame > 400 {
            panic!("Keine Antwort auf den Bildabruf")
        }
        c.request_repaint();
    }
}
impl eframe::App for App {
    fn update(&mut self, c: &Context, _: &mut eframe::Frame) {
        self.zeichnen(c);
        self.capture(c)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn test_frame(ctx: &Context, app: &mut App, w: f32, h: f32, events: Vec<Event>) -> usize {
        let frame = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))),
                events,
                ..Default::default()
            },
            |c| {
                app.zeichnen(c);
                let r = c.used_rect();
                assert!(
                    r.is_finite() && r.left() >= -2. && r.right() <= w + 2.,
                    "Ungültiges Layout bei {w} auf {} bei {:?}",
                    app.seite.titel(),
                    r
                );
            },
        );
        frame.shapes.len()
    }
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/module/ansicht3d/tests/hilfen/auswahl.rs"
    ));

    #[test]
    fn plan_3d_bauteil_ins_richtige_geschoss_und_zurueck() {
        let c = Context::default();
        let mut app = App::neu(&c, Plan::beispiel(), false, None);
        let offen = app.offen();
        app.plan_3d();
        assert!(app.ansicht.raum && !app.ansicht.liste);
        for (w, h) in [(1440., 900.), (1280., 720.), (720., 620.)] {
            for _ in 0..2 {
                test_frame(&c, &mut app, w, h, vec![]);
            }
            let a = app
                .ansicht
                .fenster
                .ansicht()
                .expect("3D-Ansicht im Modellbereich");
            let (pos, token) = sichtbares_bauteil(a, app.wahl.as_deref());
            let ziel = app
                .plan
                .teile
                .iter()
                .find(|t| t.token == token)
                .unwrap()
                .geschoss;
            for pressed in [true, false] {
                let events = vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ];
                test_frame(&c, &mut app, w, h, events);
            }
            assert_eq!(app.wahl.as_ref(), Some(&token));
            assert_eq!(app.plan.aktiv, ziel);
            app.ansicht.raum = false;
            test_frame(&c, &mut app, w, h, vec![]);
            assert_eq!(app.wahl.as_ref(), Some(&token));
            app.plan_3d();
            test_frame(&c, &mut app, w, h, vec![]);
            let a = app.ansicht.fenster.ansicht().unwrap();
            assert_eq!(a.viewer.gruppe.as_ref(), Some(&token));
        }
        assert_eq!(app.offen(), offen);
        app.plan.bezug.digest.push('0');
        test_frame(&c, &mut app, 1280., 720., vec![]);
        assert!(app.ansicht.fenster.ansicht().is_none());
    }

    #[test]
    fn fenster_und_navigation() {
        for (w, h) in [(1440., 900.), (1280., 720.), (980., 680.), (720., 620.)] {
            let c = Context::default();
            let mut app = App::neu(&c, Plan::beispiel(), false, None);
            for z in [
                Seite::Arbeit,
                Seite::Projekt,
                Seite::Modell,
                Seite::Verlauf,
                Seite::Hilfe,
            ] {
                app.weg(z);
                assert!(test_frame(&c, &mut app, w, h, vec![]) > 10);
                test_frame(&c, &mut app, w, h, vec![]);
            }
            app.menu = Menu::Symbole;
            app.details = true;
            test_frame(&c, &mut app, w, h, vec![]);
        }
    }
    #[test]
    fn suche_und_rueckweg() {
        let c = Context::default();
        let mut app = App::neu(&c, Plan::beispiel(), false, None);
        app.suchstart(&c);
        app.suche.wort = "fehlt-vollstaendig".into();
        assert!(app.treffer().is_empty());
        app.suche.wort = " UZ-04 ".into();
        assert_eq!(app.treffer()[0].2, app.plan.index("UZ-04"));
        let key = |key| Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        test_frame(&c, &mut app, 1280., 720., vec![]);
        test_frame(&c, &mut app, 1280., 720., vec![key(Key::Enter)]);
        assert_eq!(app.seite, Seite::Modell);
        assert_eq!(app.wahl.as_deref(), Some("UZ-04"));
        app.suchstart(&c);
        test_frame(&c, &mut app, 1280., 720., vec![]);
        test_frame(&c, &mut app, 1280., 720., vec![key(Key::Escape)]);
        assert!(!app.suche.offen);
    }
    #[test]
    fn projektansicht_ohne_beispieldaten() {
        let c = Context::default();
        let mut p = Plan::beispiel();
        p.bezug.beispiel = false;
        p.name = "Neuer Stand".into();
        p.bezug.revision = "Revision 42".into();
        p.teile.clear();
        let mut app = App::neu(&c, p, false, None);
        assert_eq!(app.seite, Seite::Modell);
        for z in [Seite::Projekt, Seite::Arbeit, Seite::Modell] {
            app.weg(z);
            test_frame(&c, &mut app, 1280., 720., vec![]);
        }
        app.astra();
        assert!(app.stand.markierung.is_none());
        assert_eq!(
            app.stand.vorschlag.as_deref(),
            Some(fach::pruefe(&app.plan).as_str())
        );
    }
    #[test]
    fn astra_und_aufgabenschutz() {
        let c = Context::default();
        let mut app = App::neu(&c, Plan::beispiel(), true, None);
        app.stand.notiz = "Eigene Notiz".into();
        let alt = app.stand.clone();
        app.astra();
        let neu = app.stand.clone();
        assert_ne!(alt, neu);
        assert!(app.offen());
        app.anfordern(Aktion::Neu, &c);
        assert!(app.bestaetigung.is_some());
        app.rueck(false);
        assert_eq!(app.stand, alt);
        app.rueck(true);
        assert_eq!(app.stand, neu);
    }
}
