<!-- =============================================================================
EH3D-CORE-LIBS
Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
GPL-3.0-or-later - see LICENSE
============================================================================= -->

<p align="center">
  <img src="images/EH3D_BANNER.svg" alt="EH3D-CORE-LIBS banner" width="100%">
</p>

# 📖 EH3D-CORE-LIBS

<p align="center"><a href="README.md">🇺🇸 English</a> | <a href="README_spa.md">🇪🇸 Español</a> | <a href="README_fra.md">🇫🇷 Français</a> | 🇮🇹 <b>Italiano</b> | <a href="README_deu.md">🇩🇪 Deutsch</a> | <a href="README_zho.md">🇨🇳 中文</a> | <a href="README_jpn.md">🇯🇵 日本語</a> | <a href="README_por.md">🇵🇹 Português</a></p>

### I lettori della EH3D Fabrication Suite: Gerber RS-274X, file di foratura Excellon e G-code, tolleranti verso i file danneggiati

<p align="center">
  <img src="https://img.shields.io/badge/License-GPL%203.0--or--later-blue.svg" alt="GPL 3.0 or later">
  <img src="https://img.shields.io/badge/Stack-Rust-DEA584.svg" alt="Rust">
  <img src="https://img.shields.io/badge/Languages-8-00E5FF.svg" alt="Languages">
  <img src="https://img.shields.io/badge/Version-0.2.6-0f6cbd.svg" alt="Version">
  <img src="https://img.shields.io/badge/Maturity-functional-4CAF50.svg" alt="Maturity">
</p>

---

**Verifica di onestà - cosa funziona oggi:** tre librerie Rust senza dipendenze che leggono livelli Gerber (RS-274X), file di foratura Excellon e G-code (un interprete modale dei dialetti GRBL, Marlin e PlanetCNC). 785 test girano su un computer, compresi input danneggiati e ostili. Altre due librerie scrivono file Gerber X2 ed Excellon senza date né versioni, così lo stesso contenuto dà sempre gli stessi byte; sono provate scrivendo e rileggendo con i lettori, e nessun visualizzatore né macchina ha ancora aperto i loro file. I lettori non vanno mai in panico e segnalano ciò che non hanno capito come diagnostiche con numero di riga. Non disegnano nulla, non calcolano alcun percorso utensile e non sono stati provati su una raccolta di file di produzione reali; undici programmi della suite li usano (EH3D-AUTOLEVEL, EH3D-CAM-DEBUGGER, EH3D-GERBERVIEWER, EH3D-ISOCAM, EH3D-PHOENIX-CAD, EH3D-PHOENIX-CNC, EH3D-PHOENIX-LASER, EH3D-PHOENIX-PCB, EH3D-ROUTEPRO, EH3D-SERVER, EH3D-STENCILCAM) e nulla qui è stato eseguito su una macchina.

---

> **Stato di sicurezza funzionale e informatica:** queste librerie non sono un sistema di sicurezza funzionale. Leggono file che altre persone possono inviare e sono testate con input danneggiati e ostili, ma un programma letto **non** è un programma verificato: nulla qui decide se un G-code sia sicuro da eseguire su una macchina e nessuna macchina è stata controllata con esse.

## 📋 In breve

| | |
|---|---|
| Versione | `0.2.6` |
| Maturità | Funzionale |
| Test | 785 |
| Stack tecnologico | Rust |
| Su hardware reale | Non applicabile: lettori di file, nulla qui parla con una macchina |

**Vai a:** [Panoramica](#-panoramica) · [Architettura](#-architettura) · [Avvio rapido](#-avvio-rapido) · [Test](#-test) · [Struttura](#-struttura-del-repository) · [Correlati](#-progetti-correlati)

## 🚦 Stato del progetto

Ogni riga è una parte di questo repository e il semaforo dice a che punto è oggi. È scritta in base a ciò che il repository può mostrare (test, compilazioni, esecuzioni), non a ciò che è previsto.

🟢 Fatto e verificato · 🟡 Funziona, con limiti noti · 🟠 Fatto a metà o non ancora verificato · 🔴 Non fatto o non funzionante

| Area | Stato | Cosa significa qui |
|---|---|---|
| Lettore Gerber | 🟡 | RS-274X: unità, formato delle coordinate, aperture, macro, regioni e comandi di disegno vengono letti; finora solo file di prova, non una raccolta di file di produzione reali. |
| Lettore Excellon | 🟡 | Vengono letti utensili, fori, asole e percorsi semplici in metrico o pollici; finora solo file di prova. |
| Lettore G-code | 🟡 | Un interprete modale dei dialetti GRBL, Marlin e PlanetCNC dà millimetri assoluti, archi inclusi; la compensazione del raggio è seguita con una tabella utensili del chiamante (`interpret_compensated`) e segnalata come non supportata senza di essa; i cicli fissi diversi dalla foratura sono segnalati come non supportati. |
| Test | 🟡 | Passano 785 test (`cargo test`): 132 su Gerber, 83 su Excellon, 149 su G-code e 60 sul crate condiviso, 30 sulla geometria raster, 102 sulle forme e la geometria 2D, 115 sul CAM puro, 21 sullo scrittore Gerber e 26 sullo scrittore Excellon, 35 sui lettori dei modelli 3D, 23 sul lettore HP-GL, 9 sui post-processori, con input danneggiati e ostili e un corpus di file sintetici. |
| Sicurezza | 🟡 | Pensati per file inviati da altre persone: nulla va in panico, nessun valore viene indovinato e i problemi tornano come diagnostiche con numero di riga; nessuna revisione indipendente e nulla qui giudica se un G-code sia sicuro da eseguire. |
| Geometria e HP-GL | 🟡 | La geometria 2D (booleane di regioni con fori, offset, linee spesse, semplificazione, recupero di archi) è costruita e testata con forme casuali a seme fisso; il lettore HP-GL e Bungard è costruito e confrontato con il lettore di EH3D-COMMON sugli stessi tracciati. |
| Uso da altri programmi | 🟡 | Undici programmi della suite dipendono dai lettori (EH3D-AUTOLEVEL, EH3D-CAM-DEBUGGER, EH3D-GERBERVIEWER, EH3D-ISOCAM, EH3D-PHOENIX-CAD, EH3D-PHOENIX-CNC, EH3D-PHOENIX-LASER, EH3D-PHOENIX-PCB, EH3D-ROUTEPRO, EH3D-SERVER, EH3D-STENCILCAM). |
| Hardware reale | 🟡 | Non applicabile: lettori di file, nulla qui parla con una macchina. |
| Documentazione | 🟡 | README in otto lingue e `docs/READERS.md`, che dice cosa promette ogni lettore e cosa non fa; `docs/UNIFICATION.md` è il piano per chiudere le due coppie di lettori della suite, non realizzato: entrambe le coppie restano e due test differenziali le tengono d'accordo. |

## 🎯 Panoramica

* Il **lettore Gerber** (`eh3d-parser-gerber`, RS-274X): unità, il formato delle coordinate con la sua soppressione degli zeri, aperture (cerchio, rettangolo, obround, poligono) e macro, regioni, step and repeat e i comandi di disegno. Una coordinata più larga del suo formato viene rifiutata invece di essere indovinata.
* Il **lettore Excellon** (`eh3d-parser-excellon`): utensili con diametro, avanzamento e velocità, fori, asole (`G85`) e percorsi semplici, in metrico o pollici, con soppressione degli zeri iniziali o finali. Un file che non dichiara il formato o gli zeri viene letto con quelli usuali e segnalato con un avviso (`format-assumed`, `zeros-assumed`) che un programma può trasformare in errore.
* Il **lettore e interprete G-code** (`eh3d-parser-gcode`): parole, commenti, numeri di riga e checksum Marlin, e lo stato modale di un controllore (unità, modo di distanza, avanzamento, mandrino, utensile). Ogni movimento esce in millimetri assoluti, archi inclusi, con la lunghezza del taglio, la lunghezza dei rapidi e il riquadro del programma. I cicli di foratura G81, G82 e G83 vengono seguiti come i movimenti che rappresentano solo quando il programma lo chiede (`interpret_with_cycles`). G73, G84, G85, G86 e G89 vengono seguiti solo con `interpret_with_more_cycles`. La compensazione del raggio utensile (G41 a sinistra, G42 a destra) è seguita con `interpret_compensated`: il raggio è quello della parola `D` nella tabella utensili del chiamante, e un programma che non la ha, o che non può essere seguito per intero, non dà alcun percorso.
* La **geometria raster** (`eh3d-raster`): unità di lunghezza (`8mil`, `0.01in`, `0.2mm`), la distanza euclidea esatta di ogni cella di una griglia dalla cella occupata più vicina, e le linee in cui quella distanza ha un valore dato, semplificate e orientate.
* Le **forme di un livello** (`eh3d-geometry`): dischi, rettangoli, oblunghi, piste e regioni in millimetri con y verso l'alto, il riquadro di un insieme di esse e la conversione di livelli Gerber e file di foratura Excellon in forme, con una nota per tutto ciò che non viene disegnato.
* Il **CAM puro** (`eh3d-cam`): il rame disegnato su una griglia, i passaggi di isolamento con i controlli degli spazi che l'utensile non può tagliare, i passaggi forzati e di riempimento, i controlli di tolleranza e delle regole di progetto, l'ordine e l'accorciamento dei percorsi, l'allineamento sui fiduciali, le trasformazioni della scheda, le aperture della maschera di saldatura e il Gerber vecchio stile. Non legge file dal disco e non scrive G-code.
* **Diagnostiche invece di errori fatali:** ogni lettore restituisce righe con una gravità (informazione, avviso, errore) e il numero di riga del file, e continua a leggere.
* La **geometria 2D** (`eh3d-geometry`, senza dipendenze): regioni con fori, area, baricentro e orientamento, unione, intersezione, differenza e or esclusivo, offset con tolleranza, linee spesse, la semplificazione di Douglas e Peucker e il recupero di archi da catene di segmenti brevi.
* I **modelli 3D dei componenti** (`eh3d-model3d`, senza dipendenze): VRML 2.0 (`.wrl`) e STEP, compresi gli assiemi con le loro posizioni e i loro colori, come triangoli colorati in nanometri interi, con limiti di dimensione, profondità e numero di elementi. Provato solo su file scritti per i test e non confrontato con alcun programma CAD.
* Il **lettore di tracciati HP-GL e Bungard** (`eh3d-parser-hpgl`): penne, penna alzata e abbassata, coordinate assolute e relative, archi e cerchi tagliati in corde e la scala delle unità utente, come percorsi in unità del plotter (0,025 mm). Un campo che non è un numero, una coordinata senza la sua coppia, un comando che cambia il taglio e una scala non applicata come scritto vengono segnalati con la loro riga. Confrontato percorso per percorso con il lettore di EH3D-COMMON che ROUTEPRO e BUNGARD-GUI usavano prima; ROUTEPRO, BUNGARD-GUI (tramite ROUTEPRO) e ISOCAM ora leggono i tracciati con questo.
* I **percorsi utensile e i post-processori** (`eh3d-post`): un elenco di operazioni indipendente dalla macchina e regole G-code scritte come righe `chiave = valore`, mai come script. GRBL, LinuxCNC e Marlin sono inclusi; un'operazione senza regola, un valore non finito, un arco che non chiude o una riga troppo lunga per il controllore rifiutano tutto il programma.

## 🧩 Ruolo in EH3D

EH3D-CORE-LIBS trasforma i file in dati per i programmi della suite (CAM di isolamento, foratura, contorno, laser e stencil, e i visualizzatori). Non ha schermo né controllo macchina. È previsto che usi i tipi di EH3D-COMMON; oggi i tre lettori sono autonomi, ed EH3D-DRILLPRO ha ancora il proprio lettore Excellon.

## 🏛️ Architettura

<p align="center">
  <img src="images/architecture.svg" alt="Architettura di EH3D-CORE-LIBS: chi lo usa, che cosa contiene e da che cosa dipende" width="100%">
</p>

Come si incastrano le parti di questo repository: chi lo usa, che cosa contiene e da che cosa dipende. L'immagine è disegnata da `docs/architecture.json` e verificata rispetto al codice.

## 🖼️ Schermate

<p align="center">
  <img src="images/screens/core-libs-01-tests.png" alt="Un'esecuzione completa dei test del workspace, per file di test" width="100%">
</p>

<p align="center"><em>Un'esecuzione completa di `cargo test --workspace`: 744 test dei lettori, degli scrittori, della geometria raster e delle forme e del CAM puro, per file di test; passano tutti.</em></p>

## ✨ Funzionalità

* **Zero dipendenze:** tutti i crate usano solo la libreria standard di Rust.
* **Non va mai in panico:** i test danno a ogni lettore file vuoti, spazzatura binaria, numeri enormi, commenti non chiusi, righe di migliaia di caratteri e ogni prefisso di un file valido.
* **Niente indovinelli:** un valore che non entra nel formato dichiarato viene rifiutato come diagnostica, non arrotondato in qualcosa che sembra giusto.
* **Ogni comando conosce la sua riga:** le operazioni Gerber, i fori Excellon e i blocchi G-code portano la riga del file da cui vengono.
* **Archi fatti bene:** l'interprete G-code gestisce archi con `I`/`J` o con `R`, cerchi completi, centri d'arco assoluti, e segnala un arco che non può esistere disegnandolo dritto.
* **Onesto su ciò che salta:** le funzioni non supportate (cicli fissi, compensazione del raggio senza tabella utensili) sono errori e il blocco non muove nulla; un comando `$` di GRBL che non è una domanda, una parola scritta due volte, `G108`/`G95`, blocchi dopo la fine e tutto ciò che viene escluso da una riga sono errori, e si legge come GRBL (`S1 000` è `S1000`).
* **Piccole cose che servivano a lettori e scrittori:** un foro di un utensile non definito non viene tenuto con diametro 0, `parse_with_units` legge un file di foratura con le unità date dal chiamante, `interpret_with` legge `M3 S0` come laser spento quando richiesto, il modulo `emit` scrive un numero e l'intestazione standard di un file G-code in un solo modo, `resolution_warning` segnala una griglia troppo grossolana per l'utensile e `Scene::is_lossy` dice che qualcosa di un file non è nella scena.

## 🔒 Sicurezza e protezione

I lettori accettano testo da chiunque, quindi il progetto presuppone file trascurati o ostili. Ogni riga ha test.

| Minaccia | Difesa |
|---|---|
| Un file danneggiato, troncato o binario | nessun panico: ogni lettore restituisce un risultato per qualsiasi testo; i test tagliano un file valido in ogni posizione e gli danno spazzatura |
| Un numero troppo largo per il formato dichiarato, o un valore assurdo | rifiutato con una diagnostica `Error`, mai arrotondato né troncato in qualcosa di plausibile |
| Una singola riga di lunghezza enorme | il lettore G-code taglia una riga a 512 caratteri (`MAX_LINE_CHARS`) e lo segnala |
| Una funzione G-code che l'interprete non modella (cicli fissi, compensazione del raggio senza tabella utensili) | una diagnostica `Error`, e il blocco non muove nulla, così un programma non viene mai letto male in silenzio |
| Una riga Marlin corrotta | il checksum viene verificato e uno sbagliato viene segnalato |
| Un arco che non può esistere (il raggio è minore di metà corda) | segnalato e disegnato dritto |
| Uso non sicuro della memoria | i lettori sono Rust sicuro senza dipendenze da verificare |

**Ciò che non è difeso:** un programma letto senza problemi non è un programma verificato. Nulla qui controlla i limiti di una macchina, le lunghezze utensile o le collisioni, e i lettori non hanno avuto una revisione indipendente. Segnala una vulnerabilità in privato (vedi [SECURITY.md](SECURITY.md)).

## 🔌 Interfacce

| Crate | Punti d'ingresso | Risultato |
|---|---|---|
| `eh3d-parser-gerber` | `parse(text)`, `decode_coordinate(text, format)` | `GerberFile`: unità, formato, aperture, macro, attributi, `commands`, `ended`, `diagnostics` |
| `eh3d-parser-excellon` | `parse(text)`, `decode_coordinate(...)` | `ExcellonFile`: unità, soppressione degli zeri, `tools`, `drills`, `slots`, `routes`, `ended`, `diagnostics` |
| `eh3d-parser-gcode` | `parse(text, dialect)`, poi `interpret(&program)` | `Program` (blocchi) e `Trace` (segmenti in millimetri, riquadro, lunghezze di taglio e di rapidi) |
| `eh3d-parser-hpgl` | `parse(text)`, `parse_bytes(bytes)` | `Plot`: `paths` (penna e punti in unità del plotter), `ignored`, `diagnostics` |
| `eh3d-post` | `post(&toolpath, &PostRules::grbl())`, `PostRules::parse(text)` | testo G-code, o un `PostError` con un codice stabile |
| `eh3d-raster` | `parse_length(text, bare_unit)`, `distance_mm(on, w, h, res)`, poi `loops(&grid, level)` | `Unit`, distanze in millimetri per cella e percorsi chiusi (`Loop`) in millimetri |
| `eh3d-geometry` | `from_gerber(&file)`, `from_excellon(&file)`, poi `scene.bounds()` | `Scene` (`Shape` e note) e `Bounds` in millimetri |
| `eh3d-cam` | `from_scene(&scene, margin, res)`, poi `plan(&scene, &plan)` e `close_pieces(...)` | `Bitmap`, `Pass` (percorsi chiusi e aperti in millimetri), `Hole` e i risultati dei controlli |

Tutti e tre condividono `Diagnostic { line, severity, code, message }` con `Severity` `Info`, `Warning` o `Error`, e `is_clean()` per chiedere se è stato trovato un `Error`. Non c'è programma a riga di comando, né accesso alla rete, né accesso ai file: chi chiama passa il testo e riceve i dati. Ogni avviso ha un `code` stabile (elencato in `docs/DIAGNOSTICS.md`) per filtrare per tipo e non per testo. `parse_bytes` legge un file dai suoi byte con un limite di dimensione (256 MiB) e legge come Latin-1, con un avviso, il testo che non è UTF-8. Un file Gerber che non dichiara alcuna unità viene rifiutato con l'errore `units-undeclared`; un file Excellon senza unità viene letto in millimetri, con l'avviso `units-missing`. I tipi condivisi stanno nel crate interno `eh3d-parser-common`, che i lettori riesportano.

## ⚙️ Configurazione

I lettori non hanno un file di configurazione. Ciò che sceglie chi chiama e i limiti fissi sono questi:

| Valore | Intervallo | Dove |
|---|---|---|
| Dialetto G-code | `Grbl`, `Marlin` o `PlanetCnc` | il secondo argomento di `parse` |
| Lunghezza di una riga G-code | fino a 512 caratteri; il resto viene tagliato e segnalato | `MAX_LINE_CHARS` in `crates/eh3d-parser-gcode/src/lib.rs` |
| Unità | prese dal file (`MO` in Gerber, `METRIC` o `INCH` in Excellon, `G20`/`G21` in G-code); l'uscita G-code è sempre in millimetri | i lettori |
| Formato delle coordinate | preso dal file (`FS` in Gerber, `FILE_FORMAT=i:d` o l'intestazione in Excellon); un valore più largo è un errore | i lettori |
| Soppressione degli zeri | iniziale o finale, come dice il file | i lettori |

## 🚀 Avvio rapido

Serve una toolchain Rust stabile (1.88 o successiva).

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

## 🧪 Test

La suite ha 785 test (`cargo test`, eseguiti su Windows e Linux nella CI): 132 su Gerber, 83 su Excellon, 149 su G-code e 60 sul crate che condividono, 30 sulla geometria raster, 102 sulle forme e la geometria 2D, 115 sul CAM puro, 21 sullo scrittore Gerber e 26 sullo scrittore Excellon, 35 sui lettori dei modelli 3D, 23 sul lettore HP-GL, 9 sui post-processori. Un corpus di 21 piccoli file sintetici (`tests/golden/`: Gerber in pollici e millimetri, Excellon con `LZ`/`TZ`, asole e percorsi, G-code per GRBL, Marlin e LinuxCNC, con CRLF, Latin-1 e file danneggiati) viene letto dai lettori e confrontato con un riepilogo conservato accanto a ogni file; `EH3D_REGENERATE=1 cargo test` riscrive i riepiloghi in modo che la modifica si veda nel diff, e gli stessi file vengono danneggiati in migliaia di modi dal test di mutazione. Verificano che un tipico livello di rame e un tipico file metrico siano letti per intero, le coordinate omesse, entrambe le soppressioni degli zeri, asole, percorsi, pollici in millimetri, ogni comando che conosce la sua riga, archi per centro e per raggio, cerchi completi, avanzamento e movimento modali, checksum Marlin, funzioni non supportate segnalate invece che indovinate, e input danneggiati: spazzatura, prefissi tagliati e righe lunghissime non vanno mai in panico. La CI esegue anche `cargo fmt --check`, `cargo clippy` con gli avvisi come errori e `python -I tools/ci_validate.py`. Un secondo corpus di 14 schede (27 file, `tests/corpus/`) è scritto da un test nei dialetti di Altium, Allegro, EAGLE e KiCad e per ogni funzione dello standard, con un manifesto (origine, licenza, SHA-256) e la lettura normalizzata di ogni file come snapshot; è la rete di sicurezza per portare a questi lettori gli altri lettori Gerber della suite. La geometria 2D è verificata con oracoli che non usano il suo codice (l'area di un'unione di rettangoli contata cella per cella, le identità tra le quattro operazioni, la formula del raggio di un arco), e `tests/field_errors.rs` dei tre lettori copre difetti che altri programmi CAM hanno avuto sul campo.

## 🏗️ Compilazione e rilascio

La versione sta in `Cargo.toml` (il workspace), in `eh3d.project.json` e, tramite il workspace, in ciascuno dei crate; ogni versione ha la sua voce in [CHANGELOG.md](CHANGELOG.md). Le versioni vengono pubblicate su GitHub; i crate si usano da questo repository e non sono su crates.io.

## 📂 Struttura del repository

<p align="center">
  <img src="images/repository-structure.svg" alt="Struttura del repository EH3D-CORE-LIBS" width="100%">
</p>

<details>
<summary>Versione testuale dell'albero</summary>

```text
EH3D-CORE-LIBS/
├── crates/
│   ├── eh3d-parser-common/                      ciò che i tre condividono: codici di avviso, unità, numeri e byte
│   ├── eh3d-parser-gerber/                      lettore Gerber RS-274X
│   ├── eh3d-parser-excellon/                    lettore di file di foratura Excellon
│   ├── eh3d-parser-gcode/                       lettore e interprete modale di G-code
│   ├── eh3d-parser-hpgl/                        lettore di tracciati HP-GL e Bungard
│   ├── eh3d-raster/                             geometria raster
│   ├── eh3d-geometry/                           geometria di un livello
│   ├── eh3d-cam/                                CAM puro
│   ├── eh3d-writer-gerber/                      scrittore Gerber X2
│   ├── eh3d-writer-excellon/                    scrittore Excellon
│   ├── eh3d-model3d/                            modelli 3D dei componenti: VRML 2.0 e STEP con assiemi e colori
│   └── eh3d-post/                               percorsi utensile e post-processori G-code dichiarativi
├── docs/                                        READERS.md, cosa promette ogni lettore e cosa non fa, API.md, su cosa può contare un programma, MIGRATION.md, il piano per portare gli altri lettori Gerber a questo, DIAGNOSTICS.md, i codici di avviso, e i dati delle due immagini
├── tests/                                       file di esempio sintetici e i loro riepiloghi attesi
├── tools/                                       controllo della CI e del README e strumenti per le immagini
├── images/                                      banner e le immagini di Architettura e Struttura del repository
├── .github/                                     workflow di CI e di rilascio, modelli di issue e pull request
├── eh3d.project.json                            manifesto: versione, ruolo, maturità e comando di compilazione
├── Cargo.toml Cargo.lock                        il workspace e le sue dipendenze bloccate
├── rust-toolchain.toml                          la toolchain Rust fissata
├── CHANGELOG.md                                 cosa è cambiato in ogni versione
├── AGENTS.md                                    le regole per chi modifica il repository
├── SECURITY.md SUPPORT.md                       come segnalare una vulnerabilità e dove chiedere
└── CONTRIBUTING.md CODE_OF_CONDUCT.md LICENSE   come contribuire, codice di condotta e licenza
```

</details>

## 🗺️ Roadmap e limiti noti

**Limiti noti oggi**

* I lettori sono stati provati solo con file di prova, non con una raccolta di file di produzione reali.
* I cicli fissi (`G81`..`G89`), e `G41`/`G42` senza tabella utensili, sono errori; le correzioni di lunghezza utensile e i cicli di tastatura vengono letti ma il loro effetto sulla posizione non è seguito; `G92`, `G28`/`G30`, `G53` e `G54`..`G59` sono seguiti solo da `interpret_coordinates` (gli altri lettori avvisano con `origin-changed` di `G55`..`G59`, `G92.1` e `G92.2`); archi solo nel piano XY.
* La compensazione dell'utensile (G41, G42) è seguita solo da `interpret_compensated`, nel piano XY, e solo i movimenti vicini sono controllati tra loro; i cicli fissi diversi da G81, G82 e G83 non sono seguiti.
* Undici programmi della suite usano i lettori, e i lettori non hanno avuto una revisione indipendente.

**Prossimi passi**

* Provare i tre lettori su una raccolta di file reali e correggere ciò che mostrano.
* Portare i lettori Gerber di PHOENIX-PCB e EH3D-GERBERVIEWER a questo, con gli snapshot del corpus come rete di sicurezza (`docs/MIGRATION.md`).
* Far usare i lettori a EH3D-DRILLPRO e ai programmi CAM al posto dei propri.

## 🌍 Lingue

Il README e i testi esistono in inglese, spagnolo, francese, italiano, tedesco, cinese, giapponese e portoghese europeo.

## 🔗 Progetti correlati

* [EH3D-COMMON](https://github.com/JuanenRac/EH3D-COMMON): il contenitore di progetto e i tipi di macchina della suite; pubblicato
* [EH3D-DRILLPRO](https://github.com/JuanenRac/EH3D-DRILLPRO): il programma di foratura; oggi ha il proprio lettore Excellon
* [EH3D-ISOCAM](https://github.com/JuanenRac/EH3D-ISOCAM): fresatura di isolamento dal lettore Gerber
* [EH3D-CAM-DEBUGGER](https://github.com/JuanenRac/EH3D-CAM-DEBUGGER): simulazione del G-code che questi lettori interpretano

## 📚 Documentazione

* [Cosa promette ogni lettore](docs/READERS.md): le garanzie, le diagnostiche e ciò che non viene fatto.
* [L'API su cui costruire](docs/API.md): i due passi, il pubblico e le promesse.
* [Portare gli altri lettori Gerber a questo](docs/MIGRATION.md): il piano passo per passo, con i test di snapshot da superare prima.
* [Un lettore per Gerber e uno per Excellon](docs/UNIFICATION.md): il piano per rendere uno solo i lettori di questo repository e quelli di EH3D-COMMON, non realizzato: restano entrambi, verificati da test differenziali.
* [Registro delle modifiche](CHANGELOG.md)
* [Ambito](docs/SCOPE.md): a cosa serve il programma, cosa non farà e cosa non decide mai.
* [Requisiti](docs/REQUIREMENTS.md): il registro delle capacità, lo stato di ciascuna e il test che la mostra.
* [Stato](docs/STATUS.md): cosa esiste, cosa manca e cosa è ancora aperto.
* [Non ancora](docs/NOT_YET.md): buone idee lasciate fuori da questa versione.
* [Regole per modificare il repository](AGENTS.md): le regole per chi modifica il repository.

## 🤝 Contribuire e comunità

* Prima di una pull request esegui `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` e `python -I tools/ci_validate.py`: tutto deve passare. Vedi [CONTRIBUTING.md](CONTRIBUTING.md) e il [codice di condotta](CODE_OF_CONDUCT.md).
* Il README esiste in otto lingue: una modifica al testo si fa in tutti e otto i file, e le due immagini sono disegnate da `docs/architecture.json` e `docs/structure.json` con `tools/make_architecture.py` e `tools/make_structure.py`.
* Un lettore non deve mai andare in panico né indovinare: un nuovo caso richiede un test con input danneggiato, e una funzione non supportata viene segnalata, non saltata in silenzio.
* Segnala una vulnerabilità in privato: [SECURITY.md](SECURITY.md). Domande, idee e segnalazioni: electrohobby3d@gmail.com ([SUPPORT.md](SUPPORT.md)).

## 👤 AUTORE

**JuanenRac (Electro Hobby 3D)** · electrohobby3d@gmail.com

## 📜 LICENZA

Software: GPL-3.0-or-later. Vedi [LICENSE](LICENSE). I progetti hardware della suite usano la CERN OHL-S.
