# Threat model - EH3D-PHOENIX-LASER

This note says what the program protects, who or what it does not trust, where an attacker or a mistake could enter, what stops it and what is left open. It is written from the code of the repository and from the checks of safety that were run on it. Nothing here has been tried on a real laser, controller or serial port: the checks run on text, on the simulators of the repository (`SimGrbl`, `LaserSim`) and on bytes in memory.

## What is protected

* The person at the machine: a laser beam that burns outside the work area, fires while standing still, runs above the power or the speed the machine allows, or crosses a zone marked as forbidden.
* The machine and the material: a program that moves the head to a place that was saved in the controller, or that is judged by its end points when the path between them is different.
* The settings of the controller (`$30`, `$31`, `$32`, ...): a value written wrong can leave the laser at full power or in the wrong mode.
* The files of the person: the program reads and writes only the files it is told to.

## What is not trusted

* Every G-code file, whoever wrote it (this program, another program, a download). All of it is judged by the reader in `src/preview.rs` before anything is written to a controller.
* Every project file (`.lbrn2`, SVG, DXF, images): they are data, size-limited and parsed with errors, never executed.
* The answers of a controller or of the server: a missing, late or odd answer is a failure, not a success.
* The configuration file when it asks for more than the machine allows: the limits of power and speed of the machine win.

## Entry points

1. **G-code read for a check, a preview or a send.** The reader refuses what it cannot judge instead of guessing: arcs outside the XY plane, a move to a saved place (`G28`, `G30`, `G53`) with the laser on, a burn after the position was lost, a burn under a stored work offset (`G55`-`G59`), a stationary beam (`G4` with `M3`), pause words with the laser on, controller commands inside a file, control characters, very long lines, more lines than the limit, files that are not UTF-8, and negative or non-finite `S` and `F` values. Power and speed above the limit are refused, never trimmed silently.
2. **The serial port.** It is a build feature and it is off. To use it the build must have the feature, the configuration must switch it on (`[grbl] serial`) and the command must carry `--confirm-open`. Only `$$`, `?` and `$N=V` leave the program; the controller must be idle; a written setting is judged as the line really sends it (six decimals) and is read back and compared.
3. **The live adjustment** of a running job (power and speed in percent). The client takes whole percentages from 10 to 200, by default only lowers, asks for confirmation to raise or to slow down, and judges the raise against the hottest layer of the job, not the layer that is selected. The server judges again.
4. **The test fire.** Power and seconds are limited by the client and again by the server (1 % and 1 s by default). The button of the window is off unless the settings file of the person turns it on, asks before it is armed and fires only while it is held: short pulses that end by themselves, never a beam that waits for an order to be turned off, so a lost link or a program that ends leaves at most the pulse on the way (`[test_fire] pulse_s`). Only the pointer holds it, and one press has a longest time. A pulse already sent cannot be taken back, and the link may deliver it late, within the time of one request (2 s at the most).
5. **The generators** (`calibrate`, `engrave`, `job`, `split`): every file they write passes through the same gate before it is written. Project files they write (`matrix`) are not G-code.
6. **The link to the EH3D server.** The token is read from the configuration or the keychain and is never printed.

## Controls that stand

* Zones and interlocks (`src/guard.rs`, `src/gate.rs`): a path that touches a forbidden zone fails the check.
* Fail closed: what cannot be judged is a failure of the check, not a warning that lets the job go.
* Every safety option is a switch in the configuration file with the safe value as the default; the options that move or fire a machine are off by default.
* A test of regression for each rule of the reader.

## What is left open

* **Zone margin.** A path is judged as a line without width: without the margin of a zone (`margin_mm`), a burn very close to its edge passes.
* **`matrix`.** The test-matrix project is refused when a power or a speed is over the limits of the machine configuration, but the program that opens the project later does not hold it to them.
* **The job id of the live adjustment.** The request addresses the first active job of the machine; with more than one active job per machine the id would have to be added.
* **Probing and mode words** (`G38.x`, `G80`) do not change the motion mode the reader remembers. The worst case is a controller alarm, not more power.
* **One test** of the window (pause and resume of the ribbon) is timing dependent and can fail on a slow runner.
* **The server side** of a stationary beam (`G4` inside a general G-code job) and of the stored offsets was read, not changed, from this repository; this program refuses them, but the server is the last word and a client other than this program can send them.
* **Not reviewed:** the firmware of a real controller, the HTTP routes of the server outside the functions that the program calls, the window as drawn on a screen, dithering and image processing, the rotary attachment beyond the fact that it does not write G-code.

## Not a boundary

The program is an operator tool on the computer of the operator. It does not defend against someone who already has the account of the operator, the configuration file or the serial port: those people can do what the operator can. The protection is against a wrong file, a wrong number and a wrong click.
