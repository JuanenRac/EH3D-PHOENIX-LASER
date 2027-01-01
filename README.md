<!-- =============================================================================
EH3D-PHOENIX-LASER
Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
GPL-3.0-or-later - see LICENSE
============================================================================= -->

<p align="center">
  <img src="images/EH3D_PHOENIX_LASER_BANNER.svg" alt="EH3D-PHOENIX-LASER banner" width="100%">
</p>

# <img src="images/brand/icon-64.png" alt="" width="40" height="40" align="absmiddle"> EH3D-PHOENIX-LASER
<p align="center">🇺🇸 <b>English</b> | <a href="README_spa.md">🇪🇸 Español</a> | <a href="README_fra.md">🇫🇷 Français</a> | <a href="README_ita.md">🇮🇹 Italiano</a> | <a href="README_deu.md">🇩🇪 Deutsch</a> | <a href="README_zho.md">🇨🇳 中文</a> | <a href="README_jpn.md">🇯🇵 日本語</a> | <a href="README_por.md">🇵🇹 Português</a></p>

### Laser engraving from an image and cutting from a drawing: dithering, raster G-code, SVG and DXF contours and a calibration grid

<p align="center">
  <img src="https://img.shields.io/badge/License-GPL%203.0--or--later-blue.svg" alt="GPL 3.0 or later">
  <img src="https://img.shields.io/badge/Stack-Rust-DEA584.svg" alt="Rust">
  <img src="https://img.shields.io/badge/Languages-8-00E5FF.svg" alt="Languages">
  <img src="https://img.shields.io/badge/Version-0.3.0-0f6cbd.svg" alt="Version">
  <img src="https://img.shields.io/badge/Maturity-functional-4CAF50.svg" alt="Maturity">
</p>

---

**Honesty check - what actually runs today:** a Rust library and a command line program (`phoenix-laser`) with 1662 tests that run on a computer: it turns an image into dots by dithering and writes the G-code of a laser that burns line by line with dynamic power and overscan, reads SVG, DXF and LBRN2 drawings and writes the G-code that cuts their contours (the inside ones first, the width of the beam taken into account, bridges, several passes) and engraves their shapes with lines, with the settings of each layer in a file, burns text, QR codes and barcodes, checks a program against the limits of the machine, and writes a power-against-feed test grid. It has a window (built with `--features gui`), the docking frame of the suite with thirteen panels and four workspaces, that opens a picture or a drawing, shows the path of the laser, lets the settings be changed and exports the G-code; the window has not been looked at on a screen by a person. The reader of LBRN2 projects was measured on twelve real projects of one laser maker (all twelve are read, and the one picture among them is decoded and engraved by dots; the direction of their y axis was never confirmed with a real part). It can also send a program to the laser plugin of the EH3D server and follow, hold or stop the job (`phoenix-laser server`), tested against a stand-in of the server only. **Nothing here has run on a real laser**: nothing made from those projects or from anything else was cut or burnt on a machine.

---

> **Safety and security status:** this program does not drive any machine itself and is not a safety system: it writes G-code, checks it, and can send it to the laser plugin of the EH3D server, which simulates the laser by default and can be set to drive a real GRBL controller (`laser_grbl_jobs`, off by default; not tried on a machine). What it produces must be checked by a person before anything is run on a machine; nothing here has run on real hardware.


## 📋 At a glance

| | |
|---|---|
| Version | `0.3.0` |
| Maturity | Functional |
| Tests | 1662 |
| Stack | Rust |
| On real hardware | Not tried: nothing here has run on a machine |

**Jump to:** [Overview](#-overview) · [Architecture](#-architecture) · [Quick start](#-quick-start) · [Testing](#-testing) · [Structure](#-repository-structure) · [Related](#-related-projects)

## 🚦 Project status

Each line is one part of this repository and the light says how far it is today. It is written from what the repository can show (tests, builds, runs), not from what is planned.

🟢 Done and verified · 🟡 Works, with known limits · 🟠 Partly done or not verified yet · 🔴 Not done or not working

| Area | State | What it means here |
|---|---|---|
| Core | 🟡 | turns an image into dots by dithering and writes the G-code of a laser that burns line by line with dynamic power and overscan, reads SVG and DXF drawings and cuts or engraves them by layer (ordered contours, beam width, bridges, passes, hatch), and a power-against-feed test grid; tested on a computer with normal and damaged input, not with a collection of real files. |
| Command line | 🟡 | `phoenix-laser` (`engrave`, `calibrate`, `info`, `cut`, `vector`, `layers`) runs the same functions as the library and prints the result; every error comes back as a message and a non-zero exit code. |
| Tests | 🟡 | 1662 tests pass (`cargo test`), with normal cases, edge cases and damaged input. |
| Security | 🟡 | Plain safe Rust (`forbid(unsafe_code)`): nothing panics on the files it is given and a bad value is an error with its reason. |
| Window | 🟠 | Written (egui, `--features gui`) as the docking frame of the suite: open or drop a picture or an SVG, DXF or LBRN2 drawing, see the path of the laser (the cut in one colour, the travel dim), edit the table of layers, the modes for text, QR code, barcode, marks, frame and focus, a calibration grid, zoom and pan, estimate the time, check, report, send to the server, export; its logic is tested, but it has not been looked at on a screen by a person. |
| Real hardware | 🔴 | Not tried: nothing here has been run on a machine. |
| Documentation | 🟡 | README in eight languages, the changelog and the two pictures drawn from `docs/`. |

## 🎯 Overview

* **The image** (`eh3d-image`): PNG (grey, colour, transparent, 8 or 16 bits) and PGM (text and binary) become grey levels, with transparent parts as white and the size limited so that a hostile file cannot ask for gigabytes; `resize` averages the pixels so that one dot is as big as the beam.
* **The dots** (`src/dither.rs`): a threshold, Floyd-Steinberg or Atkinson error diffusion; the tests check that the darkness of a grey is kept (a mid grey burns about half of the dots) and that white burns nothing and black burns everything.
* **The laser** (`src/raster.rs`, `src/calibrate.rs`): one line after another, left to right and then right to left, `M4` with `S0` while it travels and the chosen power where it burns, an overscan fixed or worked out from the acceleration (v squared over 2a), and a grid of squares with a power for each column and a feed for each row to find what suits a material.
* **The header and the numbers of every G-code file** (`src/gcode_out.rs`): the file opens with comment lines that say the generator and its version, the units (mm, G21), the picture it was made from with its SHA-256, and the tools (the laser and its power); a calibration grid says it has no source. A number is written one way only (at most three decimals, no `-0`) and a value that is not finite is refused instead of being written as `NaN` or `inf`. The program then starts with `G21`, `G90`, `G54` and `G94`. `G54` changes the origin in force on the machine: set the zero of the first work coordinates before running. No command writes over an output file that is already there unless `--replace` is given.
* **`--dry-run`:** `engrave` works the result out and counts it (dots, lines, runs, burnt length, time) without writing the output file, which may then be left out.
* **The drawings** (`src/svg.rs`, `src/dxf.rs`, `src/flatten.rs`, `src/vector.rs`): a safe subset of SVG (paths with all their commands, shapes, transforms, groups, units, and a `use` of an element of the same file) and the entities of a DXF (lines, polylines with arcs, arcs, circles, ellipses, splines, blocks with their inserts, units) become shapes in millimetres; scripts, images, a `use` of another file, declared entities and anything unknown are skipped or refused, the size, the depth, the number of elements (what a `use` brings in counts) and of points are limited by the settings, a `use` that leads back to itself is an error, and curves become straight pieces within a tolerance.
* **Cutting and engraving** (`src/order.rs`, `src/offset.rs`, `src/cut.rs`): the shapes are grouped by layer (DXF) or colour (SVG); each group is cut (loose lines joined, the contours inside another one first, the shortest travel, the width of the beam taken off on the right side, bridges left uncut, several passes with the focus moving on) or engraved (closed shapes filled with lines at an angle, by the even-odd rule) with its own settings. `phoenix-laser layers DRAWING --accel A` also gives the time of each layer with the head braking and speeding up at every corner at `A` mm/s2 (and how much of it the laser burns), counted by the preview of the program.
* **The settings file** (`src/vconfig.rs`, `docs/vector-settings.md`): every value that is tuned (the limits of the readers, the machine, the settings of each layer) is in a plain text file that is checked line by line; none of it is in the code.
* **The focus test** (`src/calibrate.rs`, `[focus]` in the settings file): `phoenix-laser focus` burns a ladder of short lines, each with the head at another height, so the sharpest line shows where the beam is in focus; the step of the height has no default (which way is down depends on the machine), the power obeys the limit of power and the head returns to its first height. With `--powers 10,20,30` (up to 10 powers) it burns a focus grid instead: the same lines once for each power, side by side with a column for each, so the power that burns the thinnest line at the height of the focus can be read off; the head goes to each height once and burns every column of that row, and each power obeys the limit of power.
* **The test grid of a material** (`src/calibrate.rs`, `[calibrate]` in the settings file): `phoenix-laser calibrate --material NAME --materials FILE` spreads the powers and the feeds of the grid around what the material of the library says, held between the limits and given once each, and `--labels` burns the power of each column and the feed of each row next to the squares with a font of strokes, so the grid can be read on the material afterwards; a material over a limit is refused, never lowered. With a material the figures come by default (`--no-labels` takes them away) and the lowest power and feed of the ladder are the keys `min_power_percent` and `min_feed_mm_min`.
* **Text** (`src/text.rs`, `[text]` in the settings file): `phoenix-laser text OUT.nc --text TEXT` burns a name, a serial number or a mark with a font of strokes of the program (capitals, figures, space and `. , - + / : ! ? ( ) = _ '`, the signs `" # $ % & * ; < > @ [ ] \ | ° ± µ €`, accented capitals and `Ø Å ß ¡ ¿`; lower case is burnt as capitals, a new line starts a row) and no font file. The height of a capital, the gaps between letters and rows, the power, the speed and the passes are settings; a character the font has not, a text of more than `max_chars` characters, a height over `max_height_mm`, a power or a speed over the limit, or work that would go outside of the bed is refused, never cut down, and the text is never written into a comment of the program. The rows of a text of several lines can be aligned at the left, in the middle or at the right (`--align`), the text can be burnt as its mirror image for the back of glass or acrylic (`--mirror`), and a burning that would take more than `max_minutes` is refused.
* **QR code** (`src/qr.rs`, `[qr]` in the settings file): `phoenix-laser qr OUT.nc --text DATA` burns some data as a QR code of the program's own (versions 1 to 4, from 21 to 33 modules a side, in byte mode, with the four levels of error correction by Reed-Solomon and the mask of the lowest penalty), filling each dark module with lines; the symbol was read back with an independent decoder in all its versions and levels, and the tests read it back with their own reader. The side of a module, the distance between the lines, the level, the power, the speed, the passes and the limits are settings; data over `max_bytes`, a version over `max_version`, a symbol larger than `max_size_mm`, a fill of more than `max_lines` moves, a power or a speed over the limit or work outside of the bed is refused, never cut down or shrunk, and the data is never written into a comment of the program. `--print` shows the symbol as text. Off by default: `--invert` burns the light modules instead (with `--border-modules` a burnt border around it), `--mirror` burns the mirror image for the back of glass or acrylic, `--overscan-mm` runs the head up to each line and out past it with the laser off (refused when it would leave the bed), and a burning that would take more than `max_minutes` is refused.
* **Barcode** (`src/barcode.rs`, `[barcode]` in the settings file): `phoenix-laser barcode OUT.nc --text DATA` burns some data as a Code 128 barcode of the program's own (the characters from space to `~` in set B, and a text of an even number of figures in set C, half as wide, with its check symbol), filling each bar with lines along its height; the tests read it back with their own reader, but it has not been read with a scanner. The width of the narrowest bar, the height, the distance between the lines, the power, the speed, the passes and the limits are settings; a byte that is not a printable character, more than `max_chars` characters, a barcode wider than `max_width_mm`, a fill of more than `max_lines` moves, a burning that would take more than `max_minutes`, a power or a speed over the limit or work outside of the bed is refused, never cut down or shrunk, and the data is never written into a comment of the program. `--mirror` burns the mirror image for the back of glass or acrylic.
* **Cross hatch** (`src/cut.rs`, `hatch_cross` in a layer): an `engrave` layer with `hatch_cross = on` (or `--cross` in `vector` and `trace`) is filled a second time with lines at right angles to the first ones, with the same spacing, in every pass, and the limit of lines holds over each set; the energy of a square millimetre that the list of layers gives is doubled, and the preview and the check of the program see it as any other program.
* **One line round several shapes** (`src/offset.rs`, `phoenix-laser outline`): `outline DRAWING OUT.svg|dxf --offset MM` moves every closed shape of a drawing (or the ones of `--layer NAME`) out by the distance and joins the moved shapes into one outer line, so that a logo and its ring have one line of cut; the line is written with the drawing (or alone with `--outline-only`) in a layer of its own, in red. The join cuts every edge where it meets another, keeps the pieces that are not inside another shape and checks the area of the result against the shapes, so a line that went wrong is an error; the holes of the shapes are left out and more than 20000 edges together are refused. Tried on drawings written for the tests and on random squares of a grid; nothing has been cut.
* **Work split into zones** (`src/job.rs`, `phoenix-laser split`): `split DRAWING OUT.nc --zone W,H` works out the program of `cut` (the layers, kerf, tabs, passes and focus as the settings say) and cuts it into the programs of a grid of zones of W by H mm, for a piece larger than the bed or a work that is moved under the head between the pieces: each zone is written as `OUT-rRcC.nc` and moved so that it is burnt where the first one is. A move that crosses the line between two zones is cut there, a move along it is burnt once, the head travels to where each part starts with the laser off and the focus is set again in every zone; every program is checked before the first one is written, and a work that fits one zone, more than 400 zones or a side outside 1 to 10000 mm are refused. Tried on drawings written for the tests and on random work (the burnt length of the zones adds up to the length of the whole); nothing was cut, and nothing is done about the width of the beam or the play of the material at the lines.
* **The objects of a drawing** (`src/objects.rs`, `phoenix-laser objects`): every shape that the readers of SVG, DXF and LBRN2 give has the identity of the object of the file it comes from (the `id` of an SVG element, `h` and the handle of a DXF entity, `o` and the place of a shape of a project; one that is repeated gets `~2`, `~3`), the same every time the same file is read, and a name when the file gives one (the label of an SVG element); `objects DRAWING` lists them with their layer and size. It is the base for the settings of a single object; by itself it changes nothing.
* **Settings of a single object** (`src/objects.rs`, `docs/objects-contract.md`): `--objects FILE` (one `[object ID]` section for each object) and `--object ID=power:20,passes:2` on `cut`, `vector` and `split` change the power, the speed, the passes, the mode or the layer of one object named by the identity that `objects` lists. An object can only be made safer than its layer: its power cannot be over the layer's, its speed cannot be under the layer's, the passes stay within the limit of the machine and nothing goes over the limits of the profile or of the material; a value over what is allowed is an error with a stable code (`PHOENIX-LASER-OBJ-...`), or is brought back to the limit with a note when the job says `on_excess = clamp`. An object with settings of its own is one more operation after the ones of its layer, and the program is checked like any other. The file is limited in size, lines and overrides. The contract for the server and the clients is proposed in `docs/objects-contract.md`; the window does not edit overrides yet.
* **The frame of the work** (`src/frame.rs`, `[frame]` in the settings file): `phoenix-laser frame` writes a program that traces the rectangle of the work with the laser off, from a size or from the box of what a G-code program burns, so the person sees where it will land; a weak pilot power needs `--confirm-laser-on` every time, is capped at 5 % (`max_pilot_percent` of `[frame]` changes the cap) and obeys the limit of power, and a frame outside the bed is refused.
* **Positioning marks** (`src/frame.rs`, `[marks]` in the settings file): `phoenix-laser marks OUT.nc --size W,H` burns an L at each corner of the rectangle of the work (on its edges, or `margin_mm` outside of them) and, with `--centre-cross`, a cross in the middle, at a low power, so that the material can be put back in the same place and a second job lined up with the first. Unlike the frame, the marks are burnt: the power and the speed obey the limits of the machine, and an arm longer than half a side of the rectangle or marks that would go outside of the bed are refused, never cut down. The length of the arms, the margin, the power, the speed and the passes are settings. `phoenix-laser align PICTURE.pgm --size W,H --px-per-mm S` finds the marks in a picture of the bed taken from above and says how far they lie from where they should be (the shift to add to the origin of the work and the turn), refusing a picture in which a mark is missing, too far off or turned too much; it has only been tried on pictures that `--simulate` draws, never on a real camera.
* **The preview** (`src/preview.rs`): `phoenix-laser preview` reads a G-code program (its own or another's), prints the moves, the burnt and travelled length, the box, the powers and a time that counts the braking at the corners, warns of what looks dangerous (laser on during a rapid move, no feed, power above full, work outside the bed, no end) and draws the path as an SVG; the tests read back what the engraving writes and check the same length. With `--laser-watts W` (the power of the laser at full power) it also tells the energy that the program burns, from the power of each move as a part of `--smax` over the time it burns, and its mean power.
* **The library of materials** (`src/materials.rs`, `examples/materials.cfg`): what suits each material and way of working is written once in a plain text file (`[material NAME]`: power, speed, passes, focus step, beam width, hatch, dot size, dithering and tone curve) and chosen with `--material NAME --materials FILE`; the options of the command line win over it and the limit of power holds over both. `phoenix-laser materials FILE` lists the library.
* **The limit of power** (`src/safety.rs`, `max_power_percent` in `[machine]`, `--max-power`): a program whose power is over the limit is refused with an error that names the layer or the option, never lowered without a word; the limit is 100 % until a file or an option says less.
* **Machine profiles** (`[profile NAME]` in the settings file, `--profile NAME`): a person with two machines, or a laser module that is changed for another, keeps one profile for each (the travel of the bed, the limit of power, the limit of speed, the value of full power and the watts); the chosen profile is the machine, and `--max-speed` joins `--max-power`: a speed over the limit is refused, never lowered.
* **Contours from a picture** (`src/trace.rs`, `[trace]` in the settings file): `phoenix-laser trace` follows the outline of a logo, a silhouette or a stencil instead of burning it dot by dot; the grey levels are split at a threshold, the border is found with sub-pixel marching squares, simplified until no point is farther than `simplify_mm` from the line, and the specks are dropped; the result is a layer of a drawing, cut (or filled with lines) with the same settings and the same checks, and the size of the picture, the pieces of border, the contours and the points are all limited.
* **Tone, materials and limits in the window** (`src/window.rs`): the boxes of the tone curve (gamma, contrast, brightness, invert and auto level) work the picture out with the same function as the command line; a library of materials is loaded from a file (or named by `PHOENIX_LASER_MATERIALS`), and choosing a material fills the boxes of the power, the speed, the dot, the dithering, the tone and every layer of a drawing; the limits of power and of speed are boxes too and a value over them is refused, never lowered. The starting values come from the settings file (`[tone]`, `[machine]`).
* **Materials edited in the window** (`src/window.rs`, `src/materials.rs`): the material section can edit, copy, make from the boxes (power, speed, dot, overscan, dithering and tone curve) and delete a material, and create a new library; a box for each key of the file takes the values, and saving rewrites the section of that material in its place (or adds it at the end) without touching the comments, the blank lines, the order, the line ends or the other materials. A value out of its range, a name that is empty, too long or already used, a file that is not UTF-8 or not a valid library is refused with the key named and the file untouched, never cut down; deleting needs a second press, and a new library is never written over a file that is there.
* **The focus test in the window** (`src/window.rs`): a mode with the boxes of the `[focus]` section (the height of the first line, the step, the number and length of the lines, their spacing, the speed and the power); the test is worked out with the same function as `phoenix-laser focus`, its power and speed obey the limits, there is no default step because which way is down depends on the machine, and a warning that the test moves Z stays in the notes. A box for the powers of the grid (up to 10, separated by commas) makes the window burn the focus grid of `focus --powers`: the lines once for each power, a column for each; the box of the single power is not used then, and a power that is not more than 0 up to 100, over the limit or too many is refused.
* **Text in the window** (`src/window.rs`): a mode with a box for the words and the boxes of the `[text]` section (the height of a capital, the tallest letter, the gaps between letters and rows, the power, the speed, the passes and the most characters); the text is worked out with the same function as `phoenix-laser text`, from the origin of the machine, so a letter that the font has not, a text over a limit, a power or a speed over the limit of the machine or work outside of the bed (when the settings file gives it) is refused and the status line says why; it is written as `text.nc` with the header of the command line. The alignment of the rows, the mirror switch and the longest time are in the window too.
* **QR code in the window** (`src/window.rs`): a mode with a box for the data, the choice of the level of error correction and the boxes of the `[qr]` section (the side of a module, the distance between the lines, the power, the speed, the passes, the most bytes, the largest version and side, and the most burning moves); the symbol is worked out with the same function as `phoenix-laser qr`, from the origin of the machine, so data that does not fit, a symbol over a limit, a power or a speed over the limit of the machine or work outside of the bed (when the settings file gives it) is refused and the status line says why; it is written as `qr.nc` with the header of the command line. The switches for the inverted and the mirror image and the boxes of the border, the run-up and the longest time are in the window too.
* **Positioning marks in the window** (`src/window.rs`, `[marks]` in the settings file): a mode with boxes for the size of the rectangle, the arm of each L, the margin, the power, the speed and the passes and a switch for the cross in the middle (a settings file fills the boxes of `[marks]`); the marks are worked out with the same function as `phoenix-laser marks` from the origin of the machine, and an arm longer than half a side, a power or a speed over the limit or marks outside of the bed are refused, with the box or the reason named in the status line. It is written as `marks.nc` with the usual header.
* **Code 128 barcode in the window** (`src/window.rs`, `[barcode]` in the settings file): a mode with a box for the data, a switch for the mirror image and the boxes of the `[barcode]` section (the width of the narrowest bar, the height, the distance between the lines, the power, the speed, the passes and the limits; a settings file fills them); the barcode is worked out with the same function as `phoenix-laser barcode` from the origin of the machine, and data that is not printable text or is too long, a barcode over a limit, a power or a speed over the limit of the machine or work outside of the bed is refused, with the box or the reason named in the status line. It is written as `barcode.nc` with the usual header.
* **The frame in the window** (`src/window.rs`, `[frame]` in the settings file): a mode that frames the picture or the drawing that is open with the laser off; the margin, the laps and the speed are boxes. A pilot power above 0 turns the laser on, so the window asks and nothing is worked out or written until the person answers yes, every time (changing a box, changing the mode or writing the file takes the answer back), under the cap of `max_pilot_percent`, the limit of power and the bed.
* **The preview in the window** (`src/window.rs`): every G-code the window works out is counted by the same preview as `phoenix-laser preview` (moves, burnt and travelled length, a time that counts the corners with the acceleration of the box, and what looks dangerous, such as work outside the bed of the settings file), and a program of any origin (`.nc`, `.ngc`, `.gcode`, `.gc`, `.tap`) can be opened or dropped on the window to see its path and its notes. It is read as text, never run, and never written again. The power of the laser can be typed in a box (the settings file and a machine profile fill it from `laser_watts`; 0 means it is not known): the preview then also tells the energy that the program burns and its mean power, as `phoenix-laser preview --laser-watts` does, and a value that is not a number from 0 to 1000 is refused.
* **The outline in the window** (`src/window.rs`, `[trace]` in the settings file): a mode that follows the outline of the picture that is open with the same function as `phoenix-laser trace` and cuts it, or fills its shapes with lines, as a layer called `trace`; the boxes are the threshold, the simplification and the smallest piece, with a switch for a light ink; the power and the speed are the ones of the laser boxes and obey the limits, and the limits of the picture (`max_pixels`, `max_contours`, `max_segments`) are the ones of the settings file, so a picture that is too detailed is an error and not a slow program.
* **The machine profile in the window** (`src/window.rs`, `[profile NAME]` in the settings file): a list in the side panel with the machines of the file; the one that is picked is the machine, as `--profile` makes it, so the boxes of the full-power value and of the limits of power and of speed take its values and the bed of the profile is the one the frame and the preview check. What a profile leaves out comes from `[machine]`, a profile that is not in the file changes nothing, and the limits still refuse a power or a speed over them.
* **The grid from a material in the window** (`src/window.rs`, `[calibrate]` in the settings file): the calibration mode lists the materials of the library; with one picked, the grid is spread around its power and its speed with the same ladder as `phoenix-laser calibrate --material` (boxes for the steps, the spread and the lowest power and feed, held between them and the limits), and a switch burns the figures next to the squares with the height of its box. With none picked it is the grid of the two lists, as before.
* **The check of the program in the window** (`src/window.rs`, `[verify]` in the settings file): a G-code program that is opened to be seen is also checked by `phoenix-laser verify` with the limits of the window and the bed of the settings file, and the side panel says whether it passes (with the start of its SHA-256) or what is wrong; a box holds the overscan that is allowed past the bed with the laser off (0 by default, up to 100 mm), and a program that burns outside of the bed fails whatever the box says.
* **The check of a program** (`src/verify.rs`): `phoenix-laser verify PROGRAM.nc` reads a G-code program (this program's or another's) as text, never runs it, and gives the SHA-256 of the exact file, what it does and a verdict: it passes only under the limit of power and of speed of the machine, inside the bed (work outside it fails; `--overscan-mm` or `overscan_mm` in `[verify]` lets the head go that far past the bed with the laser off, as the overscan of another program does, and burning outside the bed always fails), with the laser off during every rapid move and a feed on every burning move. `--json` gives the report for another program to keep next to an authorisation bound to that hash, with the machine profile, the SHA-256 of the settings file the limits came from and the names of the checks that were made, and the exit code is 1 when it fails. `report` writes that check as something to read before a job, in the language of `--lang` (English, Spanish, German, French, Italian, Japanese, Chinese or Portuguese of Portugal): the SHA-256, the moves and the time, the highest power and speed against the limits, the energy, whether the material was verified, the forbidden zones and the interlocks, and a verdict.
* **A check that is tied to the program that was authorised** (`src/verify.rs`): `phoenix-laser verify PROGRAM.nc --expect-sha256 HASH` fails the program when its SHA-256 is not the 64 hex digits that were given, and says which one it has, so a program that was changed after it was looked at is not run by mistake; the failure is in the JSON report too.
* **Forbidden zones, interlocks, the report and the list of settings** (`src/guard.rs`, `src/report.rs`, `src/contract.rs`): rectangles of the bed that a program must keep out of (`[zone NAME]`) and the state of the emergency stop, the enclosure and the air assist as the settings file says it (`[interlocks]`) fail the check and stop a program, a vector job and a test fire from being sent; what is sent to the server is held to 40 % of the power unless `[send]` says another limit; `phoenix-laser report` writes the check to be read before a job, in eight languages; `phoenix-laser settings` lists every setting for another program to read. No sensor and no real emergency stop has been tried.
* **Sending to the EH3D server** (`src/server.rs`, `[server]` in the settings file): `phoenix-laser server send PROGRAM.nc` sends a G-code program as a job of the `laser` plugin of EH3D-SERVER, through the shared client of the suite (`eh3d-serverclient` of EH3D-COMMON: the keys `server_address`, `server_token`, `server_machine`, `server_timeout_s`, `server_retries` and `server_mdns`, retries with growing pauses, a request that makes something never sent twice, the refusals of the server told by their code in the language of the system). Before it leaves, the program is checked against the limits of the machine of the settings (the limit of power and of speed, the bed) and one that fails is not sent; `--follow` stays until the job ends; `status`, `job`, `pause` and `resume` ask after the machine and the job and hold it or let it go on; `stop` is the EMERGENCY STOP of the laser machine: the job ends at once and the machine is latched, so no program is taken, and none is sent, until an administrator runs `release`. The token is never printed (it may be in the variable `PHOENIX_LASER_SERVER_TOKEN`) and travels in the clear over plain HTTP. The local commands are not touched. Tested against a stand-in of the laser plugin, in memory and on a socket of this computer; the plugin of the server simulates by default and drives a real GRBL controller only with `laser_grbl_jobs` on, and nothing here has run against a real laser. `phoenix-laser server vector DRAWING.svg|dxf` sends a drawing as a vector job (the paths and one operation for each layer, checked against the limits of the settings first), and `phoenix-laser server test-fire --power-percent P --confirm-fire` fires the laser for a moment to find the focus (the server refuses it while a job runs, while an emergency stop holds the machine, with the enclosure open or the air assist off, and above its own limit). The key of this station (`server_station_key`, write-only, in the Server section) goes with the login so the server counts it as made at the workshop; an `https://` address is reached only with the certificate of the server pinned by its fingerprint (`server_tls_pin`; `server_tls_pinning = off` takes any certificate, for a bench only). The token of the server is kept in the keychain of the system (Windows Credential Manager, the macOS keychain or the Secret Service), not in the settings file; a token found in the file is moved there the first time. Without a keychain it stays in the file, readable only by its owner, with a warning (`server_token_keychain = off` keeps it in the file).
* **Kerf, hatch, sub-layers and material tests with the server** (`src/server.rs`, tried on the stand-in of the server only, never on a laser): `server vector` sends each sub-layer as one more operation and, when the server takes them (`laser_vector_shape`, off by default there), the kerf of a cut and the hatch of an engraving; `server material-tests` lists the results of material tests kept on the server and `server material-test-add TEST.json` keeps one. The window does the same (**Prepare**, **Material tests**): it reads the list when you press the button, keeps a new result and writes the power, speed and passes of one into a layer (and its interval, as the hatch spacing, and its beam width, when the test has them), refused when over a limit; it sends nothing to the laser. It has not been looked at on a screen.
* **Send to the server from the window** (`src/window.rs`, `src/linkpane.rs`, `[server]` in the settings file): the section of the window for the server shows the panel of the suite (the address, the token, the machine, the limits of the link, the state of the link and a login with a name and a password), and its button sends the program that was worked out as a job of the laser machine, shows how far it is and holds it, lets it go on or stops it with an EMERGENCY STOP button (the job ends at once and the machine is latched until an administrator releases it); a frame that lights the laser and was not confirmed, and a program that fails the check against the limits, are not sent, and a program that was opened to be seen is sent as it is only after it passes the check and the person ticks the box that says so. Closing the window leaves the job where it is on the server. The stop goes over a connection of its own, so it does not wait for a question to the server that hangs. The stop stays available for as long as the job is not known to have ended, also after the server refused another order or stopped answering; a stop that does not arrive is sent again and a large warning says to use the physical emergency stop. Tried on the stand-in of the server only. Closing it while a stop has been asked and the server has not taken it asks first (keep waiting, or leave anyway), because the stop is not sent again once the program ends.
* **Test fire from the window** (`src/winfire.rs`, `src/testfire.rs`, `[test_fire]` in the settings file): off unless `button = on`, which no project can set. The button asks first, then fires only while the pointer holds it down, at a low power (1 % by default), as a row of short pulses that end by themselves: letting go, losing the keyboard, closing the window, a screen that hangs or a lost link send no further pulse, and one press lasts 5 s at the most. On a machine whose jobs go to its real controller each pulse is a job that the person authorises. Tried on the stand-in of the server only, never on a laser.
* **LBRN2 projects** (`src/lbrn2.rs`, `docs/lbrn2.md`, `examples/lbrn2_survey.rs`): `cut`, `vector`, `layers` and `convert` (and the window) also read `.lbrn2` projects. The rectangles, the paths (straight pieces and Bezier curves), the groups with their transforms and the outline of a text become a drawing in millimetres; each layer of the project becomes a row of the table with its power, speed (the project has mm/s, the table mm/min), passes, fill distance and order as hints that the limits of the machine still hold over, and a layer that is not sent to the laser is skipped. Pictures inside a project (a PNG or a PGM in base64) are decoded within limits and engraved by dots with `phoenix-laser engrave PROJECT.lbrn2 OUT.nc` (the power and the speed of the layer of the picture are used when the command line gives none, and a value over the limit is refused, never lowered); an ellipse and a polygon (written from the names of their attributes alone, a prototype), the tabs of a layer and the counter of the variable text are read too, and a picture over a limit or in another format, and shapes of a type not seen in the real examples, are left out and counted in the notes with a stable code. The format is read from the behaviour of twelve real projects, with no specification, and the y axis is taken as the one of an SVG unless `lbrn2_flip_y = off` says otherwise: the direction was never confirmed with a real part, and every reading says so in its notes. `phoenix-laser text OUT.nc --text 'N{counter:4} {name}' --csv FILE.csv` (or `--counter START,STEP,COUNT`, or `--counter-project PROJECT.lbrn2`) writes one program for each row of a CSV file, all checked before the first is written, and `--preview` shows the text of each row without writing. `cargo run --release --example lbrn2_survey -- FOLDER` reads every `.lbrn2` file of a folder and says which are read, which are not and why, and which elements and attributes the files hold that the reader does not use.
* **Test files, the older project format and presets as text** (`src/testfiles.rs`, `src/presets.rs`, `src/dxf.rs`, `src/lbrn2.rs`): the DXF reader draws the outline of a `HATCH` and of a `SOLID`; `.lbrn` projects (the older format, with the paths written as `V` and `P` elements) are read like `.lbrn2` ones and their texts are drawn with the stroke font; `--project-layers` gives the layers of a project their power, speed and passes on the command line; `calibrate` takes ranges (`--powers 20:80:20`); `phoenix-laser matrix` writes the power-against-speed matrix as a project with a layer for each pair; `phoenix-laser ytest` writes the project that shows which way the y axis points; a book of presets is kept as text and listed by `phoenix-laser presets`. Nothing has been burnt: the matrix and the test of the y axis have not been opened in another program.
* **The window of panels** (`src/panels.rs`, `src/gui.rs`): the window is the docking frame of the suite (`eh3d-dock`): thirteen panels (attachments, view, layers, settings of the work, properties, library, materials, framing, machine, simulation and time, job, report and console) that can be taken away, put back, moved, tabbed, floated, folded and maximised; four workspaces for tasks, not for levels of experience (Prepare, Run, Review and Compact); a menu bar with File, Edit, View, Tools, Window and Help; and, outside every panel so that no workspace can hide them, the stop of the job and the state of the interlocks. The arrangement is kept in the settings file as lines that start with `dock.`, which the reader of the settings leaves alone. The panels, the workspaces and the menus are data with tests; the window has not been looked at on a screen by a person.
* **A ribbon with four views** (`src/gui/ribbon.rs`, `src/gui/ribbonui.rs`, `src/gui/ribbonwin.rs`): **Prepare**, **Review**, **Run** and **Machine**, one for each task, take the place of the old bar of buttons. Every button has a drawing made for this program and its words, in the crimson of the program, answers the pointer and is there only when it does something. The emergency stop is the first button of every view, above every window, and it is pressed while a job on the server is followed or the settings name the server and the machine; pause and resume of that job are in the ribbon too. What does not exist yet is listed in a window of its own with nothing to press (`docs/NOT_YET.md`). It is built and tested without a screen; it has not been looked at on a screen.
* **Presets linked to the layers, the live adjustment and the job log in the window** (`src/winpresets.rs`, `src/winlive.rs`, `src/winjournal.rs`, `src/gui/toolwin.rs`): a book of presets is read from and written to a file of its own (never over another file), a preset is copied into a layer or linked to it (the window says when a linked layer was changed by hand) and a change of a preset reaches every layer linked to it or none. The live adjustment writes a lowered power and speed into the table of layers; it raises them only when `[live]` lets the range go over 100 %, after a confirmation for the percents typed, and never over the limits of the machine or of the server. The job log adds a line for the exact program that was worked out, with the verdict of the check; a line says what a person says was burnt and proves nothing. The button "Send to the running job" (and `server adjust`) asks the server to change the job that runs, inside the bounds that the server gives for it and after a confirmation of what raises the power or slows the head; it is tried on a stand-in of the server only. Built and tested without a screen; not looked at on one yet. With `[presets] book` in the settings file (on by default: a file in your settings folder) the window reads that book, writes every link into it and gives the linked layers their values again when a drawing is opened.
* **Starting points from the common database of materials** (`src/commonmat.rs`, feature `common-machining`): a material, a kind of laser (diode or CO2), cut or engrave, the power of the laser in watts and the thickness give the power, speed and passes that the common database has, exactly as it has them, with the note that nobody tried them on a machine always in sight, and the reasons when the material must not meet a laser (then there is no answer). Outside the range the database knows there is no answer either, never a guess. The feature is on by default (the build is pinned to a release of EH3D-COMMON that has the module `machining`); `--no-default-features` leaves it out.
* **Sub-layers** (`src/sublayers.rs`, `[sublayer LAYER/LABEL]` in the settings file): a layer can be worked more than once, for example a fill and then an outline, each pass with its own mode, power, speed, passes, focus step and hatch. A sub-layer starts from the settings of its layer and is held by the limits of the machine like a layer is (an error names the layer and the label, and nothing is lowered in silence); the work goes engraving first and cutting last, each kind by its `order`, and `layers` lists the passes with their time. The server receives the layers only, and says so.
* **Where the work goes, its frame and its time** (`src/job.rs`, `[job]` in the settings file): the work is placed by one of the nine points of its box (`anchor`), or kept where it was drawn with `align = page`; the frame of the work is its box with the margin of `[frame]`, traced with the laser off and refused when it would leave the bed; the time is a range, from every move at its own feed with no braking to the time of the preview with the braking at every corner at `accel_mm_s2`, and the passes are in both.
* **Presets and the live adjustment** (`src/presets.rs`, `src/live.rs`, `[live]` in the settings file): a preset of a material and a thickness is assigned to a layer (a copy) or linked to it (the layer follows the preset; a change says which layers it reached and is refused as a whole if one of them cannot take it). The values of the common database are used as they are, marked as not tried on a machine, and the second figures of other sources are not used unless they are asked for. The live adjustment of power and speed is a calculation held by four limits (its own range, which never raises a value by default, the machine, the server and the pilot) that says which limit held a value; nothing is sent to a machine.
* **The report in the window** (`src/window.rs`): the report of `phoenix-laser report` can be made from the program the window has worked out, in the language of the window, and it is dropped when anything changes.
* **Ordered dithering** (`src/dither.rs`): `--dither bayer` (also in the window) decides each dot by its own place and grey with an 8 x 8 Bayer matrix, so the pattern is regular and the same grey always burns the same dots; the tests check that each level of the matrix appears once and that the darkness of a grey is kept.
* **A check that reads like the controller** (`src/preview.rs`, `src/verify.rs`): spaces inside a number count for nothing; `M3` left on while the head waits, pauses or ends, a `$` command inside a program, a part that cannot be read, `G93`, the M codes other controllers use for a laser, characters GRBL obeys at once and a program too long to be read whole make `verify` fail, and no other note can push a danger out of the report. It also fails what the controller would refuse (comments in brackets do not nest, words it does not know, words that cannot share a line, a line too long, a checksum), a move after `M2`, and writing what the controller keeps (`G10`, `G28.1`, `G30.1`); the commands and the window write no program that fails the check (`src/gate.rs`), and a power is never written above the one asked.
* **Settings of the controller and alarms** (`src/grblset.rs`, `src/grblcodes.rs`): `phoenix-laser controller` compares a saved answer to `$$` with the machine (laser mode, full power `$30`, least power, inches, travel), `verify --controller` adds it to the verdict and `phoenix-laser explain` says what an alarm or an error means, in the eight languages; nothing is sent to a machine, and no listing or alarm of a real controller has been tried.
* **First run at a laser** (`src/testcli.rs`): `phoenix-laser checklist` lists, in the eight languages, the steps a person does before the first burn (extinguisher, goggles, emergency stop, interlocks, settings of the controller, the check, the frame, a first burn at the lowest power); it only prints and checks nothing. It has a step for the forbidden zones, and `--sign NAME --journal LOG` notes in the journal that a person signed the list; `[interlocks] require_first_run` (off by default) then keeps anything from being sent until `first_run = done` is written.
* **Cooling, the class of the laser and a camera over the bed** (`src/guard.rs`, `src/report.rs`, `src/camera.rs`): `[interlocks] require_cooling` (off by default) stops a send, a test fire and `verify` unless `cooling = on`; `[machine] laser_class` is told in the report, which always warns of goggles, fumes, fire and that the program is not a safety system; `phoenix-laser camera` calibrates the perspective and the lens of a camera from a picture of a board of dots (`[camera]`) and redraws a picture as seen from straight above for `align`. It reads picture files only: no camera was used, the pictures of the tests are simulated. The window has a **Camera** panel, a simulator: it draws a simulated picture of the board (never one from a camera), calibrates it, shows it as seen or from straight above, and draws the edge of the bed and the box of the work over it (`src/wincamera.rs`).
* **Macros and a view for orange goggles** (`src/macros.rs`, `src/window.rs`): `[macros] file` (none by default) gives the window buttons that send lines of your own to the machine of the server; only moves with `G0`, dwell, units and air pass, so no macro can turn the laser on, and each press has to be armed first. `[machine] preview_theme = goggles_450nm` (or a tick in the window) draws the preview without blue, for a 450 nm diode. Simulator only: nothing was tried on a controller or looked at through goggles.
* **Step and repeat, journal of jobs and changes of the controller** (`src/repeat.rs`, `src/journal.rs`, `src/grblset.rs`): `phoenix-laser repeat` copies a drawing in a grid with a free gap and writes it as SVG or DXF, to be cut like any other drawing; `phoenix-laser journal` notes, only when asked, the SHA-256 of a program, whether it passes the check, the material and who noted it, and finds that exact program again; `controller --compare` lists what changed between two saved answers to `$$`, the settings of the beam first. A line of the journal is not a proof that anything was burnt, and nothing was tried on a machine. With `[journal] auto = on` in the settings (off by default) a line is also noted on its own after a program is written or sent; a file that is not a journal is never written over.
* **Pictures in more formats and a series from the text of a project** (`src/picfmt.rs`, `docs/lbrn2.md`): a BMP (also run-length coded), the first picture of a GIF and a JPEG (sequential or progressive) are read as pictures, in a project and by `engrave`, with decoders written for this program (PBM, PGM, PPM, PAM, TGA, QOI and TIFF files are read too; an arithmetic or lossless JPEG and any other format are refused with a code); `engrave --crop LEFT,TOP,RIGHT,BOTTOM` cuts a percent of each edge away; the gamma, the contrast and the brightness of a picture of a project and the dither of its layer are used when the command line and the material say nothing; and `phoenix-laser text --project-text PROJECT.lbrn2 --csv FILE.csv` makes a series from the text of a project, whose places such as `{NAME}` name the columns of the file. The decoders were tried on pictures made for the tests only.
* **Nesting and the settings of the controller through a port** (`src/nest.rs`, `src/grblport.rs`): `phoenix-laser nest` lays the parts of a drawing (a closed outline with everything inside it) out on a sheet in rows of boxes, with a gap and a margin and a quarter turn when allowed, and writes an SVG or a DXF; a part that does not fit is an error and nothing is written. The window has a Nest button (with a drawing open) with the same boxes (`src/winnest.rs`): the result is a file of its own that can be opened from the same window. `phoenix-laser grbl` reads the settings of a GRBL controller (`$$`) and writes a few, the laser mode `$32` among them, through a network port or a simulator in memory: only `$$`, `?` and `$N=V` are ever sent, a write is asked for twice and a setting of the beam or of the motion a third time, the controller has to be idle and what is written is read back. A serial port is opened only by a build with the feature `serial` (the released packages have it; a build from source takes `--features serial`), and it stays off until `[grbl] serial = on` and `--confirm-open` at every use, because it may restart the controller; `grbl ports` lists the ports. Nothing was tried on a real controller or serial port. `phoenix-laser nest --by shape` lays the parts out by their outlines (a small part goes into the notch of a larger one, never into a hole). `--in-holes` (off by default) first puts small parts into the empty holes of larger ones. `phoenix-laser rotary` (`src/rotary.rs`) plays a program on a simulated roller that takes the place of the Y axis and says how far round the work it goes, how fast the roller turns and the `$101` the work needs; with `--roller-diameter` the work lies on two rollers, and it writes nothing unless `--write OUT.nc` asks for a stretched copy of the program; nothing was tried on a real rotary.
* **Air assist, post-processors, holes and more pictures** (`src/cut.rs`, `src/postproc.rs`, `src/nest.rs`): `air_command = m7|m8` in `[machine]` together with `air = on` in a layer writes `M7` or `M8` and `M9` round that layer (both off by default). `phoenix-laser post` writes a program again for Smoothieware or Marlin, or for a description of your own that is data only and cannot turn the laser on; it sends nothing. `nest --in-holes` puts small parts into holes. A JPEG with one scan for each component and a TIFF in CMYK or in 16-bit colour are read too. Nothing was tried on a machine or a controller. In the window, the table of layers has an **Air** box for each layer, unticked unless the settings ask for the air; it writes the same words, the choices are saved with the `.eh3d` project (an older project reads as before) and, with no `air_command`, the window says that no word is written.
* **The fill pattern of a DXF hatch** (`src/dxf.rs`, `[read] dxf_hatch_fill`): with the setting on, the lines of the pattern of a `HATCH` (angle, base point, spacing and dashes, the rotation and the scale of the pattern, holes by the even-odd rule) are drawn inside its outline as strokes of its layer; it is off by default because every line is burnt, and a solid fill is not hatched.
* **More of a drawing, and changes from the command line** (`src/hpgl.rs`, `src/reshape.rs`, `src/text.rs`): HP-GL plot files (`.plt`, `.hpgl`) are drawings with a layer for each pen; the stroke font has the accented capitals and the signs of labels; aligned, fitted and middle DXF texts, block attributes and curved hatch edges are drawn; SVG texts keep their lines, and style rules that look around an element and `currentColor` are followed. `--only-layer`, `--skip-layer`, `--scale`, `--turn` and `--flip` change a drawing as it is read, `nest --copies N` lays copies of a part out, and `layers --json` and `objects --json` give the lists to another program. Tried on files written for the tests; nothing was burnt.
* **More of series, pictures and layouts** (`src/series.rs`, `src/series_cli.rs`, `src/picmore.rs`, `src/nest.rs`, `src/rotary.rs`): `text`, `qr` and `barcode` make a series with dates and times, counters in hexadecimal, base 36 or letters, a choice of rows, file names taken from a column, all the rows on one sheet with their quantities and a counter kept in a file. `engrave` turns, mirrors or sizes a picture by its height, and the orientation a photo records is applied. `nest` fills a sheet with copies, goes on to further sheets and leaves the zones of the settings free. A zone can have a margin (`margin_mm`), and `matrix` refuses squares over the power or speed limits. Tried on files written for the tests; nothing was burnt.
* **Dynamic or constant power** (`src/lasermode.rs`): `laser_mode = m4|m3` in `[machine]`, in a profile or in the window. `M4` is the default; with `M3` the programs get run-ups and run-outs with the laser off, the check notes where constant power burns more, and the controller must be in laser mode (`$32=1`) in both. Not tried on a machine.
* **Tests of the line spacing and the beam width** (`src/calibrate.rs`): `phoenix-laser interval` fills a row of squares at different spacings and `phoenix-laser kerf` cuts a rectangle into strips whose gap gives the width of the beam; both are written only when they pass the check, and nothing has been burnt.
* **At the machine and after a test** (`src/winshop.rs`, `src/libedit.rs`): the window reads a saved answer to `$$` and then writes and sends nothing it speaks against, explains alarms and holds the extra passes of the layers; `report --controller` says what the controller answered or that it was not read; `record` and `merge` grow a library of materials without writing over anything unasked; a cut can be perforated (`perf_cut`, `perf_gap`) and lines drawn twice cut once (`merge_doubled`). The switch `s_max_mismatch_warns` (off) lets a different `$30` be a warning: a wrongly scaled power can burn more than asked. Nothing was tried on a machine. The window can also repeat the drawing in a grid and write its extra passes into the settings file; `server vector` sends tabs or a perforation when the server says it takes them.
* **More dithering, and lines cut twice** (`src/dither.rs`, `src/cut.rs`): Jarvis, Stucki, Sierra and Burkes (also in the window), and a warning when pieces of a cut layer are drawn twice. Two screens of clustered dots, `halftone` (a square grid) and `newsprint` (turned 45 degrees), are two more ways, also in the window; nothing has been burnt with them.
* **How the lines of a picture are burnt** (`src/raster.rs`, `[raster]` in the settings file): `engrave --grayscale` gives each dot a power between a least one and the one of the engraving, `--one-way` runs every line the same way, `--scan-offset` shifts the returning lines, `--dot-correction` takes the width of the beam off each run, `scantest` writes squares to choose the offset and `preview --density` draws the dose of each cell. All are off by default; nothing was burnt.
* **The tone curve** (`src/tone.rs`): before the dots are made the grey levels can be stretched to the full range (`--auto-level`), given more or less contrast and brightness, bent with a gamma or inverted, with one table of 256 entries; with the default values the picture is not changed at all.
* **A checked G-code:** the program of a drawing is checked line by line before it is given: no laser on during a rapid move or at no speed, no `S` above full power, no move outside of the bed, `M5` at the end; the file is never written over the drawing or the settings it comes from.
* **Projects of the suite** (`src/eh3dfile.rs`, `docs/eh3d-project.md`): `phoenix-laser project` keeps the work in the branch `laser/` of an `.eh3d` project, one file with a branch for each program: `save` puts the drawing, the settings, the library of materials and the programs there; `import` keeps a drawing of another program (LBRN2, LBRN, SVG or DXF) byte for byte with a report of what was read, what was not and what is lost on export; `take` copies an outline or a mesh from another branch, such as `cad/`, with the hash and the format of its source, so `list` and `open` say when it is out of date; `open` and `extract` write files without writing over any. Only `laser/` is written: every other branch, known or not, keeps its bytes. It has only been tried with made-up projects.
* **The project in the window** (`src/suitewin.rs`, `eh3d_project::suiteview`, `docs/eh3d-project.md`): File > Suite project (.eh3d) opens a project, saves it and saves it under another name keeping every branch, imports a file keeping the original, takes a file of another branch, extracts a branch and lists the branches. What is out of date and what is signed stays in sight; before a project that was not opened there, a branch that changed since it was read or a signature is written over, the window asks (Escape says no and Enter does not write). Opening a project never loosens the limits, the interlocks or the server of the person's own settings, and a settings file with the token of the server is not put into a project. The logic is tested without a screen; the entries have not been tried on a screen by a person. A project that another program saved since it was read here is not written over, also when it was saved while a question waited: the window says so and offers to read it again or to save under another name.
* **Your own keys, and files changed outside** (`src/userkeys.rs`, `src/outside.rs`): a line `key.<entry> = <shortcut>` (or `none`) in the settings file changes the key of an entry of the menus, for example `key.tools.compute = Ctrl+K`. A key needs Ctrl or Alt, or is a function key; the stop stays on F12 and Escape, and a line that takes the key of another entry or of the frame is refused and the window says why. The lines are read when the window opens. If the settings file, the book of presets, a file of objects or a G-code already written was changed by something else since the window read or wrote it, the order to save writes nothing and names the file; given again, it writes. Not tried on a screen by a person.
* **Attachments of the project** (panel «Attachments», the crate `eh3d-attachpanel` of EH3D-COMMON): it is in View and in File > Suite project, over the project the window works on. The data sheets, manuals and any other file kept in the `.eh3d` project are listed, attached (a file or only a link), linked to a part, extracted and removed after a question, and shown beside the list (PDF pages, pictures, text and the text of office documents). Programs, scripts, files with macros, compressed archives, HTML, SVG and unknown kinds ask before they leave the project; a program or a script is never opened, nothing is downloaded and a settings file with the token of the server is not attached. The package carries the PDF library (PDFium) with its licences. Not tried on a screen by a person. A file can be dropped on the panel, and its limits are read from the settings file (`attachments.max_mb`, `viewer.max_*_mb`).

## 🧩 Role in EH3D

EH3D-PHOENIX-LASER is one program of the EH3D Fabrication Suite. It works as a library and a command line and, built with `--features gui`, as a window in the look the other programs of the suite share. It reads and writes plain files, so it can be used on its own or between the other programs.

## 🏛️ Architecture

<p align="center">
  <img src="images/architecture.svg" alt="EH3D-PHOENIX-LASER architecture: who uses it, what it holds and what it depends on" width="100%">
</p>


How the parts of this repository fit together: who uses it, what it holds and what it depends on. The picture is drawn from `docs/architecture.json` and checked against the code.

## 🖼️ Screenshots

These pictures are taken by the program itself with `--shot` (see Quick start).

<p align="center">
  <img src="images/screens/window-vector.png" alt="Cutting a drawing: the path of the laser over the plate of the examples, with the table of layers under it" width="100%">
</p>

<p align="center">
  <img src="images/screens/window-engrave.png" alt="Engraving a picture: the dots of the gradient of the examples coloured by their power" width="100%">
</p>

<p align="center">
  <img src="images/screens/window-run.png" alt="The machine panel: the saved answer of the controller, its switch and the box that explains an alarm" width="100%">
</p>

## ✨ Features

* **A library and a command line:** every command of `phoenix-laser` is a function of the library, so another program of the suite can call it without starting a process.
* **Strict command line:** an option that is written wrong (`--powr`) or a word too many is an error that names it, not something to ignore; the program would otherwise make its output with the default values.
* **Tests with damaged input:** the tests also feed empty files, garbage, huge numbers and cut files, and none of them may panic.
* **No guessing:** a value that does not make sense is an error that says which value and why, never a result that only looks right.
* **No unsafe code:** `#![forbid(unsafe_code)]` in the library and the program.

## 🔒 Security & Safety

| Threat | Defense |
|---|---|
| A damaged, truncated or empty file | no panic: the tests cut valid input at every position and feed garbage |
| A number that makes no sense (negative, not finite, absurdly large) | refused with an error that names the value; nothing is rounded into something plausible |
| Unsafe memory use | plain safe Rust with `forbid(unsafe_code)` |
| A hostile drawing (scripts, declared entities, deep nesting, millions of points, huge numbers) | scripts, images and links are never run or fetched; a declared entity is an error; the size, the depth, the elements, the shapes, the points and the pieces of a curve are limited; a shape with a point out of range is left out |
| A program that could turn the laser on at no speed or above full power | every program is checked line by line before it is given, and one that fails is not written |
| A power higher than the machine or the material should get | the limit of power (`max_power_percent`, `--max-power`) refuses a program over it with an error that names the layer or the option; it is never lowered without a word |
| A library of materials that is broken or huge | the file is limited in size and in number of materials; a value out of range, an unknown key or a name used twice is an error that names the line; the output is never written over it |
| A G-code program from somewhere else that is read before it is run | the preview only reads text, with a limit on its size, never runs or fetches anything, ignores numbers that are absurd and warns of the laser on during a rapid move, no feed, power above full, work outside the bed and no end |
| The laser turning on just to position the work | the frame is traced with the laser off (no power set, the spindle never on); a pilot power needs `--confirm-laser-on` on every run, even when the settings file asks for it, stays at or under the cap (5 % unless `max_pilot_percent` says another), under the limit of power and is turned off before the program ends |
| A head sent the wrong way in Z by a focus test | the step of the height has no default and the test is refused until the person gives it; the program says that it moves Z, the range is limited (50 mm in all), the head returns to the first height and the power obeys the limit of power |
| A text that is too long, too tall or too strong, or that would burn outside of the bed | only the characters of the font are accepted (a letter it has not is refused, never skipped), the number of characters, the height, the power and the speed are held between limits that the settings can narrow, work outside of the bed is refused instead of cut down, and the text is never written into a comment of the program |
| Data that does not fit in the QR code, a symbol that is too big, too dense or too strong, or one that would burn outside of the bed | the version, the number of bytes, the size, the number of burning moves, the power and the speed are held between limits that the settings can narrow, and anything over them is refused instead of cut down or shrunk; the data is never written into a comment of the program |
| The output file chosen over the drawing or the settings it is made from | refused, in the window and in the commands |
| A program sent to a server, a token that could be seen, or a machine that was stopped and started again | the program is checked against the limits of the machine before it leaves and one that fails is not sent; the token is never printed (not in a message, not in a `Debug`), comes from the settings file or the environment and travels in the clear over plain HTTP, so it is for a network you trust or a tunnel (the program says so when the address is public); the stop is the emergency stop, which latches the machine until an administrator releases it, and a latched machine is not sent a program |

**What is not defended:** a result that was produced cleanly is not a verified result. Nothing here knows the limits of a machine. Report a vulnerability privately (see [SECURITY.md](SECURITY.md)).

## 🔌 Interfaces

The library is `eh3d_phoenix_laser` (`use eh3d_phoenix_laser::...`); the command line is `phoenix-laser`. The commands are these; each prints its result on the standard output and reports an error on the standard error with a non-zero exit code. There is no network access.

```text
phoenix-laser engrave IMAGE OUT.nc --width-mm 50 [--dot-mm 0.1] [--feed 3000] [--power 50] [--smax 1000] [--replace]
              [--dither fs|atkinson|threshold|bayer|jarvis|stucki|sierra|burkes|halftone|newsprint] [--threshold 128] [--overscan MM|auto] [--accel 1000] [--origin X,Y] [--dry-run]
              [--gamma 1] [--contrast 0] [--brightness 0] [--invert] [--auto-level] [--crop LEFT,TOP,RIGHT,BOTTOM] [--turn 90|180|270 | --flip horizontal|vertical] [--height-mm H] [--max-power 100] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
              [--grayscale [--min-power P]] [--one-way] [--scan-offset MM] [--dot-correction MM]
              [--material NAME --materials FILE]
phoenix-laser calibrate OUT.nc --powers 20,40,60,80|20:80:20 --feeds 1000,2000,3000|1000:3000:1000 [--smax 1000] [--max-power 100] [--max-speed MM/MIN] [--config FILE] [--profile NAME] [--replace]
phoenix-laser calibrate OUT.nc --material NAME --materials FILE [--steps 5] [--spread 40] [--labels|--no-labels] [--label-mm 3] [--smax 1000] [--max-power 100] [--max-speed MM/MIN] [--config FILE] [--profile NAME] [--replace]
phoenix-laser matrix OUT.lbrn2 --powers 20:80:20 --feeds 600:2400:600 [--square-mm 8] [--gap-mm 3] [--outline] [--max-power 100] [--max-speed MM/MIN] [--config FILE] [--profile NAME] [--replace]
phoenix-laser ytest OUT.lbrn2 [--replace]
phoenix-laser presets BOOK.cfg [--lang CODE]
phoenix-laser text OUT.nc --text TEXT | --project-text PROJECT.lbrn2 [--text-number N] [--csv FILE.csv] [--counter START[,STEP[,COUNT]] | --counter-project PROJECT.lbrn2] [--preview] [--height-mm 10] [--spacing 25] [--line-spacing 50] [--power 20] [--feed 1000] [--passes 1] [--max-minutes 240] [--align left|center|right] [--mirror] [--origin X,Y] [--bed X,Y] [--smax N] [--fit-width MM] [--replace]
                [--counter-file FILE [--counter-step N] [--counter-count N]] [--rows FIRST-LAST] [--name-by COLUMN] [--sheet COLUMNS[,GAP[,GAP_Y]] [--qty-column COLUMN]] [--date YYYY-MM-DD] [--time HH:MM]
                [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
phoenix-laser qr OUT.nc --text DATA [--ecc L|M|Q|H] [--module-mm 1] [--line-mm 0.1] [--power 20] [--feed 1000] [--passes 1] [--max-minutes 240] [--invert] [--border-modules 0] [--overscan-mm 0] [--mirror] [--origin X,Y] [--bed X,Y] [--smax N] [--print] [--replace]
                [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
phoenix-laser barcode OUT.nc --text DATA [--module-mm 0.4] [--height-mm 10] [--line-mm 0.1] [--power 20] [--feed 1000] [--passes 1] [--max-minutes 240] [--mirror] [--origin X,Y] [--bed X,Y] [--smax N] [--replace]
                [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
phoenix-laser marks OUT.nc --size W,H [--origin X,Y] [--arm-mm 5] [--margin-mm 0] [--power 10] [--feed 1000] [--passes 1] [--centre-cross|--no-centre-cross] [--bed X,Y] [--smax 1000] [--max-power 100] [--max-speed MM/MIN] [--config FILE] [--profile NAME] [--replace]
phoenix-laser info IMAGE
phoenix-laser cut DRAWING OUT.nc [--config FILE] [--project-layers] [--power P] [--speed MM/MIN] [--passes N] [--focus-step MM] [--kerf MM] [--kerf-side none|auto|inside|outside] [--replace]
              [--tabs N] [--tab-width MM] [--smax N] [--overscan MM] [--origin X,Y] [--bed X,Y] [--max-power P] [--max-speed MM/MIN] [--profile NAME] [--material NAME --materials FILE] [--presets BOOK.cfg] [--dpi N] [--tolerance MM] [--dry-run]
              [--objects FILE] [--object ID=key:value,...] [--object-excess reject|clamp]
phoenix-laser vector DRAWING OUT.nc [the options of cut] [--angle DEG] [--spacing MM] [--cross|--no-cross] [--replace]
phoenix-laser layers DRAWING [--config FILE] [--project-layers] [--dpi N] [--accel MM/S2]
phoenix-laser objects DRAWING [--config FILE] [--dpi N] [--tolerance MM]
phoenix-laser split DRAWING OUT.nc --zone W,H [--dry-run] [the options of cut] [--replace]
phoenix-laser convert DRAWING OUT.svg|dxf [--config FILE] [--dpi N] [--tolerance MM] [--replace]
phoenix-laser outline DRAWING OUT.svg|dxf --offset MM [--layer NAME] [--name NAME] [--outline-only] [--config FILE] [--dpi N] [--tolerance MM] [--replace]
phoenix-laser repeat DRAWING OUT.svg|dxf --grid COLUMNSxROWS [--gap MM[,MM]] [--config FILE] [--dpi N] [--tolerance MM] [--replace]
phoenix-laser nest DRAWING OUT.svg|dxf --sheet WIDTH,HEIGHT [--gap MM] [--margin MM] [--rotate none|quarter] [--by box|shape] [--in-holes] [--copies N] [--fill] [--sheets N] [--keep-out] [--json] [--config FILE] [--dpi N] [--tolerance MM] [--replace]
phoenix-laser post PROGRAM.nc OUT --post smoothie|marlin|FILE [--config FILE] [--profile NAME] [--replace]
phoenix-laser rotary PROGRAM.nc --diameter MM [--steps-per-rev N] [--y-steps N] [--max-rpm N] [--roller-diameter MM] [--write OUT.nc [--config FILE]] [--json] [--replace]
phoenix-laser grbl ports | read|write|laser-mode on|off --address HOST:PORT | --serial PORT --confirm-open | --simulator [--set NUMBER=VALUE ...] [--save FILE] [--timeout S] [--confirm-write] [--confirm-dangerous] [--config FILE] [--profile NAME] [--replace]
phoenix-laser trace IMAGE OUT.nc --width-mm W [--threshold 128] [--invert] [--simplify MM] [--min-area MM2] [--engrave] [the options of cut] [--replace]
phoenix-laser materials FILE
phoenix-laser record LIBRARY --material NAME [--power P] [--speed MM/MIN] [--passes N] [--kerf MM | --gap MM [--strips 10]] [--replace] [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
phoenix-laser merge LIBRARY OTHER [--keep-mine|--take-theirs|--keep-both]
phoenix-laser focus OUT.nc --z-step MM [--z-start MM] [--steps 9] [--length 10] [--spacing 2] [--feed 1000] [--power 30 | --powers 10,20,30] [--smax 1000] [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME] [--replace]
phoenix-laser frame OUT.nc --size W,H | --gcode PROGRAM.nc [--origin X,Y] [--margin MM] [--feed 3000] [--laps 1] [--bed X,Y] [--smax N] [--replace]
              [--pilot P --confirm-laser-on] [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
phoenix-laser verify PROGRAM.nc [--config FILE] [--profile NAME] [--smax N] [--max-power P] [--max-speed MM/MIN] [--bed X,Y] [--overscan-mm MM] [--accel 1000] [--expect-sha256 HASH] [--controller SETTINGS.txt] [--json]
phoenix-laser report PROGRAM.nc [--config FILE] [--profile NAME] [--lang CODE] [--material NAME --materials FILE] [--controller SETTINGS.txt]
phoenix-laser controller SETTINGS.txt [--compare OLDER.txt] [--config FILE] [--profile NAME] [--smax N] [--bed X,Y] [--lang CODE]
phoenix-laser journal add LOG PROGRAM.nc [--material NAME] [--who TEXT] [--note TEXT] [--config FILE] [--profile NAME] [--lang CODE] | list LOG | check LOG PROGRAM.nc
phoenix-laser explain ALARM:n|error:n [--lang CODE]
phoenix-laser checklist [--lang CODE] [--sign NAME --journal LOG]
phoenix-laser camera simulate OUT.pgm [--config FILE] [--size-px W,H] [--tilt T] [--k1 K] [--k2 K] [--dot-mm D] [--lang CODE] [--replace]
phoenix-laser camera calibrate PICTURE OUT.cal [--config FILE] [--threshold 128] [--lang CODE] [--replace]
phoenix-laser camera rectify PICTURE CALIBRATION OUT.pgm --px-per-mm S [--bed W,H] [--config FILE] [--lang CODE] [--replace]
phoenix-laser interval OUT.nc --spacings 0.08:0.2:0.02 --power P --feed MM/MIN [--square-mm 8] [--gap-mm 3] [--label-mm 2|--no-labels] [--smax N] [--max-power P] [--max-speed MM/MIN] [--bed X,Y] [--config FILE] [--profile NAME] [--replace]
phoenix-laser kerf OUT.nc --power P --feed MM/MIN [--strips 10] [--strip-mm 5] [--height-mm 20] [--passes 1] [--smax N] [--max-power P] [--max-speed MM/MIN] [--bed X,Y] [--config FILE] [--profile NAME] [--replace]
phoenix-laser kerf --gap MM [--strips 10]
phoenix-laser scantest OUT.nc --offsets -0.2:0.2:0.05 --power P --feed MM/MIN [--square-mm 8] [--gap-mm 3] [--line-mm 0.2] [--label-mm 2|--no-labels] [--smax N] [--max-power P] [--max-speed MM/MIN] [--bed X,Y] [--config FILE] [--profile NAME] [--replace]
phoenix-laser settings [--json]
phoenix-laser project list FILE.eh3d [--json]
phoenix-laser project save FILE.eh3d [--drawing D] [--config FILE] [--materials FILE] [--program P.nc] [--name NAME] [--id ID]
phoenix-laser project import FILE.eh3d DRAWING [--name NAME] [--id ID]
phoenix-laser project open FILE.eh3d [--into DIR] | take FILE.eh3d BRANCH NAME | extract FILE.eh3d BRANCH DIR
phoenix-laser preview PROGRAM.nc [OUT.svg] [--accel 1000] [--rapid 6000] [--smax N] [--laser-watts W] [--bed X,Y] [--width-px 900] [--density CELL_MM] [--config FILE] [--profile NAME] [--replace]
phoenix-laser align PICTURE.pgm|png --size W,H --px-per-mm S [--origin X,Y] [--arm-mm 5] [--margin-mm 0] [--centre-cross|--no-centre-cross] [--threshold 128] [--max-shift-mm 20] [--max-angle-deg 5] [--replace]
              [--config FILE] [--profile NAME] | --simulate OUT.pgm --size W,H --px-per-mm S [--shift DX,DY] [--turn DEG] [--picture-px W,H]
phoenix-laser server status|release [--address HOST:PORT] [--machine ID] [--config FILE] [--profile NAME]
phoenix-laser server send PROGRAM.nc [--name TEXT] [--follow] [--authorize HASH] | job|pause|resume|stop JOB [--address HOST:PORT] [--machine ID] [--config FILE] [--profile NAME]
phoenix-laser server vector DRAWING.svg|dxf [--name TEXT] [--follow] [--authorize HASH] [--address HOST:PORT] [--machine ID] [--config FILE] [--profile NAME] [--material NAME] [--power P] [--speed MM/MIN] [--passes N]
phoenix-laser server test-fire --power-percent P [--seconds S] --confirm-fire [--authorize HASH] [--address HOST:PORT] [--machine ID] [--config FILE] [--profile NAME]
phoenix-laser server adjust [--power-percent P] [--speed-percent S] [--confirm-raise] [--address HOST:PORT] [--machine ID] [--config FILE] [--profile NAME]
phoenix-laser server material-tests [--material NAME] | material-test-add TEST.json [--address HOST:PORT] [--config FILE] [--profile NAME]
phoenix-laser [gui] [FILE]                       the window (a build with --features gui); with no arguments it opens
```

`DRAWING` is an SVG or a DXF file. `cut` follows the contours (the inside ones first); `vector` fills the closed shapes with lines and follows the open ones; both take the settings of every layer or colour from `--config FILE` (see [docs/vector-settings.md](docs/vector-settings.md)) and an option of the command line changes them for all the layers. `layers` lists the layers of a drawing with what would be done with each. `convert` writes a drawing again as a plain SVG or DXF (chosen by the extension of the output, never over the drawing it reads), so another program can open what this one understood.

## ⚙️ Configuration

The engraving of a picture is set with arguments of the command line (see Interfaces) and every default is written in the help of the command (`phoenix-laser help`). Cutting and engraving a drawing is set with a settings file (`--config FILE`, or "Load settings" in the window): the limits of the readers, how a file is read, the order of the cuts, the machine and, for each layer or colour, the mode (cut, engrave or skip), the power, the speed, the passes, the step of the focus, the width of the beam and its side, the bridges and the hatch. Every key, its default and its range are in [docs/vector-settings.md](docs/vector-settings.md) and an example is in `examples/plate.cfg`; a key that is not known or a value out of range is an error that names its line. The fixed limits of the picture reader live in the code as named constants and are covered by tests. `phoenix-laser settings` lists every setting (section, key, kind of value, default and whether it is a safety setting) as text, or as JSON with `--json`, for another program to read.

## 🚀 Quick start

You need a stable Rust toolchain (1.88 or newer). The repository EH3D-COMMON must be cloned beside this one: the reader of pictures is taken from it by path.

```bash
cargo build --release
cargo test
cargo run --release -- engrave examples/gradient.pgm examples/gradient.nc --width-mm 16 --dot-mm 0.5 --overscan auto --replace
cargo run --release -- cut examples/plate.svg examples/plate.nc --config examples/plate.cfg --replace
cargo run --release --features gui   # the window
cargo run --release --features gui -- --shot screen.png examples/plate.svg   # a picture of the window
```

To take a picture of the window without opening it by hand, run it with `--shot FILE.png` (also `--size WxH`, `--theme forge|dark|light`, `--wait N`, `--window NAME`, `--lang CODE`, `--open FILE`, `--replace`): it opens at that size, saves the PNG, keeps no settings and closes by itself (exit code 0 when the file was written, 1 when it was not, 2 for wrong arguments). `--window NAME` shows one window of the program: `engrave`, `calibrate`, `cut`, `focus`, `frame`, `preview`, `trace`, `text`, `qr`, `marks`, `barcode` (that mode is chosen) or `server` (the section for the server is open), so the pictures of the README can show every mode. `--window` also takes `prepare`, `run`, `review` and `compact`, the four workspaces of the panels.

**Help > Tell me about new versions** (off until you turn it on) asks GitHub at most once a day for the latest release and checks its signed record; it downloads and installs nothing and sends nothing about you or your files.

## 🧪 Testing

The suite has 1662 tests (`cargo test`, run on Windows and Linux in the CI). They check the normal cases, the edge cases and damaged input: empty files, garbage and cut files never panic. The CI also runs `cargo fmt --check`, `cargo clippy` with warnings as errors and `python -I tools/ci_validate.py`.

## 🏗️ Build & Release

The version lives in `Cargo.toml` and in `eh3d.project.json`; each version has its entry in [CHANGELOG.md](CHANGELOG.md). `build.bat` / `build.sh` build the program, `test.bat` / `test.sh` run the tests and `run.bat` / `run.sh` run it with a sample. Releases are published on GitHub.

**Downloads:** Ready-made programs for every system are published with each release of this repository: Windows (64 and 32 bits) and Linux (64 bits). Each package, `phoenix-laser-<version>-<system>.zip` or `.tar.gz`, holds the program, the licence, this README, the changelog, the icon and the example files, and comes with its `.sha256` file; the release also lists every file in `SHA256SUMS` and `build-manifest.json`. The releases are listed on the Releases page of the repository.

**Signed and checked:** the packages of a release are signed with the release key of EH3D, and the `.sig` file of each package is published next to it (an OpenSSH signature, namespace `eh3d-release`). Check a download before running it: compare its SHA-256 (`sha256sum -c phoenix-laser-<version>-<system>.tar.gz.sha256`, or `Get-FileHash` on Windows) and verify the signature with `ssh-keygen -Y verify -f allowed_signers -I eh3d-release -n eh3d-release -s <package>.sig < <package>`, where `allowed_signers` holds the line `eh3d-release <key type> <public key of the releases of EH3D>`.

## 📂 Repository Structure

<p align="center">
  <img src="images/repository-structure.svg" alt="Repository structure of EH3D-PHOENIX-LASER" width="100%">
</p>

<details>
<summary>Text version of the tree</summary>

```text
EH3D-PHOENIX-LASER/
├── src/
│   ├── lib.rs                                   the library: what every command uses
│   ├── main.rs                                  the command line: engrave, calibrate, cut, vector, verify, report, convert, settings and more
│   ├── camera.rs                                the calibration of a camera over the bed: lens, perspective, and the simulated board
│   ├── camcli.rs                                the command camera
│   ├── macros.rs                                the macros of the person, which never turn the laser on
│   ├── calibrate.rs                             the test grids: power against feed, the focus ladder and the grid of a material
│   ├── cli_args.rs                              the arguments of the command line, the same file in every small utility
│   ├── grblset.rs                               the saved settings of a controller compared with the machine
│   ├── grblport.rs                              GRBL settings read and written through a port
│   ├── grblcodes.rs                             what the alarms and errors of GRBL mean, in eight languages
│   ├── testcli.rs                               interval, kerf, controller, explain, record, merge
│   ├── repeat.rs                                step and repeat: a drawing copied in a grid
│   ├── nest.rs                                  nesting: the parts of a drawing laid out on a sheet in rows of boxes or by their outlines
│   ├── postproc.rs                              post-processors: a program written again for another firmware, from data only
│   ├── rotary.rs                                the rotary: a program played on a simulated roller in place of the Y axis
│   ├── journal.rs                               the journal of the jobs
│   ├── dither.rs                                from grey levels to dots: threshold, Bayer and six ways of spreading the error
│   ├── density.rs                               the dose that each place of the work gets from a program
│   ├── materials.rs                             the library of materials: power, speed, passes, dots and tone
│   ├── commonmat.rs                             starting points of the common database of materials, as it has them
│   ├── preview.rs                               the preview of a G-code program: its moves, time, dangers and an SVG of the path
│   ├── tone.rs                                  the tone curve of a picture: levels, contrast, brightness, gamma and inversion before the dots
│   ├── trace.rs                                 the contours of a picture: threshold, marching squares and simplified rings, with limits
│   ├── text.rs                                  a line of text burnt with a font of strokes of its own, inside limits
│   ├── qr.rs                                    a QR code of its own, versions 1 to 4 with error correction, burnt by filling its modules
│   ├── barcode.rs                               a Code 128 barcode of its own, burnt by filling its bars with lines
│   ├── gcode_out.rs                             the one way a G-code number is written and the standard header
│   ├── raster.rs                                the engraving line by line: dots to moves, overscan and power
│   ├── safety.rs                                the limit of power, and the rules that keep the laser off while the work is shown
│   ├── guard.rs                                 the forbidden zones of the bed and the interlocks: what a program may not reach
│   ├── server.rs                                the way to the EH3D server: check, send, follow, hold, emergency stop
│   ├── linkpane.rs                              the panel of the server in the window: the boxes, the link and the login
│   ├── shot.rs                                  the picture mode of the window (--shot): its arguments, read and checked without a screen
│   ├── vector.rs                                a drawing once read: shapes in mm, layers, limits and the small geometry
│   ├── verify.rs                                the check of a program: its SHA-256, what it does and a verdict against the limits
│   ├── report.rs                                the report read before a job, in the eight languages
│   ├── flatten.rs                               curves cut into straight pieces within a tolerance (Bezier, arcs)
│   ├── frame.rs                                 the frame of the work (the rectangle traced with the laser off) and the marks at its corners
│   ├── gate.rs                                  no program is written that the check would fail
│   ├── register.rs                              where the work lies: the marks found in a picture, and the simulated camera
│   ├── svg.rs                                   the SVG reader: a safe subset, no scripts, images or entities
│   ├── testfiles.rs                             the power-against-speed matrix and the y axis test, as projects
│   ├── testfire.rs                              the pulses of a held test fire: none is sent once the button is let go
│   ├── dxf.rs                                   the DXF reader: lines, polylines, arcs, circles, ellipses, splines and blocks, with units
│   ├── eh3dfile.rs                              the branch laser of an .eh3d project: save, import, take, open, extract
│   ├── projcli.rs                               the command project of the command line
│   ├── suitewin.rs                              the menu File of the window for an .eh3d project: open, save, import, take, extract
│   ├── lbrn2.rs                                 the reader of LBRN2 project files: layers, shapes, groups and curves
│   ├── lbrn2_pic.rs                             the pictures of an LBRN2 project: base64, PNG, limits, turned as placed
│   ├── picfmt.rs                                pictures in a BMP or a JPEG file, the Exif orientation and the crop of a picture
│   ├── picmore.rs                               pictures in PBM, PGM, PPM, PAM, TGA, QOI and TIFF files
│   ├── libedit.rs                               test results and other libraries into a library
│   ├── vartext.rs                               the variable text: a counter and the columns of a CSV file, one text per row
│   ├── series.rs                                the parts of a series: dates, rows, file names, quantities and a sheet
│   ├── series_cli.rs                            the series of text, qr and barcode on the command line, and the counter file
│   ├── sublayers.rs                             extra passes over a layer: own settings, held by the limits, order of the work
│   ├── job.rs                                   where the work starts, the frame that shows it and the time as a range
│   ├── lasermode.rs                             dynamic (M4) or constant (M3) power, with run-ups
│   ├── live.rs                                  the live adjustment of power and speed, held by four limits (no machine is touched)
│   ├── presets.rs                               presets of a material: assign (copy) or link (follow), with the warning of untried values
│   ├── export.rs                                a drawing written again as a plain SVG or DXF
│   ├── energy.rs                                the energy of a pass for each millimetre or square millimetre, from the optical power
│   ├── offset.rs                                moving a contour sideways by the width of the beam, checked edge by edge
│   ├── order.rs                                 the order of the cuts: loose lines joined, inside first, short travel
│   ├── cut.rs                                   from a drawing to G-code: cut, tabs, hatch, passes and the safety check
│   ├── vconfig.rs                               the settings file of the vector work: limits, machine and each layer
│   ├── contract.rs                              every setting as a list: section, key, kind, default and whether it is for safety
│   ├── browse.rs                                the list of files of the window that opens a file
│   ├── gui.rs                                   the window (egui, with the gui feature): draws the state and passes on what the person does
│   ├── gui/                                     the ribbon, its buttons and its windows: presets, live adjustment, job log
│   ├── panels.rs                                the panels, workspaces and menus of the window as data
│   ├── lang.rs                                  the words of the window in the eight languages
│   ├── viewport.rs                              zoom and pan of the picture, in plain numbers
│   ├── window.rs                                the state of the window without a screen: work, settings, layers, passes, export
│   ├── winshop.rs                               window: controller, extra passes, test results
│   ├── wincamera.rs                             window: the panel of the camera over the bed, a simulator
│   ├── winpresets.rs                            window: the book of presets and its links to the layers
│   ├── winlive.rs                               window: the live adjustment of power and speed, with the confirmation of a raise
│   ├── winfire.rs                               window: the test fire, asked for, confirmed and fired only while its button is held
│   ├── winjournal.rs                            window: the job log, a line for the program that was worked out
│   ├── winnest.rs                               window: nesting, the parts of the open drawing laid out on a sheet
│   ├── hpgl.rs                                  HP-GL plot files as drawings to cut
│   ├── objects.rs                               settings of a single object, only ever safer
│   ├── objwords.rs                              the codes of the objects in eight languages
│   ├── outfile.rs                               written files: never over one without --replace
│   ├── outside.rs                               files that somebody else changed since
│   ├── pathlist.rs                              the folders the files are kept to
│   ├── reshape.rs                               layers taken, size and orientation of a drawing
│   ├── userkeys.rs                              the keys of the menus, set by the person
│   ├── winobjects.rs                            window: the objects of a drawing
│   └── winwords.rs                              window: its answers in eight languages
├── tests/
│   ├── fuzz.rs                                  fuzz tests with a fixed seed: damaged files, cuts and odd numbers
│   ├── hostile.rs                               tests with hostile files from a fixed seed and the time limit of a reading
│   ├── dry_run.rs                               tests of --dry-run: it counts the same and writes nothing
│   ├── laser.rs                                 tests of the library and the command line
│   ├── laser_tools.rs                           tests of the tools around the engraving, through the command line
│   ├── readme.rs                                tests that run what the README and the run scripts promise
│   ├── strict.rs                                tests of the command line: options and words it does not know
│   ├── vector.rs                                tests of cutting from drawings: commands, examples, bad files, G-code check
│   ├── lbrn2.rs                                 tests of the LBRN2 reader on projects written here, hostile files and fuzz
│   ├── lbrn2_more.rs                            tests of LBRN2 pictures, the y axis, ellipse, polygon, tabs and fuzz
│   ├── images_more.rs                           tests of the further picture formats
│   ├── raster_more.rs                           tests of how the lines of a picture are burnt and of the dose
│   ├── limits_more.rs                           tests of further limits
│   ├── series_more.rs                           tests of the series and the counter file
│   ├── layout_more.rs                           tests of nesting and of the rotary
│   ├── faults.rs                                tests of what the check of a program refuses
│   ├── gate.rs                                  tests of the check made before a program is written
│   ├── grblset.rs                               tests of the controller settings, alarms and errors
│   ├── testcuts.rs                              tests of the spacing and beam width programs and the dithering
│   ├── lbrn_v1.rs                               tests of the older project format, its texts and the layers of a project
│   ├── dxf_hatch.rs                             tests of the hatches and the solids of a DXF, with a fuzz of a fixed seed
│   ├── dxfdims.rs                               tests of the measurements of a DXF, skipped and counted
│   ├── vartext.rs                               tests of the variable text: CSV files, counters, places, series and fuzz
│   ├── sublayers.rs                             tests of the extra passes: order, limits, damaged files with a fixed seed
│   ├── lasermode.rs                             tests of M4 and M3 power, comments and what is sent
│   ├── joborigin.rs                             tests of the nine anchors, the frame with the laser off and the time as a range
│   ├── livelimits.rs                            tests of the live adjustment: four limits, eight languages, fixed seed
│   ├── presets.rs                               tests of the presets: assign, link, refused changes, alternatives and a random series
│   ├── presetbook.rs                            tests of the book of presets kept as text
│   ├── matrix.rs                                tests of the ranges of the test grid and of its matrix
│   ├── testfiles.rs                             tests of the matrix and y axis projects the program writes
│   ├── samples.rs                               the readers on a folder of samples, when one is named
│   ├── guard.rs                                 tests of the zones, interlocks, material ceilings, the report and the settings list
│   ├── server_cli.rs                            the server command against a stand-in of the laser plugin
│   ├── shopfloor.rs                             tests of perforation, libraries and controller
│   ├── window_cli.rs                            tests that a build without the gui feature stays a command line
│   ├── dockwindow.rs                            tests of the window model: layers, report, interlocks, layout, materials
│   ├── eh3dfile.rs                              tests of the project branch: round trip, other branches, stale copies, damaged files
│   ├── suitewindow.rs                           tests of the project menu of the window, without a screen
│   ├── reqs.rs                                  tests of the register of requirements
│   ├── more.rs                                  the G-code read back, the numbers and the grid
│   ├── more2.rs                                 the engraving at the edge of every value
│   ├── rapid_power.rs                           no rapid move with a power still set
│   ├── camera_bed.rs                            the camera calibration on simulated pictures
│   ├── macros.rs                                what a macro may say, and the theme for orange goggles
│   ├── section4.rs                              the limits and interlocks against what would be sent
│   ├── winpanes.rs                              presets, live adjustment and job log of the window, without a screen
│   ├── outputs.rs                               tests of the air assist words, the post-processors and the parts put into holes
│   ├── corpus_variants.rs                       damaged copies of a small file
│   ├── drawn_text.rs                            the text of SVG and DXF drawings
│   ├── files_and_drawings.rs                    what must not be lost or read wrong
│   ├── gcode_edge_cases.rs                      programs the check must not pass
│   ├── gcode_modes.rs                           every program sets its modes first
│   ├── generated_gcode.rs                       the G-code written, read back strictly
│   ├── grblport.rs                              controller settings through a port
│   ├── hpgl.rs                                  HP-GL plot files
│   ├── journal.rs                               the journal of the jobs
│   ├── json_cli.rs                              the --json lists of a drawing
│   ├── nest.rs                                  nesting parts on a sheet
│   ├── object_identity.rs                       each object of a drawing keeps its identity
│   ├── object_overrides.rs                      settings of an object never less safe
│   ├── objwords.rs                              the codes explained in eight languages
│   ├── outline.rs                               the outline round the shapes
│   ├── picformats.rs                            BMP and JPEG pictures
│   ├── picture_options.rs                       crop, tone and dither of a picture
│   ├── private_corpus.rs                        private samples, ignored without them
│   ├── progressive_jpeg.rs                      progressive JPEG pictures
│   ├── repeat.rs                                copies of a drawing in a grid
│   ├── reshape_cli.rs                           layers, size and turn from the command line
│   ├── rotary.rs                                the rotary on a simulated roller
│   ├── safe_output.rs                           outputs never over their input, no half files
│   ├── send_checks.rs                           what is said before a program is sent
│   ├── split.rs                                 a drawing split into zones
│   ├── stroke_font.rs                           every character of the font of strokes
│   ├── svg_css.rs                               the style rules of an SVG
│   ├── window_paths.rs                          the window keeps to the allowed folders
│   ├── winnest.rs                               nesting in the window
│   └── winobjects.rs                            the objects in the window
├── examples/
│   ├── gradient.pgm                             a sample to try the program with
│   ├── plate.svg                                a plate with a hole and a panel to engrave (SVG)
│   ├── plate.dxf                                the same plate as a DXF
│   ├── plate.cfg                                the settings of its layers: power, speed, passes, beam width, tabs and hatch
│   ├── materials.cfg                            a library of materials: birch and slate, cutting, engraving and photographs
│   ├── safety.cfg                               forbidden zones and interlocks to try with verify
│   ├── materials-starter.cfg                    a starter library of materials, every one marked as not verified
│   └── lbrn2_survey.rs                          reads every LBRN2 file of a folder and says what is read and what is not
├── docs/
│   ├── architecture.json                        data of the Architecture picture
│   ├── NOT_YET.md                               good ideas that are left out of this version, with why and when
│   ├── REQUIREMENTS.md                          the register of requirements: state, evidence and the test of each
│   ├── SCOPE.md                                 what the program is for, what it will not do and what it never decides
│   ├── STATUS.md                                what exists, what is missing and what is still open
│   ├── THREAT_MODEL.md                          the threat model: what is protected, what is not trusted
│   ├── structure.json                           data of the Repository Structure picture
│   ├── vector-settings.md                       the settings file of the vector work, key by key
│   ├── materials.md                             the library of materials, key by key
│   ├── eh3d-project.md                          the .eh3d project and the branch laser
│   └── lbrn2.md                                 what the LBRN2 reader reads, what it leaves out and how it was measured
├── tools/                                       CI check, README check and the picture tools
├── images/                                      banner, README pictures and window screenshots
├── .github/                                     CI and release workflows, issue and pull-request templates
├── eh3d.project.json                            manifest: version, role, maturity and build command
├── Cargo.toml Cargo.lock                        the workspace and its locked dependencies
├── rust-toolchain.toml                          the pinned Rust toolchain
├── CHANGELOG.md                                 what changed in each version
├── AGENTS.md                                    the rules for anyone who changes the repository
├── SECURITY.md SUPPORT.md                       how to report a vulnerability and where to ask
└── CONTRIBUTING.md CODE_OF_CONDUCT.md LICENSE   how to contribute, the code of conduct and the licence
```

</details>

## 🗺️ Roadmap & Known limits

**Known limits today**

* It has not been tried on a machine nor with a collection of real files: nothing has been burnt, the checks read the program as text and the server is a stand-in.
* The reader of LBRN2 projects was measured on twelve real projects of one laser maker and on nothing else: pictures inside a project, shapes of a type that was not among them, the orientation of the y axis and the rounded corner of a rectangle are not confirmed.
* A drawing is read in a safe subset (no `use` of another file, text, gradients or styles with selectors; no hatches, text or dimensions in a DXF); a contour narrower than the beam is not cut and the program says so; the laser is the one of a GRBL controller with `M4`/`M3`.
* The QR code and the barcode are read back by readers of the program's own; no scanner has read a burnt symbol, and the window has not been looked at on a screen by a person.
* The links of the presets are kept in a book of presets, not inside the settings file or the project. The live adjustment of the window reaches a job that runs only through the server (`laser/adjust`, off in the server by default, tried on the stand-in only). A grid of the window is not kept in the project.

**Next**

* A first proof on a real laser and material, with a person at the machine and the emergency stop in reach.
* Keep the power constant in the corners of a cut.
* Look at the window on a screen and finish it.
* Try it with real drawings and with the other programs of the suite.
* The ideas left out on purpose are in [Not yet](docs/NOT_YET.md).

## 🌍 Languages

README and texts exist in English, Spanish, French, Italian, German, Chinese, Japanese and European Portuguese.

## 🔗 Related Projects

* [EH3D-COMMON](https://github.com/JuanenRac/EH3D-COMMON): the shared crates, among them the reader of pictures
* [EH3D-STENCILCAM](https://github.com/JuanenRac/EH3D-STENCILCAM): solder paste stencils
* [EH3D-CAM-DEBUGGER](https://github.com/JuanenRac/EH3D-CAM-DEBUGGER): the checking of G-code before it reaches a machine
* [EH3D-TOOL-MANAGER](https://github.com/JuanenRac/EH3D-TOOL-MANAGER): the tool crib shared by the CAM programs
* [EH3D-MOTIONCNC](https://github.com/JuanenRac/EH3D-PHOENIX-CNC): the machine control program
* [EH3D-SUITE-LAUNCHER](https://github.com/JuanenRac/EH3D-SUITE-LAUNCHER): the hub that finds and starts the programs of the suite

## 📚 Documentation

* [Changelog](CHANGELOG.md)
* [Scope](docs/SCOPE.md): what the program is for, what it will not do and what it never decides.
* [Requirements](docs/REQUIREMENTS.md): the register of capabilities, the state of each and the test that shows it.
* [Status](docs/STATUS.md): what exists, what is missing and what is still open.
* [Threat model](docs/THREAT_MODEL.md): what the program protects, what it does not trust and what stays open.
* [Not yet](docs/NOT_YET.md): good ideas that are left out of this version.
* [Rules for changing the repository](AGENTS.md): the rules for anyone who changes the repository.
* [Architecture and structure data](docs/architecture.json): the data the two pictures are drawn from.
* [Settings of the vector work](docs/vector-settings.md): every key of the settings file with its default and its range.
* [The library of materials](docs/materials.md): every key of a material and how a material is applied

## 🤝 Contributing & Community

* Before a pull request run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` and `python -I tools/ci_validate.py`: all must pass. See [CONTRIBUTING.md](CONTRIBUTING.md) and the [code of conduct](CODE_OF_CONDUCT.md).
* The README exists in eight languages: a change to the text is made in all eight files, and the two pictures are drawn from `docs/architecture.json` and `docs/structure.json` by `tools/make_architecture.py` and `tools/make_structure.py`.
* Report a vulnerability privately: [SECURITY.md](SECURITY.md). Questions, ideas and reports: electrohobby3d@gmail.com ([SUPPORT.md](SUPPORT.md)).

## 👤 AUTHOR

**JuanenRac (Electro Hobby 3D)** · electrohobby3d@gmail.com

## 📜 LICENSE

Software: GPL-3.0-or-later. See [LICENSE](LICENSE). Hardware designs of the suite use CERN OHL-S.
