# Diagnostic codes and the units policy

Every [`Diagnostic`] has a `line`, a `severity`, a `message` (English text, free to improve) and a `code`: a short, stable identifier of the kind of notice. A program that wants to react to one kind of notice (hide a deprecation, stop on a missing unit) compares the **code**, not the text and not the severity. A code is never renamed or reused; a new kind of notice gets a new code.

The codes are the constants of `eh3d_parser_common::codes` (re-exported by the three readers as `codes`). The test `docs_list_every_code` fails when this table and the constants differ.

## The codes

| Code | Readers | Severity | Meaning |
|---|---|---|---|
| `units-missing` | Excellon | Warning | The file does not declare its units; millimetres are assumed (see below). |
| `units-undeclared` | Gerber | Error | The file declares no unit (`MO`, or the old `G70` or `G71`): it is rejected (see below). |
| `number-too-large` | all | Error | A number is above the largest the readers accept (1e15), or a coordinate has more digits than its format. |
| `coordinate-invalid` | Gerber, Excellon | Error | The digits are not a coordinate. |
| `coordinate-before-format` | Gerber | Error | A coordinate comes before the `FS` command. |
| `unknown-g-code` | all | Warning / Error | A `G` code the reader does not know; ignored. In G-code it is an error when the line has axis words (they are not read as a move) or the number is not a code at all. |
| `unknown-m-code` | all | Warning / Error | An `M` code the reader does not know; ignored. In G-code a number that is not a whole one is an error. |
| `unknown-word` | all | Warning / Error | A letter and number the reader does not know; ignored. In G-code it is an error where the controller refuses the line: a word `E` for GRBL, or axis words after `G80` with no new motion code. |
| `end-missing` | Gerber, Excellon | Warning | The file does not end with `M02` / `M30`. |
| `text-after-end` | Excellon, G-code, Gerber | Warning / Error | Text or blocks after the end of the program. An error in G-code: a controller runs what it is sent and it was not looked at. In Gerber the commands after `M02` are still read. |
| `incremental-unsupported` | G-code, Excellon | Error | Incremental coordinates that the reader cannot follow (G-code `G91`; in Excellon, an `ICI` that is neither `ON` nor `OFF`). The Gerber and Excellon readers follow `G91`, `FS ... I` and `ICI,ON` with a `deprecated-command` warning. |
| `deprecated-command` | Gerber, Excellon | Info or Warning | A deprecated command that was ignored or read as its replacement (in Gerber also the image parameters `IP`, `OF`, `SF`, `MI`, `IR`, `AS` and incremental coordinates; in Excellon `G91` and `ICI,ON`). |
| `command-ignored` | Gerber, Excellon | Info or Warning | A known command with no effect on the result was ignored. In Excellon also a zero set (`G92`, `G93`) at zero, and the position written on the end line (`M00`, `M30` with X or Y), which is not a hole (Warning). Also an `M15` while the tool is already down: the route goes on (Warning). |
| `too-many-diagnostics` | Gerber, Excellon | Error | The file has more diagnostics than the reader keeps (100000); the rest are dropped. The notices `format-assumed`, `zeros-assumed`, `drill-mode-assumed` and the limit that stopped the reading are kept anyway. |
| `command-unsupported` | Gerber | Warning | A known command with no effect on the geometry that was ignored. |
| `geometry-command-unsupported` | Gerber, Excellon | Error | A command that changes the geometry and is not supported (in Excellon, a repeat `R<n>`, a pattern offset `M02` with a coordinate, a zero set `G92`/`G93` away from zero, swapped or mirrored axes `M70`/`M80`/`M90`, or a route of limited depth `M14`): in Gerber, the deprecated knock-out (`KO`) and plot film (`PF`) commands. |
| `unknown-command` | Gerber | Warning | An extended command the reader does not know. |
| `input-not-utf8` | all (`parse_bytes`) | Warning | The bytes are not UTF-8 and were read as Latin-1. |
| `extended-unclosed` | Gerber | Error | An extended command starting with `%` is never closed. |
| `block-unclosed` | Gerber | Warning | A block is not closed by `*`. |
| `region-unclosed` | Gerber | Error | A region (`G36`) is never closed by `G37`. |
| `region-nested` | Gerber | Error | `G36` inside a region. |
| `region-not-open` | Gerber | Error | `G37` without `G36`. |
| `macro-name-missing` | Gerber | Error | An aperture macro has no name. |
| `units-unknown` | Gerber | Error | The units of `MO` are not `MM` or `IN`. |
| `polarity-unknown` | Gerber | Error | The polarity of `LP` is not `D` or `C`. |
| `format-zero-omission-invalid` | Gerber | Error | `FS`: the zero omission is not `L` or `T`. |
| `format-trailing-deprecated` | Gerber | Warning | `FS`: omitting trailing zeros is deprecated. |
| `format-mode-invalid` | Gerber | Error | `FS`: the coordinate mode is not absolute. |
| `format-malformed` | Gerber | Error | `FS`: `X<digits>Y<digits>` was expected. |
| `format-axes-differ` | Gerber | Warning | `FS`: X and Y use different formats; X is used for both. |
| `format-digits-invalid` | Gerber | Error | `FS`: the format is not two digits in range. |
| `aperture-number-invalid` | Gerber | Error | `AD`: the aperture number is missing or does not start with `D`. |
| `aperture-number-reserved` | Gerber | Error | `AD`: the number is reserved (below `D10`). |
| `aperture-parameter-invalid` | Gerber | Error | `AD`: a parameter is not a number. |
| `aperture-parameters-missing` | Gerber | Error | `AD`: the template has too few parameters. |
| `aperture-polygon-vertices` | Gerber | Error | `AD`: a polygon has 3 to 12 vertices. |
| `aperture-macro-undefined` | Gerber | Warning | `AD`: the macro is not defined before its use. |
| `aperture-template-missing` | Gerber | Error | `AD`: no template. |
| `aperture-size-negative` | Gerber | Warning | `AD`: a negative size. |
| `aperture-redefined` | Gerber | Warning or Error | `AD`: the aperture is defined twice; the last one wins. It is an error when a command had already selected it and the shape changes, or when a macro that an aperture uses is defined again with another body. |
| `aperture-not-selected` | Gerber | Error | A flash or a draw comes before any aperture is selected. |
| `aperture-undefined` | Gerber | Error or Warning | An aperture is used or selected without a definition. |
| `step-repeat-invalid` | Gerber | Error | `SR` with a bad value or without X, Y, I and J. |
| `block-empty` | Gerber | Warning | A block has no letters. |
| `d-code-invalid` | Gerber | Error or Warning | A `D` code is not an operation or an aperture. |
| `implied-operation` | Gerber | Warning | Coordinates without `D01`/`D02`/`D03`; the last operation was used. |
| `operation-missing` | Gerber | Error | Coordinates without an operation and none to repeat. |
| `coordinate-missing` | Gerber, Excellon | Error | An operation uses a coordinate that was never given; in Excellon, a slot (`G85`) without its end. |
| `start-point-missing` | Gerber | Error | A draw starts before any move gave a start point. |
| `limit-exceeded` | Gerber, Excellon | Error | A limit of the reading was reached (`ParseLimits`: commands, apertures, macros, attributes, nesting of block apertures, copies of a step and repeat, the work of the macros of the apertures, the length of a block or of a drill line, the blocks of an extended command, the lines of all the macros, the values of all the attributes); the reading stops there and returns what it has, except for a step and repeat over its copies, which is only not applied. |
| `block-aperture-invalid` | Gerber | Error | A block aperture (`AB`) is closed without being opened, is opened with a number below 10, or is never closed; also a draw with a block aperture. |
| `block-aperture-cycle` | Gerber | Error | A block aperture draws itself, directly or through another, or is nested deeper than the limit; reported when the drawing is put in place (`image::resolve`) and the flash is left out. |
| `decimal-comma` | Gerber, Excellon | Warning | A number of an aperture or a coordinate uses a comma as the decimal point (a file written by a computer set to a language that writes it so); it is read as a point. |
| `attribute-malformed` | Gerber | Warning | An attribute (`TF`, `TA`, `TO`) has no name. |
| `layer-transform-invalid` | Gerber | Error | The value of `LM` (not `N`, `X`, `Y` or `XY`), `LR` (not a number) or `LS` (not a number above zero) cannot be read. |
| `image-parameter-invalid` | Gerber | Error | A deprecated parameter of the whole image (`IP`, `OF`, `SF`, `MI`, `IR`, `AS`) has a value that cannot be read. |
| `image-too-large` | Gerber | Error | The drawing put in place has more objects than the limit (`ResolveLimits::max_items`, a region counting once for each of its pieces) or has more groups of flashed blocks than that same limit, or takes more steps of repeats and blocks than `image::MAX_WALK_STEPS`; the rest is left out. |
| `header-missing` | Excellon | Warning | The file has no `M48` header. |
| `format-comment-invalid` | Excellon | Warning | A `FILE_FORMAT=` comment is not understood. |
| `defaults-invalid` | Excellon | Warning | The default format given to `parse_with_format` is out of range (1 to 8 integer digits, 0 to 8 decimal digits) and was ignored. |
| `option-unknown` | Excellon | Warning | An unknown option after `METRIC` / `INCH`. |
| `unknown-header-line` | Excellon | Warning / Error | A header line the reader does not know. An error when it is a coordinate: the header was not closed and the hole is not drilled. |
| `tool-number-missing` | Excellon | Error | A tool definition has no number. |
| `tool-diameter-invalid` | Excellon | Error | A tool diameter is not a positive number. |
| `tool-diameter-missing` | Excellon | Error | A tool is defined without a diameter. |
| `tool-parameter-unknown` | Excellon | Warning | An unknown tool parameter was ignored. |
| `tool-redefined` | Excellon | Warning | A tool is defined twice; the last one wins. |
| `tool-undefined` | Excellon | Error | A tool, hole or slot uses a tool that was never defined. |
| `tool-selection-invalid` | Excellon | Error | A tool selection has no number. |
| `tool-not-selected` | Excellon | Error | A hole or a slot comes before any tool is selected. |
| `arc-unsupported` | Excellon | Error | An arc (`G02`/`G03`) outside a route (the tool is not down, no `M15`): it is not drawn. Arcs inside a route are read (see `Route::arcs`). |
| `line-too-long` | G-code | Warning / Error | The line is longer than the limit and was cut. An error when code stood past the limit (it was not looked at); a warning when only a comment did. |
| `block-delete-read` | G-code | Info | A block-delete line was read as if the switch were off. |
| `system-command-ignored` | G-code | Info / Error | A GRBL `$` command was left out. The ones that only ask (`$`, `$$`, `$#`, `$G`, `$I`, `$N`) are a note; every other one can move the machine or change its settings and is an error. |
| `checksum-mismatch` | G-code | Error | The Marlin checksum of the line does not match. |
| `checksum-invalid` | G-code | Error | The Marlin checksum is not a number. |
| `comment-unclosed` | G-code | Warning | A comment in parentheses is not closed. |
| `word-number-invalid` | G-code | Error | A word has no valid number. |
| `character-ignored` | G-code, Gerber, Excellon | Error or Warning | A character that is not part of the language was left out, so the line was not read as written (in G-code, a line with only `%`, the start and end of a program, is not reported). In Gerber and Excellon, what stands before the first letter of a block or line (a warning in Excellon when it holds no digit). |
| `plane-unsupported` | G-code | Error | Only the XY plane is supported for arcs: after `G18` or `G19` an arc is drawn as a line. |
| `cutter-compensation-unsupported` | G-code, Excellon | Error | `G41` / `G42` are not supported by this reading (G-code: see `interpret_compensated`; an Excellon route is kept as it is written). |
| `canned-cycle-unsupported` | G-code, Excellon | Error | Canned cycles are not supported. In Excellon `G32`, `G33`, `G82`, `G83`, `G84`, `G87`, `M97` and `M98`: no hole is made at their position. |
| `position-untracked` | G-code | Warning | A command was read but its effect on the position is not tracked. |
| `negative-feed` | G-code | Error | A negative feed rate was ignored. |
| `negative-spindle` | G-code | Error | A negative spindle speed was ignored. |
| `tool-number-invalid` | G-code | Error | A tool number that is not a whole number was ignored. |
| `implied-rapid` | G-code | Warning | An axis word before any `G0`-`G3` was taken as a rapid. |
| `arc-radius-unreachable` | G-code | Error | An arc with a radius that does not reach was drawn as a line. |
| `arc-radius-mismatch` | G-code, Gerber | Error (G-code), Warning (Gerber) | An arc given by its centre (`I`/`J`) whose radius at the start and at the end differ by more than a controller accepts (0.005 mm and 0.1 % of the radius, or 0.5 mm). In Gerber, a multi quadrant arc whose ends differ in distance from the centre by more than 1 % of the radius. |
| `program-too-long` | G-code | Error | The program has more blocks than the reader keeps (5000000 by default); the rest were not read. Also a canned cycle that would take the moves of all the cycles past `MAX_CYCLE_MOVES` (2000000): that block moved nothing. |
| `units-suspect` | Excellon | Warning | The file declares no units and the holes span less than 5 units: it may be in inches. |
| `units-forced` | Excellon | Warning | The caller gave units (`parse_with_units`) and the file declares other ones: the ones given are used. |
| `arc-centre-missing` | G-code, Gerber, Excellon | Error | An arc without centre and radius was drawn as a line (G-code), an arc of a route that has neither `A` nor `I`/`J` (Excellon) or an arc with no centre to speak of that was left out of the drawing (Gerber `image::resolve`). |
| `feed-missing` | G-code | Warning | A cutting move was made with no feed rate set. |
| `reference-position-unset` | G-code | Warning | `G28` or `G30` was read by `interpret_coordinates` and no reference position is configured for it: the block moves nothing and the position is not tracked. |
| `g53-motion-unsupported` | G-code | Error | `G53` was read with a motion other than `G0` or `G1`: the block moves nothing. |
| `g92-axes-missing` | G-code | Warning | `G92` was read with no axis word: the offset is unchanged. |
| `origin-changed` | G-code | Warning | `G55` to `G59`, `G92.1` or `G92.2` was read by a reader that does not follow the coordinate offsets (every one but `interpret_coordinates`): the positions are read as written, from an origin that may not be the one of the machine. Each word is told once, at its first line. `G54` is not told. |
| `offset-out-of-range` | G-code | Error | A `G92` offset would be larger than the configured limit (`max_offset_mm`): the offset of that axis was not changed. |
| `realtime-character` | G-code | Warning | A comment holds a character that GRBL takes out of the stream and obeys at once (`!`, `~`, `?` or a control character). In the code the same character is `character-ignored`. Accented letters and the other characters outside ASCII are taken in a comment and refused outside it: a program that sends lines to a controller has to drop or clean the comments, because GRBL takes some bytes of such letters as commands. |
| `feed-mode-unsupported` | G-code | Error | `G93` (inverse time) or `G95` (per revolution) changes what `F` means, so the speeds cannot be told. |
| `word-repeated` | G-code, Gerber, Excellon | Error | A word written twice on a line, or two codes of the same group (`G0 G1`, `G20 G21`, `G90 G91`, `M3 M5`): the controller refuses the line. In Gerber (X, Y, I, J, D) and Excellon (X, Y, A, I, J) the last one is used. |
| `format-assumed` | Excellon | Warning | A coordinate without a point of a file that declares no format (`FILE_FORMAT` comment or number mask) was read with the format supposed: 2.4 in inches, 3.3 in millimetres. The holes may be at another scale. Given once, at the first such coordinate that is not zero. An error after `refuse_assumptions`. |
| `zeros-assumed` | Excellon | Warning | A coordinate with fewer digits than its format, in a file that declares no zero suppression (`TZ`, `LZ`), was read with the leading zeros left out. Given once. An error after `refuse_assumptions`. |
| `drill-mode-assumed` | Excellon | Warning | A position after a route with no `G05` was read as a hole; a machine that stays in route mode would not drill it. Given once. An error after `refuse_assumptions`. |
| `units-conflict` | Gerber, Excellon | Error | The file declares two different units; the last ones are used. |
| `format-redefined` | Gerber | Error | A second `FS` declares another format; the new one is used from there on. |
| `cycle-parameter-missing` | G-code | Error | A canned cycle (`G81`, `G82`, `G83`; also `G73`, `G84`, `G85`, `G86`, `G89` with `interpret_with_more_cycles`) has no retract plane (`R`) or no depth (`Z`), or `G83` or `G73` has no peck (`Q`) above zero; read with `interpret_with_cycles`. The block moves nothing. |
| `cycle-parameter-invalid` | G-code | Error | A canned cycle cannot be followed: its depth is not below its retract plane, it is in incremental distance mode (`G91`) or `G83` would take more pecks than the limit. The block moves nothing. |
| `cutter-compensation-tool` | G-code | Error | `interpret_compensated`: a `G41`/`G42` with no `D` word, or with a `D` that is not in the tool table. The program gives no path. |
| `cutter-compensation-invalid` | G-code | Error | `interpret_compensated`: the path cannot be compensated as a whole (no lead-in or lead-out that holds, no `G40`, a tool too large for a corner or an arc, a command that shifts the positions or changes the tool while it is in force). The program gives no path. |
| `post-rules-invalid` | Post-processor | Error | A rules text has a key that is not known or repeated, a value that is not one of its key or a placeholder that the key cannot fill. |
| `post-rule-missing` | Post-processor | Error | The toolpath has an operation (a tool change in GRBL, for example) for which the rules have nothing. No program is written. |
| `post-value-invalid` | Post-processor | Error | A position, feed, speed or wait that is not finite, or a cut with no feed. No program is written. |
| `post-arc-invalid` | Post-processor | Error | An arc whose two ends are not at the same distance from its centre, or that cannot be told from a whole circle in three decimals. No program is written. |
| `post-line-too-long` | Post-processor | Error | A line would be longer than `max_line_length` of the rules. No program is written. |
| `hpgl-number-invalid` | HP-GL | Error or Warning | A field of a plotter command is not a number: the rest of the command is left out (Error). A command with more fields than the limit, or a pen outside 0 to 255 (Warning). |
| `hpgl-coordinates-odd` | HP-GL | Warning | A position command (`PU`, `PD`, `PA`, `PR`) has a coordinate without its pair; the last one was left out. |
| `hpgl-geometry-unfollowed` | HP-GL | Error | A command that changes what is cut (a rotation, a rectangle, a polygon, a window, a character) is not followed: the paths after it may be in another place. Also numbers that belong to no command: they were left out. |
| `hpgl-scaling-misread` | HP-GL | Error | A scaling (`SC`, `IP`) is not applied as it is written: it has not its four values, or user units are drawn with no `IP` to lay them on. Coordinates are read as plotter units. |

## When the file does not declare its units

A unit the file declares (`MO`, `G70`/`G71` in Gerber; `METRIC`, `INCH`, `M71`, `M72` in Excellon) is used as it is and there is no notice. When there is none, the file keeps `units: None`, and the two formats differ:

* **Gerber is rejected.** The reader adds an **Error with the code `units-undeclared`**, so the file is not clean (`is_clean()` is false) and a program that makes something from it has to refuse it. The reader never stops at a problem, so the commands are still there, with their numbers as written; `effective_units()` returns millimetres for them, which is a supposition and not the size of the board. The Gerber reader of EH3D-COMMON refuses the same files (`EH3D-FORMATS-016`).
* **Excellon is read in millimetres** (`eh3d_parser_common::resolve_units`): `effective_units()` returns millimetres and the reader adds a **Warning with the code `units-missing`**, which does not make the file "not clean" (`is_clean()` looks at errors only).
* Excellon reads the integer coordinates of such a file with the metric default format (3.3), as it did before; Gerber needs its `FS` format either way.
* The G-code reader has no such rule: it starts in millimetres, as G-code controllers do, and follows `G20` / `G21`.

**Open decision.** Real Excellon files from old tools that omit the unit were drawn in inches by some programs (the Excellon convention of the 1980s) and in millimetres by others. Options: (a) keep millimetres (today); (b) assume inches for Excellon only; (c) make the assumed unit a setting of the caller. Nothing changes until this is decided.

## When an Excellon file does not declare its format

Many drill files write integers (`X15000Y5000`) and say neither how many digits stand on each side of the point nor which zeros are left out. The reader still reads them, as before (2.4 in inches, 3.3 in millimetres, leading zeros left out), and says so with `format-assumed` and `zeros-assumed`. Both are warnings, so `is_clean()` does not change. A coordinate with a point, and a zero, mean the same under any format and give no notice; so does a coordinate with all the digits of its format as far as the zeros go. What the caller gives in `ExcellonDefaults` (`default_format`, `default_zeros`) is the choice of the caller and is not told.

A program that moves a machine with what it reads calls `ExcellonFile::refuse_assumptions()`: the two notices, `drill-mode-assumed`, and `units-missing` when there is something to place, become errors. `ExcellonFile::assumptions()` lists them to show them to a person. A caller that knows the format passes it to `parse_with_format`.

`parse_with_units` supposes the format of the units given for a file that declares none (2.4 for inches).

## Reading bytes

`parse_bytes(bytes)` (and `parse_bytes_with(bytes, &InputLimits)`) in each reader replaces `fs::read` plus `String::from_utf8_lossy` in the programs:

* Over `InputLimits::max_bytes` (256 MiB by default) the input is refused with `InputError::TooLarge` before it is looked at.
* UTF-8, with or without a byte order mark, is taken as it is.
* Anything else is read as Latin-1 (each byte is the character of the same number, so a `é` written by an old tool stays a `é`) and the first diagnostic is `input-not-utf8`. Open decision: Windows-1252 would read the bytes 0x80-0x9F as printable characters instead of control characters; it would make no difference to the files the readers understand, which are ASCII outside of comments.
