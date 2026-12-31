<!-- =============================================================================
EH3D-CORE-LIBS
Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
GPL-3.0-or-later - see LICENSE
============================================================================= -->

<p align="center">
  <img src="images/EH3D_BANNER.svg" alt="EH3D-CORE-LIBS banner" width="100%">
</p>

# 📖 EH3D-CORE-LIBS

<p align="center"><a href="README.md">🇺🇸 English</a> | <a href="README_spa.md">🇪🇸 Español</a> | <a href="README_fra.md">🇫🇷 Français</a> | <a href="README_ita.md">🇮🇹 Italiano</a> | 🇩🇪 <b>Deutsch</b> | <a href="README_zho.md">🇨🇳 中文</a> | <a href="README_jpn.md">🇯🇵 日本語</a> | <a href="README_por.md">🇵🇹 Português</a></p>

### Die Leser der EH3D Fabrication Suite: Gerber RS-274X, Excellon-Bohrdateien und G-Code, tolerant gegenüber beschädigten Dateien

<p align="center">
  <img src="https://img.shields.io/badge/License-GPL%203.0--or--later-blue.svg" alt="GPL 3.0 or later">
  <img src="https://img.shields.io/badge/Stack-Rust-DEA584.svg" alt="Rust">
  <img src="https://img.shields.io/badge/Languages-8-00E5FF.svg" alt="Languages">
  <img src="https://img.shields.io/badge/Version-0.2.6-0f6cbd.svg" alt="Version">
  <img src="https://img.shields.io/badge/Maturity-functional-4CAF50.svg" alt="Maturity">
</p>

---

**Ehrlichkeitscheck - was heute tatsächlich läuft:** drei Rust-Bibliotheken ohne Abhängigkeiten, die Gerber-Ebenen (RS-274X), Excellon-Bohrdateien und G-Code lesen (ein modaler Interpreter für die Dialekte GRBL, Marlin und PlanetCNC). 785 Tests laufen auf einem Computer, einschließlich beschädigter und feindlicher Eingaben. Zwei weitere Bibliotheken schreiben Gerber-X2- und Excellon-Dateien ohne Datum und Version, sodass gleicher Inhalt immer dieselben Bytes ergibt; sie werden durch Schreiben und Zurücklesen mit den Lesern getestet, und noch kein Betrachter und keine Maschine hat ihre Dateien geöffnet. Die Leser stürzen nie ab und melden, was sie nicht verstehen konnten, als Diagnosen mit Zeilennummern. Sie zeichnen nichts, berechnen keinen Werkzeugweg und wurden nicht mit einer Sammlung echter Produktionsdateien erprobt; elf Programme der Suite nutzen sie (EH3D-AUTOLEVEL, EH3D-CAM-DEBUGGER, EH3D-GERBERVIEWER, EH3D-ISOCAM, EH3D-PHOENIX-CAD, EH3D-PHOENIX-CNC, EH3D-PHOENIX-LASER, EH3D-PHOENIX-PCB, EH3D-ROUTEPRO, EH3D-SERVER, EH3D-STENCILCAM), und nichts davon lief auf einer Maschine.

---

> **Stand von Sicherheit und IT-Sicherheit:** diese Bibliotheken sind kein Sicherheitssystem (Safety). Sie lesen Dateien, die andere Personen schicken können, und werden mit beschädigten und feindlichen Eingaben getestet, aber ein gelesenes Programm ist **kein** geprüftes Programm: Nichts hier entscheidet, ob ein G-Code auf einer Maschine sicher ausgeführt werden kann, und mit ihnen wurde keine Maschine gesteuert.

## 📋 Auf einen Blick

| | |
|---|---|
| Version | `0.2.6` |
| Reifegrad | Funktionsfähig |
| Tests | 785 |
| Technologie-Stack | Rust |
| Auf echter Hardware | Nicht zutreffend: Dateileser, nichts hier spricht mit einer Maschine |

**Springe zu:** [Überblick](#-überblick) · [Architektur](#-architektur) · [Schnellstart](#-schnellstart) · [Tests](#-tests) · [Struktur](#-struktur-des-repositorys) · [Verwandte](#-verwandte-projekte)

## 🚦 Projektstatus

Jede Zeile ist ein Teil dieses Repositorys, und die Ampel sagt, wie weit er heute ist. Sie beruht auf dem, was das Repository zeigen kann (Tests, Builds, Läufe), nicht auf dem, was geplant ist.

🟢 Fertig und überprüft · 🟡 Funktioniert, mit bekannten Grenzen · 🟠 Teilweise fertig oder noch nicht überprüft · 🔴 Nicht gemacht oder funktioniert nicht

| Bereich | Stand | Was das hier bedeutet |
|---|---|---|
| Gerber-Leser | 🟡 | RS-274X: Einheiten, Koordinatenformat, Blenden, Makros, Regionen und Zeichenbefehle werden gelesen; bisher nur Testdateien, keine Sammlung echter Produktionsdateien. |
| Excellon-Leser | 🟡 | Werkzeuge, Bohrungen, Langlöcher und einfache Fräswege in metrisch oder Zoll werden gelesen; bisher nur Testdateien. |
| G-Code-Leser | 🟡 | Ein modaler Interpreter für die Dialekte GRBL, Marlin und PlanetCNC liefert absolute Millimeter, Bögen eingeschlossen; Die Fräserradiuskorrektur wird mit einer Werkzeugtabelle des Aufrufers befolgt (`interpret_compensated`) und ohne sie als nicht unterstützt gemeldet; andere Zyklen als Bohrzyklen werden als nicht unterstützt gemeldet. |
| Tests | 🟡 | 785 Tests bestehen (`cargo test`): 132 für Gerber, 83 für Excellon, 149 für G-Code und 60 für das gemeinsame Crate, 30 für die Raster-Geometrie, 102 für die Formen und die 2D-Geometrie, 115 für die reine CAM, 21 für den Gerber-Schreiber und 26 für den Excellon-Schreiber, 35 für die Leser der 3D-Modelle, 23 für den HP-GL-Leser, 9 für die Postprozessoren, mit beschädigten und feindlichen Eingaben und einem Korpus synthetischer Dateien. |
| Sicherheit | 🟡 | Gebaut für Dateien, die andere Personen schicken: nichts stürzt ab, kein Wert wird geraten, und Probleme kommen als Diagnosen mit Zeilennummern zurück; keine unabhängige Prüfung, und nichts hier beurteilt, ob ein G-Code sicher ausführbar ist. |
| Geometrie und HP-GL | 🟡 | Die 2D-Geometrie (Boolesche Operationen auf Regionen mit Löchern, Offsets, dicke Linien, Vereinfachung, Bogenerkennung) ist gebaut und mit Zufallsformen fester Saat getestet; der HP-GL- und Bungard-Leser ist gebaut und mit dem Leser von EH3D-COMMON an denselben Plots verglichen. |
| Nutzung durch andere Programme | 🟡 | Elf Programme der Suite hängen von den Lesern ab (EH3D-AUTOLEVEL, EH3D-CAM-DEBUGGER, EH3D-GERBERVIEWER, EH3D-ISOCAM, EH3D-PHOENIX-CAD, EH3D-PHOENIX-CNC, EH3D-PHOENIX-LASER, EH3D-PHOENIX-PCB, EH3D-ROUTEPRO, EH3D-SERVER, EH3D-STENCILCAM). |
| Echte Hardware | 🟡 | Nicht zutreffend: Dateileser, nichts hier spricht mit einer Maschine. |
| Dokumentation | 🟡 | README in acht Sprachen und `docs/READERS.md`, das sagt, was jeder Leser verspricht und was er nicht tut; `docs/UNIFICATION.md` ist der Plan, die zwei Leserpaare der Suite zu beenden, der nicht umgesetzt wurde: beide Paare bleiben und zwei Differenztests halten sie in Übereinstimmung. |

## 🎯 Überblick

* Der **Gerber-Leser** (`eh3d-parser-gerber`, RS-274X): Einheiten, das Koordinatenformat mit seiner Nullunterdrückung, Blenden (Kreis, Rechteck, Obround, Polygon) und Makros, Regionen, Step-and-Repeat und die Zeichenbefehle. Eine Koordinate, die breiter als ihr Format ist, wird abgewiesen statt geraten.
* Der **Excellon-Leser** (`eh3d-parser-excellon`): Werkzeuge mit Durchmesser, Vorschub und Drehzahl, Bohrungen, Langlöcher (`G85`) und einfache Fräswege, metrisch oder in Zoll, mit führender oder nachgestellter Nullunterdrückung. Eine Datei, die ihr Format oder ihre Nullen nicht angibt, wird mit den üblichen gelesen und mit einer Warnung gemeldet (`format-assumed`, `zeros-assumed`), die ein Programm zum Fehler machen kann.
* Der **G-Code-Leser und -Interpreter** (`eh3d-parser-gcode`): Wörter, Kommentare, Zeilennummern und Marlin-Prüfsummen sowie der modale Zustand einer Steuerung (Einheiten, Maßangabe, Vorschub, Spindel, Werkzeug). Jede Bewegung kommt in absoluten Millimetern heraus, Bögen eingeschlossen, mit Schnittlänge, Eilganglänge und Hüllquader des Programms. Die Bohrzyklen G81, G82 und G83 werden nur dann als die Bewegungen befolgt, für die sie stehen, wenn das Programm es verlangt (`interpret_with_cycles`). G73, G84, G85, G86 und G89 werden nur mit `interpret_with_more_cycles` befolgt. Die Fräserradiuskorrektur (G41 links, G42 rechts) wird mit `interpret_compensated` befolgt: Der Radius ist der des Wortes `D` in der Werkzeugtabelle des Aufrufers, und ein Programm ohne ihn oder eines, das nicht als Ganzes befolgt werden kann, ergibt gar keine Bahn.
* Die **Raster-Geometrie** (`eh3d-raster`): Längeneinheiten (`8mil`, `0.01in`, `0.2mm`), der exakte euklidische Abstand jeder Zelle eines Rasters zur nächsten belegten Zelle und die Linien, auf denen dieser Abstand einen bestimmten Wert hat, vereinfacht und ausgerichtet.
* Die **Formen einer Lage** (`eh3d-geometry`): Kreise, Rechtecke, Langlöcher, Leiterbahnen und Flächen in Millimetern mit y nach oben, der Umgebungsrahmen einer Menge davon und die Umwandlung von Gerber-Lagen und Excellon-Bohrdateien in sie, mit einem Hinweis für alles, was nicht gezeichnet wird.
* Das **reine CAM** (`eh3d-cam`): das Kupfer auf einem Raster, Isolationsbahnen mit den Prüfungen auf Lücken, die das Werkzeug nicht schneiden kann, erzwungene und Füllbahnen, Toleranz- und Entwurfsregelprüfungen, die Reihenfolge und das Kürzen der Pfade, die Ausrichtung an Passmarken, Platinentransformationen, Lötstopp-Öffnungen und alte Gerber-Dateien. Es liest keine Datei von der Platte und schreibt keinen G-Code.
* **Diagnosen statt Fehlschlägen:** Jeder Leser liefert Zeilen mit einer Schwere (Information, Warnung, Fehler) und der Zeilennummer der Datei und liest weiter.
* Die **2D-Geometrie** (`eh3d-geometry`, ohne Abhängigkeiten): Regionen mit Löchern, Fläche, Schwerpunkt und Umlaufsinn, Vereinigung, Schnitt, Differenz und Exklusiv-Oder, Offsets mit Toleranz, dicke Linien, die Vereinfachung nach Douglas und Peucker und die Rückgewinnung von Bögen aus Ketten kurzer Linien.
* Die **3D-Modelle von Bauteilen** (`eh3d-model3d`, ohne Abhängigkeit): VRML 2.0 (`.wrl`) und STEP, auch Baugruppen mit ihren Lagen und Farben, als farbige Dreiecke in ganzen Nanometern, mit Grenzen für Größe, Tiefe und Zahl der Elemente. Nur an Dateien erprobt, die für die Tests geschrieben wurden, und mit keinem CAD-Programm verglichen.
* Der **HP-GL- und Bungard-Plotleser** (`eh3d-parser-hpgl`): Stifte, Stift oben und unten, absolute und relative Koordinaten, in Sehnen zerlegte Bögen und Kreise und die Skalierung von Benutzereinheiten, als Pfade in Plottereinheiten (0,025 mm). Ein Feld, das keine Zahl ist, eine Koordinate ohne Partner, ein Befehl, der den Schnitt ändert, und eine Skalierung, die nicht wie geschrieben angewendet wird, werden mit ihrer Zeile gemeldet. Pfad für Pfad mit dem Leser von EH3D-COMMON verglichen, den ROUTEPRO und BUNGARD-GUI früher benutzten; ROUTEPRO, BUNGARD-GUI (über ROUTEPRO) und ISOCAM lesen Plots jetzt damit.
* **Werkzeugbahnen und Postprozessoren** (`eh3d-post`): eine maschinenunabhängige Liste von Vorgängen und G-Code-Regeln als Zeilen `Schlüssel = Wert`, niemals als Skripte. GRBL, LinuxCNC und Marlin sind eingebaut; ein Vorgang ohne Regel, ein nicht endlicher Wert, ein Bogen, der nicht schließt, oder eine zu lange Zeile für die Steuerung weist das ganze Programm ab.

## 🧩 Rolle in EH3D

EH3D-CORE-LIBS verwandelt Dateien in Daten für die Programme der Suite (CAM für Isolation, Bohren, Kontur, Laser und Schablone sowie die Betrachter). Es hat keinen Bildschirm und keine Maschinensteuerung. Es soll die Typen von EH3D-COMMON nutzen; heute stehen die drei Leser für sich, und EH3D-DRILLPRO hat noch seinen eigenen Excellon-Leser.

## 🏛️ Architektur

<p align="center">
  <img src="images/architecture.svg" alt="Architektur von EH3D-CORE-LIBS: wer es nutzt, was es enthält und wovon es abhängt" width="100%">
</p>

Wie die Teile dieses Repositorys zusammenpassen: wer es nutzt, was es enthält und wovon es abhängt. Das Bild wird aus `docs/architecture.json` gezeichnet und gegen den Code geprüft.

## 🖼️ Screenshots

<p align="center">
  <img src="images/screens/core-libs-01-tests.png" alt="Ein vollständiger Testlauf des Workspace, nach Testdatei aufgelistet" width="100%">
</p>

<p align="center"><em>Ein vollständiger Lauf von `cargo test --workspace`: 744 Tests der Leser, der Schreiber, der Raster- und Formgeometrie und des reinen CAM, nach Testdatei aufgelistet; alle bestehen.</em></p>

## ✨ Funktionen

* **Keine Abhängigkeiten:** Alle Crates nutzen nur die Rust-Standardbibliothek.
* **Stürzt nie ab:** Die Tests füttern jeden Leser mit leeren Dateien, Binärmüll, riesigen Zahlen, nicht geschlossenen Kommentaren, Zeilen mit Tausenden Zeichen und jedem Präfix einer gültigen Datei.
* **Kein Raten:** Ein Wert, der nicht in sein deklariertes Format passt, wird als Diagnose abgewiesen, nicht zu etwas Plausiblem gerundet.
* **Jeder Befehl kennt seine Zeile:** Die Gerber-Operationen, Excellon-Bohrungen und G-Code-Blöcke tragen die Zeile der Datei, aus der sie stammen.
* **Bögen richtig:** Der G-Code-Interpreter behandelt Bögen mit `I`/`J` oder mit `R`, Vollkreise und absolute Bogenmittelpunkte und meldet einen Bogen, der nicht existieren kann, und zeichnet ihn gerade.
* **Ehrlich bei Übersprungenem:** Nicht unterstützte Funktionen (Bearbeitungszyklen, Fräserradiuskorrektur ohne Werkzeugtabelle) sind Fehler, und der Block bewegt nichts; ein GRBL-`$`-Befehl, der keine Abfrage ist, ein doppeltes Wort, `G108`/`G95`, Blöcke nach dem Ende und alles, was in einer Zeile ausgelassen wird, sind Fehler, und es wird wie bei GRBL gelesen (`S1 000` ist `S1000`).
* **Kleinigkeiten, die Leser und Schreiber brauchten:** ein Loch eines undefinierten Werkzeugs wird nicht mit Durchmesser 0 behalten, `parse_with_units` liest eine Bohrdatei mit den vom Aufrufer genannten Einheiten, `interpret_with` liest auf Wunsch `M3 S0` als ausgeschalteten Laser, das Modul `emit` schreibt eine Zahl und den Standardkopf einer G-Code-Datei auf eine einzige Art, `resolution_warning` meldet ein für das Werkzeug zu grobes Raster, und `Scene::is_lossy` sagt, dass etwas aus einer Datei nicht in der Szene ist.

## 🔒 Sicherheit und Schutz

Die Leser nehmen Text von jedem entgegen, daher geht der Entwurf von nachlässigen oder feindlichen Dateien aus. Jede Zeile hat Tests.

| Bedrohung | Abwehr |
|---|---|
| Eine beschädigte, abgeschnittene oder binäre Datei | kein Absturz: Jeder Leser liefert für jeden Text ein Ergebnis; die Tests schneiden eine gültige Datei an jeder Stelle ab und füttern Müll |
| Eine Zahl, die für ihr deklariertes Format zu breit ist, oder ein absurder Wert | wird mit einer `Error`-Diagnose abgewiesen, nie gerundet oder zu etwas Plausiblem gekürzt |
| Eine einzelne extrem lange Zeile | Der G-Code-Leser kürzt eine Zeile bei 512 Zeichen (`MAX_LINE_CHARS`) und sagt es |
| Eine G-Code-Funktion, die der Interpreter nicht abbildet (Bearbeitungszyklen, Fräserradiuskorrektur ohne Werkzeugtabelle) | eine `Error`-Diagnose, und der Block bewegt nichts, sodass ein Programm nie stillschweigend falsch gelesen wird |
| Eine beschädigte Marlin-Zeile | Die Prüfsumme wird geprüft, und eine falsche wird gemeldet |
| Ein Bogen, der nicht existieren kann (Radius kleiner als die halbe Sehne) | wird gemeldet und gerade gezeichnet |
| Unsichere Speichernutzung | Die Leser sind einfaches sicheres Rust ohne Abhängigkeiten, die geprüft werden müssten |

**Was nicht abgewehrt wird:** Ein sauber gelesenes Programm ist kein geprüftes Programm. Nichts hier prüft Maschinengrenzen, Werkzeuglängen oder Kollisionen, und die Leser wurden nicht unabhängig geprüft. Melde eine Schwachstelle privat (siehe [SECURITY.md](SECURITY.md)).

## 🔌 Schnittstellen

| Crate | Einstiegspunkte | Ergebnis |
|---|---|---|
| `eh3d-parser-gerber` | `parse(text)`, `decode_coordinate(text, format)` | `GerberFile`: Einheiten, Format, Blenden, Makros, Attribute, `commands`, `ended`, `diagnostics` |
| `eh3d-parser-excellon` | `parse(text)`, `decode_coordinate(...)` | `ExcellonFile`: Einheiten, Nullunterdrückung, `tools`, `drills`, `slots`, `routes`, `ended`, `diagnostics` |
| `eh3d-parser-gcode` | `parse(text, dialect)`, dann `interpret(&program)` | `Program` (Blöcke) und `Trace` (Segmente in Millimetern, Hüllquader, Schnitt- und Eilganglängen) |
| `eh3d-parser-hpgl` | `parse(text)`, `parse_bytes(bytes)` | `Plot`: `paths` (Stift und Punkte in Plottereinheiten), `ignored`, `diagnostics` |
| `eh3d-post` | `post(&toolpath, &PostRules::grbl())`, `PostRules::parse(text)` | G-Code-Text oder ein `PostError` mit stabilem Code |
| `eh3d-raster` | `parse_length(text, bare_unit)`, `distance_mm(on, w, h, res)`, dann `loops(&grid, level)` | `Unit`, Abstände in Millimetern je Zelle und geschlossene Pfade (`Loop`) in Millimetern |
| `eh3d-geometry` | `from_gerber(&file)`, `from_excellon(&file)`, dann `scene.bounds()` | `Scene` (`Shape` und Hinweise) und `Bounds` in Millimetern |
| `eh3d-cam` | `from_scene(&scene, margin, res)`, dann `plan(&scene, &plan)` und `close_pieces(...)` | `Bitmap`, `Pass` (geschlossene und offene Pfade in Millimetern), `Hole` und die Befunde der Prüfungen |

Alle drei teilen `Diagnostic { line, severity, code, message }` mit `Severity` `Info`, `Warning` oder `Error` und `is_clean()`, um zu fragen, ob ein `Error` gefunden wurde. Es gibt kein Kommandozeilenprogramm, keinen Netzwerkzugriff und keinen Dateizugriff: Aufrufer übergeben Text und bekommen Daten zurück. Jeder Hinweis hat einen stabilen `code` (aufgelistet in `docs/DIAGNOSTICS.md`), um nach Art statt nach Text zu filtern. `parse_bytes` liest eine Datei aus ihren Bytes mit einer Größenbegrenzung (256 MiB) und liest Text, der nicht UTF-8 ist, als Latin-1 mit einer Warnung. Eine Gerber-Datei ohne Einheitenangabe wird mit dem Fehler `units-undeclared` abgelehnt; eine Excellon-Datei ohne Einheiten wird in Millimetern gelesen, mit der Warnung `units-missing`. Die gemeinsamen Typen liegen im internen Crate `eh3d-parser-common`, das die Leser erneut exportieren.

## ⚙️ Konfiguration

Die Leser haben keine Konfigurationsdatei. Was der Aufrufer wählt, und die festen Grenzen sind diese:

| Wert | Bereich | Wo |
|---|---|---|
| G-Code-Dialekt | `Grbl`, `Marlin` oder `PlanetCnc` | das zweite Argument von `parse` |
| Länge einer G-Code-Zeile | bis 512 Zeichen; der Rest wird abgeschnitten und gemeldet | `MAX_LINE_CHARS` in `crates/eh3d-parser-gcode/src/lib.rs` |
| Einheiten | aus der Datei übernommen (`MO` bei Gerber, `METRIC` oder `INCH` bei Excellon, `G20`/`G21` bei G-Code); die G-Code-Ausgabe ist immer in Millimetern | die Leser |
| Koordinatenformat | aus der Datei übernommen (`FS` bei Gerber, `FILE_FORMAT=i:d` oder der Kopf bei Excellon); ein breiterer Wert ist ein Fehler | die Leser |
| Nullunterdrückung | führend oder nachgestellt, wie die Datei es sagt | die Leser |

## 🚀 Schnellstart

Du brauchst eine stabile Rust-Toolchain (1.88 oder neuer).

```rust
use eh3d_parser_gcode::{interpret, parse, Dialect};

fn main() {
    let program = parse("G21\nG90\nG1 X10 Y0 F300\nM2\n", Dialect::Grbl);
    let trace = interpret(&program);
    println!("{} mm of cut, clean: {}", trace.cutting_length_mm, program.is_clean());
}
```

```bash
cargo build --release
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
python -I tools/ci_validate.py
```

## 🧪 Tests

Die Suite hat 785 Tests (`cargo test`, in der CI unter Windows und Linux ausgeführt): 132 für Gerber, 83 für Excellon, 149 für G-Code und 60 für das gemeinsame Crate, 30 für die Raster-Geometrie, 102 für die Formen und die 2D-Geometrie, 115 für die reine CAM, 21 für den Gerber-Schreiber und 26 für den Excellon-Schreiber, 35 für die Leser der 3D-Modelle, 23 für den HP-GL-Leser, 9 für die Postprozessoren. Ein Korpus aus 21 kleinen synthetischen Dateien (`tests/golden/`: Gerber in Zoll und Millimetern, Excellon mit `LZ`/`TZ`, Langlöchern und Fräsbahnen, G-Code für GRBL, Marlin und LinuxCNC, mit CRLF, Latin-1 und beschädigten Dateien) wird von den Lesern gelesen und mit einer neben jeder Datei gespeicherten Zusammenfassung verglichen; `EH3D_REGENERATE=1 cargo test` schreibt die Zusammenfassungen neu, damit die Änderung im Diff sichtbar ist, und dieselben Dateien werden vom Mutationstest auf tausendfache Weise beschädigt. Sie prüfen, dass eine typische Kupferebene und eine typische metrische Datei vollständig gelesen werden, ausgelassene Koordinaten, beide Nullunterdrückungen, Langlöcher, Fräswege, Zoll zu Millimeter, dass jeder Befehl seine Zeile kennt, Bögen nach Mittelpunkt und nach Radius, Vollkreise, modalen Vorschub und modale Bewegung, Marlin-Prüfsummen, nicht unterstützte Funktionen, die gemeldet statt geraten werden, und beschädigte Eingaben: Müll, abgeschnittene Präfixe und sehr lange Zeilen führen nie zum Absturz. Die CI führt außerdem `cargo fmt --check`, `cargo clippy` mit Warnungen als Fehlern und `python -I tools/ci_validate.py` aus. Ein zweiter Korpus aus 14 Platinen (27 Dateien, `tests/corpus/`) wird von einem Test in den Dialekten von Altium, Allegro, EAGLE und KiCad und für jede Funktion des Standards geschrieben, mit einem Manifest (Herkunft, Lizenz, SHA-256) und der normalisierten Lesung jeder Datei als Snapshot; er ist das Sicherheitsnetz für die Umstellung der anderen Gerber-Leser der Suite auf diese Leser. Die 2D-Geometrie wird gegen Orakel geprüft, die ihren Code nicht verwenden (die Fläche einer Vereinigung von Rechtecken, Zelle für Zelle gezählt, die Identitäten zwischen den vier Operationen, die Formel für den Radius eines Bogens), und `tests/field_errors.rs` der drei Leser deckt Fehler ab, die andere CAM-Programme im Einsatz hatten.

## 🏗️ Build und Veröffentlichung

Die Version steht in `Cargo.toml` (dem Workspace), in `eh3d.project.json` und über den Workspace in jedem der Crates; jede Version hat ihren Eintrag in [CHANGELOG.md](CHANGELOG.md). Releases werden auf GitHub veröffentlicht; die Crates werden aus diesem Repository genutzt und liegen nicht auf crates.io.

## 📂 Struktur des Repositorys

<p align="center">
  <img src="images/repository-structure.svg" alt="Struktur des Repositorys EH3D-CORE-LIBS" width="100%">
</p>

<details>
<summary>Textversion des Baums</summary>

```text
EH3D-CORE-LIBS/
├── crates/
│   ├── eh3d-parser-common/                      was die drei teilen: Hinweiscodes, Einheiten, Zahlen und Bytes
│   ├── eh3d-parser-gerber/                      Gerber-RS-274X-Leser
│   ├── eh3d-parser-excellon/                    Leser für Excellon-Bohrdateien
│   ├── eh3d-parser-gcode/                       G-Code-Leser und modaler Interpreter
│   ├── eh3d-parser-hpgl/                        HP-GL- und Bungard-Plotleser
│   ├── eh3d-raster/                             Raster-Geometrie
│   ├── eh3d-geometry/                           Geometrie einer Lage
│   ├── eh3d-cam/                                reine CAM
│   ├── eh3d-writer-gerber/                      Gerber-X2-Schreiber
│   ├── eh3d-writer-excellon/                    Excellon-Schreiber
│   ├── eh3d-model3d/                            3D-Modelle von Bauteilen: VRML 2.0 und STEP mit Baugruppen und Farben
│   └── eh3d-post/                               Werkzeugbahnen und deklarative G-Code-Postprozessoren
├── docs/                                        READERS.md, was jeder Leser verspricht und was nicht, API.md, worauf sich ein Programm verlassen kann, MIGRATION.md, der Plan, die anderen Gerber-Leser umzustellen, DIAGNOSTICS.md, die Hinweiscodes, und die Daten der beiden Bilder
├── tests/                                       synthetische Beispieldateien und ihre erwarteten Zusammenfassungen
├── tools/                                       CI-Prüfung, README-Prüfung und die Bildwerkzeuge
├── images/                                      Banner und die Bilder von Architektur und Repository-Struktur
├── .github/                                     CI- und Release-Workflows, Vorlagen für Issues und Pull Requests
├── eh3d.project.json                            Manifest: Version, Rolle, Reifegrad und Build-Befehl
├── Cargo.toml Cargo.lock                        der Workspace und seine festgelegten Abhängigkeiten
├── rust-toolchain.toml                          die festgelegte Rust-Toolchain
├── CHANGELOG.md                                 was sich in jeder Version geändert hat
├── AGENTS.md                                    die Regeln für alle, die das Repository ändern
├── SECURITY.md SUPPORT.md                       Schwachstellen melden und Fragen stellen
└── CONTRIBUTING.md CODE_OF_CONDUCT.md LICENSE   Mitwirken, Verhaltenskodex und Lizenz
```

</details>

## 🗺️ Roadmap und bekannte Grenzen

**Bekannte Grenzen heute**

* Die Leser wurden nur mit Testdateien erprobt, nicht mit einer Sammlung echter Produktionsdateien.
* Bearbeitungszyklen (`G81`..`G89`) und `G41`/`G42` ohne Werkzeugtabelle sind Fehler; Werkzeuglängenkorrekturen und Tastzyklen werden gelesen, ihre Wirkung auf die Position wird aber nicht verfolgt; `G92`, `G28`/`G30`, `G53` und `G54`..`G59` verfolgt nur `interpret_coordinates` (die anderen Leser warnen bei `G55`..`G59`, `G92.1` und `G92.2` mit `origin-changed`); Bögen nur in der XY-Ebene.
* Der Fräserkorrektur (G41, G42) folgt nur `interpret_compensated`, in der XY-Ebene, und nur benachbarte Bewegungen werden gegeneinander geprüft; andere Zyklen als G81, G82 und G83 werden nicht befolgt.
* Elf Programme der Suite nutzen die Leser, und die Leser wurden nicht unabhängig geprüft.

**Als Nächstes**

* Die drei Leser an einer Sammlung echter Dateien erproben und beheben, was sich zeigt.
* Die Gerber-Leser von PHOENIX-PCB und EH3D-GERBERVIEWER auf diesen umstellen, mit den Snapshots des Korpus als Sicherheitsnetz (`docs/MIGRATION.md`).
* EH3D-DRILLPRO und die CAM-Programme die Leser statt ihrer eigenen nutzen lassen.

## 🌍 Sprachen

README und Texte gibt es auf Englisch, Spanisch, Französisch, Italienisch, Deutsch, Chinesisch, Japanisch und europäischem Portugiesisch.

## 🔗 Verwandte Projekte

* [EH3D-COMMON](https://github.com/JuanenRac/EH3D-COMMON): der Projektcontainer und die Maschinentypen der Suite; veröffentlicht
* [EH3D-DRILLPRO](https://github.com/JuanenRac/EH3D-DRILLPRO): das Bohrprogramm; es hat heute seinen eigenen Excellon-Leser
* [EH3D-ISOCAM](https://github.com/JuanenRac/EH3D-ISOCAM): Isolationsfräsen aus dem Gerber-Leser
* [EH3D-CAM-DEBUGGER](https://github.com/JuanenRac/EH3D-CAM-DEBUGGER): Simulation des G-Codes, den diese Leser interpretieren

## 📚 Dokumentation

* [Was jeder Leser verspricht](docs/READERS.md): die Zusagen, die Diagnosen und was nicht getan wird.
* [Die API, auf der andere Programme aufbauen](docs/API.md): die zwei Schritte, das Öffentliche und die Zusagen.
* [Die anderen Gerber-Leser auf diesen umstellen](docs/MIGRATION.md): der Plan Schritt für Schritt, mit den Snapshot-Tests, die vorher bestehen müssen.
* [Ein Leser für Gerber und einer für Excellon](docs/UNIFICATION.md): der Plan, die Leser dieses Repositorys und die von EH3D-COMMON zu einem zu machen, nicht umgesetzt: beide bleiben, durch Differenztests geprüft.
* [Änderungsprotokoll](CHANGELOG.md)
* [Umfang](docs/SCOPE.md): wofür das Programm da ist, was es nicht tut und was es nie entscheidet.
* [Anforderungen](docs/REQUIREMENTS.md): das Register der Fähigkeiten, der Stand jeder einzelnen und der Test, der sie zeigt.
* [Stand](docs/STATUS.md): was es gibt, was fehlt und was noch offen ist.
* [Noch nicht](docs/NOT_YET.md): gute Ideen, die in dieser Version fehlen.
* [Regeln für Änderungen am Repository](AGENTS.md): die Regeln für alle, die das Repository ändern.

## 🤝 Mitwirken und Community

* Führe vor einem Pull Request `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` und `python -I tools/ci_validate.py` aus: alles muss bestehen. Siehe [CONTRIBUTING.md](CONTRIBUTING.md) und den [Verhaltenskodex](CODE_OF_CONDUCT.md).
* Das README gibt es in acht Sprachen: Eine Textänderung wird in allen acht Dateien gemacht, und die beiden Bilder werden aus `docs/architecture.json` und `docs/structure.json` mit `tools/make_architecture.py` und `tools/make_structure.py` gezeichnet.
* Ein Leser darf nie abstürzen und nie raten: Ein neuer Fall braucht einen Test mit beschädigter Eingabe, und eine nicht unterstützte Funktion wird gemeldet, nicht stillschweigend übersprungen.
* Melde eine Schwachstelle privat: [SECURITY.md](SECURITY.md). Fragen, Ideen und Meldungen: electrohobby3d@gmail.com ([SUPPORT.md](SUPPORT.md)).

## 👤 AUTOR

**JuanenRac (Electro Hobby 3D)** · electrohobby3d@gmail.com

## 📜 LIZENZ

Software: GPL-3.0-or-later. Siehe [LICENSE](LICENSE). Die Hardware-Entwürfe der Suite verwenden die CERN OHL-S.
