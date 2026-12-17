# EH3D-PHOENIX-LASER: not yet

Good ideas that are not in the current version. Writing them here keeps anybody from implementing them early or twice.

| Idea | Why not yet | Revisit when |
|---|---|---|
| A real laser as the first proof | Nothing has been burnt; the proof needs a person at a machine with the emergency stop in reach | the owner has a laser ready for the first run |
| The dimensions of a DXF (counted and ignored), a solid fill of a hatch and the double pattern | The safe subset reads lines, arcs, circles, ellipses, splines, blocks and the outline of hatches and solids, and the lines of a hatch pattern when `dxf_hatch_fill` is on; the rest is skipped with a note | a drawing of the owner needs one of them |
| The power that follows the speed in the corners of a cut | The controllers have a dynamic power mode that does it, and the program writes for it | a controller without that mode is used |
| Reading the marks with a real camera | The finding of the shift and the turn is tried on simulated pictures; a camera needs the vision tool of the suite | the vision tool gives a picture of the bed |
| Rotary and other axes | The program writes for a flat bed; the rotary waits for the milestone of controllers and post-processors of the design sheet, which is not reached | the milestone is reached and the owner has a rotary |
| Nesting from the window, and nesting by shape | `nest` lays the boxes of the parts out in rows from the command line; laying out the shapes themselves needs an engine of its own, and the window has no button for it | the owner asks for it |
| Material tests stored by the server | The library is a plain file next to the settings and the server stores jobs only | the server offers a place for them |
| An independent review of the checks | The checks have not been reviewed by anyone but their author | a reviewer is found |
| The ribbon, the linked presets, the live adjustment and the job log of the window, built and seen | They were written without a compiler at hand: nothing of them has been built, run or seen on a screen | the first build passes their tests and the window is looked at on a screen |
| A live adjustment on a real controller | The window and `server adjust` send the adjustment to the route of the server (`laser/adjust`), which is off in the server by default; it was tried on the stand-in of the server only, and what it does to a real controller (the real-time overrides) needs a person at a laser | a machine is ready for a first run |
| A serial port for the settings of the controller | `grbl` reads and writes the settings through a network port of the controller or a simulator in memory, with three confirmations and a read-back; opening a serial port needs the calls of the system, which the program does not have, and nothing was tried on a real controller | a machine with a controller on a serial port is ready for a first run |
| Tabs and a perforation of a job sent from the window | The window sends the program it worked out, which already holds them; only `server vector` sends shapes | a vector job from the window is asked for |
| The kerf, the hatch and the sub-layers of a vector job | The server takes neither from the shapes | the server takes them |
| A progressive JPEG, a compressed BMP and a GIF in a project, and the crop of a picture that a project gives | The decoders read the sequential JPEG and the BMP that is not compressed; no project that was measured had the others or a crop, and the name of the attribute of a crop is not known | a project that the owner needs holds one |
| A text of a project burnt in its own font and at its own place, and a variable text that is a field of the shape | `text --project-text` takes the letters and burns them with the stroke font; no project that was measured names a column in a shape | the owner has a project that does it |
