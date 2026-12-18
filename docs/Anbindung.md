# KIONOV.plan und Astra in KIONOV.cost

## Im aktuellen Programm

Der lokale Leser öffnet einen gespeicherten Stand im SQLite-Format 2. Die Verbindung ist schreibgeschützt. Header, Schema, Revision und SHA-256-Prüfwerte der Daten werden geprüft. Die Objektverweise müssen mit den Ebenen und den zugehörigen Wänden übereinstimmen. Ein fremdes Format, eine unvollständige Zuordnung oder beschädigte Prüfdaten führen zu einer Fehlermeldung. Der bisher geöffnete Stand bleibt verfügbar.

Je Ebene zeigt die Fachansicht „Mengengerüst je Geschoss“. Grundlage sind die übernommenen Zeichenobjekte. Wandachsen und rechteckige Öffnungen, ohne Abzüge. Die Anzeige macht keine Annahmen zu unbekannten fachlichen Eigenschaften.

Der Arbeitsentwurf im Format `kionov.fach/1` enthält Modul, Projekt, Revision, Prüfwert und Bearbeitungszustand. Ein anderer Quellstand wird beim Laden abgewiesen. Speichern verwendet einen neuen Namen und prüft das Ergebnis durch Wiederlesen. Die Quelle bleibt unverändert. Zwischenstände sind lokal. Eine Serververbindung ist nicht erforderlich.

## Auftrag aus PLAN

1. Erteile im gleichen Betriebssystemkonto in PLAN unter **Baustelle → Fachmodule** einen Auftrag für COST. Öffne genau die gespeicherte .kplan in COST. Die Datei bleibt schreibgeschützt.
2. Wähle **Kostenprognose → PLAN-Auftrag verknüpfen**. Alternativ kann eine passende Auftragsdatei geladen werden. Die aktive Berechtigung im persönlichen Register ist für beide Wege erforderlich. COST gleicht Projekt, Modell, Revision, Snapshot, Vorgangskennung und Fokus ab. Ein leerer Fokus ist für quantities zulässig.
3. Ergänze oder importiere das LV und wähle die Mengenbelege. Der Fokus dient der Auswahl. Die Prognose bezieht alle Positionen ein. Prüfe die offenen Angaben und übernimm die Vorschau. Ein persönlicher Prüfvermerk dokumentiert die lokale Prüfung.
4. Über **Rückgabe** entsteht eine neue JSON-Datei im [gemeinsamen Format](Koordination.md). COST liest vor der Ausgabe das Modell erneut und vergleicht den aktiven Auftrag mit dem gebundenen Auftrag. Das Ergebnis cost.variance enthält Mengenquellen, Objektbezüge, Phasen, Preise und Abweichungen. Die interne Vergabeliste, Auftragnehmer, eigene Notizen und frühere Kostenstände bleiben im Kostenprojekt. Keine automatische Zustellung, Freigabe oder Veröffentlichung.
5. Bei Rückzug bleibt das lokale Projekt bearbeitbar. Löse die Verknüpfung oder wähle einen neuen Auftrag. Für eine geänderte bereits übernommene Rückgabe ist eine neue Vorgangskennung erforderlich. Ein Entwurf allein erteilt keine Rechte. Protokoll und Prüfvermerk sind lokale Angaben, keine Signatur oder Berechtigungsverwaltung.

Bei Revisionswechsel werden nur geänderte Mengen neu gebildet. Bei manuellen Korrekturen zeigt COST den Konflikt. Die Datei selbst muss zur bisherigen Revisionskette gehören. Einzelobjekte und Maße sind geschossbezogen. P27, HF-03 und die Beispielübergabe dienen ausschließlich automatisierten Tests.

## Astra

Die lokale Rechenregel funktioniert ohne Modell. Für KI unter **Gespräch mit Astra → Lokales Modell** einen eigenen, vollständig offline betriebenen Modellserver mit OpenAI-kompatibler Chat-Completions-Schnittstelle und Funktionsaufrufen verwenden. Port und Modellkennung eintragen. Die Umgebungsvariablen `KIONOV_COST_PORT` und `KIONOV_COST_MODEL` können die Felder vorbelegen. Es wird kein Modell mitgeliefert oder heruntergeladen.

COST spricht über das lokale curl ausschließlich `http://127.0.0.1:<Port>/v1/chat/completions` an. Proxy, Weiterleitungen und curl-Konfigurationsdateien werden nicht verwendet. Verwende keinen Dienst, der selbst Daten weiterleitet. Bestätige den Offline-Betrieb und löse jede Anfrage selbst aus. Im Gespräch erhält das lokale Modell die Frage, die letzten sechs Gesprächsbeiträge und einen Auszug mit bis zu 32 LV-Positionen. Auswahl, letzter Bezug und zur Frage passende Bezeichnungen haben Vorrang. Zu Auswahl und letztem Bezug gehören auch Budget, Menge B, PLAN-Menge, Preisfixierung, Restkosten und bis zu 16 nummerierte Angebotswerte ohne Firmennamen. Keine Kennwörter oder vertraulichen Zusatzdaten in die Frage schreiben. **Gespräch löschen** leert den lokalen Verlauf und verwirft die aktuelle Antwort. Ein Projektwechsel setzt das Gespräch zurück.

Ein Satz genügt. Das Werkzeug `kosten_dialog` ordnet der Anfrage eine Zielposition und eine Aktion zu. Unterstützt sind Mengenkorrektur, Einheitspreis, Menge aus PLAN oder B, ungesperrtes Budget, Restkosten bestehender Aufträge, Übernahme eines Angebotspreises, Erklärung und Rückfrage. Erhöhungen und Minderungen beziehen sich auf den jeweiligen bisherigen Wert. Die Rechenprüfung erfolgt in COST. Für einen geänderten freien Preis ist ein eigener Beleg erforderlich. Ein Budgetbeschluss bleibt gesperrt. Bei einer Rückfrage kannst du direkt im selben Feld antworten. Prüfe immer die angezeigte Leistung und den Zahlenwert. Spracherkennung und Zuordnung können fehlschlagen.

Eine geänderte Auswahl oder Kostenbasis verwirft veraltete Antworten. **In den Kostenentwurf einsetzen** übernimmt den geprüften Vorschlag lokal. **Strg+Z** nimmt die Änderung zurück. Die KI trifft keine Vergabe- oder Freigabeentscheidung. Die Eingabe im LV bleibt auch bei ausgefallenem Modellserver verfügbar.

### Lokaler Grat-Start

Der zentrale Start übergibt `KIONOV_COST_MODEL=grat` und `KIONOV_COST_PORT=18473`. Beide Felder sind in Astra editierbar. Für das Modell grat akzeptiert COST ausschließlich `http://127.0.0.1:18473/v1/chat/completions`. Bestätige den Offline-Betrieb. Für den normalen Dialog genügt **Astra fragen**. Optional begrenzt **Nur Menge korrigieren** das Werkzeug auf die gewählte Position. Dieser Modus übergibt nur die Frage, Leistungsbezeichnung, Menge C und Einheit. Er akzeptiert als Werkzeugargumente ausschließlich eine Menge und eine Begründung. Prüfe den Vorschlag und ändere bei Bedarf die Zahl vor dem Einsetzen in C. Die Anfrage lässt sich abbrechen.

Am 17.12.2026 wurde ein synthetischer Fachfall mit dem lokalen Grat-Server geprüft. Die allgemeine Werkzeugantwort bestand die Validierung zunächst nicht. Mit dem eingeschränkten Mengenwerkzeug lieferte Grat im selben Fall 421 statt 440 m². Bei unveränderten 180 EUR/m² ergab COST 75.780 EUR für Position 03.02 und 850.780 EUR netto für das gesamte LV. Gegenüber der bisherigen Vorschau sank C um 3.420 EUR. Gegenüber B mit 400 m² betrug der Mengeneffekt +3.780 EUR. Die Ausgangsdaten blieben unverändert. Der erfolgreiche Aufruf dauerte rund 45 Sekunden. Diese Prüfung umfasst keine freien Preis- oder Angebotsanfragen.

Der Test `astra::tests::grat_mengenvorschau` ist für die gezielte Ausführung mit den beiden Startvariablen und `KIONOV_COST_GRAT_TEST=1` vorgesehen. Er nutzt die synthetischen Testdaten und benötigt den bereits laufenden lokalen Server.

### Prüfung des freien Gesprächs

Der aktuelle Test `grat_mengenvorschau` verwendet den normalen Gesprächsmodus. Am 17.12.2026 war die synthetische Position Erdarbeiten ausgewählt. Die Frage „Von der Fassade sind's jetzt nur noch vierhunderteinundzwanzig Quadratmeter. Was macht das beim Preis aus?“ enthielt weder Positionskennung noch Werkzeugnamen. Der erste Lauf verwechselte Zielwert und Abzug. Im überarbeiteten Werkzeug ist ein Wert ohne Vorzeichen ein Zielwert. Ein ausdrücklich genannter Unterschied wird mit Vorzeichen übergeben und lokal verrechnet.

Der erneute Lauf mit demselben Satz über Grat ergab Position 03.02 und 421 m². Bei 180 EUR/m² blieben der Preiseffekt und der Auftragseffekt null. Die Vorschau ergab 850.780 EUR netto. Die Ausgangsdaten blieben unverändert. Die Antwort dauerte unter gemeinsamer Nutzung etwa 102 Sekunden. Weitere Formulierungen und mehrstufige Gespräche sind mit diesem Lauf nicht abgedeckt.
## Mengen aus Decken und Wandprofilen

COST liest in Format 2 zusätzlich `book.decken.liste` und `book.volumes.forms`. Bei BIM-12 erhält jede Schicht eine eigene Kostenreferenz. Ohne passenden PLAN-Token dient Projekt plus `decke/{id}` als lokale Referenz. Die Zuordnung enthält Schichtindex, Typ, Rolle und Material. Lokale Referenzen sind kein PLAN-Fokus. Bei geänderter Zuordnung die Position neu prüfen.

Die Fläche ist die horizontale Projektion mit Schichtrand und den für die Schicht wirksamen Öffnungen. Überlappende Aussparungen werden im gemeinsamen Bereich einmal abgezogen. Das Volumen berücksichtigt die veränderliche Dicke im linearen Gefälle. Die Unterkante bezieht sich auf den Fertigfußboden. Bei möglichen Doppelansätzen mit einer Geschossplatte oder weiteren Decken prüft COST die räumlichen Grenzen. Diese konservative Prüfung kann bei versetzten Konturen auch unkritische Fälle melden.

Für BIM-10 verwendet COST die Achslänge und bei geeigneten Profilen die veränderliche Höhe und Dicke für das Bruttovolumen. Bei Dachverschnitt oder Neigung bleibt nur die belegbare Achslänge verfügbar. Bei Bögen oder besonderen Laibungen ist die Fassadenfläche manuell nachzuweisen. **Zuordnung lösen und eigenes Aufmaß eingeben** erhält den letzten Wert zur Bearbeitung. Prüfe ihn und ergänze den Mengenbeleg.

Ein Aufmaßblatt behält den damaligen Objekt- und Revisionsbezug. Nach einem Modellwechsel muss ein offener Entwurf vor der Übernahme erneut geprüft werden. Der interne Rechnungsverlauf bleibt im Kostenprojekt. Die PLAN-Rückgabe ist ein Entwurf mit Kostenwerten und Mengenbezug.
