# KIONOV.cost

**Baukostenplanung** · Entwicklungsstand 0.1.0

Kostenblätter importieren, Fassadenmengen aus PLAN prüfen und Budget, Prognose B und Vorschau C je Position vergleichen.

[Arbeitsablauf](#ausprobieren) · [Produktziel](docs/Produkt.md) · [Websitetext](docs/Website.md) · [Arbeitspakete](docs/Arbeitspakete.md) · [Design](docs/Design.md) · [PLAN und Astra](docs/Anbindung.md)

![Frühere Windows-Ansicht von KIONOV.cost mit dem synthetischen Teststand](docs/Arbeitsplatz.png)

## Starten

Benötigt werden ein aktuelles stabiles Rust mit Cargo, ein C-Compiler für das mitgelieferte SQLite und eine grafische Umgebung mit OpenGL. Unter Windows ist eine vollständige MSVC- oder GNU-Werkzeugkette möglich. Unter Linux sind die Entwicklungsdateien der verwendeten X11- oder Wayland-Umgebung nötig.

```sh
git clone https://github.com/KION-OV/cost.git
cd cost
cargo run --locked
```

Der erste Build kann Pakete von crates.io laden. Mit vorhandenem Cargo-Cache lässt sich `--offline` ergänzen. Das Programm öffnet die Projektanlage. Die Beispieldaten gehören ausschließlich zu den Tests. Für die lokale Kostenplanung ist kein Dienst erforderlich.

## Ausprobieren

Lege ein Kostenprojekt mit eigenem Namen an oder öffne eine PLAN-Datei. Gehe zu **Kostenprognose**. Vergib einen Positionscode und wähle **+ Position** oder importiere ein LV. Trage Stichtag, Gewerk, Bezeichnung, Einheiten, Budget, Menge, Preis und Belegdaten ein. Die Ausgangswerte aus B werden für C vorgeschlagen. Ändere anschließend die Menge in C und vergleiche die Auswirkungen unter **Abweichungen**.

Speichere mit **Strg+S** als neue JSON-Datei. Lokale Projekte lassen sich direkt über **Öffnen → Kostenprojekt / Entwurf** laden. Ein gespeichertes LV lässt sich nachträglich über **Modell anbinden** mit dem ausgewählten PLAN-Stand verbinden. Die lokale Originaldatei bleibt erhalten. Bei modellgebundenen Entwürfen zuerst die zugehörige .kplan öffnen. Zum Weiterarbeiten mit einem bereits fortgeschriebenen Modell dient **Öffnen → Älteren Entwurf fortschreiben**. Die gespeicherte Revision muss in der Kette des geöffneten Modells enthalten sein.

## Mit einem PLAN-Projekt arbeiten

Ziehe eine .kplan-Datei im Format 2 ins Fenster oder öffne sie über **Strg+O**. Beim Projektwechsel wird der gespeicherte Modellstand geprüft. In der Objektliste kannst du nach Art oder Kennung filtern, im Grundriss das Geschoss wechseln, zoomen und Bauteile auswählen. Unter **Projektstand** findest du „Mengengerüst je Geschoss“. Ein Klick auf den Geschossnamen öffnet die entsprechende Ebene.

- **Strg+K** sucht Positionen, Gewerke, Bereiche und Bauteile. Pfeiltasten wechseln den Treffer. Eingabe öffnet ihn, Esc führt zurück.
- **Strg+S** schreibt den Entwurf in eine neue JSON-Datei. Ein bestehender Dateiname wird abgewiesen. Bei Modellbezug zuerst den zugehörigen PLAN-Stand laden.
- **Strg+Z** und **Strg+Y** nehmen Änderungen zurück oder wiederholen sie. Im Textfeld gilt die lokale Textbearbeitung.
- **F1** öffnet die Hilfe. Bei schmalem Fenster liegen Auswahl und Astra unter **Details**.

Beispieldaten und reale Projekte bleiben getrennt. Der Import erschließt die gespeicherten Zeichenobjekte. Er liefert noch keine vollständige semantische Übergabe zwischen den Programmen.

## Entwickeln und prüfen

```sh
cargo fmt --all -- --check
cargo test --locked
cargo build --locked
cargo run --locked -- --check
cargo run --locked -- --check "Projekt.kplan"
cargo run --locked -- --capture Sichtprobe.png --size 1440x900
cargo run --locked -- --grat
```

`--check` gibt lokal eine JSON-Zusammenfassung aus. Bei echten Projekten kann sie Projektangaben enthalten. Für Screenshots einen freien Dateinamen wählen. `--grat` zeigt den App-Rahmen ohne zweite Wortmarke. Eine Integration in die Systemleiste wird dadurch nicht simuliert.

## Richtpreise aus Südtirol

Öffne in der **Kostenprognose** den Bereich **Richtpreise · Südtirol 2026**. Beim ersten Einsatz auf einem neuen Rechner kannst du die [amtliche Positionsdatei der Autonomen Provinz Bozen](https://contratti-pubblici.provincia.bz.it/de/informationssystem-offentliche-vertraege/richtpreisverzeichnis-2026) mit curl laden. Es werden nur die öffentlichen Daten angefordert. Nach dem Download funktioniert der Katalog offline. Der Rohbestand wird getrennt vom Projekt im persönlichen Datenordner gehalten.

Suche nach Code oder mehreren Begriffen. Grenze die Liste nach Kapitel, LV-Einheit, Mindestumweltkriterien (MUK) oder vorhandenen Werten ein. Prüfe Hauptposition und Leistungstext. Ein Elementarpreis für Material kann andere Leistungen ausschließen als eine vollständige Lieferung mit Einbau.

- **Als LV-Position anlegen** übernimmt den amtlichen Code, die Einheit, eine Kurzbezeichnung und, falls vorhanden, den Nettopreis für B und C. Ergänze Menge, Budget und Projektstichtag. Fehlende Preise erfordern einen eigenen Beleg.
- **Preis für … in C einsetzen** ändert ausschließlich den Preisansatz der ausgewählten Position. Bestehende Mengen, Budget, B und Preisfixierungen bleiben geschützt. Die Auswahl der passenden Leistung liegt bei der bearbeitenden Person. Strg+Z nimmt die Übernahme zurück.
- Die Ausgabe enthält 21.681 eindeutige Codes in 41 Kapiteln. Bei 5.520 fehlt ein Preis. Von 16.161 Werten sind sieben Prozentansätze. Diese lassen sich recherchieren und müssen gesondert kalkuliert werden.
- Verwendet wird die Spalte **Preis** ohne MwSt. Allgemeine Spesen und Unternehmensgewinn werden nicht erneut addiert. Als Preisstand verwendet COST das Veröffentlichungsdatum im Amtsblatt am 30.06.2026 und als reguläres Ende den 31.12.2026. Sonderfälle der Übergangsfrist laut AOV-Rundschreiben 2/2026 sind projektbezogen zu prüfen. Katalogwerte sind regionale Richtwerte.

## Kostenblatt und Mengenbeleg

1. **Kostenblatt** liest UTF-8 mit Semikolon, Komma oder Tabulator und optionalen Anführungszeichen. Maximal 1 MiB und 1.000 Positionen, ein Datensatz pro Zeile. Ordne die Spalten anhand der Vorschau zu. Die [Testdatei](beispiele/kosten.csv) zeigt die Feldnamen. Der Positionscode ist erforderlich und eindeutig. Du kannst unvollständige Angaben im LV ergänzen. Ein erneuter Import derselben Zeilen erhält Korrekturen. Geänderte Zeilen bieten Menge und Preis separat an. Prüfe danach den Vergleich und schließe ihn ab. Fixierte Preise bleiben geschützt.
2. Trage den Stichtag als JJJJ-MM-TT ein. Budget ist der Nettobetrag je Position in EUR. MengeB hat bis zu drei, PreisB und Budget bis zu zwei Nachkommastellen. Komma oder Punkt ohne Tausendertrennzeichen verwenden. Einheit und Preiseinheit müssen übereinstimmen, etwa beide m². Leere Felder bleiben offen. 0 ist ein gültiger Preis. Prüfe Preisstand, GültigBis und Beleg für C. Der Zeitraum gilt einschließlich beider Grenzen. B bleibt als historische Rechnung erhalten.
3. Wähle eine m²-Position und öffne **Mengenbeleg und Quelle wählen**. Markiere nur zugehörige Fassadenwände. Netto v1 rechnet je Auswahl mit Achslänge mal Höhe und zieht alle eindeutig zugeordneten rechteckigen Fenster und Türen ab. Prüfe Überlappungen und Sondergeometrien selbst. Es gibt keine automatische Außenwanderkennung. Die Auswahl ersetzt die Blattmenge in C. Eine manuelle Eingabe bleibt als Korrektur erkennbar.
4. **Abweichungen** zeigt die bisherige Budgetabweichung sowie Mengen- und Preiseffekt. COST rundet jede Position kaufmännisch auf Cent. Der Zwischenbetrag verwendet die neue Menge und den alten Preis. Die Differenzen zu B und C ergeben die beiden Effekte. Bei offenen Positionen sind Spaltensummen vorläufig.
5. Übernimm C bei Astra oder korrigiere zuvor die Eingaben. **Übernahme zurücknehmen** behält die Vorschau. Strg+Z und Strg+Y führen durch einzelne Bearbeitungsschritte. Sichere den Entwurf vor **Neue Revision**. COST prüft Projektkennung und höhere Standnummer. Nur geänderte Aufmaße werden neu gebildet. Bei Konflikten die eigene Korrektur bestätigen oder die PLAN-Menge wählen. Der Preis bleibt erhalten.
6. Für **Brutto** entfällt der Öffnungsabzug. Als Einzelobjekt sind Stückzahl (St, Stk oder Stück), Länge (m), Öffnungsfläche (m²) und Wandvolumen ohne Abzug (m³) möglich. Prüfe Maße und Bauteilzuordnung. Fehlende Geometrie kann über einen anderen Mengenbeleg ersetzt werden. Bauphasen werden an der Position eingetragen.

## Budget, Vergaben und Ausgaben

- Unter **Budget und Prognosen** dokumentierst du einen vorliegenden Budgetbeschluss mit Datum, Person und Rolle. Budget und B sind dann gesperrt. Beginne für eine Änderung einen neuen Budgetentwurf. Frühere Beschlüsse und benannte Prognosen bleiben im Projekt gespeichert. Bei gleicher Revision und passender Positionsstruktur kann ein Stand als neue Vorschau dienen.
- Unter **Aufträge, Nachträge und Rechnungen** erfasst du je Position den zugehörigen Nettoteil eines Belegs. Der Auftrag benötigt eine Nummer und einen Auftragnehmer. Nachträge und Minderungen verändern die Auftragssumme. Rechnungen und Gutschriften verändern das Ist. Die Restbindung je Auftrag beträgt mindestens null. Überhänge werden separat gezeigt. Die Aufstellung dient der Kostenkontrolle. Sie löst keine Buchung, Zahlung oder Freigabe aus.
- **LV als CSV** liefert C als neue Ausgangswerte für einen weiteren LV-Import. Die zusätzlichen Ergebnisspalten enthalten Centbeträge und offene Angaben. **Export** schreibt den vollständigen internen Vergleich als JSON einschließlich Aufträgen, Belegen und gespeicherten Kostenständen. Für die verlustfreie Weiterarbeit dient **Entwurf sichern** (bis 32 MiB). Jede Ausgabe verwendet einen neuen Dateinamen.
- **PLAN-Auftrag verknüpfen** bindet nach ausdrücklicher Auswahl den Auftrag aus dem persönlichen PLAN-Register. Die [Anleitung zu PLAN und Astra](docs/Anbindung.md) erklärt die Prüfung und die lokale KI-Konfiguration.

Alte Einpositionsentwürfe sind mit dem neuen Fachinhalt nicht kompatibel. Die bisherigen Bildschirmbilder dokumentieren den früheren Arbeitsplatz.

Die [Entwicklungsanleitung](docs/Entwicklung.md) beschreibt die Codebereiche, den optionalen Windows-Build und die Testdaten. [Design.html](docs/Design.html) nach dem Klonen direkt im Browser öffnen. Die Galerie enthält den laufenden Arbeitsplatz und 2 Entwurfsansichten. Die Anzeige auf GitHub funktioniert über [Design.md](docs/Design.md).

Internes KIONOV-Projekt. Die mitgelieferten Schriften und Symbole behalten ihre jeweiligen [Lizenzhinweise](assets/).

## Eigene Preisbibliothek

Wähle die Projektregion oder gib ein eigenes Preisgebiet ein. Verwende dieselbe Schreibweise für die Preise. **Eigene Preisbibliothek** speichert Nettopreise in EUR projektübergreifend im persönlichen COST-Ordner in `preise.sqlite`. Verwende nur Preislisten, die du für diesen Zweck nutzen darfst. Für Österreich und Deutschland kannst du eigene Daten, Angebote und geeignete lizenzierte Listen im Austauschformat verwenden. COST rechnet Südtiroler Preise nicht in andere Regionen um.

1. Wähle **Neuer Preis** oder **Aus LV übernehmen**. Ergänze Gewerk, Code, Leistung, Einheit, Preis, Beleg, Preisstand, Gültigkeit und gegebenenfalls Anbieter. **Bearbeiten** erlaubt eine Korrektur oder eine prozentuale Fortschreibung mit neuem Stand und Beleg. Die Berechnung rundet auf Cent. Eine Fortschreibung ist eine eigene Annahme.
2. Region, Code, Gewerk, Bezugseinheit und Anbieter bilden eine Preisreihe. Für denselben Stand musst du eine Korrektur bestätigen. **Verlauf** erhält die vorherigen Werte und archivierte Preise. Bibliotheksänderungen sind nach dem Speichern projektübergreifend wirksam. Die im Projekt verwendeten Preise bleiben als Kopie mit Beleg erhalten.
3. **Preise fortschreiben** zeigt den jüngsten gültigen Stand für passende Reihen und rechnet die Auswirkung vor. Wähle die Änderungen einzeln aus. Mehrdeutige Anbieter direkt vergleichen. Die Auswahl der fachlich richtigen Leistung bleibt bei dir. Bei parallelen Änderungen zuerst die Bibliothek neu laden.
4. Preislisten als CSV oder als JSON mit der Formatkennung `kionov.cost.preise/1` exportieren. Der Export enthält aktive Preise. Für CSV und TSV in UTF-8 sind die folgenden Spalten erforderlich.

```text
Region;Code;Gewerk;Position;Einheit;Waehrung;Netto;Preis;Preisstand;GueltigBis;Beleg
```

Waehrung muss EUR sein und Netto den Wert ja haben. Firma, Herkunft, Vorgaenger und Rechnung sind optional. Pro Datei sind bis zu 50.000 bepreiste Zeilen und 32 MiB möglich. Die Formate sind kein zertifizierter GAEB- oder ÖNORM-Austausch.

## Angebote, Bindung und Prognose

**Angebotsblatt erstellen** erzeugt eine lokale Datei mit den Leistungen und Mengen. Fülle Preis, Preisstand, GueltigBis, Beleg und Firma aus und lasse die Basis unverändert. Unbepreiste Zeilen bleiben beim Einlesen außen vor. **Angebote einlesen** vergleicht den Bezug zum Modell und LV. Bestätige die Auswahl und öffne den **Preisspiegel** an der Position. Alternativ ein Angebot direkt erfassen. Bei Mengenänderungen eine neue Angebotsrevision prüfen. Nur eine ausdrücklich leer gelassene Angebotsmenge erlaubt bei der manuellen Eingabe einen mengenunabhängigen Preis.

**In C einsetzen** verwendet den Angebotspreis. **Bestehenden Auftrag zuordnen** erfasst die tatsächlich beauftragte Menge und den Betrag mit Angebotsbeleg. Es wird keine Bestellung versendet. Mit Aufträgen gilt für C der höhere Wert aus Kalkulation und Ist plus Restbindung. Gibst du die weiteren noch zu vergebenden Kosten ausdrücklich an, ergibt sich C aus Ist plus Restbindung plus dieser Eingabe. Null bedeutet vollständig vergeben. Der Auftragseffekt ist C abzüglich Kalkulation. Die Summe aus B, Mengeneffekt, Preiseffekt und Auftragseffekt ergibt bei vollständigen Angaben C.

**Bericht** schreibt einen druckbaren internen HTML-Entwurf mit Rechenweg, offenen Angaben, Angeboten, Aufträgen und Mengenänderungen. Behandle ihn und den vollständigen JSON-Export vertraulich. Astra kann über den konfigurierten lokalen Modellserver ein Angebot anhand seiner Nummer vorschlagen. Prüfe Anbieter und Beleg in der Vorschau. Die lokale Rechenprüfung erfolgt unabhängig vom Modell.

## PLAN-Platten und Treppenöffnungen

Im Modell zeigt **Geschossplatten, Fußbodenaufbau und Dach** die gelesenen Schichten. In der Kostenprognose eine Position mit m² oder m³ auswählen und **Mengenbeleg und Quelle wählen** öffnen. Nach Geschoss, Bauteil oder Kennung filtern. Die Auswahl ersetzt die Menge in C. Derselbe PLAN-Token ist pro Bezugseinheit nur einmal zuordenbar. Beton und Bodenaufbau haben eigene Kennungen. Prüfe, dass Flächen- und Volumenpositionen verschiedene Leistungen betreffen.

COST ermittelt die Bruttofläche aus dem geschlossenen Polygon. Im oberen Geschoss wird die Aussparung der zugehörigen Treppe einschließlich seitlicher Zugabe abgezogen. Die Öffnung beginnt nach den überdeckten Auftritten und endet am Austritt. Der Abzug gilt für die Rohplatte und den darauf liegenden Fußbodenaufbau. Türen und Fenster ändern diese Fläche nicht. Für die Dachplatte gilt die eigene Kontur ohne Treppenausschnitt. Das Volumen ergibt sich aus der ungerundeten Nettofläche mal Schichtdicke. Das LV erhält die Menge mit drei Nachkommastellen.

Die Höhe des fertigen Fußbodens bezieht sich auf das PLAN-Bezugsgeschoss mit Höhenversatz. Zwischen zwei Geschossen gelten die lichte Höhe unten und beide Schichtdicken oben. Die Unterkante der Dachplatte liegt eine lichte Höhe über dem obersten Fertigfußboden. Fehlende Höhen bleiben offen. Ungültige Konturen und ungeklärte Treppenöffnungen sperren die betroffene Nettofläche. Eine fehlende Dicke sperrt das Volumen.

Die Zuordnung folgt dem dauerhaften PLAN-Token aus dem Projektkopf. Ohne eindeutige Zuordnung bleibt sie offen. Bestehende LV-Mengen aus anderen Quellen bleiben erhalten. Bei einer geänderten PLAN-Menge mit manueller Korrektur erscheint der Vergleich. Die aktuelle Zuordnung, Quelle und Geometrie stehen im Mengenbeleg und im internen Bericht. Der JSON-Export enthält zusätzlich die Konturprüfsumme und die Eckpunkte der Treppenöffnung.

## Mit Astra sprechen

Unter **Gespräch mit Astra** den lokalen Offline-Betrieb bestätigen und das Anliegen in eigenen Worten eingeben. **Astra fragen** ordnet die Leistung zu und zeigt die Vorschau. Antworten auf Rückfragen und Korrekturen gehören in dasselbe Feld. Die [Anleitung](docs/Anbindung.md) beschreibt den begrenzten Gesprächskontext und die unterstützten Änderungen.
