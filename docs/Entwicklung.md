# Entwicklung von KIONOV.cost

Der eigenständige Einstieg liegt im Wurzelverzeichnis. Änderungen am Vorgängerprojekt sind für den Build nicht erforderlich.

## Herkunft

Aus [KIONOV.plan](https://github.com/KION-OV/KIONOV.plan/tree/main/Plan-Rust) (ursprünglicher Stand `bf3fb6e`) wurden die nativen Marken- und Navigationselemente, die Grundlage der SQLite-Leseschicht, eingebettete Schriften und Symbole sowie der optionale Zig-Adapter übernommen und angepasst. Die Arbeitsfläche, die Fachlogik, der Entwurfsspeicher und die anwendungsspezifischen Tests liegen in diesem Repository. Maßgeblich für neue Oberflächen ist [KIONOV Apps 1.1](../KIONOV-Design/Standard.md).

## Code lesen

| Datei | Aufgabe |
|---|---|
| [main.rs](../src/main.rs) | Programmstart, Kommandozeile, lokale Sichtprobe |
| [app.rs](../src/app.rs) | Arbeitsbereich, Suche, KI-Agent, Tastatur, Verlauf und Wechsel des Modells |
| [design.rs](../src/design.rs) und [anzeige.rs](../src/anzeige.rs) | Schriften, Menü, Symbole, Farben, Kennzahlen und Zeichenflächen |
| [profil.rs](../src/profil.rs) | Identität und Einstiegstexte von KIONOV.cost |
| [fach.rs](../src/fach.rs) | Positionsbaum, Mengenregel und Centrechnung |
| [kalkulation.rs](../src/kalkulation.rs) | Preisbelege, Angebotsbezug und Mengenrevisionen |
| [preise.rs](../src/preise.rs) | Preisversionen, Archiv, Fortschreibung und Preisspiegel |
| [austausch.rs](../src/austausch.rs) | Preislisten, Angebotsblätter und lokaler HTML-Bericht |
| [kosten_ui.rs](../src/kosten_ui.rs) | Auswahl, Preisbeleg, Vorschau und Vergleich |
| [transfer.rs](../src/transfer.rs) | Auftrag, Vorgangsprüfung und Export |
| [projekt.rs](../src/projekt.rs) | Budgetbeschlüsse, Prognosestände, Aufträge und Ist-Kosten |
| [lv.rs](../src/lv.rs) | Spaltenzuordnung, Quellenvergleich und LV-Ausgabe |
| [astra.rs](../src/astra.rs) | Lokales KI-Werkzeug und Abbruch |
| [planauftrag.rs](../src/planauftrag.rs) | Gemeinsamer PLAN-Adapter für das persönliche Register |
| [auswertung.rs](../src/auswertung.rs) | Mengengerüst je Geschoss |
| [kplan.rs](../src/kplan.rs) und [plan.rs](../src/plan.rs) | SQLite-Leser, Inhaltsprüfung, Typzuordnung und Ebenen |
| [ansicht.rs](../src/ansicht.rs) | Grundriss, Objektliste, Filter, Zoom und Auswahl |
| [entwurf.rs](../src/entwurf.rs) | Eigenes JSON-Format mit Versions- und Projektbindung |

## Windows

Mit vollständigem Rust- und C-Werkzeugsatz funktionieren die Cargo-Befehle aus der [Startanleitung](../README.md). Alternativ reicht in PowerShell `./Bauen.ps1 test`, anschließend `./Bauen.ps1 start`. Der Schalter `-Offline` setzt einen vorbereiteten Cargo-Cache voraus.

Ein vorhandener Satz Windows-GNU-Werkzeuge kann über `-Werkzeuge` oder die Prozessvariable `KIONOV_RUST_TOOLS` angegeben werden. Dazu gehören die Toolchain `stable-x86_64-pc-windows-gnu`, die Binutils in `ucrt64/bin`, Zig in `zig/ziglang/zig.exe` und die Adapter `kplan-cc.exe` und `kplan-ar.exe` im Werkzeugverzeichnis. Beide Adapter verwenden den Quelltext [zig.rs](../Werkzeuge/zig.rs). Das Skript setzt die benötigten Prozessvariablen für einen Aufruf und stellt sie anschließend zurück. Dieser Weg ist optional.

## Lokale Tests

Die Tests legen eine kleine synthetische SQLite-Datei für den Import an und prüfen auch Fehlerfälle. Dazu kommen die fachliche Rechen- oder Eingabeprobe, die Gruppierung nach Geschoss, der Entwurfswechsel, die Suche sowie die Navigation mit mehreren Fensterbreiten. Ein Entwurf wird nach dem Schreiben neu eingelesen. Eine fremde Revision darf ihn nicht übernehmen.

Zum Prüfen im Fenster das Menü wechseln, eine leere Suche testen, eine Kennung wählen, eine Notiz ändern und einen Projektwechsel abbrechen. Die Änderung muss erhalten bleiben. Entwurf als neue Datei speichern, erneut öffnen und das Originalprojekt auf identischen Inhalt prüfen. Die Statuszeile unterscheidet Beispiel und schreibgeschützte Quelle.

Die Sichtprobe in diesem Repository stammt aus der nativen Windows-Anwendung. Die Layouttests arbeiten zusätzlich mit virtuellen Eingaben. Ein Cross-Check für Linux ersetzt keinen Start auf dem Zielgerät. Eine vollständige Abnahme in Grat, auf Touchgeräten, mit Screenreader und in weiteren Sprachen steht aus.

## Grenzen des aktuellen Stands

Die sieben fiktiven Nettopositionen sind reine Testdaten. Die Positionsrechnung unterstützt maximal 10 Millionen Mengeneinheiten, 100 Millionen EUR je Preis oder Budgetzeile und 10 Milliarden EUR je errechnetem Positionsbetrag. Die persönliche Preisbibliothek speichert versionierte Nettopreise in SQLite. Auftrag, Nachtrag und Rechnung dienen der Prognose und Kostenkontrolle. Zahlungsverkehr und Finanzbuchhaltung bleiben außerhalb von COST.

Das Programm verwendet keine Telemetrie und benötigt für die lokalen Beispiele keinen Netzzugriff. Aus Quellstand und Nutzertexten können vertrauliche Daten in einem selbst gespeicherten Entwurf entstehen. Nur synthetische Testfälle in dieses Repository aufnehmen. Das betrifft auch Bildschirmfotos und Ausgaben der Kommandozeile.

## Landesrichtpreisverzeichnis

[richtpreise.rs](../src/richtpreise.rs) liest die [amtliche CSV](https://assets-eu-01.kc-usercontent.com/e9919b4d-1ae9-0168-4763-5ecd5c8178f0/29bd4ce2-95bf-47cf-a63b-5796c91fd7fc/Richtpreisverzeichnis-Positionen-2026.csv) mit 19 Feldern, UTF-8 und vertikalen Trennstrichen. Der Katalog stammt aus der Ausgabe 2026 gemäß Beschluss 511/2026. Die kurzen Kapitelbezeichnungen orientieren sich an der [zweisprachigen Tabelle](https://assets-eu-01.kc-usercontent.com/e9919b4d-1ae9-0168-4763-5ecd5c8178f0/9fcabc40-aab6-4279-b4f4-546756162637/Prezzario-Voci-Richtpreisverzeichnis-Positionen-2026.xlsx). Die Originaldatei wird nicht im Repository verteilt. Unter Windows liegt sie in `%LOCALAPPDATA%\KIONOV\cost\Richtpreisverzeichnis-Positionen-2026.csv`, unter Linux im entsprechenden XDG-Konfigurationsordner.

Der Leser prüft SHA-256, Codes, Spalten, Kapitel und Anzahl der Preise. Eine geänderte Ausgabe benötigt eine neue Prüfung von Inhalt, Gültigkeit und Prüfsumme. Die Übernahme speichert Code, Zeile, Quelle und Prüfwert im Preisbeleg. Projekte lassen sich auch ohne installierten Katalog weiterverwenden. Der optionale Test `cargo test --locked richtpreise::tests::originaldatei -- --ignored` setzt den Katalog lokal voraus.

## Gemeinsame 3D-Ansicht

Die Kamera, Rasterung und Objektauswahl stammen aus [KIONOV.ansicht3d](https://github.com/KION-OV/ansicht3d). Der [Versionsnachweis](../module/ansicht3d.json) gehört zur mitgelieferten [Bibliothek](../module/ansicht3d/). Damit funktioniert der Build ohne benachbarten Checkout. Änderungen am allgemeinen 3D-Kern bitte zentral einreichen. Eine neue geprüfte Version wird mit der Anleitung im Engine-Repository übernommen.

Die fachliche Quelle für Aufträge und Rückgaben ist [KIONOV.plan](https://github.com/KION-OV/KIONOV.plan/blob/main/Plan-Rust/Test/BAU-01/Fachmodule.md). Teste Änderungen mit synthetischen Modellen und prüfe dabei Revision, Objektbezug und Auswahl.
