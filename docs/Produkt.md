# KIONOV.cost · Baukostenplanung

[Start](../README.md) · [PLAN und Astra](Anbindung.md) · [Ansichten](Design.md) · [Übergabe](../beispiele/uebergabe.json) · [Arbeitspakete](Arbeitspakete.md)

Interner Entwicklungsentwurf · 17.12.2026 · Die Bilder zeigen beabsichtigte Arbeitsschritte mit Beispieldaten.

> Dieses Dokument beschreibt das Produktziel. Den heute ausführbaren Umfang und die Grenzen der Entwicklungsversion zeigt die [Startanleitung](../README.md).

## Ziel und Nutzer

Eine geänderte Fassadenfläche bis zur Gesamtprognose nachvollziehen und Mengen-, Preis- und Budgetänderungen getrennt ausweisen.

Kostenplanung pflegt Ansätze und Prognosen. Architektur liefert Mengen. Die Projektleitung fixiert Budgets. Beteiligte erhalten nur explizit freigegebene Ausschnitte.

## Entwurfsansicht

![Kostenvergleich für sieben Gewerke mit markierter Holzfassade und nachvollziehbarem Mehrbetrag von 7.200 Euro.](Bilder/KIONOV.cost.webp)

## Erste fachlich nutzbare Version

Netto in EUR für ein Beispielprojekt mit sieben Gewerken, einfachem Positionsbaum und einem unabhängigen Budgetstand. Tabellenimport mit bestätigter Spaltenzuordnung. Kein automatischer Eingriff in Verträge oder Rechnungen.

## Daten aus KIONOV.plan

### Übernehmen

Modellmengen je Bauteil und Geschoss, Öffnungsabzüge, Regeln für Netto- und Bruttomengen, Bauphasen und Revisionsvergleich.

### Fachdaten ergänzen

COST ergänzt Positionsstruktur, Preisstand, Währung, externe Mengenbelege, Budget und Prognosen. Ein Mengenblatt aus PLAN behält seine Bauteilherkunft.

### Neue PLAN-Revision prüfen

Bei neuer Fläche nur geänderte Mengen neu bewerten. Eine manuelle Korrektur derselben Zeile wird als Konflikt gezeigt.

### An PLAN zurückgeben

Kostenbezug je Element, Variantenvergleich und ungeklärte Mengen, nur für berechtigte Rollen.

Der Einstieg bindet quantities an die PLAN-Revision. Die aktive Auswahl (HF-03) ist der Startpunkt der Ansicht. Den inhaltlichen Umfang legt der Fachauftrag fest. Der Quelldatensatz bleibt unverändert. Eine bestätigte Rückgabe erzeugt eine eigene PLAN-Operation.

## Gemeinsame Arbeit mit Astra

> Übernimm die neue Fassadenfläche in eine Vorschau. Lass das Budget stehen.

Astra legt C aus B an, vergleicht die Mengenquellen und ordnet 03.02 über Positionskennung, Gewerk und Einheit zu. Das Rechenwerk führt Dezimalwerte und rundet nach der festgelegten Positionsregel. Bei gleichzeitiger Preisänderung zuerst die Mengenänderung zum alten Preis, dann die Preisänderung mit der neuen Menge darstellen.

### Korrektur im laufenden Auftrag

Ein manuell fixierter Einheitspreis bleibt erhalten. Bei neuem Preisstand erscheint ein Angebot zur Übernahme. Wurde dieselbe Fläche aus PLAN und einem Mengenblatt importiert, muss eine Quelle gewählt werden.

### Arbeitsstände und Entscheidungsrechte

Mengenstand eingelesen → Zuordnung offen oder bestätigt → Prognoseentwurf → geprüft → veröffentlichter Kostenstand. Ein Budgetwechsel erhält einen eigenen Beschluss mit Datum und Rolle.

Auswahl und Vorschau funktionieren auch per Tastatur und ohne Sprachdienst. Astra meldet den Abschluss erst nach Rückgabe des Fachwerkzeugs. Abbruch, Konflikt, Fehler und gesperrte Ausgabe sind getrennte Zustände. Für Rechte, Freigaben, Rücknahme und Modellwechsel gilt der [gemeinsame Vertrag](Anbindung.md).

## Fachobjekte und Schnittstellen

| Objekt | Vorgeschlagene Felder |
|---|---|
| Item | id, tradeId, code, label, unit, sourceRefs |
| Quantity | itemId, sourceRevision, sourceRow, dedupKey, value, deductions |
| Rate | itemId, currency, amount, unit, netOrGross, date, evidenceRef |
| Snapshot | id, kind, baseId, itemValues, roundingRule, actor, state |
| Variance | itemId, before, after, quantityEffect, rateEffect, notes |

compareQuantities(sourceA, sourceB, mapping) → changes, unresolved. previewForecast(baseRev, changes) → totals, priceEffects, quantityEffects. Für PLAN sind Bauteil-ID und Regelversion erforderlich. CORE sieht ohne explizite Freigabe keine Projektkosten.

## Umsetzungsreihenfolge und Abnahme

### COST-01 · Positionsbaum und Import

Datei, Zeile, Währung, Preisstand, Menge und Einheit je Position sichern. Fehlende Beträge von einem ausdrücklichen Nullpreis unterscheiden.

**Abnahmetest**

Ein m²-Ansatz und eine m³-Menge stoppen die Berechnung dieser Position. Derselbe Quellenimport ist wiederholbar ohne Dubletten.

### COST-02 · Budget und Prognosen

Unveränderlichen Budgetstand mit separaten Prognosen speichern. Dezimalrechnung, Positionsrundung und Summierung festlegen.

**Abnahmetest**

Die sieben Budgetzeilen ergeben 840.000 €. Prognose B summiert sich auf 847.000 €. Die neue Vorschau schreibt weder B noch das Budget um.

### COST-03 · Astra und Ursachen

Die geänderte Menge von 03.02 im Mengenblatt markieren und vom Einzelwert zur Gesamtänderung führen.

**Abnahmetest**

400 auf 440 m² bei 180 €/m² ändern 72.000 auf 79.200 €. C summiert sich auf 854.200 €, davon 14.200 € über Budget. Preisanteil der Änderung ist null.

### COST-04 · Ausgabe und Nachvollziehbarkeit

Einzelpositionen, Summen, Nettovermerk und ungelöste Zuordnungen zusammen exportieren.

**Abnahmetest**

Aus einem Export lassen sich dieselben Summen rekonstruieren. Jede offene Position kennzeichnet die Summe als vorläufig.

## Ansichten und Agentenaufträge

Die Bilder sind Zielbilder. Der erste Lieferumfang ist oben abgegrenzt. Auch spätere Funktionen sind hier visualisiert.

### [Kostenprognose](Bilder/KIONOV.cost.webp)

**Holzfassade** · Position 03.02 · netto · Vorschlag

> Übernimm die neue Fassadenfläche in eine Vorschau. Lass das Budget stehen.

Ich habe 40 m² ergänzt und mit dem Preis aus Position 03.02 bewertet. Die Prognose steigt um 7.200 €. Das beschlossene Budget bleibt bei 840.000 €.

Nächste Handlung im Entwurf ist „Mengenbeleg öffnen“.

### [Abweichungen](Bilder/KIONOV.cost-verlauf.webp)

**Änderung 03.02** · Holzfassade · B nach C · Neu

> Erkläre die Budgetabweichung. Was ist erst mit Revision C dazugekommen?

Ich habe den bisherigen Mehrbetrag von 7.000 € getrennt dargestellt. Weitere 7.200 € kommen allein aus der geänderten Fassadenfläche.

Nächste Handlung im Entwurf ist „Belege vergleichen“.

## Pilot und Ausbau

**Im Pilot messen**

Ungeklärte Beträge, doppelt gezählte Mengen und Zeit bis zur belegten Erklärung einer Budgetabweichung.

**Grenzen**

Keine Rechnungsfreigabe, keine Buchhaltung und keine Vermischung von Baukosten mit den Honoraren in CORE.

**Weitere Entwicklung**

Anschließend Vergaben, gebundene Mittel, Nachträge und Ist-Kosten abstimmen. Doppelzählungen zwischen Auftrag und Rechnung durch eine eigene Zuordnung verhindern.
