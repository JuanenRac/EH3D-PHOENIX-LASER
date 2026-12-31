// =============================================================================
// EH3D-PHOENIX-LASER - src/dxf.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The reader of DXF drawings (the text form): `LINE`, `LWPOLYLINE` and the old `POLYLINE` with its `VERTEX` list (both with arcs given as bulges), `ARC`, `CIRCLE`, `ELLIPSE` (whole or an arc
//! of it) and `SPLINE` (evaluated from its control points and knots, or taken through its fit points), and `INSERT`, which draws a block of the `BLOCKS` section at its place, scale and
//! rotation (also as an array of columns and rows, and a block inside a block), `HATCH` (the outline of its boundary paths, and the lines of its fill pattern only when `dxf_hatch_fill` is on), `SOLID` and `TRACE` (their outline) and `TEXT` and `MTEXT` (their letters, drawn with the font of strokes of the program). The unit of the file (`$INSUNITS`) turns everything into millimetres; the layer and the colour of each
//! entity are kept, and an entity of a block that is on layer 0 or has no colour takes the layer and the colour of the `INSERT`. Everything else is skipped with a note. The size of the
//! file, the number of entities (what a block adds counts), how deep blocks nest, the points and the pieces of a curve are limited by [`ReadOptions`].

use crate::flatten::{bulge_arc, circle_arc, wrap_degrees};
use crate::vconfig::TextAlign;
use crate::vector::{dist, Collector, Drawing, Pt, ReadOptions, Source};
use std::collections::{HashMap, HashSet};
use std::f64::consts::TAU;
use std::rc::Rc;

/// A file that defines more blocks than this is refused.
pub const MAX_BLOCKS: usize = 20_000;

/// A 2D transform `[a, b, c, d, e, f]`: `x' = a x + c y + e` and `y' = b x + d y + f`.
type Xf = [f64; 6];

const IDENTITY: Xf = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// `outer` after `inner`.
fn compose(o: &Xf, i: &Xf) -> Xf {
    [
        o[0] * i[0] + o[2] * i[1],
        o[1] * i[0] + o[3] * i[1],
        o[0] * i[2] + o[2] * i[3],
        o[1] * i[2] + o[3] * i[3],
        o[0] * i[4] + o[2] * i[5] + o[4],
        o[1] * i[4] + o[3] * i[5] + o[5],
    ]
}

fn apply(m: &Xf, p: Pt) -> Pt {
    (
        m[0] * p.0 + m[2] * p.1 + m[4],
        m[1] * p.0 + m[3] * p.1 + m[5],
    )
}

/// A block of the `BLOCKS` section: its base point (in millimetres) and the groups of each of its entities, kept as text until an `INSERT` draws them.
struct Block {
    base: Pt,
    entities: Vec<Vec<(i32, String)>>,
}

/// One group of the file: the code and its value.
type Group<'a> = (i32, &'a str);

/// The millimetres of a drawing unit (`$INSUNITS`); a code that this reader does not know, or 0 (unitless), gives the default of the settings.
fn insunits_mm(code: i64, default: f64) -> f64 {
    match code {
        1 => 25.4,
        2 => 304.8,
        3 => 1_609_344.0,
        4 => 1.0,
        5 => 10.0,
        6 => 1000.0,
        9 => 0.0254,
        10 => 914.4,
        13 => 0.001,
        14 => 100.0,
        _ => default,
    }
}

/// The colour of an AutoCAD index: the nine basic ones as RGB, the others by their index.
fn aci_color(index: i64) -> Option<String> {
    let hex = match index {
        1 => "#ff0000",
        2 => "#ffff00",
        3 => "#00ff00",
        4 => "#00ffff",
        5 => "#0000ff",
        6 => "#ff00ff",
        7 => "#ffffff",
        8 => "#808080",
        9 => "#c0c0c0",
        i if (10..=255).contains(&i) => return Some(format!("aci{i}")),
        _ => return None,
    };
    Some(hex.to_string())
}

fn dist2(a: Pt, b: Pt) -> f64 {
    (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)
}

/// The closest two neighbouring lines of the fill pattern of a hatch may be, in mm: a pattern denser than that would burn the same place again and again.
const MIN_HATCH_SPACING_MM: f64 = 0.05;
/// The most lines one line of a pattern may repeat into inside a hatch, and the most strokes a hatch may be filled with.
const MAX_HATCH_LINES: usize = 5000;
const MAX_HATCH_STROKES: usize = 50_000;
/// The most lines a pattern definition is read with.
const MAX_PATTERN_LINES: usize = 16;

/// One line of the definition of a hatch pattern: its angle, a point it passes through, the offset to its neighbour (along the line and across it) and the lengths of dashes and gaps (a
/// negative length is a gap), all in millimetres before the scale and the rotation of the pattern.
struct PatternLine {
    angle: f64,
    base: (f64, f64),
    offset: (f64, f64),
    dashes: Vec<f64>,
}

fn float(g: &[Group], code: i32) -> Option<f64> {
    g.iter()
        .find(|(c, _)| *c == code)
        .and_then(|(_, v)| v.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite())
}

fn text(g: &[Group], code: i32) -> Option<String> {
    g.iter()
        .find(|(c, _)| *c == code)
        .map(|(_, v)| v.trim().to_string())
}

fn all_floats(g: &[Group], code: i32) -> Vec<f64> {
    g.iter()
        .filter(|(c, _)| *c == code)
        .filter_map(|(_, v)| v.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite())
        .collect()
}

/// The letter of `\U+XXXX` (four hexadecimal digits) that starts at `at` in `c`, and how many characters it takes.
fn unicode_escape(c: &[char], at: usize) -> Option<(char, usize)> {
    if c.get(at) == Some(&'\\')
        && c.get(at + 1) == Some(&'U')
        && c.get(at + 2) == Some(&'+')
        && at + 7 <= c.len()
    {
        let digits: String = c[at + 3..at + 7].iter().collect();
        let n = u32::from_str_radix(&digits, 16).ok()?;
        return Some((char::from_u32(n).filter(|ch| !ch.is_control())?, 7));
    }
    None
}

/// The letters of a `TEXT`: the codes of a drawing program (`%%d` the degree sign, `%%p` plus or minus, `%%c` the diameter sign, `%%%` a percent sign, `%%nnn` the character with that
/// code, and `%%u`, `%%o` and `%%k` that only turn a line or a strike on and are dropped) and `\U+XXXX` become the character they stand for.
fn text_plain(raw: &str) -> String {
    let c: Vec<char> = raw.chars().collect();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0usize;
    while i < c.len() {
        if let Some((ch, used)) = unicode_escape(&c, i) {
            out.push(ch);
            i += used;
            continue;
        }
        if c[i] == '%' && i + 2 < c.len() && c[i + 1] == '%' {
            let code = c[i + 2].to_ascii_lowercase();
            if code.is_ascii_digit() {
                let digits: String = c[i + 2..]
                    .iter()
                    .take(3)
                    .take_while(|x| x.is_ascii_digit())
                    .collect();
                let n: u32 = digits.parse().unwrap_or(0);
                out.push(
                    char::from_u32(n)
                        .filter(|ch| !ch.is_control())
                        .unwrap_or(' '),
                );
                i += 2 + digits.len();
                continue;
            }
            match code {
                'd' => out.push('\u{b0}'),
                'p' => out.push('\u{b1}'),
                'c' => out.push('\u{d8}'),
                '%' => out.push('%'),
                'u' | 'o' | 'k' => {}
                _ => {
                    out.push('%');
                    i += 1;
                    continue;
                }
            }
            i += 3;
            continue;
        }
        out.push(c[i]);
        i += 1;
    }
    out
}

/// The letters of an `MTEXT` without its formatting: `\P` ends a line, `\~` is a space, `\\`, `\{` and `\}` are the signs themselves, the commands that take a value up to a `;` (font,
/// height, colour, width, tracking, tilt, alignment, paragraph) are dropped with it, `\L`, `\O` and `\K` (and their off switches) are dropped, a stack `\S1/2;` keeps its two parts
/// with a slash, and the braces that group are dropped.
fn mtext_plain(raw: &str) -> String {
    let c: Vec<char> = raw.chars().collect();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0usize;
    while i < c.len() {
        if let Some((ch, used)) = unicode_escape(&c, i) {
            out.push(ch);
            i += used;
            continue;
        }
        match c[i] {
            '{' | '}' => i += 1,
            '\\' if i + 1 < c.len() => {
                let next = c[i + 1];
                let semi = c[i + 2..].iter().position(|&x| x == ';');
                match next {
                    'P' | 'X' => {
                        out.push('\n');
                        i += 2;
                    }
                    '~' => {
                        out.push(' ');
                        i += 2;
                    }
                    '\\' | '{' | '}' => {
                        out.push(next);
                        i += 2;
                    }
                    'L' | 'l' | 'O' | 'o' | 'K' | 'k' => i += 2,
                    'S' => match semi {
                        Some(j) => {
                            out.extend(c[i + 2..i + 2 + j].iter().map(|&x| match x {
                                '#' | '^' => '/',
                                other => other,
                            }));
                            i += 2 + j + 1;
                        }
                        None => i += 2,
                    },
                    'A' | 'C' | 'c' | 'F' | 'f' | 'H' | 'Q' | 'T' | 'W' | 'p' => match semi {
                        Some(j) => i += 2 + j + 1,
                        None => i += 2,
                    },
                    other => {
                        out.push(other);
                        i += 2;
                    }
                }
            }
            ch => {
                out.push(ch);
                i += 1;
            }
        }
    }
    out
}

/// A polyline of the old kind while its vertices are being read.
struct OldPolyline {
    /// Drawn in the mirror (the extrusion of the `POLYLINE` points down).
    mirrored: bool,
    layer: String,
    color: Option<String>,
    closed: bool,
    /// A mesh: its vertices are read and left out.
    skip: bool,
    verts: Vec<(f64, f64, f64)>,
}

struct Reader<'a> {
    opts: &'a ReadOptions,
    col: Collector,
    /// The millimetres of a drawing unit.
    unit: f64,
    in_header: bool,
    in_entities: bool,
    in_blocks: bool,
    old: Option<OldPolyline>,
    nodes: usize,
    /// The blocks defined so far, by name in capitals.
    blocks: HashMap<String, Rc<Block>>,
    /// The block whose definition is being read.
    current_block: Option<(String, Block)>,
    /// What turns the geometry of a block into the place where it is drawn (the identity outside of a block).
    xf: Xf,
    /// The layer and the colour of the `INSERT` being drawn, taken by the entities of its block that are on layer 0 or have no colour.
    inherit: Option<(String, Option<String>)>,
    /// How many blocks deep the entity being read is.
    depth: usize,
    /// How many measurements of the drawing (`DIMENSION`) were left out.
    dimensions: usize,
    in_tables: bool,
    /// The layers of the table that are switched off (negative colour) and the frozen ones, by name in capitals.
    off_layers: HashSet<String>,
    frozen_layers: HashSet<String>,
    /// How many entities were left out because the drawing does not show them.
    hidden: usize,
}

impl Reader<'_> {
    fn tol(&self) -> f64 {
        self.opts.tolerance_mm
    }

    fn max_seg(&self) -> usize {
        self.opts.limits.max_curve_segments
    }

    fn layer_and_color(&self, g: &[Group]) -> (String, Option<String>) {
        let layer = text(g, 8)
            .filter(|l| !l.is_empty())
            .unwrap_or_else(|| "0".to_string());
        let true_color = float(g, 420)
            .filter(|v| (0.0..=16_777_215.0).contains(v))
            .map(|v| format!("#{:06x}", v as u32));
        let color = true_color.or_else(|| float(g, 62).and_then(|v| aci_color(v as i64)));
        (layer, color)
    }

    /// Whether the entity is drawn in the mirror (its extrusion points down), which changes the side of the x axis.
    fn mirrored(g: &[Group]) -> bool {
        float(g, 230).is_some_and(|z| z < 0.0)
    }

    /// Whether the program that drew the file does not show this entity: invisible (60), in paper space (67), or on a layer that is off or frozen. An `INSERT` on a layer that
    /// is only off still draws what its block has on other layers, so it is not left out for that.
    fn not_shown(&self, g: &[Group], kind: &str, layer: &str) -> bool {
        let name = layer.to_uppercase();
        float(g, 60) == Some(1.0)
            || float(g, 67) == Some(1.0)
            || self.frozen_layers.contains(&name)
            || (kind != "INSERT" && self.off_layers.contains(&name))
    }

    /// Runs `draw` with what it emits mirrored about the y axis, for an entity whose extrusion points down.
    fn in_mirror(
        &mut self,
        mirrored: bool,
        draw: impl FnOnce(&mut Self) -> Result<(), String>,
    ) -> Result<(), String> {
        let outer = self.xf;
        if mirrored {
            self.xf = compose(&outer, &[-1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
        }
        let done = draw(self);
        self.xf = outer;
        done
    }

    fn handle(&mut self, g: &[Group]) -> Result<(), String> {
        let Some(&(0, kind)) = g.first() else {
            return Ok(());
        };
        let kind = kind.trim().to_ascii_uppercase();
        match kind.as_str() {
            "SECTION" => {
                let name = text(g, 2).unwrap_or_default().to_ascii_uppercase();
                self.in_header = name == "HEADER";
                self.in_entities = name == "ENTITIES";
                self.in_blocks = name == "BLOCKS";
                self.in_tables = name == "TABLES";
                if self.in_header {
                    for w in g.windows(2) {
                        if w[0].0 == 9
                            && w[0].1.trim().eq_ignore_ascii_case("$INSUNITS")
                            && w[1].0 == 70
                        {
                            if let Ok(code) = w[1].1.trim().parse::<i64>() {
                                self.unit = insunits_mm(code, self.opts.dxf_unit_mm);
                            }
                        }
                    }
                }
                return Ok(());
            }
            "ENDSEC" => {
                self.finish_old()?;
                self.in_header = false;
                self.in_entities = false;
                self.in_blocks = false;
                self.in_tables = false;
                self.current_block = None;
                return Ok(());
            }
            _ => {}
        }
        if self.in_tables && kind == "LAYER" {
            if let Some(name) = text(g, 2) {
                if float(g, 62).is_some_and(|c| c < 0.0) {
                    self.off_layers.insert(name.to_uppercase());
                }
                if float(g, 70).is_some_and(|f| (f as i64) & 1 == 1) {
                    self.frozen_layers.insert(name.to_uppercase());
                }
            }
            return Ok(());
        }
        if self.in_blocks {
            let u = self.unit;
            match kind.as_str() {
                "BLOCK" => {
                    let name = text(g, 2).unwrap_or_default().to_ascii_uppercase();
                    let base = (
                        float(g, 10).unwrap_or(0.0) * u,
                        float(g, 20).unwrap_or(0.0) * u,
                    );
                    self.current_block = Some((
                        name,
                        Block {
                            base,
                            entities: Vec::new(),
                        },
                    ));
                }
                "ENDBLK" => {
                    if let Some((name, block)) = self.current_block.take() {
                        if self.blocks.len() >= MAX_BLOCKS {
                            return Err(format!("the file defines more than {MAX_BLOCKS} blocks"));
                        }
                        self.blocks.insert(name, Rc::new(block));
                    }
                }
                _ => {
                    if let Some((_, block)) = self.current_block.as_mut() {
                        block
                            .entities
                            .push(g.iter().map(|(c, v)| (*c, (*v).to_string())).collect());
                    }
                }
            }
            return Ok(());
        }
        if !self.in_entities {
            return Ok(());
        }
        self.entity(g)
    }

    /// One entity of the drawing, or of a block that an `INSERT` draws.
    fn entity(&mut self, g: &[Group]) -> Result<(), String> {
        let Some(&(0, kind)) = g.first() else {
            return Ok(());
        };
        let kind = kind.trim().to_ascii_uppercase();
        self.nodes += 1;
        self.col.tick()?;
        if self.nodes > self.opts.limits.max_nodes {
            return Err(format!(
                "the file has more than {} entities (max_nodes)",
                self.opts.limits.max_nodes
            ));
        }
        match kind.as_str() {
            "VERTEX" => return self.old_vertex(g),
            "SEQEND" => return self.finish_old(),
            _ => self.finish_old()?,
        }
        // an entity of the drawing is an object, named by its handle; the entities of a block that an `INSERT` draws are parts of the object of the `INSERT`
        if self.depth == 0 {
            let handle = text(g, 5)
                .filter(|h| !h.trim().is_empty())
                .map(|h| format!("h{}", h.trim()));
            self.col.begin_object("e", handle.as_deref(), None);
        }
        let (layer, color) = self.layer_and_color(g);
        let (layer, color) = self.inherited(layer, color);
        if self.not_shown(g, &kind, &layer) {
            self.hidden += 1;
            // the vertices of a hidden polyline of the old kind are read and left out with it
            if kind == "POLYLINE" {
                self.old = Some(OldPolyline {
                    mirrored: false,
                    layer,
                    color,
                    closed: false,
                    skip: true,
                    verts: Vec::new(),
                });
            }
            return Ok(());
        }
        let u = self.unit;
        let (tol, max) = (self.tol(), self.max_seg());
        let mirror = Self::mirrored(g);
        let flip = |x: f64| if mirror { -x } else { x };
        // an extrusion that leans (not straight up or down) puts the entity on a plane of its own, which is not worked out here
        let flat_entity = matches!(
            kind.as_str(),
            "ARC" | "CIRCLE" | "LWPOLYLINE" | "POLYLINE" | "HATCH" | "SOLID" | "INSERT"
        );
        if flat_entity
            && [210, 220]
                .iter()
                .any(|&c| float(g, c).is_some_and(|v| v.abs() > 1e-6))
        {
            self.col.warn(TILTED_EXTRUSION);
        }
        match kind.as_str() {
            "LINE" => {
                let (Some(x1), Some(y1), Some(x2), Some(y2)) =
                    (float(g, 10), float(g, 20), float(g, 11), float(g, 21))
                else {
                    self.col.warn("a LINE without its points was skipped");
                    return Ok(());
                };
                self.emit(
                    &layer,
                    color.as_deref(),
                    vec![(x1 * u, y1 * u), (x2 * u, y2 * u)],
                    false,
                )?;
            }
            "LWPOLYLINE" => {
                let mut verts: Vec<(f64, f64, f64)> = Vec::new();
                for &(code, value) in g {
                    let Ok(v) = value.trim().parse::<f64>() else {
                        continue;
                    };
                    match code {
                        10 => verts.push((flip(v) * u, 0.0, 0.0)),
                        20 => {
                            if let Some(last) = verts.last_mut() {
                                last.1 = v * u;
                            }
                        }
                        42 => {
                            if let Some(last) = verts.last_mut() {
                                last.2 = if mirror { -v } else { v };
                            }
                        }
                        _ => {}
                    }
                }
                let closed = float(g, 70).is_some_and(|f| (f as i64) & 1 == 1);
                self.push_poly(&layer, color.as_deref(), &verts, closed)?;
            }
            "POLYLINE" => {
                let flags = float(g, 70).unwrap_or(0.0) as i64;
                if flags & (16 | 64) != 0 {
                    self.col.warn("a POLYLINE that is a mesh was skipped");
                    self.old = Some(OldPolyline {
                        mirrored: false,
                        layer,
                        color,
                        closed: false,
                        skip: true,
                        verts: Vec::new(),
                    });
                    return Ok(());
                }
                self.old = Some(OldPolyline {
                    // the points of a 3D polyline are not in the plane of an extrusion
                    mirrored: mirror && flags & 8 == 0,
                    layer,
                    color,
                    closed: flags & 1 == 1,
                    skip: false,
                    verts: Vec::new(),
                });
            }
            "ARC" | "CIRCLE" => {
                let (Some(cx), Some(cy), Some(r)) = (float(g, 10), float(g, 20), float(g, 40))
                else {
                    self.col.warn(format!(
                        "a {kind} without its centre and radius was skipped"
                    ));
                    return Ok(());
                };
                let (centre, r) = ((flip(cx) * u, cy * u), r * u);
                if r <= 0.0 {
                    self.col
                        .warn(format!("a {kind} with no radius was skipped"));
                    return Ok(());
                }
                if kind == "CIRCLE" {
                    let mut pts = vec![(centre.0 + r, centre.1)];
                    pts.extend(circle_arc(centre, r, 0.0, TAU, tol, max));
                    self.emit(&layer, color.as_deref(), pts, true)?;
                } else {
                    let (mut a0, mut a1) =
                        (float(g, 50).unwrap_or(0.0), float(g, 51).unwrap_or(360.0));
                    if mirror {
                        (a0, a1) = (180.0 - a1, 180.0 - a0);
                    }
                    let mut sweep = wrap_degrees(a1 - a0);
                    if sweep == 0.0 {
                        sweep = 360.0;
                    }
                    let start = wrap_degrees(a0).to_radians();
                    let mut pts = vec![(centre.0 + r * start.cos(), centre.1 + r * start.sin())];
                    pts.extend(circle_arc(centre, r, start, sweep.to_radians(), tol, max));
                    self.emit(&layer, color.as_deref(), pts, false)?;
                }
            }
            "SPLINE" => {
                let closed = float(g, 70).is_some_and(|f| (f as i64) & 1 == 1);
                let (pts, note) = self.spline(g, closed);
                if pts.len() < 2 {
                    self.col.warn("a SPLINE that cannot be read was skipped");
                    return Ok(());
                }
                if let Some(note) = note {
                    self.col.warn(note);
                }
                self.emit(&layer, color.as_deref(), pts, closed)?;
            }
            "ELLIPSE" => self.ellipse(g, &layer, color.as_deref())?,
            "INSERT" => self.insert(g, &layer, color.as_deref())?,
            "HATCH" => self.in_mirror(mirror, |r| r.hatch(g, &layer, color.as_deref()))?,
            "SOLID" | "TRACE" => {
                self.in_mirror(mirror, |r| r.solid(g, &layer, color.as_deref()))?
            }
            "TEXT" | "MTEXT" => self.text_entity(g, &kind, &layer, color.as_deref())?,
            // the value of an attribute of a block that was inserted: a text of its own, at its own place (bit 1 of its flags hides it)
            "ATTRIB" if float(g, 70).is_some_and(|v| (v as i64) & 1 == 1) => {}
            "ATTRIB" => self.text_entity(g, &kind, &layer, color.as_deref())?,
            // the definition of an attribute in a block: only a constant and visible one is part of every insert; the others give their value in an `ATTRIB`
            "ATTDEF" if self.depth > 0 => {
                if float(g, 70).is_some_and(|v| (v as i64) & 3 == 2) {
                    self.text_entity(g, &kind, &layer, color.as_deref())?;
                }
            }
            "DIMENSION" | "ARC_DIMENSION" | "LARGE_RADIAL_DIMENSION" => self.dimensions += 1,
            other => self.col.warn(format!(
                "{other} entities are not supported and were skipped"
            )),
        }
        Ok(())
    }

    /// A `TEXT` or an `MTEXT`: its letters are drawn with the font of strokes of the program (capitals and its own shapes) at the place, the height (of a capital), the rotation and the
    /// alignment that the entity gives (a `TEXT` also its width factor). The font, the style and the formatting of the file are not used, and that is said in a note; a character that
    /// the font has not is left blank. A `TEXT` that is aligned or fitted runs between its two points (the first scales the letters, the second only their width) and one in the middle is centred on its second point; one with no place or height, and a text with nothing to draw are skipped with a note.
    fn text_entity(
        &mut self,
        g: &[Group],
        kind: &str,
        layer: &str,
        color: Option<&str>,
    ) -> Result<(), String> {
        let mtext = kind == "MTEXT";
        let u = self.unit;
        let raw: String = if mtext {
            // the pieces of 250 characters come first (code 3) and the last piece (code 1) ends the text
            g.iter()
                .filter(|(c, _)| *c == 3 || *c == 1)
                .map(|(_, v)| *v)
                .collect()
        } else {
            text(g, 1).unwrap_or_default()
        };
        let plain = if mtext {
            text_plain(&mtext_plain(&raw))
        } else {
            text_plain(&raw)
        };
        let (Some(x), Some(y)) = (float(g, 10), float(g, 20)) else {
            self.col
                .warn(format!("{kind} without its place was skipped"));
            return Ok(());
        };
        let Some(height) = float(g, 40).filter(|h| *h > 0.0) else {
            self.col
                .warn(format!("{kind} without a height was skipped"));
            return Ok(());
        };
        // across: 0 left, 1 centre, 2 right; down: 0 top, 1 middle, 2 bottom (a baseline is the bottom: the font has no letters that hang below it)
        // a `TEXT` that is aligned (3) or fitted (5) runs from its first point to its second: the first one stretches the whole letters, the second one only their width
        let justification = float(g, 72).map_or(0, |v| v as i64);
        let between = !mtext && (justification == 3 || justification == 5);
        let (across, down, moved) = if mtext {
            let a = float(g, 71).map_or(1, |v| v as i64).clamp(1, 9) - 1;
            (a % 3, a / 3, false)
        } else {
            let h = justification;
            // the vertical justification of an attribute is in another group than that of a text
            let group = if kind == "TEXT" { 73 } else { 74 };
            let v = float(g, group).map_or(0, |v| v as i64);
            if !(0..=5).contains(&h) || !(0..=3).contains(&v) || (h > 2 && v != 0) {
                self.col.warn(format!(
                    "TEXT with a justification that does not exist ({h} {v}) was skipped"
                ));
                return Ok(());
            }
            let down = match v {
                3 => 0,
                2 => 1,
                _ => 2,
            };
            match h {
                // the baseline from the first point to the second
                3 | 5 => (0, 2, false),
                // in the middle of its second point, across and down
                4 => (1, 1, true),
                _ => (h, down, h != 0 || v != 0),
            }
        };
        let (px, py) = if moved {
            (float(g, 11).unwrap_or(x), float(g, 21).unwrap_or(y))
        } else {
            (x, y)
        };
        let align = match across {
            0 => TextAlign::Left,
            1 => TextAlign::Centre,
            _ => TextAlign::Right,
        };
        let factor = if mtext {
            1.0
        } else {
            float(g, 41).filter(|f| *f > 0.0).unwrap_or(1.0)
        };
        let mut drawn = match crate::text::for_drawing(&plain, height * u, factor, align) {
            Ok(d) => d,
            Err(why) => {
                self.col.warn(format!(
                    "{kind} that the stroke font cannot draw was skipped: {why}"
                ));
                return Ok(());
            }
        };
        // the length and the direction of an aligned or fitted text are those of the line between its two points
        let mut span = None;
        if between {
            let (Some(x2), Some(y2)) = (float(g, 11), float(g, 21)) else {
                self.col
                    .warn("TEXT that is aligned or fitted without its second point was skipped");
                return Ok(());
            };
            let (dx, dy) = ((x2 - x) * u, (y2 - y) * u);
            let length = dx.hypot(dy);
            if !(length > 0.0 && length.is_finite() && drawn.width > 0.0) {
                self.col
                    .warn("TEXT that is aligned or fitted between two equal points was skipped");
                return Ok(());
            }
            let k = length / drawn.width;
            // aligned: the height follows the width; fitted: the height stays
            let ky = if justification == 3 { k } else { 1.0 };
            for p in drawn.strokes.iter_mut().flatten() {
                *p = (p.0 * k, p.1 * ky);
            }
            drawn.width = length;
            drawn.height *= ky;
            span = Some(dy.atan2(dx));
        }
        let rotation = if let Some(angle) = span {
            angle
        } else if mtext {
            match (float(g, 11), float(g, 21)) {
                (Some(dx), Some(dy)) if dx != 0.0 || dy != 0.0 => dy.atan2(dx),
                _ => float(g, 50).unwrap_or(0.0),
            }
        } else {
            float(g, 50).unwrap_or(0.0).to_radians()
        };
        let (sin, cos) = rotation.sin_cos();
        let mirror = Self::mirrored(g);
        let (ox, oy) = (
            -drawn.width * across as f64 / 2.0,
            -drawn.height * (2 - down) as f64 / 2.0,
        );
        for stroke in &drawn.strokes {
            if stroke.len() < 2 {
                continue;
            }
            let pts: Vec<Pt> = stroke
                .iter()
                .map(|&(gx, gy)| {
                    let (lx, ly) = (gx + ox, gy + oy);
                    let wx = px * u + lx * cos - ly * sin;
                    let wy = py * u + lx * sin + ly * cos;
                    (if mirror { -wx } else { wx }, wy)
                })
                .collect();
            self.emit(layer, color, pts, false)?;
        }
        self.col.warn(
            "TEXT and MTEXT are drawn with the stroke font of the program (capitals, its own shapes): the font, the style and the formatting of the file are not used",
        );
        if drawn.blanked > 0 {
            self.col
                .warn("a character that the stroke font has not was left blank in a text");
        }
        Ok(())
    }

    /// A `SOLID` or a `TRACE`: three or four corners (the file gives the third and the fourth in the order of a bow tie) become a closed outline; a fourth corner equal to the third is a triangle.
    fn solid(&mut self, g: &[Group], layer: &str, color: Option<&str>) -> Result<(), String> {
        let u = self.unit;
        let corner = |x: i32, y: i32| Some((float(g, x)? * u, float(g, y)? * u));
        let (Some(a), Some(b), Some(c)) = (corner(10, 20), corner(11, 21), corner(12, 22)) else {
            self.col.warn("a SOLID without three corners was skipped");
            return Ok(());
        };
        let d = corner(13, 23).unwrap_or(c);
        let pts = if dist2(c, d) < 1e-18 {
            vec![a, b, c]
        } else {
            vec![a, b, d, c]
        };
        self.emit(layer, color, pts, true)
    }

    /// A `HATCH`: the outlines of its boundary paths are drawn as closed shapes (a polyline path, or edges that are lines, arcs of a circle or of an ellipse and splines, chained one after the other). The pattern that
    /// fills the area is drawn only when `dxf_hatch_fill` is on, and an edge that cannot be read is skipped, each with a note.
    fn hatch(&mut self, g: &[Group], layer: &str, color: Option<&str>) -> Result<(), String> {
        let u = self.unit;
        let (tol, max) = (self.tol(), self.max_seg());
        let Some(start) = g.iter().position(|(c, _)| *c == 91) else {
            self.col.warn("HATCH without boundary paths was skipped");
            return Ok(());
        };
        let count = g[start].1.trim().parse::<usize>().unwrap_or(0).min(10_000);
        let mut i = start + 1;
        let mut drawn = 0usize;
        let mut lost_edges = false;
        // the closed outlines, in the units of the file, for the lines of the pattern
        let mut loops: Vec<Vec<Pt>> = Vec::new();
        for _ in 0..count {
            while i < g.len() && g[i].0 != 92 {
                i += 1;
            }
            let Some(&(_, flag)) = g.get(i) else { break };
            let flag = flag.trim().parse::<i64>().unwrap_or(0);
            i += 1;
            if flag & 2 != 0 {
                // a polyline path: is-closed (73), the number of vertices (93) and then the vertices
                let mut closed = true;
                while i < g.len() && g[i].0 != 93 {
                    if g[i].0 == 73 {
                        closed = g[i].1.trim() != "0";
                    }
                    i += 1;
                }
                i += 1;
                let mut verts: Vec<(f64, f64, f64)> = Vec::new();
                while i < g.len() && !matches!(g[i].0, 92 | 97 | 75) {
                    let v = g[i].1.trim().parse::<f64>().unwrap_or(f64::NAN);
                    match g[i].0 {
                        10 if v.is_finite() => verts.push((v * u, 0.0, 0.0)),
                        20 if v.is_finite() => {
                            if let Some(last) = verts.last_mut() {
                                last.1 = v * u;
                            }
                        }
                        42 if v.is_finite() => {
                            if let Some(last) = verts.last_mut() {
                                last.2 = v;
                            }
                        }
                        _ => {}
                    }
                    i += 1;
                }
                if verts.len() >= 2 {
                    let pts = self.poly_points(&verts, closed);
                    loops.push(pts.clone());
                    self.emit(layer, color, pts, closed)?;
                    drawn += 1;
                }
                continue;
            }
            // a path of edges
            while i < g.len() && g[i].0 != 93 {
                i += 1;
            }
            let edges = g
                .get(i)
                .and_then(|(_, v)| v.trim().parse::<usize>().ok())
                .unwrap_or(0)
                .min(100_000);
            i += 1;
            let mut pts: Vec<Pt> = Vec::new();
            for _ in 0..edges {
                while i < g.len() && g[i].0 != 72 {
                    i += 1;
                }
                let Some(&(_, kind)) = g.get(i) else { break };
                i += 1;
                let mut j = i;
                while j < g.len() && !matches!(g[j].0, 72 | 97 | 92) {
                    j += 1;
                }
                let e = &g[i..j];
                i = j;
                match kind.trim() {
                    "1" => {
                        if let (Some(x1), Some(y1), Some(x2), Some(y2)) =
                            (float(e, 10), float(e, 20), float(e, 11), float(e, 21))
                        {
                            if pts.is_empty() {
                                pts.push((x1 * u, y1 * u));
                            }
                            pts.push((x2 * u, y2 * u));
                        }
                    }
                    "2" => {
                        if let (Some(cx), Some(cy), Some(r)) =
                            (float(e, 10), float(e, 20), float(e, 40))
                        {
                            let a0 = float(e, 50).unwrap_or(0.0);
                            let a1 = float(e, 51).unwrap_or(360.0);
                            let ccw = text(e, 73).is_none_or(|v| v != "0");
                            let (c, r) = ((cx * u, cy * u), r * u);
                            if r > 0.0 {
                                let mut sweep = wrap_degrees(if ccw { a1 - a0 } else { a0 - a1 });
                                if sweep == 0.0 {
                                    sweep = 360.0;
                                }
                                let sweep = if ccw { sweep } else { -sweep };
                                let first = a0.to_radians();
                                if pts.is_empty() {
                                    pts.push((c.0 + r * first.cos(), c.1 + r * first.sin()));
                                }
                                pts.extend(circle_arc(c, r, first, sweep.to_radians(), tol, max));
                            }
                        }
                    }
                    "3" | "4" => {
                        let curve = if kind.trim() == "3" {
                            self.ellipse_edge(e)
                        } else {
                            self.spline_edge(e)
                        };
                        match curve {
                            // the first point of a curve that follows another edge is the point where that one ended
                            Some(curve) => {
                                let joined = pts
                                    .last()
                                    .zip(curve.first())
                                    .is_some_and(|(&a, &b)| dist2(a, b) < 1e-12);
                                pts.extend(curve.into_iter().skip(usize::from(joined)));
                            }
                            None => lost_edges = true,
                        }
                    }
                    _ => lost_edges = true,
                }
            }
            if pts.len() >= 3 {
                if let (Some(&f), Some(&l)) = (pts.first(), pts.last()) {
                    if dist2(f, l) < 1e-12 {
                        pts.pop();
                    }
                }
                loops.push(pts.clone());
                self.emit(layer, color, pts, true)?;
                drawn += 1;
            }
        }
        if lost_edges {
            self.col
                .warn("HATCH edges that cannot be read (of ellipses, splines or another kind) were skipped");
        }
        if drawn == 0 {
            self.col
                .warn("HATCH with no boundary that can be read was skipped");
        } else if self.opts.dxf_hatch_fill {
            let lines = self.hatch_fill(g, &loops, layer, color)?;
            match lines {
                Some(n) => self.col.warn(format!(
                    "the outline of a HATCH was drawn ({drawn} path(s)) and so were {n} line(s) of its fill pattern, as dxf_hatch_fill is on: every one of them is burnt"
                )),
                None => self.col.warn(format!(
                    "the outline of a HATCH was drawn ({drawn} path(s)); its fill pattern is not, because it is a solid fill or has no lines that can be drawn"
                )),
            }
        } else {
            self.col.warn(format!(
                "the outline of a HATCH was drawn ({drawn} path(s)); its fill pattern is not"
            ));
        }
        Ok(())
    }

    /// The lines of the pattern of a `HATCH` inside its closed outlines, as open strokes of the layer of the hatch: for each line of the pattern definition (an angle, a base point, an
    /// offset between neighbouring lines and, maybe, the lengths of dashes and gaps), the family of parallel lines that crosses the outlines, cut where the outlines are crossed (the
    /// even-odd rule: an island inside a hole is filled again). A solid fill, a pattern with no line, a spacing under [`MIN_HATCH_SPACING_MM`] or more lines than
    /// [`MAX_HATCH_LINES`] (and any stroke past [`MAX_HATCH_STROKES`]) is left out with a note. `None` when nothing was drawn.
    fn hatch_fill(
        &mut self,
        g: &[Group],
        loops: &[Vec<Pt>],
        layer: &str,
        color: Option<&str>,
    ) -> Result<Option<usize>, String> {
        if float(g, 70) == Some(1.0) {
            return Ok(None);
        }
        let Some(at) = g.iter().position(|(c, _)| *c == 76) else {
            return Ok(None);
        };
        let tail = &g[at..];
        let kind = float(tail, 76).unwrap_or(1.0);
        let rotation = float(tail, 52).unwrap_or(0.0);
        let scale = float(tail, 41).unwrap_or(1.0);
        let u = self.unit;
        // the definition lines: 53 angle, 43 and 44 base point, 45 and 46 offset, 79 the number of dashes and each dash 49
        let mut defs: Vec<PatternLine> = Vec::new();
        if let Some(first) = tail.iter().position(|(c, _)| *c == 78) {
            let n = tail[first]
                .1
                .trim()
                .parse::<usize>()
                .unwrap_or(0)
                .min(MAX_PATTERN_LINES);
            let mut i = first + 1;
            for _ in 0..n {
                while i < tail.len() && tail[i].0 != 53 {
                    i += 1;
                }
                if i >= tail.len() {
                    break;
                }
                let mut j = i + 1;
                while j < tail.len() && !matches!(tail[j].0, 53 | 98 | 450 | 451) {
                    j += 1;
                }
                let d = &tail[i..j];
                let num = |code: i32| float(d, code).unwrap_or(0.0);
                defs.push(PatternLine {
                    angle: num(53),
                    base: (num(43) * u, num(44) * u),
                    offset: (num(45) * u, num(46) * u),
                    dashes: d
                        .iter()
                        .filter(|(c, _)| *c == 49)
                        .filter_map(|(_, v)| v.trim().parse::<f64>().ok())
                        .filter(|v| v.is_finite())
                        .map(|v| v * u)
                        .collect(),
                });
                i = j;
            }
        }
        // a user-defined pattern has an angle and a spacing and no definition lines
        let (rotation, scale) = if defs.is_empty() && kind == 0.0 {
            defs.push(PatternLine {
                angle: rotation,
                base: (0.0, 0.0),
                offset: (0.0, scale * u),
                dashes: Vec::new(),
            });
            (0.0, 1.0)
        } else {
            (rotation, scale)
        };
        if defs.is_empty() || !(scale.is_finite() && scale > 0.0) {
            return Ok(None);
        }
        let mut emitted = 0usize;
        let mut too_dense = false;
        let mut too_many = false;
        'defs: for d in &defs {
            let theta = (d.angle + rotation).to_radians();
            let (dir, norm) = ((theta.cos(), theta.sin()), (-theta.sin(), theta.cos()));
            let rot = rotation.to_radians();
            let base = (d.base.0 * scale, d.base.1 * scale);
            let pb = (
                base.0 * rot.cos() - base.1 * rot.sin(),
                base.0 * rot.sin() + base.1 * rot.cos(),
            );
            let (shift, spacing) = (d.offset.0 * scale, d.offset.1 * scale);
            if spacing.is_nan() || spacing.abs() < MIN_HATCH_SPACING_MM {
                too_dense = true;
                continue;
            }
            let dashes: Vec<f64> = d.dashes.iter().map(|v| v * scale).collect();
            let period: f64 = dashes.iter().map(|v| v.abs()).sum();
            let along = |p: Pt, q: Pt| (p.0 - q.0) * dir.0 + (p.1 - q.1) * dir.1;
            let across = |p: Pt, q: Pt| (p.0 - q.0) * norm.0 + (p.1 - q.1) * norm.1;
            let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
            for p in loops.iter().flatten() {
                let c = across(*p, pb);
                lo = lo.min(c);
                hi = hi.max(c);
            }
            if !(lo.is_finite() && hi.is_finite()) {
                continue;
            }
            let (k_a, k_b) = (lo / spacing, hi / spacing);
            let (k_first, k_last) = (k_a.min(k_b).ceil(), k_a.max(k_b).floor());
            if k_last < k_first {
                continue;
            }
            if k_last - k_first + 1.0 > MAX_HATCH_LINES as f64 {
                too_many = true;
                continue;
            }
            let mut k = k_first as i64;
            while k as f64 <= k_last {
                let q = (
                    pb.0 + k as f64 * (shift * dir.0 + spacing * norm.0),
                    pb.1 + k as f64 * (shift * dir.1 + spacing * norm.1),
                );
                k += 1;
                // where the line crosses the outlines, along the line
                let mut ts: Vec<f64> = Vec::new();
                for poly in loops {
                    for (i, a) in poly.iter().enumerate() {
                        let b = poly[(i + 1) % poly.len()];
                        let (d1, d2) = (across(*a, q), across(b, q));
                        if (d1 < 0.0) != (d2 < 0.0) {
                            let s = d1 / (d1 - d2);
                            let p = (a.0 + s * (b.0 - a.0), a.1 + s * (b.1 - a.1));
                            ts.push(along(p, q));
                        }
                    }
                }
                ts.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
                for &[t0, t1] in ts.as_chunks::<2>().0 {
                    if t1 - t0 < 1e-9 {
                        continue;
                    }
                    let mut pieces: Vec<(f64, f64)> = Vec::new();
                    if dashes.is_empty() || period < 1e-6 {
                        pieces.push((t0, t1));
                    } else {
                        if (t1 - t0) / period > 100_000.0 {
                            too_many = true;
                            continue;
                        }
                        let mut m = (t0 / period).floor();
                        while m * period < t1 {
                            let mut pos = m * period;
                            for len in &dashes {
                                if *len > 0.0 {
                                    let (a, b) = (pos.max(t0), (pos + len).min(t1));
                                    if b - a > 1e-9 {
                                        pieces.push((a, b));
                                    }
                                }
                                pos += len.abs();
                            }
                            m += 1.0;
                        }
                    }
                    for (a, b) in pieces {
                        if emitted >= MAX_HATCH_STROKES {
                            too_many = true;
                            break 'defs;
                        }
                        let pts = vec![
                            (q.0 + a * dir.0, q.1 + a * dir.1),
                            (q.0 + b * dir.0, q.1 + b * dir.1),
                        ];
                        self.emit(layer, color, pts, false)?;
                        emitted += 1;
                    }
                }
            }
        }
        if too_dense {
            self.col.warn(format!(
                "a line of the fill pattern of a HATCH is closer to its neighbours than {MIN_HATCH_SPACING_MM} mm and was left out"
            ));
        }
        if too_many {
            self.col.warn(format!(
                "the fill pattern of a HATCH has more than {MAX_HATCH_LINES} lines or {MAX_HATCH_STROKES} strokes, or dashes shorter than a hundred-thousandth of the line: what is over was left out"
            ));
        }
        Ok((emitted > 0).then_some(emitted))
    }

    /// Puts a shape in the drawing, moved by the transform of the block that is being drawn.
    /// An edge of a hatch that is an arc of an ellipse: the centre, the end of the major axis (relative to it), the ratio and the start and end angles (degrees, counted the other way
    /// round when the edge is clockwise). The angles are those seen from the centre, which the parameter of the ellipse is worked out from.
    fn ellipse_edge(&self, e: &[Group]) -> Option<Vec<Pt>> {
        let u = self.unit;
        let (cx, cy) = (float(e, 10)? * u, float(e, 20)? * u);
        let m = (float(e, 11)? * u, float(e, 21)? * u);
        let ratio = float(e, 40).filter(|r| *r > 0.0 && *r <= 1.0)?;
        let major = m.0.hypot(m.1);
        if !(major > 0.0 && major.is_finite() && cx.is_finite() && cy.is_finite()) {
            return None;
        }
        let ccw = text(e, 73).is_none_or(|v| v != "0");
        let a0 = float(e, 50).unwrap_or(0.0);
        let mut turn = wrap_degrees(float(e, 51).unwrap_or(360.0) - a0);
        if turn == 0.0 {
            turn = 360.0;
        }
        let param = |degrees: f64| {
            let (sin, cos) = degrees.to_radians().sin_cos();
            (sin / ratio).atan2(cos)
        };
        let t0 = param(a0);
        let sweep = if turn >= 360.0 {
            TAU
        } else {
            let s = (param(a0 + turn) - t0).rem_euclid(TAU);
            if s <= 1e-12 {
                TAU
            } else {
                s
            }
        };
        let side = if ccw { 1.0 } else { -1.0 };
        let minor = (-m.1 * ratio, m.0 * ratio);
        let step = if major > self.tol() {
            2.0 * (1.0 - self.tol() / major).acos()
        } else {
            std::f64::consts::PI
        };
        let pieces = ((sweep / step).ceil() as usize).clamp(8, self.max_seg().max(8));
        Some(
            (0..=pieces)
                .map(|k| {
                    let t = side * (t0 + sweep * k as f64 / pieces as f64);
                    (
                        cx + t.cos() * m.0 + t.sin() * minor.0,
                        cy + t.cos() * m.1 + t.sin() * minor.1,
                    )
                })
                .collect(),
        )
    }

    /// An edge of a hatch that is a spline: its degree (94), knots (40), control points (10, 20) and weights (42). `None` when they do not fit together.
    fn spline_edge(&self, e: &[Group]) -> Option<Vec<Pt>> {
        let u = self.unit;
        let degree = float(e, 94).filter(|d| (1.0..=32.0).contains(d))? as usize;
        let ctrl: Vec<Pt> = all_floats(e, 10)
            .into_iter()
            .zip(all_floats(e, 20))
            .map(|(x, y)| (x * u, y * u))
            .collect();
        let knots = all_floats(e, 40);
        let n = ctrl.len();
        if n <= degree
            || n > 100_000
            || knots.len() != n + degree + 1
            || !knots.windows(2).all(|w| w[0] <= w[1])
            || knots[n] <= knots[degree]
        {
            return None;
        }
        let w = all_floats(e, 42);
        let weights = if w.len() == n && w.iter().all(|v| *v > 0.0) {
            w
        } else {
            vec![1.0; n]
        };
        let (t0, t1) = (knots[degree], knots[n]);
        let pieces = (n * 16).clamp(8, self.max_seg().max(8));
        Some(
            (0..=pieces)
                .map(|k| {
                    let t = if k == pieces {
                        t1
                    } else {
                        t0 + (t1 - t0) * k as f64 / pieces as f64
                    };
                    de_boor(&ctrl, &weights, &knots, degree, t)
                })
                .collect(),
        )
    }

    fn emit(
        &mut self,
        layer: &str,
        color: Option<&str>,
        pts: Vec<Pt>,
        closed: bool,
    ) -> Result<(), String> {
        let pts = if self.xf == IDENTITY {
            pts
        } else {
            pts.into_iter().map(|p| apply(&self.xf, p)).collect()
        };
        self.col.push(layer, color, pts, closed)
    }

    /// The layer and the colour of an entity of a block: layer 0 and no colour mean the ones of the `INSERT`.
    fn inherited(&self, layer: String, color: Option<String>) -> (String, Option<String>) {
        match &self.inherit {
            Some((l, c)) => (
                if layer == "0" { l.clone() } else { layer },
                color.or_else(|| c.clone()),
            ),
            None => (layer, color),
        }
    }

    /// An `ELLIPSE`: the centre and the end of the major axis (relative to the centre) are in the world, the ratio is minor over major and the parameters are the angles (radians) of the
    /// circle it is drawn from; a whole ellipse closes on itself.
    fn ellipse(&mut self, g: &[Group], layer: &str, color: Option<&str>) -> Result<(), String> {
        let u = self.unit;
        let (Some(cx), Some(cy), Some(mx), Some(my)) =
            (float(g, 10), float(g, 20), float(g, 11), float(g, 21))
        else {
            self.col
                .warn("an ELLIPSE without its centre and major axis was skipped");
            return Ok(());
        };
        let ratio = float(g, 40).filter(|r| *r > 0.0 && *r <= 1.0);
        let major = (mx * u).hypot(my * u);
        let Some(ratio) = ratio.filter(|_| major > 0.0) else {
            self.col
                .warn("an ELLIPSE with no usable ratio or major axis was skipped");
            return Ok(());
        };
        let (c, m) = ((cx * u, cy * u), (mx * u, my * u));
        // the minor axis is the major one turned a quarter turn about the normal of the ellipse, which points down when the extrusion does
        let minor = if Self::mirrored(g) {
            (m.1 * ratio, -m.0 * ratio)
        } else {
            (-m.1 * ratio, m.0 * ratio)
        };
        let t0 = float(g, 41).unwrap_or(0.0);
        let t1 = float(g, 42).unwrap_or(TAU);
        let mut sweep = (t1 - t0) % TAU;
        if sweep <= 1e-12 {
            sweep += TAU;
        }
        let full = (sweep - TAU).abs() < 1e-9;
        let (tol, max) = (self.tol(), self.max_seg());
        let step = if major > tol {
            2.0 * (1.0 - tol / major).acos()
        } else {
            std::f64::consts::PI
        };
        let pieces = ((sweep / step).ceil() as usize).clamp(8, max.max(8));
        let mut pts: Vec<Pt> = (0..=pieces)
            .map(|k| {
                let t = t0 + sweep * k as f64 / pieces as f64;
                (
                    c.0 + t.cos() * m.0 + t.sin() * minor.0,
                    c.1 + t.cos() * m.1 + t.sin() * minor.1,
                )
            })
            .collect();
        if full {
            pts.pop();
        }
        self.emit(layer, color, pts, full)
    }

    /// An `INSERT`: the entities of its block drawn at its place, scale and rotation, as many times as its columns and rows say.
    fn insert(&mut self, g: &[Group], layer: &str, color: Option<&str>) -> Result<(), String> {
        let u = self.unit;
        let name = text(g, 2).unwrap_or_default();
        let Some(block) = self.blocks.get(&name.to_ascii_uppercase()).cloned() else {
            self.col.warn(format!(
                "INSERT of the block {name}, which the file does not define, was skipped"
            ));
            return Ok(());
        };
        if self.depth >= self.opts.limits.max_depth {
            return Err(format!(
                "blocks are nested deeper than {} (max_depth)",
                self.opts.limits.max_depth
            ));
        }
        let (sx, sy) = (float(g, 41).unwrap_or(1.0), float(g, 42).unwrap_or(1.0));
        if sx == 0.0 || sy == 0.0 {
            self.col.warn(format!(
                "INSERT of the block {name} with a scale of 0 was skipped"
            ));
            return Ok(());
        }
        let count = |code: i32| float(g, code).map_or(1usize, |v| v.clamp(1.0, 1e9) as usize);
        let (cols, rows) = (count(70), count(71));
        if cols.saturating_mul(rows) > self.opts.limits.max_nodes {
            return Err(format!(
                "an INSERT of the block {name} repeats it more than {} times (max_nodes)",
                self.opts.limits.max_nodes
            ));
        }
        let (dx, dy) = (
            float(g, 44).unwrap_or(0.0) * u,
            float(g, 45).unwrap_or(0.0) * u,
        );
        let rotation = float(g, 50).unwrap_or(0.0).to_radians();
        let (sin, cos) = rotation.sin_cos();
        let ins = (
            float(g, 10).unwrap_or(0.0) * u,
            float(g, 20).unwrap_or(0.0) * u,
        );
        let flip: Xf = if Self::mirrored(g) {
            [-1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
        } else {
            IDENTITY
        };
        let owned_layer = layer.to_string();
        let owned_color = color.map(str::to_string);
        let (outer, outer_inherit) = (self.xf, self.inherit.take());
        self.inherit = Some((owned_layer, owned_color));
        self.depth += 1;
        let mut result = Ok(());
        'copies: for row in 0..rows {
            for col in 0..cols {
                // the spacing of an array is measured along the turned axes of the block
                let (ox, oy) = (col as f64 * dx, row as f64 * dy);
                let (px, py) = (ins.0 + ox * cos - oy * sin, ins.1 + ox * sin + oy * cos);
                let (a, b, c, d) = (cos * sx, sin * sx, -sin * sy, cos * sy);
                let local: Xf = [
                    a,
                    b,
                    c,
                    d,
                    px - (a * block.base.0 + c * block.base.1),
                    py - (b * block.base.0 + d * block.base.1),
                ];
                self.xf = compose(&outer, &compose(&flip, &local));
                for owned in &block.entities {
                    let groups: Vec<Group> = owned.iter().map(|(c, v)| (*c, v.as_str())).collect();
                    if let Err(e) = self.entity(&groups) {
                        result = Err(e);
                        break 'copies;
                    }
                }
                if let Err(e) = self.finish_old() {
                    result = Err(e);
                    break 'copies;
                }
            }
        }
        self.depth -= 1;
        self.xf = outer;
        self.inherit = outer_inherit;
        result
    }

    fn push_poly(
        &mut self,
        layer: &str,
        color: Option<&str>,
        verts: &[(f64, f64, f64)],
        closed: bool,
    ) -> Result<(), String> {
        if verts.len() < 2 {
            return Ok(());
        }
        let pts = self.poly_points(verts, closed);
        self.emit(layer, color, pts, closed)
    }

    /// The points of a polyline with bulges (the arcs cut into straight pieces), closed or not.
    fn poly_points(&self, verts: &[(f64, f64, f64)], closed: bool) -> Vec<Pt> {
        let (tol, max) = (self.tol(), self.max_seg());
        let mut pts: Vec<Pt> = vec![(verts[0].0, verts[0].1)];
        for w in verts.windows(2) {
            pts.extend(bulge_arc(
                (w[0].0, w[0].1),
                (w[1].0, w[1].1),
                w[0].2,
                tol,
                max,
            ));
        }
        if closed {
            let (last, first) = (verts[verts.len() - 1], verts[0]);
            pts.extend(bulge_arc(
                (last.0, last.1),
                (first.0, first.1),
                last.2,
                tol,
                max,
            ));
        }
        pts
    }

    fn old_vertex(&mut self, g: &[Group]) -> Result<(), String> {
        let u = self.unit;
        let Some(old) = self.old.as_mut() else {
            return Ok(());
        };
        if old.skip {
            return Ok(());
        }
        let flags = float(g, 70).unwrap_or(0.0) as i64;
        // a control point of a fitted curve is not on the curve
        if flags & 16 != 0 {
            return Ok(());
        }
        if let (Some(x), Some(y)) = (float(g, 10), float(g, 20)) {
            old.verts.push((x * u, y * u, float(g, 42).unwrap_or(0.0)));
        }
        Ok(())
    }

    fn finish_old(&mut self) -> Result<(), String> {
        if let Some(old) = self.old.take() {
            if !old.skip {
                self.in_mirror(old.mirrored, |r| {
                    r.push_poly(&old.layer, old.color.as_deref(), &old.verts, old.closed)
                })?;
            }
        }
        Ok(())
    }

    /// The points of a spline and what has to be said about them: the curve of its control points and knots (rational when it has weights), which is exact; with no usable knots, a
    /// smooth curve through its fit points; with neither, its control points joined with straight lines.
    fn spline(&self, g: &[Group], closed: bool) -> (Vec<Pt>, Option<&'static str>) {
        let u = self.unit;
        let pair = |cx: i32, cy: i32| -> Vec<Pt> {
            // the groups of one code come in order, and the x of a point is followed by its y
            let xs = all_floats(g, cx);
            let ys = all_floats(g, cy);
            xs.iter()
                .zip(ys.iter())
                .map(|(x, y)| (x * u, y * u))
                .collect()
        };
        let fit = pair(11, 21);
        let ctrl = pair(10, 20);
        let degree = float(g, 71).map_or(3, |d| d.max(1.0) as usize);
        let knots = all_floats(g, 40);
        let n = ctrl.len();
        let weights = {
            let w = all_floats(g, 41);
            if w.len() == n && w.iter().all(|v| *v > 0.0) {
                w
            } else {
                vec![1.0; n]
            }
        };
        let sorted = knots.windows(2).all(|w| w[0] <= w[1]);
        if n <= degree || knots.len() != n + degree + 1 || !sorted || knots[n] <= knots[degree] {
            if fit.len() >= 2 {
                let curve = curve_through(&fit, closed, self.tol(), self.max_seg());
                return (curve, Some(SPLINE_THROUGH_FIT_POINTS));
            }
            return (ctrl, Some(SPLINE_STRAIGHT));
        }
        let (t0, t1) = (knots[degree], knots[n]);
        let pieces = (n * 16).clamp(8, self.max_seg().max(8));
        let mut out = Vec::with_capacity(pieces + 1);
        for k in 0..=pieces {
            let t = if k == pieces {
                t1
            } else {
                t0 + (t1 - t0) * k as f64 / pieces as f64
            };
            out.push(de_boor(&ctrl, &weights, &knots, degree, t));
        }
        (out, None)
    }
}

/// The note of a spline that gives only the points it goes through.
pub const SPLINE_THROUGH_FIT_POINTS: &str = "a SPLINE with only fit points was drawn as a smooth curve through them: check its shape before cutting";

/// The note of an entity on a leaning plane.
pub const TILTED_EXTRUSION: &str = "an entity whose extrusion is tilted was drawn flat on the table: check its place and shape before cutting";

/// The note of a spline whose curve cannot be worked out.
pub const SPLINE_STRAIGHT: &str = "a SPLINE with no usable knots and no fit points was drawn as straight lines between its control points: check its shape before cutting";

/// A smooth curve (centripetal Catmull-Rom) that goes through every point, cut into pieces no farther than about `tol` from it and no more than `max` for each pair of points.
fn curve_through(fit: &[Pt], closed: bool, tol: f64, max: usize) -> Vec<Pt> {
    let mut pts: Vec<Pt> = fit.to_vec();
    pts.dedup_by(|a, b| dist(*a, *b) <= 1e-9);
    // a closed spline does not repeat its first point at the end
    if closed && pts.len() > 2 && dist(pts[0], pts[pts.len() - 1]) <= 1e-9 {
        pts.pop();
    }
    let n = pts.len();
    if n < 3 {
        return pts;
    }
    let mirror = |a: Pt, b: Pt| (2.0 * a.0 - b.0, 2.0 * a.1 - b.1);
    let spans = if closed { n } else { n - 1 };
    let mut out = vec![pts[0]];
    for k in 0..spans {
        let (p1, p2) = (pts[k], pts[(k + 1) % n]);
        let p0 = if closed || k > 0 {
            pts[(k + n - 1) % n]
        } else {
            mirror(p1, p2)
        };
        let p3 = if closed || k + 2 < n {
            pts[(k + 2) % n]
        } else {
            mirror(p2, p1)
        };
        let knot = |a: Pt, b: Pt| dist(a, b).sqrt().max(1e-6);
        let t1 = knot(p0, p1);
        let t2 = t1 + knot(p1, p2);
        let t3 = t2 + knot(p2, p3);
        let mix = |a: Pt, b: Pt, ta: f64, tb: f64, t: f64| {
            let f = (t - ta) / (tb - ta);
            (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f)
        };
        // the sagitta of a piece falls with the square of the number of pieces
        let pieces = ((dist(p1, p2) / tol.max(1e-3)).sqrt().ceil() as usize).clamp(4, max.max(4));
        for i in 1..=pieces {
            let t = t1 + (t2 - t1) * i as f64 / pieces as f64;
            let a1 = mix(p0, p1, 0.0, t1, t);
            let a2 = mix(p1, p2, t1, t2, t);
            let a3 = mix(p2, p3, t2, t3, t);
            let b1 = mix(a1, a2, 0.0, t2, t);
            let b2 = mix(a2, a3, t1, t3, t);
            out.push(mix(b1, b2, t1, t2, t));
        }
    }
    if closed {
        // the first point closes the shape by itself
        out.pop();
    }
    out
}

/// The point of a spline at the parameter `t` (the algorithm of de Boor, in homogeneous coordinates so that the weights are taken into account).
fn de_boor(ctrl: &[Pt], weights: &[f64], knots: &[f64], p: usize, t: f64) -> Pt {
    let n = ctrl.len();
    // the span: the last k with knots[k] <= t, from p to n - 1
    let mut k = p;
    while k + 1 < n && knots[k + 1] <= t {
        k += 1;
    }
    let mut d: Vec<[f64; 3]> = (0..=p)
        .map(|j| {
            let i = j + k - p;
            [ctrl[i].0 * weights[i], ctrl[i].1 * weights[i], weights[i]]
        })
        .collect();
    for r in 1..=p {
        for j in (r..=p).rev() {
            let left = knots[j + k - p];
            let right = knots[j + 1 + k - r];
            let den = right - left;
            let alpha = if den.abs() > 1e-300 {
                ((t - left) / den).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let previous = d[j - 1];
            for (value, before) in d[j].iter_mut().zip(previous) {
                *value = (1.0 - alpha) * before + alpha * *value;
            }
        }
    }
    let [x, y, w] = d[p];
    if w.abs() > 1e-300 {
        (x / w, y / w)
    } else {
        (x, y)
    }
}

/// Reads a DXF file (text form).
pub fn read_dxf(bytes: &[u8], opts: &ReadOptions) -> Result<Drawing, String> {
    opts.validate()?;
    if bytes.len() > opts.limits.max_file_bytes {
        return Err(format!(
            "the file is larger than {} bytes (max_file_bytes)",
            opts.limits.max_file_bytes
        ));
    }
    if bytes.starts_with(b"AutoCAD Binary DXF") {
        return Err("a binary DXF file is not supported: save it as a text DXF".to_string());
    }
    let text = crate::vector::decode_text(bytes)?;
    let mut rd = Reader {
        opts,
        col: Collector::new(Source::Dxf, opts.limits),
        unit: opts.dxf_unit_mm,
        in_header: false,
        in_entities: false,
        in_blocks: false,
        old: None,
        nodes: 0,
        blocks: HashMap::new(),
        current_block: None,
        xf: IDENTITY,
        inherit: None,
        depth: 0,
        dimensions: 0,
        in_tables: false,
        off_layers: HashSet::new(),
        frozen_layers: HashSet::new(),
        hidden: 0,
    };
    let mut lines = text.lines();
    let mut entity: Vec<Group> = Vec::new();
    let mut number = 0usize;
    let mut seen_group = false;
    let mut ended = false;
    while let Some(code_line) = lines.next() {
        number += 1;
        if code_line.trim().is_empty() && lines.clone().next().is_none() {
            break;
        }
        let code = code_line.trim().parse::<i32>().map_err(|_| {
            format!(
                "line {number}: a group code was expected, not '{}'",
                code_line.trim().chars().take(20).collect::<String>()
            )
        })?;
        let Some(value) = lines.next() else {
            return Err(format!(
                "line {number}: the file ends in the middle of a group"
            ));
        };
        number += 1;
        seen_group = true;
        if code == 0 {
            if !entity.is_empty() {
                rd.handle(&entity)?;
                entity.clear();
            }
            if value.trim().eq_ignore_ascii_case("EOF") {
                ended = true;
                break;
            }
        }
        entity.push((code, value));
    }
    if !ended && !entity.is_empty() {
        rd.handle(&entity)?;
    }
    rd.finish_old()?;
    if !seen_group {
        return Err("this is not a DXF file: it has no groups".to_string());
    }
    let mut drawing = rd.col.finish();
    if rd.dimensions > 0 {
        // said even when the list of notes is full: how much was left out must not be lost
        drawing
            .warnings
            .push(format!("{}{DIMENSIONS_NOTE_TAIL}", rd.dimensions));
    }
    if rd.hidden > 0 {
        drawing.warnings.push(format!(
            "{} entities that the drawing does not show (a layer switched off or frozen, invisible, or in paper space) were left out",
            rd.hidden
        ));
    }
    Ok(drawing)
}

/// How the note that counts the measurements left out ends (it begins with their number).
pub const DIMENSIONS_NOTE_TAIL: &str =
    " DIMENSION entities of the drawing were ignored: a measurement is never cut or engraved";

/// How many measurements (`DIMENSION`, `ARC_DIMENSION`, `LARGE_RADIAL_DIMENSION`) the reading of a drawing left out.
pub fn ignored_dimensions(drawing: &Drawing) -> usize {
    drawing
        .warnings
        .iter()
        .find_map(|w| w.strip_suffix(DIMENSIONS_NOTE_TAIL)?.parse().ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vector::dist;

    /// A DXF file with the groups of the entities between the markers of the section.
    fn entities(body: &str) -> String {
        format!("0\nSECTION\n2\nENTITIES\n{body}0\nENDSEC\n0\nEOF\n")
    }

    fn read(text: &str) -> Drawing {
        read_dxf(text.as_bytes(), &ReadOptions::default()).unwrap()
    }

    fn close(a: Pt, b: Pt) -> bool {
        dist(a, b) < 1e-9
    }

    #[test]
    fn what_the_drawing_does_not_show_is_left_out_and_counted() {
        let tables = "0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n0\nLAYER\n2\nOFF\n62\n-7\n70\n0\n0\nLAYER\n2\nIce\n62\n7\n70\n1\n0\nENDTAB\n0\nENDSEC\n";
        let line = |extra: &str| format!("0\nLINE\n{extra}10\n0\n20\n0\n11\n10\n21\n0\n");
        let body = [
            line("8\nOFF\n"),
            line("8\nICE\n"),
            line("60\n1\n"),
            line("67\n1\n"),
            "0\nPOLYLINE\n8\nOFF\n0\nVERTEX\n10\n0\n20\n0\n0\nVERTEX\n10\n5\n20\n5\n0\nSEQEND\n"
                .to_string(),
            line("8\nseen\n"),
        ]
        .concat();
        let d = read(&format!("{tables}{}", entities(&body)));
        assert_eq!(d.shapes.len(), 1, "{:?}", d.warnings);
        assert!(
            d.warnings
                .iter()
                .any(|w| w.starts_with("5 entities that the drawing does not show")),
            "{:?}",
            d.warnings
        );
    }

    #[test]
    fn a_mirrored_old_polyline_and_solid_are_on_the_side_of_the_light_polyline() {
        let light = read(&entities(
            "0\nLWPOLYLINE\n70\n1\n10\n10\n20\n0\n10\n20\n20\n0\n10\n20\n20\n10\n230\n-1\n",
        ));
        let old = read(&entities(
            "0\nPOLYLINE\n70\n1\n230\n-1\n0\nVERTEX\n10\n10\n20\n0\n0\nVERTEX\n10\n20\n20\n0\n0\nVERTEX\n10\n20\n20\n10\n0\nSEQEND\n",
        ));
        let solid = read(&entities(
            "0\nSOLID\n10\n10\n20\n0\n11\n20\n21\n0\n12\n20\n22\n10\n230\n-1\n",
        ));
        for d in [&light, &old, &solid] {
            assert!(
                d.shapes[0].pts.iter().all(|p| p.0 <= -10.0 + 1e-9),
                "{:?}",
                d.shapes[0].pts
            );
        }
    }

    #[test]
    fn a_line_keeps_its_points_and_its_layer() {
        let d = read(&entities(
            "0\nLINE\n8\nCut\n10\n0.0\n20\n0.0\n30\n0.0\n11\n10.0\n21\n5.0\n31\n0.0\n",
        ));
        assert_eq!(d.shapes.len(), 1);
        assert_eq!(d.shapes[0].pts, vec![(0.0, 0.0), (10.0, 5.0)]);
        assert_eq!(d.shapes[0].layer, "Cut");
        assert!(!d.shapes[0].closed);
    }

    #[test]
    fn a_closed_light_polyline_is_a_closed_shape() {
        let d = read(&entities("0\nLWPOLYLINE\n8\n0\n90\n4\n70\n1\n10\n0\n20\n0\n10\n10\n20\n0\n10\n10\n20\n10\n10\n0\n20\n10\n"));
        assert_eq!(d.shapes.len(), 1);
        assert_eq!(
            d.shapes[0].pts,
            vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]
        );
        assert!(d.shapes[0].closed);
    }

    #[test]
    fn a_bulge_makes_an_arc() {
        // from (0,0) to (10,0) with a bulge of 1: the half circle below the chord, of radius 5 about (5,0)
        let d = read(&entities(
            "0\nLWPOLYLINE\n8\n0\n90\n2\n70\n0\n10\n0\n20\n0\n42\n1\n10\n10\n20\n0\n",
        ));
        let pts = &d.shapes[0].pts;
        assert!(close(pts[0], (0.0, 0.0)) && close(*pts.last().unwrap(), (10.0, 0.0)));
        assert!(pts.len() > 10);
        for p in pts {
            assert!((dist(*p, (5.0, 0.0)) - 5.0).abs() < 1e-9);
            assert!(p.1 <= 1e-9);
        }
    }

    #[test]
    fn the_old_polyline_with_its_vertices_ends_at_seqend() {
        let d = read(&entities("0\nPOLYLINE\n8\nShape\n66\n1\n70\n1\n0\nVERTEX\n8\nShape\n10\n0\n20\n0\n0\nVERTEX\n8\nShape\n10\n6\n20\n0\n0\nVERTEX\n8\nShape\n10\n6\n20\n8\n0\nSEQEND\n8\nShape\n0\nLINE\n8\nOther\n10\n0\n20\n0\n11\n1\n21\n1\n"));
        assert_eq!(d.shapes.len(), 2);
        assert_eq!(d.shapes[0].pts, vec![(0.0, 0.0), (6.0, 0.0), (6.0, 8.0)]);
        assert!(d.shapes[0].closed);
        assert_eq!(d.shapes[0].layer, "Shape");
        assert_eq!(d.shapes[1].layer, "Other");
    }

    #[test]
    fn an_arc_runs_counterclockwise_from_its_start_angle_to_its_end_angle() {
        let d = read(&entities(
            "0\nARC\n8\n0\n10\n0\n20\n0\n40\n10\n50\n0\n51\n90\n",
        ));
        let pts = &d.shapes[0].pts;
        assert!(close(pts[0], (10.0, 0.0)));
        assert!(close(*pts.last().unwrap(), (0.0, 10.0)));
        for p in pts {
            assert!((dist(*p, (0.0, 0.0)) - 10.0).abs() < 1e-9);
            assert!(p.0 >= -1e-9 && p.1 >= -1e-9);
        }
        // a quarter at r = 10 and 0.01 mm: 2 acos(0.999) = 0.0895 rad and (pi/2) / 0.0895 = 17.5, so 18 pieces and 19 points
        assert_eq!(pts.len(), 19);
    }

    #[test]
    fn an_arc_through_zero_degrees_wraps_round() {
        // from 350 to 10 is 20 degrees: the points are on both sides of the x axis
        let d = read(&entities(
            "0\nARC\n8\n0\n10\n0\n20\n0\n40\n10\n50\n350\n51\n10\n",
        ));
        let pts = &d.shapes[0].pts;
        assert!(pts.iter().any(|p| p.1 < -1.0) && pts.iter().any(|p| p.1 > 1.0));
        assert!(pts.iter().all(|p| p.0 > 9.0));
    }

    #[test]
    fn a_circle_is_a_closed_shape_of_the_right_size() {
        let d = read(&entities("0\nCIRCLE\n8\n0\n10\n1\n20\n2\n40\n5\n"));
        let s = &d.shapes[0];
        assert!(s.closed);
        // 2 acos(1 - 0.01/5) = 0.1265 rad: 2 pi / 0.1265 = 49.7, so 50 points
        assert_eq!(s.pts.len(), 50);
        assert!(close(s.pts[0], (6.0, 2.0)));
        for p in &s.pts {
            assert!((dist(*p, (1.0, 2.0)) - 5.0).abs() < 1e-9);
        }
    }

    #[test]
    fn the_unit_of_the_file_turns_everything_into_millimetres() {
        let line = "0\nLINE\n8\n0\n10\n0\n20\n0\n11\n1\n21\n2\n";
        let with = |unit: i32| {
            read(&format!(
                "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n{unit}\n0\nENDSEC\n{}",
                entities(line)
            ))
        };
        assert_eq!(with(4).shapes[0].pts[1], (1.0, 2.0));
        assert_eq!(with(1).shapes[0].pts[1], (25.4, 50.8));
        assert_eq!(with(5).shapes[0].pts[1], (10.0, 20.0));
        assert_eq!(with(6).shapes[0].pts[1], (1000.0, 2000.0));
        // unitless takes the unit of the settings
        let o = ReadOptions {
            dxf_unit_mm: 2.0,
            ..ReadOptions::default()
        };
        let d = read_dxf(entities(line).as_bytes(), &o).unwrap();
        assert_eq!(d.shapes[0].pts[1], (2.0, 4.0));
        // a circle in inches: the radius is scaled too
        let c = read(&format!(
            "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n1\n0\nENDSEC\n{}",
            entities("0\nCIRCLE\n8\n0\n10\n0\n20\n0\n40\n1\n")
        ));
        assert!(close(c.shapes[0].pts[0], (25.4, 0.0)));
    }

    #[test]
    fn the_colour_is_kept_as_an_index_or_a_true_colour() {
        let d = read(&entities("0\nLINE\n8\nA\n62\n1\n10\n0\n20\n0\n11\n1\n21\n0\n0\nLINE\n8\nA\n62\n256\n10\n0\n20\n0\n11\n2\n21\n0\n0\nLINE\n8\nA\n420\n255\n10\n0\n20\n0\n11\n3\n21\n0\n0\nLINE\n8\nA\n62\n30\n10\n0\n20\n0\n11\n4\n21\n0\n"));
        let colors: Vec<_> = d.shapes.iter().map(|s| s.color.clone()).collect();
        assert_eq!(
            colors,
            vec![
                Some("#ff0000".to_string()),
                None,
                Some("#0000ff".to_string()),
                Some("aci30".to_string())
            ]
        );
    }

    #[test]
    fn a_straight_spline_passes_through_its_control_points() {
        // degree 1, three control points: the knots are 0 0 1 2 2
        let d = read(&entities("0\nSPLINE\n8\n0\n70\n8\n71\n1\n72\n5\n73\n3\n40\n0\n40\n0\n40\n1\n40\n2\n40\n2\n10\n0\n20\n0\n10\n4\n20\n3\n10\n8\n20\n0\n"));
        let pts = &d.shapes[0].pts;
        assert!(close(pts[0], (0.0, 0.0)) && close(*pts.last().unwrap(), (8.0, 0.0)));
        // the parameter 1 is the middle sample of 48 and the corner of the control polygon
        assert!(pts.iter().any(|p| close(*p, (4.0, 3.0))), "{pts:?}");
    }

    #[test]
    fn a_quadratic_spline_is_a_parabola() {
        // control points (0,0) (5,10) (10,0), knots 0 0 0 1 1 1: at t = 0.5 the point is (5, 5)
        let d = read(&entities("0\nSPLINE\n8\n0\n70\n8\n71\n2\n72\n6\n73\n3\n40\n0\n40\n0\n40\n0\n40\n1\n40\n1\n40\n1\n10\n0\n20\n0\n10\n5\n20\n10\n10\n10\n20\n0\n"));
        let pts = &d.shapes[0].pts;
        assert!(close(pts[0], (0.0, 0.0)) && close(*pts.last().unwrap(), (10.0, 0.0)));
        assert!(pts.iter().any(|p| close(*p, (5.0, 5.0))), "{pts:?}");
    }

    #[test]
    fn a_rational_spline_with_weights_is_a_quarter_circle() {
        // the quarter circle of radius 10 as a NURBS: controls (10,0) (10,10) (0,10), weights 1, sqrt(2)/2, 1
        let w = std::f64::consts::FRAC_1_SQRT_2;
        let d = read(&entities(&format!(
            "0\nSPLINE\n8\n0\n70\n8\n71\n2\n72\n6\n73\n3\n40\n0\n40\n0\n40\n0\n40\n1\n40\n1\n40\n1\n41\n1\n41\n{w}\n41\n1\n10\n10\n20\n0\n10\n10\n20\n10\n10\n0\n20\n10\n"
        )));
        for p in &d.shapes[0].pts {
            assert!((dist(*p, (0.0, 0.0)) - 10.0).abs() < 1e-9, "{p:?}");
        }
    }

    #[test]
    fn a_spline_with_fit_points_goes_through_them() {
        let d = read(&entities(
            "0\nSPLINE\n8\n0\n70\n0\n71\n3\n74\n3\n11\n0\n21\n0\n11\n5\n21\n5\n11\n9\n21\n0\n",
        ));
        let pts = &d.shapes[0].pts;
        for p in [(0.0, 0.0), (5.0, 5.0), (9.0, 0.0)] {
            assert!(pts.iter().any(|q| close(*q, p)), "{pts:?}");
        }
    }

    #[test]
    fn a_mirrored_arc_is_drawn_on_the_other_side() {
        // an arc about (10,0) from 0 to 90 degrees with the extrusion pointing down is the arc about (-10,0) from 90 to 180
        let d = read(&entities(
            "0\nARC\n8\n0\n10\n10\n20\n0\n40\n5\n50\n0\n51\n90\n210\n0\n220\n0\n230\n-1\n",
        ));
        let pts = &d.shapes[0].pts;
        assert!(close(pts[0], (-10.0, 5.0)));
        assert!(close(*pts.last().unwrap(), (-15.0, 0.0)));
    }

    #[test]
    fn an_arc_on_a_leaning_plane_is_said_to_be_drawn_flat() {
        let arc =
            "0\nARC\n8\n0\n10\n10\n20\n0\n40\n5\n50\n0\n51\n90\n210\n0.5\n220\n0\n230\n0.8660254\n";
        let d = read(&entities(arc));
        assert!(
            d.warnings.iter().any(|w| w == TILTED_EXTRUSION),
            "{:?}",
            d.warnings
        );
    }

    /// A file with the blocks given and the entities that draw them.
    fn with_blocks(blocks: &str, body: &str) -> String {
        format!(
            "0\nSECTION\n2\nBLOCKS\n{blocks}0\nENDSEC\n{}",
            entities(body)
        )
    }

    /// The block `name` with the groups of its entities (base point at 0, 0).
    fn block(name: &str, body: &str) -> String {
        format!("0\nBLOCK\n8\n0\n2\n{name}\n70\n0\n10\n0\n20\n0\n{body}0\nENDBLK\n8\n0\n")
    }

    const UNIT_LINE: &str = "0\nLINE\n8\n0\n10\n0\n20\n0\n11\n1\n21\n0\n";

    #[test]
    fn a_whole_ellipse_is_a_closed_shape_with_the_extent_of_its_axes() {
        // centre 5, 3; the major axis 4 along x; the minor one is half of it
        let d = read(&entities(
            "0\nELLIPSE\n8\nE\n10\n5\n20\n3\n11\n4\n21\n0\n40\n0.5\n41\n0\n42\n6.283185307179586\n",
        ));
        assert_eq!(d.shapes.len(), 1);
        let s = &d.shapes[0];
        assert!(s.closed && s.pts.len() >= 8);
        let (lo, hi) = crate::vector::bounds_of(s.pts.iter().copied()).unwrap();
        assert!(
            (lo.0 - 1.0).abs() < 0.02 && (hi.0 - 9.0).abs() < 0.02,
            "{lo:?} {hi:?}"
        );
        assert!(
            (lo.1 - 1.0).abs() < 0.02 && (hi.1 - 5.0).abs() < 0.02,
            "{lo:?} {hi:?}"
        );
        // a point of it satisfies the equation of the ellipse
        for p in &s.pts {
            let v = ((p.0 - 5.0) / 4.0).powi(2) + ((p.1 - 3.0) / 2.0).powi(2);
            assert!((v - 1.0).abs() < 1e-9, "{p:?} {v}");
        }
    }

    #[test]
    fn an_ellipse_arc_starts_and_ends_at_its_parameters_and_a_turned_major_axis_turns_it() {
        let q = read(&entities(
            "0\nELLIPSE\n8\nE\n10\n0\n20\n0\n11\n4\n21\n0\n40\n0.5\n41\n0\n42\n1.5707963267948966\n",
        ));
        let s = &q.shapes[0];
        assert!(!s.closed);
        assert!(close(s.pts[0], (4.0, 0.0)));
        assert!(close(*s.pts.last().unwrap(), (0.0, 2.0)));
        // the major axis along y: the same arc is turned a quarter turn
        let t = read(&entities(
            "0\nELLIPSE\n8\nE\n10\n0\n20\n0\n11\n0\n21\n4\n40\n0.5\n41\n0\n42\n1.5707963267948966\n",
        ));
        let s = &t.shapes[0];
        assert!(close(s.pts[0], (0.0, 4.0)));
        assert!(close(*s.pts.last().unwrap(), (-2.0, 0.0)));
        // a ratio of 1 is a circle
        let c = read(&entities(
            "0\nELLIPSE\n8\nE\n10\n0\n20\n0\n11\n3\n21\n0\n40\n1\n41\n0\n42\n6.283185307179586\n",
        ));
        assert!(c.shapes[0]
            .pts
            .iter()
            .all(|p| (p.0.hypot(p.1) - 3.0).abs() < 1e-9));
        // an extrusion that points down runs the arc the other way round
        let down = read(&entities(
            "0\nELLIPSE\n8\nE\n10\n0\n20\n0\n11\n4\n21\n0\n40\n0.5\n41\n0\n42\n1.5707963267948966\n230\n-1\n",
        ));
        assert!(close(*down.shapes[0].pts.last().unwrap(), (0.0, -2.0)));
    }

    #[test]
    fn an_ellipse_with_no_centre_ratio_or_axis_is_skipped_and_the_pieces_follow_the_tolerance() {
        for body in [
            "0\nELLIPSE\n8\n0\n10\n0\n20\n0\n40\n0.5\n",
            "0\nELLIPSE\n8\n0\n10\n0\n20\n0\n11\n4\n21\n0\n",
            "0\nELLIPSE\n8\n0\n10\n0\n20\n0\n11\n4\n21\n0\n40\n0\n",
            "0\nELLIPSE\n8\n0\n10\n0\n20\n0\n11\n4\n21\n0\n40\n2\n",
            "0\nELLIPSE\n8\n0\n10\n0\n20\n0\n11\n0\n21\n0\n40\n0.5\n",
        ] {
            let d = read(&entities(body));
            assert!(d.shapes.is_empty(), "{body:?}");
            assert!(
                d.warnings.iter().any(|w| w.starts_with("an ELLIPSE")),
                "{body:?}"
            );
        }
        let text = entities("0\nELLIPSE\n8\n0\n10\n0\n20\n0\n11\n50\n21\n0\n40\n0.5\n");
        let coarse = read_dxf(
            text.as_bytes(),
            &ReadOptions {
                tolerance_mm: 0.5,
                ..ReadOptions::default()
            },
        )
        .unwrap();
        let fine = read_dxf(
            text.as_bytes(),
            &ReadOptions {
                tolerance_mm: 0.01,
                ..ReadOptions::default()
            },
        )
        .unwrap();
        assert!(fine.shapes[0].pts.len() > coarse.shapes[0].pts.len());
    }

    #[test]
    fn an_insert_draws_the_block_at_its_place_scale_and_rotation() {
        let blocks = block("SQ", UNIT_LINE);
        // moved
        let d = read(&with_blocks(
            &blocks,
            "0\nINSERT\n8\nCut\n2\nSQ\n10\n10\n20\n20\n",
        ));
        assert_eq!(d.shapes.len(), 1);
        assert!(close(d.shapes[0].pts[0], (10.0, 20.0)) && close(d.shapes[0].pts[1], (11.0, 20.0)));
        // scaled by 2 in x and 3 in y, then turned a quarter turn: the line of length 1 along x becomes a line of length 2 along y
        let r = read(&with_blocks(
            &blocks,
            "0\nINSERT\n8\nCut\n2\nSQ\n10\n10\n20\n20\n41\n2\n42\n3\n50\n90\n",
        ));
        let p = &r.shapes[0].pts;
        assert!(
            close(p[0], (10.0, 20.0)) && close(p[1], (10.0, 22.0)),
            "{p:?}"
        );
        // the name is read in any case
        assert_eq!(
            read(&with_blocks(&blocks, "0\nINSERT\n8\n0\n2\nsq\n"))
                .shapes
                .len(),
            1
        );
    }

    #[test]
    fn the_base_point_of_a_block_is_the_place_that_lands_on_the_insertion_point() {
        let blocks = "0\nBLOCK\n8\n0\n2\nB\n70\n0\n10\n1\n20\n1\n0\nLINE\n8\n0\n10\n1\n20\n1\n11\n2\n21\n1\n0\nENDBLK\n8\n0\n";
        let d = read(&with_blocks(
            blocks,
            "0\nINSERT\n8\n0\n2\nB\n10\n5\n20\n5\n",
        ));
        let p = &d.shapes[0].pts;
        assert!(close(p[0], (5.0, 5.0)) && close(p[1], (6.0, 5.0)), "{p:?}");
    }

    #[test]
    fn an_entity_of_a_block_on_layer_zero_takes_the_layer_and_the_colour_of_the_insert() {
        let blocks = block(
            "B",
            "0\nLINE\n8\n0\n10\n0\n20\n0\n11\n1\n21\n0\n0\nLINE\n8\nMark\n62\n5\n10\n0\n20\n1\n11\n1\n21\n1\n",
        );
        let d = read(&with_blocks(&blocks, "0\nINSERT\n8\nCut\n62\n1\n2\nB\n"));
        assert_eq!(d.shapes.len(), 2);
        assert_eq!(
            (d.shapes[0].layer.as_str(), d.shapes[0].color.as_deref()),
            ("Cut", Some("#ff0000"))
        );
        // an entity that names its own layer and colour keeps them
        assert_eq!(
            (d.shapes[1].layer.as_str(), d.shapes[1].color.as_deref()),
            ("Mark", Some("#0000ff"))
        );
    }

    #[test]
    fn a_block_inside_a_block_and_an_array_compose_their_places() {
        let inner = block("IN", UNIT_LINE);
        // OUT draws IN at 0, 5 scaled by 2
        let outer = block(
            "OUT",
            "0\nINSERT\n8\n0\n2\nIN\n10\n0\n20\n5\n41\n2\n42\n2\n",
        );
        let d = read(&with_blocks(
            &format!("{inner}{outer}"),
            "0\nINSERT\n8\n0\n2\nOUT\n10\n100\n20\n0\n",
        ));
        let p = &d.shapes[0].pts;
        assert!(
            close(p[0], (100.0, 5.0)) && close(p[1], (102.0, 5.0)),
            "{p:?}"
        );
        // an array of 3 columns and 2 rows 10 and 20 apart is six copies
        let arr = read(&with_blocks(
            &inner,
            "0\nINSERT\n8\n0\n2\nIN\n10\n0\n20\n0\n70\n3\n71\n2\n44\n10\n45\n20\n",
        ));
        assert_eq!(arr.shapes.len(), 6);
        let mut starts: Vec<Pt> = arr.shapes.iter().map(|s| s.pts[0]).collect();
        starts.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(
            starts,
            vec![
                (0.0, 0.0),
                (0.0, 20.0),
                (10.0, 0.0),
                (10.0, 20.0),
                (20.0, 0.0),
                (20.0, 20.0)
            ]
        );
        // turned a quarter turn, the columns go up
        let turned = read(&with_blocks(
            &inner,
            "0\nINSERT\n8\n0\n2\nIN\n50\n90\n70\n2\n44\n10\n",
        ));
        assert!(
            close(turned.shapes[1].pts[0], (0.0, 10.0)),
            "{:?}",
            turned.shapes[1].pts
        );
    }

    #[test]
    fn the_insertion_point_is_in_the_unit_of_the_file() {
        let header = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n1\n0\nENDSEC\n";
        let file = format!(
            "{header}{}",
            with_blocks(
                &block("B", UNIT_LINE),
                "0\nINSERT\n8\n0\n2\nB\n10\n1\n20\n0\n"
            )
        );
        let d = read(&file);
        let p = &d.shapes[0].pts;
        assert!(
            close(p[0], (25.4, 0.0)) && close(p[1], (50.8, 0.0)),
            "{p:?}"
        );
    }

    #[test]
    fn an_insert_that_cannot_be_drawn_is_skipped_or_refused_and_a_block_cannot_draw_itself() {
        let blocks = block("B", UNIT_LINE);
        // a block the file does not define, and a scale of 0
        let d = read(&with_blocks(
            &blocks,
            "0\nINSERT\n8\n0\n2\nNOPE\n0\nINSERT\n8\n0\n2\nB\n41\n0\n",
        ));
        assert!(d.shapes.is_empty());
        assert!(d
            .warnings
            .iter()
            .any(|w| w.starts_with("INSERT of the block NOPE")));
        assert!(d.warnings.iter().any(|w| w.contains("scale of 0")));
        // a block that draws itself reaches the depth limit instead of looping
        let looping = block("L", "0\nINSERT\n8\n0\n2\nL\n");
        let e = read_dxf(
            with_blocks(&looping, "0\nINSERT\n8\n0\n2\nL\n").as_bytes(),
            &ReadOptions::default(),
        )
        .unwrap_err();
        assert!(e.contains("nested deeper"), "{e}");
        // an array that would repeat a block more than the limit of entities is refused before it is drawn
        let mut opts = ReadOptions::default();
        opts.limits.max_nodes = 50;
        let e = read_dxf(
            with_blocks(&blocks, "0\nINSERT\n8\n0\n2\nB\n70\n100\n71\n100\n").as_bytes(),
            &opts,
        )
        .unwrap_err();
        assert!(e.contains("repeats it"), "{e}");
        // every copy counts as an entity, so a block that holds many cannot get round the limit
        let many = block("M", &UNIT_LINE.repeat(10));
        let e = read_dxf(
            with_blocks(&many, "0\nINSERT\n8\n0\n2\nM\n70\n10\n").as_bytes(),
            &opts,
        )
        .unwrap_err();
        assert!(e.contains("more than"), "{e}");
    }

    #[test]
    fn what_is_not_supported_is_skipped_with_a_note() {
        let d = read(&entities("0\nTEXT\n8\n0\n10\n0\n20\n0\n1\nhello\n0\nHATCH\n8\n0\n0\nINSERT\n8\n0\n2\nB\n0\nLINE\n8\n0\n10\n0\n20\n0\n11\n1\n21\n1\n"));
        assert_eq!(d.shapes.len(), 1);
        assert!(d.warnings.iter().any(|w| w.starts_with("TEXT")));
        assert!(d.warnings.iter().any(|w| w.starts_with("HATCH")));
        assert!(d.warnings.iter().any(|w| w.starts_with("INSERT")));
    }

    #[test]
    fn entities_outside_the_entities_section_are_not_drawn() {
        let blocks = "0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n2\nB\n0\nLINE\n8\n0\n10\n0\n20\n0\n11\n1\n21\n1\n0\nENDBLK\n0\nENDSEC\n";
        let d = read(&format!(
            "{blocks}{}",
            entities("0\nLINE\n8\n0\n10\n0\n20\n0\n11\n2\n21\n2\n")
        ));
        assert_eq!(d.shapes.len(), 1);
        assert_eq!(d.shapes[0].pts[1], (2.0, 2.0));
    }

    #[test]
    fn a_line_without_its_points_and_a_circle_without_a_radius_are_skipped() {
        let d = read(&entities("0\nLINE\n8\n0\n10\n0\n20\n0\n0\nCIRCLE\n8\n0\n10\n0\n20\n0\n0\nCIRCLE\n8\n0\n10\n0\n20\n0\n40\n-3\n"));
        assert!(d.shapes.is_empty());
        assert_eq!(d.warnings.len(), 3);
    }

    #[test]
    fn the_limits_stop_the_reading() {
        let two = entities("0\nLINE\n8\n0\n10\n0\n20\n0\n11\n1\n21\n1\n0\nLINE\n8\n0\n10\n0\n20\n0\n11\n2\n21\n2\n");
        let mut o = ReadOptions::default();
        o.limits.max_nodes = 1;
        assert!(read_dxf(two.as_bytes(), &o)
            .unwrap_err()
            .contains("max_nodes"));
        let mut o = ReadOptions::default();
        o.limits.max_shapes = 1;
        assert!(read_dxf(two.as_bytes(), &o)
            .unwrap_err()
            .contains("max_shapes"));
        let mut o = ReadOptions::default();
        o.limits.max_file_bytes = 10;
        assert!(read_dxf(two.as_bytes(), &o)
            .unwrap_err()
            .contains("max_file_bytes"));
    }

    #[test]
    fn a_binary_file_and_a_file_that_is_not_dxf_are_errors() {
        assert!(
            read_dxf(b"AutoCAD Binary DXF\r\n\x1a\0", &ReadOptions::default())
                .unwrap_err()
                .contains("binary")
        );
        for bad in ["", "hello\nworld\n", "0\nSECTION\n2", "x\n0\n", "\n\n"] {
            assert!(
                read_dxf(bad.as_bytes(), &ReadOptions::default()).is_err(),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn a_file_cut_at_any_place_or_made_of_garbage_never_panics() {
        let full = entities(
            "0\nLINE\n8\nA\n10\n0\n20\n0\n11\n1\n21\n1\n0\nLWPOLYLINE\n8\nA\n90\n3\n70\n1\n10\n0\n20\n0\n42\n0.5\n10\n4\n20\n0\n10\n4\n20\n4\n0\nARC\n8\nA\n10\n0\n20\n0\n40\n3\n50\n10\n51\n200\n0\nCIRCLE\n8\nA\n10\n0\n20\n0\n40\n3\n0\nSPLINE\n8\nA\n71\n2\n73\n3\n40\n0\n40\n0\n40\n0\n40\n1\n40\n1\n40\n1\n10\n0\n20\n0\n10\n5\n20\n10\n10\n10\n20\n0\n0\nPOLYLINE\n8\nA\n70\n1\n0\nVERTEX\n10\n0\n20\n0\n0\nVERTEX\n10\n1\n20\n1\n0\nSEQEND\n",
        );
        for end in 0..=full.len() {
            let _ = read_dxf(&full.as_bytes()[..end], &ReadOptions::default());
        }
        let mut seed = 99u64;
        let mut next = move || {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) as usize
        };
        for _ in 0..300 {
            let mut bytes = full.as_bytes().to_vec();
            for _ in 0..3 {
                let at = next() % bytes.len();
                bytes[at] = b"0123456789.-\nXA"[next() % 15];
            }
            let _ = read_dxf(&bytes, &ReadOptions::default());
        }
        for _ in 0..100 {
            let junk: Vec<u8> = (0..200).map(|_| (next() % 256) as u8).collect();
            let _ = read_dxf(&junk, &ReadOptions::default());
        }
    }

    #[test]
    fn numbers_that_are_huge_or_not_numbers_do_not_break_a_spline() {
        // knots that go down, a degree larger than the points, a weight of zero: the control polygon is used and nothing panics
        let d = read(&entities(
            "0\nSPLINE\n8\n0\n71\n9\n73\n2\n40\n3\n40\n1\n10\n0\n20\n0\n10\n1\n20\n1\n",
        ));
        assert_eq!(d.shapes[0].pts, vec![(0.0, 0.0), (1.0, 1.0)]);
        let d = read(&entities("0\nSPLINE\n8\n0\n71\n1\n73\n3\n40\n0\n40\n0\n40\n1\n40\n2\n40\n2\n41\n0\n41\n0\n41\n0\n10\n0\n20\n0\n10\n1\n20\n1\n10\n2\n20\n0\n"));
        assert_eq!(d.shapes.len(), 1);
    }
}
