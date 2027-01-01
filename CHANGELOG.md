# Changelog

All notable changes to this project are documented here.

## [Unreleased]

### Fixed (scene and drill files)

- **Step and repeat is drawn (`eh3d-geometry`):** the scene of a Gerber layer holds every copy, within the shape limit, instead of the first one and a note.
- **`G05` lifts a tool left down (`eh3d-parser-excellon`):** a hole read after it is no longer lost when no `M16` or `M17` came before.

### Fixed (legacy layers and documents)

- **A comment of a legacy layer no longer decides its units or format** (`eh3d-cam`): `G70`, `MOIN` or `%FS` written inside a `G04` comment are ignored.
- **The README files name every program that uses these libraries** and no longer count three crates.
- The code follows the lints of the current Rust toolchain.

### Changed

- **The limits of the booleans (`eh3d-geometry`):** `BooleanError::TooComplex` carries the `edges` reached and the `limit`, the new `BooleanError::TooSlow` and `BooleanOptions::max_ms` (30 seconds) bound the time, and `max_edges` is 100000 by default (it was 20000), which also raises the bounds of the offsets. The edges are counted before the rings are turned, and only edges that are near each other are compared, so a copper plane with hundreds of holes is worked out.
- **A STEP solid that is not closed is loaded with a note (`eh3d-model3d`):** the new `NoteKind::OpenSolid` names the solid.
- **Pads drawn by a macro aperture have a mask opening (`eh3d-cam`):** the new `mask::openings_from_gerber` reads the file of the copper layer and opens every shape of every flash. `openings` of a scene is unchanged: a scene does not say which regions are pads.
- **The minimum Rust version is 1.88 for the whole workspace:** it said 1.75, which does not build it; two crates already said 1.88.
- **A writer refuses units other than those of the file (`eh3d-writer-gerber`, `eh3d-writer-excellon`):** the numbers were written as they are under the other unit. Both `WriteError` enums have the new variant `UnitsMismatch`. The options still give the units of a file that declares none.
- **Post-processor rules must carry their value (`eh3d-post`):** a `spindle_cw` or `spindle_ccw` without `{speed}`, or a `tool_change` without `{tool}`, is refused.
- **`ModalState` keeps more of the program (`eh3d-parser-gcode`):** `G93`, and the new fields `origin_shifted` (`G92`) and `length_offset` (`G43`).

### Fixed

- **A bad number no longer moves the numbers after it (`eh3d-parser-hpgl`):** the rest of the command is left out, as an error. A pen command also ends where the next one follows without a `;`.
- **HP-GL details (`eh3d-parser-hpgl`):** small relative moves in user units add up, a pen put down and lifted leaves a dot, a negative radius draws its circle and a pen number out of range is told.
- **Regions that share an edge are joined (`eh3d-geometry`).**
- **Arcs and polygons (`eh3d-geometry`):** a single quadrant arc takes the centre the reader works out, the rotation of a macro polygon moves its centre, and a chain that closes on itself is a whole turn.
- **Quarter circles with rounded coordinates are read (`eh3d-parser-gerber`):** single quadrant arcs a little over 90 degrees were dropped.
- **Gerber notices (`eh3d-parser-gerber`):** an aperture or macro redefined under its use is an error, `G4` and numbered `G04` comments draw nothing, a multi quadrant arc whose radii differ is told and a rotation or height that is not finite is not taken as a number.
- **STEP units, places and corners (`eh3d-model3d`):** the unit is the one of the representation context and two units are refused; a solid placed up to 1024 times keeps every place and more is a limit; the corners of a face are counted over all its loops.
- **Distances on long grids are exact (`eh3d-raster`).**
- **Where copper comes close is between the two pieces (`eh3d-cam`),** and the lines of a rubout keep the radius of the tool from every edge.
- **A second `M15` keeps the route (`eh3d-parser-excellon`):** the route before it was dropped.
- **A very short arc is written as a line (`eh3d-writer-gerber`),** not as ends that read as a whole circle.
- **Checks:** the comparisons with the other readers fail in the CI instead of being skipped, and the job that lists the consumers has a time limit.
- **The build of each consumer takes its other siblings at the tag or commit that the consumer names** for its own CI, not at their main branch, so it fails for what changes here.

## [0.2.6] - HP-GL over several lines, origin changes reported

### Fixed

- **A program that changes its work origin is no longer read as clean (`eh3d-parser-gcode`):** `G55` to `G59`, `G92.1` and `G92.2` said nothing in every reader that does not follow the coordinate offsets. Each is now the warning `origin-changed` (`codes::ORIGIN_CHANGED`, in the eight languages), told once at its first line. `G54` says nothing, the moves are read as before, a program with cutter compensation is not refused for it and `interpret_coordinates`, which follows the offsets, tells nothing.
- **HP-GL commands written over several lines keep all their points (`eh3d-parser-hpgl`):** a line break ended the command, so the numbers on the lines that followed were left out with no notice and the drawing came out incomplete. A command now ends at a `;` or where the next one starts. Numbers that belong to no command are an error (`hpgl-geometry-unfollowed`) with their line.

### Changed

- **Pictures of the README:** the test run is listed again with the current tests, from the run of the CI.

## [0.2.5] - Core libraries: large outline offsets, counts and workflow hardening

### Added

- A zizmor check of the GitHub workflows runs on every pull request and push that changes them; it is advice, only findings of high severity or above fail the run.

### Fixed

- The number of tests in the eight READMEs, in total and by area, was behind the code; a test now counts the total and fails when a README is left behind.
- **Offsets of large inputs are no longer refused (`eh3d-geometry`, `offset` and `stroke`):** a circle of 2000 sides and the copper of a board of thousands of shapes ended with "edges of the result could not be joined". Each ring now gives one contour and all of them are joined in a single pass, in which the cutting goes on until nothing else meets, in place of the union of a rectangle for each edge and a wedge for each corner, two by two, which moved the points to the grid again at every step. The same regions as before come out, as far as the tests compare them; two rings of one region that share an edge are now turned the right way for the offset. Rings that cross, which were never valid input, may give a different result. More than 4 times `max_edges` points of contour, or 16 times that number of pieces, is refused as too complex.

### Changed

- **The booleans and offsets are faster (`eh3d-geometry`):** asking whether a piece or a ring is inside another looks only at what is near. The results of the booleans are the same.
- **A ring of no signed area is documented as dropped by the booleans,** a figure of eight with equal lobes among them: crossing rings are not detected.

## [0.2.4] - Hostile 3D files have limits, more canned cycles and LinuxCNC and Marlin rules

### Added

- **A straight fill of closed shapes (`eh3d-geometry`, `fill::straight_fill`):** the one that two programs of the suite carry each, in millimetres or on whole units, with limits on work and cuts. The programs have not been moved to it.
- **The canned cycles `G73`, `G84`, `G85`, `G86` and `G89` (`eh3d-parser-gcode`), only with the new `interpret_with_more_cycles`:** every other function reads them as before. `G87` and `G88` stay unsupported. Not run on a machine.
- **Built-in post-processor rules for LinuxCNC and Marlin (`eh3d-post`),** written from their public documentation and read back by the reader of the suite, not run on a controller. GRBL is unchanged.

### Changed

- **The reader of Marlin takes `M3 I`, `M4 I` and `M5 I` (`eh3d-parser-gcode`):** the `I` with no number, which was the error `word-number-invalid`, is now a flag with no notice, so a laser program in inline mode is read as clean. Other dialects and other lines are read as before.

### Fixed

- **Hostile 3D files cannot hang the reader or fill the memory (`eh3d-model3d`):** a VRML colour index larger than any list overflowed; a VRML face set used again and again was copied each time with no limit of work or time; a STEP file whose assembly chains give no name was walked a number of times that doubled with each level; a STEP name of thousands of escapes that never end took quadratic time; the number of arguments of the entities, of faces named by the solids and of bytes of the assembly paths now have limits, and a caller cannot ask for a B-spline degree above the one the reader holds. Seeded and built hostile tests cover each case.

## [0.2.3] - Readers refuse a Gerber file without units and keep them for drill files without header

### Changed

- **A Gerber file that declares no unit is rejected (`eh3d-parser-gerber`):** a file with neither `MO` nor the old `G70` or `G71` gets the new `units-undeclared` error, with its headline in eight languages, instead of the `units-missing` warning, so `is_clean()` is false. What was read is still returned. Excellon files are read as before.

### Fixed

- **The test figures of the eight READMEs** are the ones measured on this version again.
- **A drill file without `M48` keeps its units and its tools (`eh3d-parser-excellon`):** `METRIC`, `INCH` and `ICI` were read as letters of no meaning outside the header, so the units were lost, and a tool defined in the body (`T1C0.8`) was left undefined and its holes dropped.
- **Two things of a Gerber file are told that were read without a word (`eh3d-parser-gerber`):** an arc with neither `I` nor `J` (`arc-centre-missing`) and a coordinate with a decimal point, which the format does not allow (a warning, once; the value is still read as written).

### Added

- **The two families of readers are compared on synthetic files with the expected result** (drill holes and Gerber outlines); the comparison is skipped with an EH3D-COMMON from before its matching change.

## [0.2.2] - Safer number formats and long plot paths, one modal tracker and more damaged-input tests

### Changed

- **One word for one thing in the translations:** Spanish says "archivo" (it said "fichero" in places); Japanese says "スピンドル" for the spindle and "機械" for the machine; Chinese says "机器" for the machine; Italian says "livello" for a layer of a Gerber or drawing file. The term the suite already used most was taken; no native speaker reviewed it.
- **One word for one thing, as the glossary of translations of the suite says:** the Portuguese text of a block marked for deletion says apagar.

### Fixed

- **A number format of one letter no longer stops the program (`eh3d-cam`):** `Format::parse_digits` cut a text of two bytes in the middle of its only letter (`é`) and panicked; it is now refused like any other wrong format. One new test.

- **A long path of a plot is written and read back whole (`eh3d-parser-hpgl`):** `Plot::to_hpgl` wrote all the points of a path in one `PD` command, and the reader keeps 4,096 fields of one command, so a path of more than 2,048 points lost the rest when it was read again. A longer path now goes on in the next `PD`. One new test.

### Added

- **More readers are given damaged input with a fixed seed:** the HP-GL reader, the rules of the post-processors, the readers of limits, numbers, coordinates and bytes that the parsers share, and the options of the CAM that a person types. 4 new tests. The tests of the shared crate remove the folders they make in the temporary folder of the system even when they fail.

## [0.2.1] - Small hostile files can no longer fill the memory or hang a reader

### Fixed

- **A single block, line or flash of a block cannot fill the memory (`eh3d-parser-gerber`, `eh3d-parser-excellon`):** a block of letters made one word for each letter (some fifty times its size), and an extended command, a macro or an attribute made one string for each few bytes. A Gerber function block takes `MAX_BLOCK_CHARS` (65,536 bytes, comments not counted) and a drill line `MAX_LINE_CHARS` (65,536 bytes) at most; an extended command takes `MAX_EXTENDED_BLOCKS` blocks, the macros of a file `MAX_MACRO_LINES` (1,000,000) lines together and the attributes `MAX_ATTRIBUTE_VALUES` (4,000,000) values. The groups of the flashed block apertures are now limited by `ResolveLimits::max_items` too (3,736 bytes of empty blocks asked for a hundred million groups). Nine new tests with hostile files.

- **A file of a few kilobytes cannot make a reader work for hours or fill the memory (`eh3d-parser-gcode`, `eh3d-parser-gerber`, `eh3d-geometry`):** the canned cycles of one program stand for `MAX_CYCLE_MOVES` (2,000,000) moves at most (a hole past it is `program-too-long` and moves nothing). Putting a Gerber file in place takes `MAX_WALK_STEPS` (100,000,000) steps at most through repeats and blocks, a region counts once for each of its pieces against `max_items`, and a repeat that opens while another is open now ends it, as the format says, instead of nesting (twenty thousand of them overflowed the stack). The apertures made from macros may ask for `MAX_MACRO_WORK` (64 MiB of macro bodies) together, and a macro is worked out once for each aperture, not once for each flash. Six new tests with hostile files.
- The README files give the size above which `parse_bytes` refuses a file as it is, 256 MiB (they said 257 MiB).

## [0.2.0] - Bounded readers for HP-GL, Excellon, Gerber and STEP

### Changed

- **The HP-GL reader keeps its notices short and reads a bounded number of fields (`eh3d-parser-hpgl`):** a notice about a field that is not a number named the whole command, so one command of a megabyte with hundreds of thousands of bad fields kept a hundred thousand copies of it. A notice now carries the first 24 characters of the command, nothing is built once the notices are full, and a command is read up to `MAX_FIELDS` (4096) fields; a longer one is cut and says so once. One new test with a hostile command.
- **The Excellon reader limits the holes that repeats can make (`eh3d-parser-excellon`):** a line of 11 bytes (`R100000X0Y0`) made 100,000 holes, so a file of a few kilobytes reached the limit of 20 million holes (640 MB). All the repeats of one file may now make `MAX_REPEATED_HOLES` (1,000,000) holes together; past it the reading stops with the usual limit-exceeded error. One new test.
- **A STEP file cannot hold the reader on one face (`eh3d-model3d`):** the corners of one loop are limited by `Limits::max_face_corners` (2,000, as for VRML), the time limit `max_ms` is checked at every face and in the loops of edges, and the ear-cutting of a region stops (the region is refused) when its work passes 32 steps of the containment test for the square of its corners, never more than 500 million. One new test with a face of 5,000 corners.

- **A Gerber layer cannot make the scene grow without limit (`eh3d-geometry`):** a few kilobytes of arcs (each one up to 20,000 strokes with a round pen) or of macro flashes could ask for tens of gigabytes. `from_gerber_with` now stops at 10,000,000 shapes (a region counts once for each of its points), keeps what it drew and says so in the notes of the scene (`Scene::is_truncated`, `SHAPE_LIMIT_NOTE`); `from_gerber_limited` takes the limit as an argument (`usize::MAX` takes it away) and `try_from_gerber_with` turns a layer over the limit into a `ShapeLimitError`. Four new tests with hostile layers.
- **The documents say that ROUTEPRO, BUNGARD-GUI and ISOCAM read plots with the HP-GL reader of this repository:** the three programs were moved (BUNGARD-GUI through ROUTEPRO) and the README files, `docs/READERS.md`, `docs/REQUIREMENTS.md`, `docs/STATUS.md` and `docs/NOT_YET.md` still said they had not been. The open question that remains is whether the programs that write G-code move to `eh3d-post`.
- The README says that nine programs of the suite depend on the readers (it said four) and no longer calls EH3D-ISOCAM and EH3D-CAM-DEBUGGER planned.

- The README now starts with the name and e-mail of the author.

- The third-party notices list every dependency of this version again.

- **The Excellon and Gerber readers are compared with the readers of the Bungard formats on the private collection of samples:** `tests/differential_corpus.rs` of both crates reads every drill file and every outline of the collection named by `EH3D_CORPUS` with the two readers and compares what both must agree on (the holes of each tool and the order of the tools; the ends of the outline inside the box of the other path), naming a sample only by its number and a short hash; without the variable it says `SKIPPED`. On the collection of the owner the two agree on every file that both can read; the drill files of the Bungard dialect are read by the other reader only, so no program moves to this reader yet. 2 new tests.

- **The lints are the same block in every Rust repository of the suite:** `[workspace.lints.rust]` refuses unsafe code and `[workspace.lints.clippy]` denies the default groups plus `dbg_macro`, `todo` and `unimplemented`; every package takes the block with `[lints] workspace = true`.

## [0.1.9] - Plots are read, cutter compensation is followed and G-code is written by declarative post-processors

- **Toolpaths and declarative G-code post-processors (`eh3d-post`):** a new crate with a machine-independent form of a toolpath (`Toolpath`, `Op`), the width of the cut of a V bit (`v_bit_width`) and `post(&toolpath, &PostRules)`, where the rules are `key = value` lines and never scripts. GRBL is the built-in family (`PostRules::grbl`, `GRBL_RULES`); arcs are written with `I`/`J` or cut into lines within a tolerance. An operation with no rule, a value that is not finite, an arc that cannot be written or a line too long for the controller refuses the whole program (`post-rules-invalid`, `post-rule-missing`, `post-value-invalid`, `post-arc-invalid`, `post-line-too-long`, in the eight languages). Compared with a program written by hand and read back with the G-code reader (`tests/post.rs`); the programs of the suite have not been moved to it. Host-tested only.
- **Cutter radius compensation (`G41`, `G42`) can be followed (`interpret_compensated`, `ToolTable`):** with the new entry point and a tool table of the caller, the trace is the path of the centre of the tool: `G41` left and `G42` right, the radius of the `D` word of the block, a straight lead-in and lead-out at least as long as the radius, arcs around outside corners and cut inside corners, lines and arcs. A program with no `D`, with a `D` that is not in the table, or that cannot be followed as a whole (a tool too large for a corner or an arc, no `G40`, a command that shifts the positions) gives no path at all (`cutter-compensation-tool`, `cutter-compensation-invalid`, in the eight languages). `interpret` and `interpret_with` are unchanged. Only neighbouring moves are checked; the traces are compared with ones worked out by hand in `tests/compensation.rs`, not with a controller. Host-tested only.
- **A reader of HP-GL and Bungard plot files (`eh3d-parser-hpgl`):** `parse(text)` (and `parse_with`, `parse_bytes`) reads `IN`, `DF`, `SP`, `PU`, `PD`, `PA`, `PR`, arcs and circles cut into chords and the scaling of user units (`SC` on the points of `IP`) into paths of whole plotter units (0.025 mm) with their pens, the way the reader of the Bungard formats of EH3D-COMMON that ROUTEPRO and BUNGARD-GUI use reads them. What it drops is told with its line: a field that is not a number (`hpgl-number-invalid`), a coordinate without its pair (`hpgl-coordinates-odd`), a command that changes what is cut and is not followed (`hpgl-geometry-unfollowed`) and a scaling that is not applied as written (`hpgl-scaling-misread`), each in the eight languages. A reading is bounded by `ParseLimits` (points, diagnostics and `max_ms`). `tests/differential.rs` reads fixed plots and plots from a generator with a fixed seed with both readers and checks the paths, the pens, the commands left out and the problems told; `tests/hpgl.rs` holds the rest. The programs of the suite have not been moved to it. Host-tested only.
- **The canned drilling cycles `G81`, `G82` and `G83` can be followed (`interpret_with_cycles`, `CycleOptions`):** with the new entry point a drilling cycle is the moves it stands for (rapid to the hole, feed down to the depth, rapid back up to the height the tool had with `G98` or to the retract plane with `G99`; `G83` pecks `Q` at a time with a rapid out to `R` after each one and `clearance_mm` above the last depth); `R`, `Z` and `Q` stay in force for the next hole and a motion code or `G80` ends the cycle. A cycle with no `R` or no `Z`, a `G83` with no `Q`, a depth that is not below the retract plane, incremental distance mode or too many pecks moves nothing and is told (`cycle-parameter-missing`, `cycle-parameter-invalid`). `interpret` and `interpret_with` are unchanged: a canned cycle is still `canned-cycle-unsupported` there, and so are the other cycles and cutter compensation (`G41`, `G42`) everywhere. The traces are compared with ones worked out by hand in `tests/canned.rs`; the rule was not compared with a controller. Host-tested only.
- **The offset of a thin region no longer fails to join its pieces:** a track thinner than twice the distance of its offset (a track of 0.1 grown or shrunk by 0.06, 0.15 or 0.3, and even by less) was refused with `Unjoinable` at most grids, because the edges of the many short overlapping pieces end up crossing by a grid step when they are rounded. The four booleans now try the same operation again on six other grids (1.37, 0.73, 2.11, 0.53, 3.17 and 0.31 times the grid) before they refuse, and `offset` and `stroke` (so `edge_band` too) try the whole offset again on eight other combinations of grid and finer tolerance; a finer tolerance only brings the circles closer to the true ones, so the promise of the tolerance holds. Inputs whose rings really cross fail on every grid and are refused as before. New `tests/thin_regions.rs`: a thin track shrunk by more than half its width is gone (up to a sliver within the tolerance), grown it is the wider track, a thin rectangle shrunk past half its height is gone. Host-tested only.
- **A time limit for every reading (`max_ms`), and tests with hostile files from a fixed seed:** the limits of the Gerber reader (`ParseLimits`), of the drill reader (`ExcellonLimits`), of the G-code reader (`ParseLimits`) and of the models (`Limits` and the limits of STEP of `eh3d-model3d`) have a new field `max_ms` (10000 by default, `eh3d_parser_common::DEFAULT_MAX_MS`, with the small type `Deadline` that the readers share): a file that takes longer than that stops the reading with the error of any other limit (`limit-exceeded` for a Gerber or drill file, `program-too-long` for a G-code program, the kind `Limit` for a VRML or STEP file) and what was read until then is returned. A new test file `tests/hostile.rs` in the Gerber, drill, G-code and 3D model crates damages a sample of each reader from a fixed seed with flipped bits, cuts, repeated pieces, NUL bytes and numbers of a thousand digits or past an integer, and asks for no panic and no loop; others read a file near the default limits inside the time limit and check that a time that is spent stops the reading. A profile `release-checked` (release with the overflow checks on) runs the same tests: `cargo test --profile release-checked -p eh3d-parser-gerber --test hostile`.

## [0.1.8] - Files are read with their size limit held

- **No workflow runs on a timer any more:** the scheduled triggers (and the notice sent to the central dashboard, where there was one) are removed, so GitHub Actions only works on the software of this repository when it changes or when a person starts it.

## [0.1.7] - A reader of the 3D models of components, and a coordinate with two signs is refused

- **A new library reads the 3D models of components (`eh3d-model3d`, no dependency):** VRML 2.0 (`.wrl`, written from ISO/IEC 14772-1: transforms, `DEF`/`USE`, shapes with their diffuse colour, indexed face sets, boxes, cylinders, cones and spheres; one unit is 2.54 mm by default, as the footprint libraries write it) and STEP with the parts of an assembly in their places and the colours of solids and faces (the geometry is the STEP reader of EH3D-PHOENIX-CAD). The result is coloured triangles in whole nanometres. Files of anyone are expected: limits on bytes, nesting depth, nodes, numbers, corners of a face, parts and triangles, every refusal with a stable code (`model3d-not-recognised`, `model3d-invalid`, `model3d-limit`, `model3d-empty`) and a note for everything a VRML file holds that is not read. Tested only with files written for the tests, damaged ones included; nothing compared with a CAD program.
- **Every code file carries the header of authorship with the mail of the author:** the name of the repository and the path of the file, the author with his mail and the licence; `tools/headers.py` writes it (`--write`) and `tools/ci_validate.py` fails on a code file without it.
- **The validation of the repository refuses the address of a real machine of the workshop:** `tools/ci_validate.py` (the shared copy) fails when a tracked file holds it and asks for an address of the documentation range (192.0.2.0/24).
- **A coordinate with two signs is an error:** `decode_coordinate` took a sign off, read the rest as a decimal number and turned it over, so `X--5.0` in a Gerber or drill file became `+5.0` with no notice. After the one sign only a digit or the decimal point may come; `--5.0`, `+-1.0` and `-+1.0` are now refused and the readers report `coordinate-invalid` on the line. 2 new tests. Host-tested only.

## [0.1.6] - Readers follow the Gerber and Excellon specifications and refuse what they cannot read

- **The Gerber drawing is put together as the specification says:** the documentation of `image` said that a block aperture is composed on its own; its objects join the drawing in the order of the file, a clear object of a block takes away what is under it also outside the block, and a clear flash of a block turns over everything in it. The new `Image::polarity_of` gives the polarity each item is drawn with (`Item::polarity` and the groups are as before). The copies of a step and repeat now come along Y first and then along X, and every copy starts from the same state (a polarity or aperture loaded inside the block carried over into the next copy). The pen of a draw now follows the mirror, turn and scale loaded with `LM`, `LR` and `LS`. Host-tested only.
- **Positions of a drill file that are not holes are no longer drilled:** a canned circle, slot or pattern (`G32`, `G33`, `G82`, `G83`, `G84`, `G87`) and canned text (`M97`, `M98`) were read as one hole and are now an error with no hole; cutter compensation (`G41`, `G42`), swapped or mirrored axes (`M70`, `M80`, `M90`) and a route of limited depth (`M14`) are errors; `M17` ends a route as `M16` does (the rapid move after it was added to the route). A hole after a route with no `G05` is still read and is told once (`drill-mode-assumed`, an error after `refuse_assumptions`), in the eight languages. Host-tested only.
- **The Excellon writer returns to drill mode after the routes of a tool:** the holes of the next tool followed `M16` with no `G05`, where a machine in route mode does not drill them.
- **The simple scene says what it does not apply of the whole image:** a negative image and the offset, scale, mirror, turn or axis exchange of a Gerber file were left out in silence.

## [0.1.5] - Accents in a comment no longer count as a command of the controller

- **Accents in a comment no longer count as a command of the controller:** with the GRBL dialect only `!`, `~`, `?` and the control characters of a comment give `realtime-character`; accented letters and the other characters outside ASCII are taken inside a comment and are still refused outside it. A program that sends lines to a controller has to drop or clean the comments. 1 new test. Host-tested only.

## [0.1.4] - Readers that say what they assumed or would drop, and refuse what a controller would not read the same way

- **A drill file whose scale is supposed says so:** the Excellon reader read integer coordinates of a file with no format and no zero suppression as 2.4 inches or 3.3 millimetres with the leading zeros left out and gave no notice. The values are the same and two new warnings tell the supposition once (`format-assumed`, `zeros-assumed`); `ExcellonFile::assumptions` lists them and `ExcellonFile::refuse_assumptions` turns them into errors. `parse_with_units` now supposes the format of the units given for a file that declares none (in inches it read 3.3 digits and called them inches). Host-tested only.
- **The drill reader invents no hole and drops no line in silence:** a zero set (`G92`, `G93`) and the position on the end line (`M00`, `M30`) were drilled and are not holes; blanks in `INCH , LZ` lost the zero suppression; a number mask without a point and a `FILE_FORMAT` without `:` are told; a coordinate inside an unclosed header, a slot without its end, characters before the first letter of a line, a word written twice and two different units are errors; slots count for `max_items`; the diagnostics are bounded at 100000.
- **The Gerber reader tells what it passed over:** two different units, a second `FS` that differs, characters before the first letter of a block and a word written twice in a block are errors; commands after `M02` are still read and give a warning. Two new codes for both readers or for Gerber: `units-conflict`, `format-redefined`; the four new codes have their headlines in the eight languages.

- **The G-code reader does not call clean what a controller would run differently:** with the GRBL dialect spaces and comments inside a number count for nothing (`S1 000` was read as `S1`, the controller reads `S1000`); a `$` command that is not a question, a character left out of the code, a cut line with code past the limit, blocks after `M2`/`M30`, `G93`/`G95`, an unknown code with axis words (it was read as the modal move), a word written twice, two codes of one group, a word `E` for GRBL and a Marlin checksum that is not a number are errors; a character GRBL obeys at once inside a comment is a warning; a lone carriage return ends the line; `G80` takes the motion mode away and `G43.1` is not a move. Three new codes: `realtime-character`, `feed-mode-unsupported`, `word-repeated`. Host-tested only.

- **The writers never give a file that says something else:** the Excellon writer refuses a tool whose diameter is smaller than the last decimal it writes (it wrote a diameter of zero, which the reader refuses), and the Gerber writer refuses a comma in the name or a value of a file attribute (it split one value into two). 4 more tests, two of them over thousands of damaged copies of the synthetic files, with fixed seeds.

## [0.1.3] - Stricter reading of coordinate formats and numbers

- **The readers refuse a coordinate format with absurd digits, a word is not a number too large, and a length cannot overflow in millimetres:** `decode_coordinate` added the digits of the format in 32 bits (it panicked on the largest) and cast the decimals to a signed number, so a format of 4 294 967 295 decimals scaled the value by a wrapped power and gave a wrong number; a format of more than 64 digits is refused now; `inf` and `infinity` were reported as numbers that are too large and are invalid; `parse_length` took `1e308in` as infinity millimetres and now refuses it. 38 new tests cover the numbers, the formats, the bytes of a file, the text of a number, the hash across the boundaries of its blocks and the distance transform.

- **Requirements with identifiers and tests that name them:** `docs/REQUIREMENTS.md` is the register of what the program must do, one row for each capability with an identifier (`CLIB-001` on), its state (planned, prototype, implemented or validated), how far it is (done, partial, pending or blocked), its evidence and the test that shows it; a capability that is not written names the test that will show it. `crates/eh3d-parser-common/tests/reqs.rs` reads the table and fails when a test does not exist, when a state does not agree with the progress or the evidence, when `docs/STATUS.md` does not say the same numbers, when a README does not link the documents or when a document holds a date or a private reference. The five documents of the family (`docs/SCOPE.md`, `docs/REQUIREMENTS.md`, `docs/STATUS.md`, `docs/NOT_YET.md` and `AGENTS.md`) are in the repository and are linked from the eight READMEs.
- The shared workflow checker (`tools/workflow_hygiene.py`) is the current one of the documentation hub: the filters under a trigger (branches, paths, types) are no longer read as events.

## [0.1.2] - A Gerber and Excellon reader that covers block apertures, layer transforms, incremental coordinates and the dialects of the common design tools, own 2D geometry and a corpus of test boards

- **Two pages to build on and to move to:** `docs/API.md` lists what a program can rely on (the two steps, read and put in place; the public items of each part; the promises about panics, bounded work, determinism, units, codes and changes), and `docs/MIGRATION.md` is the plan to move the other Gerber readers of the suite to this one step by step, with the corpus and its snapshots as the safety net and the tests that must pass before an old reader is replaced; `docs/READERS.md` and `docs/UNIFICATION.md` say what the readers read now and point to both.

- **The documentation and the counts are up to date:** the eight READMEs give the 510 tests of the workspace by crate, say that the 2D geometry is built and that only the HP-GL and Bungard readers are planned, describe the second corpus and the new pages in the eight languages, and carry the tree of the repository with the new pages.

- **A corpus of synthetic boards with a manifest and a snapshot of each file:** `tests/corpus/` holds fourteen boards (twenty-seven files) written by `crates/eh3d-parser-gerber/tests/corpus.rs` (nothing in it comes from another project; each board is original work of this repository under its licence): one board in the dialect of each of Altium, Allegro, EAGLE and KiCad (copper, outline, drills, X2 attributes, comments as attributes, inches and millimetres, numbers without a leading zero, the EAGLE octagon macro) and boards for block apertures and repeats, every macro primitive, X3 attributes, negative images, incremental coordinates, regions with arcs, omitted trailing zeros, a decimal comma, routes with arcs in a drill file and damaged files. `manifest.json` gives the dialect, origin, licence, size and SHA-256 of every file, and each file has the normalised text of its reading next to it; the test rewrites them all from the code and fails on any difference, so a change of a reader shows in a diff (`EH3D_REGENERATE=1 cargo test` rewrites them).

- **A normalised text of the reading of a drill file:** `eh3d_parser_excellon::snapshot::normalize` writes the dialect, units, zeros, plating, attributes, tools with their holes, the notes of the CAD program, the box of the holes, the slots, the routes with their arcs and every diagnostic, with every length as a whole number of millionths.

- **Regression tests of faults that other CAM programs had in the field:** `tests/field_errors.rs` in the Gerber, Excellon and G-code crates covers a decimal comma from the language of the computer (the same file with a comma or a point reads the same), settings kept from one job to the next (nothing is kept between two readings), a reading that does not end (millions of blocks, a repeat of billions of holes: the work is bounded and the reason is named), a structure that refers to itself (a block aperture that draws itself, a trace of many depths), a size of zero (an aperture, a tool, a depth of zero: a clean answer, never a panic), a pen of no width that was not drawn (it is kept and counted) and precision far from the centre (the largest coordinate of a format is read to the last digit).

- **Union, intersection, difference and exclusive or of regions with holes, with no dependency:** `eh3d_geometry::boolean` works on the regions of `eh3d_geometry::polygon` (rings filled by the even-odd rule, so a ring inside a ring is a hole), moves the points to a grid, cuts the edges where they meet with exact integer arithmetic, keeps each piece by asking whether its middle is inside the other region and joins them into rings; the result is the same every time, with outer rings counterclockwise, holes clockwise and no corner on a straight line. The rounding, the limit of edges and the refusal of rings that cross are documented, and a board far from the origin keeps its digits. Tested against the area of random unions of rectangles counted cell by cell and against the identities between the four operations on random polygons, with a fixed seed.

- **Offsets with a tolerance, thick lines and edge bands:** `eh3d_geometry::offset` grows or shrinks a region (growing rounds the corners that stick out, shrinking keeps the sharp ones and closes holes), draws the region a track of a given width covers along a path (round ends and corners, open or closed) and gives the band of a region along its edge; a circle is drawn as a polygon inscribed within the tolerance given.

- **Area, centroid, orientation, point in polygon and Douglas-Peucker simplification:** `eh3d_geometry::polygon` adds them, summed from the first point so shapes far from the origin keep their digits; the simplification uses a stack, not recursion, and leaves every point at most the tolerance from the result.

- **Arc recovery from chains of short lines:** `eh3d_geometry::arcfit::recover_arcs` finds the chains whose pieces have the same length and whose corners turn the same angle, takes the radius from `R = L / (2 sin(turn / 2))` (`radius_from_chain`), checks that every corner is on the circle, leaves out the turns of the common regular figures (45, 60, 90 and 120 degrees) and gives arcs and lines in order; its limits (pieces, tolerances, turn, radius) are the fields of `ArcRecovery` so a program can read them from its configuration file.

- **The Excellon reader reads arcs in routes:** `G02` and `G03` with the radius `A` or the offsets `I` and `J` are kept in `Route::arcs` (the piece that ends at `points[to_index]`), the mode lasts until the next `G` code or the end of the route, an arc with no geometry is `arc-centre-missing` and an arc outside a route is `arc-unsupported`; the Excellon writer writes them back.

- **The Excellon reader follows incremental coordinates and the repeat:** `G91`, `G90` and `ICI,ON`/`OFF` add or replace the position for holes, slots and route points, and `R<n>X<step>Y<step>` makes the n holes of the repeat (with a limit of 100000) instead of an error; the pattern offset `M02X..` stays an error so no hole is invented.

- **The Excellon reader reads the attributes of X2 and the notes of the CAD programs:** `; #@! TF.FileFunction,Plated,1,4,PTH` and the like are kept as attributes, the `Holesize` comments of Allegro give the plating, quantity and tolerance of each tool, `TYPE=PLATED` of Altium is read, `ExcellonFile::plating()` answers from them, and `ExcellonFile::dialect` says Altium, Allegro, EAGLE or KiCad (the detection now lives in `eh3d-parser-common` and the Gerber reader uses the same).

- **The Excellon reader has limits and reads a decimal comma:** `ExcellonLimits` bounds the holes, slots and route points, the tools, the attributes and the length of a repeat, and past one the reading stops with `limit-exceeded`; a tool diameter or coordinate written with a decimal comma is read as a point with `decimal-comma`.

- **The Gerber reader follows block apertures, step and repeat and the transforms of loaded apertures:** `%ABDnn*%` ... `%AB*%` is read as an aperture that holds its commands (nested to a limit), `%LM`, `%LR` and `%LS` are operations instead of an error, and the new `eh3d_parser_gerber::image::resolve` walks the file and returns the drawing in place: every copy of a step and repeat, every flash of a block with its content (as a group composed first), the transform of each flash, the arcs with their centre and the regions with their contours. A block that draws itself, or another that draws it, is left out with `block-aperture-cycle`. Tested in `tests/blocks_and_transforms.rs`.

- **The deprecated parameters of the whole image are read, not refused:** `IPNEG`, `OF`, `SF`, `MI`, `IR`, `AS` and `IN` are kept in `GerberFile::image` and applied by `image::resolve` (axes, mirror, scale, rotation, offset, in that order); a value that cannot be read is `image-parameter-invalid`. Incremental coordinates (`G91`, `FS... I`) are followed with a deprecation warning instead of an error, and `G90` goes back to absolute.

- **The aperture macros are evaluated in full:** `eh3d_parser_gerber::macros::evaluate` reads the primitives 1, 2, 4, 5, 6 (moire), 7 (thermal), 20, 21 and 22, the comments, the variables (`$3=$1x2`) and the arithmetic, gives them as data with their exposure, and lists what it could not read with its line; its limits are the ones of the reader (64 levels, 1024 characters, 4096 lines and primitives, outlines of 4096 corners).

- **The attributes of X2 and X3 are typed:** `eh3d_parser_gerber::attributes` gives `FileFunction`, `FilePolarity`, `Part`, the generation software, `AperFunction` (including the X3 component functions) and the object attributes (`.N`, `.P`, `.C`, `.CRot`, `.CMnt` and the like) as enumerations, keeping the unknown ones as `Other`; the attributes that KiCad writes as `G04 #@!` comments are read as attributes.

- **The program that wrote a file is recognised:** `eh3d_parser_gerber::dialect::detect` tells Altium, Allegro, EAGLE and KiCad from the header (`GerberFile::dialect`), and `layer_from_filename` gives the layer from the extension or the name by the conventions of those four programs (`.GTL`, `.cmp`/`.sol`, `-F_Cu.gbr`, `-NPTH.drl`, `silkscreen_top.art`).

- **The geometry of an arc is worked out in one place:** `eh3d_parser_gerber::arc::arc_geometry` gives the centre, radius and signed sweep in multi quadrant and in single quadrant mode (the centre chosen among the four signs), a full circle when start and end are the same point, and `flatten` gives its points within a tolerance; tested far from the origin, where precision used to be lost.

- **The reading has limits that stop it cleanly:** `ParseLimits` bounds the commands, apertures, macros, attributes, the nesting of block apertures and the copies of a step and repeat; past a limit the reading stops with `limit-exceeded` and returns what it has. A number written with a decimal comma (a file written by a computer set to a language that writes it so) is read as a point with the warning `decimal-comma`.

- **A normalised text of a reading for snapshot tests:** `eh3d_parser_gerber::snapshot::normalize` writes the dialect, units, format, apertures, macros, command counts, the drawing in place with its box and every diagnostic as plain text with every length as a whole number of millionths, so it is the same on every machine.

- **The Gerber writer writes block apertures and the layer transforms:** `%ABD..%` blocks are written after the apertures they use, `%LM`, `%LR` and `%LS` are written, and a file with a negative image or deprecated image parameters is refused with a named error instead of being written without them.

- **The notices of the readers in the eight languages:** `eh3d_parser_common::i18n` gives the headline of every diagnostic code in English, Spanish, German, French, Italian, Japanese, Chinese and Portuguese of Portugal, `localize` writes one notice as a line in a language and `Language::from_tag` takes `pt-PT`, `zh_CN` and the like; a test fails when a code has no headline in one of the eight languages, so a new code cannot be added without them.

## [0.1.1] - Quiet failures of the readers closed, repeats in Excellon refused and macros that can no longer overflow the stack

- **The README says the maturity of the manifest:** the badge and the Maturity row of the eight READMEs read functional, as the manifest does, and the check of the status lights now fails when they differ.
- **Three quiet failures of the readers and the writer are now said or closed:** a number mask in the Excellon header with no digits before the point or with more than eight digits on either side (hundreds of zeros made every coordinate zero) is reported as an invalid format and the default is kept, as for the format comment; the scene says "the hole of an aperture is not drawn" when a standard aperture has a hole, so a ring is no longer taken for an exact drawing; and the header of a G-code file turns `!`, `~`, `?`, control characters and every non-ASCII character of a name into an underscore, so a file name cannot send a real-time command to GRBL from inside a comment. Tested in the three crates.
- **An Excellon repeat is an error, not a false hole:** `R<n>X<step>` and `M02X<offset>` no longer make a single hole at the step; the line is reported as `geometry-command-unsupported` (Error) so that programs that filter by error do not take the file as complete.

- **An aperture macro with deep or huge expressions can no longer overflow the stack:** the arithmetic of a macro is read only up to 64 levels of signs and parentheses and 1024 characters, and at most 4096 lines of a macro are read at each flash; what goes past a limit is left out and said, as a primitive that cannot be read. Tested with nested parentheses, a run of signs, a 100000-character expression and a long one, and a reasonable nesting is still drawn.

- **Simulation of the drill files that reach the reader:** add `crates/eh3d-writer-excellon/tests/simulation.rs`, a twin of a drilling program that writes jobs from a seeded generator, and the damage a file can suffer on its way: cut short, text after the end, a tool that is not defined, bytes that are not UTF-8, another end of line and bytes flipped at random. Eight tests check that the reader never panics, says what is wrong with a stable code, keeps the holes it can trust and gives the same answer every time, and that writing the model again gives the same clean file. Nothing has been opened by a machine.

## [0.1.0] - Shared validation tools, a split CI and tests of the isolation of the CAM

- **The test counts and a picture of the test run in the README:** the eight READMEs now say 358 tests (109 on the pure CAM, after the tests of its isolation), the number a full `cargo test --workspace` gives, and show that run in `images/screens/core-libs-01-tests.png`.
- **The shared validation tools are updated:** the validator also runs the workflow and lessons checks of the suite with their latest rules, including a check to run before every push.
- **The CI validation checks the workflows and the lessons of past CI failures against a baseline:** `tools/workflow_hygiene.py` and `tools/lessons_lint.py` (copies of the shared tools) run in the validation, and only findings that are not in `tools/workflow_hygiene_baseline.json` and `tools/lessons_lint_baseline.json` fail it, so what exists today stays as it is and a new one is caught. `python tools/workflow_hygiene.py --root . --detail` and `python tools/lessons_lint.py --repo .` list the findings.
- **The validation of the CI is the reusable one of the documentation hub:** the job `validate` calls `validate.yml` of EH3D-DOCS (pinned by commit) and the check of the CHANGELOG is a job of its own.
- **The CI is split in two workflows:** the validation of the repository (manifest, documentation, pictures, tools) stays in `ci.yml` and the Rust jobs move to `rust.yml`, which does not run for a change that only touches the READMEs, the CHANGELOG or pictures, so a change of the documentation no longer builds the code on two systems, and they keep a cache of the build. The names of the jobs are the same.
- **Tests of the isolation of the CAM:** `crates/eh3d-cam/tests/isolate.rs` checks that every parameter out of range is refused, the reach of the passes, the closed paths of each pass, the labelling of pieces against a union-find on random grids of a fixed seed, the close places and the net of a point, and the back-and-forth lines of the removal of leftover copper (corners in any order, bad tools, overlaps and too many lines).

## [0.0.9] - One modal tracker of G-code, size limits in a file and more tests of the CAM

- **A pull request must say what it changes:** the validation runs `tools/changelog_pr_check.py` on a pull request (it fails when the CHANGELOG has no new line under [Unreleased]; the label `no-changelog` skips it), the same check as the other repositories of the suite.
- **Tests of the forced isolation of the CAM:** `crates/eh3d-cam/tests/forced.rs` checks the range of the minimum gap (between two cells and the finest tool), that one piece of copper has no gap to force, that a gap narrower than the tool but not than the minimum gets a path in the middle with its place and width, that a narrower one is listed and gets none and that a gap the tool fits in is left alone. Five tests for a module that had none.
- **Tests of the problem zones of the CAM:** `crates/eh3d-cam/tests/problems.rs` checks the rules and the cell that are refused with the name of the rule, that nothing is reported when both searches are off, that the copper left in a corner grows as the corner gets sharper and with the square of the radius, that a track between two pads that are near it is a problem and a lone track is not, the words of a problem, and the copper that is thin for a tolerance (from the thinnest, with the margin, pads only, and the refusals). Eight tests for a module that had none.
- **Tests of the clearing by lines and of the solder mask of the CAM:** `crates/eh3d-cam/tests/fill.rs` checks the lines that fill a contour (one tool apart, half a tool from the edge, back and forth, closer with an overlap, vertical ones, a contour inside another as a hole, clipped to the copper) and every refusal with its reason, and `crates/eh3d-cam/tests/mask.rs` checks the openings (the pads grown by the margin and the tracks covered, a mask layer grown or shrunk, the margin out of range) and the Gerber that is written (one aperture for the same size, shapes that cannot be written). Eleven tests for modules that had none (coverage 0 % in the CI).
- **The Rust toolchain is pinned:** `rust-toolchain.toml` fixes the version of Rust (the same one in every repository of the suite) with `rustfmt` and `clippy`, the workflows install that version and not `stable`, so a new release of Rust cannot turn the CI red by itself.
- **The CI keeps its actions up to date and does not pile up runs:** a `dependabot.yml` groups the updates of the GitHub Actions in one monthly request, a new push to a branch cancels the run of the older one that is still going, and the Rust jobs have a time limit, so a stuck job cannot hold a runner for hours.
- **Tests of the scope of the conflict tolerance of the CAM:** `crates/eh3d-cam/tests/tolerance.rs` checks the words of the scope and their names, what a pad is, that a gap narrower than the tool is a conflict for every scope when there is no tolerance, that a tolerance that lets the tool through clears it for all objects and, with the pads scope, only beside a pad and not between tracks, and that a gap wider than the tool is never one (the file of the module had no test: the coverage measured in the CI was 0 %). Five tests.
- **Tests of the design rule check of the CAM:** `crates/eh3d-cam/tests/drc.rs` checks that rules outside their range and a cell too coarse are refused with the name of the rule, that a wide track alone breaks nothing, that two tracks closer than the clearance are reported near the gap, that a gap that meets the rule but not the tool is told for the tool only, that copper narrower than the width rule is reported and that the ring round a hole, a hole off the copper and a hole with no diameter are handled as asked (the module had no test: the coverage measured in the CI was 0 %). Five tests.
- **A seeded test of the modal tracker:** two thousand programs made from a fixed seed (units, distance, plane, work systems, feed modes, spindle, coolant, feeds, speeds, comments and moves) check that what `ModalState::restore_lines` gives back, read again, puts the same state in force, and that without the outputs no line starts a spindle or a coolant.
- **The modal codes of a program have one tracker:** `eh3d_parser_gcode::ModalState` keeps the unit, the distance mode, the plane, the work coordinate system, the feed mode, the feed, the spindle with its speed and the coolant that are in force (`apply_words`, `apply_block`) and gives them back as lines to take a program up again from the middle (`restore_lines`, with the spindle and the coolant only when asked). It is the tracker that EH3D-SERVER had of its own; two tests check the groups and the lines given back.
- **The plan to have one reader of Gerber and Excellon is closed: both pairs of readers stay:** `docs/UNIFICATION.md` now says that the decision is to keep the readers of this repository and those of the Bungard formats crate of EH3D-COMMON, with no dependency between them in the product, and to keep them in agreement with the two differential tests; the eight READMEs say so.
- **A test compares the Gerber reader with the one of the Bungard formats on the outline of a board:** `crates/eh3d-parser-gerber/tests/differential.rs` reads the outlines of the golden corpus with both readers and checks that every end of a line or an arc read here lies inside the box of the path the other reader makes (an arc may bulge past its ends, so the box of the other may be bigger, never smaller), the second step of the plan to have one reader.
- **A table of lines of G-code that the server and the readers of the suite must read the same:** the words of six lines (letters in either case, comments in parentheses and after a semicolon, words stuck together, negative and decimal numbers) are checked here and in EH3D-CORE-LIBS against the same expected words, so while the two readers are not one a change that makes them disagree fails where it was made.
- **A test compares the Excellon reader with the one of the Bungard formats on the same files:** `crates/eh3d-parser-excellon/tests/differential.rs` reads the plain drill files of the golden corpus with both readers and checks that they find the same number of holes with the same tools in the same order, and lists how far apart the positions are (the first step of the plan to have one reader). It takes `eh3d-bungard-formats` of EH3D-COMMON as a development dependency, so the CI checks that sibling out next to this repository.
- **The size limits of the text are in a configuration file, with the lines and a warning:** `eh3d_parser_common::TextLimits` reads `crates/eh3d-parser-common/input_limits.cfg` (a hard and a warning limit for the bytes and for the lines; the hard limit of the bytes is the one the readers already had) and `check` says whether a text is inside, big (`SizeVerdict::Warn`, to be said to the person) or refused (`TextLimitError`, with the number that went past). A program may carry its own copy and read it with `TextLimits::from_config`, which refuses a bad file with its line. Three tests check the shipped values, the three verdicts and the refusals of a bad configuration.
- **The validator checks the file tree:** `tools/ci_validate.py` (tools 5) runs the check of the tree of files of the eight READMEs and of the Repository Structure picture against `docs/structure.json` and the files of the repository, so the validation on its own tells when the tree went stale; `tools/make_structure.py` (tools 3) gives it as `run_in_ci`.

## [0.0.8] - Coordinate offsets of G92, G28, G30, G53 and G54 to G59, a default format for Excellon files and the grid overflow fix

- **A drill file without a declared format can be read with a format of the caller:** `parse_with_format` and `parse_bytes_with_format` take an `ExcellonDefaults` (`default_format`, `default_zeros`, `default_units`, all optional) that is used only when the file does not declare the same thing, so a program no longer has to write a `FILE_FORMAT` comment into the text and shift its line numbers. What the file declares wins, an empty `ExcellonDefaults` reads as `parse`, and a format out of range is ignored with the new warning `defaults-invalid`. `parse`, `parse_bytes` and `parse_with_units` are unchanged.
- **`G92`, `G28`, `G30`, `G53` and `G54`..`G59` can be followed:** `interpret_coordinates` applies the `G92` offset (and `G92.1`, `G92.2`, `G92.3`) to the positions that follow, sends `G28` and `G30` to reference positions given in `CoordinateOptions` through the optional point of the block, reads `G53` as machine coordinates for its own move and gives each `G54`..`G59` the origin of the configuration; the result exposes the active offsets, and four new diagnostic codes (`reference-position-unset`, `g53-motion-unsupported`, `g92-axes-missing`, `offset-out-of-range`) tell what could not be followed. `interpret` and `interpret_with` are unchanged, and a program that uses none of these commands gives the same trace.
- **The origin the G-code reader assumes is written down:** the position before the first move is X0 Y0 Z0, and the codes that move the origin are told, not followed.
- **A grid that no count can hold no longer overflows:** the memory of a grid just under the largest count is saturated instead of wrapping, and a board of 1e15 mm at the finest cell is refused with a message.

## [0.0.7] - Laser mode, one way to write a number and the header of a G-code file, units given by the caller and a warning for a grid too coarse

- **A hole of an undefined tool is not kept:** the Excellon reader reports the tool and no longer keeps the hole with a diameter of 0.
- **The units of a drill file can be given:** `parse_with_units` reads a file with the units the caller gives (the notices about missing or suspect units go, a file that says other units gets `units-forced`).
- **The laser mode of GRBL can be read:** `interpret_with` with `s0_is_off` reads `M3` or `M4` with `S0` as the laser being off.
- **One way to write a number and a header:** the `emit` module of the G-code crate writes numbers (a value that is not finite is an error, no `-0`), the SHA-256 of a file and the standard header of a G-code file, with the units as a parameter.
- **A grid too coarse for the tool is told:** `resolution_warning` warns when the cell is larger than a quarter of the tool, and the documentation says that the paths follow the copper with a noise of up to half a cell.
- **A scene says that it is incomplete:** `Scene::is_lossy` is true when something of the file was left out.
- **Brand:** Add the application icon and the logos of the program.

## [0.0.6] - Readers accept the largest size limit without overflowing

- **A size limit of the largest possible value no longer overflows:** `read_file_limited` adds one to the limit with a saturating sum, so the caller can pass `usize::MAX` to mean "no limit" without a panic; a test reads a file under that limit.

## [0.0.5] - Macro apertures, arcs by tolerance, bounded readers, strict G-code planes and arcs, and the Gerber and Excellon writers

- **Shared checks updated:** the validator also compares the badge and the Version row of the README with the manifest, fails when one of its checks cannot run, and the CHANGELOG step of the workflow reads the base branch from the environment.
- Add the `eh3d-writer-gerber` crate: a deterministic Gerber X2 writer for the data the Gerber reader gives (apertures, macros, regions, arcs, polarity, step and repeat, file attributes). The same content always gives the same bytes, nothing reads the clock, and a number that does not fit the coordinate format is an error.
- Add the `eh3d-writer-excellon` crate: a deterministic Excellon writer for tools, holes, slots and routes, with coordinates written with a decimal point or in a fixed format with leading or trailing zeros left out.
- Test both writers by writing and reading back with the readers, byte-identical second rounds and generated drawings and drill files.
- **`decode_coordinate("-0")` is plain zero:** a negative zero coordinate no longer comes back as `-0.0`.
- **More tests:** the fiducial fits, the order of the cuts, the lighter paths and the layout of a board (turning, mirroring, panels and alignment holes) in the CAM; the zero suppression, the limits of numbers and the encoding of a file in the shared rules; signs, arcs, polarity and line ends in the Gerber reader; decimals and units in the Excellon reader; comments and line cuts in the G-code reader; the distance transform against a slow exact answer; and the boxes and swept rectangles of the shapes. A star in the comment of a Marlin line is no longer taken for a checksum.
- **Macro apertures are drawn:** the shapes of an aperture macro (circles, vector and center lines, outlines and regular polygons, with variables, arithmetic and rotation) are drawn where the aperture is flashed, so the rounded pads that KiCad writes with a macro are no longer missing; a primitive that clears or has no drawing is still said in the notes.
- **Arcs follow a tolerance:** an arc is cut in as many segments as keep it within 0.005 mm of the true arc (it was always 32), so a large circle is no longer up to 0.1 mm inside; `SceneOptions` and `arc_points_with` set another tolerance.
- **`LR`, `LM` and `LS` are errors when they change the drawing:** a turn, a mirror or a scale of the apertures that was only a warning now gives `geometry-command-unsupported` (the values that change nothing stay a warning), and so does `AB`.
- **The Gerber reader is linear on a file full of draws with no start point:** the last point is kept instead of being searched for in all the commands, and a file keeps at most 100000 diagnostics (`too-many-diagnostics` says the rest were dropped).
- **A file above the limit is refused before it is read:** `read_file_limited` checks the size on disk and reads at most one byte more than the limit.
- **Faster CAM checks:** the pieces that come close are found in one pass over the grid, and a long diagonal track is drawn row by row; a board size out of range is refused instead of wrapping.
- **The direction of a path between two pieces of copper** is decided by all its edges and not by the longest one, and a path with no nearer side is left as it is.
- **Arcs in the wrong plane or with a wrong centre are errors:** after `G18` or `G19` an arc gives `plane-unsupported` as an error and is a line, and an arc given by `I`/`J` whose centre is not as far from its end as from its start gives `arc-radius-mismatch`.
- **Marlin commands with text are not errors:** `M117`, `M118`, `M23`, `M28`, `M29`, `M32`, `M550` and `M551` keep their text as the comment of one line instead of an error for each letter.
- **Every reader is bounded in memory:** the G-code reader keeps at most 5000000 blocks and 100000 diagnostics (`parse_with_limits` sets others), and the Gerber reader reads the text by bytes without copying it into a list of characters.
- **The grid of the CAM tells its memory:** `estimate` gives the cells and the memory (21 bytes a cell) of a layer before the grid is made, the default limit is 30 million cells (it was 60 million) and `new_with_limit` / `from_scene_with_limit` take the limit of the caller.
- **A drill file in inches with no header is noticed:** a file with no units whose holes span less than 5 units gives `units-suspect`, and a hole with a tool that was never defined is said in the notes of the scene.
- **A line with only `%` is not a complaint:** the mark that starts and ends a program in Mach3 and PlanetCNC is read without a warning (a `%` inside a line still is one).
- **The workflows are hardened:** every action is pinned by its commit with its version in a comment, and the checkouts keep no credentials.

## [0.0.4] - Raster, geometry and CAM crates

- **A pure CAM crate:** `eh3d-cam` holds the copper on a grid, the isolation, forced and fill passes, the checks for gaps, tolerance and design rules, the order and the shortening of paths, fiducial alignment, board transforms, solder mask openings and old-style Gerber, so the CAM programs of the suite share one copy; the unit tests of old-style Gerber moved with it and its own tests cover the grid, the helpers and the direction of a path.
- **A geometry crate:** `eh3d-geometry` holds the shapes of a layer (`Scene`, `Shape`, `Bounds`) and the conversion of Gerber and Excellon files into them, so the viewer and the CAM programs share one copy; its own tests cover the bounds, the conversion, the notes, the swept rectangle and the arcs.
- **A raster geometry crate:** `eh3d-raster` holds the units of length (`8mil`, `0.01in`), the exact Euclidean distance transform of a grid and the contour lines of that distance, so the programs of the suite that cut copper share one copy; its own tests cover units, the distance, the contour and the orientation of a path.
- **The CI builds the repositories that depend on this one:** a `consumers` job reads which repositories name this one in `depends_on` of their manifest and runs `cargo check --all-targets` on each with the change in place of the sibling, so a break reaches the author before the merge.

## [0.0.3] - A common crate with stable diagnostic codes, one rule for files without units and a corpus of synthetic files

- **A common crate for the three readers:** `eh3d-parser-common` (internal) holds `Severity`, `Diagnostic`, `Units`, the decoding of coordinates and the parsing of numbers that were written three times; the readers re-export them, so no program that depends on them changes.
- **Stable codes in the diagnostics:** every `Diagnostic` has a `code` (`units-missing`, `number-too-large`, `unknown-g-code`...) so a program can filter by kind instead of by text; the texts are the same and `docs/DIAGNOSTICS.md` lists the codes. A test fails when the table and the code differ. A `Diagnostic` written as a struct literal now needs the `code` field (use `Diagnostic::new`).
- **One rule for files without units:** Gerber and Excellon read them in millimetres and say so with a `units-missing` warning; `effective_units()` gives the unit that was used. The rule and the open decision about inches in old Excellon files are in `docs/DIAGNOSTICS.md`.
- **Numbers have a limit:** a number above 1e15 is refused in the three readers (`number-too-large`), also in G-code.
- **`parse_bytes` in the three readers:** it reads a file from its bytes with a size limit (256 MiB, or your own with `parse_bytes_with`), takes UTF-8 with or without a byte order mark and reads other text as Latin-1 with an `input-not-utf8` warning.
- **A corpus of synthetic files:** `tests/golden/` holds 21 small Gerber, Excellon and G-code files (inches and millimetres, 2.4 and 4.6 formats, `LZ`/`TZ`, slots, routes, arcs, canned cycles, CRLF and LF, Latin-1 text, damaged files), each with the summary every reader must give. `EH3D_REGENERATE=1 cargo test` rewrites the summaries so the change shows in the diff, and every file is also damaged in thousands of ways by the mutation test.
- **No more cuts in the middle of a character:** the three readers no longer slice text by byte index where a non-ASCII character could sit (tool definitions and slots in Excellon, format and aperture commands in Gerber, block-delete lines and long lines in G-code), and `clippy::string_slice` now warns in every crate, so the CI refuses a new one.
- **Mutation tests for the three readers:** a helper without dependencies takes a valid file and builds damaged variants (é, € and an emoji inserted at every position, one character or byte removed, a line repeated, the file cut at every character, extra digits and enormous numbers) and checks that no variant makes a reader panic or loop. 3 new tests, 51 in total.
- **The README says what is true:** the number of tests is the one that runs (51: 16 on Gerber, 13 on Excellon and 22 on G-code) and it names the four programs of the suite that already use the readers.

## [0.0.2] - The README in the universal layout and its check in the CI

- **README in the universal layout, in eight languages:** the README has the same sections in the same order as the other repositories of the family (status, overview, architecture, features, security, interfaces, configuration, quick start, testing, structure, roadmap and known limits), with figures taken from the code and from the tests that were run. The Architecture and Repository Structure pictures are drawn from `docs/architecture.json` and `docs/structure.json` by `tools/make_architecture.py` and `tools/make_structure.py`, and the CI checks that they match.
- **The layout of the README is checked in the CI:** the validator runs `tools/universal_readme_check.py` and lists, as a warning, what differs from the universal layout of the README.

## [0.0.1] - Readers for Gerber, Excellon and G-code

- **Gerber (RS-274X) reader** (`eh3d-parser-gerber`): units, the coordinate format with its zero suppression, apertures and macros, regions and the drawing commands. A coordinate wider than its format is refused instead of guessed.
- **Excellon reader** (`eh3d-parser-excellon`): tools, drill hits, slots (`G85`) and simple routes, in millimetres or inches, with leading or trailing zero suppression.
- **G-code reader and modal interpreter** (`eh3d-parser-gcode`): words, comments, line numbers and Marlin checksums; the modal state (units, distance mode, feed, spindle, tool) and every motion in absolute millimetres, arcs included, with the length of the cut and the bounding box. Cutter compensation and canned cycles are reported as unsupported.
- **Diagnostics instead of failures:** each reader returns lines with a severity and the number of the line, and goes on reading; none of them panics on any input.
- 42 tests, `cargo clippy -D warnings` and `cargo fmt --check` in CI on Linux and Windows, and a repository check of the manifest, the versions, the changelog and the eight README files.
