# What each reader promises

All four readers (`eh3d-parser-gerber`, `eh3d-parser-excellon`, `eh3d-parser-gcode`, `eh3d-parser-hpgl`) share the same rules.

## The rules

* **No panic.** Any text, however damaged, comes back as a result. The tests feed them empty files, binary garbage, huge numbers, unterminated comments and lines of thousands of characters.
* **No guess.** A value that does not fit its declared format is refused (`diagnostic`), not rounded or truncated into something that looks right.
* **Diagnostics.** Each problem is a `Diagnostic { line, severity, code, message }`: `Info` (worth knowing), `Warning` (probably still right) or `Error` (something was lost). `is_clean()` is true when there is no `Error`. The `code` is a stable identifier of the kind of notice (see [DIAGNOSTICS.md](DIAGNOSTICS.md)): filter on it, not on the text.
* **Shared code.** `Severity`, `Diagnostic`, `Units`, the decoding of coordinates and the limits on numbers live in the internal crate `eh3d-parser-common`; the readers re-export them, so a program only depends on the reader it uses.
* **Files.** `read_file_limited` refuses a file above the limit by its size on disk, before it is read into memory.
* **Bytes.** `parse_bytes` reads a file from its bytes with a size limit (256 MiB by default) and reads text that is not UTF-8 as Latin-1, with an `input-not-utf8` warning.
* **Units.** A Gerber file that declares no unit (`MO`, `G70` or `G71`) is rejected with a `units-undeclared` error. An Excellon file that declares none is read in millimetres, with a `units-missing` warning.
* **Bounded.** The G-code reader cuts a line at 512 characters and says so. A number above 1e15 is refused with `number-too-large`. A program keeps at most 5000000 blocks (`program-too-long`) and every reader at most 100000 diagnostics (`too-many-diagnostics`); `parse_with_limits` sets other limits.

## Gerber (RS-274X)

Units, the coordinate format (integer and decimal digits, leading or trailing zero suppression, absolute or incremental coordinates), apertures (circle, rectangle, obround, polygon, macro and block), regions with arcs in single and multi quadrant mode, step and repeat, the polarity, the mirror, turn and scale of the loaded apertures (`LM`, `LR`, `LS`), the deprecated parameters of the whole image (`IP`, `OF`, `SF`, `MI`, `IR`, `AS`, `IN`), the attributes of X2 and X3 (also those that KiCad writes as `G04 #@!` comments) and the drawing commands. A coordinate with more digits than its format allows is an error, and so are two different units, a second `FS` that differs, characters before the first letter of a block and a word written twice in a block; commands after `M02` are read and told. A number written with a decimal comma is read as a point with a warning. The reader keeps at most 100000 diagnostics per file and stops at the limits of `ParseLimits` (commands, apertures, macros, attributes, nesting of blocks, copies of a repeat).

`image::resolve` puts the file in place (blocks expanded, repeats made, transforms applied, arcs worked out, regions as contours), `macros::evaluate` evaluates a macro (the primitives 1, 2, 4, 5, 6, 7, 20, 21 and 22, variables and arithmetic), `attributes` types the attributes, `dialect::detect` recognises Altium, Allegro, EAGLE and KiCad, and `snapshot::normalize` writes the text the corpus compares. The list of what a program can rely on is in [API.md](API.md).

## Excellon

Tools with diameter, feed and speed; drill hits; slots with `G85`; routes (`M15`, `G00`, `G01`, `M16`) with arcs (`G02`/`G03` with the radius `A` or the offsets `I`/`J`); the repeat `R<n>X<step>Y<step>`; incremental coordinates (`G91`, `ICI,ON`); metric or inch; `TZ` (leading zeros suppressed) or `LZ` (trailing zeros suppressed); coordinates with a decimal point are read as they are, and so are those with a decimal comma (with a warning). `FILE_FORMAT=i:d` comments are honoured, the attributes of X2 written as `; #@! TF...` comments are kept, the `Holesize` comments of Allegro and `TYPE=PLATED` of Altium give the plating (`ExcellonFile::plating()`), and `ExcellonLimits` bounds the work.

`M16` and `M17` end a route and `G05` returns to drilling; a hole after a route with no `G05` is read and told (`drill-mode-assumed`). Canned circles, slots, patterns and text (`G32`, `G33`, `G82` to `G84`, `G87`, `M97`, `M98`) make no hole and are errors, and so are cutter compensation (`G41`, `G42`), swapped or mirrored axes (`M70`, `M80`, `M90`) and `M14`. What is supposed is told: integer coordinates of a file with no format or no zero suppression give the warnings `format-assumed` and `zeros-assumed`, and `ExcellonFile::refuse_assumptions` turns them into errors ([DIAGNOSTICS.md](DIAGNOSTICS.md)). A zero set (`G92`, `G93`) and the position on the end line are never holes; a coordinate left inside an unclosed header, a slot without its end, characters before the first letter of a line, a word written twice and two different units are errors.

A file that does not declare its format can be read with the assumptions of the caller: `parse_with_format(text, &ExcellonDefaults { default_format: Some((2, 4)), default_zeros: Some(ZeroSuppression::Leading), default_units: Some(Units::Inches) })` (`parse_bytes_with_format` takes bytes). Every field is optional and `ExcellonDefaults::default()` reads exactly as `parse`. What the file declares always wins (the `FILE_FORMAT` comment, `INCH,TZ,00.0000`, `METRIC`, `M71`, `M72`), the lines of the diagnostics are those of the text, and when the units come from the defaults there is no `units-missing` or `units-suspect` notice. A default format outside 1 to 8 integer digits and 0 to 8 decimal digits is ignored with the warning `defaults-invalid` at line 1 (`ExcellonDefaults::is_valid` tells it beforehand).

## G-code

Dialects: GRBL, Marlin (line numbers and checksums, verified; `M117`, `M118`, `M23` and the like with text are kept as one line) and PlanetCNC. `interpret` walks the program the way a controller does: `G20`/`G21`, `G90`/`G91`, `G90.1`/`G91.1`, `G0`..`G3` (arcs with `I`/`J` or `R`), `F`, `S`, `T`, `M3`/`M4`/`M5`, `M2`/`M30`. Every motion comes out in absolute millimetres, with the feed in millimetres per minute.

What a controller would run differently from what was read is an error, so that a program checked with this reader is not called clean by mistake. With the GRBL dialect spaces and comments count for nothing (`S1 000` is `S1000`) and a `$` line is read as the controller reads it: only the questions (`$`, `$$`, `$#`, `$G`, `$I`, `$N`) are a note. In every dialect a character left out of the code, a line cut with code past the limit, blocks after `M2`/`M30`, `G93`/`G95`, an unknown `G` code with axis words, a word written twice, two codes of one group and a checksum that is not a number are errors. A character that GRBL obeys at once inside a comment (`!`, `~`, `?`, control characters) is a warning. Accented letters and the other characters outside ASCII are taken in a comment and refused outside it; a program that sends lines to a controller has to drop or clean the comments, because GRBL takes some bytes of such letters as commands. A lone carriage return ends a line.

## Coordinate offsets (opt in)

`interpret_coordinates(&program, &InterpretOptions, &CoordinateOptions)` walks a program like `interpret_with` and also follows the commands that move the origin. A program that uses none of them gives the same trace as `interpret_with`; `interpret` and `interpret_with` themselves are unchanged. The positions of the trace are machine coordinates in millimetres, and the machine starts at X0 Y0 Z0.

* `G92` makes the work position of the axes written the value given, without moving (the offset is recomputed, not added up); `G92.1` cancels it, `G92.2` suspends it and `G92.3` applies it again. The result has `state.offset` (what is added to a work coordinate), `state.g92_offset` and `state.g92_active`.
* `G54`..`G59` select a work coordinate system whose origin is `CoordinateOptions::work_offsets` (all zero by default); `state.work_system` and `state.work_offset` say which one is active.
* `G53` makes the move of its own block (`G0` or `G1`) in machine coordinates, absolute, with no offset; with an arc it is the error `g53-motion-unsupported` and the block moves nothing.
* `G28` and `G30` go through the point of the block (not in Marlin, where the axes only name what goes home) and then to `reference_g28` / `reference_g30` with rapids, all axes when none is written. Nothing is invented: when the position is not configured the block moves nothing and is told with `reference-position-unset`.
* A `G92` offset larger than `max_offset_mm` (100000 by default) is refused with `offset-out-of-range`; `G92` with no axis word is `g92-axes-missing`.
* Every value (reference positions, work origins, the limit) belongs in the machine configuration of the program that calls the reader; none is in this crate.

## Canned drilling cycles (opt in)

`interpret_with_cycles(&program, &InterpretOptions, &CycleOptions)` walks a program like `interpret_with` and also follows `G81`, `G82` and `G83` as the moves they stand for. Without it every canned cycle is an error and the block moves nothing, as before. The rule is the one of a drilling cycle of a CNC controller, in the XY plane and with absolute distances:

* A block with an axis word while a cycle is in force is one hole at its `X` and `Y` (the axis that is not written stays). The tool goes up to the retract plane `R` if it is below it, goes across at the height it had (or at `R`, whichever is higher), goes down to `R` with a rapid, feeds down to `Z`, and comes back up with a rapid: to the height it had before the cycle with `G98` (the default), to `R` with `G99`. A cycle ends with `G80` or any other motion code.
* `R`, `Z` and `Q` stay in force for the next hole. `G82` is `G81` (a dwell moves nothing and is not part of the trace). `G83` feeds down `Q` at a time, goes up to `R` with a rapid after each peck and comes back down with a rapid to `CycleOptions::clearance_mm` above the depth it had reached (zero by default); a `Q` that would take more than `CycleOptions::max_pecks` (1000) pecks is refused.
* A cycle with no `R` or no `Z`, or a `G83` with no `Q` above zero, is `cycle-parameter-missing`; a depth that is not below `R`, a cycle in incremental distance mode (`G91`) or outside the XY plane and a `G83` with too many pecks are `cycle-parameter-invalid` (or `plane-unsupported`); the block moves nothing.
* The values (`clearance_mm`, `max_pecks`) belong in the machine configuration of the program that calls the reader. The rule was written from the description of the cycles by the controllers, and the traces are compared only with the ones worked out by hand in `tests/canned.rs`; nothing was run on a machine.

`interpret_with_more_cycles(&program, &InterpretOptions, &CycleOptions, &MoreCycles)` also follows `G73`, `G84`, `G85`, `G86` and `G89`, by the description of the cycles that the RS274/NGC interpreter of NIST and the documentation of LinuxCNC give. No other function changes: for them these codes are still not followed.

* `G73` feeds down `Q` at a time and after each peck comes back up only `MoreCycles::chip_break_mm` (0.5 by default; it is a setting of the controller, to be taken from the machine configuration).
* `G84`, `G85` and `G89` feed down, feed back up to `R` and then go up to the return height with a rapid. The spindle turning backwards in a `G84` and the dwell of a `G89` are not part of a trace.
* `G86` feeds down and comes up with a rapid with the spindle off.
* `G87` and `G88` need a move by hand or an oriented spindle: they are errors, move nothing and end the cycle in force, so that a later line with only `X` and `Y` moves nothing either.

The dialect of Marlin takes the `I` with no number of `M3 I`, `M4 I` and `M5 I` (the inline power mode of a laser) as a flag: it gives no word and no notice.

## Cutter radius compensation (opt in)

`interpret_compensated(&program, &InterpretOptions, &ToolTable)` walks a program like `interpret_with` and also follows `G41` (the tool left of the way of the cut), `G42` (right) and `G40`: the segments are those of the centre of the tool in the XY plane. `ToolTable::set_radius(d, mm)` or `set_diameter(d, mm)` fills the table that the `D` word of the `G41`/`G42` block names; the values are millimetres whatever the units of the program, and they belong in the machine configuration of the caller.

* The first move in XY from `G41`/`G42` on is the lead-in, the first one from `G40` on the lead-out: both straight and at least as long as the radius. The lead-in ends, and the lead-out starts, beside the end of the path it joins (perpendicular to it).
* An outside corner gets an arc of the radius around the corner; at an inside corner both moves are cut where their offsets cross. A move along Z alone is made where the tool is.
* The result is `Err` with the diagnostics, and no path at all, when a program that uses compensation cannot be followed as a whole: no `D` or an unknown one (`cutter-compensation-tool`), a tool too large for an inside corner or an arc, a path that turns back, a missing or short lead, no `G40`, `G92`, `G53`, a change of work system or of tool while it is in force (`cutter-compensation-invalid`), any other error of the program, or a position that is not tracked.
* Only neighbouring moves are checked: a part of the program that comes closer to another part than the radius is not found. No controller was compared; the traces are those worked out by hand in `tests/compensation.rs`, and controllers differ in how they lead in.

## Post-processors (`eh3d-post`)

`post(&toolpath, &rules)` writes a `Toolpath` (millimetres and millimetres per minute: comments, rapids, lines, arcs in the XY plane, waits, spindle and tool changes) as `PostRules` say. The rules are a text of `key = value` lines (`PostRules::parse`): `name` and `max_line_length` are required; `comment` (`semicolon`, `parentheses`, `none`), `arcs` (`ij`, `lines`), `arc_tolerance_mm`, `dwell_unit` (`s`, `ms`), `preamble` and `postamble` (one line each, repeatable), `spindle_cw` and `spindle_ccw` (`{speed}`), `spindle_off` and `tool_change` (`{tool}`). There is no script and no other placeholder. `GRBL_RULES`, `LINUXCNC_RULES` and `MARLIN_RULES` are the built-in families (GRBL and Marlin have no tool change; Marlin takes the arcs as lines and the wait in milliseconds). An arc shorter than the three decimals of the program is written as a line, never as a whole circle. `v_bit_width(tip, angle, depth)` gives the width of the cut of a V bit. No controller was run.

## What is not done

* `G41`/`G42` outside `interpret_compensated`, and the canned cycles other than `G81`, `G82` and `G83` (and these three without `interpret_with_cycles`; `G73`, `G84`, `G85`, `G86` and `G89` without `interpret_with_more_cycles`) are errors, and the block moves nothing.
* Tool length offsets and probing cycles are read but their effect on the position is not tracked.
* The position before the first move is taken as X0 Y0 Z0 of the work coordinate system the program uses; the reader cannot know where the machine really is, so a table limit is only as good as that assumption. `G92`, `G28`, `G30`, `G53`, `G10` and the probing cycles leave the position as it was and are told with the warning `position-untracked`. `G55`..`G59`, `G92.1` and `G92.2` move the origin without a move of their own: the positions after them are read as written and each word is told once with the warning `origin-changed` (`G54`, the system in force from the start, is not). `interpret_coordinates` (next section) follows all of these instead.
* Planes other than XY for arcs (`G18` and `G19` are an error and the arc is drawn as a line).
* The pattern offset of Excellon (`M02X..`) and a drill file without a header whose format has to be guessed are not read: the first is an error so that no hole is invented, the second is read with the format of the caller (`ExcellonDefaults`).
* None of this has been tried on a collection of real production files, and nothing here decides whether a program is safe to run on a machine.

## Filling closed shapes (`eh3d-geometry`)

`fill::straight_fill(rings, &StraightFill)` gives the straight cuts, from left to right and from the lowest line up, that clear the inside of closed shapes with a tool: a shape inside another one is left standing and the centre of the tool is never closer to an outline than its radius. `whole_units` puts the lines and the ends on whole units, for a machine that only knows those. It was written from the fill that two programs of the suite carry each (the machine program and the CNC program); they still use their own, and the two were not run against this one.

## HP-GL and Bungard plots (`eh3d-parser-hpgl`)

`parse(text)` (and `parse_with(text, chords_per_circle, &ParseLimits)`, `parse_bytes(bytes)`) reads a plot into a `Plot`: `paths` (each with its pen and its points in whole plotter units, 0.025 mm, origin at the lower left corner), `ignored` (how many commands it does not follow and draw nothing) and `diagnostics`.

* **Read**: `IN`, `DF`, `SP`, `PU`, `PD`, `PA`, `PR`, the arcs and the circles (`AA`, `AR`, `CI`, cut into chords: 72 to a circle by default, or the number the machine configuration asks for) and the scaling of user units (`SC` laid on the two points of `IP`). `PA` and `PR` set how the coordinates of the following `PU` and `PD` are read, until the other one, `IN` or `DF`.
* **Where a command ends**: at a `;`, or where the next one starts. A line break is a blank, so a command may go on over several lines; only a line that starts with the two letters of a command ends the one before without a `;`. Numbers that belong to no command are an error (`hpgl-geometry-unfollowed`), with their line.
* **Told, with the line**: `hpgl-number-invalid` (at a field that is not a number the rest of the command is left out; a pen outside 0 to 255), `hpgl-coordinates-odd` (the last coordinate has no pair and is left out), `hpgl-geometry-unfollowed` (a command that changes what is cut, such as a rotation, a rectangle, a polygon, a window or a character, is not followed: an `RO`, `IW`, `IR` or `CT` with no argument only puts things back and is not told) and `hpgl-scaling-misread` (an `SC` or `IP` without its four values, or user units drawn with no `IP` to lay them on).
* **Bounded**: `ParseLimits` holds the most points (20 million), the most diagnostics (100000) and the longest reading (`max_ms`, 10 seconds); past a limit the rest is not read and `limit-exceeded` says so. An arc or a circle is cut into at most 720 chords whatever the file asks.
* **Compared**: `tests/differential.rs` reads the same plots, fixed and from a generator with a fixed seed, with the reader of EH3D-COMMON that ROUTEPRO and BUNGARD-GUI use, and checks that the paths, the pens, the commands left out and the problems told (line and kind) are the same. Fields that are not numbers, dots, negative radii and relative moves in fractions or user units differ on purpose. A number such as `inf` or `1e999` is one difference: that reader takes it as the largest whole number and this one tells it as not a number. Commands that go on over several lines are not part of the comparison. ROUTEPRO, BUNGARD-GUI (through ROUTEPRO) and ISOCAM read plots with this reader and no longer with that one.
* Not done: the commands that change what is cut (see above), a plot in the 7475A binary encoding, and any proof that a plotter or a routing machine draws what is read; nothing here has run on a machine.

## The modal codes of a program

`eh3d_parser_gcode::ModalState` is the one tracker of the codes that stay in force (the unit, the distance mode, the plane, the work coordinate system, the feed mode, the feed, the spindle with its speed and the coolant), and the one that gives them back as lines to take a program up again from the middle. EH3D-SERVER uses it for that. The other programs of the suite do not need a second tracker: EH3D-CAM-DEBUGGER reads the position and the offsets with `interpret` and `interpret_coordinates` of this crate, and EH3D-AUTOLEVEL does not follow modes at all, because it refuses what it cannot rewrite (relative distances, inches and arcs) with the number of the line. A program that is not in this workspace (the machine program on the controller) keeps its own and is not part of the suite.

## 3D models of components (`eh3d-model3d`)

`read_model(bytes, &Limits)` reads a VRML 2.0 or a STEP file, told apart by its first bytes (`detect`), into a `Model`: parts of one colour each, with their corners in whole nanometres and their triangles, and the notes of what was left out or cannot be promised. `read_vrml` and `read_step` read one format.

* **VRML 2.0** (written from ISO/IEC 14772-1): `Transform`, the grouping nodes, `Switch`, `LOD` (first level), `DEF`/`USE`, `Shape` with the diffuse colour of its `Material`, `IndexedFaceSet` (colours of faces; colours of corners are reduced to one for each face, told with a note), `Box`, `Cylinder`, `Cone`, `Sphere`. Textures, extrusions, elevation grids, lines, points, texts, inline files and prototypes are not read and are named in the notes. `Limits::vrml_unit_nm` is 2.54 mm by default (the footprint libraries write tenths of an inch; the specification says metres).
* **STEP**: the solids of a boundary representation, each part of an assembly in every place the file gives it, with the colours of solids and faces. The geometry is the STEP reader of EH3D-PHOENIX-CAD. A shape it does not take refuses the whole file with the entity named.
* **Refusals**: `model3d-not-recognised`, `model3d-invalid`, `model3d-limit`, `model3d-empty`.
* **Limits** (`Limits`, all with a default): bytes (16 MiB), triangles (200000), STEP entities and faces, VRML nodes (and how often they are used again), numbers, nesting depth (never above 128), corners of a face, coloured parts.
* Tested only with files written for the tests; no model of a library or of a CAD program has been compared with what that program shows.
