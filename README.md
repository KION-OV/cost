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

Der erste Build kann Pakete von crates.io laden. Mit vorhandenem Cargo-Cache lässt sich `--offline` ergänzen. Das Programm startet direkt mit Beispieldaten. Ein weiterer Checkout, ein Server und ein API-Schlüssel sind für diesen Stand entbehrlich.

## Ausprobieren

Wähle 03.02 über Strg+K. P27 enthält für HF-03 bereits 440 m². Die Änderung von 400 auf 440 m² zu 180 €/m² erhöht die Prognose um 7.200 € auf 854.200 €. Ändere den Einheitspreis und prüfe, wie sich der Preiseffekt separat auswirkt.

**Entwicklungsgrenze**

Die sieben Positionen im Startprojekt enthalten fiktive Nettowerte. Es gibt noch keine angebundene Preisdatenbank, Vertragsfortschreibung oder Abrechnung.

Astra verwendet hier lokale Regeln. Vorschläge lassen sich prüfen, übernehmen und zurücknehmen. Ein KI-Dienst ist noch nicht angebunden. Der [Produktentwurf](docs/Produkt.md) beschreibt den geplanten Ausbau.

## Mit einem PLAN-Projekt arbeiten

Ziehe eine .kplan-Datei im Format 2 ins Fenster oder öffne sie über **Strg+O**. Beim Projektwechsel wird der gespeicherte Modellstand geprüft. In der Objektliste kannst du nach Art oder Kennung filtern, im Grundriss das Geschoss wechseln, zoomen und Bauteile auswählen. Unter **Projektstand** findest du „Mengengerüst je Geschoss“. Ein Klick auf den Geschossnamen öffnet die entsprechende Ebene.

- **Strg+K** sucht Bereiche und Bauteile. Pfeiltasten wechseln den Treffer. Eingabe öffnet ihn, Esc führt zurück.
- **Strg+S** schreibt den Entwurf in eine neue JSON-Datei. Ein bestehender Dateiname wird abgewiesen. Zum Wiederöffnen zuerst denselben PLAN-Stand laden.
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

## Kostenblatt und Mengenbeleg

1. Öffne ein echtes Projekt und wähle **Kostenprognose → Kostenblatt**. Verwende die Kopfzeile aus [kosten.csv](beispiele/kosten.csv) für deine eigenen Daten. Das Beispielblatt ist für P27 reserviert. CSV in UTF-8 mit Semikolon, ohne Anführungszeichen, maximal 1 MiB und 1.000 Positionen. Spaltennamen und eindeutige Positionscodes sind verbindlich. Prüfe die Zuordnung nach Spaltennamen und bestätige. Ein identischer Import erhält Korrekturen. Für eine andere Budgetbasis das Projekt neu öffnen.
2. Trage den Stichtag als JJJJ-MM-TT ein. Budget ist der Nettobetrag je Position in EUR. MengeB hat bis zu drei, PreisB und Budget bis zu zwei Nachkommastellen. Komma oder Punkt ohne Tausendertrennzeichen verwenden. Einheit und Preiseinheit müssen übereinstimmen, etwa beide m². Leere Felder bleiben offen. 0 ist ein gültiger Preis. Prüfe Preisstand, GültigBis und Beleg für C. Der Zeitraum gilt einschließlich beider Grenzen. B bleibt als historische Rechnung erhalten.
3. Wähle eine m²-Position und öffne **Mengenbeleg und Quelle wählen**. Markiere nur zugehörige Fassadenwände. Netto v1 rechnet je Auswahl mit Achslänge mal Höhe und zieht alle eindeutig zugeordneten rechteckigen Fenster und Türen ab. Prüfe Überlappungen und Sondergeometrien selbst. Es gibt keine automatische Außenwanderkennung. Die Auswahl ersetzt die Blattmenge in C. Eine manuelle Eingabe bleibt als Korrektur erkennbar.
4. **Abweichungen** zeigt die bisherige Budgetabweichung sowie Mengen- und Preiseffekt. COST rundet jede Position kaufmännisch auf Cent. Der Zwischenbetrag verwendet die neue Menge und den alten Preis. Die Differenzen zu B und C ergeben die beiden Effekte. Bei offenen Positionen sind Spaltensummen vorläufig.
5. Übernimm C bei Astra oder korrigiere zuvor die Eingaben. **Übernahme zurücknehmen** behält die Vorschau. Strg+Z und Strg+Y führen durch einzelne Bearbeitungsschritte. Sichere den Entwurf vor **Neue Revision**. COST prüft Projektkennung und höhere Standnummer. Nur geänderte Aufmaße werden neu gebildet. Bei Konflikten die eigene Korrektur bestätigen oder die PLAN-Menge wählen. Der Preis bleibt erhalten.
6. **Export** schreibt eine neue lokale JSON-Datei mit Nettowerten, Quellen, offenen Angaben, Positionen und Summen in Cent. **Auftrag** und **Rückgabe** dienen der [PLAN-Übergabe](docs/Koordination.md). Beim Start ist der Testauftrag bereits geladen. Nach der Übernahme erzeugt die Rückgabe einen lokalen Entwurf. Eine Änderung nach Übernahme benötigt für eine weitere gekoppelte Rückgabe eine neue Vorgangskennung. Reale Dateien liefern noch keine bestätigte Modellkennung, Snapshot-Zuordnung und Rechte. Ihre gekoppelte Rückgabe bleibt gesperrt.

Alte Einpositionsentwürfe sind mit dem neuen Fachinhalt nicht kompatibel. Die bisherigen Bildschirmbilder dokumentieren den früheren Arbeitsplatz.

Die [Entwicklungsanleitung](docs/Entwicklung.md) beschreibt die Codebereiche, den optionalen Windows-Build und die Testdaten. [Design.html](docs/Design.html) nach dem Klonen direkt im Browser öffnen. Die Galerie enthält den laufenden Arbeitsplatz und 2 Entwurfsansichten. Die Anzeige auf GitHub funktioniert über [Design.md](docs/Design.md).

Internes KIONOV-Projekt. Die mitgelieferten Schriften und Symbole behalten ihre jeweiligen [Lizenzhinweise](assets/).
