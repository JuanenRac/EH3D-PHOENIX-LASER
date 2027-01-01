# Cutting and engraving from a drawing: the settings file

`phoenix-laser cut`, `phoenix-laser vector`, `phoenix-laser layers` and the window read an SVG or a DXF drawing and make the G-code of a laser from it. Everything that is tuned lives in one plain text
file, given with `--config FILE` (or chosen in the window with "Load settings", or named by `PHOENIX_LASER_CONFIG`, or `phoenix-laser.cfg` in the folder the window runs in). The file in
`examples/plate.cfg` shows every kind of setting at work.

Nothing is guessed: a line that is not a setting, a key that is not known and a value outside its range are errors that name the line, and a program is never written from a file that has one.
The options of the command line (`--power`, `--speed`, `--kerf`...) are applied over the file, to every layer.

## The file

```text
# a note (also ; at the start of a line)
[section]
key = value
[layer NAME]
key = value
```

Sections: `[limits]`, `[read]`, `[order]`, `[offset]`, `[hatch]`, `[machine]`, `[frame]`, `[focus]`, `[trace]`, `[tone]`, `[raster]`, `[verify]`, `[calibrate]`, `[text]`, `[qr]`, `[send]`, `[test_fire]`, `[journal]`, `[macros]`, `[presets]`, `[interlocks]`, `[camera]`, `[job]`, `[live]`, `[defaults]`, one `[layer NAME]` for each layer or colour, one `[sublayer LAYER/LABEL]` for each extra pass over a layer, one `[profile NAME]` for each machine and one `[zone NAME]` for each forbidden zone of the bed. `[defaults]` is what a layer gets that the file
does not name, and also what every `[layer NAME]` starts from (wherever in the file `[defaults]` is written). The switches are `on` and `off`.

The window keeps the arrangement of its panels in the same file, as lines that start with `dock.` (for example `dock.version=1`). The reader of the settings leaves those lines alone wherever they are, the window writes them back without touching any other line, and a line that is not a setting and does not start with `dock.` is still an error.

The limits of the panel «Attachments» are lines of their own that may be written anywhere in the file, as in every program of the suite. Each value is a whole number from 1 to 4096; another key that starts with `attachments.` or `viewer.`, or another value, is an error. The settings file of a project never changes them.

| Key | Default | Meaning |
|---|---|---|
| `attachments.max_mb` | 1024 | largest file that is attached or taken out |
| `viewer.max_attachment_mb` | 1024 | largest attachment shown, opened or saved |
| `viewer.max_pdf_mb` | 256 | largest PDF shown inside |
| `viewer.max_image_mb` | 64 | largest picture file shown |
| `viewer.max_text_mb` | 2 | bytes of a text file shown |
| `viewer.max_office_mb` | 128 | largest office document previewed |
| `viewer.max_preview_mb` | 16 | text a whole preview keeps; the rest is cut and said |

`phoenix-laser settings` lists every key of the sections of this file and of a library of materials (section, key, kind of value, default and whether it is a safety setting), as text or as JSON with `--json`; a test keeps that list equal to the keys the reader takes and to the defaults of the tables below.

## What a layer is

The shapes of a drawing are grouped, and each group has its own settings:

* **an SVG:** by colour, `#rrggbb` in lower case: the stroke, or the fill of a shape that has no stroke (names such as `red` and `rgb(255, 0, 0)` are turned into `#ff0000`). A shape with neither
  has no colour and is not drawn. A shape without a style is black, `#000000`. A group of Inkscape that is a layer gives its name to the shapes inside it, which is used when a shape has no colour.
* **a DXF:** by layer name, in lower case. The colour of the entity is kept but not used unless `group_by = color`.
* `group_by` (in `[read]`) is `auto` (what is said above), `layer` or `color`.

`phoenix-laser layers DRAWING` lists the groups with their size and what would be done with each. With `--accel A` (1 to 100000 mm/s2) it also gives, under each layer that is burnt, its time with the head braking and speeding up at every corner at that acceleration and how much of it the laser burns, and the total of all the layers: the whole drawing is planned once, the program is cut at the comment that opens each layer and each piece is read by the preview of the program (`phoenix-laser preview`), so the burning times add up to the one of the whole program; each piece starts with the head at the origin, so the rapid move to its first contour is counted from there.

## What the program reads

| | SVG | DXF (text form) |
|---|---|---|
| Lines and curves | `path` (`M L H V C S Q T A Z`, absolute and relative), `rect` (with round corners), `circle`, `ellipse`, `line`, `polyline`, `polygon` | `LINE`, `LWPOLYLINE` and `POLYLINE` with bulges, `ARC`, `CIRCLE`, `ELLIPSE` (whole or an arc), `SPLINE`, `INSERT` of a block, `SOLID` and `TRACE` (their outline), `HATCH` (the outline of its boundary paths: polyline paths and edges that are lines and arcs of a circle; and ellipses and splines, and the lines of its fill pattern are drawn only when `dxf_hatch_fill` is on) |
| Placing | `transform` (`translate scale rotate skewX skewY matrix`), groups, `viewBox`, `use` of an element of the same file (`href="#id"`, with `x` and `y`; a `symbol` with a `viewBox` is fitted to the `width` and `height` of the `use`): what it brings in counts against `max_nodes` and `max_depth`, and a `use` that leads back to itself is an error | the extrusion of an arc, a circle, an ellipse or a light polyline pointing down; `INSERT` with its insertion point, scale, rotation and the base point of its block, as an array of columns and rows too, a block inside a block (it counts against `max_nodes` and `max_depth`, and a block that draws itself is an error); an entity of a block on layer 0, or with no colour, takes the layer and the colour of the `INSERT` |
| Units | `mm cm in pt pc px`; a `px` is `25.4 / dpi` mm (`dpi` is 96 unless the file has a size and a view box) | `$INSUNITS` (inch, foot, mile, millimetre, centimetre, metre, mil, yard, micrometre, decimetre); a drawing with no unit uses `dxf_unit_mm` |
| Text | `text`: its letters, with the font of strokes of the program (capitals, accented capitals, figures and signs), at its first `x` and `y`, a capital 0.72 of the `font-size` high, moved by `text-anchor`; a `tspan` that says where it goes (`x`, `y`, `dx`, `dy`) starts a new line, other tags inside it are dropped and a letter the font has not is left blank; the font and `textPath` are not read | `TEXT` and `MTEXT`: the same font, at the place, the height of a capital, the rotation, the width factor and the alignment of the entity (an `MTEXT` also its attachment point and direction, without its formatting codes); `%%d`, `%%p`, `%%c`, `%%nnn` and `\U+XXXX` become characters; an aligned or fitted text takes the line between its two points; the `ATTRIB` of a block and its constant attributes are drawn unless hidden; at most 1000 characters |
| Styles | the rules of a `style` element (also in `defs` or a CDATA section) whose selector is a tag, a class or an id, alone, joined (`path.a`), as descendant or child (`g path`, `.a > path`) or in a list: their `fill`, `stroke`, `display`, `text-anchor` and `font-size` win over the attributes and lose to the `style` attribute; only rules that stand before an element apply to it | - |
| Never read | scripts, images, a `use` of another file or an address, styles with other selectors, filters, gradients, masks, and any entity declared in the file (an external entity or a declared one is an error) | dimensions (skipped, and a note counts them), points, a solid fill of a hatch, meshes, binary files |

A project of LBRN2 kind (`.lbrn2`, and the older `.lbrn`) is read too: see [lbrn2.md](lbrn2.md). `--project-layers` of `cut`, `vector` and `layers` gives the layers of such a project the power, the speed and the passes of their rows (the layers that the file of `--config` names keep what it says; `--material` and the other options still win; the limits of the machine hold over all of them). What is left out is listed as a note (in the window and on the standard error of the commands). Curves become straight pieces that are never farther than `tolerance_mm` from the true curve.

## Order of the work

1. The layers that are `engrave` are done first, then the ones that are `cut`; inside each kind by their `order` (the lowest first) and then by name. A layer with sub-layers is done as several operations: the layer itself and then its sub-layers, each one placed by the same rule, so a fill (engrave) goes before an outline (cut) of the same layer, and two passes of the same kind and order keep the order of the file.
2. Open paths whose ends are closer than `join_tolerance_mm` are joined into one path; one that comes back to its start becomes a closed contour.
3. A contour that lies inside another one is cut before it (a hole before the piece it is a hole of), and among the orders that respect this the head travels as little as possible with the laser
   off: the nearest next contour, then a 2-opt improvement that never breaks the rule. A closed contour is entered at the vertex nearest to the head; an open one from its nearer end.

## Cutting

For each pass of a `cut` layer the program writes `F` (the speed), moves the focus when `focus_step` is not 0, and cuts every contour with `S` (the power) turned on only while it cuts.

* **Width of the beam (kerf):** with `kerf` more than 0 a closed contour is moved half of it sideways, with round corners where the offset line goes round a corner. `kerf_side`: `auto` puts the
  beam outside the outline of a piece and inside a hole (the odd levels of nesting), so that both keep their size; `outside` and `inside` put it always on one side; `none` follows the line. Open
  paths are never moved. A contour that is too small or too narrow for the beam, or whose offset would have to lose a part of it, stops the program: it is not written with a piece or a hole missing.
* **Tabs:** `tabs` bridges of `tab_width` mm are left uncut on the outline of a piece, the first at `1 / (tabs + 1)` of its length from its first point, and so on, evenly. Holes have none. A contour
  too short for them (the bridges would be more than half of it) is cut whole, with a note. Bridges are left on every pass.
* **Several passes:** `passes` times, with the focus (the Z axis) at `focus_z_mm + focus_step * pass`; it goes back to `focus_z_mm` after the layer. A negative step goes down.

* **Perforation:** with `perf_cut` and `perf_gap` a cut is made of dashes. On a closed contour they are spread evenly round it, so that no bridge is shorter than `perf_gap`, the one at the start included; on an open piece the first dash starts at its start. A closed contour too short for one dash and one bridge is cut whole, with a note. A layer takes at most 100000 dashes. Engraving ignores it, and a vector job sent to the server is cut whole (a note says so).
* **Lines drawn twice:** with `merge_doubled = on` in `[order]` a segment that the same operation has cut already (the same two ends within a hundredth of a millimetre, either way round) is left out; segments that only overlap in part are not found. A layer with tabs or a perforation keeps both copies, because the second one would burn through the bridges of the first, and says so.
* **One line round several shapes (`outline`):** `phoenix-laser outline DRAWING OUT.svg|dxf --offset MM` moves every closed shape of a drawing (all of them, or the ones of `--layer NAME`) out by the distance (a shape of more than `[offset]` `max_points` points is refused and the round corners are within `[read]` `tolerance`), and joins the moved shapes into one outer line that is written with the drawing, or alone with `--outline-only`, in the layer `--name` (`outline`) and in red: give that layer `cut` and the rest `engrave` in a settings file (for an SVG the layer of the line is the colour `#ff0000`). The holes that the shapes enclose and the open shapes are left out, and a shape that cannot be moved without a wrong line is an error.
* **A job in zones (`split`):** `phoenix-laser split DRAWING OUT.nc --zone W,H` writes the program of `cut` as the programs of a grid of zones of W by H mm (from 1 to 10000, at most 400 zones), the first at the lower left corner of what burns: `OUT-rRcC.nc` for the row R from the bottom and the column C from the left, each moved to where the first zone is burnt so that the work is moved under the head between them. The layers, the kerf, the tabs, the passes and the focus are the ones of the settings; a move that crosses the line between two zones is cut there and a move along it is burnt once. The mode of the laser (`laser_mode`) is applied to each zone, and nothing is done about the width of the beam or the play of the material at the lines.
* **The objects of a drawing (`objects`):** every shape has the identity of the object of the file it comes from: the `id` of an SVG element (cleaned to letters, figures, `_`, `-` and `.`, at most 64 characters), `h` and the handle of a DXF entity, `o` and the place of a shape of an LBRN2 project; the same file always gives the same identities, the strokes of one object share its identity and are numbered, and an identity that two objects would share gets `~2`, `~3` after it. The name of an object is the `inkscape:label` (or `data-name`) of an SVG element, or its `id`. `phoenix-laser objects DRAWING` lists them.
* **Settings of a single object (`--objects`, `--object`):** a file of objects holds `[objects]` (`on_excess = reject|clamp`, `max_overrides`, at most 1000) and one `[object ID]` section for each object with `power`, `speed`, `passes`, `mode` and `layer`; on the command line the same is `--object ID=power:20,passes:2` (as often as needed) and `--object-excess reject|clamp`. The power of an object cannot be over the power of its layer, its speed cannot be under the speed of its layer, and the power, the speed and the passes cannot be over the limits of the machine (`[machine]`, the profile and the material); `layer` works the object with the settings of another layer. An object with a power, speed, passes or mode of its own is one operation after the ones of its layer, named `LAYER/@ID`. See `docs/objects-contract.md` for the codes and the proposal for the server and the clients.

## Engraving

A closed shape of an `engrave` layer is filled with lines `hatch_spacing` mm apart at `hatch_angle` degrees (the even-odd rule: a shape inside another is a hole), one way and then the other. The
head runs `overscan_mm` past each end of a line so that it is at speed when the laser is on. Open paths are followed once. `passes` and `focus_step` work as for cutting.

## The G-code and its check

The program starts with `G21`, `G90`, `G54`, `G94` and `M4 S0`. `G54` **changes the origin in force on the machine**: the program is placed from the zero of the first work coordinate system, whatever other one was active, so set that zero before running it. `G94` makes `F` a speed by the minute. (`M4 S0` is dynamic power, as the engraving of a picture; see `laser_mode` below for constant power), moves with `G0 ... S0` while it travels, writes `S` on the first move of every cut, puts the laser off
with `S0` after it and ends with `M5` and `M2`. Before it leaves the program, every line is checked, and a program that fails is never given:

* only the words the program writes are allowed (`G0 G1 G21 G90 G54 G94 M4 M5 M7 M8 M9 M2 X Y Z F S`, and `M3` in constant power); a number that is not finite is refused;
* `S` is never more than `s_max` and never less than 0, and a power that rounds to `S0` is refused (it would not cut);
* the laser is never on during a `G0` move or a move of the focus, and a `G1` move with the laser on needs a speed (`F` more than 0);
* no move goes outside of the bed when `bed_x_mm` and `bed_y_mm` are given (the overscan counts);
* the program ends with `M5` and `M2`.

The file written by the commands and by the window has the same header as the one of a picture (generator, units, source with its SHA-256, tools) and is never written over the drawing or
the settings file it is made from. A command also refuses to write over any other output file that is already there unless `--replace` is given; when it writes several files, none is written if one of them is there.

## Air assist

Nothing switches the air on unless both say so: `air_command = m7` or `m8` in `[machine]` (the word your controller and wiring use; `none` by default) and `air = on` in the layer (off by default). The program then writes `M7` or `M8` before the block of the layer and `M9` when a layer without air follows and before the end. A layer that asks for air on a machine with no `air_command` is told in a note. A project of the suite never changes `air_command`: yours holds. The EH3D server takes `M8` and `M9` in a laser program and refuses `M7` at present, so choose `m8` for a program that goes to it. In the window the table of layers has an **Air** box for each layer: unticked unless the settings (or a preset) ask for the air, and saved with a `.eh3d` project. With no `air_command` the window says that no word is written. No air was switched on a machine.

## Post-processors

`phoenix-laser post PROGRAM.nc OUT --post smoothie|marlin|FILE` writes a program of this application again for another firmware. It only writes a file: nothing is sent, and no result was tried on a controller, so read it and check the words with your firmware before running it.

The program is checked first, as any other. The power is written on every `G1`, as the firmware counts it, and never rounded up (a burn that would become 0 is an error); every `G0` carries `S0`; the result is read back with the parser of the suite. `smoothie` counts the power from 0 to 1, `marlin` from 0 to 255 with its inline mode (`M3 I S0`); both write `M8` and `M9` for the air, and both start with `G21`, `G90`, `G54` and `G94`. A description of your own keeps the `start` you give it: add `G54` and `G94` there if your firmware takes them.

A file of your own (at most 64 KiB) has one `key = value` for each line: `base` (`smoothie` or `marlin`, what the rest starts from), `name`, `power_max`, `decimals`, `start`, `end`, `air_on` and `air_off`; `|` separates the lines of a value. It is data and never a script, and it cannot turn the laser on: `start` and `end` may only hold `G21`, `G90`, `G54`, `G94`, `M2`, `M3 S0`, `M4 S0` (with `I`), `M5`, `M7`, `M8`, `M9` and `M400`, and the air keys `M7`, `M8` and `M9`.

## Small parts in holes

`phoenix-laser nest ... --in-holes` (and the box of the Nest window; off by default) first puts small parts into the holes of larger ones and then lays the sheet out. A hole is a closed contour of the same layer as the outline round it, with nothing inside it; the part keeps the `--gap` to its edge and to the other parts, and turns a quarter only when `--rotate quarter` allows it. Nothing was cut from such a sheet.

## Dynamic and constant power

`laser_mode` in `[machine]` (or in a profile, or the list "Power mode" of the window) says how every program that is written turns the laser on: pictures, drawings, outlines, test grids, focus
and width tests, text, QR codes, barcodes and positioning marks.

* `m4` (the default): dynamic power. The controller makes the power follow the speed of the head and puts the beam out when it stands.
* `m3`: constant power. A head that stands or slows with the beam on burns more, or through. The program is written with `M3`, `S0` before every rapid move and stop, and a run-up and a run-out
  with the laser off, `overscan_mm` long, before and after every burn that begins or ends with the head at rest or turning back on itself (for a picture, its overscan is the run-up). `overscan_mm`
  must be more than 0. The moves that are added must fit the bed like any other: work that touches the edge of the bed is moved with `origin_x` and `origin_y`, or `[verify] overscan_mm` allows the
  head past it. The corners inside a burnt contour are left as they are: the head slows there and burns more.

The frame with a pilot power lights the laser with `M3` at its low power in both modes. A job sent as paths (`server vector`) is turned into a program by the server, not here. The controller must
be in its laser mode (`$32=1`) in both modes: `controller` and `verify --controller` say when a saved answer to `$$` shows it is off or does not say. `verify` judges programs of both modes; for
`M3` it fails the beam left on while the head waits, pauses, moves only its height or ends, and notes where constant power burns more.

Comments may hold accented letters and other characters outside ASCII; `!`, `~`, `?` and control characters in a comment are noted. What is sent to a machine of the server has all of them in
comments replaced by `_`.

## Keys

### `[limits]`: what a hostile or broken file may ask for

| Key | Default | Meaning |
|---|---|---|
| `max_file_bytes` | 33554432 | the largest file that is read |
| `max_depth` | 64 | how deep the elements of an SVG may be nested |
| `max_nodes` | 200000 | the most elements (SVG) or entities (DXF) |
| `max_shapes` | 100000 | the most shapes |
| `max_points` | 2000000 | the most points in all the shapes |
| `max_curve_segments` | 2000 | the most pieces one curve is cut into |
| `max_coordinate_mm` | 100000 | a point farther than this from the origin is a mistake of the file; its shape is left out |
| `max_bitmaps` | 16 | the most pictures of an LBRN2 project that are read; the rest are left out with a note |
| `max_bitmap_bytes` | 16777216 | the longest text (base64) one picture of an LBRN2 project may have; a longer one is refused with `PHOENIX-LASER-LBRN2-BITMAP-SIZE` |
| `max_bitmap_pixels` | 20000000 | the most pixels one picture of an LBRN2 project may have; more is refused with `PHOENIX-LASER-LBRN2-BITMAP-PIXELS` |
| `max_csv_bytes` | 1048576 | the largest CSV file of the variable text that is read |
| `max_csv_rows` | 10000 | the most rows of a CSV file of the variable text (one program for each) |
| `max_csv_columns` | 64 | the most columns of a CSV file of the variable text |
| `max_ms` | 10000 | the longest one file may take to be read, from 100 to 600000 milliseconds: past it the reading stops with an error that names `max_ms`, instead of holding the program (checked at every element, entity and shape; a project of LBRN2 counts the reading of its text and the reading of its shapes apart) |

### `[read]`

| Key | Default | Meaning |
|---|---|---|
| `dpi` | 96 | pixels in an inch, from 1 to 2400 (an SVG whose size is in pixels) |
| `tolerance_mm` | 0.01 | how far a flattened curve, or a round corner of the offset, may be from the true one, from 0.001 to 1 |
| `dxf_unit_mm` | 1 | the millimetres of a unit of a DXF that does not say its unit |
| `lbrn2_flip_y` | on | `on`: the y axis of an LBRN2 project points down like the one of an SVG, so the drawing is turned over when it is cut; `off`: it points up like the one of the machine. The direction was never confirmed with a real part, so the reading says so in its notes whichever it is |
| `dxf_hatch_fill` | off | `on`: the lines of the fill pattern of a DXF `HATCH` (not a solid fill) are drawn inside its outline: for each line of the pattern definition (its angle, base point, offset to the next line and dashes, with the rotation and the scale of the pattern) the family of parallel lines is cut where it crosses the outlines, by the even-odd rule (a hole is left empty, an island in a hole is filled again), and every piece is a stroke of the layer of the hatch. Every one of them is burnt, so it is off by default. Lines closer than 0.05 mm are left out, a line of the pattern repeats into at most 5000 lines, a hatch takes at most 50000 strokes, and the limits of the reader hold over them |
| `group_by` | auto | `auto`, `layer` or `color` |
| `align` | bbox | `bbox`: the lower left corner of the work (the layers that are not skipped) is the origin, like a picture; `page`: an SVG keeps its page (the lower left corner of the page is the origin when the file has a size), a DXF keeps its own origin |

### `[order]`

| Key | Default | Meaning |
|---|---|---|
| `join_tolerance_mm` | 0.01 | ends closer than this are joined (0 to 1; 0 joins nothing) |
| `join_max_paths` | 5000 | nothing is joined when a layer has more open paths than this |
| `order_max_items` | 20000 | with more contours than this they are cut inside ones first but not in the shortest order |
| `containment_max_items` | 1500 | with more closed contours than this holes are not told from pieces |
| `two_opt` | on | the improvement of the order |
| `merge_doubled` | off | a piece of a cut that was already cut in the same operation is not cut again |
| `two_opt_budget` | 20000000 | the most moves it tries |
| `two_opt_max_items` | 2000 | it is not tried for more contours than this |

### `[offset]` and `[hatch]`

| Key | Default | Meaning |
|---|---|---|
| `max_points` (`[offset]`) | 5000 | a contour with more points than this is not offset (it is left out with a note) |
| `max_lines` (`[hatch]`) | 100000 | a hatch with more lines than this is an error |

### `[machine]`

| Key | Default | Meaning |
|---|---|---|
| `s_max` | 1000 | the spindle value that is full power for the controller (`$30` of GRBL), from 1 to 100000 |
| `overscan_mm` | 2 | the run past the end of a hatch line, from 0 to 50 |
| `rapid_mm_min` | 6000 | the speed of the moves with the laser off, only to estimate the time |
| `laser_watts` | 0 | the optical power of the laser at full power, in watts, from 0 to 1000; 0 means it is not known and `layers` then prints no energy |
| `origin_x`, `origin_y` | 0 | where the lower left corner of the work goes |
| `focus_z_mm` | 0 | where the focus (Z) is for the first pass |
| `bed_x_mm`, `bed_y_mm` | 0 | the size of the bed; 0 for both means it is not known; the work may not go outside of it |
| `max_passes` | 50 | the most passes a layer may ask for, up to 1000 |
| `max_power_percent` | 100 | the limit of power, from 0.1 to 100 percent of full power: a layer (or `[defaults]`) that asks for more is an error that names it, never lowered; `--max-power` of the commands overrides it |
| `max_speed_mm_min` | 30000 | the limit of speed, from 1 to 30000 mm/min: a layer (or `[defaults]`), a `--feed`, a `--feeds`, the frame or the focus test that asks for more is an error that names it, never lowered; `--max-speed` of the commands overrides it |
| `laser_mode` | m4 | `m4` (dynamic power) or `m3` (constant power, which needs `overscan_mm` above 0): see "Dynamic and constant power" |
| `laser_class` | none | the class of the laser as its maker states it (`1`, `1C`, `1M`, `2`, `2M`, `3R`, `3B`, `4` or `none`), told in the report; the program cannot check it |
| `preview_theme` | normal | `normal` or `goggles_450nm` (no blue, for orange goggles): the colours of the preview of the window |
| `air_command` | none | the word that switches the air assist on in this machine: `none`, `m7` or `m8`: see "Air assist" |
| `profile` | none | the name of the `[profile NAME]` that is the machine (see below); `--profile` of the commands chooses another |

The keys of `[machine]` are `s_max`, `overscan_mm`, `rapid_mm_min`, `laser_watts`, `origin_x`, `origin_y`, `focus_z_mm`, `bed_x_mm`, `bed_y_mm`, `max_passes`, `max_power_percent`, `max_speed_mm_min`, `laser_mode`, `laser_class`, `preview_theme`, `air_command` and `profile`.

In the window, a box holds `laser_watts` (the settings file and a machine profile fill it, and 0 means it is not known): the preview of what the window works out or opens then tells the energy that the program burns and its mean power, as `phoenix-laser preview --laser-watts` does.

### `[profile NAME]`

A person with two machines, or a laser module that is changed for another, keeps one profile for each in the same file. A profile holds the travel of the machine, its limits and its full-power value; what it leaves out stays as `[machine]` says. The profile that is chosen (`profile = NAME` in `[machine]`, or `--profile NAME` on the command line, which wins) is the machine: its values win over `[machine]`, and the options of the command line (`--smax`, `--bed`, `--max-power`...) win over both. The name is not case sensitive and may have spaces. The limits of a profile hold over everything, so a `[defaults]` or a `[layer NAME]` that asks for more power or speed than the profile allows is an error.

| Key | Default | Meaning |
|---|---|---|
| `travel_x_mm`, `travel_y_mm` | not given | the travel of the machine, the size of its bed (1 to 100000 mm); both or none; the work may not go outside of it |
| `max_power_percent` | not given | the limit of power of this laser, from 0.1 to 100 |
| `max_speed_mm_min` | not given | the limit of speed of this machine, from 1 to 30000 |
| `s_max` | not given | the spindle value that is full power for its controller |
| `laser_watts` | not given | the optical power of its laser, from 0 to 1000 |
| `laser_mode` | not given | `m4` or `m3` for this machine |
| `laser_class` | none | the class of this laser |

The keys of `[profile NAME]` are `travel_x_mm`, `travel_y_mm`, `max_power_percent`, `max_speed_mm_min`, `s_max`, `laser_watts`, `laser_mode` and `laser_class`. A file may describe up to 64 profiles.

### `[frame]`

The frame of the work (`phoenix-laser frame`): the rectangle the head traces to show where the work will land. The laser stays off unless `pilot_percent` is more than 0 **and** the command is given `--confirm-laser-on`; the file alone never turns it on.

| Key | Default | Meaning |
|---|---|---|
| `feed_mm_min` | 3000 | the speed of the trace, from 1 to 30000 |
| `laps` | 1 | how many times the rectangle is traced, from 1 to 20 |
| `margin_mm` | 0 | how far outside of the work the rectangle goes, from 0 to 100 |
| `pilot_percent` | 0 | a weak power to make the frame visible, from 0 to `max_pilot_percent` and no more than `max_power_percent`; 0 keeps the laser off |
| `max_pilot_percent` | 5 | the cap of `pilot_percent`, from 0 to 100 percent of full power; 0 allows no pilot power at all. The limit of power of the machine still holds over it, and `--confirm-laser-on` is still needed on every run |

The keys of `[frame]` are `feed_mm_min`, `laps`, `margin_mm`, `pilot_percent` and `max_pilot_percent`.

### `[focus]`

The focus test (`phoenix-laser focus`): short lines side by side, each burnt with the head at another height (Z), to see where the beam is sharpest. `z_step_mm` is 0 until it is given (here or with `--z-step`) and the test is refused while it is 0: which way is down depends on the machine, and a head sent the wrong way can hit the material. The power of the test must not be over `max_power_percent`.

| Key | Default | Meaning |
|---|---|---|
| `z_start_mm` | 0 | the height of the first line, from -100 to 100 |
| `z_step_mm` | 0 | the change of height from a line to the next, from -20 to 20, and over all the lines at most 50 mm; 0 means it is not given |
| `steps` | 9 | how many lines, from 2 to 30 |
| `length_mm` | 10 | the length of each line, from 1 to 100 |
| `spacing_mm` | 2 | the distance between two lines, from 0.5 to 20 |
| `feed_mm_min` | 1000 | the speed of the lines, from 1 to 30000 |
| `power_percent` | 30 | the power of the lines, from 0.001 to 100 percent of full power |

The keys of `[focus]` are `z_start_mm`, `z_step_mm`, `steps`, `length_mm`, `spacing_mm`, `feed_mm_min` and `power_percent`.

`--powers P1,P2,...` (from 1 to 10 powers, as percents of full power) makes a focus grid instead of the test of one power: the same lines once for each power, side by side with a column for each (`spacing_mm` apart, in the order given) and a row for each height, so the power that burns the thinnest line at the height of the focus can be read off. Each power must be more than 0 up to 100, at least one step of `S` and at most the limit of power of the machine, and `--powers` cannot be given together with `--power`; the other keys of `[focus]` work as for the test.

In the window, the focus mode has a box for the powers of the grid: with powers in it the grid is burnt and the box of the single `power_percent` is not used, and the powers are held to the same rules as in the command (more than 0 up to 100, under the limit of power, from 1 to 10 of them).

### `[trace]`

The contours of a picture (`phoenix-laser trace IMAGE OUT.nc --width-mm W`): the grey levels are split at `threshold` into ink and paper, the border between them is found with marching squares (the crossing of every edge is placed by the grey levels on both sides, so the line does not follow the steps of the pixels), the pieces of border are joined into closed rings and each ring is simplified until no point is farther than `simplify_mm` from the line. The rings become the shapes of one layer called `trace`, which is cut (or, with `--engrave`, filled with lines) with the settings of `[layer trace]` or `[defaults]`, the options of `cut` and every check of a drawing. A picture that asks for more than a limit of this section is an error that names the limit; nothing is left to run for a long time.

| Key | Default | Meaning |
|---|---|---|
| `threshold` | 128 | from 0 to 255: a grey level under it is ink (over it with `invert`); `--threshold` overrides it |
| `invert` | off | the light parts are ink and the dark parts are paper; `--invert` turns it on |
| `simplify_mm` | 0.02 | a point is dropped when the line stays within this distance (0 to 5 mm) without it; 0 keeps them all; `--simplify` overrides it |
| `min_area_mm2` | 0.05 | a contour that encloses less than this is a speck and is left out with a note (0 to 1000000); `--min-area` overrides it |
| `max_pixels` | 4000000 | a picture with more pixels is reduced to fit before it is followed (1 to 25000000), with a note |
| `max_contours` | 20000 | a picture with more contours is an error (1 to 1000000) |
| `max_segments` | 2000000 | a picture with more pieces of border is an error (1 to 50000000): it is too detailed to follow its outline |

The keys of `[trace]` are `threshold`, `invert`, `simplify_mm`, `min_area_mm2`, `max_pixels`, `max_contours` and `max_segments`.

### `[tone]`

The tone curve of a picture before it becomes dots. It is the starting point of `phoenix-laser engrave` when `--config` is given (a material over it, the options `--gamma`, `--contrast`, `--brightness`, `--invert` and `--auto-level` over both) and the starting values of the boxes of the window when the file is loaded. With the default values the picture is not changed at all.

| Key | Default | Meaning |
|---|---|---|
| `gamma` | 1 | from 0.1 to 10: more than 1 lightens the middle greys, less than 1 darkens them; black and white stay where they are |
| `contrast` | 0 | from -100 to 100: negative flattens the picture, positive pushes the greys away from the middle |
| `brightness` | 0 | from -100 to 100: a percent of the full range added to every level (positive makes the picture lighter, so it burns less) |
| `invert` | off | black becomes white and white becomes black |
| `auto_level` | off | the darkest level of the picture becomes black and the lightest becomes white |

The keys of `[tone]` are `gamma`, `contrast`, `brightness`, `invert` and `auto_level`.

### `[raster]`

How the lines of a picture are burnt, by `phoenix-laser engrave` (when `--config` is given; the options of the command are applied over it) and by the window. With the default values the program is the same as without this section.

| Key | Default | Meaning |
|---|---|---|
| `grayscale` | off | each dot takes a power in proportion to how dark it is, instead of dots that are burnt or not; white is not burnt. `--dither` on the command line wins over it |
| `min_power_percent` | 0 | the power of the lightest dot that is burnt, from 0 to the power of the engraving (percent of full power) |
| `one_way` | off | every line runs from left to right |
| `scan_offset_mm` | 0 | shift of the lines that run from right to left, from -2 to 2 mm; `phoenix-laser scantest` helps to choose it |
| `dot_correction_mm` | 0 | taken off both ends of each burnt run, from 0 up to half a dot, for the width of the beam |

The keys of `[raster]` are `grayscale`, `min_power_percent`, `one_way`, `scan_offset_mm` and `dot_correction_mm`.

### `[verify]`

The check of a program (`phoenix-laser verify`). Work outside the bed is a failure. A program made by another program often runs the head a little past the bed with the laser off, which is the overscan of its hatch lines, so the person can say how far that is allowed; the option `--overscan-mm` of the command takes the place of this key. In the window, a G-code program that is opened to be seen is checked the same way and the key is the box "Overscan allowed past the bed (mm)" of that mode.

| Key | Default | Meaning |
|---|---|---|
| `overscan_mm` | 0 | how far (mm) the head may go past the bed with the laser off, from 0 to 100; 0 allows none. A move that burns outside the bed fails whatever this says |
| `arc_tolerance_mm` | 0.01 | how far (mm) the straight pieces that an arc (`G2`, `G3`) of the program is cut into may lie from the true arc, from 0.0005 to 1; a finer tolerance gives more pieces. The length, the time, the box and the check against the bed follow the curve |
| `s_max_mismatch_warns` | off | a full power of the controller (`$30`, from a saved answer to `$$`) that is not `s_max` is only a warning. Leave it off: the power is then wrongly scaled and can burn more than asked, which can damage the material or set it on fire. A full power that the answer does not give stays an error, and the settings of an `.eh3d` project cannot turn this on |

The keys of `[verify]` are `overscan_mm`, `arc_tolerance_mm` and `s_max_mismatch_warns`.

With a saved answer to `$$` that lists `$12` (the tolerance at which the controller cuts an arc) and a program that has arcs, `verify --controller` and the report say it when `arc_tolerance_mm` is more than ten times coarser than `$12` (the check is rougher than what the machine cuts) and also when it is more than ten times finer (the machine may stray from the arc more than the check looked at). Exactly ten times either way is not said. Both are warnings in the eight languages and neither changes the program; a `$12` that is not listed or is 0 is not guessed.

### `[grbl]`: the serial port of a controller

The command `grbl` reaches a controller through a network port (`--address`) or a simulator (`--simulator`). A serial port (`--serial PORT`) needs a build with the feature `serial` (the released packages have it; from source, `cargo build --release --features gui,serial`), `serial = on` here and `--confirm-open` at every use, because many boards restart when their port is opened. The settings of an `.eh3d` project cannot turn it on.

| Key | Default | Meaning |
|---|---|---|
| `serial` | off | `on`: `grbl` may open a serial port, in a build with the feature `serial` |
| `serial_baud` | 115200 | the speed of the port: 9600, 19200, 38400, 57600, 115200, 230400, 250000, 460800 or 921600 |
| `serial_settle_ms` | 2000 | how long (ms, from 0 to 10000) the program waits after opening the port for the controller to come back, before it throws away what the controller said and asks |

### `[send]`: what is held back before something goes to the server

The laser plugin of the EH3D server is a simulator that refuses more than 40 % of full power until its own limit is changed, so a program, a vector job and a test fire are held here first to the lower of the limit of the machine (`max_power_percent` of `[machine]`) and this one, and the refusal says which limit it was. Nothing local uses it: the engraving, the cutting and the other commands keep the limit of the machine alone.

| Key | Default | Meaning |
|---|---|---|
| `max_power_percent` | 40 | the most power (a percent of full power) that is sent, from 0.1 to 100 |

### `[test_fire]`: the test fire of the window

A button of the server section of the window that lights the laser at a low power, to find the focus or to see where the work will go. It is off as the program comes and an `.eh3d` project can never turn it on or change these keys. With `button = on` and a server configured, **Test fire...** asks first; then **Hold to fire** fires only while the pointer holds it down. One confirmation is good for one press. The laser is never turned on to be turned off later: a press is a row of short pulses that each end by themselves, and the next one is sent only while the button is still held. Letting go, a pointer that slides off the button, a window without the keyboard, closing it, a screen that draws no frame for 0.3 s, a lost link, a refusal of the server, a program that is sent and the emergency stop all end the press. A pulse already on the way still ends on its own, so the beam may stay on for up to `pulse_s` after the release (more if the link delivers a request late; one request waits 2 s at the most).

The power also has to pass `max_power_percent` of `[machine]` and of `[send]`, the interlocks, and the limits of the server (`test_fire_max_pct`, 1 by default; `test_fire_max_s`; `hand_motion_enabled`). On a machine whose jobs go to its real controller each pulse is a job: the window shows the hash, fires nothing until it is authorised and then asks for the button to be held. If such a job is not known to be over, the program sends the emergency stop and says so. It has been tried on the stand-in of the server only, never on a laser.

| Key | Default | Meaning |
|---|---|---|
| `button` | off | show the button |
| `power_percent` | 1 | the power, a percent of full power, from 0.001 to 10 |
| `pulse_s` | 0.2 | the length of each pulse, from 0.01 to 1 second |
| `max_hold_s` | 5 | the longest one press lasts, from 0.5 to 10 seconds |

### `[journal]`: a journal noted on its own

Off by default. With `auto = on`, after a program is written or sent (the commands that write a program, `server send`, and the export and the send of the window) one line is added to the journal named by `file`, the same one `phoenix-laser journal` reads: the time, the SHA-256, the file name and the note `auto: written`, `auto: sent` or, from the window, `auto: send asked` (the answer of the server is not waited for). A vector job sends a drawing and not a program, so it is not noted. A relative path is taken from the folder the program was started in. A file that is not a journal, has a damaged line or is too large is never written over: the program stays written or sent and the reason is said. A line is not a proof that anything was burnt. The settings of a project never change these two keys.

| Key | Default | Meaning |
|---|---|---|
| `auto` | off | note a line on its own after a program is written or sent |
| `file` | none | the journal; needed when `auto` is on |

### `[zone NAME]`: a forbidden zone of the bed

A rectangle of the bed, in millimetres of the machine, that a program must keep out of. The name is read in any case and a zone written twice is one zone. A program that reaches a zone fails `phoenix-laser verify`, the check of the window and the check before a program is sent to the server (the zone, how many moves reach it and the line of the first are told), and a drawing sent as a vector job is refused when one of its paths reaches a zone of either kind. The edges of a zone count as inside, so a move along an edge is a hit, and the arcs of a program are followed along the curve. At most 64 zones.

| Key | Default | Meaning |
|---|---|---|
| `x_mm`, `y_mm` | 0 | the lower left corner, from -100000 to 100000 |
| `width_mm`, `height_mm` | none | the size, more than 0 and up to 100000; a zone with no size is refused |
| `margin_mm` | 0 | free space kept around the zone, from 0 to 100: the width of the beam and the play of the head |
| `kind` | `no_go` | `no_burn`: the laser must be off inside it, the head may cross it (a clamp lower than the head); `no_go`: the head must not enter it at all (a fixture, a camera, the end of a rail) |

`examples/safety.cfg` shows a zone of each kind and the interlocks.

### `[interlocks]`

The state of the emergency stop, of the enclosure and of the air assist as the file says it. This program reads no sensor: a simulator, a gateway or the person writes the state here, and nothing in it has been tried against a real sensor or a real emergency stop. A pressed emergency stop, and a required interlock that is not in its safe state, fail `verify` and stop a program, a vector job and a test fire from being sent; a state that is not known counts as unsafe. With the defaults nothing is required and nothing changes.

| Key | Default | Meaning |
|---|---|---|
| `estop` | `released` | `released` or `pressed`; pressed stops everything |
| `enclosure` | `unknown` | `closed`, `open` or `unknown` |
| `air_assist` | `unknown` | `on`, `off` or `unknown` |
| `require_enclosure` | off | nothing is sent or fired unless the enclosure is `closed` |
| `require_air_assist` | off | nothing is sent or fired unless the air assist is `on` |
| `cooling` | `unknown` | `on`, `off` or `unknown`: the flow of the cooling of the laser |
| `require_cooling` | off | nothing is sent or fired unless the cooling is `on` |
| `first_run` | `pending` | `done` or `pending`: whether a person says that every step of `phoenix-laser checklist` was done at this machine; the program checks none of them |
| `require_first_run` | off | nothing is sent or fired until `first_run` is `done` |

A project of the suite never changes these keys: the ones of your own settings hold.

### `[macros]`

| Key | Default | What it is |
| --- | --- | --- |
| `file` | none | the file of the macros of the person, one a line: `name = line | line` (`#` starts a comment), up to 16 macros of 32 lines; a relative path starts where the program is run |

The window shows one button for each macro; it works only after the box that lets the next macro move the head is ticked, and the lines go to the machine of `[server]` as a job. A line may say `G0` (with `X`, `Y`, `Z`, `F`, `G53`), `G4 P`, `G20`, `G21`, `G90`, `G91`, `M5`, `M8` and `M9`. Anything else is refused and the whole file with it, so no macro turns the laser on (`M3`, `M4`, `G1`, `G2`, `G3`, `S`, `$`, the words that move the zero and a bare `X10` among it). The program is checked as any other before it is sent. Nothing was tried on a real controller.

### `[presets]`

| Key | Default | What it is |
| --- | --- | --- |
| `book` | default | the book of presets where the window keeps the links of the layers: `default` is `presets-phoenix-laser.cfg` in your settings folder (`%APPDATA%\EH3D` on Windows, `$XDG_CONFIG_HOME/eh3d` or `~/.config/eh3d` elsewhere), `none` keeps no book, and a path names a file of yours (a relative one starts where the program is run) |

The window reads the book when it loads the settings, gives the linked layers the values of their presets again when a drawing is opened and writes the book after every preset made or changed and every link made or cut. A book that is not there yet is made at the first change; a file that cannot be read is told and never written over. The folders of `[paths] allowed` hold for it. The command line does not read this key: it takes `--presets BOOK`. A project of the suite never names this file, nor the one of `[macros]`: the ones of your own settings hold.

### `[camera]`

The board of dark dots that `phoenix-laser camera calibrate` looks for in a picture: a grid laid at a known place of the bed, with the machine axes roughly along the rows and the columns of the picture. The calibration fits a perspective and a radial distortion of the lens (two numbers, only when the board has 12 dots or more) and is refused when the reprojection error is over the limit. `camera rectify` redraws a picture as seen from straight above, for `align`. It reads picture files only: no camera has been used, and the tests draw their pictures (`camera simulate`). The panel **Camera** of the window uses these keys and the bed of `[machine]` for a simulated picture of its own; it reads no file and no camera.

| Key | Default | Meaning |
|---|---|---|
| `columns` | 5 | dots along X, from 3 to 15 |
| `rows` | 4 | dots along Y, from 3 to 15 |
| `pitch_mm` | 50 | the distance between two dots, from 1 to 1000 mm |
| `first_x_mm` | 20 | X of the lower left dot on the machine |
| `first_y_mm` | 20 | Y of the lower left dot on the machine |
| `max_error_px` | 1 | the most reprojection error (root of the mean of the squares), from 0.05 to 20 pixels |

### `[calibrate]`

The test grid made from a material (`phoenix-laser calibrate --material NAME --materials FILE`): a grid of squares with the powers and the feeds spread around the power and the speed of the material, and, when asked, the power of each column and the feed of each row burnt next to the squares. The powers are held between `min_power_percent` (1 %) and `max_power_percent`, the feeds between `min_feed_mm_min` (10 mm/min) and `max_speed_mm_min`, and a value that comes out twice is given once, so the grid never asks for more than the limits allow; the material itself over a limit is refused. `--powers` and `--feeds` give a list and win over the ladder, and the options `--steps`, `--spread`, `--labels`, `--no-labels` and `--label-mm` take the place of these keys. With a material the figures come by default and `--no-labels` takes them away; without a material the output is the same as ever, with figures only when `--labels` asks for them.

| Key | Default | Meaning |
|---|---|---|
| `steps` | 5 | how many powers and how many feeds the ladder has, from 1 to 12 |
| `spread_percent` | 40 | how far the ladder goes below and above what the material says, as a percent of it, from 0 to 90 |
| `labels` | on | with a material, burn the power of each column and the feed of each row next to the squares, at the power and the speed of the material (`--labels` asks for them with lists too) |
| `label_mm` | 3 | the height of the figures, from 1 to 20 mm |
| `min_power_percent` | 1 | the lowest power of the ladder, more than 0 up to 100 % of full power: the ladder is held at it and never goes under |
| `min_feed_mm_min` | 10 | the lowest feed of the ladder, more than 0 up to 30000 mm/min |

In the window, the calibration mode lists the materials of the library: with one picked the grid is made with this ladder and the keys are boxes of the side panel (the figures are a switch), and with none picked it is the grid of the two lists of boxes.

The keys of `[calibrate]` are `steps`, `spread_percent`, `labels`, `label_mm`, `min_power_percent` and `min_feed_mm_min`.

### `[text]`

A line of text burnt with the font of strokes of the program (`phoenix-laser text OUT.nc --text TEXT`): capitals, figures, accented capitals, space, `. , - + / : ! ? ( ) = _ '`, `" # $ % & * ; < > @ [ ] \ | ° ± µ €` and `Ø Å ß ¡ ¿`, each a few strokes on a lattice 4 wide and 6 high. Lower case is burnt as capitals and a new line starts a row; a character that the font has not is refused. The lower left corner of the text is at `--origin X,Y` (the machine origin otherwise), and a text that would go outside of the bed (`--bed X,Y` or the machine of the file) is refused. The power and the speed obey the limits of the machine (`--max-power`, `--max-speed`), and the options `--height-mm`, `--spacing`, `--line-spacing`, `--power`, `--feed` and `--passes` take the place of these keys.

| Key | Default | Meaning |
|---|---|---|
| `height_mm` | 10 | the height of a capital, from 1 up to `max_height_mm` |
| `max_height_mm` | 100 | the tallest letter that is accepted, from 1 to 1000 mm: a bigger one is refused, never cut down |
| `spacing_percent` | 25 | the gap between two letters, as a percent of the height, from 0 to 200 |
| `line_spacing_percent` | 50 | the gap between two rows, as a percent of the height, from 0 to 300 |
| `power_percent` | 20 | more than 0 up to 100, a percent of `s_max` |
| `speed_mm_min` | 1000 | from 1 to 30000 |
| `passes` | 1 | how many times the whole text is burnt, from 1 to 20 |
| `max_chars` | 200 | the most characters a text may have, from 1 to 5000 |
| `max_minutes` | 240 | the longest time that the burning itself may take (the length of every stroke over the speed, all the passes together), from 1 to 1440 minutes: a text that would take longer is refused, never cut down (`--max-minutes`) |
| `align` | left | where the rows of a text of several lines start: `left`, `center` (or `centre`) or `right` (`--align`); the box of the text is the same |
| `mirror` | off | `on` burns the text as its mirror image, for the back of glass or acrylic read from the front (`--mirror`, and `--no-mirror` to undo it) |

The keys of `[text]` are `height_mm`, `max_height_mm`, `spacing_percent`, `line_spacing_percent`, `power_percent`, `speed_mm_min`, `passes`, `max_chars`, `max_minutes`, `align` and `mirror`.

In the window, the text mode has a box for the words and one box for each of these keys (a file of settings fills them); the text is worked out with the same function as the command, from the origin of the machine, and is refused for the same reasons, with the status line naming the box that is wrong. The bed is the one of the machine of the file.

#### A series of texts: a counter and a CSV file

`phoenix-laser text OUT.nc --text 'N{counter:4} {name}' --csv FILE.csv` writes one program for each row of the CSV file, named `OUT_001.nc`, `OUT_002.nc` and so on (three figures, more when there are more than 999). The text holds places: `{counter}` (or `{counter:5}` for five figures with zeros in front, up to 12), `{row}` (the number of the row, from 1) and `{NAME}` (the column of the file that has that name in its first row); `{{` and `}}` are the braces themselves. A place that names nothing, a column that is not there, `{counter}` with no counter and a text longer than 4096 characters are errors with the code `PHOENIX-LASER-VARTEXT-FIELD`; nothing is guessed. `--counter START[,STEP[,COUNT]]` gives the counter (the step is 1 when left out; the count is the number of rows of the file, and is needed when there is no file), and `--counter-project PROJECT.lbrn2` takes it from the variable text of an LBRN2 project, from its current value to its end. `--preview` shows the text of each row and writes nothing.

The CSV file has the names of its columns in the first row; the separator is a comma (a semicolon when the first row has none), a field in double quotes may hold the separator, new lines and `""` for a quote, blank lines are skipped and a row with another number of fields than the first is an error (`PHOENIX-LASER-VARTEXT-CSV`, with the number of the row). Nothing in the file is ever run: a field is only text, and a character the font of strokes has not stops the series. The file is held to `max_csv_bytes`, `max_csv_rows` (also the longest series a counter may make) and `max_csv_columns` of `[limits]`, and a field of more than 1024 characters is refused. Every program is worked out and checked, with the limits of the machine and the bed of the settings, before the first file is written, so a row that cannot be burnt writes nothing; the header of each file names the CSV file and its SHA-256, and the series never writes over the CSV file, the settings or the project it is made from.

### `[qr]`

A QR code burnt by filling its dark modules with lines (`phoenix-laser qr OUT.nc --text DATA`): versions 1 to 4 (21 to 33 modules a side) in byte mode, with the four levels of error correction and the mask with the lowest penalty. A module is a square of `module_mm`, filled with lines `line_mm` apart, so the symbol is dark where the laser burns; leave a light margin of four modules around it on the material. The lower left corner is at `--origin X,Y` (the machine origin otherwise). The options `--ecc`, `--module-mm`, `--line-mm`, `--power`, `--feed` and `--passes` take the place of the keys with the same meaning, and `--print` shows the symbol as text.

Data that does not fit is refused, never cut down: more than `max_bytes` bytes, a version over `max_version` at the level that is asked for, a symbol larger than `max_size_mm`, a fill of more than `max_lines` burning moves, a power or a speed over the limits of the machine (`--max-power`, `--max-speed`) or a symbol that would go outside of the bed (`--bed X,Y` or the machine of the file). The data is never written into a comment of the program.

| Key | Default | Meaning |
|---|---|---|
| `module_mm` | 1 | the side of a module, from 0.2 to 10 mm |
| `line_mm` | 0.1 | the distance between the lines that fill a module, from 0.02 mm up to `module_mm` |
| `power_percent` | 20 | more than 0 up to 100, a percent of `s_max` |
| `speed_mm_min` | 1000 | from 1 to 30000 |
| `passes` | 1 | how many times the whole symbol is burnt, from 1 to 20 |
| `max_bytes` | 40 | the most bytes of data, from 1 to 78 |
| `max_version` | 4 | the largest version of the symbol, from 1 to 4 (a version holds 14, 26, 42 or 62 bytes at level M) |
| `ecc` | M | the level of error correction: `L`, `M`, `Q` or `H` |
| `max_size_mm` | 100 | the largest side of the symbol, from 1 to 1000 mm |
| `max_lines` | 100000 | the most burning moves of the program, all the passes together, from 1 to 1000000 |
| `border_modules` | 0 | the width in modules, from 0 to 8, of a burnt border around an inverted symbol, so it is left bare in a burnt plate (`--border-modules`, only with `invert`); the square with its border counts as the symbol for the origin, the bed and `max_size_mm` |
| `max_minutes` | 240 | the longest time that the burning itself may take (the length of every burnt line over the speed, all the passes together), from 1 to 1440 minutes: a symbol that would take longer is refused, never cut down (`--max-minutes`) |
| `mirror` | off | `on` burns the symbol as its mirror image, for the back of glass or acrylic read from the front (`--mirror`, and `--no-mirror` to undo it) |
| `overscan_mm` | 0 | the run-up at each end of a burnt line, from 0 to 20 mm: the head runs up to the line and out past its end with the laser off, so it is at speed all along the burnt part (`--overscan-mm`); a run-up that would leave the bed is refused |
| `invert` | off | `on` burns the light modules instead of the dark ones, so the symbol is left bare in a burnt plate (`--invert`, and `--no-invert` to undo it); the limits hold over the light modules too |

The keys of `[qr]` are `module_mm`, `line_mm`, `power_percent`, `speed_mm_min`, `passes`, `max_bytes`, `max_version`, `ecc`, `max_size_mm`, `max_lines`, `max_minutes`, `overscan_mm`, `mirror`, `invert` and `border_modules`.

In the window, the QR mode has a box for the data, a choice of `ecc`, a switch for `invert` and one box for each of the other numbers (a file of settings fills them); the symbol is worked out with the same function as the command, from the origin of the machine, and is refused for the same reasons, with the status line naming the box that is wrong. The bed is the one of the machine of the file.

### `[barcode]`

A Code 128 barcode burnt by filling its bars with lines along their height (`phoenix-laser barcode OUT.nc --text DATA`): the characters from space to `~` are written in set B, and a text of an even number of figures only is written in set C (two figures to a symbol), which is half as wide. A symbol is 11 modules wide and the stop is 13, and a module is `module_mm` wide, so the barcode is dark where the laser burns; leave a light margin of ten modules at each side on the material. The lower left corner is at `--origin X,Y` (the machine origin otherwise). The options `--module-mm`, `--height-mm`, `--line-mm`, `--power`, `--feed` and `--passes` take the place of the keys with the same meaning.

Data that cannot be written is refused, never cut down: a byte that is not a printable character, more than `max_chars` characters, a barcode wider than `max_width_mm`, a fill of more than `max_lines` burning moves, a burning that would take more than `max_minutes`, a power or a speed over the limits of the machine (`--max-power`, `--max-speed`) or a barcode that would go outside of the bed (`--bed X,Y` or the machine of the file). The data is never written into a comment of the program.

| Key | Default | Meaning |
|---|---|---|
| `module_mm` | 0.4 | the width of the narrowest bar, from 0.1 to 5 mm |
| `height_mm` | 10 | the height of the bars, from 1 to 100 mm |
| `line_mm` | 0.1 | the distance between the lines that fill a bar, from 0.02 mm up to `module_mm` |
| `power_percent` | 20 | more than 0 up to 100, a percent of `s_max` |
| `speed_mm_min` | 1000 | from 1 to 30000 |
| `passes` | 1 | how many times the whole barcode is burnt, from 1 to 20 |
| `max_chars` | 20 | the most characters of data, from 1 to 80 |
| `max_width_mm` | 150 | the widest barcode, from 1 to 1000 mm |
| `max_lines` | 100000 | the most burning moves of the program, all the passes together, from 1 to 1000000 |
| `max_minutes` | 240 | the longest time that the burning itself may take (the length of every line over the speed, all the passes together), from 1 to 1440 minutes (`--max-minutes`) |
| `mirror` | off | `on` burns the barcode as its mirror image, for the back of glass or acrylic read from the front (`--mirror`, and `--no-mirror` to undo it) |

The keys of `[barcode]` are `module_mm`, `height_mm`, `line_mm`, `power_percent`, `speed_mm_min`, `passes`, `max_chars`, `max_width_mm`, `max_lines`, `max_minutes` and `mirror`.

In the window, the barcode mode has a box for the data, a switch for `mirror` and one box for each of the other keys (a file of settings fills them); the barcode is worked out with the same function as the command, from the origin of the machine, and is refused for the same reasons, with the status line naming the box or the reason.

### `[marks]`

Positioning marks burnt with a low power (`phoenix-laser marks OUT.nc --size W,H`): an L at each corner of the rectangle of the work, and a cross in the middle when `centre_cross` is on, so that the material can be put back in the same place after it is taken out and a second job can be lined up with the first. The rectangle starts at `--origin X,Y` (the machine origin otherwise) and is `W` by `H` mm; the marks lie on its edges, or `margin_mm` outside of them. Unlike the frame, which is traced with the laser off, the marks are burnt: they obey the limits of power and of speed of the machine (`--max-power`, `--max-speed`) and are refused when they would go outside of the bed (`--bed X,Y` or the machine of the file) or when an arm is longer than half a side of the rectangle that the marks go round. The options `--arm-mm`, `--margin-mm`, `--power`, `--feed`, `--passes` and `--centre-cross` (and `--no-centre-cross`) take the place of the keys with the same meaning.

| Key | Default | Meaning |
|---|---|---|
| `arm_mm` | 5 | the length of each arm of an L, from 1 to 100 mm; at most half a side of the rectangle the marks go round |
| `margin_mm` | 0 | how far outside of the rectangle of the work the marks are burnt, from 0 to 50 mm |
| `power_percent` | 10 | more than 0 up to 100, a percent of `s_max` |
| `speed_mm_min` | 1000 | from 1 to 30000 |
| `passes` | 1 | how many times the marks are burnt, from 1 to 20 |
| `centre_cross` | off | `on` burns a cross in the middle of the rectangle too, with arms half as long as an arm of an L |

The keys of `[marks]` are `arm_mm`, `margin_mm`, `power_percent`, `speed_mm_min`, `passes` and `centre_cross`.

In the window, the marks mode has boxes for the size of the rectangle (50 x 50 mm until they are changed), one box for each key and a switch for `centre_cross`; the lower left corner of the rectangle is the origin of the machine, and the marks are refused for the same reasons as by the command. A button, `Size from the work`, puts the width and the height of what the open picture, drawing or outline burns in the two boxes (the box the frame takes, rounded up to a hundredth of a millimetre and at least 1 mm), so that the marks go round exactly the work; the marks are placed from the origin, where the work is placed too.

Where the material lies, from a picture (`phoenix-laser align`): `align PICTURE.pgm|png --size W,H --px-per-mm S` finds the marks that `marks` burns (the same `--size`, `--origin`, `--arm-mm`, `--margin-mm` and `--centre-cross`, or the `[marks]` section of `--config`) in a picture of the bed taken from straight above. The picture has the machine axes along its rows and columns, the origin of the machine at its lower left corner and `S` pixels to the millimetre; a dark pixel is one at or below `--threshold` (128 by default), and a dark spot of fewer than 4 pixels is dust. Each mark that should be there takes the nearest spot within `--max-shift-mm` (20 by default), and the turn and the shift that fit them best are printed: the shift (`dx`, `dy`, in mm, to add to the origin of the work, with the `--origin` to use next) and the turn in degrees about the origin of the machine, with how far the marks are from lying as one piece. A picture in which a mark is missing, a turn over `--max-angle-deg` (5 by default), marks that are over 1 mm from the best fit and a picture with more than 256 dark spots are refused with the reason. `align --simulate OUT.pgm --size W,H --px-per-mm S [--shift DX,DY] [--turn DEG] [--picture-px W,H]` draws the picture a simulated camera would take of the marks moved and turned by a known amount (the picture covers the bed of the settings, or the marks and 10 mm round them); the tests read it back to a fraction of a millimetre and of a degree. The command reads a picture file, not a camera, and it has only been tried on simulated pictures: the lens, the light and the dust of a real bed, and a mark cut by the edge of the picture, are still to be tried on a real camera. It writes nothing but the simulated picture, and never over the settings it is made from.

### `[server]`

The way to the EH3D server (`phoenix-laser server`): a G-code program goes to the `laser` plugin of EH3D-SERVER as a job, and the job is followed, held, let go on and stopped. The link is the shared client of the suite (`eh3d-serverclient` of EH3D-COMMON), so the keys have the names and the ranges every program of the suite reads. Nothing is sent while `server_address` is empty.

| Key | Default | Meaning |
|---|---|---|
| `server_address` | empty | `host:port` of the server (for example `192.0.2.10:18200`); empty means there is no server; no space or control character |
| `server_token` | empty | the token of this program; it is never printed, and the variable `PHOENIX_LASER_SERVER_TOKEN` is used when the file does not give one; no space or control character |
| `server_machine` | empty | the id of the laser machine on the server: letters, digits, `_` and `-`, up to 64 |
| `server_timeout_s` | 15 | the seconds one try may take, from 1 to 120 |
| `server_retries` | 2 | the tries more after a failure on the network, from 0 to 5; a request that makes something is never sent twice |
| `server_mdns` | off | `on` looks for the server on the local network; the program has no resolver of its own yet, so `on` finds nothing |
| `server_station_key` | empty | the key of this station on the server (`eh3dst_...`), write-only: the login sends it, so the server counts the login as made at the workshop and not on a phone |
| `server_plain_any_host` | off | `on` lets plain HTTP go to an address outside the local network (off: only this computer and private addresses) |
| `server_tls_pin` | empty | with an `https://` address: the SHA-256 fingerprints of the certificate of the server (64 hexadecimal digits, colons allowed, up to 4, comma-separated); only a certificate with one of them is taken |
| `server_tls_pinning` | on | `off` takes any certificate of an `https://` address (still encrypted, but whoever answers is believed): a bench only |
| `server_token_keychain` | on | the token is kept in the keychain of the system (Windows Credential Manager, the macOS keychain or the Secret Service), not in this file, under the address of the server, so another address does not get it: a token written here is moved there when the window or `phoenix-laser server` reads the file, and its line is left empty. `off`, or with no keychain, keeps it in the file, which only its owner can read. The one switch of the client of the suite |

The keys of `[server]` are `server_address`, `server_token`, `server_machine`, `server_timeout_s`, `server_retries`, `server_mdns`, `server_station_key`, `server_plain_any_host`, `server_tls_pin`, `server_tls_pinning` and `server_token_keychain`. `--address HOST:PORT` and `--machine ID` of the command win over the file.

In the window, the section for the server shows the panel that every program of the suite shows (`eh3d-view` of EH3D-COMMON): the boxes for the address, the token of the program, the id of the machine and the limits of the link (`server_timeout_s`, `server_retries` and `server_mdns`), a button that tests the connection, the state of the link and a login with a name and a password for the application `laser`. The login keeps its token in memory only and the job that is sent uses it when the settings give no token; what is applied in the panel is used from then on, and the settings file is not rewritten. Below the panel, a button sends the program that the window has worked out (after the guards of the export: a frame that lights the laser and was not confirmed is not sent), shows how far the job is, and holds it, lets it go on or stops it with the emergency stop. A G-code program that was opened to be seen is sent as it is only when the check of the window passes for exactly the bytes that are open, the check against the limits of `[machine]` passes too and the box `I checked this program and send it as it is` is ticked (it is asked again for every program that is opened). When the section is shown the window asks the server, once for each address and machine and again with **Check the machine**, what the machine does (this sends the token, and changes nothing): it says whether the jobs of the machine go to its real controller, are simulated or the server does not say, as it was at that check, and a job that was running and that the window does not follow is offered with **Follow that job**, to be seen, held and stopped like one sent from the window. `server status` says where the jobs go too. Closing the window leaves the job where it is on the server. The stop goes over a connection and a thread of its own, so a reading of the job or an order that hangs does not delay it. Its first attempt waits 3 s at the most (less when `server_timeout_s` is less), each attempt that fails doubles the wait up to `server_timeout_s`, and `server_retries` does not apply to it, because it is sent again anyway. An order that the server refuses, or a server that stops answering, does not end the following: the job stays followed, and the stop available, until it is known to have ended. A stop that does not arrive is sent again until the server takes it or the job is known to have ended, and meanwhile a large warning says to use the physical emergency stop of the machine.

`phoenix-laser server vector DRAWING.svg|dxf` sends a drawing as a `vector` job instead of a program: the paths of the layers that are not skipped, in the millimetres of the machine with the y axis up (the origin and the alignment of the settings apply), and one operation for each layer and each sub-layer from the settings (`cut` or `engrave`, the power, the speed and the passes, with the options of the drawing commands over them; engraving first, then the `order`, and 64 operations at the most). The limit of power and of speed and the bed of `[machine]` are checked first, as they are for a program, and at most 400000 points go. The plugin of the server makes its own program from the shapes. The kerf of a cut (`kerf`, `kerf_side`) and the hatch of an engraving (`hatch_spacing`, `hatch_angle`, `hatch_cross`, with `overscan_mm` of `[machine]`) go with their operation when the machine says it takes them (`laser_vector_shape` of the server), and the tabs or the perforation of a cut when it says it takes those (`laser_vector_bridges`; a cut that asks for both is then refused); with a server that does not, they are not applied. The command says what is not applied for each operation that asked for it (write the program with `phoenix-laser vector` and use `send` to apply it). `--follow` stays until the job ends.

`phoenix-laser server material-tests [--material NAME]` lists the results of material tests that the server keeps, the newest first, and `phoenix-laser server material-test-add TEST.json` keeps one: the file is one JSON object with `material`, `kind` (`power_speed`, `interval`, `kerf` or `cut`), `power_pct`, `speed_mm_min` and `passes`, and, when known, `thickness_mm`, `interval_mm`, `kerf_mm`, `machine` and `note`; the server checks it. They are records: they change no setting and no limit. The window has them too (**Prepare**, **Material tests**): it asks the server only when a button is pressed, and it can write the power, speed and passes of a test into the boxes of a layer of the table and, when the test has them, its interval into the hatch spacing and its kerf into the kerf of the layer (not its mode), refused and not lowered when over a limit of the machine or of the chosen material or outside what a layer takes; nothing is sent and nothing moves. Tried on the stand-in of the server only.

`phoenix-laser server test-fire --power-percent P [--seconds S] --confirm-fire` fires the laser for a moment with no job, to find the focus. The power is above 0 and up to the limit of power of `[machine]`, the time is from 0.01 to 10 seconds (0.05 when it is not given), and because it lights the laser it is not sent without `--confirm-fire`. The server refuses it while a job runs, while an emergency stop holds the machine, with the enclosure open or the air assist off when the machine asks for them, and above its own limit of a test fire (`test_fire_max_pct` and `test_fire_max_s`, lower than the ones of this program); the refusal is told by its code in the language of the system and nothing is fired. A test fire is never sent twice.

The token travels in the clear over plain HTTP: use it on a network you trust or through a tunnel; the program says so when the address is not a private one. `send` checks the program against the limits of `[machine]` (the limit of power and of speed, the bed) as `verify` does, and a program that fails, or one of more than 200000 lines, is not sent; the server holds the job to its own limits too. `stop` is the emergency stop of the laser machine: the job ends at once and the machine is latched, so that no program is taken until an administrator runs `release`; a machine that says it is latched is not sent a program. Nothing here has run against a real laser, and the `laser` plugin of the server is a simulator so far.

### `[job]`: where the work starts and how long it takes

The work is placed by one of the nine points of its box, and that point goes to the origin of the machine (`origin_x` and `origin_y` of `[machine]`). With `align = page` in `[read]` the drawing is not moved at all (an absolute start: the coordinates are the ones it was drawn with, plus the origin) and `anchor` has no effect. The acceleration is the one the time of the work counts at every corner; the time is given as a range, from every move at its own feed with no braking at all to the time of the preview of the program, which brakes at every corner (the passes are in both, because the program holds each of them).

| Key | Default | Meaning |
|---|---|---|
| `anchor` | bottom_left | the point of the box of the work that goes to the origin: `bottom_left`, `bottom`, `bottom_right`, `left`, `center`, `right`, `top_left`, `top` or `top_right` |
| `accel_mm_s2` | 1000 | the acceleration of the head for the time of the work, from 1 to 100000 mm/s2 |

The keys of `[job]` are `anchor` and `accel_mm_s2`. `report --controller` and `verify --controller` take the acceleration and the rapid speed from a saved answer to `$$` instead (the slower of `$120` and `$121`, and of `$110` and `$111`, when both are listed) and keep the settings for what it does not list; `verify --accel` stays over the controller.

### `[paths]`: the folders the files are kept to

| Key | Default | Meaning |
|---|---|---|
| `allowed` | none | folders, separated by `;`, that every file the command line reads (a drawing, a picture, a program, a book of presets) or writes (a program, a drawing, a picture) has to be in; none keeps no file to any folder |

The keys of `[paths]` are `allowed`. The folders must exist and are compared as the system resolves them (a `..` in a name, or a link, that leads out of them is out), also for a file that is not there yet (its folder is what counts). A file outside of them is refused with the folder list named in the error, before anything is read or written. It holds for the commands that name the settings file with `--config` (the libraries of materials and the projects of the suite are kept to the list too) and for the window, from the moment it loads a settings file that has the list: a drawing, a picture, a program, a library or a settings file outside of the folders is not read, and a program, a drawing, a picture, a library or a project is not written there. The settings file of the command line and the saved answers of a controller are not kept to the list. A settings file that the window loads later can only narrow the folders that hold: a list that reaches outside of them is refused and the window stays as it was, and a file with no list changes nothing, so the restriction never loosens while the window runs. A project of the suite never changes the list.

### `[live]`: the range of the live adjustment

While a job runs, the power and the speed can be adjusted as a percent of what the program has. The adjustment is a calculation held by the range below, by the limit of power and of speed of `[machine]`, by the limit sent to the server (`[send]`) and, for the low power of the pilot, by `max_pilot_percent` of `[frame]`; the lowest limit wins, and a value that was held is told with the limit that held it. By default the adjustment can lower a value to a tenth and never raise it.

| Key | Default | Meaning |
|---|---|---|
| `power_min_percent` | 10 | the lowest percent of the power of the program that can be asked, from 1 to 200 and no more than `power_max_percent` |
| `power_max_percent` | 100 | the highest percent of the power of the program that can be asked, from 1 to 200; the limits of the machine and of the server still hold over it |
| `speed_min_percent` | 10 | the lowest percent of the speed of the program, from 1 to 200 and no more than `speed_max_percent` |
| `speed_max_percent` | 100 | the highest percent of the speed of the program, from 1 to 200; the limit of speed of the machine still holds over it |

The keys of `[live]` are `power_min_percent`, `power_max_percent`, `speed_min_percent` and `speed_max_percent`.

In the window, the live adjustment can write the adjusted power and speed into the table of layers (the program is then worked out and sent again), or send them to the job that is followed on the server (`POST /work/machines/{id}/laser/adjust`, also `phoenix-laser server adjust --power-percent P --speed-percent S`). The server takes the adjustment only when `laser_live_adjust` is on in its settings, which is off by default; the percents are whole numbers of what the job was planned with, from 10 to 200, inside the range below, and then inside the bounds that the server gives for the job (by default it only lowers the power and only raises the speed, because a slower head burns more). A request that would be refused is not sent and says why, and a refusal leaves the job as it was. Whatever raises the power or slows the head needs a confirmation of the percents typed before it is sent (`--confirm-raise` on the command line), whatever the range says about the table. Tried on the stand-in of the server only: nothing was adjusted on a laser. A job that was taken up with **Follow that job** was not sent by the window, which does not know its power or speed: only a power at or under what the job was planned with can be sent to it, and the speed goes as planned. With the default range it only lowers a value. A maximum over 100 is what lets it raise one: the window then asks for a confirmation of the percents typed before it writes a raise, and the value never goes over the limits of the machine or of the server, whatever the maximum says.

### `[defaults]` and `[layer NAME]`

| Key | Default | Range | Meaning |
|---|---|---|---|
| `mode` | cut | `cut`, `engrave`, `skip` | what is done with the layer; a skipped layer is not even used to place the work |
| `power` | 50 | more than 0 up to 100 | percent of `s_max` |
| `speed` | 600 | 1 to 30000 | mm/min |
| `passes` | 1 | 1 to `max_passes` | how many times |
| `focus_step` | 0 | -20 to 20 | mm the focus moves on at each pass (the total may not pass 100 mm) |
| `kerf` | 0 | 0 to 5 | width of the beam in mm |
| `kerf_side` | none | `none`, `auto`, `inside`, `outside` | on which side of the line the beam goes |
| `tabs` | 0 | 0 to 100 | bridges left on the outline of a piece |
| `tab_width` | 1 | 0 to 100 | width of a bridge in mm |
| `perf_cut` | 0 | 0, or 0.1 to 100 | perforation of a cut: the length burnt, in mm; 0 cuts the line whole |
| `perf_gap` | 0 | 0, or 0.1 to 100 | perforation of a cut: the bridge left after each burnt length, in mm; given together with `perf_cut` |
| `hatch_angle` | 0 | -360 to 360 | degrees |
| `hatch_spacing` | 0.1 | 0.01 to 5 | mm between the lines |
| `hatch_cross` | off | `on`, `off` | fill a second time with lines at right angles to the first ones (`hatch_angle` + 90 degrees), in every pass; the limit of lines holds over each set |
| `air` | off | `on`, `off` | the air assist blows while this layer is worked (with `air_command` in `[machine]`) |
| `order` | 0 | any whole number | the layers of a kind are done from the lowest |

### `[sublayer LAYER/LABEL]`: an extra pass over a layer

A layer can be worked more than once with other settings: a fill and then an outline, a light mark and then a deep cut. Each extra pass is a `[sublayer LAYER/LABEL]` section, where `LAYER` is a layer that has its own `[layer LAYER]` section and `LABEL` is 1 to 40 letters, figures, `-` or `_` that tell the passes of the layer apart (a layer that is itself named with a slash is split at its last slash). A sub-layer works the same shapes as its layer, starts from the settings of the layer (wherever in the file the layer is written) and changes what it says, with the same keys and ranges as the table above. A layer has at most 8 sub-layers and a file at most 512. Every sub-layer is held by the limits of `[machine]` like a layer is (a sub-layer that is `skip` is not), and an error names the sub-layer, as `sublayer red/outline`. The program writes each pass under a comment `; layer red/outline: ...`. A layer that is `skip` is skipped with all its sub-layers, and a drawing sent to the server as a vector job carries each sub-layer as an operation of its own, engraving first. In the window, a button writes the extra passes into the settings file that is open: it replaces the `[sublayer]` sections of the layers of the drawing, adds the `[layer]` section a pass needs and keeps every other line.

## Not tried

Nothing here has cut or engraved anything on a machine: the program is tested on a computer with drawings written by hand, and the G-code has to be checked by a person before it is run.
