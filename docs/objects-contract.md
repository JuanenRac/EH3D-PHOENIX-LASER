# Settings of a single object: the contract proposed for the server and the clients

This page is the contract that the server (EH3D-SERVER) and the clients (the studio, the Android and the iOS apps) can adopt to show and change what a job does with **one object** of a drawing. The program that holds it first is `phoenix-laser` (`src/objects.rs`); the same words, keys and codes are used here as there, so a client can be written from this page alone. The keys below are meant to be added to the contract of the settings (`phoenix-laser settings --json`, the list that the server serves at `GET /api/v1/settings/contract`) in the section `object`.

## What an object is

Every shape that a reader of SVG, DXF or LBRN2 gives has an **identity** (`id`) and, when the file gives one, a **name**:

| Source | Identity | Name |
|---|---|---|
| SVG | the `id` of the element, cleaned (letters, figures, `_`, `-` and `.`; anything else becomes `_`; at most 64 characters); `s` and its place among the objects when the element has none | the `inkscape:label` or `data-name` of the element, or its `id` |
| DXF | `h` and the handle of the entity (group code 5); `e` and its place when it has none; the entities that an `INSERT` draws belong to the object of the `INSERT` | none |
| LBRN2 / LBRN | `o` and the place of the shape in the project (a group is not an object, its children are) | none |

The identity of an object is the same every time the same file is read. An identity that two objects would share (a repeated `id`, an element that a `use` draws again) gets `~2`, `~3` after it, in the order of reading. An object drawn with several strokes has one identity: its strokes are told apart by a number (`part`, from 0). A client that lists the objects shows `id`, `name`, the layer (or colour) of its first stroke, the number of strokes and the length, which is what `phoenix-laser objects DRAWING` prints.

An identity is valid when it is 1 to 70 characters of letters, figures, `_`, `-`, `.` and `~`. The identity of an object of a project is its place, so it changes when shapes are added before it: a client that keeps overrides keeps them together with the digest of the file they were made for and asks again when the digest changes.

## What may be overridden

An override is made of the identity of the object and any of these keys. A key that is missing leaves what the layer of the object says.

| Key | Kind | Range | The rule that holds |
|---|---|---|---|
| `power` | number | more than 0, at most 100 (percent) | never over the power of the layer the object is worked with, and never over `max_power` of the machine: it can only lower it |
| `speed` | number | 1 to 30000 (mm/min) | never under the speed of the layer and never over `max_speed` of the machine: the object can only be burnt with the same or less energy per millimetre |
| `passes` | whole | 1 to 1000 | never more than `max_passes` of the machine: it may be more or less than the layer |
| `mode` | word | `cut`, `engrave`, `skip` | any; `skip` leaves the object out of the program |
| `layer` | text | 1 to 64 characters, no comma | the object is worked with the settings (and the sub-layers) of that layer, which the job has or the drawing names |

Two more keys belong to the whole set of overrides of a job:

| Key | Kind | Default | Meaning |
|---|---|---|---|
| `on_excess` | word | `reject` | what is done with a value that the rules above do not allow: `reject` is an error with the code of the rule, `clamp` brings the value back to the limit and adds a note with the same code |
| `max_overrides` | whole | 1000 | the most overrides of a job; a file may lower it, never raise it (the hard limit is 1000) |

The checks of the program are never skipped: an object worked with its own settings is one more operation of the program, which is verified (`cut::verify_gcode`, the limits of the profile, the zones and the gate before it is written or sent) like every other. The laser mode (`$32=1`) is not touched by an override.

## Limits that may only be hardened

A client or a file may make these limits **tighter**, never looser; the server keeps the value that is the stricter of its own and the one it is given:

* `max_overrides`: from 1 to 1000, lower is stricter.
* the file of objects: at most 262144 bytes, 20000 lines, 512 characters a line and 1000 overrides.
* `power` of an override: never over the layer's, so a stricter layer makes a stricter object.
* `speed` of an override: never under the layer's.
* `on_excess`: `reject` is the stricter; a client may ask for `clamp` for an object but the server may refuse it (a profile of the server can pin `reject`).
* `max_power`, `max_speed` and `max_passes` of the machine and the profile, which every override is checked against.

## File of objects (one file for each job)

The format is the one of the settings file: sections, `key = value`, `#` or `;` for notes, UTF-8 text only (a file in UTF-16, one with a NUL byte or one that is not UTF-8 is refused with the codes `PHOENIX-LASER-TEXT-*`).

```
[objects]
on_excess = reject
max_overrides = 50

[object logo]
power = 20
passes = 2

[object hole~2]
mode = skip
```

The identity of the section is read as written (capitals count). On the command line the same is written `--object logo=power:20,passes:2` (the keys joined with commas, each as `key:value`), as many times as needed, with `--objects FILE` for a file and `--object-excess reject|clamp` for `on_excess`.

## Codes

Every error and every note of this contract starts with a stable code, in English; a client shows its own text for the code in its language and may show the message after it.

| Code | When |
|---|---|
| `PHOENIX-LASER-OBJ-TOO-LARGE` | the file is larger than the limit or has more lines than allowed |
| `PHOENIX-LASER-OBJ-SYNTAX` | a line or a section is not written as it should be |
| `PHOENIX-LASER-OBJ-BAD-ID` | the identity of an object is not valid |
| `PHOENIX-LASER-OBJ-BAD-KEY` | a key that an override does not have, or one given twice |
| `PHOENIX-LASER-OBJ-BAD-VALUE` | a value that is not a number, a mode or a name, or is out of its range |
| `PHOENIX-LASER-OBJ-DUPLICATE` | the same object is described twice |
| `PHOENIX-LASER-OBJ-TOO-MANY` | more overrides than `max_overrides` |
| `PHOENIX-LASER-OBJ-EMPTY` | an object that changes nothing |
| `PHOENIX-LASER-OBJ-UNKNOWN-ID` | no object of the drawing has that identity |
| `PHOENIX-LASER-OBJ-UNKNOWN-LAYER` | the layer an object is moved to is not one of the job |
| `PHOENIX-LASER-OBJ-POWER-ABOVE-LAYER` | the power is over the one of the layer (or of the machine) |
| `PHOENIX-LASER-OBJ-SPEED-BELOW-LAYER` | the speed is under the one of the layer |
| `PHOENIX-LASER-OBJ-SPEED-OVER-LIMIT` | the speed is over the limit of the machine |
| `PHOENIX-LASER-OBJ-PASSES-OVER-LIMIT` | the passes are more than the machine allows |
| `PHOENIX-LASER-OBJ-OVER-LIMIT` | the settings that result are not valid or are over a limit; never brought back to the limit |

## Proposed additions to the contract of the settings

Entries of the list that `settings --json` prints (section, key, kind, default, safety):

```json
[
  {"section": "objects", "key": "on_excess", "kind": "word", "default": "reject", "safety": true},
  {"section": "objects", "key": "max_overrides", "kind": "whole", "default": "1000", "safety": true},
  {"section": "object", "key": "power", "kind": "number", "default": "not given", "safety": true},
  {"section": "object", "key": "speed", "kind": "number", "default": "not given", "safety": true},
  {"section": "object", "key": "passes", "kind": "whole", "default": "not given", "safety": true},
  {"section": "object", "key": "mode", "kind": "word", "default": "not given", "safety": false},
  {"section": "object", "key": "layer", "kind": "text", "default": "not given", "safety": false}
]
```

A client that edits overrides sends, with the job, a list of `{"id", "power", "speed", "passes", "mode", "layer"}` (a key that is missing is not changed) and the identity list it was made against; the server answers with the program or with the code of the first rule that failed and the identity of the object it failed for. A client shows the objects of the drawing (`id`, `name`, layer, strokes, length), lets the person pick one and edit the five keys, shows a value that the rules would refuse before sending it, and shows every note that comes back with a code.

## What is not done yet

* The window of this program lists the objects and edits their overrides, but it has not been looked at on a screen by a person.
* The server and the clients do not read or send overrides: this page is what they would adopt.
* The overrides are not kept in the settings file; a job keeps them in its file of objects, which the `.eh3d` project holds as `settings/objects.cfg`.
* The sub-layers of a layer are not applied to an object that has its own power, speed, passes or mode, and the times that `layers --accel` gives are those of the layers.
* Nothing has been burnt: the programs with overrides were only read back by the checks of the program.
