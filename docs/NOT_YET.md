# EH3D-CORE-LIBS: not yet

Good ideas that are not in the current version. Writing them here keeps anybody from implementing them early or twice.

| Idea | Why not yet | Revisit when |
|---|---|---|
| The canned cycles other than `G81`, `G82` and `G83` in G-code | They repeat or change moves in ways the controllers do not agree on; they are reported as unsupported today | a rule for them is agreed and a test compares the trace with a known program |
| Post-processor families other than GRBL (Klipper, LinuxCNC, Marlin and others), canned cycles, probing and maps in `eh3d-post` | Their rules have to come from their documentation and be compared with a controller | a set of rules with a test against a known program, and a bench run |
| Interference between moves that are not neighbours in `interpret_compensated` | Only the corner between one move and the next is looked at | a test with a slot narrower than the tool is refused |
| Moving ROUTEPRO, BUNGARD-GUI and ISOCAM to the HP-GL reader of this repository | They read plots with the reader of EH3D-COMMON; the two agree on the plots of a differential test, which is not every plot a machine file can hold | each program is moved on its own, with that test and its own tests as the safety net |
| Moving the other Gerber and Excellon readers to these | Two pairs of readers stay and two differential tests keep them in agreement; moving needs the corpus of boards to pass on both | the corpus passes on the reader that would be replaced |
| A reader that repairs a damaged file | A damaged file is reported with its line and read as far as it can be; repairing it would guess | a person asks for a repair that a test can show to be exact |
| Publication on crates.io | The crates are used from this repository and the suite pins them by path or by commit | a program outside the suite needs them |
| Writing G-code from the pure CAM | The CAM crate returns paths in millimetres and the programs decide how to write them | the programs agree on one writer and one header |
