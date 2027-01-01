// =============================================================================
// EH3D-PHOENIX-LASER - src/main.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-LASER - command line.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
#![forbid(unsafe_code)]

mod camcli;
mod cli_args;
mod outfile;
mod projcli;
mod series_cli;
mod testcli;

use cli_args::{finish, flag, num, switch};
use eh3d_phoenix_laser::barcode;
use eh3d_phoenix_laser::calibrate::{
    focus_grid, focus_test, grid, labelled_grid, ladder, series, Grid, Labels,
};
use eh3d_phoenix_laser::contract;
use eh3d_phoenix_laser::cut::{self, layer_times, layers as layer_list, plan, Plan};
use eh3d_phoenix_laser::density::Density;
use eh3d_phoenix_laser::dither::{dither, Method};
use eh3d_phoenix_laser::dxf::read_dxf;
use eh3d_phoenix_laser::energy::describe;
use eh3d_phoenix_laser::export;
use eh3d_phoenix_laser::frame::{self, Frame};
use eh3d_phoenix_laser::gate;
use eh3d_phoenix_laser::gcode_out::{header, sha256_hex, Header};
use eh3d_phoenix_laser::grblset;
use eh3d_phoenix_laser::guard::Zone;
use eh3d_phoenix_laser::job;
use eh3d_phoenix_laser::lang::{Lang, Msg};
use eh3d_phoenix_laser::lasermode::LaserMode;
use eh3d_phoenix_laser::lbrn2::{read_lbrn2, read_project};
use eh3d_phoenix_laser::materials::{self, Material};
use eh3d_phoenix_laser::pathlist;
use eh3d_phoenix_laser::preview;
use eh3d_phoenix_laser::qr;
use eh3d_phoenix_laser::raster::{engrave_cells, overscan_for, Cells, Params};
use eh3d_phoenix_laser::register;
use eh3d_phoenix_laser::report;
use eh3d_phoenix_laser::safety;
use eh3d_phoenix_laser::server::{self, Order};
use eh3d_phoenix_laser::svg::read_svg;
use eh3d_phoenix_laser::testfiles;
use eh3d_phoenix_laser::text as laser_text;
use eh3d_phoenix_laser::tone::Tone;
use eh3d_phoenix_laser::trace;
use eh3d_phoenix_laser::vconfig::{self, KerfSide, LayerMode, LayerParams, Settings};
use eh3d_phoenix_laser::vector::{decode_text, Drawing, ReadOptions};
use eh3d_phoenix_laser::verify;
use eh3d_phoenix_laser::window::same_file;
use std::env;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

/// A program larger than this is not read by `preview`.
const MAX_PROGRAM_BYTES: u64 = 256 << 20;

const HELP: &str = "phoenix-laser: laser engraving from an image

  phoenix-laser engrave IMAGE|PROJECT.lbrn2 OUT.nc --width-mm 50 [--picture N] [--dot-mm 0.1] [--feed 3000] [--power 50] [--smax 1000] [--replace]
                [--dither fs|atkinson|threshold|bayer|jarvis|stucki|sierra|burkes|halftone|newsprint] [--threshold 128] [--overscan MM|auto] [--accel 1000] [--origin X,Y] [--dry-run]
                [--gamma 1] [--contrast 0] [--brightness 0] [--invert] [--auto-level] [--crop LEFT,TOP,RIGHT,BOTTOM] [--turn 90|180|270 | --flip horizontal|vertical] [--height-mm MM] [--max-power 100] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
                [--material NAME --materials FILE] [--grayscale [--min-power P]] [--one-way] [--scan-offset MM] [--dot-correction MM]
  phoenix-laser scantest OUT.nc --offsets -0.2:0.2:0.05 --power P --feed MM/MIN [--square-mm 8] [--gap-mm 3] [--line-mm 0.2] [--label-mm 2|--no-labels] [--smax N] [--max-power P] [--max-speed MM/MIN] [--bed X,Y] [--config FILE] [--profile NAME] [--replace]
  phoenix-laser calibrate OUT.nc --powers 20,40,60,80|20:80:20 --feeds 1000,2000,3000|1000:3000:1000 [--smax 1000] [--max-power 100] [--max-speed MM/MIN] [--config FILE] [--profile NAME] [--replace]
  phoenix-laser matrix OUT.lbrn2 --powers 20:80:20 --feeds 600:2400:600 [--square-mm 8] [--gap-mm 3] [--outline] [--max-power 100] [--max-speed MM/MIN] [--config FILE] [--profile NAME] [--replace]
  phoenix-laser ytest OUT.lbrn2 [--replace]
  phoenix-laser presets BOOK.cfg [--lang CODE]
  phoenix-laser calibrate OUT.nc --material NAME --materials FILE [--steps 5] [--spread 40] [--labels|--no-labels] [--label-mm 3] [--smax 1000] [--max-power 100] [--max-speed MM/MIN] [--config FILE] [--profile NAME] [--replace]
  phoenix-laser info IMAGE
  phoenix-laser cut DRAWING OUT.nc [--config FILE] [--project-layers] [--power P] [--speed MM/MIN] [--passes N] [--focus-step MM] [--kerf MM] [--kerf-side none|auto|inside|outside] [--replace]
                [--tabs N] [--tab-width MM] [--smax N] [--overscan MM] [--origin X,Y] [--bed X,Y] [--max-power P] [--max-speed MM/MIN] [--profile NAME] [--material NAME --materials FILE] [--presets BOOK.cfg] [--dpi N] [--tolerance MM] [--dry-run]
                [--objects FILE] [--object ID=key:value,...] [--object-excess reject|clamp]
                [--only-layer NAME ...] [--skip-layer NAME ...] [--scale PERCENT] [--turn 90|180|270] [--flip horizontal|vertical]
  phoenix-laser vector DRAWING OUT.nc [the options of cut] [--angle DEG] [--spacing MM] [--cross|--no-cross] [--replace]
  phoenix-laser split DRAWING OUT.nc --zone W,H [--dry-run] [the options of cut] [--replace]
  phoenix-laser layers DRAWING [--json] [--config FILE] [--project-layers] [--dpi N] [--accel MM/S2]
  phoenix-laser objects DRAWING [--json] [--config FILE] [--dpi N] [--tolerance MM]
  phoenix-laser convert DRAWING OUT.svg|dxf [--config FILE] [--dpi N] [--tolerance MM] [--replace]
  phoenix-laser outline DRAWING OUT.svg|dxf --offset MM [--layer NAME] [--name NAME] [--outline-only] [--config FILE] [--dpi N] [--tolerance MM] [--replace]
  phoenix-laser repeat DRAWING OUT.svg|dxf --grid COLUMNSxROWS [--gap MM[,MM]] [--config FILE] [--dpi N] [--tolerance MM] [--replace]
  phoenix-laser nest DRAWING OUT.svg|dxf --sheet WIDTH,HEIGHT [--gap MM] [--margin MM] [--rotate none|quarter] [--by box|shape] [--copies N] [--fill] [--sheets N] [--keep-out] [--in-holes] [--json] [--config FILE] [--dpi N] [--tolerance MM] [--replace]
  phoenix-laser post PROGRAM.nc OUT --post smoothie|marlin|FILE [--config FILE] [--profile NAME] [--replace]
  phoenix-laser rotary PROGRAM.nc --diameter MM [--steps-per-rev N] [--y-steps N] [--max-rpm N] [--roller-diameter MM] [--write OUT.nc [--config FILE]] [--json] [--replace]
  phoenix-laser grbl ports | read|write|laser-mode on|off --address HOST:PORT | --serial PORT --confirm-open | --simulator [--set NUMBER=VALUE ...] [--save FILE] [--timeout S] [--confirm-write] [--confirm-dangerous] [--config FILE] [--profile NAME] [--replace]
  phoenix-laser trace IMAGE OUT.nc --width-mm W [--threshold 128] [--invert] [--simplify MM] [--min-area MM2] [--engrave] [the options of cut] [--replace]
  phoenix-laser materials FILE
  phoenix-laser record LIBRARY --material NAME [--power P] [--speed MM/MIN] [--passes N] [--kerf MM | --gap MM [--strips 10]] [--replace] [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
  phoenix-laser merge LIBRARY OTHER [--keep-mine|--take-theirs|--keep-both]
  phoenix-laser focus OUT.nc --z-step MM [--z-start MM] [--steps 9] [--length 10] [--spacing 2] [--feed 1000] [--power 30 | --powers 10,20,30] [--smax 1000] [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME] [--replace]
  phoenix-laser text OUT.nc --text TEXT | --project-text PROJECT.lbrn2 [--text-number N] [--csv FILE.csv] [--counter START[,STEP[,COUNT]] | --counter-project PROJECT.lbrn2] [--preview] [--height-mm 10] [--spacing 25] [--line-spacing 50] [--power 20] [--feed 1000] [--passes 1] [--max-minutes 240] [--align left|center|right] [--mirror] [--origin X,Y] [--bed X,Y] [--smax N] [--fit-width MM] [--replace]
                [--counter-file FILE [--counter-step N] [--counter-count N]] [--rows FIRST-LAST] [--name-by COLUMN] [--sheet COLUMNS[,GAP[,GAP_Y]] [--qty-column COLUMN]] [--date YYYY-MM-DD] [--time HH:MM]
                [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
  phoenix-laser qr OUT.nc --text DATA [--ecc L|M|Q|H] [--module-mm 1] [--line-mm 0.1] [--power 20] [--feed 1000] [--passes 1] [--max-minutes 240] [--invert] [--border-modules 0] [--overscan-mm 0] [--mirror] [--origin X,Y] [--bed X,Y] [--smax N] [--print] [--replace]
                [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
  phoenix-laser barcode OUT.nc --text DATA [--module-mm 0.4] [--height-mm 10] [--line-mm 0.1] [--power 20] [--feed 1000] [--passes 1] [--max-minutes 240] [--mirror] [--origin X,Y] [--bed X,Y] [--smax N] [--replace]
                [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
  phoenix-laser marks OUT.nc --size W,H [--origin X,Y] [--arm-mm 5] [--margin-mm 0] [--power 10] [--feed 1000] [--passes 1] [--centre-cross|--no-centre-cross] [--bed X,Y] [--smax N] [--replace]
                [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
  phoenix-laser align PICTURE.pgm|png --size W,H --px-per-mm S [--origin X,Y] [--arm-mm 5] [--margin-mm 0] [--centre-cross|--no-centre-cross] [--threshold 128] [--max-shift-mm 20] [--max-angle-deg 5] [--replace]
                [--config FILE] [--profile NAME] | --simulate OUT.pgm --size W,H --px-per-mm S [--shift DX,DY] [--turn DEG] [--picture-px W,H]
  phoenix-laser server status|release [--address HOST:PORT] [--machine ID] [--config FILE] [--profile NAME]
  phoenix-laser server send PROGRAM.nc [--name TEXT] [--follow] [--authorize HASH] | job|pause|resume|stop JOB [--address HOST:PORT] [--machine ID] [--config FILE] [--profile NAME]
  phoenix-laser server vector DRAWING.svg|dxf [--name TEXT] [--follow] [--authorize HASH] [--address HOST:PORT] [--machine ID] [--config FILE] [--profile NAME] [--material NAME] [--power P] [--speed MM/MIN] [--passes N]
  phoenix-laser server test-fire --power-percent P [--seconds S] --confirm-fire [--authorize HASH] [--address HOST:PORT] [--machine ID] [--config FILE] [--profile NAME]
  phoenix-laser server adjust [--power-percent P] [--speed-percent S] [--confirm-raise] [--address HOST:PORT] [--machine ID] [--config FILE] [--profile NAME]
  phoenix-laser server material-tests [--material NAME] | material-test-add TEST.json [--address HOST:PORT] [--machine ID] [--config FILE] [--profile NAME]
  phoenix-laser frame OUT.nc --size W,H | --gcode PROGRAM.nc [--origin X,Y] [--margin MM] [--feed 3000] [--laps 1] [--bed X,Y] [--smax N] [--replace]
                [--pilot P --confirm-laser-on] [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
  phoenix-laser preview PROGRAM.nc [OUT.svg] [--accel 1000] [--rapid 6000] [--smax N] [--laser-watts W] [--bed X,Y] [--width-px 900] [--density CELL_MM] [--config FILE] [--profile NAME] [--replace]
  phoenix-laser verify PROGRAM.nc [--config FILE] [--profile NAME] [--smax N] [--max-power P] [--max-speed MM/MIN] [--bed X,Y] [--overscan-mm MM] [--accel 1000] [--expect-sha256 HASH] [--controller SETTINGS.txt] [--json]
  phoenix-laser controller SETTINGS.txt [--compare OLDER.txt] [--config FILE] [--profile NAME] [--smax N] [--bed X,Y] [--lang CODE]
  phoenix-laser journal add LOG PROGRAM.nc [--material NAME] [--who TEXT] [--note TEXT] [--config FILE] [--profile NAME] [--lang CODE] | list LOG | check LOG PROGRAM.nc
  phoenix-laser explain ALARM:n|error:n [--lang CODE]
  phoenix-laser checklist [--lang CODE] [--sign NAME --journal LOG]
  phoenix-laser camera simulate OUT.pgm | calibrate PICTURE OUT.cal | rectify PICTURE CAL OUT.pgm --px-per-mm S [--bed W,H]   [--config FILE] [--lang CODE]   (picture files only, no camera is read) [--replace]
  phoenix-laser interval OUT.nc --spacings 0.08:0.2:0.02 --power P --feed MM/MIN [--square-mm 8] [--gap-mm 3] [--label-mm 2|--no-labels] [--smax N] [--max-power P] [--max-speed MM/MIN] [--bed X,Y] [--config FILE] [--profile NAME] [--replace]
  phoenix-laser kerf OUT.nc --power P --feed MM/MIN [--strips 10] [--strip-mm 5] [--height-mm 20] [--passes 1] [--smax N] [--max-power P] [--max-speed MM/MIN] [--bed X,Y] [--config FILE] [--profile NAME] [--replace]
  phoenix-laser kerf --gap MM [--strips 10]
  phoenix-laser report PROGRAM.nc [--config FILE] [--profile NAME] [--lang CODE] [--material NAME --materials FILE] [--controller SETTINGS.txt]
  phoenix-laser project list FILE.eh3d [--json] | save FILE.eh3d [--drawing D] [--config FILE] [--materials FILE] [--objects FILE] [--program P.nc] [--name NAME] [--id ID] | import FILE.eh3d DRAWING [--name NAME] [--id ID]
                | open FILE.eh3d [--into DIR] | take FILE.eh3d BRANCH NAME | extract FILE.eh3d BRANCH DIR
  phoenix-laser settings [--json]
  phoenix-laser [gui] [FILE]                     the window (a build with --features gui): with no arguments, with a file or with gui it opens; the commands above never open it
  phoenix-laser gui [FILE] --shot OUT.png [--size WxH] [--theme forge|dark|light] [--wait N] [--window NAME] [--lang CODE] [--replace]   a picture of the window (a build with --features gui)

IMAGE is a PNG, PBM, PGM, PPM, PAM, BMP, GIF, TGA, QOI, TIFF or JPEG file (sequential or progressive, turned as its Exif orientation says), or an LBRN2 project that holds a picture (--picture N takes the Nth one, the first by default; --width-mm may then be left out and the width the project gives is used; the power and the speed of the layer of the picture are used when the command line gives none, and a value over the limit is refused, never lowered; the gamma, the contrast and the brightness of the picture and the dither of its layer are used when neither the command line nor the material gives one). --crop LEFT,TOP,RIGHT,BOTTOM cuts a percent of each edge of the picture away before it is engraved (each from 0 to 90, the two of an axis at most 90 together). --dry-run works the engraving out and counts it but writes nothing (OUT.nc may then be left out). --power is a percent of full power; --smax is the spindle value that is full power for the controller (GRBL: $30).
No command writes over an output file that is already there: give --replace to write over it. A journal, a counter, a library of materials and a project are kept up to date as ever.
Every G-code program starts with G21, G90, G54 and G94 (millimetres, absolute positions, the first work coordinates, feed by the minute). G54 changes the origin in force on the machine: the program
is placed from the zero of the first work coordinate system, whatever other one was active, so set that zero before running it. A post-processor description of your own keeps the start you give it.
The engraving is made of dots of --dot-mm on a side, so the image is scaled to --width-mm / --dot-mm dots wide.
The tone options change the grey levels before the dots are made: --gamma (0.1 to 10, more than 1 lightens the middle greys), --contrast and --brightness (-100 to 100), --invert (black burns least) and --auto-level (the darkest level becomes black and the lightest white).
--grayscale makes no dots: the power of every dot follows its grey level, black at --power and white not burnt, from --min-power (0) for the lightest grey; it cannot be given with --dither or --threshold. --one-way burns every line from left to right and comes back with the laser off (slower, with no shift between lines). --scan-offset MM (from -2 to 2, 0) writes the lines that run from right to left that far to the right (to the left when negative), to make up for the lag of the laser and the play of the belts: scantest burns a square for each of --offsets, and the one with straight left and right edges is the value. --dot-correction MM (from 0 to half a dot, 0) burns every run of dots that much shorter, for a beam wider than the dot. The [raster] section of --config holds the usual values.
DRAWING is an SVG, a DXF, an HP-GL plot or an LBRN2 project file. cut follows the contours (the ones inside first), vector fills the closed shapes with lines and follows the open ones. Every layer (or colour, for an SVG) has its
own settings in the file of --config (see the documentation); an option of the command line changes them for all the layers. Without --config, cut cuts everything and vector engraves everything.
layers lists the layers of a drawing with what would be done with each. --project-layers (cut, vector and layers, for an LBRN2 or LBRN project) gives each layer the power, the speed and the passes of its row in the project, except for a layer that the file of --config names; --material and the other options of the command line still win over them and the limits of the machine hold over all of them. An LBRN file (the older format of a project) is read like an LBRN2 one; a text in it that has only its letters is drawn with the stroke font of the program, which is a guess at its shape and its place.
--objects FILE and --object ID=key:value,... (cut, vector, split, layers and the other commands that plan a drawing) change what is done with one object, named by the identity that objects lists: the keys are power, speed, passes, mode and layer, and a file of objects holds one [object ID] section for each (and [objects] with on_excess and max_overrides). An object can only be made safer than its layer: its power cannot be over the power of the layer, its speed cannot be under the speed of the layer and nothing goes over the limits of the machine or of --material; a value over what is allowed is an error that starts with a stable code (PHOENIX-LASER-OBJ-...), or, with --object-excess clamp, is brought back to the limit with a note that has the same code. An object with a power, speed, passes or mode of its own is one more operation of the program, after the ones of its layer, and the program is checked like any other.
objects lists the objects of a drawing: the identity each one has (the `id` of an SVG element, `h` and the handle of a DXF entity, or `o` and the number of a shape of a project, the same every time the same file is read), the name the file gives it when it has one, its layer or colour and its size; an object drawn with several strokes is one line.
matrix writes the power-against-speed matrix as a project: a square for every pair of --powers (percent) and --feeds (mm/min), each on its own layer named after its pair (P40 F1200), filled with lines or only outlined with --outline, --square-mm (8) wide and --gap-mm (3) apart; --powers and --feeds take lists (20,40,60) and ranges FIRST:LAST:STEP (20:60:20), as calibrate does. ytest writes the project that shows which way the y axis of a project points: a square, a rectangle and an arrow whose point is at the larger y of the file; open it in the program that made your projects and set lbrn2_flip_y of [read] to match what you see. presets reads a book of presets (the file that Book::to_text writes: [preset NAME] and [bind LAYER] sections) and lists it in a language, naming the line of any mistake.
convert reads a drawing (an SVG, a DXF, an HP-GL plot or an LBRN2 project, with its curves cut into straight pieces within --tolerance) and writes it again as a plain SVG or DXF, chosen by the extension of OUT: the SVG has a group for each layer, in millimetres with the y axis down, and the DXF is the old ASCII form of release 12, in millimetres with the y axis up, with the layer names written with letters, figures, _, - and $ only; the colours are kept. It never writes over the drawing it reads.
outline joins the closed shapes of a drawing (all of them, or the ones of --layer NAME) into one line that goes round them all: every shape is moved out by --offset MM (0 for none; the round corners are within --tolerance) and the moved shapes are joined, so that a logo and its ring have one line of cut. The line is written with the drawing (or alone with --outline-only) as a plain SVG or DXF, in the layer --name (outline) and in red, so that a settings file can cut it and engrave the rest; the holes that the shapes enclose are not in it, and a shape that cannot be moved without a wrong line, or more than 20000 edges together, is an error. It never writes over the drawing it reads, and nothing is cut: the line goes through cut like any other drawing.
repeat copies a drawing (an SVG, a DXF, an HP-GL plot or an LBRN2 project) in a grid of --grid COLUMNSxROWS (from 1 to 100 a side, 2 to 400 copies) with a free --gap MM, or MMx,MMy, between the boxes of the copies (2 when not given), the columns to the right and the rows upwards on the machine, and writes it as a plain SVG or DXF to be cut like any other drawing; the layers and colours are kept, nothing is arranged or turned, a grid larger than the bed of --config is said, and with a gap of 0 the edges that touch are burnt twice. It never writes over the drawing it reads.
nest lays the parts of a drawing out on a sheet of --sheet WIDTH,HEIGHT mm (from 1 to 10000 a side), from the origin of the file, and writes the result as a plain SVG or DXF to be cut like any other drawing: a part is a closed outline with everything inside it (its holes, and the lines and engravings that are within it), the parts are put in rows by their boxes, largest first, with a free --gap MM between boxes (2 when not given; it has to be more than the kerf) and a --margin MM at the edge of the sheet (3 when not given), and with --rotate quarter a part may also be turned a quarter turn (none when not given). Nothing is copied, dropped or made smaller: a part that does not fit is an error that says how many did not and nothing is written, and the result is checked before it is written (every point inside the sheet less its margin, every pair of boxes the gap apart). By default it works on boxes, so it is not the tightest layout; with --by shape (at most 150 parts) each part is put at the place nearest to the lower left corner of the sheet where its outline is at least the gap from the others, also turned when --rotate quarter, and never into the hole of another part. --in-holes (off by default) first puts the small parts that have a closed outline into the empty holes of larger ones (a closed outline on the same layer as the outline of the part), the gap away from the outline of the hole; a sheet larger than the bed of --config is said. --fill lays out as many copies of the drawing as fit one sheet (at most 200); --sheets N (at most 50) goes on to further sheets when one is not enough and names the files OUT_1, OUT_2..., and writes nothing when N sheets are not enough; --keep-out leaves the [zone NAME] rectangles of --config (with their margins) free, taken as places of the sheet from its lower left corner, so that clamps stay clear; --json gives the sheets (file, parts, used size, share covered) for a program. It never writes over the drawing it reads.
rotary plays a program on a simulated roller or chuck that turns the work in place of the Y axis (X stays along the axis of the work) and writes nothing: --diameter MM (from 1 to 1000) of the work where it burns; --steps-per-rev N (the steps of the motor, the micro-steps and the gears for one turn of the roller) works out the $101 that the work needs (N over the circumference); --y-steps N (the $101 the controller has now, read it with grbl read) is compared with it; --max-rpm N is the most turns a minute the roller makes without losing steps. It says the circumference, the Y range, how far round the burns go, how many turns the roller makes and at most how many a minute, and fails (exit code 1) when the burns go round more than once, a move asks more turns a minute than --max-rpm, or the $101 given is more than half a percent from the one the work needs. The program is the one of a flat bed and is not changed, the controller is not touched (change $101 with grbl write, which asks three times) and nothing was tried on a real rotary. --roller-diameter MM is for a work that rests on driving rollers: a turn of the motor then moves the skin by the way round the roller, so $101 and the turns a minute come from the roller and not from the work (without it the motor turns the work itself, as a chuck does). --write OUT.nc writes the program with its Y moves stretched for the $101 given by --y-steps, so that the controller does not have to be changed: it needs --steps-per-rev and --y-steps, keeps the speed on the skin, refuses arcs and words that move places in another way, is checked against the limits of --config (not the size of the bed in Y) and is written only when the rotary check passes. --json gives the report for a program.
grbl reads the settings of a GRBL controller through its port (read: the list of $$, the state, what does not agree with the machine of --config, as the command controller says it, and --save FILE keeps the listing) and writes a few of them (write --set NUMBER=VALUE, once for each, and laser-mode on or off, which is $32=1 or $32=0), on a controller with a network port (--address HOST:PORT, --timeout S for every answer), on a serial port (--serial PORT, only in a build with the feature serial, which the released packages have, with serial = on in [grbl] of --config and --confirm-open, because opening the port may restart the controller; ports lists the ports and opens none) or on a controller in memory (--simulator, which sends nothing anywhere). Only three kinds of line leave: $$, ? and $N=V; no G-code, unlock, homing, reset or restore of the defaults is ever sent. A write is asked for twice (--confirm-write), a setting of the beam or of the motion needs --confirm-dangerous as well, the controller has to say that it is Idle, the laser mode is 0 or 1, the least power cannot be over the full power, and what was written is read back from the controller and compared: a controller that said ok and did not keep a value ends with exit code 1. The serial port is off by default. Nothing of it was tried on a real controller.
journal keeps a plain text file of what a person says was burnt: add notes one line with the time (UTC), the SHA-256 of the program, whether it passes the check of the machine of --config now, its file name and the --material, --who and --note given (nothing is taken from the computer but the time); list shows the lines, and check says whether this exact program is there, with exit code 1 when it is not. A line is not a proof that anything was burnt; a file that is not a journal or has a damaged line is refused and never written over.
split works out the program of cut (every layer as the settings say, kerf, tabs, passes and focus included) and cuts it into the programs of a grid of zones --zone W,H mm, the first at the lower left corner of what burns, for a piece larger than the bed or a work that is moved under the head between the pieces: each zone is written to OUT-rRcC.nc (row R from the bottom, column C from the left, the zones that burn nothing are not written), and every one of them is moved so that it is burnt where the first one is, at the lower left corner of the work. A move that crosses the line between two zones is cut there and each part goes to the zone that holds it; a move along that line is burnt once. The head travels to where each part starts with the laser off, the focus is set again in every zone, and each program is checked like any other before the first one is written. A work that fits one zone, more than 400 zones and a side outside 1 to 10000 mm are refused. --dry-run lists the zones without writing them. Nothing is done about the width of the beam or the play of the material at the lines: the pieces are joined as well as the person sets them.
trace follows the outline of a picture (a PNG or a PGM of a logo, a silhouette or a stencil) instead of burning it dot by dot: grey levels under --threshold are ink (over it with --invert), the border is found with sub-pixel precision, simplified until no point is farther than --simplify mm from the line, and specks smaller than --min-area mm2 are dropped. The result is a layer called trace that is cut, or filled with lines with --engrave, with the settings of --config, the options of cut and every limit of the file ([trace] holds max_pixels, max_contours and max_segments).
materials FILE lists the materials of a library: a plain text file with a [material NAME] section for each material and way of working (see the documentation). --material NAME takes the power, the speed, the passes and the rest that the library says for it, before the other options, which win; the library is --materials FILE or the file named by PHOENIX_LASER_MATERIALS.
focus writes a focus test: short lines side by side, each burnt with the head at another height (Z); the sharpest and thinnest line shows where the beam is in focus. --z-step has no default because which way is down depends on the machine: check it before running the program, which moves Z. --powers P1,P2,... (up to 10) makes a focus grid instead: the same lines once for each power, side by side with a column for each, so that the power that burns the thinnest line at the height of the focus can be read off. The usual values live in the [focus] section of --config.
text burns TEXT with a font of strokes of the program (capitals, figures, space and . , - + / : ! ? ( ) = _ '; lower case is burnt as capitals, a new line starts a row, and a character the font has not is refused): --height-mm is the height of a capital (at most max_height_mm, 100 unless the file says another), --spacing and --line-spacing are the gaps between letters and rows as a percent of the height, --align left, center or right sets where the rows of a text of several lines start, --passes burns the whole text that many times (a burning that would take more than --max-minutes, 240 unless the file says another, is refused), --mirror burns its mirror image (for the back of glass or acrylic), and --origin X,Y is the lower left corner. A text of more than max_chars characters, a power or a speed over the limit, or work that would go outside of the bed (--bed X,Y or the machine of --config) is refused, never cut down; the [text] section of --config holds the usual values. The text may come from a project instead (--project-text PROJECT.lbrn2, the first text of the project or the --text-number Nth: its letters are used as they are written, with the places such as {NAME} that it holds, in the font of this program and not in the font or the place of the project). A series: with --csv FILE (the first row names the columns) or --counter START,STEP,COUNT (or --counter-project, the counter of an LBRN2 project from its current value to its end), TEXT may hold {counter}, {counter:5} (five figures), {row} and {NAME} (a column of the CSV file), {{ and }} for the braces; one program is written for each row (OUT_001.nc, OUT_002.nc...), all of them checked before the first is written, and --preview only shows the text of each row. Nothing in a CSV file is ever run; max_csv_bytes, max_csv_rows and max_csv_columns of [limits] hold it. The fields of a CSV file may be separated by commas, semicolons or tabs.

series: qr and barcode take the same options of a series as text (--csv, --counter, --counter-project, --counter-file, --preview, --rows, --name-by, --sheet, --date, --time), with the places in --text DATA. In the places, {counter:x}, {counter:X}, {counter:b36}, {counter:A} and {counter:a} write the counter in hexadecimal, base 36 or letters (1 is A, 27 is AA), after the number of figures if one is given ({counter:4X}); {NAME:4} fills a whole number of a column with zeros, {NAME:upper} and {NAME:lower} change its case; {date} and {time} (or {date:YYWW}, with YYYY YY MM DD DDD WW GGGG GG HH mm) are the date and the time of --date and --time, or of the clock of the computer in universal time. --rows 3-7 takes only those rows of the series (to burn again the ones that went wrong). --name-by COLUMN names the files after a column. --sheet 3,5 puts all the rows in one program, 3 to a line and 5 mm apart, read from the top left, and --qty-column COLUMN puts each row as many times as that column says. engrave takes --turn 90|180|270 (counterclockwise) or --flip horizontal|vertical for a picture, after --crop, and --height-mm, which gives the size by the height or, with --width-mm, makes the picture fit both without stretching it. --counter-file FILE takes the counter from a file that holds the next value (1 when there is no file) and moves it on once the programs are written, with --counter-step and --counter-count (the rows of the CSV file, or 1). text --fit-width 40 makes a text that is wider than 40 mm smaller until it fits.
qr burns DATA as a QR code of its own (versions 1 to 4, byte mode, with the level of error correction --ecc L, M, Q or H and the mask of the lowest penalty), filling each dark module with lines --line-mm apart (--invert fills the light ones instead, so the symbol is left bare in a burnt plate; --no-invert undoes invert = on of the settings; --border-modules N, only with --invert, also burns a border N modules wide around it, and the square counts as the symbol for --origin, the bed and max_size_mm; --overscan-mm runs the head up that far before each line and out past it with the laser off, and is refused when it would leave the bed): --mirror turns the symbol into its mirror image, to be burnt on the back of glass or acrylic; --module-mm is the side of a module and --origin X,Y the lower left corner; leave a light margin of four modules around the symbol on the material. --print also shows the symbol as text. Data of more than max_bytes bytes, a symbol that needs a version over max_version or is larger than max_size_mm, a fill of more than max_lines moves, a burning that would take more than --max-minutes (240 unless the file says another), a power or a speed over the limit, or work that would go outside of the bed (--bed X,Y or the machine of --config) is refused, never cut down; the [qr] section of --config holds the usual values.
barcode burns DATA as a Code 128 barcode of its own (the characters from space to ~ in set B, and a text of an even number of figures in set C, which is half as wide), filling each bar with lines along its height --line-mm apart: --module-mm is the width of the narrowest bar, --height-mm the height of the bars, --mirror burns its mirror image (for the back of glass or acrylic) and --origin X,Y is the lower left corner; leave a light margin of ten modules at each side on the material. A byte that is not a printable character, more than max_chars characters, a barcode wider than max_width_mm, a fill of more than max_lines moves, a burning that would take more than --max-minutes (240 unless the file says another), a power or a speed over the limit, or work that would go outside of the bed (--bed X,Y or the machine of --config) is refused, never cut down; the [barcode] section of --config holds the usual values.
marks burns positioning marks round the rectangle --size W,H whose lower left corner is --origin X,Y: an L at each corner, on the edges of the rectangle or --margin-mm outside of them, with arms --arm-mm long, and a cross in the middle with --centre-cross, so that the material can be put back in the same place. Unlike frame, which keeps the laser off, the marks are burnt, at a low power (--power, 10 % unless the file says another): a power or a speed over the limit, an arm longer than half a side of the rectangle the marks go round, or marks that would go outside of the bed (--bed X,Y or the machine of --config) are refused, never cut down; the [marks] section of --config holds the usual values.
align finds the positioning marks (the ones `marks` burns, with the same --size, --origin, --arm-mm, --margin-mm and --centre-cross or the [marks] of --config) in a picture of the bed taken from straight above, with the machine axes along the rows and the columns and the origin of the machine at the lower left corner, and says how far they lie from where they should be: the shift to add to the origin of the work (dx, dy, in mm) and the turn (degrees); it refuses a picture in which a mark is missing or further than --max-shift-mm, a turn over --max-angle-deg or marks that do not move as one piece. It reads a picture file, not a camera, and it has only been tried on pictures that --simulate draws (the marks moved by --shift and turned by --turn about the origin of the machine), never on a real camera. server works with the EH3D server (the [server] section of --config holds server_address, server_token, server_machine, server_timeout_s, server_retries and server_mdns; the token may also be in the variable PHOENIX_LASER_SERVER_TOKEN, and it is never printed): status says whether the server is there and whether an emergency stop holds the laser machine; send reads a G-code program, checks it against the limits of the machine of --config (the limit of power and of speed, the bed: a program that fails is not sent) and sends it as a job of the laser machine, which the server holds to its own limits, and --follow stays until the job ends (the job goes on without it when it is left); job, pause and resume ask after a job and hold it or let it go on; stop is the EMERGENCY STOP: the job ends at once and the machine is latched, so that no program is taken until an administrator runs release; vector sends a drawing (SVG or DXF) as a vector job, with the paths in the millimetres of the machine and one operation for each layer of --config (cut or engrave, power, speed, passes: the limits of the machine of --config are checked, and the server makes its own program from the shapes, so the kerf, the tabs and the hatch are not applied); test-fire fires the laser for a moment at a low power with no job (--power-percent above 0 and up to the limit of the machine, --seconds from 0.01 to 10, 0.05 by default) to find the focus: it lights the laser, so it is not sent without --confirm-fire, and the server refuses it while a job runs, while an emergency stop holds the machine, with the enclosure open or the air assist off, and above its own limit of a test fire. The token travels in the clear over plain HTTP: use it on a network you trust or through a tunnel.
frame writes a program that traces the rectangle of the work with the laser OFF, to see where it will land: --size W,H from the corner --origin, or the box of what burns in --gcode PROGRAM.nc (its real place). --margin widens it. A --pilot power (a percent, at most max_pilot_percent of [frame], 5 unless the file says another, and at most the limit of power) turns the laser on weakly and only with --confirm-laser-on; the [frame] section of --config holds the usual values.
preview reads a G-code program (this program's or another's) and says what it would do: moves, burnt and travelled length, the box, the powers, a time that counts the corners (--accel in mm/s2), with --laser-watts the energy that the program burns (the power of each move as a part of the full power --smax, over the time it burns) and its mean power, and what looks dangerous (the laser on during a rapid move, a burning move with no feed, S above --smax, work outside --bed, no end); with OUT.svg it also draws the path. --density CELL_MM adds up the dose of the burns in square cells of that side (from 0.05 to 50 mm): the picture then shows the cells, darker where the board gets more (a place burnt twice or slowly stands out), and the highest one is said, in J/mm2 with --laser-watts and in seconds of full power per mm2 without; the size of the spot and what the material does with the heat are not worked out. It only reads text.
verify reads a G-code program as text (it never runs it) and says its SHA-256, what it does and whether it passes: under the limit of power and of speed, inside the bed (--overscan-mm lets the head go that far past the bed with the laser off, as the overscan of another program does; burning outside the bed always fails, and [verify] overscan_mm of --config sets the same), with the laser off during every rapid move and a feed on every burning move; --expect-sha256 HASH ties the check to a program that was authorised: when the SHA-256 of the file is not that one (64 hex digits) the program fails, so a program that was changed after it was looked at is not run by mistake; --json gives the report for another program to keep, and the exit code is 1 when it fails.
verify also fails a program that holds a command of the controller ($), a part that is not a letter with a number, G93 or G95, an M code that other controllers use to switch a laser, a character GRBL obeys at once, a number of S or F below zero, a program too long to be read whole, or M3 left on while the head waits, pauses, moves only its height or ends; spaces inside a line count for nothing and a comment in brackets ends at the first ), as for GRBL. It fails a line GRBL would refuse (a word it does not know beside other words, two words that cannot share a line, a checksum, more than 79 characters), a move or M3/M4 after M2 or M30, and G10, G28.1 and G30.1. The commands that write a program run this check first (without the interlocks) and write nothing when it fails. --controller SETTINGS.txt compares the saved answer of the controller to $$ with the limits and the program: laser mode off or unknown and a full power $30 that is not s_max fail it. s_max_mismatch_warns = on in [verify] (off by default) turns a $30 that is not s_max into a warning: a wrongly scaled power can burn more than asked, so leave it off unless you know why they differ.
record writes what a test showed into a material of a library (adding the material when it is not there): the power, the speed and the passes of the square chosen on a grid, and the width of the beam, given with --kerf or worked out from the gap of the strips of kerf with --gap and --strips. What is written is marked verified = off; a value the material already has is not written over without --replace; a power or a speed over a limit is refused. merge brings the materials of OTHER into LIBRARY, marked verified = off; when both have a material with other values nothing is written until --keep-mine, --take-theirs or --keep-both says what to do (--keep-both adds what comes in as a second material, name (2)), and a max_power or max_speed is never raised. report --controller adds the comparison of the saved answer to $$ to the report, which otherwise says that it was not read.
controller reads the saved answer of a GRBL controller to $$ (a text file: nothing is sent to a machine) and says in a language what does not agree with the machine of --config: the laser mode ($32), the S of full power ($30), the least S ($31), inches ($13) and the travel ($130, $131); a serious finding gives exit code 1. With --compare OLDER.txt it first lists what changed since an older saved answer, the settings of the beam first (!!), then the ones of motion (!); a change alone does not fail. explain says what ALARM:n or error:n means. interval writes a row of squares filled at different spacings of the lines, and kerf a rectangle cut into strips: push the strips to one side, measure the gap and give it to kerf --gap to have the width of the beam. Both test programs are checked like any program and are not written when they fail.
report is the check of verify written to be read before a job in one of eight languages (--lang en, es, de, fr, it, ja, zh or pt, the one of the system when it is not given): the SHA-256 of the file, the moves, the length burnt and the time, the box of the work, the highest power and speed against the limits, the energy when [machine] laser_watts is set, whether the material of --material was verified, how many forbidden zones were checked, what the interlocks say, the reasons of a failure (these in English, as verify gives them) and a verdict; it reads the file as text, runs nothing, and the exit code is 1 when the program fails.
project works with a project of the suite (.eh3d, one file with a branch for each program) and writes only the branch laser: save puts the drawing, the settings, the library of materials and the programs there (what is not given stays), import takes a drawing of another program (LBRN2, LBRN, SVG or DXF) and keeps its original with a report of what was read, not read and lost on export, take copies a file of another branch (an outline or a mesh of cad) with a reference to the state it was taken from, so that list and open say OUT OF DATE when that branch changes, open reads the branch and with --into writes its files, extract writes the files of any branch. Every other branch keeps its bytes; a file that is there is never written over by open or extract.
settings lists every setting of the program (the keys of the settings file and of a library of materials) with its section, the kind of value it takes, its default and whether it is a safety setting (a limit, a zone, an interlock, the token of the server), as lines of text or, with --json, as JSON for another program to read: it is the contract of the settings of this program, and a test keeps it equal to the keys the reader takes.
calibrate with --material takes the powers and the feeds from the library: a ladder of --steps values (5) from --spread percent (40) below to the same above the power and the speed of the material, held between the limits and given once each, unless --powers or --feeds give a list; the power of each column is burnt below it and the feed of each row on its left, at the power and the speed of the material, so the squares can be read on the material: with --material they come by default and --no-labels takes them away, and --labels asks for them with lists too (--label-mm is the height of the figures; [calibrate] of --config holds the usual values, and also the lowest power and feed of the ladder, min_power_percent and min_feed_mm_min).
--max-power is the limit of power, a percent of full power (100 when nothing says another): a program whose power is more than the limit is refused, never lowered. engrave and calibrate also read the limit and --smax from the [machine] section of the file of --config, and engrave the tone curve from its [tone] section (a material and the tone options win over it). --max-speed is the limit of speed (mm/min, 30000 when nothing says another) and works the same way: a feed over it is refused, never lowered.
laser_mode in [machine] (or in a profile) says how every program turns the laser on: m4 (the default, dynamic power: the controller makes the power follow the speed and puts the beam out when the head stands) or m3 (constant power: a head that stands with the beam on burns through). With m3 the programs are written with M3, the power at 0 before every rapid move and stop, and a run-up and a run-out with the laser off, overscan_mm long (the overscan of the picture for engrave), so overscan_mm must be above 0 and the moves added must fit the bed. The frame with a pilot power is the same in both. The controller must be in its laser mode ($32=1) in both: controller and verify --controller say when it is not. verify judges both and notes where constant power burns more.
A [profile NAME] section of the file of --config describes a machine and laser (its travel, its limit of power and of speed, its S and its watts); --profile NAME (or profile = NAME in [machine]) makes it the machine, over [machine] and under the options of the command line.";

/// The tone options of the command line over `base`: the curve that is applied to the grey levels before the dots are made.
fn take_tone(args: &mut Vec<String>, base: Tone) -> Result<Tone, String> {
    let mut t = base;
    if let Some(v) = flag(args, "--brightness")? {
        t.brightness = num(&v, "--brightness")?;
    }
    if let Some(v) = flag(args, "--contrast")? {
        t.contrast = num(&v, "--contrast")?;
    }
    if let Some(v) = flag(args, "--gamma")? {
        t.gamma = num(&v, "--gamma")?;
    }
    if switch(args, "--invert") {
        t.invert = true;
    }
    if switch(args, "--auto-level") {
        t.auto_level = true;
    }
    t.validate()?;
    Ok(t)
}

/// The profile that `--profile` names, made the machine of the settings. The profiles live in the file of `--config`, so the option without it is an error.
fn take_profile(
    args: &mut Vec<String>,
    settings: &mut Settings,
    has_config: bool,
) -> Result<(), String> {
    if let Some(name) = flag(args, "--profile")? {
        if !has_config {
            return Err(
                "--profile needs --config FILE: the profiles live in the settings file".into(),
            );
        }
        settings.apply_profile(&name)?;
        settings.validate()?;
    }
    Ok(())
}

/// What `engrave` and `calibrate` take from the machine.
struct MachineLimits {
    /// The limit of power, a percent of full power.
    max_power: f64,
    /// The limit of speed, mm/min.
    max_speed: f64,
    /// The spindle value that is full power, when the settings file gave it.
    s_max: Option<u32>,
    /// The tone curve of the settings file (the default curve when there is no file).
    tone: Tone,
    /// How a picture is burnt line by line (everything off when there is no file).
    raster: vconfig::RasterSettings,
    /// The settings file, when there is one.
    config: Option<String>,
    /// The test grid made from a material and its figures (the defaults when there is no file).
    calibrate: vconfig::CalibrateSettings,
    /// How a drawing or a project is read (the defaults when there is no file).
    read: ReadOptions,
    /// The bed and the forbidden zones of the settings file, and how far past the bed the head may go with the laser off.
    bed_mm: Option<(f64, f64)>,
    zones: Vec<Zone>,
    overscan_mm: f64,
    /// Dynamic or constant power, and the run-up of the machine that constant power needs.
    laser_mode: LaserMode,
    run_up_mm: f64,
    /// The journal noted on its own.
    journal: vconfig::JournalSettings,
}

/// The limits and the spindle value that `--config`, `--profile`, `--max-power` and `--max-speed` give to `engrave` and `calibrate`: the file is read as a whole (so it is checked), and
/// the options win.
fn machine_limits(args: &mut Vec<String>) -> Result<MachineLimits, String> {
    let config = flag(args, "--config")?;
    let mut s = match &config {
        Some(path) => vconfig::load(Path::new(path))?,
        None => Settings::default(),
    };
    take_profile(args, &mut s, config.is_some())?;
    let mut max_power = s.machine.max_power_percent;
    let mut max_speed = s.machine.max_speed_mm_min;
    let s_max = config.as_ref().map(|_| s.machine.s_max);
    let tone = s.tone;
    let raster = s.raster;
    let calibrate = s.calibrate;
    let read = s.read;
    let (laser_mode, run_up_mm) = (s.machine.laser_mode, s.machine.overscan_mm);
    let (bed_mm, zones, overscan_mm) = (s.machine.bed_mm, s.zones.clone(), s.verify.overscan_mm);
    if let Some(v) = flag(args, "--max-power")? {
        max_power = num(&v, "--max-power")?;
    }
    if let Some(v) = flag(args, "--max-speed")? {
        max_speed = num(&v, "--max-speed")?;
    }
    safety::validate_max(max_power)?;
    safety::validate_max_speed(max_speed)?;
    Ok(MachineLimits {
        max_power,
        max_speed,
        s_max,
        tone,
        raster,
        config,
        calibrate,
        read,
        bed_mm,
        zones,
        overscan_mm,
        laser_mode,
        run_up_mm,
        journal: s.journal.clone(),
    })
}

/// The material that `--material` names, taken from the library of `--materials` (or of the file named by `PHOENIX_LASER_MATERIALS`), with the file it comes from.
fn take_material(args: &mut Vec<String>) -> Result<Option<(Material, String)>, String> {
    let name = flag(args, "--material")?;
    let given = flag(args, "--materials")?;
    let Some(name) = name else {
        return if given.is_some() {
            Err("--materials needs --material NAME".into())
        } else {
            Ok(None)
        };
    };
    let file = given
        .or_else(|| env::var("PHOENIX_LASER_MATERIALS").ok())
        .filter(|f| !f.trim().is_empty())
        .ok_or("--material needs the library: --materials FILE or PHOENIX_LASER_MATERIALS")?;
    let lib = materials::load(Path::new(&file))?;
    let found = lib.find(&name).ok_or_else(|| {
        format!(
            "{file}: there is no material '{}' (it has: {})",
            name.trim(),
            lib.names().join(", ")
        )
    })?;
    if let Some(warning) = eh3d_phoenix_laser::commonmat::hazard_warning(&found.name, Lang::En) {
        say_note(&warning);
    }
    // a material that says it was never tried is used, but the person is told
    if let Some(note) = found.trust_note() {
        say_note(&note);
    }
    Ok(Some((found.clone(), file)))
}

fn list(text: &str, what: &str) -> Result<Vec<f64>, String> {
    text.split(',').map(|p| num(p, what)).collect()
}

/// A whole number from 0 up to a million.
fn whole(text: &str, what: &str) -> Result<u32, String> {
    let v = num(text, what)?;
    if v.fract() == 0.0 && (0.0..=1_000_000.0).contains(&v) {
        Ok(v as u32)
    } else {
        Err(format!(
            "{what} '{text}' is not a whole number from 0 to 1000000"
        ))
    }
}

/// Writes a G-code program after the check of `gate`: one that the check would fail is not written.
fn write_program(
    out: &Path,
    text: &str,
    limits: &verify::Limits,
    zones: &[Zone],
    journal: &vconfig::JournalSettings,
) -> Result<(), String> {
    gate::before_write(text, limits, zones)?;
    outfile::write_text(out, text)?;
    note_in_journal(journal, &out.to_string_lossy(), text, "auto: written");
    Ok(())
}

/// The journal of `[journal] auto`: what could not be noted is said and does not undo the program that is already written or sent.
fn note_in_journal(journal: &vconfig::JournalSettings, program: &str, text: &str, what: &str) {
    if let Err(e) = eh3d_phoenix_laser::journal::auto_note(journal, program, text.as_bytes(), what)
    {
        eprintln!("note: the journal was not noted: {e}");
    }
}

/// What the program of a command is held to: the machine of the command and the overscan of `[verify]`.
fn held_to(machine: &vconfig::Machine, overscan_mm: f64) -> verify::Limits {
    gate::limits(
        machine.s_max,
        machine.max_power_percent,
        machine.max_speed_mm_min,
        machine.bed_mm,
        overscan_mm,
    )
}

/// What the options of a drawing command change in the settings of every layer.
#[derive(Default)]
struct Overrides {
    power: Option<f64>,
    speed: Option<f64>,
    passes: Option<u32>,
    focus_step: Option<f64>,
    kerf: Option<f64>,
    side: Option<KerfSide>,
    tabs: Option<u32>,
    tab_width: Option<f64>,
    angle: Option<f64>,
    spacing: Option<f64>,
    cross: Option<bool>,
}

impl Overrides {
    fn take(args: &mut Vec<String>) -> Result<Overrides, String> {
        let mut o = Overrides::default();
        let mut number = |name: &str| -> Result<Option<f64>, String> {
            flag(args, name)?.map(|v| num(&v, name)).transpose()
        };
        o.power = number("--power")?;
        o.speed = number("--speed")?;
        o.focus_step = number("--focus-step")?;
        o.kerf = number("--kerf")?;
        o.tab_width = number("--tab-width")?;
        o.angle = number("--angle")?;
        o.spacing = number("--spacing")?;
        o.passes = flag(args, "--passes")?
            .map(|v| whole(&v, "--passes"))
            .transpose()?;
        o.tabs = flag(args, "--tabs")?
            .map(|v| whole(&v, "--tabs"))
            .transpose()?;
        let (cross, no_cross) = (switch(args, "--cross"), switch(args, "--no-cross"));
        if cross && no_cross {
            return Err("--cross and --no-cross cannot be given together".into());
        }
        o.cross = if cross {
            Some(true)
        } else if no_cross {
            Some(false)
        } else {
            None
        };
        o.side = flag(args, "--kerf-side")?
            .map(|v| {
                KerfSide::from_word(&v).ok_or_else(|| {
                    format!("--kerf-side '{v}' is not none, auto, inside or outside")
                })
            })
            .transpose()?;
        Ok(o)
    }

    fn apply(&self, p: &mut LayerParams) {
        p.power_percent = self.power.unwrap_or(p.power_percent);
        p.speed_mm_min = self.speed.unwrap_or(p.speed_mm_min);
        p.passes = self.passes.unwrap_or(p.passes);
        p.focus_step_mm = self.focus_step.unwrap_or(p.focus_step_mm);
        p.kerf_mm = self.kerf.unwrap_or(p.kerf_mm);
        p.kerf_side = self.side.unwrap_or(p.kerf_side);
        p.tabs = self.tabs.unwrap_or(p.tabs);
        p.tab_width_mm = self.tab_width.unwrap_or(p.tab_width_mm);
        p.hatch_angle_deg = self.angle.unwrap_or(p.hatch_angle_deg);
        p.hatch_spacing_mm = self.spacing.unwrap_or(p.hatch_spacing_mm);
        p.hatch_cross = self.cross.unwrap_or(p.hatch_cross);
    }
}

/// The settings of a drawing command: the file of `--config` (or the defaults, with `default_mode` for every layer) and the options of the command line over it. Gives the file of
/// the files it was made from (the settings and the library of materials), so that none of them is ever written over.
fn drawing_settings(
    args: &mut Vec<String>,
    default_mode: LayerMode,
) -> Result<(Settings, Vec<String>), String> {
    let config = flag(args, "--config")?;
    let material = take_material(args)?;
    let mut s = match &config {
        Some(path) => vconfig::load(Path::new(path))?,
        None => {
            let mut s = Settings::default();
            s.defaults.mode = default_mode;
            s
        }
    };
    take_profile(args, &mut s, config.is_some())?;
    // `--presets BOOK`: the presets that the book keeps linked to layers give their values again, so that a link is still a link in the next run; a copy is never touched, and the material and
    // the options of the command line below still win over them
    let book_file = flag(args, "--presets")?;
    if let Some(path) = &book_file {
        let meta = fs::metadata(path).map_err(|e| format!("{path}: {e}"))?;
        if meta.len() > 1 << 20 {
            return Err(format!("{path}: the book is larger than 1 MiB"));
        }
        let text = pathlist::read_text(path).map_err(|e| format!("{path}: {e}"))?;
        let book = eh3d_phoenix_laser::presets::Book::from_text(&text)
            .map_err(|e| format!("{path}: {e}"))?;
        let notes = book
            .apply_links(&mut s, Lang::from_env())
            .map_err(|e| format!("{path}: {e}"))?;
        for note in notes {
            eprintln!("note: {note}");
        }
    }
    // `--project-layers`: the layers of an LBRN2 or LBRN project give the power, the speed and the passes of their rows, except the ones the settings file names; the material and the
    // options of the command line below still win over them, and the limits of the machine hold over all of them
    if switch(args, "--project-layers") {
        let path = args
            .iter()
            .find(|a| !a.starts_with("--"))
            .ok_or("--project-layers needs the project file")?
            .clone();
        let bytes = pathlist::read_file(&path).map_err(|e| format!("{path}: {e}"))?;
        let project = read_project(&bytes, &s.read).map_err(|e| format!("{path}: {e}"))?;
        let mut taken = 0usize;
        for (key, hint) in project.hints() {
            if !s.layers.iter().any(|(n, _)| *n == key) {
                s.layers.push((key, hint));
                taken += 1;
            }
        }
        eprintln!(
            "note: {taken} layer(s) of the project give their power, speed and passes; check them for this machine"
        );
    }
    if let Some(v) = flag(args, "--dpi")? {
        s.read.dpi = num(&v, "--dpi")?;
    }
    if let Some(v) = flag(args, "--tolerance")? {
        s.read.tolerance_mm = num(&v, "--tolerance")?;
    }
    if let Some(v) = flag(args, "--smax")? {
        s.machine.s_max = whole(&v, "--smax")?;
    }
    if let Some(v) = flag(args, "--overscan")? {
        s.machine.overscan_mm = num(&v, "--overscan")?;
    }
    if let Some(v) = flag(args, "--max-power")? {
        s.machine.max_power_percent = num(&v, "--max-power")?;
    }
    if let Some(v) = flag(args, "--max-speed")? {
        s.machine.max_speed_mm_min = num(&v, "--max-speed")?;
    }
    if let Some(v) = flag(args, "--origin")? {
        let o = list(&v, "--origin")?;
        if o.len() != 2 {
            return Err("--origin needs X,Y".into());
        }
        s.machine.origin = (o[0], o[1]);
    }
    if let Some(v) = flag(args, "--bed")? {
        let b = list(&v, "--bed")?;
        if b.len() != 2 {
            return Err("--bed needs X,Y".into());
        }
        s.machine.bed_mm = Some((b[0], b[1]));
    }
    // the material is applied to every layer like the options of the command line, and under them
    if let Some((m, _)) = &material {
        m.apply_to_layer(&mut s.defaults);
        for (_, p) in s.layers.iter_mut() {
            m.apply_to_layer(p);
        }
    }
    let over = Overrides::take(args)?;
    over.apply(&mut s.defaults);
    for (_, p) in s.layers.iter_mut() {
        over.apply(p);
    }
    // the settings of single objects: a file of objects and `--object ID=key:value,...` (each given as often as needed); an object is never given more power than its layer has
    let excess = flag(args, "--object-excess")?;
    let mut objects = match flag(args, "--objects")? {
        Some(path) => eh3d_phoenix_laser::objects::load(Path::new(&path))?,
        None => eh3d_phoenix_laser::objects::ObjectSettings::default(),
    };
    while let Some(spec) = flag(args, "--object")? {
        objects.add(eh3d_phoenix_laser::objects::parse_spec(&spec)?)?;
    }
    if let Some(word) = excess {
        objects.on_excess = eh3d_phoenix_laser::objects::OnExcess::from_word(&word)
            .ok_or_else(|| format!("--object-excess '{word}' is not reject or clamp"))?;
    }
    s.objects = objects;
    while let Some(name) = flag(args, "--only-layer")? {
        s.reshape.only.push(name);
    }
    while let Some(name) = flag(args, "--skip-layer")? {
        s.reshape.skip.push(name);
    }
    if let Some(v) = flag(args, "--scale")? {
        s.reshape.scale_percent = Some(num(&v, "--scale")?);
    }
    if let Some(v) = flag(args, "--turn")? {
        s.reshape.quarter_turns = match v.as_str() {
            "90" => 1,
            "180" => 2,
            "270" => 3,
            _ => return Err(format!("--turn is '{v}': it must be 90, 180 or 270")),
        };
    }
    if let Some(v) = flag(args, "--flip")? {
        s.reshape.flip = Some(match v.to_ascii_lowercase().as_str() {
            "horizontal" => eh3d_phoenix_laser::reshape::Flip::Horizontal,
            "vertical" => eh3d_phoenix_laser::reshape::Flip::Vertical,
            _ => {
                return Err(format!(
                    "--flip is '{v}': it must be horizontal or vertical"
                ))
            }
        });
    }
    s.validate()?;
    // the ceiling of the material holds over the options of the command line too
    if let Some((m, _)) = &material {
        // the sub-layers are passes of their own: the ceiling holds over each of them as well
        for (name, p) in std::iter::once(("[defaults]".to_string(), &s.defaults))
            .chain(s.layers.iter().map(|(n, p)| (n.clone(), p)))
            .chain(
                s.sublayers
                    .iter()
                    .map(|sub| (format!("sublayer {}/{}", sub.layer, sub.label), &sub.params)),
            )
            .filter(|(_, p)| p.mode != LayerMode::Skip)
        {
            m.check_limits(Some(p.power_percent), Some(p.speed_mm_min))
                .map_err(|e| format!("{name}: {e}"))?;
        }
    }
    // the ceiling of the material holds over the objects that have settings of their own
    if let Some((m, _)) = &material {
        for ov in &s.objects.overrides {
            m.check_limits(ov.power_percent, ov.speed_mm_min)
                .map_err(|e| format!("object {}: {e}", ov.id))?;
        }
    }
    let sources = config
        .into_iter()
        .chain(material.map(|(_, f)| f))
        .chain(book_file)
        .collect();
    Ok((s, sources))
}

/// Prints a note of a reading on the error output, in the language of the system when it is one of those the program says in the eight.
fn say_note(note: &str) {
    eprintln!(
        "note: {}",
        eh3d_phoenix_laser::lang::localize_note(note, Lang::from_env())
    );
}

/// The letters of the `number`th text (from 1) of a project, as the text of a series: a text that names the columns of a CSV file in braces, as `{NAME}`, gives a program for each row.
fn text_of_project(path: &str, number: u32, opts: &ReadOptions) -> Result<String, String> {
    let bytes = pathlist::read_file(path).map_err(|e| format!("{path}: {e}"))?;
    let project = read_project(&bytes, opts).map_err(|e| format!("{path}: {e}"))?;
    let at = usize::try_from(number).unwrap_or(0);
    at.checked_sub(1)
        .and_then(|i| project.texts.get(i))
        .cloned()
        .ok_or_else(|| {
            format!(
                "{path}: the project has {} text(s) and --text-number {number} is not one of them",
                project.texts.len()
            )
        })
}

/// Reads an SVG, DXF, HP-GL or LBRN2 file, with the limit on its size that the settings give.
fn read_drawing(path: &str, s: &Settings) -> Result<(Vec<u8>, Drawing), String> {
    let meta = fs::metadata(path).map_err(|e| format!("{path}: {e}"))?;
    if meta.len() > s.read.limits.max_file_bytes as u64 {
        return Err(format!(
            "{path}: the file is larger than {} bytes (max_file_bytes)",
            s.read.limits.max_file_bytes
        ));
    }
    let bytes = pathlist::read_file(path).map_err(|e| format!("{path}: {e}"))?;
    let ext = Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let mut drawing = match ext.as_str() {
        "svg" => read_svg(&bytes, &s.read),
        "dxf" => read_dxf(&bytes, &s.read),
        "lbrn2" | "lbrn" => read_lbrn2(&bytes, &s.read),
        "plt" | "hpgl" => eh3d_phoenix_laser::hpgl::read_hpgl(&bytes, &s.read),
        _ => Err("it is not an SVG, a DXF, an HP-GL or an LBRN2 file".to_string()),
    }
    .map_err(|e| format!("{path}: {e}"))?;
    s.reshape
        .apply(&mut drawing, s.group_by)
        .map_err(|e| format!("{path}: {e}"))?;
    Ok((bytes, drawing))
}

/// Writes the plan of a drawing made from the file `input` (nothing is written when `out` is `None`, a dry run) and says what it holds. The output is never written over the file it is
/// made from or over the settings, and the header names the file with its hash.
fn emit_plan(
    input: &str,
    out: Option<&str>,
    bytes: &[u8],
    planned: &Plan,
    settings: &Settings,
    sources: &[String],
) -> Result<(), String> {
    match out {
        None => print!("dry run, nothing written: "),
        Some(out) => {
            let out_path = Path::new(out);
            if same_file(Path::new(input), out_path)
                || sources.iter().any(|c| same_file(Path::new(c), out_path))
            {
                return Err(format!(
                    "{out}: the output would be written over a file it is made from"
                ));
            }
            let name = Path::new(input)
                .file_name()
                .map_or(input.to_string(), |n| n.to_string_lossy().into_owned());
            let tools = format!("laser, S 0-{}, vector layers", settings.machine.s_max);
            let head = header(&Header {
                generator: "phoenix-laser",
                version: env!("CARGO_PKG_VERSION"),
                source: Some((&name, sha256_hex(bytes))),
                tools: &tools,
            });
            write_program(
                out_path,
                &format!("{head}{}", planned.gcode),
                &held_to(&settings.machine, settings.verify.overscan_mm),
                &settings.zones,
                &settings.journal,
            )?;
        }
    }
    for note in &planned.warnings {
        say_note(note);
    }
    let st = &planned.stats;
    println!(
        "{} layers, {} paths, {:.0} mm cut, {:.0} mm engraved, {:.0} mm of travel, about {:.0} s",
        st.layers, st.contours, st.cut_mm, st.engrave_mm, st.travel_mm, st.seconds
    );
    Ok(())
}

/// `cut` and `vector`: a drawing becomes the G-code of the laser.
fn drawing_job(mut args: Vec<String>, default_mode: LayerMode) -> Result<(), String> {
    let dry_run = switch(&mut args, "--dry-run");
    let (settings, sources) = drawing_settings(&mut args, default_mode)?;
    let needed = if dry_run { 1 } else { 2 };
    if args.len() < needed {
        return Err(if dry_run {
            "a drawing is needed".into()
        } else {
            "a drawing and an output file are needed".into()
        });
    }
    finish(&args, 2)?;
    let (bytes, drawing) = read_drawing(&args[0], &settings)?;
    let planned = plan(&drawing, &settings)?;
    emit_plan(
        &args[0],
        (!dry_run).then(|| args[1].as_str()),
        &bytes,
        &planned,
        &settings,
        &sources,
    )
}

/// `trace`: the contours of a picture become the G-code of the laser, cut (or engraved with `--engrave`) like the shapes of a drawing.
fn trace_job(mut args: Vec<String>) -> Result<(), String> {
    let dry_run = switch(&mut args, "--dry-run");
    let engrave = switch(&mut args, "--engrave");
    let width = flag(&mut args, "--width-mm")?
        .map(|v| num(&v, "--width-mm"))
        .transpose()?
        .ok_or("--width-mm is needed")?;
    let (mut settings, sources) = drawing_settings(
        &mut args,
        if engrave {
            LayerMode::Engrave
        } else {
            LayerMode::Cut
        },
    )?;
    if settings.reshape != Default::default() {
        return Err("trace takes its drawing from a picture: the options that change a drawing are not for it".into());
    }
    if let Some(v) = flag(&mut args, "--threshold")? {
        let t = num(&v, "--threshold")?;
        if !(t.fract() == 0.0 && (0.0..=255.0).contains(&t)) {
            return Err(format!(
                "--threshold '{v}' is not a whole number from 0 to 255"
            ));
        }
        settings.trace.threshold = t as u8;
    }
    if switch(&mut args, "--invert") {
        settings.trace.invert = true;
    }
    if let Some(v) = flag(&mut args, "--simplify")? {
        settings.trace.simplify_mm = num(&v, "--simplify")?;
    }
    if let Some(v) = flag(&mut args, "--min-area")? {
        settings.trace.min_area_mm2 = num(&v, "--min-area")?;
    }
    settings.validate()?;
    let needed = if dry_run { 1 } else { 2 };
    if args.len() < needed {
        return Err(if dry_run {
            "trace needs a picture".into()
        } else {
            "trace needs a picture and an output file".into()
        });
    }
    finish(&args, 2)?;
    let meta = fs::metadata(&args[0]).map_err(|e| format!("{}: {e}", args[0]))?;
    if meta.len() > settings.read.limits.max_file_bytes as u64 {
        return Err(format!(
            "{}: the file is larger than {} bytes (max_file_bytes)",
            args[0], settings.read.limits.max_file_bytes
        ));
    }
    let bytes = pathlist::read_file(&args[0]).map_err(|e| format!("{}: {e}", args[0]))?;
    let img = eh3d_phoenix_laser::picfmt::from_any(&bytes, settings.read.limits.max_bitmap_pixels)
        .map_err(|e| format!("{}: {e}", args[0]))?;
    let drawing = trace::trace(&img, width, &settings.trace, settings.read.limits)?;
    let planned = plan(&drawing, &settings)?;
    let points: usize = drawing.shapes.iter().map(|s| s.pts.len()).sum();
    print!(
        "{} contours of {} points from {} x {} pixels; ",
        drawing.shapes.len(),
        points,
        img.w,
        img.h
    );
    emit_plan(
        &args[0],
        (!dry_run).then(|| args[1].as_str()),
        &bytes,
        &planned,
        &settings,
        &sources,
    )
}

/// `layers`: what is in a drawing and what would be done with it.
/// `objects`: lists the objects of a drawing with the identity each has (the one an override names), its name when the file gives one, its group and its size.
fn objects_job(mut args: Vec<String>) -> Result<(), String> {
    let as_json = switch(&mut args, "--json");
    let (settings, _) = drawing_settings(&mut args, LayerMode::Cut)?;
    finish(&args, 1)?;
    let path = args.first().ok_or("objects needs a drawing")?;
    let (_, drawing) = read_drawing(path, &settings)?;
    let objects = eh3d_phoenix_laser::objects::list(&drawing, &settings);
    if as_json {
        // the notes go to the error output as always: the output is only the list
        let list: Vec<_> = objects
            .iter()
            .map(|o| {
                serde_json::json!({
                    "id": o.id,
                    "name": o.name,
                    "layer": o.layer,
                    "strokes": o.strokes,
                    "closed": o.closed,
                    "length_mm": o.length_mm,
                })
            })
            .collect();
        println!("{}", serde_json::json!({ "objects": list }));
        for note in &drawing.warnings {
            say_note(note);
        }
        return Ok(());
    }
    for o in objects {
        println!(
            "{}: {} stroke(s) ({} closed), {:.1} mm, layer {}{}",
            o.id,
            o.strokes,
            o.closed,
            o.length_mm,
            o.layer,
            o.name
                .filter(|n| *n != o.id)
                .map(|n| format!(", named {n}"))
                .unwrap_or_default()
        );
    }
    for note in &drawing.warnings {
        say_note(note);
    }
    Ok(())
}

fn layers_job(mut args: Vec<String>) -> Result<(), String> {
    let as_json = switch(&mut args, "--json");
    let (settings, _) = drawing_settings(&mut args, LayerMode::Cut)?;
    let accel = flag(&mut args, "--accel")?
        .map(|v| num(&v, "--accel"))
        .transpose()?;
    finish(&args, 1)?;
    let path = args.first().ok_or("layers needs a drawing")?;
    let (_, drawing) = read_drawing(path, &settings)?;
    let times = match accel {
        Some(a) => layer_times(&drawing, &settings, a)?,
        None => Vec::new(),
    };
    if as_json {
        let list: Vec<_> = layer_list(&drawing, &settings)
            .iter()
            .map(|l| {
                let p = settings.params_for(&l.key);
                let time = times.iter().find(|t| t.key == cut::comment_text(&l.key));
                let sublayers: Vec<_> = eh3d_phoenix_laser::sublayers::of(&settings, &l.key)
                    .map(|sub| {
                        serde_json::json!({
                            "label": sub.label,
                            "mode": sub.params.mode.word(),
                            "power_percent": sub.params.power_percent,
                            "speed_mm_min": sub.params.speed_mm_min,
                            "passes": sub.params.passes,
                        })
                    })
                    .collect();
                serde_json::json!({
                    "layer": l.key,
                    "shapes": l.shapes,
                    "closed": l.closed,
                    "length_mm": l.length_mm,
                    "mode": p.mode.word(),
                    "power_percent": p.power_percent,
                    "speed_mm_min": p.speed_mm_min,
                    "passes": p.passes,
                    // null without --accel
                    "seconds": time.map(|t| t.seconds),
                    "sublayers": sublayers,
                })
            })
            .collect();
        println!("{}", serde_json::json!({ "layers": list }));
        for note in &drawing.warnings {
            say_note(note);
        }
        return Ok(());
    }
    for l in layer_list(&drawing, &settings) {
        let p = settings.params_for(&l.key);
        println!(
            "{}: {} shapes ({} closed), {:.1} mm, {} at {} % and {} mm/min, {} pass(es){}",
            l.key,
            l.shapes,
            l.closed,
            l.length_mm,
            p.mode.word(),
            p.power_percent,
            p.speed_mm_min,
            p.passes,
            describe(settings.machine.laser_watts, &p)
        );
        if let Some(t) = times.iter().find(|t| t.key == cut::comment_text(&l.key)) {
            println!(
                "  time: about {:.1} s with the head braking at every corner, {:.1} s of it burning",
                t.seconds, t.burn_seconds
            );
        }
        for sub in eh3d_phoenix_laser::sublayers::of(&settings, &l.key) {
            println!(
                "  + {}/{}: {} at {} % and {} mm/min, {} pass(es)",
                sub.layer,
                sub.label,
                sub.params.mode.word(),
                sub.params.power_percent,
                sub.params.speed_mm_min,
                sub.params.passes
            );
            let name = cut::comment_text(&format!("{}/{}", l.key.to_lowercase(), sub.label));
            if let Some(t) = times.iter().find(|t| t.key == name) {
                println!(
                    "    time: about {:.1} s with the head braking at every corner, {:.1} s of it burning",
                    t.seconds, t.burn_seconds
                );
            }
        }
    }
    if !times.is_empty() {
        println!(
            "all the layers: about {:.1} s with the acceleration of {} mm/s2 (the head is taken to the first contour of each layer from the origin)",
            times.iter().map(|t| t.seconds).sum::<f64>(),
            accel.unwrap_or_default()
        );
    }
    for note in &drawing.warnings {
        say_note(note);
    }
    Ok(())
}

/// `report`: what a program will do and what was checked, in one of the eight languages, before it is started.
fn report_job(mut args: Vec<String>) -> Result<(), String> {
    let config = flag(&mut args, "--config")?;
    let mut settings = match &config {
        Some(path) => vconfig::load(Path::new(path))?,
        None => Settings::default(),
    };
    take_profile(&mut args, &mut settings, config.is_some())?;
    let lang = match flag(&mut args, "--lang")? {
        Some(code) => Lang::from_code(&code).ok_or_else(|| {
            format!("--lang '{code}' is not one of en, es, de, fr, it, ja, zh or pt")
        })?,
        None => Lang::from_env(),
    };
    let material = take_material(&mut args)?;
    let dump = flag(&mut args, "--controller")?
        .as_deref()
        .map(testcli::read_dump)
        .transpose()?;
    finish(&args, 1)?;
    let input = args.first().ok_or("report needs a G-code file")?;
    let meta = fs::metadata(input).map_err(|e| format!("{input}: {e}"))?;
    if meta.len() > MAX_PROGRAM_BYTES {
        return Err(format!(
            "{input}: the program is larger than {MAX_PROGRAM_BYTES} bytes"
        ));
    }
    let bytes = pathlist::read_file(input).map_err(|e| format!("{input}: {e}"))?;
    let m = settings.machine;
    let limits = verify::Limits {
        s_max: m.s_max,
        max_power_percent: m.max_power_percent,
        max_speed_mm_min: m.max_speed_mm_min,
        bed_mm: m.bed_mm,
        accel_mm_s2: 1000.0,
        rapid_mm_min: m.rapid_mm_min,
        overscan_mm: settings.verify.overscan_mm,
        arc_tolerance_mm: settings.verify.arc_tolerance_mm,
    };
    // the time is worked out with the acceleration and the rapid speed that the controller lists, where it lists them
    let limits = match &dump {
        Some(d) => limits.with_motion(&d.motion()),
        None => limits,
    };
    let mut verdict = verify::verify_with(&bytes, &limits, &verify::guard_of(&settings))?;
    let found = dump
        .as_ref()
        .map(|dump| verdict.add_controller(dump, &limits, settings.verify.s_max_mismatch_warns));
    let program = preview::read_with(
        decode_text(&bytes).map_err(|e| format!("{input}: {e}"))?,
        limits.arc_tolerance_mm,
    );
    let basis = dump
        .as_ref()
        .map(|d| report::TimeBasis::of(&program, &limits, &d.motion()));
    let watts = (m.laser_watts > 0.0).then_some(m.laser_watts);
    let analysis = preview::analyse(
        &program,
        &preview::Options {
            accel_mm_s2: limits.accel_mm_s2,
            rapid_mm_min: limits.rapid_mm_min,
            s_max: Some(limits.s_max),
            bed_mm: None,
            laser_watts: watts,
        },
    )?;
    let shown = Path::new(input)
        .file_name()
        .map_or_else(|| input.clone(), |n| n.to_string_lossy().into_owned());
    print!(
        "{}",
        report::render(
            &report::Input {
                program: &shown,
                verdict: &verdict,
                limits: &limits,
                analysis: &analysis,
                laser_watts: watts,
                material: material
                    .as_ref()
                    .map(|(mat, _)| (mat.name.as_str(), mat.verified)),
                zones: settings.zones.len(),
                interlocks: &settings.interlocks,
                laser_class: m.laser_class,
                controller: found.as_deref(),
                time: basis.as_ref(),
            },
            lang,
        )
    );
    if verdict.passes() {
        Ok(())
    } else {
        Err(format!(
            "{input}: the program fails {} check(s)",
            verdict.problems.len()
        ))
    }
}

/// `convert`: a drawing read again as a plain SVG or DXF.
fn convert_job(mut args: Vec<String>) -> Result<(), String> {
    let (settings, _) = drawing_settings(&mut args, LayerMode::Cut)?;
    finish(&args, 2)?;
    let [input, output] = args.as_slice() else {
        return Err("convert needs a drawing and the file to write (OUT.svg or OUT.dxf)".into());
    };
    let ext = Path::new(output)
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();
    let format = export::Format::from_extension(&ext)
        .ok_or_else(|| format!("{output}: the file to write must end in .svg or .dxf"))?;
    if same_file(Path::new(input), Path::new(output)) {
        return Err(format!(
            "{output} is the drawing that is read: it is never written over"
        ));
    }
    let (_, drawing) = read_drawing(input, &settings)?;
    let text = export::write(&drawing, format).map_err(|e| format!("{input}: {e}"))?;
    outfile::write_text(Path::new(output), &text)?;
    let layers = drawing.keys(eh3d_phoenix_laser::vector::GroupBy::Layer);
    println!(
        "{} shapes in {} layer(s) written to {output} as {}",
        drawing.shapes.len(),
        layers.len(),
        format.name()
    );
    for note in &drawing.warnings {
        say_note(note);
    }
    Ok(())
}

/// `outline`: one line round the closed shapes of a drawing (a logo and its ring), moved out by a distance, written with the drawing as a plain SVG or DXF.
fn outline_job(mut args: Vec<String>) -> Result<(), String> {
    let (settings, _) = drawing_settings(&mut args, LayerMode::Cut)?;
    let offset = flag(&mut args, "--offset")?
        .map(|v| num(&v, "--offset"))
        .transpose()?
        .ok_or("outline needs --offset MM (0 for the shapes as they are)")?;
    let only = flag(&mut args, "--layer")?.map(|l| l.trim().to_lowercase());
    let name = flag(&mut args, "--name")?.unwrap_or_else(|| "outline".to_string());
    let outline_only = switch(&mut args, "--outline-only");
    finish(&args, 2)?;
    if name.trim().is_empty() || name.chars().count() > 60 {
        return Err(
            "--name is the name of the layer of the outline: from 1 to 60 characters".into(),
        );
    }
    let [input, output] = args.as_slice() else {
        return Err("outline needs a drawing and the file to write (OUT.svg or OUT.dxf)".into());
    };
    let ext = Path::new(output)
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();
    let format = export::Format::from_extension(&ext)
        .ok_or_else(|| format!("{output}: the file to write must end in .svg or .dxf"))?;
    if same_file(Path::new(input), Path::new(output)) {
        return Err(format!(
            "{output} is the drawing that is read: it is never written over"
        ));
    }
    let (_, drawing) = read_drawing(input, &settings)?;
    let mut rings: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut open = 0usize;
    for shape in &drawing.shapes {
        if let Some(wanted) = &only {
            if drawing.key_of(shape, settings.group_by) != *wanted {
                continue;
            }
        }
        if shape.closed {
            rings.push(shape.pts.clone());
        } else {
            open += 1;
        }
    }
    if rings.is_empty() {
        return Err(match &only {
            Some(l) => format!("{input}: the layer '{l}' has no closed shape"),
            None => format!("{input}: the drawing has no closed shape"),
        });
    }
    let joined = eh3d_phoenix_laser::offset::around(
        &rings,
        offset,
        settings.read.tolerance_mm,
        settings.offset_max_points,
    )
    .map_err(|e| format!("{input}: {e}"))?;
    if joined.rings.is_empty() {
        return Err(format!("{input}: the shapes have no area to go round"));
    }
    let mut out = drawing.clone();
    if outline_only {
        out.shapes.clear();
    }
    for (i, pts) in joined.rings.iter().enumerate() {
        let mut shape =
            eh3d_phoenix_laser::vector::Shape::new(&name, Some("#ff0000"), pts.clone(), true);
        shape.id = format!("outline{}", i + 1);
        out.shapes.push(shape);
    }
    let text = export::write(&out, format).map_err(|e| format!("{input}: {e}"))?;
    outfile::write_text(Path::new(output), &text)?;
    println!(
        "{} shape(s) joined into {} outline(s), {offset} mm out, in layer {name} (red), written to {output} as {}",
        rings.len(),
        joined.rings.len(),
        format.name()
    );
    if joined.holes > 0 {
        say_note(&format!(
            "{} hole(s) that the shapes enclose are not in the outline",
            joined.holes
        ));
    }
    if open > 0 {
        say_note(&format!("{open} open shape(s) are not part of the outline"));
    }
    for note in &drawing.warnings {
        say_note(note);
    }
    Ok(())
}

/// `repeat`: copies of a drawing in a grid, written as a plain SVG or DXF.
fn repeat_job(mut args: Vec<String>) -> Result<(), String> {
    let (settings, _) = drawing_settings(&mut args, LayerMode::Cut)?;
    let size = flag(&mut args, "--grid")?.ok_or("repeat needs --grid COLUMNSxROWS")?;
    let (columns, rows) = size
        .split_once(['x', 'X'])
        .ok_or("--grid needs COLUMNSxROWS, as 3x2")?;
    let (columns, rows) = (whole(columns, "--grid")?, whole(rows, "--grid")?);
    let gap = match flag(&mut args, "--gap")? {
        Some(v) => match v.split_once(',') {
            Some((x, y)) => (num(x, "--gap")?, num(y, "--gap")?),
            None => {
                let g = num(&v, "--gap")?;
                (g, g)
            }
        },
        None => (2.0, 2.0),
    };
    finish(&args, 2)?;
    let [input, output] = args.as_slice() else {
        return Err("repeat needs a drawing and the file to write (OUT.svg or OUT.dxf)".into());
    };
    let ext = Path::new(output)
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();
    let format = export::Format::from_extension(&ext)
        .ok_or_else(|| format!("{output}: the file to write must end in .svg or .dxf"))?;
    if same_file(Path::new(input), Path::new(output)) {
        return Err(format!(
            "{output} is the drawing that is read: it is never written over"
        ));
    }
    let (_, drawing) = read_drawing(input, &settings)?;
    let made = eh3d_phoenix_laser::repeat::grid(&drawing, columns as usize, rows as usize, gap)
        .map_err(|e| format!("{input}: {e}"))?;
    let text = export::write(&made.drawing, format).map_err(|e| format!("{input}: {e}"))?;
    outfile::write_text(Path::new(output), &text)?;
    println!(
        "{} copies ({columns} x {rows}) of {:.2} x {:.2} mm, {:.2} x {:.2} mm in all, written to {output} as {}",
        made.copies,
        made.one_mm.0,
        made.one_mm.1,
        made.all_mm.0,
        made.all_mm.1,
        format.name()
    );
    if settings
        .machine
        .bed_mm
        .is_some_and(|(w, h)| made.all_mm.0 > w || made.all_mm.1 > h)
    {
        say_note("the grid is larger than the bed of the settings");
    }
    if gap.0 == 0.0 || gap.1 == 0.0 {
        say_note("with no gap the edges of copies that touch are burnt twice");
    }
    for note in &drawing.warnings {
        say_note(note);
    }
    Ok(())
}

/// `post`: a program of this program written again for another firmware. It writes a file and sends nothing.
fn post_job(mut args: Vec<String>) -> Result<(), String> {
    let config = flag(&mut args, "--config")?;
    let mut settings = Settings::default();
    if let Some(path) = &config {
        settings = vconfig::load(Path::new(path))?;
    }
    take_profile(&mut args, &mut settings, config.is_some())?;
    let chosen = flag(&mut args, "--post")?
        .ok_or("post needs --post smoothie, marlin or a file of yours")?;
    finish(&args, 2)?;
    let [input, output] = args.as_slice() else {
        return Err("post needs a program and the file to write".into());
    };
    let (post, post_file) = match eh3d_phoenix_laser::postproc::Post::built_in(&chosen) {
        Some(p) => (p, None),
        None => (
            eh3d_phoenix_laser::postproc::Post::load(Path::new(&chosen))?,
            Some(chosen.clone()),
        ),
    };
    for read in [Some(input), config.as_ref(), post_file.as_ref()]
        .into_iter()
        .flatten()
    {
        if same_file(Path::new(read), Path::new(output)) {
            return Err(format!(
                "{output} is a file that is read: it is never written over"
            ));
        }
    }
    let program = pathlist::read_text(input).map_err(|e| format!("{input}: {e}"))?;
    let written = post
        .convert(&program, settings.machine.s_max, settings.machine.bed_mm)
        .map_err(|e| format!("{input}: {e}"))?;
    outfile::write_text(Path::new(output), &written)?;
    println!(
        "{output}: written for {} (power 0 to {}); nothing was sent and it was never tried on a controller",
        post.name, post.power_max
    );
    if post.burns_at_constant_power() {
        println!("warning: this firmware is given constant power (M3): it burns more at the starts and in the corners than the program it comes from");
    }
    Ok(())
}

/// `nest`: the parts of a drawing laid out on a sheet, written as a drawing again.
fn nest_job(mut args: Vec<String>) -> Result<(), String> {
    let (settings, _) = drawing_settings(&mut args, LayerMode::Cut)?;
    let sheet = flag(&mut args, "--sheet")?.ok_or("nest needs --sheet WIDTH,HEIGHT (in mm)")?;
    let sheet = list(&sheet, "--sheet")?;
    let [sheet_w, sheet_h] = sheet.as_slice() else {
        return Err("--sheet needs WIDTH,HEIGHT".into());
    };
    let gap = match flag(&mut args, "--gap")? {
        Some(v) => num(&v, "--gap")?,
        None => 2.0,
    };
    let margin = match flag(&mut args, "--margin")? {
        Some(v) => num(&v, "--margin")?,
        None => 3.0,
    };
    let rotate = match flag(&mut args, "--rotate")? {
        Some(v) => eh3d_phoenix_laser::nest::Rotate::from_word(&v)
            .ok_or_else(|| format!("--rotate is '{v}': it must be none or quarter"))?,
        None => eh3d_phoenix_laser::nest::Rotate::None,
    };
    let by_shape = match flag(&mut args, "--by")? {
        Some(v) => match v.trim().to_ascii_lowercase().as_str() {
            "box" | "boxes" => false,
            "shape" | "shapes" => true,
            _ => return Err(format!("--by is '{v}': it must be box or shape")),
        },
        None => false,
    };
    let copies = match flag(&mut args, "--copies")? {
        Some(v) => whole(&v, "--copies")?,
        None => 1,
    };
    let fill = switch(&mut args, "--fill");
    let sheets = match flag(&mut args, "--sheets")? {
        Some(v) => whole(&v, "--sheets")?,
        None => 1,
    };
    let keep_out = switch(&mut args, "--keep-out");
    let in_holes = switch(&mut args, "--in-holes");
    let json = switch(&mut args, "--json");
    if !(1..=50).contains(&sheets) {
        return Err("--sheets is from 1 to 50".into());
    }
    if fill && (copies != 1 || sheets != 1) {
        return Err(
            "--fill works out the copies of one sheet: not with --copies or --sheets".into(),
        );
    }
    if keep_out && settings.zones.is_empty() {
        return Err("--keep-out needs the [zone] sections of a --config file".into());
    }
    finish(&args, 2)?;
    let [input, output] = args.as_slice() else {
        return Err("nest needs a drawing and the file to write (OUT.svg or OUT.dxf)".into());
    };
    let ext = Path::new(output)
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();
    let format = export::Format::from_extension(&ext)
        .ok_or_else(|| format!("{output}: the file to write must end in .svg or .dxf"))?;
    if same_file(Path::new(input), Path::new(output)) {
        return Err(format!(
            "{output} is the drawing that is read: it is never written over"
        ));
    }
    let layout = eh3d_phoenix_laser::nest::NestSettings {
        sheet_w_mm: *sheet_w,
        sheet_h_mm: *sheet_h,
        gap_mm: gap,
        margin_mm: margin,
        rotate,
    };
    layout.validate()?;
    let (_, drawing) = read_drawing(input, &settings)?;
    // the zones are places of the sheet seen from above, from its lower left corner; the y axis of an SVG points down
    let keep: Vec<eh3d_phoenix_laser::nest::KeepOut> = if keep_out {
        settings
            .zones
            .iter()
            .map(|z| {
                let (lo, hi) = z.kept_out();
                if drawing.source == eh3d_phoenix_laser::vector::Source::Svg {
                    ((lo.0, *sheet_h - hi.1), (hi.0, *sheet_h - lo.1))
                } else {
                    (lo, hi)
                }
            })
            .collect()
    } else {
        Vec::new()
    };
    let lay = |d: &Drawing| {
        // a second look at a drawing whose holes are filled moves nothing: a hole with a part in it is not empty
        if in_holes {
            let (filled, _) = eh3d_phoenix_laser::nest::fill_holes(d, &layout)?;
            eh3d_phoenix_laser::nest::nest_partial(&filled, &layout, &keep, by_shape)
        } else {
            eh3d_phoenix_laser::nest::nest_partial(d, &layout, &keep, by_shape)
        }
    };
    let copied = |n: u32| eh3d_phoenix_laser::reshape::copies(&drawing, n);
    let copies = if fill {
        // the most copies that are laid out whole, found by halving
        let (mut low, mut high) = (0u32, eh3d_phoenix_laser::reshape::MAX_COPIES);
        while low < high {
            let middle = (low + high).div_ceil(2);
            let whole = copied(middle)
                .and_then(|d| lay(&d))
                .is_ok_and(|p| p.left.shapes.is_empty());
            if whole {
                low = middle;
            } else {
                high = middle - 1;
            }
        }
        if low == 0 {
            return Err(format!("{input}: not one copy fits the sheet"));
        }
        low
    } else {
        copies
    };
    let mut rest = copied(copies).map_err(|e| format!("{input}: {e}"))?;
    if in_holes {
        let (filled, count) = eh3d_phoenix_laser::nest::fill_holes(&rest, &layout)
            .map_err(|e| format!("{input}: {e}"))?;
        rest = filled;
        if !json {
            println!("{count} part(s) put into holes");
        }
    }
    let mut made = Vec::new();
    while !rest.shapes.is_empty() {
        if made.len() >= sheets as usize {
            return Err(format!(
                "{input}: the parts do not fit {sheets} sheet(s) of {sheet_w} x {sheet_h} mm: nothing was written"
            ));
        }
        let one = lay(&rest).map_err(|e| format!("{input}: {e}"))?;
        rest = one.left;
        made.push(one.nested);
    }
    let out_path = Path::new(output);
    let files: Vec<std::path::PathBuf> = if made.len() == 1 {
        vec![out_path.to_path_buf()]
    } else {
        let stem = out_path
            .file_stem()
            .map_or_else(|| "sheet".to_string(), |s| s.to_string_lossy().into_owned());
        (1..=made.len())
            .map(|n| out_path.with_file_name(format!("{stem}_{n}.{ext}")))
            .collect()
    };
    // every sheet is written out as text before the first file is touched
    let mut texts = Vec::new();
    for (sheet, file) in made.iter().zip(&files) {
        if same_file(Path::new(input), file) {
            return Err(format!(
                "{} is the drawing that is read: it is never written over",
                file.display()
            ));
        }
        outfile::free(file)?;
        texts.push(export::write(&sheet.drawing, format).map_err(|e| format!("{input}: {e}"))?);
    }
    let mut report = Vec::new();
    for ((sheet, file), text) in made.iter().zip(&files).zip(&texts) {
        outfile::write_text(file, text)?;
        if json {
            report.push(serde_json::json!({
                "file": file.display().to_string(),
                "parts": sheet.parts,
                "turned": sheet.turned,
                "used_width_mm": sheet.used_mm.0,
                "used_height_mm": sheet.used_mm.1,
                "fill": sheet.fill,
            }));
        } else {
            println!(
                "{} parts ({} turned) laid out on a sheet of {sheet_w} x {sheet_h} mm, using {:.2} x {:.2} mm; the boxes of the parts cover {:.0} % of the sheet; written to {} as {}",
                sheet.parts,
                sheet.turned,
                sheet.used_mm.0,
                sheet.used_mm.1,
                sheet.fill * 100.0,
                file.display(),
                format.name()
            );
        }
    }
    if json {
        println!(
            "{}",
            serde_json::json!({ "copies": copies, "sheets": report })
        );
    } else if fill {
        println!("{copies} copies fill the sheet");
    }
    if keep_out {
        say_note("the zones were taken as places of the sheet, from its lower left corner: put the sheet there, and check the program made from the layout with the same file");
    }
    say_note(if by_shape {
        "the parts are laid out by their outlines (never into the hole of another part): the gap is the free space between outlines and has to be more than the kerf of every layer, or neighbours cut into each other"
    } else {
        "the parts are laid out by their boxes: the gap is the free space between boxes and has to be more than the kerf of every layer, or neighbours cut into each other"
    });
    if settings
        .machine
        .bed_mm
        .is_some_and(|(w, h)| *sheet_w > w || *sheet_h > h)
    {
        say_note("the sheet is larger than the bed of the settings");
    }
    for note in &drawing.warnings {
        say_note(note);
    }
    Ok(())
}

/// `rotary`: a program played on a simulated roller that takes the place of the Y axis; nothing is written and no controller is touched.
fn rotary_job(mut args: Vec<String>) -> Result<(), String> {
    let diameter =
        flag(&mut args, "--diameter")?.ok_or("rotary needs --diameter MM (of the work)")?;
    let opt = |args: &mut Vec<String>, name: &str| -> Result<Option<f64>, String> {
        flag(args, name)?.map(|v| num(&v, name)).transpose()
    };
    let rotary = eh3d_phoenix_laser::rotary::Rotary {
        diameter_mm: num(&diameter, "--diameter")?,
        steps_per_rev: opt(&mut args, "--steps-per-rev")?,
        y_steps_per_mm: opt(&mut args, "--y-steps")?,
        max_rpm: opt(&mut args, "--max-rpm")?,
        roller_diameter_mm: opt(&mut args, "--roller-diameter")?,
    };
    let json = switch(&mut args, "--json");
    let write = flag(&mut args, "--write")?;
    let config = flag(&mut args, "--config")?;
    if config.is_some() && write.is_none() {
        return Err("--config holds the limits of the program that --write writes".into());
    }
    finish(&args, 1)?;
    let input = args.first().ok_or("rotary needs a G-code file")?;
    let meta = fs::metadata(input).map_err(|e| format!("{input}: {e}"))?;
    if meta.len() > MAX_PROGRAM_BYTES {
        return Err(format!(
            "{input}: the program is larger than {MAX_PROGRAM_BYTES} bytes"
        ));
    }
    let bytes = pathlist::read_file(input).map_err(|e| format!("{input}: {e}"))?;
    let program = decode_text(&bytes).map_err(|e| format!("{input}: {e}"))?;
    // with --write the program that is judged is the stretched one, on the $101 that the work needs
    let (stretched, judged) = match &write {
        Some(_) => {
            let text = eh3d_phoenix_laser::rotary::stretch(program, &rotary)
                .map_err(|e| format!("{input}: {e}"))?;
            (
                Some(text),
                eh3d_phoenix_laser::rotary::Rotary {
                    y_steps_per_mm: None,
                    ..rotary
                },
            )
        }
        None => (None, rotary),
    };
    let report = eh3d_phoenix_laser::rotary::simulate(program, &judged)
        .map_err(|e| format!("{input}: {e}"))?;
    if json {
        println!("{}", report.json());
    } else {
        println!("{}", report.text());
    }
    if let (true, Some(out), Some(text)) = (report.passes(), &write, &stretched) {
        let settings = match &config {
            Some(path) => vconfig::load(Path::new(path))?,
            None => Settings::default(),
        };
        if same_file(Path::new(input), Path::new(out))
            || config
                .as_deref()
                .is_some_and(|c| same_file(Path::new(c), Path::new(out)))
        {
            return Err(format!(
                "{out}: the output would be written over a file it is made from"
            ));
        }
        // the Y of a rotary is the way round the work and not a place of the bed: the size of the bed does not hold it
        let mut machine = settings.machine;
        machine.bed_mm = None;
        write_program(
            Path::new(out),
            text,
            &held_to(&machine, settings.verify.overscan_mm),
            &settings.zones,
            &settings.journal,
        )?;
        eprintln!("note: written to {out} for a controller whose $101 stays as it is; nothing was tried on a real rotary");
    }
    if report.passes() {
        Ok(())
    } else {
        Err(format!(
            "{}: {} problem(s) for the rotary",
            eh3d_phoenix_laser::rotary::CODE_ROTARY,
            report.problems.len()
        ))
    }
}

/// `grbl`: reads the settings of a GRBL controller through its port, or writes a few of them (the laser mode of `$32` among them), on a controller in memory (`--simulator`) or one with a
/// network port (`--address`) or a serial port (`--serial`, see [`serial_link`]). A write is asked for twice, and a setting of the beam or of the motion a third time.
fn grbl_job(mut args: Vec<String>) -> Result<(), String> {
    use eh3d_phoenix_laser::grblport::{Confirm, SimGrbl, TcpLink};
    let config = flag(&mut args, "--config")?;
    let mut settings = match &config {
        Some(path) => vconfig::load(Path::new(path))?,
        None => Settings::default(),
    };
    take_profile(&mut args, &mut settings, config.is_some())?;
    let address = flag(&mut args, "--address")?;
    let simulator = switch(&mut args, "--simulator");
    let serial = flag(&mut args, "--serial")?;
    let confirm_open = switch(&mut args, "--confirm-open");
    let timeout = match flag(&mut args, "--timeout")? {
        Some(v) => num(&v, "--timeout")?,
        None => 5.0,
    };
    if !(0.5..=60.0).contains(&timeout) {
        return Err("--timeout is from 0.5 to 60 seconds".into());
    }
    let save = flag(&mut args, "--save")?;
    let mut wanted: Vec<(u32, f64)> = Vec::new();
    while let Some(v) = flag(&mut args, "--set")? {
        let (n, value) = v
            .split_once('=')
            .ok_or_else(|| format!("--set needs NUMBER=VALUE, as 32=1, not '{v}'"))?;
        let number = n
            .trim()
            .trim_start_matches('$')
            .parse::<u32>()
            .map_err(|_| format!("--set {v}: '{n}' is not the number of a setting"))?;
        wanted.push((number, num(value, "--set")?));
    }
    let confirm = Confirm {
        write: switch(&mut args, "--confirm-write"),
        dangerous: switch(&mut args, "--confirm-dangerous"),
    };
    if args.is_empty() {
        return Err("grbl needs read, write or laser-mode (see help)".into());
    }
    let sub = args.remove(0);
    if sub == "ports" {
        finish(&args, 0)?;
        if address.is_some() || simulator || serial.is_some() || !wanted.is_empty() {
            return Err("grbl ports takes no other option of a controller (see help)".into());
        }
        return serial_ports();
    }
    if confirm_open && serial.is_none() {
        return Err("--confirm-open is for --serial".into());
    }
    let words = match sub.as_str() {
        "read" | "write" => 0,
        "laser-mode" => 1,
        other => {
            return Err(format!(
                "{other}: not a grbl command (read, write, laser-mode)"
            ))
        }
    };
    finish(&args, words)?;
    if args.len() < words {
        return Err("grbl laser-mode needs on or off".into());
    }
    if (sub != "write" && !wanted.is_empty()) || (sub != "read" && save.is_some()) {
        return Err("--set is for write and --save is for read".into());
    }
    if let (Some(save), Some(config)) = (&save, &config) {
        if same_file(Path::new(save), Path::new(config)) {
            return Err(format!(
                "{save}: it is the file of settings; the listing is not written over it"
            ));
        }
    }
    if sub == "read" && (confirm.write || confirm.dangerous) {
        return Err("--confirm-write and --confirm-dangerous are for write and laser-mode".into());
    }
    let on = if sub == "laser-mode" {
        match args[0].as_str() {
            "on" => Some(true),
            "off" => Some(false),
            other => return Err(format!("grbl laser-mode needs on or off, not '{other}'")),
        }
    } else {
        None
    };
    if sub == "write" && wanted.is_empty() {
        return Err("grbl write needs at least one --set NUMBER=VALUE".into());
    }
    let machine = &settings.machine;
    let expect = grblset::Expect {
        s_max: machine.s_max,
        bed_mm: machine.bed_mm,
        max_feed_mm_min: None,
        arc_tolerance_mm: None,
    };
    let s_max_warns = settings.verify.s_max_mismatch_warns;
    if usize::from(address.is_some()) + usize::from(serial.is_some()) + usize::from(simulator) > 1 {
        return Err("--address, --serial and --simulator cannot be given together".into());
    }
    let limit = std::time::Duration::from_secs_f64(timeout);
    let (what, session) = if let Some(a) = address {
        let link = TcpLink::connect(&a, limit)?;
        (format!("controller at {a}"), GrblLink::Tcp(link))
    } else if let Some(port) = serial {
        let link = serial_link(&port, &settings.grbl, confirm_open, limit)?;
        (format!("controller on the serial port {port}"), link)
    } else if simulator {
        (
            "simulator in memory (nothing is sent to a controller)".to_string(),
            GrblLink::Sim(Box::new(SimGrbl::new())),
        )
    } else {
        return Err(
            "grbl needs --address HOST:PORT of a controller with a network port, --serial PORT, or --simulator"
                .into(),
        );
    };
    println!("{what}");
    let mut session = eh3d_phoenix_laser::grblport::Session::new(session);
    match sub.as_str() {
        "read" => {
            println!("state: {}", session.state()?);
            let dump = session.read()?;
            let mut listing = String::new();
            for (n, v) in dump.iter() {
                println!("${n}={v}");
                listing.push_str(&format!("${n}={v}\n"));
            }
            let found = grblset::judge(grblset::check(&dump, &expect), s_max_warns);
            for f in &found {
                let mark = if f.kind.serious() { "!!" } else { "--" };
                println!("{mark} {}", f.text(Lang::from_env()));
            }
            println!("{} setting(s) read, {} finding(s)", dump.len(), found.len());
            if let Some(path) = save {
                outfile::write_text(Path::new(&path), &listing)?;
                println!("the listing was written to {path}");
            }
        }
        _ => {
            let done = match on {
                Some(on) => session.laser_mode(on, confirm)?,
                None => session.write(&wanted, confirm)?,
            };
            for p in &done.changed {
                let value =
                    |v: Option<f64>| v.map_or_else(|| "not listed".to_string(), |v| v.to_string());
                let mark = match p.weight {
                    grblset::Weight::Beam => "!!",
                    grblset::Weight::Motion => "! ",
                    grblset::Weight::Other => "--",
                };
                println!("{mark} ${}: {} -> {}", p.number, value(p.from), p.to);
            }
            for n in &done.unchanged {
                println!("-- ${n}: already as asked, not written");
            }
            println!(
                "{} setting(s) written and read back, {} left as they were",
                done.changed.len(),
                done.unchanged.len()
            );
        }
    }
    Ok(())
}

/// The link to the serial port that `--serial` names. It takes a build with the feature `serial`, `[grbl] serial = on` in the settings of the person and `--confirm-open`, and none of
/// the three opens anything by itself.
fn serial_link(
    port: &str,
    grbl: &vconfig::GrblSettings,
    confirm_open: bool,
    limit: std::time::Duration,
) -> Result<GrblLink, String> {
    if port.trim().is_empty() {
        return Err("--serial needs the name of a port".into());
    }
    if !cfg!(feature = "serial") {
        return Err(Msg::SerialNotBuilt.tr(Lang::En).into());
    }
    if !grbl.serial {
        return Err(Msg::SerialSwitchedOff.tr(Lang::En).into());
    }
    if !confirm_open {
        return Err(Msg::SerialNeedsConfirm.tr(Lang::En).into());
    }
    eprintln!("{}", Msg::SerialOpening.tr(Lang::from_env()));
    open_serial(port, grbl, limit)
}

#[cfg(feature = "serial")]
fn open_serial(
    port: &str,
    grbl: &vconfig::GrblSettings,
    limit: std::time::Duration,
) -> Result<GrblLink, String> {
    let settle = std::time::Duration::from_millis(grbl.serial_settle_ms);
    let link = eh3d_phoenix_laser::grblport::serial::open(port, grbl.serial_baud, limit, settle)?;
    Ok(GrblLink::Serial(link))
}

#[cfg(not(feature = "serial"))]
fn open_serial(
    _port: &str,
    _grbl: &vconfig::GrblSettings,
    _limit: std::time::Duration,
) -> Result<GrblLink, String> {
    Err(Msg::SerialNotBuilt.tr(Lang::En).into())
}

/// `grbl ports`: the serial ports of the system; none is opened.
fn serial_ports() -> Result<(), String> {
    #[cfg(feature = "serial")]
    {
        let names = eh3d_phoenix_laser::grblport::serial::ports()?;
        for name in &names {
            println!("{name}");
        }
        println!("{} serial port(s)", names.len());
        Ok(())
    }
    #[cfg(not(feature = "serial"))]
    Err(Msg::SerialNotBuilt.tr(Lang::En).into())
}

/// The ways to a controller that the command `grbl` has.
enum GrblLink {
    Sim(Box<eh3d_phoenix_laser::grblport::SimGrbl>),
    Tcp(eh3d_phoenix_laser::grblport::TcpLink),
    #[cfg(feature = "serial")]
    Serial(eh3d_phoenix_laser::grblport::serial::SerialLink),
}

impl eh3d_phoenix_laser::grblport::Link for GrblLink {
    fn exchange(&mut self, line: &str) -> Result<Vec<String>, String> {
        match self {
            GrblLink::Sim(s) => s.exchange(line),
            GrblLink::Tcp(t) => t.exchange(line),
            #[cfg(feature = "serial")]
            GrblLink::Serial(p) => p.exchange(line),
        }
    }
}

/// `split`: a drawing becomes the G-code of the laser in the pieces of a grid of zones, to be burnt in turns with the work moved under the head.
fn split_job(mut args: Vec<String>) -> Result<(), String> {
    let dry_run = switch(&mut args, "--dry-run");
    let (settings, sources) = drawing_settings(&mut args, LayerMode::Cut)?;
    let size =
        flag(&mut args, "--zone")?.ok_or("split needs --zone W,H (the size of a zone in mm)")?;
    let size = list(&size, "--zone")?;
    let [zone_w, zone_h] = size.as_slice() else {
        return Err("--zone needs W,H".into());
    };
    let needed = if dry_run { 1 } else { 2 };
    if args.len() < needed {
        return Err(if dry_run {
            "a drawing is needed".into()
        } else {
            "a drawing and an output file are needed".into()
        });
    }
    finish(&args, 2)?;
    let (bytes, drawing) = read_drawing(&args[0], &settings)?;
    let planned = cut::plan_unmoded(&drawing, &settings)?;
    let zones = job::split_program(&planned.gcode, settings.machine.origin, *zone_w, *zone_h)?;
    let name = Path::new(&args[0])
        .file_name()
        .map_or_else(|| args[0].clone(), |p| p.to_string_lossy().into_owned());
    let limits = held_to(&settings.machine, settings.verify.overscan_mm);
    // every piece is made and checked before the first one is written
    let mut pieces: Vec<(std::path::PathBuf, String)> = Vec::new();
    for z in &zones {
        cut::verify_gcode(&z.gcode, settings.machine.s_max, settings.machine.bed_mm)?;
        let written = settings
            .machine
            .laser_mode
            .apply(&z.gcode, settings.machine.overscan_mm)?;
        let tools = format!(
            "laser, S 0-{}, vector layers, zone r{}c{}",
            settings.machine.s_max, z.row, z.col
        );
        let head = header(&Header {
            generator: "phoenix-laser",
            version: env!("CARGO_PKG_VERSION"),
            source: Some((&name, sha256_hex(&bytes))),
            tools: &tools,
        });
        let text = format!("{head}{}", written.gcode);
        gate::before_write(&text, &limits, &settings.zones)?;
        let path = if dry_run {
            std::path::PathBuf::new()
        } else {
            let out = Path::new(&args[1]);
            let stem = out
                .file_stem()
                .map_or_else(|| "zone".to_string(), |s| s.to_string_lossy().into_owned());
            let ext = out
                .extension()
                .map_or_else(|| "nc".to_string(), |e| e.to_string_lossy().into_owned());
            let path = out.with_file_name(format!("{stem}-r{}c{}.{ext}", z.row, z.col));
            if same_file(Path::new(&args[0]), &path)
                || sources.iter().any(|c| same_file(Path::new(c), &path))
            {
                return Err(format!(
                    "{}: the output would be written over a file it is made from",
                    path.display()
                ));
            }
            path
        };
        pieces.push((path, text));
    }
    if !dry_run {
        // every zone is free before the first is written
        for (path, _) in &pieces {
            outfile::free(path)?;
        }
        for (path, text) in &pieces {
            write_program(path, text, &limits, &settings.zones, &settings.journal)?;
        }
    }
    for note in &planned.warnings {
        say_note(note);
    }
    for (z, (path, _)) in zones.iter().zip(&pieces) {
        println!(
            "zone r{}c{}: x {:.1} to {:.1} mm, y {:.1} to {:.1} mm of the work, {:.0} mm burnt{}",
            z.row,
            z.col,
            z.lo.0,
            z.hi.0,
            z.lo.1,
            z.hi.1,
            z.burn_mm,
            if dry_run {
                String::new()
            } else {
                format!(", written to {}", path.display())
            }
        );
    }
    if let Some(first) = zones.first() {
        println!(
            "{} zone(s) of {zone_w} x {zone_h} mm{}: every zone is burnt with its lower left corner at X{} Y{} of the machine, so move the work under the head between them",
            zones.len(),
            if dry_run { " (dry run, nothing written)" } else { "" },
            first.at.0,
            first.at.1
        );
    }
    Ok(())
}

/// `text`: a line of text, or several, burnt with the font of strokes of the program.
fn text_job(mut args: Vec<String>) -> Result<(), String> {
    let config = flag(&mut args, "--config")?;
    let mut settings = match &config {
        Some(path) => vconfig::load(Path::new(path))?,
        None => Settings::default(),
    };
    take_profile(&mut args, &mut settings, config.is_some())?;
    let mut machine = settings.machine;
    let mut t = settings.text;
    let read_options = settings.read;
    let text_given = flag(&mut args, "--text")?;
    let project_text = flag(&mut args, "--project-text")?;
    let text_number = flag(&mut args, "--text-number")?
        .map(|v| whole(&v, "--text-number"))
        .transpose()?;
    if text_number.is_some() && project_text.is_none() {
        return Err("--text-number is for --project-text".into());
    }
    let words = match (text_given, project_text) {
        (Some(_), Some(_)) => {
            return Err("--text and --project-text cannot be given together".into())
        }
        (Some(w), None) => w,
        (None, Some(path)) => {
            let found = text_of_project(&path, text_number.unwrap_or(1), &read_options)?;
            say_note(
                "the text of the project is used as it is written, with the places such as {NAME} that it holds: the font and the place of the project are not used",
            );
            found
        }
        (None, None) => return Err("text needs --text TEXT or --project-text PROJECT.lbrn2".into()),
    };
    // a series: one program for each row of a CSV file or each value of a counter
    let series = series_cli::SeriesArgs::take(&mut args)?;
    let fit = flag(&mut args, "--fit-width")?
        .map(|v| num(&v, "--fit-width"))
        .transpose()?;
    if fit.is_some_and(|w| !(1.0..=2000.0).contains(&w)) {
        return Err("--fit-width is from 1 to 2000 mm".into());
    }
    if let Some(v) = flag(&mut args, "--height-mm")? {
        t.height_mm = num(&v, "--height-mm")?;
    }
    if let Some(v) = flag(&mut args, "--spacing")? {
        t.spacing_percent = num(&v, "--spacing")?;
    }
    if let Some(v) = flag(&mut args, "--line-spacing")? {
        t.line_spacing_percent = num(&v, "--line-spacing")?;
    }
    if let Some(v) = flag(&mut args, "--power")? {
        t.power_percent = num(&v, "--power")?;
    }
    if let Some(v) = flag(&mut args, "--feed")? {
        t.speed_mm_min = num(&v, "--feed")?;
    }
    if let Some(v) = flag(&mut args, "--passes")? {
        t.passes = whole(&v, "--passes")?;
    }
    if let Some(v) = flag(&mut args, "--max-minutes")? {
        t.max_minutes = num(&v, "--max-minutes")?;
    }
    if let Some(v) = flag(&mut args, "--smax")? {
        machine.s_max = whole(&v, "--smax")?;
    }
    if let Some(v) = flag(&mut args, "--max-power")? {
        machine.max_power_percent = num(&v, "--max-power")?;
    }
    if let Some(v) = flag(&mut args, "--max-speed")? {
        machine.max_speed_mm_min = num(&v, "--max-speed")?;
    }
    if let Some(v) = flag(&mut args, "--origin")? {
        let o = list(&v, "--origin")?;
        if o.len() != 2 {
            return Err("--origin needs X,Y".into());
        }
        machine.origin = (o[0], o[1]);
    }
    if let Some(v) = flag(&mut args, "--bed")? {
        let b = list(&v, "--bed")?;
        if b.len() != 2 {
            return Err("--bed needs X,Y".into());
        }
        machine.bed_mm = Some((b[0], b[1]));
    }
    if let Some(v) = flag(&mut args, "--align")? {
        t.align = vconfig::TextAlign::from_word(&v)
            .ok_or_else(|| format!("--align is '{v}': it must be left, center or right"))?;
    }
    mirror_flags(&mut args, &mut t.mirror)?;
    finish(&args, 1)?;
    let m = laser_text::Machine {
        s_max: machine.s_max,
        max_power_percent: machine.max_power_percent,
        max_speed_mm_min: machine.max_speed_mm_min,
        bed_mm: machine.bed_mm,
    };
    // the program of a text with its lower left corner at a place; a row that is wider than --fit-width is made smaller until it fits
    let make = |text: &str, at: (f64, f64)| -> Result<(String, (f64, f64)), String> {
        let mut t = t;
        if let Some(width) = fit {
            let wide = laser_text::layout(text, &t)?.width_mm;
            if wide > width {
                t.height_mm *= width / wide;
            }
        }
        let (gcode, l) = laser_text::program(text, at, &t, &m)?;
        Ok((gcode, (l.width_mm, l.height_mm)))
    };
    if series.is_series() {
        let job = series_cli::SeriesJob {
            machine: &machine,
            zones: &settings.zones,
            overscan_mm: settings.verify.overscan_mm,
            journal: &settings.journal,
            max_minutes: t.max_minutes,
            config: config.as_deref(),
            read: &read_options,
            what: "text with a font of strokes",
        };
        return series_cli::run(args.first(), &words, &series, &job, &make);
    }
    let words = series.stamped(&words, &[])?;
    let out = args.first().ok_or("text needs an output file")?;
    if config
        .as_deref()
        .is_some_and(|c| same_file(Path::new(c), Path::new(out)))
    {
        return Err(format!(
            "{out}: the output would be written over the settings it is made from"
        ));
    }
    let (gcode, _) = make(&words, machine.origin)?;
    let mut drawn = t;
    if let Some(width) = fit {
        let wide = laser_text::layout(&words, &drawn)?.width_mm;
        if wide > width {
            drawn.height_mm *= width / wide;
        }
    }
    let l = laser_text::layout(&words, &drawn)?;
    let gcode = machine.laser_mode.apply(&gcode, machine.overscan_mm)?.gcode;
    let head = header(&Header {
        generator: "phoenix-laser",
        version: env!("CARGO_PKG_VERSION"),
        source: None,
        tools: &format!("laser, S 0-{}, text with a font of strokes", machine.s_max),
    });
    write_program(
        Path::new(out),
        &format!("{head}{gcode}"),
        &held_to(&machine, settings.verify.overscan_mm),
        &settings.zones,
        &settings.journal,
    )?;
    println!(
        "{} characters, {:.1} x {:.1} mm, {} strokes, at {} % and {} mm/min, written to {out}",
        words.chars().count(),
        l.width_mm,
        l.height_mm,
        l.strokes.len(),
        t.power_percent,
        t.speed_mm_min
    );
    Ok(())
}

/// `--mirror` and `--no-mirror` of `text`, `qr` and `barcode`: the option decides over the settings file, and the two together are an error.
fn mirror_flags(args: &mut Vec<String>, mirror: &mut bool) -> Result<(), String> {
    let (on, off) = (switch(args, "--mirror"), switch(args, "--no-mirror"));
    if on && off {
        return Err("--mirror and --no-mirror cannot be given together".into());
    }
    if on {
        *mirror = true;
    } else if off {
        *mirror = false;
    }
    Ok(())
}

/// `marks`: the positioning marks of a rectangle, burnt at a low power.
fn marks_job(mut args: Vec<String>) -> Result<(), String> {
    let config = flag(&mut args, "--config")?;
    let mut settings = match &config {
        Some(path) => vconfig::load(Path::new(path))?,
        None => Settings::default(),
    };
    take_profile(&mut args, &mut settings, config.is_some())?;
    let mut machine = settings.machine;
    let mut k = settings.marks;
    let size = flag(&mut args, "--size")?.ok_or("marks needs --size W,H")?;
    let size = list(&size, "--size")?;
    if size.len() != 2 {
        return Err("--size needs W,H".into());
    }
    if let Some(v) = flag(&mut args, "--arm-mm")? {
        k.arm_mm = num(&v, "--arm-mm")?;
    }
    if let Some(v) = flag(&mut args, "--margin-mm")? {
        k.margin_mm = num(&v, "--margin-mm")?;
    }
    if let Some(v) = flag(&mut args, "--power")? {
        k.power_percent = num(&v, "--power")?;
    }
    if let Some(v) = flag(&mut args, "--feed")? {
        k.speed_mm_min = num(&v, "--feed")?;
    }
    if let Some(v) = flag(&mut args, "--passes")? {
        k.passes = whole(&v, "--passes")?;
    }
    if let Some(v) = flag(&mut args, "--smax")? {
        machine.s_max = whole(&v, "--smax")?;
    }
    if let Some(v) = flag(&mut args, "--max-power")? {
        machine.max_power_percent = num(&v, "--max-power")?;
    }
    if let Some(v) = flag(&mut args, "--max-speed")? {
        machine.max_speed_mm_min = num(&v, "--max-speed")?;
    }
    if let Some(v) = flag(&mut args, "--origin")? {
        let o = list(&v, "--origin")?;
        if o.len() != 2 {
            return Err("--origin needs X,Y".into());
        }
        machine.origin = (o[0], o[1]);
    }
    if let Some(v) = flag(&mut args, "--bed")? {
        let bed = list(&v, "--bed")?;
        if bed.len() != 2 {
            return Err("--bed needs X,Y".into());
        }
        machine.bed_mm = Some((bed[0], bed[1]));
    }
    let (on, off) = (
        switch(&mut args, "--centre-cross"),
        switch(&mut args, "--no-centre-cross"),
    );
    if on && off {
        return Err("--centre-cross and --no-centre-cross cannot be given together".into());
    }
    if on {
        k.centre_cross = true;
    } else if off {
        k.centre_cross = false;
    }
    finish(&args, 1)?;
    let out = args.first().ok_or("marks needs an output file")?;
    if config
        .as_deref()
        .is_some_and(|c| same_file(Path::new(c), Path::new(out)))
    {
        return Err(format!(
            "{out}: the output would be written over the settings it is made from"
        ));
    }
    let m = qr::Machine {
        s_max: machine.s_max,
        max_power_percent: machine.max_power_percent,
        max_speed_mm_min: machine.max_speed_mm_min,
        bed_mm: machine.bed_mm,
    };
    let gcode = frame::marks_program((size[0], size[1]), machine.origin, &k, &m)?;
    let gcode = machine.laser_mode.apply(&gcode, machine.overscan_mm)?.gcode;
    let head = header(&Header {
        generator: "phoenix-laser",
        version: env!("CARGO_PKG_VERSION"),
        source: None,
        tools: &format!("laser, S 0-{}, positioning marks", machine.s_max),
    });
    write_program(
        Path::new(out),
        &format!("{head}{gcode}"),
        &held_to(&machine, settings.verify.overscan_mm),
        &settings.zones,
        &settings.journal,
    )?;
    println!(
        "marks round {:.1} x {:.1} mm, arms of {} mm{}, at {} % and {} mm/min, written to {out}",
        size[0],
        size[1],
        k.arm_mm,
        if k.centre_cross { " and a cross" } else { "" },
        k.power_percent,
        k.speed_mm_min
    );
    Ok(())
}

/// `barcode`: some data burnt as a Code 128 barcode, filling its bars with lines.
fn barcode_job(mut args: Vec<String>) -> Result<(), String> {
    let config = flag(&mut args, "--config")?;
    let mut settings = match &config {
        Some(path) => vconfig::load(Path::new(path))?,
        None => Settings::default(),
    };
    take_profile(&mut args, &mut settings, config.is_some())?;
    let mut machine = settings.machine;
    let mut b = settings.barcode;
    let data = flag(&mut args, "--text")?.ok_or("barcode needs --text DATA")?;
    let series = series_cli::SeriesArgs::take(&mut args)?;
    if let Some(v) = flag(&mut args, "--module-mm")? {
        b.module_mm = num(&v, "--module-mm")?;
    }
    if let Some(v) = flag(&mut args, "--height-mm")? {
        b.height_mm = num(&v, "--height-mm")?;
    }
    if let Some(v) = flag(&mut args, "--line-mm")? {
        b.line_mm = num(&v, "--line-mm")?;
    }
    if let Some(v) = flag(&mut args, "--power")? {
        b.power_percent = num(&v, "--power")?;
    }
    if let Some(v) = flag(&mut args, "--feed")? {
        b.speed_mm_min = num(&v, "--feed")?;
    }
    if let Some(v) = flag(&mut args, "--passes")? {
        b.passes = whole(&v, "--passes")?;
    }
    if let Some(v) = flag(&mut args, "--max-minutes")? {
        b.max_minutes = num(&v, "--max-minutes")?;
    }
    if let Some(v) = flag(&mut args, "--smax")? {
        machine.s_max = whole(&v, "--smax")?;
    }
    if let Some(v) = flag(&mut args, "--max-power")? {
        machine.max_power_percent = num(&v, "--max-power")?;
    }
    if let Some(v) = flag(&mut args, "--max-speed")? {
        machine.max_speed_mm_min = num(&v, "--max-speed")?;
    }
    if let Some(v) = flag(&mut args, "--origin")? {
        let o = list(&v, "--origin")?;
        if o.len() != 2 {
            return Err("--origin needs X,Y".into());
        }
        machine.origin = (o[0], o[1]);
    }
    if let Some(v) = flag(&mut args, "--bed")? {
        let bed = list(&v, "--bed")?;
        if bed.len() != 2 {
            return Err("--bed needs X,Y".into());
        }
        machine.bed_mm = Some((bed[0], bed[1]));
    }
    mirror_flags(&mut args, &mut b.mirror)?;
    finish(&args, 1)?;
    let m = qr::Machine {
        s_max: machine.s_max,
        max_power_percent: machine.max_power_percent,
        max_speed_mm_min: machine.max_speed_mm_min,
        bed_mm: machine.bed_mm,
    };
    if series.is_series() {
        let make = |text: &str, at: (f64, f64)| -> Result<(String, (f64, f64)), String> {
            let (gcode, code) = barcode::program(text, at, &b, &m)?;
            let width = barcode::width_modules(&code) as f64 * b.module_mm;
            Ok((gcode, (width, b.height_mm)))
        };
        let job = series_cli::SeriesJob {
            machine: &machine,
            zones: &settings.zones,
            overscan_mm: settings.verify.overscan_mm,
            journal: &settings.journal,
            max_minutes: b.max_minutes,
            config: config.as_deref(),
            read: &settings.read,
            what: "Code 128 barcode filled with lines",
        };
        return series_cli::run(args.first(), &data, &series, &job, &make);
    }
    let data = if series.has_stamp() {
        series.stamped(&data, &[])?
    } else {
        data
    };
    let out = args.first().ok_or("barcode needs an output file")?;
    if config
        .as_deref()
        .is_some_and(|c| same_file(Path::new(c), Path::new(out)))
    {
        return Err(format!(
            "{out}: the output would be written over the settings it is made from"
        ));
    }
    let (gcode, code) = barcode::program(&data, machine.origin, &b, &m)?;
    let gcode = machine.laser_mode.apply(&gcode, machine.overscan_mm)?.gcode;
    let head = header(&Header {
        generator: "phoenix-laser",
        version: env!("CARGO_PKG_VERSION"),
        source: None,
        tools: &format!(
            "laser, S 0-{}, Code 128 barcode filled with lines",
            machine.s_max
        ),
    });
    write_program(
        Path::new(out),
        &format!("{head}{gcode}"),
        &held_to(&machine, settings.verify.overscan_mm),
        &settings.zones,
        &settings.journal,
    )?;
    println!(
        "{} characters, set {}, {:.1} x {:.1} mm, at {} % and {} mm/min, written to {out}",
        data.len(),
        code.set(),
        barcode::width_modules(&code) as f64 * b.module_mm,
        b.height_mm,
        b.power_percent,
        b.speed_mm_min
    );
    Ok(())
}

/// What the person is told when a call to the server fails.
fn told(f: server::Failure) -> String {
    f.text
}

/// What is told when a job was not started: with a server that asks for an authorization, how to give it.
fn ask_authorization(conn: &server::Conn, why: String) -> String {
    match conn.asked_authorization() {
        Some(hash) => format!(
            "{why}. The server would run this job on the laser only with your authorization: check the program or the drawing, the material and the enclosure, then run the same command again with --authorize {hash}"
        ),
        None => why,
    }
}

/// `server`: the way to the EH3D server. The token comes from the settings file or from `PHOENIX_LASER_SERVER_TOKEN` and is never printed; a program is checked against the limits of the machine of
/// the settings before it is sent, and the stop is the emergency stop of the laser machine, which latches it.
fn server_job(mut args: Vec<String>) -> Result<(), String> {
    // a drawing is read with the options of a drawing command (the material, the power and the speed of its layers...); the other commands read the settings file only
    // `vector` as the value of an option (`--name vector`) is not the command
    let is_vector = args.iter().enumerate().any(|(i, a)| {
        a == "vector"
            && !(i > 0
                && matches!(
                    args[i - 1].as_str(),
                    "--name" | "--material" | "--machine" | "--address" | "--config"
                ))
    });
    let config_file = args
        .iter()
        .position(|a| a == "--config")
        .and_then(|i| args.get(i + 1))
        .cloned();
    let mut settings = if is_vector {
        drawing_settings(&mut args, LayerMode::Cut)?.0
    } else {
        let config = flag(&mut args, "--config")?;
        let mut settings = match &config {
            Some(path) => vconfig::load(Path::new(path))?,
            None => Settings::default(),
        };
        take_profile(&mut args, &mut settings, config.is_some())?;
        settings
    };
    // the token of the server comes from the keychain of the system (one still in the file is moved there), by server_token_keychain
    if let Some(path) = &config_file {
        let vault = eh3d_serverclient::program_vault();
        if let Some(w) = eh3d_phoenix_laser::server::resolve_token(
            &mut settings.server,
            Path::new(path),
            vault.as_deref(),
        ) {
            eprintln!("warning: {w}");
        }
    }
    if let Some(v) = flag(&mut args, "--address")? {
        let before = settings.server.server_address.trim().to_string();
        // the token of the settings belongs to the server of the settings: it is never sent to another
        if !before.is_empty() && before != v.trim() && !settings.server.server_token.is_empty() {
            settings.server.server_token.clear();
            eprintln!(
                "warning: the token of the settings belongs to {before} and is not sent to {}: give the token of that server in the variable {}",
                v.trim(),
                server::TOKEN_ENV
            );
        }
        settings.server.server_address = v.trim().to_string();
    }
    if let Some(v) = flag(&mut args, "--machine")? {
        settings.server.server_machine = v.trim().to_string();
    }
    settings.server.validate()?;
    let name = flag(&mut args, "--name")?;
    let follow = switch(&mut args, "--follow");
    let authorize = flag(&mut args, "--authorize")?;
    let fire_power = flag(&mut args, "--power-percent")?;
    let fire_seconds = flag(&mut args, "--seconds")?;
    let confirm_fire = switch(&mut args, "--confirm-fire");
    let adjust_speed = flag(&mut args, "--speed-percent")?;
    let confirm_raise = switch(&mut args, "--confirm-raise");
    // the filter of the list of material tests (`vector` has taken its own `--material` above, with the drawing)
    let material = flag(&mut args, "--material")?;
    if args.is_empty() {
        return Err(
            "server needs status, send, vector, test-fire, adjust, job, pause, resume, stop, release, material-tests or material-test-add (see help)".into(),
        );
    }
    let sub = args.remove(0);
    let words = match sub.as_str() {
        "status" | "release" | "test-fire" | "adjust" | "material-tests" => 0,
        "send" | "vector" | "job" | "pause" | "resume" | "stop" | "material-test-add" => 1,
        other => {
            return Err(format!(
                "{other}: not a server command (status, send, vector, test-fire, adjust, job, pause, resume, stop, release, material-tests, material-test-add)"
            ))
        }
    };
    if material.is_some() && sub != "material-tests" {
        return Err("--material is for material-tests and vector".into());
    }
    finish(&args, words)?;
    if args.len() < words {
        return Err(format!(
            "server {sub} needs {}",
            if sub == "send" {
                "a G-code program"
            } else if sub == "vector" {
                "a drawing (SVG or DXF)"
            } else if sub == "material-test-add" {
                "the JSON file of a material test"
            } else {
                "the id of a job"
            }
        ));
    }
    let sends = sub == "send" || sub == "vector";
    if ((follow || name.is_some()) && !sends)
        || (authorize.is_some() && !sends && sub != "test-fire")
    {
        return Err(
            "--follow and --name are for send and vector; --authorize is for them and test-fire"
                .into(),
        );
    }
    if (fire_seconds.is_some() || confirm_fire) && sub != "test-fire" {
        return Err("--seconds and --confirm-fire are for test-fire".into());
    }
    if fire_power.is_some() && sub != "test-fire" && sub != "adjust" {
        return Err("--power-percent is for test-fire and adjust".into());
    }
    if (adjust_speed.is_some() || confirm_raise) && sub != "adjust" {
        return Err("--speed-percent and --confirm-raise are for adjust".into());
    }
    let s = settings.server.clone();
    if !s.is_configured() {
        return Err("server_address is empty: give it in [server] of the settings file (--config) or with --address HOST:PORT".into());
    }
    if s.server_machine.is_empty() {
        return Err("server_machine is empty: give the id of the laser machine in [server] of the settings file or with --machine ID".into());
    }
    let client = server::Client::from_settings(&s, Lang::from_env())
        .ok_or("the address or the machine of the server cannot be used")?;
    if sub != "status" && !client.has_token() {
        return Err(format!(
            "server_token is empty: give it in [server] of the settings file or in the variable {}",
            server::TOKEN_ENV
        ));
    }
    if client.token_in_clear() {
        eprintln!(
            "note: the token travels in the clear over plain HTTP to {}: use it on a network you trust or through a tunnel",
            s.server_address
        );
    }
    let mut conn = client.connect();
    let latch_words = "the machine is latched by the emergency stop: an administrator has to release it (phoenix-laser server release)";
    match sub.as_str() {
        "status" => {
            let h = conn.health().map_err(told)?;
            println!(
                "server {}: {} {} ({})",
                s.server_address, h.name, h.version, h.status
            );
            if client.has_token() {
                let m = conn.machine().map_err(told)?;
                println!(
                    "machine {}: {}, {}{}",
                    s.server_machine,
                    m.state,
                    if m.latched {
                        latch_words
                    } else {
                        "not latched"
                    },
                    if m.beam_on { ", the beam is on" } else { "" }
                );
                println!(
                    "jobs: {}",
                    match m.to_controller {
                        Some(true) =>
                            "go to the real controller of the machine (sending can light the laser)",
                        Some(false) => "are simulated, nothing goes to a controller",
                        None => "the server does not say whether they are simulated",
                    }
                );
            } else {
                println!(
                    "no token: the machine is not asked (server_token in [server] or the variable {})",
                    server::TOKEN_ENV
                );
            }
        }
        "test-fire" => {
            let power = num(
                fire_power
                    .as_deref()
                    .ok_or("test-fire needs --power-percent P")?,
                "--power-percent",
            )?;
            let seconds = match &fire_seconds {
                Some(v) => num(v, "--seconds")?,
                None => 0.05,
            };
            server::check_test_fire(power, seconds, &settings)?;
            if !confirm_fire {
                return Err(format!(
                    "a test fire lights the laser at {power} % for {seconds} s: check that the enclosure is shut and the material is in place, then give --confirm-fire"
                ));
            }
            match conn.test_fire(power, seconds) {
                Ok(f) if f.fired => println!(
                    "fired {} % for {} s on {}",
                    f.power_pct, f.seconds, s.server_machine
                ),
                Ok(_) => {
                    return Err(format!(
                        "the server did not fire {power} % for {seconds} s on {}",
                        s.server_machine
                    ))
                }
                // jobs that go to a real controller: the pulse is a job of its own, started with an authorization
                Err(why) if why.wants_test_fire_job() => {
                    if let Some(hash) = &authorize {
                        conn.approve(hash);
                    }
                    let sent = conn.test_fire_job(power, seconds);
                    let job = sent.map_err(|why| ask_authorization(&conn, told(why)))?;
                    println!("job {} on {}: {}", job.id, s.server_machine, job.state);
                }
                Err(why) => return Err(told(why)),
            }
        }
        "adjust" => {
            let power = fire_power
                .as_deref()
                .map(|v| num(v, "--power-percent"))
                .transpose()?;
            let speed = adjust_speed
                .as_deref()
                .map(|v| num(v, "--speed-percent"))
                .transpose()?;
            server::check_adjust(power, speed, &settings)?;
            // a higher power or a slower head burns more: it is asked for twice, as the window does
            let burns_more = power.is_some_and(|p| p > 100.0) || speed.is_some_and(|s| s < 100.0);
            if burns_more && !confirm_raise {
                return Err("this raises the power over what the job was planned with or slows the head, and either burns more: check the material and the job, then give --confirm-raise".into());
            }
            let done = conn.adjust(power, speed, &settings).map_err(told)?;
            println!(
                "job {} on {}: power {} % and speed {} % of the plan (they were {} % and {} %), applied to {}",
                done.job,
                s.server_machine,
                done.power_pct,
                done.speed_pct,
                done.was_power_pct,
                done.was_speed_pct,
                done.applied_to
            );
        }
        "material-tests" => {
            let tests = conn.material_tests(material.as_deref()).map_err(told)?;
            if tests.is_empty() {
                println!("the server keeps no material test");
            }
            for line in tests {
                println!("{line}");
            }
        }
        "material-test-add" => {
            let path = &args[0];
            let meta = fs::metadata(path).map_err(|e| format!("{path}: {e}"))?;
            if meta.len() > server::MAX_MATERIAL_TEST_BYTES as u64 {
                return Err(format!(
                    "{path}: a material test is {} bytes at the most: it is not sent",
                    server::MAX_MATERIAL_TEST_BYTES
                ));
            }
            let body = pathlist::read_text(path).map_err(|e| format!("{path}: {e}"))?;
            let kept = conn.add_material_test(&body).map_err(told)?;
            println!("kept: {kept}");
        }
        "vector" => {
            let path = &args[0];
            let (_, drawing) = read_drawing(path, &settings)?;
            // what the reading left out or guessed is said before anything is sent
            for warning in &drawing.warnings {
                say_note(warning);
            }
            // the drawing is judged before the server is asked anything
            let (mut job, mut notes) = server::vector_job(&drawing, &settings)?;
            server::check_vector_before_send(&job, &settings)?;
            let machine = conn.machine().map_err(told)?;
            let bridges = machine.vector_bridges && server::asks_bridges(&job, &settings);
            let shape = machine.vector_shape && server::asks_shape(&job, &settings);
            if bridges || shape {
                (job, notes) = server::vector_job_with(&drawing, &settings, bridges, shape)?;
                // the job was made again with what this server takes: it is judged again
                server::check_vector_before_send(&job, &settings)?;
            }
            notes.extend(server::laser_mode_note(&job, &machine));
            for note in &notes {
                say_note(note);
            }
            let file_name = Path::new(path)
                .file_name()
                .map_or_else(|| path.clone(), |n| n.to_string_lossy().into_owned());
            let job_name: String = name.unwrap_or(file_name).chars().take(80).collect();
            if let Some(hash) = &authorize {
                conn.approve(hash);
            }
            let sent = conn.send_vector(&job_name, &job);
            let started = sent.map_err(|why| ask_authorization(&conn, told(why)))?;
            // the journal notes what went to the machine, here the drawing the job was made from
            let noted = pathlist::read_file(path)
                .map_err(|e| format!("{path}: {e}"))
                .and_then(|bytes| {
                    let what = format!("auto: sent as vector job {}", started.id);
                    eh3d_phoenix_laser::journal::auto_note(&settings.journal, path, &bytes, &what)
                });
            if let Err(e) = noted {
                eprintln!("note: the journal was not noted: {e}");
            }
            println!(
                "job {} on {}: {}, {} of {} lines ({} layers, {} paths, {} points)",
                started.id,
                s.server_machine,
                started.state,
                started.done,
                started.total,
                job.ops.len(),
                job.paths.len(),
                job.points()
            );
            if follow {
                follow_to_end(&mut conn, started, latch_words)?;
            }
        }
        "send" => {
            let path = &args[0];
            let meta = fs::metadata(path).map_err(|e| format!("{path}: {e}"))?;
            if meta.len() > server::MAX_SEND_BYTES as u64 {
                return Err(format!(
                    "{path}: the program is larger than {} bytes: it is not sent",
                    server::MAX_SEND_BYTES
                ));
            }
            let bytes = pathlist::read_file(path).map_err(|e| format!("{path}: {e}"))?;
            let gcode = String::from_utf8(bytes)
                .map_err(|_| format!("{path}: the program is not UTF-8 text: it is not sent"))?;
            server::check_before_send(&gcode, &settings)?;
            let file_name = Path::new(path)
                .file_name()
                .map_or_else(|| path.clone(), |n| n.to_string_lossy().into_owned());
            let job_name: String = name.unwrap_or(file_name).chars().take(80).collect();
            if let Some(hash) = &authorize {
                conn.approve(hash);
            }
            let sent = conn.send(&job_name, &gcode);
            let job = sent.map_err(|why| ask_authorization(&conn, told(why)))?;
            note_in_journal(&settings.journal, path, &gcode, "auto: sent");
            println!(
                "job {} on {}: {}, {} of {} lines",
                job.id, s.server_machine, job.state, job.done, job.total
            );
            if follow {
                follow_to_end(&mut conn, job, latch_words)?;
            }
        }
        "job" => {
            let j = conn.job(&args[0]).map_err(told)?;
            println!(
                "job {}: {}, {} of {} lines ({} %){}",
                j.id,
                j.state,
                j.done,
                j.total,
                j.percent(),
                if j.message.is_empty() {
                    String::new()
                } else {
                    format!(", {}", conn.job_words(&j.message))
                }
            );
        }
        "pause" | "resume" => {
            let order = if sub == "pause" {
                Order::Pause
            } else {
                Order::Resume
            };
            let j = conn.order(&args[0], order).map_err(told)?;
            println!("job {}: {}", j.id, j.state);
        }
        "stop" => {
            let j = conn.order(&args[0], Order::Stop).map_err(told)?;
            println!("job {}: {}", j.id, j.state);
            // an answer that cannot be read is not a stopped job
            if j.id != args[0] || !j.finished() {
                return Err(format!(
                    "it is NOT confirmed that job {} stopped: use the physical emergency stop",
                    args[0]
                ));
            }
            match conn.machine() {
                Ok(m) if m.latched => println!("{latch_words}"),
                Ok(_) => println!("the machine is not latched"),
                Err(e) => eprintln!("note: the state of the machine could not be read: {e}"),
            }
        }
        _ => {
            let was = conn.release().map_err(told)?;
            println!(
                "{}",
                if was {
                    "the latch of the emergency stop was released"
                } else {
                    "the machine was not latched"
                }
            );
        }
    }
    Ok(())
}

/// Follows a job of the server until it ends, saying how far it is; a job that does not end as `done` is an error that says why (the latch of an emergency stop when the machine is latched).
fn follow_to_end(
    conn: &mut server::Conn,
    mut job: server::JobInfo,
    latch_words: &str,
) -> Result<(), String> {
    let mut last = u64::MAX;
    while !job.finished() {
        std::thread::sleep(std::time::Duration::from_millis(server::POLL_MS));
        job = conn.job(&job.id).map_err(|e| {
            format!(
                "{}; job {} may still be running: stop it with 'phoenix-laser server stop {}'",
                told(e),
                job.id,
                job.id
            )
        })?;
        if job.percent() != last {
            last = job.percent();
            println!("job {}: {}, {} %", job.id, job.state, last);
        }
    }
    println!("job {}: {}", job.id, job.state);
    if job.state != "done" {
        let latched = conn.machine().map(|m| m.latched).unwrap_or(false);
        let detail = if latched {
            latch_words.to_string()
        } else {
            conn.job_words(&job.message)
        };
        return Err(format!(
            "the job ended as {}{}",
            job.state,
            if detail.is_empty() {
                String::new()
            } else {
                format!(": {detail}")
            }
        ));
    }
    Ok(())
}

/// `align`: where the positioning marks lie in a picture of the bed, or the picture a simulated camera would take of them.
fn align_job(mut args: Vec<String>) -> Result<(), String> {
    let config = flag(&mut args, "--config")?;
    let mut settings = match &config {
        Some(path) => vconfig::load(Path::new(path))?,
        None => Settings::default(),
    };
    take_profile(&mut args, &mut settings, config.is_some())?;
    let mut k = settings.marks;
    let mut origin = settings.machine.origin;
    let size = flag(&mut args, "--size")?.ok_or("align needs --size W,H")?;
    let size = list(&size, "--size")?;
    if size.len() != 2 {
        return Err("--size needs W,H".into());
    }
    let px_per_mm = num(
        &flag(&mut args, "--px-per-mm")?.ok_or("align needs --px-per-mm S")?,
        "--px-per-mm",
    )?;
    if let Some(v) = flag(&mut args, "--arm-mm")? {
        k.arm_mm = num(&v, "--arm-mm")?;
    }
    if let Some(v) = flag(&mut args, "--margin-mm")? {
        k.margin_mm = num(&v, "--margin-mm")?;
    }
    if let Some(v) = flag(&mut args, "--origin")? {
        let o = list(&v, "--origin")?;
        if o.len() != 2 {
            return Err("--origin needs X,Y".into());
        }
        origin = (o[0], o[1]);
    }
    let (on, off) = (
        switch(&mut args, "--centre-cross"),
        switch(&mut args, "--no-centre-cross"),
    );
    if on && off {
        return Err("--centre-cross and --no-centre-cross cannot be given together".into());
    }
    if on {
        k.centre_cross = true;
    } else if off {
        k.centre_cross = false;
    }
    let strokes = frame::marks_strokes((size[0], size[1]), origin, &k)?;
    if let Some(out) = flag(&mut args, "--simulate")? {
        let shift = match flag(&mut args, "--shift")? {
            Some(v) => {
                let s = list(&v, "--shift")?;
                if s.len() != 2 {
                    return Err("--shift needs DX,DY".into());
                }
                (s[0], s[1])
            }
            None => (0.0, 0.0),
        };
        let turn = match flag(&mut args, "--turn")? {
            Some(v) => num(&v, "--turn")?,
            None => 0.0,
        };
        // the picture covers the bed, or the marks and a margin of 10 mm when the bed is not known
        let (w_mm, h_mm) = settings.machine.bed_mm.unwrap_or((
            origin.0 + size[0] + k.margin_mm + 10.0,
            origin.1 + size[1] + k.margin_mm + 10.0,
        ));
        let (w_px, h_px) = match flag(&mut args, "--picture-px")? {
            Some(v) => {
                let p = list(&v, "--picture-px")?;
                if p.len() != 2 || p.iter().any(|x| x.fract() != 0.0 || *x < 1.0) {
                    return Err("--picture-px needs W,H in whole pixels".into());
                }
                (p[0] as usize, p[1] as usize)
            }
            None => (
                (w_mm * px_per_mm).ceil().max(1.0) as usize,
                (h_mm * px_per_mm).ceil().max(1.0) as usize,
            ),
        };
        finish(&args, 0)?;
        if config
            .as_deref()
            .is_some_and(|c| same_file(Path::new(c), Path::new(&out)))
        {
            return Err(format!(
                "{out}: the output would be written over the settings it is made from"
            ));
        }
        let mut cam = register::Camera::new(px_per_mm, w_px, h_px);
        cam.dx_mm = shift.0;
        cam.dy_mm = shift.1;
        cam.angle_deg = turn;
        let img = register::simulate(&strokes, &cam)?;
        outfile::write_bytes(Path::new(&out), &register::to_pgm(&img))?;
        println!(
            "wrote {out}: a simulated picture of {w_px} x {h_px} pixels, {px_per_mm} px/mm, the marks moved by {},{} mm and turned by {turn} degrees",
            shift.0, shift.1
        );
        return Ok(());
    }
    let mut search = register::Search::new(px_per_mm);
    if let Some(v) = flag(&mut args, "--threshold")? {
        let t = whole(&v, "--threshold")?;
        search.threshold = u8::try_from(t).map_err(|_| "--threshold is from 0 to 255")?;
    }
    if let Some(v) = flag(&mut args, "--max-shift-mm")? {
        search.max_shift_mm = num(&v, "--max-shift-mm")?;
    }
    if let Some(v) = flag(&mut args, "--max-angle-deg")? {
        search.max_angle_deg = num(&v, "--max-angle-deg")?;
    }
    finish(&args, 1)?;
    let path = args.first().ok_or("align needs a picture")?;
    let meta = fs::metadata(path).map_err(|e| format!("{path}: {e}"))?;
    if meta.len() > settings.read.limits.max_file_bytes as u64 {
        return Err(format!(
            "{path}: the file is larger than {} bytes (max_file_bytes)",
            settings.read.limits.max_file_bytes
        ));
    }
    let bytes = pathlist::read_file(path).map_err(|e| format!("{path}: {e}"))?;
    let img = eh3d_phoenix_laser::picfmt::from_any(&bytes, settings.read.limits.max_bitmap_pixels)
        .map_err(|e| format!("{path}: {e}"))?;
    let r = register::register(&img, &strokes, &search).map_err(|e| format!("{path}: {e}"))?;
    println!(
        "found {} marks: they lie {:+.2}, {:+.2} mm from where they should be and are turned {:+.2} degrees (off by {:.2} mm at the most from one piece)",
        r.found, r.dx_mm, r.dy_mm, r.angle_deg, r.residual_mm
    );
    println!(
        "to put the work on the marks use --origin {},{}",
        ((origin.0 + r.dx_mm) * 100.0).round() / 100.0,
        ((origin.1 + r.dy_mm) * 100.0).round() / 100.0
    );
    if r.angle_deg.abs() > 0.1 {
        println!("note: the material is turned; a shift alone does not put the work on the marks");
    }
    Ok(())
}

/// `qr`: some data burnt as a QR code, filling its dark modules.
fn qr_job(mut args: Vec<String>) -> Result<(), String> {
    let config = flag(&mut args, "--config")?;
    let mut settings = match &config {
        Some(path) => vconfig::load(Path::new(path))?,
        None => Settings::default(),
    };
    take_profile(&mut args, &mut settings, config.is_some())?;
    let mut machine = settings.machine;
    let mut q = settings.qr;
    let data = flag(&mut args, "--text")?.ok_or("qr needs --text DATA")?;
    let series = series_cli::SeriesArgs::take(&mut args)?;
    if let Some(v) = flag(&mut args, "--ecc")? {
        q.ecc = vconfig::QrEcc::from_word(&v)
            .ok_or_else(|| format!("--ecc is '{v}': it must be L, M, Q or H"))?;
    }
    if let Some(v) = flag(&mut args, "--module-mm")? {
        q.module_mm = num(&v, "--module-mm")?;
    }
    if let Some(v) = flag(&mut args, "--line-mm")? {
        q.line_mm = num(&v, "--line-mm")?;
    }
    if let Some(v) = flag(&mut args, "--power")? {
        q.power_percent = num(&v, "--power")?;
    }
    if let Some(v) = flag(&mut args, "--feed")? {
        q.speed_mm_min = num(&v, "--feed")?;
    }
    if let Some(v) = flag(&mut args, "--passes")? {
        q.passes = whole(&v, "--passes")?;
    }
    if let Some(v) = flag(&mut args, "--max-minutes")? {
        q.max_minutes = num(&v, "--max-minutes")?;
    }
    if let Some(v) = flag(&mut args, "--border-modules")? {
        q.border_modules = whole(&v, "--border-modules")?;
    }
    if let Some(v) = flag(&mut args, "--smax")? {
        machine.s_max = whole(&v, "--smax")?;
    }
    if let Some(v) = flag(&mut args, "--max-power")? {
        machine.max_power_percent = num(&v, "--max-power")?;
    }
    if let Some(v) = flag(&mut args, "--max-speed")? {
        machine.max_speed_mm_min = num(&v, "--max-speed")?;
    }
    if let Some(v) = flag(&mut args, "--origin")? {
        let o = list(&v, "--origin")?;
        if o.len() != 2 {
            return Err("--origin needs X,Y".into());
        }
        machine.origin = (o[0], o[1]);
    }
    if let Some(v) = flag(&mut args, "--bed")? {
        let b = list(&v, "--bed")?;
        if b.len() != 2 {
            return Err("--bed needs X,Y".into());
        }
        machine.bed_mm = Some((b[0], b[1]));
    }
    if let Some(v) = flag(&mut args, "--overscan-mm")? {
        q.overscan_mm = num(&v, "--overscan-mm")?;
    }
    mirror_flags(&mut args, &mut q.mirror)?;
    let (invert, plain) = (
        switch(&mut args, "--invert"),
        switch(&mut args, "--no-invert"),
    );
    if invert && plain {
        return Err("--invert and --no-invert cannot be given together".into());
    }
    if invert {
        q.invert = true;
    } else if plain {
        q.invert = false;
    }
    let show = switch(&mut args, "--print");
    finish(&args, 1)?;
    let m = qr::Machine {
        s_max: machine.s_max,
        max_power_percent: machine.max_power_percent,
        max_speed_mm_min: machine.max_speed_mm_min,
        bed_mm: machine.bed_mm,
    };
    if series.is_series() {
        let make = |text: &str, at: (f64, f64)| -> Result<(String, (f64, f64)), String> {
            let (gcode, sym) = qr::program(text, at, &q, &m)?;
            let side = qr::side_modules(&sym, &q) as f64 * q.module_mm;
            Ok((gcode, (side, side)))
        };
        let job = series_cli::SeriesJob {
            machine: &machine,
            zones: &settings.zones,
            overscan_mm: settings.verify.overscan_mm,
            journal: &settings.journal,
            max_minutes: q.max_minutes,
            config: config.as_deref(),
            read: &settings.read,
            what: "QR code filled with lines",
        };
        return series_cli::run(args.first(), &data, &series, &job, &make);
    }
    let data = if series.has_stamp() {
        series.stamped(&data, &[])?
    } else {
        data
    };
    let out = args.first().ok_or("qr needs an output file")?;
    if config
        .as_deref()
        .is_some_and(|c| same_file(Path::new(c), Path::new(out)))
    {
        return Err(format!(
            "{out}: the output would be written over the settings it is made from"
        ));
    }
    let (gcode, sym) = qr::program(&data, machine.origin, &q, &m)?;
    let gcode = machine.laser_mode.apply(&gcode, machine.overscan_mm)?.gcode;
    let head = header(&Header {
        generator: "phoenix-laser",
        version: env!("CARGO_PKG_VERSION"),
        source: None,
        tools: &format!("laser, S 0-{}, QR code filled with lines", machine.s_max),
    });
    write_program(
        Path::new(out),
        &format!("{head}{gcode}"),
        &held_to(&machine, settings.verify.overscan_mm),
        &settings.zones,
        &settings.journal,
    )?;
    println!(
        "{} bytes, version {} ({} x {} modules, level {}), {:.1} x {:.1} mm, at {} % and {} mm/min, written to {out}",
        data.len(),
        sym.version,
        sym.size,
        sym.size,
        sym.ecc.word(),
        qr::side_modules(&sym, &q) as f64 * q.module_mm,
        qr::side_modules(&sym, &q) as f64 * q.module_mm,
        q.power_percent,
        q.speed_mm_min
    );
    if show {
        print!("{}", sym.to_text());
    }
    Ok(())
}

/// `calibrate`: the grid of squares of power against feed, from lists or spread around what a material of the library says, with the figures of each column and row burnt next to it when
/// they are asked for.
/// `matrix`: the power-against-speed matrix as a project that another program can open: one layer for each pair, named after it.
fn matrix_job(mut args: Vec<String>) -> Result<(), String> {
    let config = flag(&mut args, "--config")?;
    let mut settings = match &config {
        Some(path) => vconfig::load(Path::new(path))?,
        None => Settings::default(),
    };
    take_profile(&mut args, &mut settings, config.is_some())?;
    let mut machine = settings.machine;
    if let Some(v) = flag(&mut args, "--max-power")? {
        machine.max_power_percent = num(&v, "--max-power")?;
    }
    if let Some(v) = flag(&mut args, "--max-speed")? {
        machine.max_speed_mm_min = num(&v, "--max-speed")?;
    }
    safety::validate_max(machine.max_power_percent)?;
    let powers = series(
        &flag(&mut args, "--powers")?.ok_or("--powers is needed")?,
        "--powers",
    )?;
    let feeds = series(
        &flag(&mut args, "--feeds")?.ok_or("--feeds is needed")?,
        "--feeds",
    )?;
    let square = flag(&mut args, "--square-mm")?
        .map(|v| num(&v, "--square-mm"))
        .transpose()?
        .unwrap_or(8.0);
    let gap = flag(&mut args, "--gap-mm")?
        .map(|v| num(&v, "--gap-mm"))
        .transpose()?
        .unwrap_or(3.0);
    let outline = switch(&mut args, "--outline");
    finish(&args, 1)?;
    let out = args.first().ok_or("matrix needs an output file")?;
    project_name_check(out)?;
    if config
        .as_deref()
        .is_some_and(|c| same_file(Path::new(c), Path::new(out)))
    {
        return Err(format!(
            "{out}: the output would be written over the settings it is made from"
        ));
    }
    // the project is cut by another program, which does not know the limits of this machine: they are held here
    for &p in &powers {
        safety::check_power("a power of --powers", p, machine.max_power_percent)?;
    }
    for &f in &feeds {
        safety::check_speed("a feed of --feeds", f, machine.max_speed_mm_min)?;
    }
    let text = testfiles::matrix_project(&powers, &feeds, square, gap, !outline)?;
    outfile::write_text(Path::new(out), &text)?;
    println!(
        "{} powers x {} feeds = {} layers written; the power and the speed of each square are those of its layer; they are within the limits given here, but the program that cuts the project does not know them",
        powers.len(),
        feeds.len(),
        powers.len() * feeds.len()
    );
    Ok(())
}

/// `presets`: reads a book of presets and says what it holds (the presets, the layers they are given to and the warning of every one that was not tried), in a language.
fn presets_job(mut args: Vec<String>) -> Result<(), String> {
    let lang = match flag(&mut args, "--lang")? {
        Some(code) => Lang::from_code(&code).ok_or_else(|| {
            format!("--lang '{code}' is not one of en, es, de, fr, it, ja, zh or pt")
        })?,
        None => Lang::from_env(),
    };
    finish(&args, 1)?;
    let path = args.first().ok_or("presets needs a book")?;
    let meta = fs::metadata(path).map_err(|e| format!("{path}: {e}"))?;
    if meta.len() > 1 << 20 {
        return Err(format!("{path}: the book is larger than 1 MiB"));
    }
    let text = pathlist::read_text(path).map_err(|e| format!("{path}: {e}"))?;
    let book =
        eh3d_phoenix_laser::presets::Book::from_text(&text).map_err(|e| format!("{path}: {e}"))?;
    println!(
        "{} preset(s), {} binding(s)",
        book.presets.len(),
        book.bindings.len()
    );
    for p in &book.presets {
        println!(
            "{}: {}{} {} at {} % and {} mm/min, {} pass(es){}",
            p.name,
            p.material,
            p.thickness_mm.map_or(String::new(), |t| format!(" {t} mm")),
            match p.what {
                eh3d_phoenix_laser::commonmat::What::Cut => "cut",
                eh3d_phoenix_laser::commonmat::What::Engrave => "engrave",
            },
            p.power_percent,
            p.speed_mm_min,
            p.passes,
            if p.alternative {
                " (second figure)"
            } else {
                ""
            }
        );
    }
    for line in book.describe(lang) {
        println!("{line}");
    }
    Ok(())
}

/// `ytest`: the project that shows which way the y axis of a project points.
fn ytest_job(args: Vec<String>) -> Result<(), String> {
    finish(&args, 1)?;
    let out = args.first().ok_or("ytest needs an output file")?;
    project_name_check(out)?;
    outfile::write_text(Path::new(out), &testfiles::y_axis_project())?;
    println!("written: open it in the program that made the projects you have, see where the arrow points (toward the larger y of the file), and set lbrn2_flip_y of [read] to match; nothing here says which is right");
    Ok(())
}

/// The output of a project writer ends in `.lbrn2`.
fn project_name_check(out: &str) -> Result<(), String> {
    if Path::new(out)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("lbrn2"))
    {
        Ok(())
    } else {
        Err(format!(
            "{out}: the project is written with the extension .lbrn2"
        ))
    }
}

fn calibrate_job(mut args: Vec<String>) -> Result<(), String> {
    let material = take_material(&mut args)?;
    let powers_arg = flag(&mut args, "--powers")?;
    let feeds_arg = flag(&mut args, "--feeds")?;
    let steps_arg = flag(&mut args, "--steps")?;
    let spread_arg = flag(&mut args, "--spread")?;
    let label_mm_arg = flag(&mut args, "--label-mm")?;
    let (labels_on, labels_off) = (
        switch(&mut args, "--labels"),
        switch(&mut args, "--no-labels"),
    );
    if labels_on && labels_off {
        return Err("--labels and --no-labels cannot be given together".into());
    }
    let limits = machine_limits(&mut args)?;
    let (max_power, max_speed, config) =
        (limits.max_power, limits.max_speed, limits.config.clone());
    // the ladder of a material is held below the ceiling of the material as well
    let (max_power, max_speed) = match &material {
        Some((m, _)) => (
            max_power.min(m.max_power.unwrap_or(max_power)),
            max_speed.min(m.max_speed.unwrap_or(max_speed)),
        ),
        None => (max_power, max_speed),
    };
    let mut c = limits.calibrate;
    if let Some(v) = &steps_arg {
        c.steps = whole(v, "--steps")?;
    }
    if let Some(v) = &spread_arg {
        c.spread_percent = num(v, "--spread")?;
    }
    if let Some(v) = &label_mm_arg {
        c.label_mm = num(v, "--label-mm")?;
    }
    // the figures come by default with a material, and with nothing else unless they are asked for
    c.labels = labels_on || (c.labels && material.is_some() && !labels_off);
    c.validate()?;
    let mut g = Grid::default();
    if let Some(s_max) = limits.s_max {
        g.s_max = s_max;
    }
    if let Some(v) = flag(&mut args, "--smax")? {
        g.s_max = whole(&v, "--smax")?;
    }
    // the powers and the feeds: the lists that were given, or a ladder around what the material says
    let mut spread_used = false;
    let mut mid: (Option<f64>, Option<f64>) = (None, None);
    let powers = match (&powers_arg, &material) {
        (Some(v), _) => series(v, "--powers")?,
        (None, Some((m, _))) => {
            let centre = m
                .power
                .ok_or_else(|| format!("the material {} has no power: give --powers", m.name))?;
            safety::check_power("the power of the material", centre, max_power)?;
            spread_used = true;
            mid.0 = Some(centre);
            ladder(
                centre,
                c.steps as usize,
                c.spread_percent,
                1,
                c.min_power_percent.min(max_power),
                max_power,
            )?
        }
        (None, None) => {
            return Err(
                "--powers is needed (or --material, to spread them around its power)".into(),
            )
        }
    };
    let feeds = match (&feeds_arg, &material) {
        (Some(v), _) => series(v, "--feeds")?,
        (None, Some((m, _))) => {
            let centre = m
                .speed
                .ok_or_else(|| format!("the material {} has no speed: give --feeds", m.name))?;
            safety::check_speed("the speed of the material", centre, max_speed)?;
            spread_used = true;
            mid.1 = Some(centre);
            ladder(
                centre,
                c.steps as usize,
                c.spread_percent,
                0,
                c.min_feed_mm_min.min(max_speed),
                max_speed,
            )?
        }
        (None, None) => {
            return Err("--feeds is needed (or --material, to spread them around its speed)".into())
        }
    };
    finish(&args, 1)?;
    let out = args.first().ok_or("calibrate needs an output file")?;
    if (steps_arg.is_some() || spread_arg.is_some()) && !spread_used {
        return Err("--steps and --spread need --material: they spread the powers and the feeds around what it says".into());
    }
    if powers_arg.is_some() {
        for p in &powers {
            safety::check_power("a power of --powers", *p, max_power)?;
        }
    }
    if feeds_arg.is_some() {
        for f in &feeds {
            safety::check_speed("a speed of --feeds", *f, max_speed)?;
        }
    }
    let inputs = config.iter().chain(material.iter().map(|(_, f)| f));
    for input in inputs {
        if same_file(Path::new(input), Path::new(out)) {
            return Err(format!(
                "{out}: the output would be written over the file it is made from"
            ));
        }
    }
    let program = if c.labels {
        // the figures are burnt with what the material says, or with the middle of the lists
        let labels = Labels {
            height_mm: c.label_mm,
            power_percent: mid.0.unwrap_or(powers[powers.len() / 2]),
            feed_mm_min: mid.1.unwrap_or(feeds[feeds.len() / 2]),
        };
        safety::check_power("the power of the figures", labels.power_percent, max_power)?;
        safety::check_speed("the speed of the figures", labels.feed_mm_min, max_speed)?;
        labelled_grid(&powers, &feeds, &g, &labels)?
    } else {
        grid(&powers, &feeds, &g)?
    };
    let program = limits.laser_mode.apply(&program, limits.run_up_mm)?.gcode;
    let head = header(&Header {
        generator: "phoenix-laser",
        version: env!("CARGO_PKG_VERSION"),
        source: None,
        tools: &format!(
            "laser, S 0-{}, grid of power against feed{}",
            g.s_max,
            if c.labels { " with figures" } else { "" }
        ),
    });
    write_program(
        Path::new(out),
        &format!("{head}{program}"),
        &gate::limits(
            g.s_max,
            max_power,
            max_speed,
            limits.bed_mm,
            limits.overscan_mm,
        ),
        &limits.zones,
        &limits.journal,
    )?;
    println!("{} squares written to {out}", powers.len() * feeds.len());
    if let Some((m, _)) = &material {
        let join = |v: &[f64]| {
            v.iter()
                .map(|x| format!("{x}"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        if spread_used {
            println!(
                "material {}: powers {} %, feeds {} mm/min",
                m.name,
                join(&powers),
                join(&feeds)
            );
        }
    }
    Ok(())
}

/// The folders of `[paths]` in the settings file that `--config` names keep every file the command reads or writes from here on to them; with no `--config`, or no `[paths]`, nothing is kept.
fn bind_paths(args: &[String]) -> Result<(), String> {
    let Some(file) = args
        .iter()
        .position(|a| a == "--config")
        .and_then(|at| args.get(at + 1))
    else {
        return Ok(());
    };
    let s = vconfig::load(Path::new(file))?;
    eh3d_phoenix_laser::pathlist::set(&s.paths.allowed)
}

/// The commands that write a file of output: they take `--replace`.
const WRITES_AN_OUTPUT: [&str; 27] = [
    "engrave",
    "cut",
    "vector",
    "trace",
    "split",
    "calibrate",
    "matrix",
    "ytest",
    "text",
    "qr",
    "barcode",
    "marks",
    "align",
    "camera",
    "convert",
    "outline",
    "repeat",
    "nest",
    "post",
    "rotary",
    "grbl",
    "preview",
    "focus",
    "frame",
    "scantest",
    "interval",
    "kerf",
];

fn run(mut args: Vec<String>) -> Result<(), String> {
    if args.is_empty() || matches!(args[0].as_str(), "help" | "--help" | "-h") {
        println!("{HELP}");
        return Ok(());
    }
    bind_paths(&args)?;
    let cmd = args.remove(0);
    if cmd == "gui" {
        // the window takes one picture at most
        if args.iter().any(|a| a == "--help" || a == "-h") {
            println!("{HELP}");
            return Ok(());
        }
        if let Some(extra) = args
            .iter()
            .find(|a| a.starts_with('-'))
            .or_else(|| args.get(1))
        {
            return Err(format!("{extra}: unexpected argument (see help)"));
        }
        // a build with the window never gets here (main opens it): this one is only a command line
        return Err("this build has no window: build it with --features gui".into());
    }
    // `record` has a --replace of its own, and the window asks on its own
    if WRITES_AN_OUTPUT.contains(&cmd.as_str()) {
        outfile::set_replace(switch(&mut args, "--replace"));
    }
    match cmd.as_str() {
        "engrave" => {
            let width_given = flag(&mut args, "--width-mm")?
                .map(|v| num(&v, "--width-mm"))
                .transpose()?;
            let picture_no = flag(&mut args, "--picture")?
                .map(|v| whole(&v, "--picture"))
                .transpose()?
                .unwrap_or(1);
            let limits = machine_limits(&mut args)?;
            let (max_power, config) = (limits.max_power, limits.config.clone());
            let material = take_material(&mut args)?;
            let mut p = Params::default();
            if let Some(s_max) = limits.s_max {
                p.s_max = s_max;
            }
            // the material goes under the options of the command line
            let mut tone_base = limits.tone;
            if let Some((m, _)) = &material {
                m.apply_to_engraving(&mut p);
                m.apply_to_tone(&mut tone_base);
            }
            if let Some(v) = flag(&mut args, "--dot-mm")? {
                p.pixel_mm = num(&v, "--dot-mm")?;
            }
            let (mut feed_given, mut power_given) = (false, false);
            if let Some(v) = flag(&mut args, "--feed")? {
                p.feed_mm_min = num(&v, "--feed")?;
                feed_given = true;
            }
            if let Some(v) = flag(&mut args, "--power")? {
                p.power_percent = num(&v, "--power")?;
                power_given = true;
            }
            if let Some(v) = flag(&mut args, "--smax")? {
                p.s_max = whole(&v, "--smax")?;
            }
            // the ceiling of the material holds over the options of the command line too
            if let Some((m, _)) = &material {
                m.check_limits(Some(p.power_percent), Some(p.feed_mm_min))?;
            }
            if let Some(v) = flag(&mut args, "--origin")? {
                let o = list(&v, "--origin")?;
                if o.len() != 2 {
                    return Err("--origin needs X,Y".into());
                }
                p.origin = (o[0], o[1]);
            }
            let accel = flag(&mut args, "--accel")?
                .map(|v| num(&v, "--accel"))
                .transpose()?
                .unwrap_or(1000.0);
            match flag(&mut args, "--overscan")?.as_deref() {
                Some("auto") => p.overscan_mm = overscan_for(p.feed_mm_min, accel)?,
                Some(v) => p.overscan_mm = num(v, "--overscan")?,
                None => {}
            }
            let material_threshold = material
                .as_ref()
                .and_then(|(m, _)| m.threshold)
                .map_or(128.0, f64::from);
            let threshold_word = flag(&mut args, "--threshold")?;
            let threshold_given = threshold_word.is_some();
            let threshold = threshold_word
                .map(|v| num(&v, "--threshold"))
                .transpose()?
                .unwrap_or(material_threshold);
            if !(0.0..=255.0).contains(&threshold) {
                return Err("--threshold is from 0 to 255".into());
            }
            let threshold = threshold as u8;
            // how the lines are burnt: the settings file, then the command line
            let mut raster = limits.raster;
            let gray_flag = switch(&mut args, "--grayscale");
            if gray_flag && (args.iter().any(|a| a == "--dither") || threshold_given) {
                return Err("--grayscale has no dots to make: it cannot be given with --dither or --threshold".into());
            }
            // a dither asked for on the command line wins over `grayscale = on` of the file
            raster.grayscale =
                gray_flag || (raster.grayscale && !args.iter().any(|a| a == "--dither"));
            if let Some(v) = flag(&mut args, "--min-power")? {
                if !raster.grayscale {
                    return Err("--min-power does nothing without --grayscale".into());
                }
                raster.min_power_percent = num(&v, "--min-power")?;
            }
            raster.one_way = switch(&mut args, "--one-way") || raster.one_way;
            if let Some(v) = flag(&mut args, "--scan-offset")? {
                raster.scan_offset_mm = num(&v, "--scan-offset")?;
            }
            if let Some(v) = flag(&mut args, "--dot-correction")? {
                raster.dot_correction_mm = num(&v, "--dot-correction")?;
            }
            raster.validate()?;
            let word_given = flag(&mut args, "--dither")?
                .or_else(|| material.as_ref().and_then(|(m, _)| m.dither.clone()));
            let word = word_given.clone().unwrap_or_else(|| "fs".to_string());
            let mut method = Method::from_word(&word, threshold).ok_or_else(|| {
                format!("--dither '{word}' is not fs, atkinson, threshold, bayer, jarvis, stucki, sierra, burkes, halftone or newsprint")
            })?;
            let mut tone = take_tone(&mut args, tone_base)?;
            // a share of each edge of the picture that is cut away before anything else is done to it, in percent: left, top, right, bottom
            let crop = match flag(&mut args, "--crop")? {
                Some(v) => {
                    let c = list(&v, "--crop")?;
                    if c.len() != 4 {
                        return Err(
                            "--crop needs LEFT,TOP,RIGHT,BOTTOM, each a percent from 0 to 90"
                                .into(),
                        );
                    }
                    Some((c[0], c[1], c[2], c[3]))
                }
                None => None,
            };
            // the picture as it has to lie on the bed, and the height it may have
            let orientation = match (
                flag(&mut args, "--turn")?.as_deref(),
                flag(&mut args, "--flip")?.as_deref(),
            ) {
                (None, None) => 1,
                (Some("90"), None) => 8,
                (Some("180"), None) => 3,
                (Some("270"), None) => 6,
                (None, Some("horizontal")) => 2,
                (None, Some("vertical")) => 4,
                (Some(_), Some(_)) => {
                    return Err("--turn and --flip cannot be given together".into())
                }
                (Some(v), _) => return Err(format!("--turn is '{v}': it must be 90, 180 or 270")),
                (_, Some(v)) => {
                    return Err(format!(
                        "--flip is '{v}': it must be horizontal or vertical"
                    ))
                }
            };
            let height_given = flag(&mut args, "--height-mm")?
                .map(|v| num(&v, "--height-mm"))
                .transpose()?;
            if height_given.is_some_and(|h| !(h > 0.0 && h <= 2000.0)) {
                return Err("--height-mm must be from 0 to 2000".into());
            }
            let dry_run = switch(&mut args, "--dry-run");
            let needed = if dry_run { 1 } else { 2 };
            if args.len() < needed {
                return Err(if dry_run {
                    "engrave needs an image".into()
                } else {
                    "engrave needs an image and an output file".into()
                });
            }
            finish(&args, 2)?;
            if !dry_run && same_file(Path::new(&args[0]), Path::new(&args[1])) {
                return Err(format!(
                    "{}: the output would be written over the image it is made from",
                    args[1]
                ));
            }
            let bytes = pathlist::read_file(&args[0]).map_err(|e| format!("{}: {e}", args[0]))?;
            let is_project = Path::new(&args[0])
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("lbrn2") || e.eq_ignore_ascii_case("lbrn"));
            // the picture of an LBRN2 project: its grey levels, the size the project gives it and the layer that holds it
            let (img, project_size) = if is_project {
                let project =
                    read_project(&bytes, &limits.read).map_err(|e| format!("{}: {e}", args[0]))?;
                for note in &project.drawing.warnings {
                    say_note(note);
                }
                let n = usize::try_from(picture_no).unwrap_or(0);
                let Some(pic) = n.checked_sub(1).and_then(|i| project.pictures.get(i)) else {
                    return Err(format!(
                        "{}: the project has {} picture(s) that can be engraved and --picture {picture_no} is not one of them",
                        args[0],
                        project.pictures.len()
                    ));
                };
                // the values of the layer of the picture are hints: the command line wins, and the limits still hold over them
                if let Some(cut) = project.cut_settings.iter().find(|c| c.label() == pic.layer) {
                    let hint = cut.hint();
                    if !power_given {
                        p.power_percent = hint.power_percent;
                    }
                    if !feed_given {
                        p.feed_mm_min = hint.speed_mm_min;
                    }
                    eprintln!(
                        "note: the power and the speed of the layer {} of the project are used when the command line gives none ({} %, {} mm/min): check them for this machine",
                        pic.layer, p.power_percent, p.feed_mm_min
                    );
                    if let Some((m, _)) = &material {
                        m.check_limits(Some(p.power_percent), Some(p.feed_mm_min))?;
                    }
                }
                // the gamma, the contrast and the brightness of the picture, when the command line and the material leave the tone as the settings file has it
                if tone == tone_base && !pic.tone.is_identity() {
                    tone = pic.tone;
                    eprintln!(
                        "note: the gamma, the contrast and the brightness of the picture of the project are used, as the command line gives none: check them for this machine"
                    );
                }
                // the dither of the layer of the picture, when neither the command line nor the material names one
                if word_given.is_none() {
                    if let Some(w) = project
                        .cut_settings
                        .iter()
                        .find(|c| c.label() == pic.layer)
                        .and_then(|c| c.text_value("ditherMode"))
                    {
                        match Method::from_word(w, threshold) {
                            Some(m) => {
                                method = m;
                                eprintln!("note: the dither of the layer of the picture ({w}) is used, as neither the command line nor the material names one");
                            }
                            None => eprintln!(
                                "note: the dither of the layer of the picture is '{w}', which this program does not have: the default is used"
                            ),
                        }
                    }
                }
                (pic.gray.clone(), Some((pic.width_mm, pic.height_mm)))
            } else {
                (
                    eh3d_phoenix_laser::picfmt::from_any(
                        &bytes,
                        limits.read.limits.max_bitmap_pixels,
                    )?,
                    None,
                )
            };
            let (img, project_size) = match crop {
                Some((l, t, r, b)) => {
                    let cropped = eh3d_phoenix_laser::picfmt::crop_percent(&img, l, t, r, b)?;
                    // the size the project gives is the one of the whole picture: what is left of it is the share that is not cut away
                    let scale = |s: (f64, f64)| {
                        (
                            s.0 * cropped.w as f64 / img.w as f64,
                            s.1 * cropped.h as f64 / img.h as f64,
                        )
                    };
                    let size = project_size.map(scale);
                    (cropped, size)
                }
                None => (img, project_size),
            };
            let img = eh3d_phoenix_laser::picfmt::upright(img, orientation)?;
            // a quarter turn changes the sides of the size that a project gives too
            let project_size = project_size.map(|(w, h)| {
                if matches!(orientation, 6 | 8) {
                    (h, w)
                } else {
                    (w, h)
                }
            });
            let aspect = project_size.map_or(img.h as f64 / img.w as f64, |s| s.1 / s.0);
            // --height-mm alone gives the width; with --width-mm too, the picture is made to fit in the two without being stretched
            let width = match (width_given, height_given.map(|h| h / aspect)) {
                (Some(w), Some(by_height)) => w.min(by_height),
                (w, by_height) => w
                    .or(by_height)
                    .or(project_size.map(|s| s.0))
                    .ok_or("--width-mm is needed (or --height-mm)")?,
            };
            if !(width.is_finite() && width > 0.0 && width <= 2000.0) {
                return Err("--width-mm must be from 0 to 2000".into());
            }
            p.validate()?;
            safety::check_power("--power", p.power_percent, max_power)?;
            safety::check_speed("--feed", p.feed_mm_min, limits.max_speed)?;
            if !dry_run
                && config
                    .iter()
                    .chain(material.iter().map(|(_, f)| f))
                    .any(|c| same_file(Path::new(c), Path::new(&args[1])))
            {
                return Err(format!(
                    "{}: the output would be written over the settings it is made from",
                    args[1]
                ));
            }
            let w = (width / p.pixel_mm).round().max(1.0) as usize;
            let h = ((w as f64) * aspect).round().max(1.0) as usize;
            let shaded = tone.apply(&img.resize(w, h)?)?;
            let cells = if raster.grayscale {
                Cells::grayscale(&shaded, &p, raster.min_power_percent)?
            } else {
                Cells::of_dots(&dither(&shaded, method), &p)
            };
            let mut e = engrave_cells(&cells, &p, &raster.sweep())?;
            // the run-up of a picture is its overscan
            let written = limits.laser_mode.apply(&e.gcode, p.overscan_mm)?;
            e.gcode = written.gcode;
            e.seconds += written.extra_seconds;
            // a dry run works the engraving out and counts it, and writes nothing
            if dry_run {
                print!("dry run, nothing written: ");
            } else {
                // the standard header: the generator, the units, the picture it was made from with its hash, and the laser
                let name = std::path::Path::new(&args[0])
                    .file_name()
                    .map_or(args[0].clone(), |n| n.to_string_lossy().into_owned());
                let tools = if raster.grayscale {
                    format!(
                        "laser, S 0-{} (grayscale {} to {} %)",
                        p.s_max, raster.min_power_percent, p.power_percent
                    )
                } else {
                    format!("laser, S 0-{} ({} %)", p.s_max, p.power_percent)
                };
                let head = header(&Header {
                    generator: "phoenix-laser",
                    version: env!("CARGO_PKG_VERSION"),
                    source: Some((&name, sha256_hex(&bytes))),
                    tools: &tools,
                });
                write_program(
                    Path::new(&args[1]),
                    &format!("{head}{}", e.gcode),
                    &gate::limits(
                        p.s_max,
                        max_power,
                        limits.max_speed,
                        limits.bed_mm,
                        limits.overscan_mm,
                    ),
                    &limits.zones,
                    &limits.journal,
                )?;
            }
            println!("{} x {} dots ({:.1} x {:.1} mm), {} lines, {} runs, {:.0} mm burned, about {:.0} s", cells.w, cells.h, cells.w as f64 * p.pixel_mm, cells.h as f64 * p.pixel_mm, e.rows, e.runs, e.burn_mm, e.seconds);
            Ok(())
        }
        "calibrate" => calibrate_job(args),
        "matrix" => matrix_job(args),
        "presets" => presets_job(args),
        "ytest" => ytest_job(args),
        "text" => text_job(args),
        "qr" => qr_job(args),
        "barcode" => barcode_job(args),
        "marks" => marks_job(args),
        "align" => align_job(args),
        "camera" => camcli::camera_job(args),
        "server" => server_job(args),
        "cut" => drawing_job(args, LayerMode::Cut),
        "vector" => drawing_job(args, LayerMode::Engrave),
        "layers" => layers_job(args),
        "objects" => objects_job(args),
        "convert" => convert_job(args),
        "outline" => outline_job(args),
        "repeat" => repeat_job(args),
        "nest" => nest_job(args),
        "post" => post_job(args),
        "rotary" => rotary_job(args),
        "grbl" => grbl_job(args),
        "journal" => testcli::journal_job(args),
        "split" => split_job(args),
        "settings" => {
            let json = switch(&mut args, "--json");
            finish(&args, 0)?;
            print!(
                "{}",
                if json {
                    contract::json()
                } else {
                    contract::text()
                }
            );
            Ok(())
        }
        "report" => report_job(args),
        "controller" => testcli::controller_job(args),
        "explain" => testcli::explain_job(args),
        "checklist" => testcli::checklist_job(args),
        "record" => testcli::record_job(args),
        "merge" => testcli::merge_job(args),
        "interval" => testcli::interval_job(args),
        "scantest" => testcli::scan_test_job(args),
        "kerf" => testcli::kerf_job(args),
        "trace" => trace_job(args),
        "focus" => {
            let config = flag(&mut args, "--config")?;
            let mut settings = Settings::default();
            if let Some(path) = &config {
                settings = vconfig::load(Path::new(path))?;
            }
            take_profile(&mut args, &mut settings, config.is_some())?;
            let mut machine = settings.machine;
            let mut f = settings.focus;
            if let Some(v) = flag(&mut args, "--max-power")? {
                machine.max_power_percent = num(&v, "--max-power")?;
            }
            if let Some(v) = flag(&mut args, "--max-speed")? {
                machine.max_speed_mm_min = num(&v, "--max-speed")?;
            }
            if let Some(v) = flag(&mut args, "--smax")? {
                machine.s_max = whole(&v, "--smax")?;
            }
            if let Some(v) = flag(&mut args, "--z-step")? {
                f.z_step_mm = num(&v, "--z-step")?;
            }
            if let Some(v) = flag(&mut args, "--z-start")? {
                f.z_start_mm = num(&v, "--z-start")?;
            }
            if let Some(v) = flag(&mut args, "--steps")? {
                f.steps = whole(&v, "--steps")?;
            }
            if let Some(v) = flag(&mut args, "--length")? {
                f.length_mm = num(&v, "--length")?;
            }
            if let Some(v) = flag(&mut args, "--spacing")? {
                f.spacing_mm = num(&v, "--spacing")?;
            }
            if let Some(v) = flag(&mut args, "--feed")? {
                f.feed_mm_min = num(&v, "--feed")?;
            }
            let powers = flag(&mut args, "--powers")?;
            if let Some(v) = flag(&mut args, "--power")? {
                if powers.is_some() {
                    return Err("--power and --powers cannot be given together".into());
                }
                f.power_percent = num(&v, "--power")?;
            }
            let powers = powers.map(|v| series(&v, "--powers")).transpose()?;
            finish(&args, 1)?;
            let out = args.first().ok_or("focus needs an output file")?;
            safety::validate_max(machine.max_power_percent)?;
            safety::check_speed(
                "the speed of the focus test",
                f.feed_mm_min,
                machine.max_speed_mm_min,
            )?;
            let text = match &powers {
                Some(p) => focus_grid(&f, p, machine.s_max, machine.max_power_percent)?,
                None => focus_test(&f, machine.s_max, machine.max_power_percent)?,
            };
            let text = machine.laser_mode.apply(&text, machine.overscan_mm)?.gcode;
            if config
                .as_deref()
                .is_some_and(|c| same_file(Path::new(c), Path::new(out)))
            {
                return Err(format!(
                    "{out}: the output would be written over the settings it is made from"
                ));
            }
            let head = header(&Header {
                generator: "phoenix-laser",
                version: env!("CARGO_PKG_VERSION"),
                source: None,
                tools: &format!(
                    "laser, S 0-{}, focus test (the head moves in Z)",
                    machine.s_max
                ),
            });
            write_program(
                Path::new(out),
                &format!("{head}{text}"),
                &held_to(&machine, settings.verify.overscan_mm),
                &settings.zones,
                &settings.journal,
            )?;
            eprintln!("note: this program moves Z: check which way is down before running it");
            let z_end = f.z_start_mm + f.z_step_mm * f64::from(f.steps - 1);
            match &powers {
                Some(p) => println!(
                    "{} rows of {} lines of {} mm, one for each of the powers {} %, from Z{} to Z{}, at {} mm/min, written to {out}",
                    f.steps,
                    p.len(),
                    f.length_mm,
                    p.iter().map(f64::to_string).collect::<Vec<_>>().join(", "),
                    f.z_start_mm,
                    z_end,
                    f.feed_mm_min
                ),
                None => println!(
                    "{} lines of {} mm from Z{} to Z{}, at {} % and {} mm/min, written to {out}",
                    f.steps, f.length_mm, f.z_start_mm, z_end, f.power_percent, f.feed_mm_min
                ),
            }
            Ok(())
        }
        "frame" => {
            let config = flag(&mut args, "--config")?;
            let mut settings = Settings::default();
            if let Some(path) = &config {
                settings = vconfig::load(Path::new(path))?;
            }
            take_profile(&mut args, &mut settings, config.is_some())?;
            let mut machine = settings.machine;
            let mut fr = settings.frame;
            if let Some(v) = flag(&mut args, "--max-power")? {
                machine.max_power_percent = num(&v, "--max-power")?;
            }
            if let Some(v) = flag(&mut args, "--max-speed")? {
                machine.max_speed_mm_min = num(&v, "--max-speed")?;
            }
            if let Some(v) = flag(&mut args, "--smax")? {
                machine.s_max = whole(&v, "--smax")?;
            }
            if let Some(v) = flag(&mut args, "--bed")? {
                let b = list(&v, "--bed")?;
                if b.len() != 2 {
                    return Err("--bed needs X,Y".into());
                }
                machine.bed_mm = Some((b[0], b[1]));
            }
            let origin = flag(&mut args, "--origin")?
                .map(|v| {
                    let o = list(&v, "--origin")?;
                    if o.len() == 2 {
                        Ok((o[0], o[1]))
                    } else {
                        Err("--origin needs X,Y".to_string())
                    }
                })
                .transpose()?;
            if let Some(v) = flag(&mut args, "--margin")? {
                fr.margin_mm = num(&v, "--margin")?;
            }
            if let Some(v) = flag(&mut args, "--feed")? {
                fr.feed_mm_min = num(&v, "--feed")?;
            }
            if let Some(v) = flag(&mut args, "--laps")? {
                fr.laps = whole(&v, "--laps")?;
            }
            if let Some(v) = flag(&mut args, "--pilot")? {
                fr.pilot_percent = num(&v, "--pilot")?;
            }
            let confirmed = switch(&mut args, "--confirm-laser-on");
            let size = flag(&mut args, "--size")?;
            let source = flag(&mut args, "--gcode")?;
            finish(&args, 1)?;
            let out = args.first().ok_or("frame needs an output file")?;
            safety::validate_max(machine.max_power_percent)?;
            safety::check_speed(
                "the speed of the frame",
                fr.feed_mm_min,
                machine.max_speed_mm_min,
            )?;
            let pilot = safety::pilot_percent(
                fr.pilot_percent,
                confirmed,
                machine.max_power_percent,
                fr.max_pilot_percent,
            )?;
            let (lo, hi) = match (&size, &source) {
                (Some(v), None) => {
                    let wh = list(v, "--size")?;
                    if wh.len() != 2 || wh.iter().any(|d| *d <= 0.0) {
                        return Err("--size needs W,H, both more than 0".into());
                    }
                    let lo = origin.unwrap_or(machine.origin);
                    (lo, (lo.0 + wh[0], lo.1 + wh[1]))
                }
                (None, Some(path)) => {
                    if origin.is_some() {
                        return Err(
                            "--origin does nothing with --gcode: the frame is where the work is"
                                .into(),
                        );
                    }
                    let meta = fs::metadata(path).map_err(|e| format!("{path}: {e}"))?;
                    if meta.len() > MAX_PROGRAM_BYTES {
                        return Err(format!(
                            "{path}: the program is larger than {MAX_PROGRAM_BYTES} bytes"
                        ));
                    }
                    let bytes = pathlist::read_file(path).map_err(|e| format!("{path}: {e}"))?;
                    let program =
                        preview::read(decode_text(&bytes).map_err(|e| format!("{path}: {e}"))?);
                    if let Some(first) = program.faults.first() {
                        return Err(format!(
                            "{path}: no frame is made of a program that fails the check, since its place may not be the one it reads: {first}"
                        ));
                    }
                    let report = preview::analyse(&program, &preview::Options::default())?;
                    report
                        .burn_bounds
                        .or(report.bounds)
                        .ok_or_else(|| format!("{path}: the program has no move in the plane"))?
                }
                _ => return Err("frame needs one of --size W,H or --gcode PROGRAM.nc".into()),
            };
            let (lo, hi) = frame::grow(lo, hi, fr.margin_mm);
            let pilot_s = frame::pilot_value(machine.s_max, pilot)?;
            let text = frame::gcode(
                &Frame {
                    lo,
                    hi,
                    feed_mm_min: fr.feed_mm_min,
                    laps: fr.laps,
                    s_max: machine.s_max,
                    pilot_s,
                },
                machine.bed_mm,
            )?;
            let out_path = Path::new(out);
            if source
                .iter()
                .chain(config.iter())
                .any(|f| same_file(Path::new(f), out_path))
            {
                return Err(format!(
                    "{out}: the frame would be written over a file it is made from"
                ));
            }
            let tools = if pilot_s > 0 {
                format!(
                    "laser, S 0-{}, frame of the work with a pilot power of S{pilot_s}",
                    machine.s_max
                )
            } else {
                "laser OFF, frame of the work".to_string()
            };
            let head = header(&Header {
                generator: "phoenix-laser",
                version: env!("CARGO_PKG_VERSION"),
                source: None,
                tools: &tools,
            });
            write_program(
                out_path,
                &format!("{head}{text}"),
                &held_to(&machine, settings.verify.overscan_mm),
                &settings.zones,
                &settings.journal,
            )?;
            println!(
                "frame of {:.1} x {:.1} mm at {:.1},{:.1}, {} lap(s), {}",
                hi.0 - lo.0,
                hi.1 - lo.1,
                lo.0,
                lo.1,
                fr.laps,
                if pilot_s > 0 {
                    format!("pilot power S{pilot_s} ({pilot} %): the laser is ON, keep eyes and material safe")
                } else {
                    "laser off".to_string()
                }
            );
            Ok(())
        }
        "preview" => {
            let mut o = preview::Options::default();
            let config = flag(&mut args, "--config")?;
            if let Some(path) = &config {
                let mut s = vconfig::load(Path::new(path))?;
                take_profile(&mut args, &mut s, true)?;
                o.rapid_mm_min = s.machine.rapid_mm_min;
                o.bed_mm = s.machine.bed_mm;
                o.s_max = Some(s.machine.s_max);
            } else {
                take_profile(&mut args, &mut Settings::default(), false)?;
            }
            if let Some(v) = flag(&mut args, "--accel")? {
                o.accel_mm_s2 = num(&v, "--accel")?;
            }
            if let Some(v) = flag(&mut args, "--rapid")? {
                o.rapid_mm_min = num(&v, "--rapid")?;
            }
            if let Some(v) = flag(&mut args, "--smax")? {
                o.s_max = Some(whole(&v, "--smax")?);
            }
            if let Some(v) = flag(&mut args, "--laser-watts")? {
                o.laser_watts = Some(num(&v, "--laser-watts")?);
                // the energy needs the full power of the controller: the usual one when neither the settings nor --smax say it
                if o.s_max.is_none() {
                    o.s_max = Some(Settings::default().machine.s_max);
                }
            }
            if let Some(v) = flag(&mut args, "--bed")? {
                let b = list(&v, "--bed")?;
                if b.len() != 2 {
                    return Err("--bed needs X,Y".into());
                }
                o.bed_mm = Some((b[0], b[1]));
            }
            let width_px = flag(&mut args, "--width-px")?
                .map(|v| num(&v, "--width-px"))
                .transpose()?
                .unwrap_or(900.0);
            let density = flag(&mut args, "--density")?
                .map(|v| num(&v, "--density"))
                .transpose()?;
            finish(&args, 2)?;
            let input = args.first().ok_or("preview needs a G-code file")?;
            let meta = fs::metadata(input).map_err(|e| format!("{input}: {e}"))?;
            if meta.len() > MAX_PROGRAM_BYTES {
                return Err(format!(
                    "{input}: the program is larger than {MAX_PROGRAM_BYTES} bytes"
                ));
            }
            let bytes = pathlist::read_file(input).map_err(|e| format!("{input}: {e}"))?;
            let program = preview::read(decode_text(&bytes).map_err(|e| format!("{input}: {e}"))?);
            let r = preview::analyse(&program, &o)?;
            if r.moves == 0 {
                return Err(format!("{input}: the program has no move in the plane"));
            }
            let dose = match density {
                Some(cell) => {
                    let s_max = o.s_max.unwrap_or(Settings::default().machine.s_max);
                    Some(Density::of(&program, s_max, o.laser_watts, cell)?)
                }
                None => None,
            };
            if let Some(out) = args.get(1) {
                let out_path = Path::new(out);
                if same_file(Path::new(input), out_path)
                    || config
                        .as_deref()
                        .is_some_and(|c| same_file(Path::new(c), out_path))
                {
                    return Err(format!(
                        "{out}: the picture would be written over a file it is made from"
                    ));
                }
                let name = Path::new(input)
                    .file_name()
                    .map_or(input.clone(), |n| n.to_string_lossy().into_owned());
                let picture = match &dose {
                    Some(d) => d.svg(&name, width_px)?,
                    None => preview::svg(&program, &r, &o, &name, width_px)?,
                };
                outfile::write_text(out_path, &picture)?;
                println!("picture written to {out}");
            }
            if let Some(d) = &dose {
                println!(
                    "dose in cells of {} mm: darkest {:.4} {}",
                    d.cell_mm,
                    d.peak(),
                    d.unit()
                );
                if d.without_feed > 0 {
                    eprintln!(
                        "note: {} burning move(s) have no feed and are left out of the dose",
                        d.without_feed
                    );
                }
            }
            for n in &r.notes {
                eprintln!("note: {n}");
            }
            let boxed = |b: Option<((f64, f64), (f64, f64))>| {
                b.map_or("none".to_string(), |(lo, hi)| {
                    format!(
                        "{:.1} x {:.1} mm at {:.1},{:.1}",
                        hi.0 - lo.0,
                        hi.1 - lo.1,
                        lo.0,
                        lo.1
                    )
                })
            };
            println!(
                "{} moves, {:.0} mm burned, {:.0} mm of travel, power S{} to S{}, burns in {}, work in {}, about {}",
                r.moves,
                r.burn_mm,
                r.travel_mm,
                r.min_power,
                r.max_power,
                boxed(r.burn_bounds),
                boxed(r.bounds),
                preview::clock(r.seconds)
            );
            if let (Some(e), Some(w)) = (r.energy_j, o.laser_watts) {
                match r.mean_power_w {
                    Some(mean) => println!(
                        "energy {e:.1} J from a laser of {w} W: {mean:.2} W on average over {} of burning",
                        preview::clock(r.burn_seconds)
                    ),
                    None => println!("energy 0.0 J from a laser of {w} W: nothing burns"),
                }
            }
            Ok(())
        }
        "verify" => {
            let json = switch(&mut args, "--json");
            let config = flag(&mut args, "--config")?;
            let mut settings = match &config {
                Some(path) => vconfig::load(Path::new(path))?,
                None => Settings::default(),
            };
            take_profile(&mut args, &mut settings, config.is_some())?;
            let m = settings.machine;
            let mut l = verify::Limits {
                s_max: m.s_max,
                max_power_percent: m.max_power_percent,
                max_speed_mm_min: m.max_speed_mm_min,
                bed_mm: m.bed_mm,
                accel_mm_s2: 1000.0,
                rapid_mm_min: m.rapid_mm_min,
                overscan_mm: settings.verify.overscan_mm,
                arc_tolerance_mm: settings.verify.arc_tolerance_mm,
            };
            if let Some(v) = flag(&mut args, "--smax")? {
                l.s_max = whole(&v, "--smax")?;
            }
            if let Some(v) = flag(&mut args, "--max-power")? {
                l.max_power_percent = num(&v, "--max-power")?;
            }
            if let Some(v) = flag(&mut args, "--max-speed")? {
                l.max_speed_mm_min = num(&v, "--max-speed")?;
            }
            let accel_given = flag(&mut args, "--accel")?;
            if let Some(v) = &accel_given {
                l.accel_mm_s2 = num(v, "--accel")?;
            }
            if let Some(v) = flag(&mut args, "--bed")? {
                let b = list(&v, "--bed")?;
                if b.len() != 2 {
                    return Err("--bed needs X,Y".into());
                }
                l.bed_mm = Some((b[0], b[1]));
            }
            if let Some(v) = flag(&mut args, "--overscan-mm")? {
                l.overscan_mm = num(&v, "--overscan-mm")?;
            }
            // the SHA-256 of the program that was authorised, when the person gives it
            let expected = match flag(&mut args, "--expect-sha256")? {
                Some(v) => {
                    let want = v.trim().to_ascii_lowercase();
                    if want.len() != 64 || !want.bytes().all(|b| b.is_ascii_hexdigit()) {
                        return Err("--expect-sha256 needs the 64 hex digits of a SHA-256".into());
                    }
                    Some(want)
                }
                None => None,
            };
            let controller_file = flag(&mut args, "--controller")?;
            let dump = controller_file
                .as_deref()
                .map(testcli::read_dump)
                .transpose()?;
            // the time is worked out with what the controller lists; an acceleration that the person gave stays
            if let Some(d) = &dump {
                let given = l.accel_mm_s2;
                l = l.with_motion(&d.motion());
                if accel_given.is_some() {
                    l.accel_mm_s2 = given;
                }
            }
            finish(&args, 1)?;
            let input = args.first().ok_or("verify needs a G-code file")?;
            let meta = fs::metadata(input).map_err(|e| format!("{input}: {e}"))?;
            if meta.len() > MAX_PROGRAM_BYTES {
                return Err(format!(
                    "{input}: the program is larger than {MAX_PROGRAM_BYTES} bytes"
                ));
            }
            let bytes = pathlist::read_file(input).map_err(|e| format!("{input}: {e}"))?;
            let mut v = verify::verify_with(&bytes, &l, &verify::guard_of(&settings))?;
            if let Some(want) = expected.filter(|w| *w != v.sha256) {
                v.problems.push(format!(
                    "the program is not the one that was authorised: its SHA-256 is {}, not {want}",
                    v.sha256
                ));
            }
            if let Some(dump) = &dump {
                v.add_controller(dump, &l, settings.verify.s_max_mismatch_warns);
            }
            if json {
                // the profile and the settings file the limits came from are part of the record
                let provenance = verify::Provenance {
                    profile: settings.profile.clone(),
                    config_sha256: match &config {
                        Some(path) => Some(sha256_hex(
                            &fs::read(path).map_err(|e| format!("{path}: {e}"))?,
                        )),
                        None => None,
                    },
                };
                print!("{}", v.json_with(&l, &provenance));
            } else {
                print!("{}", v.text());
            }
            if v.passes() {
                Ok(())
            } else {
                Err(format!(
                    "{input}: the program fails {} check(s)",
                    v.problems.len()
                ))
            }
        }
        "materials" => {
            finish(&args, 1)?;
            let path = args.first().ok_or("materials needs a library file")?;
            let lib = materials::load(Path::new(path))?;
            for m in &lib.materials {
                println!("{}: {}", m.name, m.describe());
            }
            println!("{} material(s) in {path}", lib.materials.len());
            Ok(())
        }
        "project" => projcli::project_job(args),
        "info" => {
            finish(&args, 1)?;
            let path = args.first().ok_or("info needs an image")?;
            let img = eh3d_phoenix_laser::picfmt::from_any(
                &pathlist::read_file(path).map_err(|e| format!("{path}: {e}"))?,
                ReadOptions::default().limits.max_bitmap_pixels,
            )?;
            let mean =
                img.data.iter().map(|&v| u64::from(v)).sum::<u64>() as f64 / img.data.len() as f64;
            println!("{} x {} pixels, mean grey {:.1} of 255", img.w, img.h, mean);
            Ok(())
        }
        other => Err(format!("{other}: unknown command (see help)")),
    }
}

/// Whether the program opens its window instead of running a command, and the picture to open in it: no arguments, `gui` (with a picture or without), or a single picture given by the
/// system to open (a name with an extension that is a file; the commands have none).
#[cfg(feature = "gui")]
fn window_request(args: &[String]) -> Option<Option<String>> {
    match args {
        [] => Some(None),
        [a] if a == "gui" => Some(None),
        [a, f] if a == "gui" && !f.starts_with('-') => Some(Some(f.clone())),
        [f] if !f.starts_with('-')
            && std::path::Path::new(f).extension().is_some()
            && std::path::Path::new(f).is_file() =>
        {
            Some(Some(f.clone()))
        }
        _ => None,
    }
}

#[cfg(feature = "gui")]
fn open_window(picture: Option<String>) -> ExitCode {
    let lang = eh3d_phoenix_laser::lang::Lang::from_env();
    match eh3d_phoenix_laser::gui::run(picture.map(std::path::PathBuf::from), lang) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: the window could not be opened: {e}");
            ExitCode::from(1)
        }
    }
}

/// The picture mode: `--shot FILE.png` opens the window, saves what it draws as a PNG file and closes. The exit code is 0 when the file was written, 1 when it was not and 2 when the
/// arguments are wrong.
#[cfg(feature = "gui")]
fn take_picture(args: &[String]) -> ExitCode {
    let parsed = match eh3d_phoenix_laser::shot::parse_window_args(args, 1) {
        Ok(parsed) => parsed,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let Some(request) = parsed.shot else {
        eprintln!("error: --shot needs a file to write");
        return ExitCode::from(2);
    };
    let lang = parsed
        .lang
        .unwrap_or_else(eh3d_phoenix_laser::lang::Lang::from_env);
    match eh3d_phoenix_laser::gui::run_shot(parsed.files, lang, request) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: the picture could not be taken: {e}");
            ExitCode::from(1)
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if eh3d_phoenix_laser::shot::wants_picture(&args) {
        #[cfg(feature = "gui")]
        return take_picture(&args);
        #[cfg(not(feature = "gui"))]
        {
            eprintln!("error: this build has no window: build it with --features gui");
            return ExitCode::from(1);
        }
    }
    // the token of the server may live in the keychain of the system: only the program opens it, never a test that calls its code
    eh3d_serverclient::enable_system_keychain();
    #[cfg(feature = "gui")]
    if let Some(picture) = window_request(&args) {
        return open_window(picture);
    }
    let typed = args.clone();
    match run(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            let said = eh3d_phoenix_laser::lang::localize_note(&e, Lang::from_env());
            eprintln!("error: {said}");
            // a controller that said ok and did not keep what was written, and a work that does not suit a roller, are a verification that did not pass: 1 like any
            // failure of the work; a wrong use of the command line is 2
            let wrong_use = !e.starts_with(eh3d_phoenix_laser::grblport::CODE_VERIFY)
                && !e.starts_with(eh3d_phoenix_laser::rotary::CODE_ROTARY)
                && is_usage(&without_typed_words(&e, &typed));
            ExitCode::from(if wrong_use { 2 } else { 1 })
        }
    }
}

/// Whether an error is a wrong use of the command line (an unknown command or option, a value that does not make sense, options that cannot go together or
/// something a command needs that is missing), which ends with 2; every other error is a failure of the work or a check that did not pass, which ends with 1.
fn is_usage(message: &str) -> bool {
    // (see `without_typed_words` for what is taken out of the message before)
    const USAGE: [&str; 14] = [
        "unknown ",
        "(see help)",
        "unexpected argument",
        " needs ",
        "is needed",
        "is not a number",
        " must be ",
        "cannot be given together",
        "go together",
        "is from ",
        "are for ",
        "is for ",
        "is not reject or clamp",
        "is an option of",
    ];
    USAGE.iter().any(|m| message.contains(m))
}

/// The message without what the person typed that would pass for words of a wrong use: a file whose name says `is needed` does not make a failure to read it one.
fn without_typed_words(message: &str, typed: &[String]) -> String {
    typed
        .iter()
        .filter(|a| !a.starts_with("--") && is_usage(a))
        .fold(message.to_string(), |said, a| said.replace(a.as_str(), ""))
}
