<!-- =============================================================================
EH3D-CORE-LIBS
Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
GPL-3.0-or-later - see LICENSE
============================================================================= -->

<p align="center">
  <img src="images/EH3D_BANNER.svg" alt="EH3D-CORE-LIBS banner" width="100%">
</p>

# 📖 EH3D-CORE-LIBS

<p align="center"><a href="README.md">🇺🇸 English</a> | <a href="README_spa.md">🇪🇸 Español</a> | 🇫🇷 <b>Français</b> | <a href="README_ita.md">🇮🇹 Italiano</a> | <a href="README_deu.md">🇩🇪 Deutsch</a> | <a href="README_zho.md">🇨🇳 中文</a> | <a href="README_jpn.md">🇯🇵 日本語</a> | <a href="README_por.md">🇵🇹 Português</a></p>

### Les lecteurs de l'EH3D Fabrication Suite : Gerber RS-274X, fichiers de perçage Excellon et G-code, tolérants aux fichiers endommagés

<p align="center">
  <img src="https://img.shields.io/badge/License-GPL%203.0--or--later-blue.svg" alt="GPL 3.0 or later">
  <img src="https://img.shields.io/badge/Stack-Rust-DEA584.svg" alt="Rust">
  <img src="https://img.shields.io/badge/Languages-8-00E5FF.svg" alt="Languages">
  <img src="https://img.shields.io/badge/Version-0.2.6-0f6cbd.svg" alt="Version">
  <img src="https://img.shields.io/badge/Maturity-functional-4CAF50.svg" alt="Maturity">
</p>

---

**Vérification d'honnêteté - ce qui tourne aujourd'hui :** trois bibliothèques Rust sans dépendances qui lisent des couches Gerber (RS-274X), des fichiers de perçage Excellon et du G-code (un interpréteur modal des dialectes GRBL, Marlin et PlanetCNC). 790 tests tournent sur un ordinateur, y compris avec des entrées endommagées et hostiles. Deux autres bibliothèques écrivent des fichiers Gerber X2 et Excellon sans dates ni versions, si bien que le même contenu donne toujours les mêmes octets ; elles sont testées en écrivant puis en relisant avec les lecteurs, et aucun visualiseur ni aucune machine n'a encore ouvert leurs fichiers. Les lecteurs ne paniquent jamais et signalent ce qu'ils n'ont pas pu comprendre sous forme de diagnostics avec numéro de ligne. Ils ne dessinent rien, ne calculent aucun parcours d'outil et n'ont pas été essayés sur une collection de vrais fichiers de production ; onze programmes de la suite les utilisent (EH3D-AUTOLEVEL, EH3D-CAM-DEBUGGER, EH3D-GERBERVIEWER, EH3D-ISOCAM, EH3D-PHOENIX-CAD, EH3D-PHOENIX-CNC, EH3D-PHOENIX-LASER, EH3D-PHOENIX-PCB, EH3D-ROUTEPRO, EH3D-SERVER, EH3D-STENCILCAM) et rien ici n'a tourné sur une machine.

---

> **État de la sûreté et de la sécurité :** ces bibliothèques ne sont pas un système de sûreté. Elles lisent des fichiers que d'autres personnes peuvent envoyer et sont testées avec des entrées endommagées et hostiles, mais un programme qui a été lu n'est **pas** un programme vérifié : rien ici ne décide si un G-code peut être exécuté sans danger sur une machine, et aucune machine n'a été pilotée avec elles.

## 📋 En un coup d'œil

| | |
|---|---|
| Version | `0.2.6` |
| Maturité | Fonctionnel |
| Tests | 790 |
| Pile technique | Rust |
| Sur du matériel réel | Sans objet : des lecteurs de fichiers, rien ici ne parle à une machine |

**Aller à  :** [Présentation](#-présentation) · [Architecture](#-architecture) · [Démarrage rapide](#-démarrage-rapide) · [Tests](#-tests) · [Structure](#-structure-du-dépôt) · [Liés](#-projets-liés)

## 🚦 État du projet

Chaque ligne est une partie de ce dépôt et le feu dit où elle en est aujourd'hui. Elle est écrite d'après ce que le dépôt peut montrer (tests, compilations, exécutions), pas d'après ce qui est prévu.

🟢 Fait et vérifié · 🟡 Fonctionne, avec des limites connues · 🟠 À moitié fait ou pas encore vérifié · 🔴 Pas fait ou ne fonctionne pas

| Domaine | État | Ce que cela veut dire ici |
|---|---|---|
| Lecteur Gerber | 🟡 | RS-274X : unités, format des coordonnées, outils d'ouverture, macros, régions et commandes de dessin sont lus ; seulement des fichiers de test pour l'instant, pas une collection de vrais fichiers de production. |
| Lecteur Excellon | 🟡 | Outils, trous, rainures et parcours simples en métrique ou en pouces sont lus ; seulement des fichiers de test pour l'instant. |
| Lecteur G-code | 🟡 | Un interpréteur modal des dialectes GRBL, Marlin et PlanetCNC donne des millimètres absolus, arcs compris ; la compensation de rayon est suivie avec une table d'outils de l'appelant (`interpret_compensated`) et signalée comme non prise en charge sans elle ; les cycles fixes autres que ceux de perçage sont signalés comme non pris en charge. |
| Tests | 🟡 | 790 tests réussissent (`cargo test`) : 132 pour Gerber, 84 pour Excellon, 149 pour G-code et 60 pour le crate partagé, 30 pour la géométrie raster, 103 pour les formes et la géométrie 2D, 115 pour la FAO pure, 21 pour l'écrivain Gerber et 26 pour l'écrivain Excellon, 35 pour les lecteurs de modèles 3D, 23 pour le lecteur HP-GL, 9 sur les post-processeurs, avec des entrées endommagées et hostiles et un corpus de fichiers synthétiques. |
| Sécurité | 🟡 | Conçus pour des fichiers envoyés par d'autres personnes : rien ne panique, aucune valeur n'est devinée et les problèmes reviennent sous forme de diagnostics avec numéro de ligne ; pas de revue indépendante, et rien ici ne juge si un G-code peut être exécuté sans danger. |
| Géométrie et HP-GL | 🟡 | La géométrie 2D (booléennes de régions à trous, décalages, traits épais, simplification, récupération d'arcs) est construite et testée avec des formes aléatoires à graine fixe ; le lecteur HP-GL et Bungard est construit et comparé au lecteur d'EH3D-COMMON sur les mêmes tracés. |
| Utilisation par d'autres programmes | 🟡 | Onze programmes de la suite dépendent des lecteurs (EH3D-AUTOLEVEL, EH3D-CAM-DEBUGGER, EH3D-GERBERVIEWER, EH3D-ISOCAM, EH3D-PHOENIX-CAD, EH3D-PHOENIX-CNC, EH3D-PHOENIX-LASER, EH3D-PHOENIX-PCB, EH3D-ROUTEPRO, EH3D-SERVER, EH3D-STENCILCAM). |
| Matériel réel | 🟡 | Sans objet : des lecteurs de fichiers, rien ici ne parle à une machine. |
| Documentation | 🟡 | README en huit langues et `docs/READERS.md`, qui dit ce que chaque lecteur promet et ce qu'il ne fait pas ; `docs/UNIFICATION.md` est le plan pour mettre fin aux deux paires de lecteurs de la suite, qui n'a pas été appliqué : les deux paires restent et deux tests différentiels les gardent d'accord. |

## 🎯 Présentation

* Le **lecteur Gerber** (`eh3d-parser-gerber`, RS-274X) : unités, le format des coordonnées avec sa suppression des zéros, ouvertures (cercle, rectangle, oblong, polygone) et macros, régions, répétition (step and repeat) et commandes de dessin. Une coordonnée plus large que son format est refusée au lieu d'être devinée.
* Le **lecteur Excellon** (`eh3d-parser-excellon`) : outils avec diamètre, avance et vitesse, trous, rainures (`G85`) et parcours simples, en métrique ou en pouces, avec suppression des zéros en tête ou en fin. Un fichier qui ne dit pas son format ou ses zéros est lu avec les valeurs habituelles et signalé par un avertissement (`format-assumed`, `zeros-assumed`) qu'un programme peut changer en erreur.
* Le **lecteur et interpréteur G-code** (`eh3d-parser-gcode`) : mots, commentaires, numéros de ligne et sommes de contrôle Marlin, et l'état modal d'un contrôleur (unités, mode de distance, avance, broche, outil). Chaque mouvement sort en millimètres absolus, arcs compris, avec la longueur de coupe, la longueur des rapides et la boîte englobante du programme. Les cycles de perçage G81, G82 et G83 ne sont suivis comme les déplacements qu'ils représentent que si le programme le demande (`interpret_with_cycles`). G73, G84, G85, G86 et G89 ne sont suivis qu'avec `interpret_with_more_cycles`. La compensation de rayon d'outil (G41 à gauche, G42 à droite) est suivie avec `interpret_compensated` : le rayon est celui du mot `D` dans la table d'outils de l'appelant, et un programme qui ne l'a pas, ou qui ne peut pas être suivi en entier, ne donne aucune trajectoire.
* La **géométrie raster** (`eh3d-raster`) : unités de longueur (`8mil`, `0.01in`, `0.2mm`), la distance euclidienne exacte de chaque cellule d'une grille à la cellule occupée la plus proche, et les lignes où cette distance a une valeur donnée, simplifiées et orientées.
* Les **formes d'une couche** (`eh3d-geometry`) : disques, rectangles, oblongs, pistes et régions en millimètres avec y vers le haut, la boîte englobante d'un ensemble d'entre elles, et la conversion des couches Gerber et des fichiers de perçage Excellon en formes, avec une note pour tout ce qui n'est pas dessiné.
* La **FAO pure** (`eh3d-cam`) : le cuivre dessiné sur une grille, les passes d'isolation avec les contrôles des intervalles que l'outil ne peut pas couper, les passes forcées et de remplissage, les contrôles de tolérance et de règles de conception, l'ordre et le raccourcissement des chemins, l'alignement sur des repères, les transformations de carte, les ouvertures de masque de soudure et le Gerber ancien. Elle ne lit aucun fichier du disque et n'écrit pas de G-code.
* **Des diagnostics plutôt que des échecs :** chaque lecteur renvoie des lignes avec une gravité (information, avertissement, erreur) et le numéro de ligne du fichier, et continue la lecture.
* La **géométrie 2D** (`eh3d-geometry`, sans dépendance) : régions à trous, aire, centroïde et orientation, union, intersection, différence et ou exclusif, décalages avec tolérance, traits épais, la simplification de Douglas et Peucker et la récupération d'arcs à partir de chaînes de segments courts.
* Les **modèles 3D de composants** (`eh3d-model3d`, sans dépendance) : VRML 2.0 (`.wrl`) et STEP, assemblages avec leurs positions et couleurs compris, en triangles colorés en nanomètres entiers, avec des limites de taille, de profondeur et de nombre d'éléments. Essayé seulement sur des fichiers écrits pour les tests et comparé à aucun programme de CAO.
* Le **lecteur de tracés HP-GL et Bungard** (`eh3d-parser-hpgl`) : plumes, plume levée et baissée, coordonnées absolues et relatives, arcs et cercles découpés en cordes et mise à l'échelle des unités utilisateur, sous forme de chemins en unités du traceur (0,025 mm). Un champ qui n'est pas un nombre, une coordonnée sans sa paire, une commande qui change la découpe et une mise à l'échelle non appliquée telle qu'écrite sont signalés avec leur ligne. Comparé chemin par chemin au lecteur d'EH3D-COMMON que ROUTEPRO et BUNGARD-GUI utilisaient auparavant ; ROUTEPRO, BUNGARD-GUI (via ROUTEPRO) et ISOCAM lisent désormais les tracés avec lui.
* Les **trajectoires et post-processeurs** (`eh3d-post`) : une liste d'opérations indépendante de la machine et des règles G-code écrites en lignes `clé = valeur`, jamais en scripts. GRBL, LinuxCNC et Marlin sont intégrés ; une opération sans règle, une valeur non finie, un arc qui ne ferme pas ou une ligne trop longue pour le contrôleur refusent tout le programme.

## 🧩 Rôle dans EH3D

EH3D-CORE-LIBS transforme des fichiers en données pour les programmes de la suite (FAO d'isolation, de perçage, de contour, laser et pochoir, et les visionneuses). Il n'a ni écran ni pilotage de machine. Il est prévu qu'il utilise les types d'EH3D-COMMON ; aujourd'hui les trois lecteurs sont autonomes, et EH3D-DRILLPRO a encore son propre lecteur Excellon.

## 🏛️ Architecture

<p align="center">
  <img src="images/architecture.svg" alt="Architecture de EH3D-CORE-LIBS : qui l'utilise, ce qu'il contient et de quoi il dépend" width="100%">
</p>

Comment les parties de ce dépôt s'articulent : qui l'utilise, ce qu'il contient et de quoi il dépend. L'image est dessinée à partir de `docs/architecture.json` et vérifiée par rapport au code.

## 🖼️ Captures d'écran

<p align="center">
  <img src="images/screens/core-libs-01-tests.png" alt="Une exécution complète des tests de l'espace de travail, par fichier de tests" width="100%">
</p>

<p align="center"><em>Une exécution complète de `cargo test --workspace` : 744 tests des lecteurs, des écrivains, de la géométrie raster et des formes et du CAM pur, par fichier de tests ; tous réussissent.</em></p>

## ✨ Fonctionnalités

* **Zéro dépendance :** tous les crates n'utilisent que la bibliothèque standard de Rust.
* **Ne panique jamais :** les tests donnent à chaque lecteur des fichiers vides, du charabia binaire, des nombres énormes, des commentaires non fermés, des lignes de milliers de caractères et chaque préfixe d'un fichier valide.
* **Pas de devinettes :** une valeur qui ne tient pas dans son format déclaré est refusée comme diagnostic, pas arrondie en quelque chose qui a l'air juste.
* **Chaque commande connaît sa ligne :** les opérations Gerber, les trous Excellon et les blocs G-code portent la ligne du fichier d'où ils viennent.
* **Des arcs bien faits :** l'interpréteur G-code gère les arcs avec `I`/`J` ou avec `R`, les cercles complets, les centres d'arc absolus, et signale un arc qui ne peut pas exister en le traçant droit.
* **Honnête sur ce qu'il saute :** les fonctions non prises en charge (cycles fixes, compensation de rayon sans table d'outils) sont des erreurs et le bloc ne déplace rien ; une commande `$` de GRBL qui n'est pas une question, un mot écrit deux fois, `G108`/`G95`, des blocs après la fin et tout ce qui est laissé de côté dans une ligne sont des erreurs, et la lecture suit celle de GRBL (`S1 000` vaut `S1000`).
* **De petites choses dont lecteurs et écrivains avaient besoin :** un trou d'un outil non défini n'est pas gardé avec un diamètre de 0, `parse_with_units` lit un fichier de perçage avec les unités données par l'appelant, `interpret_with` lit `M3 S0` comme un laser éteint quand on le demande, le module `emit` écrit un nombre et l'en-tête standard d'un fichier G-code d'une seule façon, `resolution_warning` signale une grille trop grossière pour l'outil, et `Scene::is_lossy` dit que quelque chose d'un fichier n'est pas dans la scène.

## 🔒 Sécurité et protection

Les lecteurs prennent du texte de n'importe qui ; la conception suppose donc des fichiers négligés ou hostiles. Chaque ligne a ses tests.

| Menace | Défense |
|---|---|
| Un fichier endommagé, tronqué ou binaire | pas de panique : chaque lecteur renvoie un résultat pour n'importe quel texte ; les tests coupent un fichier valide à chaque position et lui donnent du charabia |
| Un nombre trop large pour son format déclaré, ou une valeur absurde | refusé avec un diagnostic `Error`, jamais arrondi ni tronqué en quelque chose de plausible |
| Une seule ligne d'une longueur énorme | le lecteur G-code coupe une ligne à 512 caractères (`MAX_LINE_CHARS`) et le dit |
| Une fonction G-code que l'interpréteur ne modélise pas (cycles fixes, compensation de rayon sans table d'outils) | un diagnostic `Error`, et le bloc ne déplace rien : un programme n'est jamais mal lu en silence |
| Une ligne Marlin corrompue | la somme de contrôle est vérifiée et une mauvaise est signalée |
| Un arc qui ne peut pas exister (le rayon est inférieur à la moitié de la corde) | signalé et tracé droit |
| Usage dangereux de la mémoire | les lecteurs sont du Rust sûr sans dépendance à auditer |

**Ce qui n'est pas défendu :** un programme lu proprement n'est pas un programme vérifié. Rien ici ne contrôle les limites d'une machine, les longueurs d'outil ni les collisions, et les lecteurs n'ont pas eu de revue indépendante. Signale une vulnérabilité en privé (voir [SECURITY.md](SECURITY.md)).

## 🔌 Interfaces

| Crate | Points d'entrée | Résultat |
|---|---|---|
| `eh3d-parser-gerber` | `parse(text)`, `decode_coordinate(text, format)` | `GerberFile` : unités, format, ouvertures, macros, attributs, `commands`, `ended`, `diagnostics` |
| `eh3d-parser-excellon` | `parse(text)`, `decode_coordinate(...)` | `ExcellonFile` : unités, suppression des zéros, `tools`, `drills`, `slots`, `routes`, `ended`, `diagnostics` |
| `eh3d-parser-gcode` | `parse(text, dialect)`, puis `interpret(&program)` | `Program` (blocs) et `Trace` (segments en millimètres, boîte englobante, longueurs de coupe et de rapides) |
| `eh3d-parser-hpgl` | `parse(text)`, `parse_bytes(bytes)` | `Plot` : `paths` (plume et points en unités du traceur), `ignored`, `diagnostics` |
| `eh3d-post` | `post(&toolpath, &PostRules::grbl())`, `PostRules::parse(text)` | texte G-code, ou un `PostError` avec un code stable |
| `eh3d-raster` | `parse_length(text, bare_unit)`, `distance_mm(on, w, h, res)`, puis `loops(&grid, level)` | `Unit`, distances en millimètres par cellule et chemins fermés (`Loop`) en millimètres |
| `eh3d-geometry` | `from_gerber(&file)`, `from_excellon(&file)`, puis `scene.bounds()` | `Scene` (`Shape` et notes) et `Bounds` en millimètres |
| `eh3d-cam` | `from_scene(&scene, margin, res)`, puis `plan(&scene, &plan)` et `close_pieces(...)` | `Bitmap`, `Pass` (chemins fermés et ouverts en millimètres), `Hole` et les constats des contrôles |

Les trois partagent `Diagnostic { line, severity, code, message }` avec `Severity` `Info`, `Warning` ou `Error`, et `is_clean()` pour savoir si un `Error` a été trouvé. Il n'y a ni programme en ligne de commande, ni accès réseau, ni accès aux fichiers : l'appelant passe le texte et reçoit les données. Chaque avis a un `code` stable (listé dans `docs/DIAGNOSTICS.md`) pour filtrer par type et non par texte. `parse_bytes` lit un fichier à partir de ses octets avec une limite de taille (256 MiB) et lit en Latin-1, avec un avertissement, le texte qui n'est pas en UTF-8. Un fichier Gerber qui ne déclare aucune unité est refusé avec l'erreur `units-undeclared` ; un fichier Excellon sans unités est lu en millimètres, avec l'avertissement `units-missing`. Les types partagés vivent dans le crate interne `eh3d-parser-common`, que les lecteurs réexportent.

## ⚙️ Configuration

Les lecteurs n'ont pas de fichier de configuration. Ce que choisit l'appelant et les limites fixes sont les suivants :

| Valeur | Plage | Où |
|---|---|---|
| Dialecte G-code | `Grbl`, `Marlin` ou `PlanetCnc` | le second argument de `parse` |
| Longueur d'une ligne G-code | jusqu'à 512 caractères ; le reste est coupé et signalé | `MAX_LINE_CHARS` dans `crates/eh3d-parser-gcode/src/lib.rs` |
| Unités | prises dans le fichier (`MO` en Gerber, `METRIC` ou `INCH` en Excellon, `G20`/`G21` en G-code) ; la sortie G-code est toujours en millimètres | les lecteurs |
| Format des coordonnées | pris dans le fichier (`FS` en Gerber, `FILE_FORMAT=i:d` ou l'en-tête en Excellon) ; une valeur plus large est une erreur | les lecteurs |
| Suppression des zéros | en tête ou en fin, selon le fichier | les lecteurs |

## 🚀 Démarrage rapide

Il faut une chaîne d'outils Rust stable (1.88 ou plus récente).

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

La suite compte 790 tests (`cargo test`, exécutés sous Windows et Linux dans la CI) : 132 pour Gerber, 84 pour Excellon, 149 pour G-code et 60 pour le crate qu'ils partagent, 30 pour la géométrie raster, 103 pour les formes et la géométrie 2D, 115 pour la FAO pure, 21 pour l'écrivain Gerber et 26 pour l'écrivain Excellon, 35 pour les lecteurs de modèles 3D, 23 pour le lecteur HP-GL, 9 sur les post-processeurs. Un corpus de 21 petits fichiers synthétiques (`tests/golden/` : Gerber en pouces et en millimètres, Excellon avec `LZ`/`TZ`, rainures et parcours, G-code pour GRBL, Marlin et LinuxCNC, avec CRLF, Latin-1 et fichiers endommagés) est lu par les lecteurs et comparé à un résumé conservé à côté de chaque fichier ; `EH3D_REGENERATE=1 cargo test` réécrit les résumés pour que le changement se voie dans le diff, et les mêmes fichiers sont endommagés de milliers de façons par le test de mutation. Ils vérifient qu'une couche de cuivre typique et un fichier métrique typique sont lus en entier, les coordonnées omises, les deux suppressions de zéros, les rainures, les parcours, les pouces en millimètres, chaque commande connaissant sa ligne, les arcs par centre et par rayon, les cercles complets, l'avance et le mouvement modaux, les sommes de contrôle Marlin, les fonctions non prises en charge signalées au lieu d'être devinées, et les entrées endommagées : charabia, préfixes coupés et lignes très longues ne provoquent jamais de panique. La CI exécute aussi `cargo fmt --check`, `cargo clippy` avec les avertissements en erreurs et `python -I tools/ci_validate.py`. Un second corpus de 14 cartes (27 fichiers, `tests/corpus/`) est écrit par un test dans les dialectes d'Altium, Allegro, EAGLE et KiCad et pour chaque fonction de la norme, avec un manifeste (origine, licence, SHA-256) et la lecture normalisée de chaque fichier comme instantané ; c'est le filet de sécurité pour faire passer les autres lecteurs Gerber de la suite à ceux-ci. La géométrie 2D est vérifiée contre des oracles qui n'utilisent pas son code (l'aire d'une union de rectangles comptée cellule par cellule, les identités entre les quatre opérations, la formule du rayon d'un arc), et `tests/field_errors.rs` des trois lecteurs couvre des défauts que d'autres programmes de FAO ont eus sur le terrain.

## 🏗️ Compilation et publication

La version se trouve dans `Cargo.toml` (le workspace), dans `eh3d.project.json` et, via le workspace, dans chacun des crates ; chaque version a son entrée dans [CHANGELOG.md](CHANGELOG.md). Les versions sont publiées sur GitHub ; les crates s'utilisent depuis ce dépôt et ne sont pas sur crates.io.

## 📂 Structure du dépôt

<p align="center">
  <img src="images/repository-structure.svg" alt="Structure du dépôt EH3D-CORE-LIBS" width="100%">
</p>

<details>
<summary>Version texte de l'arborescence</summary>

```text
EH3D-CORE-LIBS/
├── crates/
│   ├── eh3d-parser-common/                      ce que les trois partagent : codes d'avis, unités, nombres et octets
│   ├── eh3d-parser-gerber/                      lecteur Gerber RS-274X
│   ├── eh3d-parser-excellon/                    lecteur de fichiers de perçage Excellon
│   ├── eh3d-parser-gcode/                       lecteur et interpréteur modal de G-code
│   ├── eh3d-parser-hpgl/                        lecteur de tracés HP-GL et Bungard
│   ├── eh3d-raster/                             géométrie raster
│   ├── eh3d-geometry/                           géométrie d'une couche
│   ├── eh3d-cam/                                FAO pure
│   ├── eh3d-writer-gerber/                      écrivain Gerber X2
│   ├── eh3d-writer-excellon/                    écrivain Excellon
│   ├── eh3d-model3d/                            modèles 3D de composants : VRML 2.0 et STEP avec assemblages et couleurs
│   └── eh3d-post/                               trajectoires et post-processeurs G-code déclaratifs
├── docs/                                        READERS.md, ce que promet chaque lecteur et ce qu'il ne fait pas, API.md, ce sur quoi un programme peut compter, MIGRATION.md, le plan pour passer les autres lecteurs Gerber à celui-ci, DIAGNOSTICS.md, les codes d'avis, et les données des deux images
├── tests/                                       fichiers d'exemple synthétiques et leurs résumés attendus
├── tools/                                       contrôle de la CI et du README et outils d'images
├── images/                                      bannière et images d'Architecture et de Structure du dépôt
├── .github/                                     workflows de CI et de publication, modèles d'issues et de pull requests
├── eh3d.project.json                            manifeste : version, rôle, maturité et commande de compilation
├── Cargo.toml Cargo.lock                        le workspace et ses dépendances verrouillées
├── rust-toolchain.toml                          la toolchain Rust épinglée
├── CHANGELOG.md                                 ce qui a changé dans chaque version
├── AGENTS.md                                    les règles pour qui modifie le dépôt
├── SECURITY.md SUPPORT.md                       signaler une vulnérabilité et poser des questions
└── CONTRIBUTING.md CODE_OF_CONDUCT.md LICENSE   contribuer, code de conduite et licence
```

</details>

## 🗺️ Feuille de route et limites connues

**Limites connues aujourd'hui**

* Les lecteurs n'ont été essayés qu'avec des fichiers de test, pas avec une collection de vrais fichiers de production.
* Les cycles fixes (`G81`..`G89`), et `G41`/`G42` sans table d'outils, sont des erreurs ; les corrections de longueur d'outil et les cycles de palpage sont lus mais leur effet sur la position n'est pas suivi ; `G92`, `G28`/`G30`, `G53` et `G54`..`G59` ne sont suivis que par `interpret_coordinates` (les autres lecteurs signalent `G55`..`G59`, `G92.1` et `G92.2` avec `origin-changed`) ; arcs seulement dans le plan XY.
* La compensation d'outil (G41, G42) n'est suivie que par `interpret_compensated`, dans le plan XY, et seuls les mouvements voisins sont vérifiés entre eux ; les cycles fixes autres que G81, G82 et G83 ne sont pas suivis.
* Onze programmes de la suite utilisent les lecteurs, et les lecteurs n'ont pas eu de revue indépendante.

**Ensuite**

* Essayer les trois lecteurs sur une collection de vrais fichiers et corriger ce qu'ils révèlent.
* Faire passer les lecteurs Gerber de PHOENIX-PCB et d'EH3D-GERBERVIEWER à celui-ci, avec les instantanés du corpus comme filet de sécurité (`docs/MIGRATION.md`).
* Faire utiliser les lecteurs par EH3D-DRILLPRO et les programmes de FAO à la place des leurs.

## 🌍 Langues

Le README et les textes existent en anglais, espagnol, français, italien, allemand, chinois, japonais et portugais européen.

## 🔗 Projets liés

* [EH3D-COMMON](https://github.com/JuanenRac/EH3D-COMMON) : le conteneur de projet et les types de machine de la suite ; publié
* [EH3D-DRILLPRO](https://github.com/JuanenRac/EH3D-DRILLPRO) : le programme de perçage ; il a aujourd'hui son propre lecteur Excellon
* [EH3D-ISOCAM](https://github.com/JuanenRac/EH3D-ISOCAM) : fraisage d'isolation à partir du lecteur Gerber
* [EH3D-CAM-DEBUGGER](https://github.com/JuanenRac/EH3D-CAM-DEBUGGER) : simulation du G-code que ces lecteurs interprètent

## 📚 Documentation

* [Ce que promet chaque lecteur](docs/READERS.md) : les garanties, les diagnostics et ce qui n'est pas fait.
* [L'API sur laquelle construire](docs/API.md) : les deux étapes, le public et les promesses.
* [Faire passer les autres lecteurs Gerber à celui-ci](docs/MIGRATION.md) : le plan pas à pas, avec les tests d'instantanés à passer d'abord.
* [Un lecteur pour Gerber et un pour Excellon](docs/UNIFICATION.md) : le plan pour que les lecteurs de ce dépôt et ceux d'EH3D-COMMON n'en fassent plus qu'un, non appliqué : les deux restent, vérifiés par des tests différentiels.
* [Journal des modifications](CHANGELOG.md)
* [Périmètre](docs/SCOPE.md): à quoi sert le programme, ce qu'il ne fera pas et ce qu'il ne décide jamais.
* [Exigences](docs/REQUIREMENTS.md): le registre des capacités, l'état de chacune et le test qui la montre.
* [État](docs/STATUS.md): ce qui existe, ce qui manque et ce qui reste ouvert.
* [Pas encore](docs/NOT_YET.md): de bonnes idées laissées de côté dans cette version.
* [Règles pour modifier le dépôt](AGENTS.md): les règles pour qui modifie le dépôt.

## 🤝 Contribuer et communauté

* Avant une pull request, exécute `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` et `python -I tools/ci_validate.py` : tout doit réussir. Voir [CONTRIBUTING.md](CONTRIBUTING.md) et le [code de conduite](CODE_OF_CONDUCT.md).
* Le README existe en huit langues : une modification du texte se fait dans les huit fichiers, et les deux images sont dessinées à partir de `docs/architecture.json` et `docs/structure.json` par `tools/make_architecture.py` et `tools/make_structure.py`.
* Un lecteur ne doit jamais paniquer ni deviner : un nouveau cas exige un test avec une entrée endommagée, et une fonction non prise en charge est signalée, pas sautée en silence.
* Signalez une vulnérabilité en privé : [SECURITY.md](SECURITY.md). Questions, idées et rapports : electrohobby3d@gmail.com ([SUPPORT.md](SUPPORT.md)).

## 👤 AUTEUR

**JuanenRac (Electro Hobby 3D)** · electrohobby3d@gmail.com

## 📜 LICENCE

Logiciel : GPL-3.0-or-later. Voir [LICENSE](LICENSE). Les conceptions matérielles de la suite utilisent la CERN OHL-S.
