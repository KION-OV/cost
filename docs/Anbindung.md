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

Die lokale Rechenregel funktioniert ohne Modell. Für KI unter **Astra → KI auf diesem Rechner** einen eigenen, vollständig offline betriebenen Modellserver mit OpenAI-kompatibler Chat-Completions-Schnittstelle und Funktionsaufrufen verwenden. Port und Modellkennung eintragen. Die Umgebungsvariablen `KIONOV_COST_PORT` und `KIONOV_COST_MODEL` können die Felder vorbelegen. Es wird kein Modell mitgeliefert oder heruntergeladen.

COST spricht über das lokale curl ausschließlich `http://127.0.0.1:<Port>/v1/chat/completions` an. Proxy, Weiterleitungen und curl-Konfigurationsdateien werden nicht verwendet. Verwende keinen Dienst, der selbst Daten weiterleitet. Bestätige den Offline-Betrieb und löse jede Anfrage selbst aus. Übermittelt werden Frage, ausgewählte Position mit Gewerk und Phase, Mengen, Preise, Projektregion, Angebotsnummern mit Einheitspreis und Gültigkeit, Bindungssummen, Rechenergebnisse und offene Punkte. Die Angebotsliste für das Modell enthält keine Firmennamen oder Belegtexte. Keine Kennwörter oder vertraulichen Zusatzdaten in die Frage schreiben.

Das Modell darf genau einen Aufruf von `kosten_vorschau` vorschlagen. COST prüft die Argumente und rechnet selbst. Das Argument angebot verweist auf eine lokale Angebotsnummer ab 1. Es schließt eine freie Preisangabe im selben Vorschlag aus. Du kannst den Vorschlag ändern, verwerfen oder in C einsetzen. Bei geändertem Preis einen gültigen Preisbeleg ergänzen. Eine geänderte Auswahl oder Kostenbasis verwirft veraltete Antworten. Eine laufende Anfrage kann abgebrochen werden. **Strg+Z** nimmt die Änderung zurück. Die KI trifft keine Budget-, Vergabe- oder Freigabeentscheidung.

### Lokaler Grat-Start

Der zentrale Start übergibt `KIONOV_COST_MODEL=grat` und `KIONOV_COST_PORT=18473`. Beide Felder sind in Astra editierbar. Für das Modell grat akzeptiert COST ausschließlich `http://127.0.0.1:18473/v1/chat/completions`. Bestätige den Offline-Betrieb und wähle für eine ausdrücklich bezifferte Mengenkorrektur **Nur Menge korrigieren**. Dieser Modus übergibt nur die Frage, Leistungsbezeichnung, Menge C und Einheit. Er akzeptiert als Werkzeugargumente ausschließlich eine Menge und eine Begründung. Prüfe den Vorschlag und ändere bei Bedarf die Zahl vor dem Einsetzen in C. Die Anfrage lässt sich abbrechen.

Am 17.12.2026 wurde ein synthetischer Fachfall mit dem lokalen Grat-Server geprüft. Die allgemeine Werkzeugantwort bestand die Validierung zunächst nicht. Mit dem eingeschränkten Mengenwerkzeug lieferte Grat im selben Fall 421 statt 440 m². Bei unveränderten 180 EUR/m² ergab COST 75.780 EUR für Position 03.02 und 850.780 EUR netto für das gesamte LV. Gegenüber der bisherigen Vorschau sank C um 3.420 EUR. Gegenüber B mit 400 m² betrug der Mengeneffekt +3.780 EUR. Die Ausgangsdaten blieben unverändert. Der erfolgreiche Aufruf dauerte rund 45 Sekunden. Diese Prüfung umfasst keine freien Preis- oder Angebotsanfragen.

Der Test `astra::tests::grat_mengenvorschau` ist für die gezielte Ausführung mit den beiden Startvariablen und `KIONOV_COST_GRAT_TEST=1` vorgesehen. Er nutzt die synthetischen Testdaten und benötigt den bereits laufenden lokalen Server.
