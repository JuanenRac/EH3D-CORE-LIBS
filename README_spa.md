<!-- =============================================================================
EH3D-CORE-LIBS
Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
GPL-3.0-or-later - see LICENSE
============================================================================= -->

<p align="center">
  <img src="images/EH3D_BANNER.svg" alt="EH3D-CORE-LIBS banner" width="100%">
</p>

# 📖 EH3D-CORE-LIBS

<p align="center"><a href="README.md">🇺🇸 English</a> | 🇪🇸 <b>Español</b> | <a href="README_fra.md">🇫🇷 Français</a> | <a href="README_ita.md">🇮🇹 Italiano</a> | <a href="README_deu.md">🇩🇪 Deutsch</a> | <a href="README_zho.md">🇨🇳 中文</a> | <a href="README_jpn.md">🇯🇵 日本語</a> | <a href="README_por.md">🇵🇹 Português</a></p>

### Los lectores de la EH3D Fabrication Suite: Gerber RS-274X, archivos de taladrado Excellon y G-code, tolerantes con los archivos dañados

<p align="center">
  <img src="https://img.shields.io/badge/License-GPL%203.0--or--later-blue.svg" alt="GPL 3.0 or later">
  <img src="https://img.shields.io/badge/Stack-Rust-DEA584.svg" alt="Rust">
  <img src="https://img.shields.io/badge/Languages-8-00E5FF.svg" alt="Languages">
  <img src="https://img.shields.io/badge/Version-0.2.6-0f6cbd.svg" alt="Version">
  <img src="https://img.shields.io/badge/Maturity-functional-4CAF50.svg" alt="Maturity">
</p>

---

**Comprobación de honestidad - lo que se ejecuta hoy:** tres bibliotecas de Rust sin dependencias que leen capas Gerber (RS-274X), archivos de taladrado Excellon y G-code (un intérprete modal de los dialectos GRBL, Marlin y PlanetCNC). 790 pruebas se ejecutan en un ordenador, con entradas dañadas y hostiles incluidas. Otras dos bibliotecas escriben archivos Gerber X2 y Excellon sin fechas ni versiones, de modo que el mismo contenido da siempre los mismos bytes; se prueban escribiendo y leyendo de vuelta con los lectores, y ningún visor ni máquina ha abierto todavía sus archivos. Los lectores nunca entran en pánico e informan de lo que no pudieron entender como diagnósticos con número de línea. No dibujan nada, no calculan ninguna trayectoria y no se han probado con una colección de archivos de producción reales; once programas de la suite los usan (EH3D-AUTOLEVEL, EH3D-CAM-DEBUGGER, EH3D-GERBERVIEWER, EH3D-ISOCAM, EH3D-PHOENIX-CAD, EH3D-PHOENIX-CNC, EH3D-PHOENIX-LASER, EH3D-PHOENIX-PCB, EH3D-ROUTEPRO, EH3D-SERVER, EH3D-STENCILCAM) y nada de aquí se ha ejecutado en una máquina.

---

> **Estado de seguridad (safety) y de seguridad informática:** estas bibliotecas no son un sistema de seguridad (safety). Leen archivos que pueden enviar otras personas y se prueban con entradas dañadas y hostiles, pero un programa que se ha leído **no** es un programa verificado: nada de aquí decide si un G-code es seguro para ejecutarlo en una máquina, y con ellas no se ha controlado ninguna máquina.

## 📋 De un vistazo

| | |
|---|---|
| Versión | `0.2.6` |
| Madurez | Funcional |
| Pruebas | 790 |
| Pila tecnológica | Rust |
| En hardware real | No aplica: lectores de archivos, nada aquí habla con una máquina |

**Ir a:** [Resumen](#-resumen) · [Arquitectura](#-arquitectura) · [Inicio rápido](#-inicio-rápido) · [Pruebas](#-pruebas) · [Estructura](#-estructura-del-repositorio) · [Relacionados](#-proyectos-relacionados)

## 🚦 Estado del proyecto

Cada línea es una parte de este repositorio y la luz dice hasta dónde llega hoy. Se escribe con lo que el repositorio puede demostrar (pruebas, compilaciones, ejecuciones), no con lo previsto.

🟢 Hecho y verificado · 🟡 Funciona, con límites conocidos · 🟠 Hecho a medias o sin verificar · 🔴 Sin hacer o sin funcionar

| Área | Estado | Qué significa aquí |
|---|---|---|
| Lector Gerber | 🟡 | RS-274X: se leen unidades, formato de coordenadas, aperturas, macros, regiones y comandos de dibujo; solo con archivos de prueba hasta ahora, no con una colección de archivos de producción reales. |
| Lector Excellon | 🟡 | Se leen herramientas, taladros, ranuras y rutas simples en métrico o pulgadas; solo con archivos de prueba hasta ahora. |
| Lector de G-code | 🟡 | Un intérprete modal de los dialectos GRBL, Marlin y PlanetCNC da milímetros absolutos, arcos incluidos; la compensación de radio se sigue con una tabla de herramientas de quien llama (`interpret_compensated`) y sin ella se avisa como no soportada; los ciclos fijos que no son de taladrado se avisan como no soportados. |
| Pruebas | 🟡 | Pasan 790 pruebas (`cargo test`): 132 de Gerber, 84 de Excellon, 149 de G-code y 60 del crate compartido, 30 de la geometría de trama, 103 de las formas y la geometría 2D, 115 del CAM puro, 21 del escritor de Gerber y 26 del escritor de Excellon, 35 de los lectores de modelos 3D, 23 del lector de HP-GL, 9 en los postprocesadores, con entradas dañadas y hostiles y un corpus de archivos sintéticos. |
| Seguridad | 🟡 | Hecho para archivos que envían otras personas: nada entra en pánico, ningún valor se adivina y los problemas vuelven como diagnósticos con número de línea; sin revisión independiente, y nada aquí juzga si un G-code es seguro de ejecutar. |
| Geometría y HP-GL | 🟡 | La geometría 2D (booleanas de regiones con huecos, offsets, líneas gruesas, simplificación, recuperación de arcos) está construida y probada con formas aleatorias de semilla fija; el lector de HP-GL y de Bungard está construido y comparado con el lector de EH3D-COMMON sobre los mismos planos. |
| Uso por otros programas | 🟡 | Once programas de la suite dependen de los lectores (EH3D-AUTOLEVEL, EH3D-CAM-DEBUGGER, EH3D-GERBERVIEWER, EH3D-ISOCAM, EH3D-PHOENIX-CAD, EH3D-PHOENIX-CNC, EH3D-PHOENIX-LASER, EH3D-PHOENIX-PCB, EH3D-ROUTEPRO, EH3D-SERVER, EH3D-STENCILCAM). |
| Hardware real | 🟡 | No aplica: lectores de archivos, nada aquí habla con una máquina. |
| Documentación | 🟡 | README en ocho idiomas y `docs/READERS.md`, que dice qué promete cada lector y qué no hace; `docs/UNIFICATION.md` es el plan para acabar con los dos pares de lectores de la suite, que no se llevó a cabo: los dos pares se quedan y dos pruebas diferenciales los mantienen de acuerdo. |

## 🎯 Resumen

* El **lector Gerber** (`eh3d-parser-gerber`, RS-274X): unidades, el formato de coordenadas con su supresión de ceros, aperturas (círculo, rectángulo, obround, polígono) y macros, regiones, paso y repetición y los comandos de dibujo. Una coordenada más ancha que su formato se rechaza en lugar de adivinarse.
* El **lector Excellon** (`eh3d-parser-excellon`): herramientas con diámetro, avance y velocidad, taladros, ranuras (`G85`) y rutas simples, en métrico o pulgadas, con supresión de ceros al principio o al final. Un archivo que no declara su formato o sus ceros se lee con los habituales y se avisa (`format-assumed`, `zeros-assumed`); un programa puede convertir el aviso en error.
* El **lector e intérprete de G-code** (`eh3d-parser-gcode`): palabras, comentarios, números de línea y sumas de comprobación de Marlin, y el estado modal de un controlador (unidades, modo de distancia, avance, husillo, herramienta). Cada movimiento sale en milímetros absolutos, arcos incluidos, con la longitud del corte, la longitud de los rápidos y la caja envolvente del programa. Los ciclos fijos de taladrado G81, G82 y G83 se siguen como los movimientos que representan solo cuando el programa lo pide (`interpret_with_cycles`). G73, G84, G85, G86 y G89 se siguen solo con `interpret_with_more_cycles`. La compensación de radio de herramienta (G41 a la izquierda, G42 a la derecha) se sigue con `interpret_compensated`: el radio es el de la palabra `D` en la tabla de herramientas de quien llama, y un programa sin él, o que no se pueda seguir entero, no da ninguna trayectoria.
* La **geometría de trama** (`eh3d-raster`): unidades de longitud (`8mil`, `0.01in`, `0.2mm`), la distancia euclídea exacta de cada celda de una rejilla a la celda ocupada más cercana, y las líneas donde esa distancia tiene un valor dado, simplificadas y orientadas.
* Las **formas de una capa** (`eh3d-geometry`): discos, rectángulos, óvalos, pistas y regiones en milímetros con y hacia arriba, la caja que contiene un conjunto de ellas, y la conversión de capas Gerber y archivos de taladro Excellon en ellas, con una nota por todo lo que no se dibuja.
* El **CAM puro** (`eh3d-cam`): el cobre dibujado en una rejilla, pasadas de aislamiento con las comprobaciones de huecos que la herramienta no puede cortar, pasadas forzadas y de relleno, comprobaciones de tolerancia y de reglas de diseño, el orden y el acortamiento de caminos, la alineación sobre fiduciales, transformaciones de placa, aberturas de máscara de soldadura y Gerber antiguo. No lee archivos del disco ni escribe G-code.
* **Diagnósticos en lugar de fallos:** cada lector devuelve líneas con una gravedad (información, aviso, error) y el número de línea del archivo, y sigue leyendo.
* La **geometría 2D** (`eh3d-geometry`, sin dependencias): regiones con huecos, área, centroide y orientación, unión, intersección, diferencia y o exclusivo, offsets con tolerancia, líneas gruesas, la simplificación de Douglas y Peucker y la recuperación de arcos a partir de cadenas de líneas cortas.
* Los **modelos 3D de componentes** (`eh3d-model3d`, sin dependencias): VRML 2.0 (`.wrl`) y STEP, incluidos los ensamblajes con sus posiciones y colores, como triángulos de color en nanómetros enteros, con límites de tamaño, profundidad y número de elementos. Probado solo con archivos escritos para las pruebas y no comparado con ningún programa de CAD.
* El **lector de planos HP-GL y Bungard** (`eh3d-parser-hpgl`): plumas, pluma arriba y abajo, coordenadas absolutas y relativas, arcos y círculos cortados en cuerdas y el escalado de unidades de usuario, como trazados en unidades del plotter (0,025 mm). Un campo que no es un número, una coordenada sin su pareja, una orden que cambia lo que se corta y un escalado que no se aplica como está escrito se avisan con su línea. Comparado trazado a trazado con el lector de EH3D-COMMON que usaban antes ROUTEPRO y BUNGARD-GUI; ROUTEPRO, BUNGARD-GUI (a través de ROUTEPRO) e ISOCAM leen ahora los planos con este.
* Las **trayectorias y los postprocesadores** (`eh3d-post`): una lista de operaciones independiente de la máquina y reglas de G-code escritas como líneas `clave = valor`, nunca como scripts. GRBL, LinuxCNC y Marlin vienen incluidos; una operación sin regla, un valor no finito, un arco que no cierra o una línea demasiado larga para el controlador rechazan el programa entero.

## 🧩 Papel en EH3D

EH3D-CORE-LIBS convierte archivos en datos para los programas de la suite (CAM de aislamiento, taladrado, contorno, láser y stencil, y los visores). No tiene pantalla ni control de máquina. Está previsto que use los tipos de EH3D-COMMON; hoy los tres lectores van por su cuenta, y EH3D-DRILLPRO todavía tiene su propio lector Excellon.

## 🏛️ Arquitectura

<p align="center">
  <img src="images/architecture.svg" alt="Arquitectura de EH3D-CORE-LIBS: quién lo usa, qué contiene y de qué depende" width="100%">
</p>

Cómo encajan las partes de este repositorio: quién lo usa, qué contiene y de qué depende. La imagen se dibuja desde `docs/architecture.json` y se comprueba contra el código.

## 🖼️ Capturas de pantalla

<p align="center">
  <img src="images/screens/core-libs-01-tests.png" alt="Una ejecución completa de las pruebas del espacio de trabajo, por archivo de pruebas" width="100%">
</p>

<p align="center"><em>Una ejecución completa de `cargo test --workspace`: 744 pruebas de los lectores, los escritores, la geometría de trama y de formas y el CAM puro, por archivo de pruebas; todas pasan.</em></p>

## ✨ Funciones

* **Cero dependencias:** todos los crates usan solo la biblioteca estándar de Rust.
* **Nunca entra en pánico:** las pruebas dan a cada lector archivos vacíos, basura binaria, números enormes, comentarios sin cerrar, líneas de miles de caracteres y todos los prefijos de un archivo válido.
* **Sin adivinar:** un valor que no cabe en su formato declarado se rechaza como diagnóstico, no se redondea hasta algo que parece correcto.
* **Cada comando conoce su línea:** las operaciones de Gerber, los taladros de Excellon y los bloques de G-code llevan la línea del archivo de la que vienen.
* **Arcos bien hechos:** el intérprete de G-code maneja arcos con `I`/`J` o con `R`, círculos completos, centros de arco absolutos, y avisa de un arco que no puede existir y lo dibuja recto.
* **Honesto con lo que omite:** las funciones no soportadas (ciclos fijos, compensación de radio sin tabla de herramientas) son errores y el bloque no mueve nada; un comando `$` de GRBL que no sea una consulta, una palabra escrita dos veces, `G108`/`G95`, bloques después del final y todo lo que quede sin leer de una línea son errores, y se lee como GRBL (`S1 000` es `S1000`).
* **Pequeñas cosas que necesitaban lectores y escritores:** un agujero de una herramienta sin definir no se guarda con diámetro 0, `parse_with_units` lee un archivo de taladros con las unidades que da quien llama, `interpret_with` lee `M3 S0` como láser apagado cuando se pide, el módulo `emit` escribe un número y la cabecera estándar de un archivo G-code de una sola manera, `resolution_warning` avisa de una rejilla demasiado gruesa para la herramienta y `Scene::is_lossy` dice que algo de un archivo no está en la escena.

## 🔒 Seguridad y protección

Los lectores aceptan texto de cualquiera, así que el diseño asume archivos descuidados u hostiles. Cada fila tiene pruebas.

| Amenaza | Defensa |
|---|---|
| Un archivo dañado, truncado o binario | sin pánico: cada lector devuelve un resultado para cualquier texto; las pruebas cortan un archivo válido en cada posición y le dan basura |
| Un número demasiado ancho para su formato declarado, o un valor absurdo | se rechaza con un diagnóstico `Error`, nunca se redondea ni se trunca hasta algo verosímil |
| Una sola línea de longitud enorme | el lector de G-code corta una línea a 512 caracteres (`MAX_LINE_CHARS`) y lo avisa |
| Una función de G-code que el intérprete no modela (ciclos fijos, compensación de radio sin tabla de herramientas) | un diagnóstico `Error`, y el bloque no mueve nada, de modo que un programa nunca se lee mal en silencio |
| Una línea Marlin corrupta | se verifica la suma de comprobación y una mala se avisa |
| Un arco que no puede existir (el radio es menor que la mitad de la cuerda) | se avisa y se dibuja recto |
| Uso inseguro de memoria | los lectores son Rust seguro sin dependencias que auditar |

**Lo que no se defiende:** un programa leído sin problemas no es un programa verificado. Nada aquí comprueba los límites de una máquina, las longitudes de herramienta ni las colisiones, y los lectores no han tenido revisión independiente. Informa de una vulnerabilidad en privado (véase [SECURITY.md](SECURITY.md)).

## 🔌 Interfaces

| Crate | Puntos de entrada | Resultado |
|---|---|---|
| `eh3d-parser-gerber` | `parse(text)`, `decode_coordinate(text, format)` | `GerberFile`: unidades, formato, aperturas, macros, atributos, `commands`, `ended`, `diagnostics` |
| `eh3d-parser-excellon` | `parse(text)`, `decode_coordinate(...)` | `ExcellonFile`: unidades, supresión de ceros, `tools`, `drills`, `slots`, `routes`, `ended`, `diagnostics` |
| `eh3d-parser-gcode` | `parse(text, dialect)`, luego `interpret(&program)` | `Program` (bloques) y `Trace` (segmentos en milímetros, caja envolvente, longitudes de corte y de rápidos) |
| `eh3d-parser-hpgl` | `parse(text)`, `parse_bytes(bytes)` | `Plot`: `paths` (pluma y puntos en unidades del plotter), `ignored`, `diagnostics` |
| `eh3d-post` | `post(&toolpath, &PostRules::grbl())`, `PostRules::parse(text)` | texto de G-code, o un `PostError` con un código estable |
| `eh3d-raster` | `parse_length(text, bare_unit)`, `distance_mm(on, w, h, res)`, luego `loops(&grid, level)` | `Unit`, distancias en milímetros por celda y caminos cerrados (`Loop`) en milímetros |
| `eh3d-geometry` | `from_gerber(&file)`, `from_excellon(&file)`, luego `scene.bounds()` | `Scene` (`Shape` y notas) y `Bounds` en milímetros |
| `eh3d-cam` | `from_scene(&scene, margin, res)`, luego `plan(&scene, &plan)` y `close_pieces(...)` | `Bitmap`, `Pass` (caminos cerrados y abiertos en milímetros), `Hole` y los hallazgos de las comprobaciones |

Los tres comparten `Diagnostic { line, severity, code, message }` con `Severity` `Info`, `Warning` o `Error`, y `is_clean()` para preguntar si se encontró algún `Error`. No hay programa de línea de comandos, ni acceso a la red, ni acceso a archivos: quien llama pasa el texto y recibe los datos. Cada aviso tiene un `code` estable (listado en `docs/DIAGNOSTICS.md`) para filtrar por tipo y no por texto. `parse_bytes` lee un archivo a partir de sus bytes con un límite de tamaño (256 MiB) y lee como Latin-1, con un aviso, el texto que no es UTF-8. Un archivo Gerber que no declara ninguna unidad se rechaza con el error `units-undeclared`; un archivo Excellon sin unidades se lee en milímetros, con el aviso `units-missing`. Los tipos compartidos viven en el crate interno `eh3d-parser-common`, que los lectores reexportan.

## ⚙️ Configuración

Los lectores no tienen archivo de configuración. Lo que elige quien llama y los límites fijos son estos:

| Valor | Rango | Dónde |
|---|---|---|
| Dialecto de G-code | `Grbl`, `Marlin` o `PlanetCnc` | el segundo argumento de `parse` |
| Longitud de una línea de G-code | hasta 512 caracteres; el resto se corta y se avisa | `MAX_LINE_CHARS` en `crates/eh3d-parser-gcode/src/lib.rs` |
| Unidades | se toman del archivo (`MO` en Gerber, `METRIC` o `INCH` en Excellon, `G20`/`G21` en G-code); la salida de G-code es siempre en milímetros | los lectores |
| Formato de coordenadas | se toma del archivo (`FS` en Gerber, `FILE_FORMAT=i:d` o la cabecera en Excellon); un valor más ancho es un error | los lectores |
| Supresión de ceros | al principio o al final, según diga el archivo | los lectores |

## 🚀 Inicio rápido

Necesitas una cadena de herramientas estable de Rust (1.88 o posterior).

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

## 🧪 Pruebas

La suite tiene 790 pruebas (`cargo test`, ejecutadas en Windows y Linux en el CI): 132 de Gerber, 84 de Excellon, 149 de G-code y 60 del crate que comparten, 30 de la geometría de trama, 103 de las formas y la geometría 2D, 115 del CAM puro, 21 del escritor de Gerber y 26 del escritor de Excellon, 35 de los lectores de modelos 3D, 23 del lector de HP-GL, 9 en los postprocesadores. Un corpus de 21 archivos sintéticos pequeños (`tests/golden/`: Gerber en pulgadas y milímetros, Excellon con `LZ`/`TZ`, ranuras y rutas, G-code para GRBL, Marlin y LinuxCNC, con CRLF, Latin-1 y archivos dañados) lo leen los lectores y se compara con un resumen guardado junto a cada archivo; `EH3D_REGENERATE=1 cargo test` reescribe los resúmenes para que el cambio se vea en el diff, y los mismos archivos se dañan de miles de maneras en la prueba de mutación. Comprueban que una capa de cobre típica y un archivo métrico típico se leen completos, las coordenadas omitidas, las dos supresiones de ceros, ranuras, rutas, pulgadas a milímetros, cada comando conociendo su línea, arcos por centro y por radio, círculos completos, avance y movimiento modales, sumas de Marlin, funciones no soportadas avisadas en lugar de adivinadas, y entradas dañadas: basura, prefijos cortados y líneas larguísimas nunca entran en pánico. El CI también ejecuta `cargo fmt --check`, `cargo clippy` con advertencias como errores y `python -I tools/ci_validate.py`. Un segundo corpus de 14 placas (27 archivos, `tests/corpus/`) lo escribe una prueba en los dialectos de Altium, Allegro, EAGLE y KiCad y para cada función del estándar, con un manifiesto (origen, licencia, SHA-256) y la lectura normalizada de cada archivo como snapshot; es la red de seguridad para pasar a estos lectores los demás lectores Gerber de la suite. La geometría 2D se comprueba con oráculos que no usan su código (el área de una unión de rectángulos contada celda a celda, las identidades entre las cuatro operaciones, la fórmula del radio de un arco), y `tests/field_errors.rs` de los tres lectores cubre fallos que otros programas CAM tuvieron en el campo.

## 🏗️ Compilación y publicación

La versión vive en `Cargo.toml` (el workspace), en `eh3d.project.json` y, a través del workspace, en cada uno de los crates; cada versión tiene su entrada en [CHANGELOG.md](CHANGELOG.md). Las versiones se publican en GitHub; los crates se usan desde este repositorio y no están en crates.io.

## 📂 Estructura del repositorio

<p align="center">
  <img src="images/repository-structure.svg" alt="Estructura del repositorio EH3D-CORE-LIBS" width="100%">
</p>

<details>
<summary>Versión en texto del árbol</summary>

```text
EH3D-CORE-LIBS/
├── crates/
│   ├── eh3d-parser-common/                      lo que comparten los tres: códigos de aviso, unidades, números y bytes
│   ├── eh3d-parser-gerber/                      lector Gerber RS-274X
│   ├── eh3d-parser-excellon/                    lector de archivos de taladrado Excellon
│   ├── eh3d-parser-gcode/                       lector e intérprete modal de G-code
│   ├── eh3d-parser-hpgl/                        lector de planos HP-GL y Bungard
│   ├── eh3d-raster/                             geometría de trama
│   ├── eh3d-geometry/                           geometría de una capa
│   ├── eh3d-cam/                                CAM puro
│   ├── eh3d-writer-gerber/                      escritor de Gerber X2
│   ├── eh3d-writer-excellon/                    escritor de Excellon
│   ├── eh3d-model3d/                            modelos 3D de componentes: VRML 2.0 y STEP con ensamblajes y colores
│   └── eh3d-post/                               trayectorias y postprocesadores declarativos de G-code
├── docs/                                        READERS.md, lo que promete cada lector y lo que no hace, API.md, en qué puede confiar un programa, MIGRATION.md, el plan para pasar los otros lectores Gerber a este, DIAGNOSTICS.md, los códigos de aviso, y los datos de las dos imágenes
├── tests/                                       archivos de muestra sintéticos y sus resúmenes esperados
├── tools/                                       comprobación del CI y del README y herramientas de imágenes
├── images/                                      banner y las imágenes de Arquitectura y Estructura del repositorio
├── .github/                                     flujos de CI y de publicación, plantillas de issues y pull requests
├── eh3d.project.json                            manifiesto: versión, rol, madurez y comando de compilación
├── Cargo.toml Cargo.lock                        el workspace y sus dependencias fijadas
├── rust-toolchain.toml                          la toolchain de Rust fijada
├── CHANGELOG.md                                 qué cambió en cada versión
├── AGENTS.md                                    las reglas para quien cambie el repositorio
├── SECURITY.md SUPPORT.md                       cómo informar de una vulnerabilidad y dónde preguntar
└── CONTRIBUTING.md CODE_OF_CONDUCT.md LICENSE   cómo contribuir, el código de conducta y la licencia
```

</details>

## 🗺️ Hoja de ruta y límites conocidos

**Límites conocidos hoy**

* Los lectores solo se han probado con archivos de prueba, no con una colección de archivos de producción reales.
* Los ciclos fijos (`G81`..`G89`), y `G41`/`G42` sin tabla de herramientas, son errores; las compensaciones de longitud y los ciclos de palpado se leen pero no se sigue su efecto en la posición; `G92`, `G28`/`G30`, `G53` y `G54`..`G59` solo los sigue `interpret_coordinates` (los demás lectores avisan con `origin-changed` de `G55`..`G59`, `G92.1` y `G92.2`); arcos solo en el plano XY.
* La compensación de herramienta (G41, G42) solo la sigue `interpret_compensated`, en el plano XY, y solo se comprueban entre sí los movimientos vecinos; los ciclos fijos que no sean G81, G82 y G83 no se siguen.
* Once programas de la suite usan los lectores, y los lectores no han tenido revisión independiente.

**Siguiente**

* Probar los tres lectores con una colección de archivos reales y corregir lo que muestren.
* Pasar los lectores Gerber de PHOENIX-PCB y EH3D-GERBERVIEWER a este, con los snapshots del corpus como red de seguridad (`docs/MIGRATION.md`).
* Que EH3D-DRILLPRO y los programas CAM usen los lectores en lugar de los suyos.

## 🌍 Idiomas

El README y los textos existen en inglés, español, francés, italiano, alemán, chino, japonés y portugués de Portugal.

## 🔗 Proyectos relacionados

* [EH3D-COMMON](https://github.com/JuanenRac/EH3D-COMMON): el contenedor de proyecto y los tipos de máquina de la suite; publicado
* [EH3D-DRILLPRO](https://github.com/JuanenRac/EH3D-DRILLPRO): el programa de taladrado; hoy tiene su propio lector Excellon
* [EH3D-ISOCAM](https://github.com/JuanenRac/EH3D-ISOCAM): fresado de aislamiento a partir del lector Gerber
* [EH3D-CAM-DEBUGGER](https://github.com/JuanenRac/EH3D-CAM-DEBUGGER): simulación del G-code que estos lectores interpretan

## 📚 Documentación

* [Lo que promete cada lector](docs/READERS.md): las garantías, los diagnósticos y lo que no se hace.
* [La API sobre la que construir](docs/API.md): los dos pasos, lo público y las promesas.
* [Pasar los otros lectores Gerber a este](docs/MIGRATION.md): el plan paso a paso, con las pruebas de snapshot que deben pasar antes.
* [Un lector para Gerber y uno para Excellon](docs/UNIFICATION.md): el plan para que los lectores de este repositorio y los de EH3D-COMMON pasen a ser uno, no llevado a cabo: ambos se quedan, comprobados con pruebas diferenciales.
* [Registro de cambios](CHANGELOG.md)
* [Alcance](docs/SCOPE.md): para qué sirve el programa, qué no hará y qué no decide nunca.
* [Requisitos](docs/REQUIREMENTS.md): el registro de capacidades, el estado de cada una y la prueba que la muestra.
* [Estado](docs/STATUS.md): qué existe, qué falta y qué sigue abierto.
* [Todavía no](docs/NOT_YET.md): buenas ideas que quedan fuera de esta versión.
* [Reglas para cambiar el repositorio](AGENTS.md): las reglas para quien cambie el repositorio.

## 🤝 Contribuir y comunidad

* Antes de una pull request ejecuta `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` y `python -I tools/ci_validate.py`: todo debe pasar. Consulta [CONTRIBUTING.md](CONTRIBUTING.md) y el [código de conducta](CODE_OF_CONDUCT.md).
* El README existe en ocho idiomas: un cambio en el texto se hace en los ocho archivos, y las dos imágenes se dibujan a partir de `docs/architecture.json` y `docs/structure.json` con `tools/make_architecture.py` y `tools/make_structure.py`.
* Un lector nunca debe entrar en pánico ni adivinar: un caso nuevo necesita una prueba con entrada dañada, y una función no soportada se avisa, no se omite en silencio.
* Informa de una vulnerabilidad en privado: [SECURITY.md](SECURITY.md). Preguntas, ideas e informes: electrohobby3d@gmail.com ([SUPPORT.md](SUPPORT.md)).

## 👤 AUTOR

**JuanenRac (Electro Hobby 3D)** · electrohobby3d@gmail.com

## 📜 LICENCIA

Software: GPL-3.0-or-later. Véase [LICENSE](LICENSE). Los diseños de hardware de la suite usan CERN OHL-S.
