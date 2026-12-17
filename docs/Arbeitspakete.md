# Arbeitspakete für KIONOV.cost

Die folgenden Pakete beschreiben den geplanten Ausbau. Ein Paket bleibt offen, bis sein Abnahmekriterium an der integrierten Anwendung geprüft wurde.

## Zuerst umsetzen

Eine nachvollziehbare Mengenregel für die Fassadenfläche einschließlich Öffnungsabzug einführen. Preisquelle und Gültigkeit an die Position binden. Bei einer neuen Revision nur betroffene Mengen neu bilden.

## COST-01 · Positionsbaum und Import

Datei, Zeile, Währung, Preisstand, Menge und Einheit je Position sichern. Fehlende Beträge von einem ausdrücklichen Nullpreis unterscheiden.

**Abnahme**

Ein m²-Ansatz und eine m³-Menge stoppen die Berechnung dieser Position. Derselbe Quellenimport ist wiederholbar ohne Dubletten.

**Datenbezug**

PLAN · quantities

## COST-02 · Budget und Prognosen

Unveränderlichen Budgetstand mit separaten Prognosen speichern. Dezimalrechnung, Positionsrundung und Summierung festlegen.

**Abnahme**

Die sieben Budgetzeilen ergeben 840.000 €. Prognose B summiert sich auf 847.000 €. Die neue Vorschau schreibt weder B noch das Budget um.

**Datenbezug**

PLAN · quantities

## COST-03 · Astra und Ursachen

Die geänderte Menge von 03.02 im Mengenblatt markieren und vom Einzelwert zur Gesamtänderung führen.

**Abnahme**

400 auf 440 m² bei 180 €/m² ändern 72.000 auf 79.200 €. C summiert sich auf 854.200 €, davon 14.200 € über Budget. Preisanteil der Änderung ist null.

**Datenbezug**

PLAN · quantities

## COST-04 · Ausgabe und Nachvollziehbarkeit

Einzelpositionen, Summen, Nettovermerk und ungelöste Zuordnungen zusammen exportieren.

**Abnahme**

Aus einem Export lassen sich dieselben Summen rekonstruieren. Jede offene Position kennzeichnet die Summe als vorläufig.

**Datenbezug**

PLAN · quantities
