// =============================================================================
// EH3D-PHOENIX-LASER - src/svg.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The reader of SVG drawings: a safe subset that is enough to cut and engrave. It understands `path` (`M L H V C S Q T A Z`, absolute and relative), `rect`, `circle`, `ellipse`,
//! `line`, `polyline` and `polygon`, the `transform` attribute (`translate`, `scale`, `rotate`, `skewX`, `skewY` and `matrix`), groups (the layers of Inkscape give the name of a
//! layer), the stroke and fill colours, and the units `mm`, `cm`, `in`, `pt`, `pc` and `px` (with a `dpi` that is a setting).
//!
//! A `use` that refers to an element of the same file (`href="#id"`, a shape, a group or a `symbol`) brings that element in again where the `use` is, moved by its `x` and `y` and
//! under its `transform` and paint; a `use` that leads back to an element that is being expanded is an error, and what a `use` brings in counts against the number and the depth of
//! the elements like everything else.
//!
//! A `text` is drawn with the font of strokes of the program (capitals and its own shapes, a guess at its size and place: see `Reader::text_element`).
//!
//! The rules of a `style` element whose selector is made of tags, classes and ids (`path`, `.a`, `#b`, `path.a`, `g path`, `.a > path`, in a list with commas) give their `fill`, `stroke`, `display`, `text-anchor` and
//! `font-size` to the elements that match, over the presentation attributes and under the `style` attribute; any other selector, an `@` rule and any other property are skipped.
//!
//! It never runs or fetches anything: scripts, images, a `use` of another file or an address, styles with other selectors, filters and every other element it does not know are skipped
//! (with a note), an external entity or a declared entity is an error, and the size of the file, the depth of the elements, their number and the points are all limited by [`ReadOptions`].

use crate::flatten;
use crate::lang::{fill, Lang, Msg};
use crate::vector::{Collector, Drawing, Limits, Pt, ReadOptions, Source};
use std::collections::HashMap;

/// The elements whose whole content is skipped.
const SKIPPED: [&str; 24] = [
    "defs",
    "clipPath",
    "mask",
    "symbol",
    "pattern",
    "marker",
    "metadata",
    "title",
    "desc",
    "style",
    "script",
    "foreignObject",
    "filter",
    "linearGradient",
    "radialGradient",
    "image",
    "use",
    "text",
    "textPath",
    "tspan",
    "animate",
    "set",
    "namedview",
    "view",
];

/// The attributes one tag may have.
const MAX_ATTRS: usize = 512;

/// Names of the colours of CSS that a drawing program writes.
const NAMES: [(&str, &str); 20] = [
    ("black", "#000000"),
    ("white", "#ffffff"),
    ("red", "#ff0000"),
    ("lime", "#00ff00"),
    ("green", "#008000"),
    ("blue", "#0000ff"),
    ("yellow", "#ffff00"),
    ("cyan", "#00ffff"),
    ("aqua", "#00ffff"),
    ("magenta", "#ff00ff"),
    ("fuchsia", "#ff00ff"),
    ("gray", "#808080"),
    ("grey", "#808080"),
    ("silver", "#c0c0c0"),
    ("maroon", "#800000"),
    ("olive", "#808000"),
    ("navy", "#000080"),
    ("purple", "#800080"),
    ("teal", "#008080"),
    ("orange", "#ffa500"),
];

/// A 2D transform `[a, b, c, d, e, f]`: `x' = a x + c y + e` and `y' = b x + d y + f`.
type Mat = [f64; 6];
const IDENTITY: Mat = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// `p` applied after `q`.
fn mul(p: &Mat, q: &Mat) -> Mat {
    [
        p[0] * q[0] + p[2] * q[1],
        p[1] * q[0] + p[3] * q[1],
        p[0] * q[2] + p[2] * q[3],
        p[1] * q[2] + p[3] * q[3],
        p[0] * q[4] + p[2] * q[5] + p[4],
        p[1] * q[4] + p[3] * q[5] + p[5],
    ]
}

fn apply(m: &Mat, p: Pt) -> Pt {
    (
        m[0] * p.0 + m[2] * p.1 + m[4],
        m[1] * p.0 + m[3] * p.1 + m[5],
    )
}

/// What went wrong with a piece of the file: bad data skips that piece, a limit stops the whole reading.
enum Fail {
    Bad(String),
    Limit(String),
}

impl Fail {
    fn bad(msg: &str) -> Fail {
        Fail::Bad(msg.to_string())
    }
}

// ---------------------------------------------------------------- the text of the numbers

struct Scanner<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Scanner<'a> {
    fn new(text: &'a str) -> Scanner<'a> {
        Scanner {
            b: text.as_bytes(),
            i: 0,
        }
    }

    fn skip_sep(&mut self) {
        while self.i < self.b.len()
            && (self.b[self.i].is_ascii_whitespace() || self.b[self.i] == b',')
        {
            self.i += 1;
        }
    }

    fn eof(&mut self) -> bool {
        self.skip_sep();
        self.i >= self.b.len()
    }

    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    /// A number: a sign, digits, a point, digits and an exponent; `1.5.5` is two numbers and `-1-2` too.
    fn number(&mut self) -> Option<f64> {
        self.skip_sep();
        let b = self.b;
        let start = self.i;
        let mut j = start;
        let digit = |k: usize| b.get(k).is_some_and(u8::is_ascii_digit);
        if matches!(b.get(j), Some(b'+' | b'-')) {
            j += 1;
        }
        let mut digits = 0;
        while digit(j) {
            j += 1;
            digits += 1;
        }
        if b.get(j) == Some(&b'.') {
            j += 1;
            while digit(j) {
                j += 1;
                digits += 1;
            }
        }
        if digits == 0 {
            return None;
        }
        if matches!(b.get(j), Some(b'e' | b'E')) {
            let mut k = j + 1;
            if matches!(b.get(k), Some(b'+' | b'-')) {
                k += 1;
            }
            let first = k;
            while digit(k) {
                k += 1;
            }
            if k > first {
                j = k;
            }
        }
        let v = std::str::from_utf8(&b[start..j])
            .ok()?
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())?;
        self.i = j;
        Some(v)
    }

    /// An arc flag: a single `0` or `1`, which may be written with nothing after it.
    fn flag(&mut self) -> Option<bool> {
        self.skip_sep();
        match self.peek() {
            Some(b'0') => {
                self.i += 1;
                Some(false)
            }
            Some(b'1') => {
                self.i += 1;
                Some(true)
            }
            _ => None,
        }
    }
}

/// All the numbers of a text (the points of a polyline); anything else in it is an error.
fn numbers(text: &str) -> Result<Vec<f64>, Fail> {
    let mut sc = Scanner::new(text);
    let mut out = Vec::new();
    while !sc.eof() {
        out.push(
            sc.number()
                .ok_or_else(|| Fail::bad("a list of numbers has something else in it"))?,
        );
    }
    Ok(out)
}

// ---------------------------------------------------------------- units and colours

/// The millimetres of a unit of length, or none for a unit that cannot be turned into a length (a percent, `em`).
fn unit_mm(unit: &str, px_mm: f64) -> Option<f64> {
    match unit.trim().to_ascii_lowercase().as_str() {
        "" | "px" => Some(px_mm),
        "mm" => Some(1.0),
        "cm" => Some(10.0),
        "in" => Some(25.4),
        "pt" => Some(25.4 / 72.0),
        "pc" => Some(25.4 / 6.0),
        _ => None,
    }
}

/// A length with its unit split: the number and the rest.
fn split_length(text: &str) -> Option<(f64, &str)> {
    let t = text.trim();
    let end = t
        .char_indices()
        .find(|&(i, c)| {
            c.is_ascii_alphabetic()
                && !(matches!(c, 'e' | 'E')
                    && t[i + 1..].starts_with(|n: char| n.is_ascii_digit() || n == '-' || n == '+'))
                || c == '%'
        })
        .map_or(t.len(), |(i, _)| i);
    let v = t[..end]
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())?;
    Some((v, t[end..].trim()))
}

/// A length of the page in mm.
fn page_mm(text: &str, px_mm: f64) -> Option<f64> {
    let (v, unit) = split_length(text)?;
    let mm = v * unit_mm(unit, px_mm)?;
    (mm.is_finite() && mm > 0.0).then_some(mm)
}

#[derive(Clone, PartialEq)]
enum Paint {
    None,
    Color(String),
    /// `currentColor`: the `color` of the element that is drawn.
    Current,
}

/// What a value of `stroke` or `fill` says: a new paint, or `None` when it changes nothing (`inherit`, `currentColor`).
fn paint_of(value: &str, warn: &mut bool) -> Option<Paint> {
    let v = value.trim().to_ascii_lowercase();
    if v == "none" || v == "transparent" {
        return Some(Paint::None);
    }
    if v.is_empty() || v == "inherit" || v == "currentcolor" {
        return None;
    }
    if let Some(hex) = v.strip_prefix('#') {
        if hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            if hex.len() == 6 {
                return Some(Paint::Color(format!("#{hex}")));
            }
            if hex.len() == 3 {
                let d: String = hex.chars().flat_map(|c| [c, c]).collect();
                return Some(Paint::Color(format!("#{d}")));
            }
        }
        return Some(Paint::Color(v));
    }
    if let Some(args) = v.strip_prefix("rgb(").and_then(|r| r.strip_suffix(')')) {
        let parts: Vec<&str> = args.split(',').map(str::trim).collect();
        if parts.len() == 3 {
            let channel = |p: &str| -> Option<u8> {
                if let Some(pc) = p.strip_suffix('%') {
                    let f = pc.trim().parse::<f64>().ok().filter(|f| f.is_finite())?;
                    Some((f.clamp(0.0, 100.0) * 2.55).round() as u8)
                } else {
                    let f = p.parse::<f64>().ok().filter(|f| f.is_finite())?;
                    Some(f.clamp(0.0, 255.0).round() as u8)
                }
            };
            if let (Some(r), Some(g), Some(b)) =
                (channel(parts[0]), channel(parts[1]), channel(parts[2]))
            {
                return Some(Paint::Color(format!("#{r:02x}{g:02x}{b:02x}")));
            }
        }
        return Some(Paint::Color(v));
    }
    if v.starts_with("url(") {
        *warn = true;
        return Some(Paint::Color("#000000".to_string()));
    }
    if let Some((_, hex)) = NAMES.iter().find(|(n, _)| *n == v) {
        return Some(Paint::Color((*hex).to_string()));
    }
    Some(Paint::Color(v))
}

// ---------------------------------------------------------------- transforms

/// The matrix of a `transform` attribute.
fn parse_transform(text: &str) -> Result<Mat, Fail> {
    let mut m = IDENTITY;
    let mut rest = text.trim();
    let mut count = 0;
    while !rest.is_empty() {
        count += 1;
        if count > 64 {
            return Err(Fail::bad("a transform has too many parts"));
        }
        let open = rest
            .find('(')
            .ok_or_else(|| Fail::bad("a transform has no ("))?;
        let close = rest
            .find(')')
            .ok_or_else(|| Fail::bad("a transform has no )"))?;
        if close < open {
            return Err(Fail::bad("a transform is malformed"));
        }
        let name = rest[..open].trim().trim_start_matches(',').trim();
        let args = numbers(&rest[open + 1..close])?;
        let t: Mat = match (name, args.as_slice()) {
            ("translate", [x]) => [1.0, 0.0, 0.0, 1.0, *x, 0.0],
            ("translate", [x, y]) => [1.0, 0.0, 0.0, 1.0, *x, *y],
            ("scale", [s]) => [*s, 0.0, 0.0, *s, 0.0, 0.0],
            ("scale", [x, y]) => [*x, 0.0, 0.0, *y, 0.0, 0.0],
            ("rotate", [a]) => rotation(*a),
            ("rotate", [a, cx, cy]) => {
                let back = [1.0, 0.0, 0.0, 1.0, *cx, *cy];
                let there = [1.0, 0.0, 0.0, 1.0, -*cx, -*cy];
                mul(&back, &mul(&rotation(*a), &there))
            }
            ("skewX", [a]) => [1.0, 0.0, a.to_radians().tan(), 1.0, 0.0, 0.0],
            ("skewY", [a]) => [1.0, a.to_radians().tan(), 0.0, 1.0, 0.0, 0.0],
            ("matrix", [a, b, c, d, e, f]) => [*a, *b, *c, *d, *e, *f],
            _ => return Err(Fail::bad("a transform is not one this reader knows")),
        };
        if t.iter().any(|v| !v.is_finite() || v.abs() > 1.0e9) {
            return Err(Fail::bad("a transform has a value that is too large"));
        }
        m = mul(&m, &t);
        rest = rest[close + 1..].trim_start_matches([' ', ',', '\t', '\r', '\n']);
    }
    if m.iter().any(|v| !v.is_finite()) {
        return Err(Fail::bad("a transform is not a number"));
    }
    Ok(m)
}

fn rotation(deg: f64) -> Mat {
    let (s, c) = deg.to_radians().sin_cos();
    [c, s, -s, c, 0.0, 0.0]
}

// ---------------------------------------------------------------- the path of a shape

/// Builds the strokes of a shape: every point is moved by the transform at once, so the curves are cut into pieces in millimetres.
struct Builder<'a> {
    m: Mat,
    tol: f64,
    max_seg: usize,
    done: Vec<(Vec<Pt>, bool)>,
    cur: Vec<Pt>,
    pos: Pt,
    start: Pt,
    room: &'a mut usize,
}

impl<'a> Builder<'a> {
    fn new(m: Mat, opts: &ReadOptions, room: &'a mut usize) -> Builder<'a> {
        Builder {
            m,
            tol: opts.tolerance_mm,
            max_seg: opts.limits.max_curve_segments,
            done: Vec::new(),
            cur: Vec::new(),
            pos: (0.0, 0.0),
            start: (0.0, 0.0),
            room,
        }
    }

    fn spend(&mut self, n: usize) -> Result<(), Fail> {
        if n > *self.room {
            return Err(Fail::Limit(
                "the drawing has more points than max_points".to_string(),
            ));
        }
        *self.room -= n;
        Ok(())
    }

    fn flush_open(&mut self) {
        if self.cur.len() >= 2 {
            self.done.push((std::mem::take(&mut self.cur), false));
        } else {
            self.cur.clear();
        }
    }

    fn begin(&mut self, p: Pt) -> Result<(), Fail> {
        self.flush_open();
        self.spend(1)?;
        self.cur.push(apply(&self.m, p));
        self.pos = p;
        self.start = p;
        Ok(())
    }

    fn started(&mut self) -> Result<(), Fail> {
        if self.cur.is_empty() {
            self.begin(self.pos)?;
        }
        Ok(())
    }

    fn line_to(&mut self, p: Pt) -> Result<(), Fail> {
        self.started()?;
        self.spend(1)?;
        self.cur.push(apply(&self.m, p));
        self.pos = p;
        Ok(())
    }

    fn here(&self) -> Pt {
        self.cur
            .last()
            .copied()
            .unwrap_or_else(|| apply(&self.m, self.pos))
    }

    fn cubic_to(&mut self, c1: Pt, c2: Pt, p: Pt) -> Result<(), Fail> {
        self.started()?;
        let from = self.here();
        let (a, b, c) = (apply(&self.m, c1), apply(&self.m, c2), apply(&self.m, p));
        let mut pts = Vec::new();
        flatten::cubic(from, a, b, c, self.tol, self.max_seg, &mut pts);
        self.spend(pts.len())?;
        self.cur.extend(pts);
        self.pos = p;
        Ok(())
    }

    fn quad_to(&mut self, c1: Pt, p: Pt) -> Result<(), Fail> {
        self.started()?;
        let from = self.here();
        let (a, c) = (apply(&self.m, c1), apply(&self.m, p));
        let mut pts = Vec::new();
        flatten::quad(from, a, c, self.tol, self.max_seg, &mut pts);
        self.spend(pts.len())?;
        self.cur.extend(pts);
        self.pos = p;
        Ok(())
    }

    fn arc_to(
        &mut self,
        rx: f64,
        ry: f64,
        rot: f64,
        large: bool,
        sweep: bool,
        p: Pt,
    ) -> Result<(), Fail> {
        self.started()?;
        for [c1, c2, c3] in flatten::svg_arc(self.pos, rx, ry, rot, large, sweep, p) {
            self.cubic_to(c1, c2, c3)?;
        }
        self.pos = p;
        Ok(())
    }

    fn close(&mut self) {
        if self.cur.len() >= 2 {
            self.done.push((std::mem::take(&mut self.cur), true));
        } else {
            self.cur.clear();
        }
        self.pos = self.start;
    }

    fn finish(mut self) -> Vec<(Vec<Pt>, bool)> {
        self.flush_open();
        self.done
    }
}

/// Reads the `d` attribute of a path into the builder.
fn parse_path(d: &str, b: &mut Builder) -> Result<(), Fail> {
    let mut sc = Scanner::new(d);
    let mut cmd: Option<u8> = None;
    let mut last_c2: Option<Pt> = None;
    let mut last_q: Option<Pt> = None;
    let need =
        |v: Option<f64>| v.ok_or_else(|| Fail::bad("a path has a command with a missing number"));
    loop {
        if sc.eof() {
            break;
        }
        let c = sc.peek().unwrap_or(b' ');
        if c.is_ascii_alphabetic() {
            sc.i += 1;
            cmd = Some(c);
            if c == b'z' || c == b'Z' {
                b.close();
                last_c2 = None;
                last_q = None;
                continue;
            }
        } else if cmd.is_none() {
            return Err(Fail::bad("a path does not start with a command"));
        } else if matches!(cmd, Some(b'z' | b'Z')) {
            return Err(Fail::bad("a path has numbers after Z"));
        }
        let command = cmd.unwrap_or(b'M');
        if cmd.is_none()
            || (b.cur.is_empty() && b.done.is_empty() && !matches!(command, b'M' | b'm'))
        {
            return Err(Fail::bad("a path must start with a move"));
        }
        let rel = command.is_ascii_lowercase();
        let (ox, oy) = if rel { b.pos } else { (0.0, 0.0) };
        match command.to_ascii_uppercase() {
            b'M' => {
                let p = (ox + need(sc.number())?, oy + need(sc.number())?);
                b.begin(p)?;
                cmd = Some(if rel { b'l' } else { b'L' });
                last_c2 = None;
                last_q = None;
            }
            b'L' => {
                let p = (ox + need(sc.number())?, oy + need(sc.number())?);
                b.line_to(p)?;
                last_c2 = None;
                last_q = None;
            }
            b'H' => {
                let x = ox + need(sc.number())?;
                let y = b.pos.1;
                b.line_to((x, y))?;
                last_c2 = None;
                last_q = None;
            }
            b'V' => {
                let y = oy + need(sc.number())?;
                let x = b.pos.0;
                b.line_to((x, y))?;
                last_c2 = None;
                last_q = None;
            }
            b'C' => {
                let c1 = (ox + need(sc.number())?, oy + need(sc.number())?);
                let c2 = (ox + need(sc.number())?, oy + need(sc.number())?);
                let p = (ox + need(sc.number())?, oy + need(sc.number())?);
                b.cubic_to(c1, c2, p)?;
                last_c2 = Some(c2);
                last_q = None;
            }
            b'S' => {
                let c1 = match last_c2 {
                    Some(q) => (2.0 * b.pos.0 - q.0, 2.0 * b.pos.1 - q.1),
                    None => b.pos,
                };
                let c2 = (ox + need(sc.number())?, oy + need(sc.number())?);
                let p = (ox + need(sc.number())?, oy + need(sc.number())?);
                b.cubic_to(c1, c2, p)?;
                last_c2 = Some(c2);
                last_q = None;
            }
            b'Q' => {
                let c1 = (ox + need(sc.number())?, oy + need(sc.number())?);
                let p = (ox + need(sc.number())?, oy + need(sc.number())?);
                b.quad_to(c1, p)?;
                last_q = Some(c1);
                last_c2 = None;
            }
            b'T' => {
                let c1 = match last_q {
                    Some(q) => (2.0 * b.pos.0 - q.0, 2.0 * b.pos.1 - q.1),
                    None => b.pos,
                };
                let p = (ox + need(sc.number())?, oy + need(sc.number())?);
                b.quad_to(c1, p)?;
                last_q = Some(c1);
                last_c2 = None;
            }
            b'A' => {
                let rx = need(sc.number())?;
                let ry = need(sc.number())?;
                let rot = need(sc.number())?;
                let large = sc
                    .flag()
                    .ok_or_else(|| Fail::bad("an arc has a flag that is not 0 or 1"))?;
                let sweep = sc
                    .flag()
                    .ok_or_else(|| Fail::bad("an arc has a flag that is not 0 or 1"))?;
                let p = (ox + need(sc.number())?, oy + need(sc.number())?);
                b.arc_to(rx, ry, rot, large, sweep, p)?;
                last_c2 = None;
                last_q = None;
            }
            _ => return Err(Fail::bad("a path has a command this reader does not know")),
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- the XML

enum Tok {
    Start {
        name: String,
        attrs: Vec<(String, String)>,
        empty: bool,
    },
    End(String),
}

struct Lexer<'a> {
    s: &'a str,
    i: usize,
}

/// The text of an attribute with the five predefined entities and the numbers `&#10;` or `&#xA;` turned into their letters. Any other entity stays as it is written: a declared
/// entity is never expanded.
pub(crate) fn decode(raw: &str) -> String {
    if !raw.contains('&') {
        return raw.to_string();
    }
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(semi) = rest.find(';').filter(|&s| s <= 10) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let name = &rest[1..semi];
        let ch = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => name
                .strip_prefix("#x")
                .or_else(|| name.strip_prefix("#X"))
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| name.strip_prefix('#').and_then(|d| d.parse::<u32>().ok()))
                .and_then(char::from_u32)
                .filter(|c| !c.is_control() || c.is_whitespace()),
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &rest[semi + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

impl Lexer<'_> {
    fn token(&mut self) -> Result<Option<Tok>, String> {
        loop {
            let Some(off) = self.s[self.i..].find('<') else {
                return Ok(None);
            };
            self.i += off;
            let rest = &self.s[self.i..];
            if let Some(inside) = rest.strip_prefix("<!--") {
                let end = inside.find("-->").ok_or("a comment is not closed")?;
                self.i += 4 + end + 3;
                continue;
            }
            if rest.starts_with("<![CDATA[") {
                let end = rest.find("]]>").ok_or("a CDATA section is not closed")?;
                self.i += end + 3;
                continue;
            }
            if rest.starts_with("<?") {
                let end = rest
                    .find("?>")
                    .ok_or("a processing instruction is not closed")?;
                self.i += end + 2;
                continue;
            }
            if rest.starts_with("<!") {
                let mut depth = 0usize;
                let mut end = None;
                for (k, c) in rest.char_indices() {
                    match c {
                        '[' => depth += 1,
                        ']' => depth = depth.saturating_sub(1),
                        '>' if depth == 0 => {
                            end = Some(k);
                            break;
                        }
                        _ => {}
                    }
                }
                let end = end.ok_or("a declaration is not closed")?;
                if rest[..end].to_ascii_uppercase().contains("<!ENTITY") {
                    return Err(
                        "the file declares entities, which this reader does not expand".to_string(),
                    );
                }
                self.i += end + 1;
                continue;
            }
            if let Some(body) = rest.strip_prefix("</") {
                let end = body.find('>').ok_or("an end tag is not closed")?;
                let name = local(body[..end].trim()).to_string();
                self.i += 2 + end + 1;
                return Ok(Some(Tok::End(name)));
            }
            let tok = self.start_tag()?;
            if let Tok::Start {
                name, empty: false, ..
            } = &tok
            {
                if name == "script" || name == "style" {
                    self.skip_raw(name)?;
                }
            }
            return Ok(Some(tok));
        }
    }

    /// Moves to the end tag of an element whose content is not markup (a script or a style), without reading what is inside.
    fn skip_raw(&mut self, name: &str) -> Result<(), String> {
        let mut at = self.i;
        while let Some(off) = self.s[at..].find("</") {
            let start = at + off;
            let tag = &self.s[start + 2..];
            if tag.len() >= name.len()
                && tag.is_char_boundary(name.len())
                && tag[..name.len()].eq_ignore_ascii_case(name)
            {
                self.i = start;
                return Ok(());
            }
            at = start + 2;
        }
        Err(format!("the {name} element is not closed"))
    }

    fn start_tag(&mut self) -> Result<Tok, String> {
        let bytes = self.s.as_bytes();
        let mut j = self.i + 1;
        let name_start = j;
        while j < bytes.len()
            && !bytes[j].is_ascii_whitespace()
            && bytes[j] != b'/'
            && bytes[j] != b'>'
        {
            j += 1;
        }
        let name = local(&self.s[name_start..j]).to_string();
        if name.is_empty() {
            return Err("a tag has no name".to_string());
        }
        let mut attrs: Vec<(String, String)> = Vec::new();
        loop {
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            match bytes.get(j) {
                None => return Err("a tag is not closed".to_string()),
                Some(b'>') => {
                    self.i = j + 1;
                    return Ok(Tok::Start {
                        name,
                        attrs,
                        empty: false,
                    });
                }
                Some(b'/') => {
                    if bytes.get(j + 1) == Some(&b'>') {
                        self.i = j + 2;
                        return Ok(Tok::Start {
                            name,
                            attrs,
                            empty: true,
                        });
                    }
                    return Err("a tag has a / in the wrong place".to_string());
                }
                _ => {}
            }
            let key_start = j;
            while j < bytes.len()
                && !bytes[j].is_ascii_whitespace()
                && !matches!(bytes[j], b'=' | b'/' | b'>')
            {
                j += 1;
            }
            let key = self.s[key_start..j].to_string();
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if bytes.get(j) != Some(&b'=') {
                return Err("an attribute has no value".to_string());
            }
            j += 1;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            let quote = match bytes.get(j) {
                Some(&q) if q == b'"' || q == b'\'' => q,
                _ => return Err("an attribute value is not quoted".to_string()),
            };
            j += 1;
            let close = self.s[j..]
                .find(quote as char)
                .ok_or("an attribute value is not closed")?;
            if attrs.len() >= MAX_ATTRS {
                return Err("a tag has too many attributes".to_string());
            }
            attrs.push((key, decode(&self.s[j..j + close])));
            j += close + 1;
        }
    }
}

// ---------------------------------------------------------------- the elements

fn get<'a>(attrs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
}

/// A property of the presentation: the `style` attribute wins over the attribute of the same name.
fn prop(attrs: &[(String, String)], name: &str) -> Option<String> {
    if let Some(style) = get(attrs, "style") {
        for decl in style.split(';') {
            if let Some((k, v)) = decl.split_once(':') {
                if k.trim() == name {
                    return Some(v.trim().to_string());
                }
            }
        }
    }
    get(attrs, name).map(|v| v.trim().to_string())
}

#[derive(Clone)]
struct Ctx {
    m: Mat,
    stroke: Paint,
    fill: Paint,
    /// The `color` in force, black when the file gives none.
    current: String,
    /// The `font-size` and the `text-anchor` in force, as written, for the texts inside.
    font_size: Option<String>,
    anchor: Option<String>,
    layer: String,
    hidden: bool,
    /// `visibility` hides what is drawn; unlike `display` an element inside may show itself again.
    unseen: bool,
    /// The stroke or the fill is painted with no opacity.
    stroke_clear: bool,
    fill_clear: bool,
    /// A `clip-path` or a `mask` is in force: what is seen is only a part of each shape.
    clipped: bool,
    /// The millimetres of a unit of the drawing.
    user_mm: f64,
    /// The groups the element is inside of, the nearest first, for the selectors of a style that look around.
    inside: Option<std::rc::Rc<Ancestor>>,
}

impl Ctx {
    fn derive(&self, attrs: &[(String, String)], col: &mut Collector) -> Ctx {
        let mut c = self.clone();
        if let Some(t) = get(attrs, "transform") {
            match parse_transform(t) {
                Ok(m) => c.m = mul(&c.m, &m),
                Err(_) => {
                    col.warn("an element with a transform that cannot be read was skipped");
                    c.hidden = true;
                }
            }
        }
        if prop(attrs, "display").as_deref() == Some("none") {
            c.hidden = true;
        }
        match prop(attrs, "visibility").as_deref() {
            Some("hidden" | "collapse") => c.unseen = true,
            Some("visible") => c.unseen = false,
            _ => {}
        }
        let clear = |v: &str| {
            v.strip_suffix('%')
                .unwrap_or(v)
                .trim()
                .parse::<f64>()
                .is_ok_and(|o| o <= 0.0)
        };
        // the opacity of a group holds over all that is inside it
        if prop(attrs, "opacity").is_some_and(|v| clear(&v)) {
            c.hidden = true;
            col.warn(NOT_SHOWN);
        }
        if let Some(v) = prop(attrs, "stroke-opacity").filter(|v| v != "inherit") {
            c.stroke_clear = clear(&v);
        }
        if let Some(v) = prop(attrs, "fill-opacity").filter(|v| v != "inherit") {
            c.fill_clear = clear(&v);
        }
        if ["clip-path", "mask"]
            .iter()
            .any(|p| prop(attrs, p).is_some_and(|v| !matches!(v.as_str(), "none" | "")))
        {
            c.clipped = true;
        }
        let mut warn = false;
        if let Some(Paint::Color(p)) = prop(attrs, "color").and_then(|v| paint_of(&v, &mut warn)) {
            c.current = p;
        }
        // `currentColor` is kept as it is written and resolved where it is drawn, so that a shape takes its own `color`
        let paint = |v: String, warn: &mut bool| {
            if v.trim().eq_ignore_ascii_case("currentcolor") {
                Some(Paint::Current)
            } else {
                paint_of(&v, warn)
            }
        };
        if let Some(p) = prop(attrs, "stroke").and_then(|v| paint(v, &mut warn)) {
            c.stroke = p;
        }
        if let Some(p) = prop(attrs, "fill").and_then(|v| paint(v, &mut warn)) {
            c.fill = p;
        }
        if warn {
            col.warn("a paint server (a gradient or a pattern) is not supported: black is used");
        }
        if let Some(v) = prop(attrs, "font-size").filter(|v| v != "inherit") {
            c.font_size = Some(v);
        }
        if let Some(v) = prop(attrs, "text-anchor").filter(|v| v != "inherit") {
            c.anchor = Some(v);
        }
        if get(attrs, "inkscape:groupmode") == Some("layer") {
            if let Some(name) = get(attrs, "inkscape:label").or_else(|| get(attrs, "id")) {
                c.layer = name.trim().to_string();
            }
        }
        c
    }

    /// Whether the drawing shows what this element draws.
    fn seen(&self) -> bool {
        let stroke = !self.stroke_clear && !matches!(self.stroke, Paint::None);
        let fill = !self.fill_clear && !matches!(self.fill, Paint::None);
        // with neither paint there is nothing to judge here: such a shape has no colour and is left out on its own
        let no_paint = matches!(self.stroke, Paint::None) && matches!(self.fill, Paint::None);
        !self.unseen && (stroke || fill || no_paint)
    }

    /// The colour a shape is drawn with: the stroke, or the fill when there is no stroke.
    fn color(&self) -> Option<String> {
        let shown = |p: &Paint| match p {
            Paint::None => None,
            Paint::Color(c) => Some(c.clone()),
            Paint::Current => Some(self.current.clone()),
        };
        shown(&self.stroke).or_else(|| shown(&self.fill))
    }
}

/// A length of a shape in the units of the drawing (the unit of the number decides).
fn user_len(attrs: &[(String, String)], name: &str, user_mm: f64) -> Option<f64> {
    let (v, unit) = split_length(get(attrs, name)?)?;
    let r = if unit.is_empty() || unit.eq_ignore_ascii_case("px") {
        v
    } else {
        v * unit_mm(unit, user_mm)? / user_mm
    };
    r.is_finite().then_some(r)
}

fn quarter_ellipse(b: &mut Builder, cx: f64, cy: f64, rx: f64, ry: f64) -> Result<(), Fail> {
    b.begin((cx + rx, cy))?;
    b.arc_to(rx, ry, 0.0, false, true, (cx, cy + ry))?;
    b.arc_to(rx, ry, 0.0, false, true, (cx - rx, cy))?;
    b.arc_to(rx, ry, 0.0, false, true, (cx, cy - ry))?;
    b.arc_to(rx, ry, 0.0, false, true, (cx + rx, cy))?;
    b.close();
    Ok(())
}

/// The strokes of a shape element, or none when the element draws nothing.
fn shape(
    name: &str,
    attrs: &[(String, String)],
    ctx: &Ctx,
    opts: &ReadOptions,
    room: &mut usize,
) -> Result<Vec<(Vec<Pt>, bool)>, Fail> {
    let um = ctx.user_mm;
    let len = |n: &str| user_len(attrs, n, um);
    let mut b = Builder::new(ctx.m, opts, room);
    match name {
        "path" => {
            let d = get(attrs, "d").ok_or_else(|| Fail::bad("a path has no d"))?;
            parse_path(d, &mut b)?;
        }
        "rect" => {
            let (x, y) = (len("x").unwrap_or(0.0), len("y").unwrap_or(0.0));
            let (w, h) = (len("width").unwrap_or(0.0), len("height").unwrap_or(0.0));
            if w <= 0.0 || h <= 0.0 {
                return Ok(Vec::new());
            }
            let (rx, ry) = match (len("rx"), len("ry")) {
                (Some(a), Some(c)) => (a, c),
                (Some(a), None) => (a, a),
                (None, Some(c)) => (c, c),
                (None, None) => (0.0, 0.0),
            };
            let (rx, ry) = (rx.clamp(0.0, w / 2.0), ry.clamp(0.0, h / 2.0));
            if rx > 0.0 && ry > 0.0 {
                b.begin((x + rx, y))?;
                b.line_to((x + w - rx, y))?;
                b.arc_to(rx, ry, 0.0, false, true, (x + w, y + ry))?;
                b.line_to((x + w, y + h - ry))?;
                b.arc_to(rx, ry, 0.0, false, true, (x + w - rx, y + h))?;
                b.line_to((x + rx, y + h))?;
                b.arc_to(rx, ry, 0.0, false, true, (x, y + h - ry))?;
                b.line_to((x, y + ry))?;
                b.arc_to(rx, ry, 0.0, false, true, (x + rx, y))?;
            } else {
                b.begin((x, y))?;
                b.line_to((x + w, y))?;
                b.line_to((x + w, y + h))?;
                b.line_to((x, y + h))?;
            }
            b.close();
        }
        "circle" => {
            let r = len("r").unwrap_or(0.0);
            if r <= 0.0 {
                return Ok(Vec::new());
            }
            quarter_ellipse(
                &mut b,
                len("cx").unwrap_or(0.0),
                len("cy").unwrap_or(0.0),
                r,
                r,
            )?;
        }
        "ellipse" => {
            let (rx, ry) = (len("rx").unwrap_or(0.0), len("ry").unwrap_or(0.0));
            if rx <= 0.0 || ry <= 0.0 {
                return Ok(Vec::new());
            }
            quarter_ellipse(
                &mut b,
                len("cx").unwrap_or(0.0),
                len("cy").unwrap_or(0.0),
                rx,
                ry,
            )?;
        }
        "line" => {
            b.begin((len("x1").unwrap_or(0.0), len("y1").unwrap_or(0.0)))?;
            b.line_to((len("x2").unwrap_or(0.0), len("y2").unwrap_or(0.0)))?;
        }
        "polyline" | "polygon" => {
            let v = numbers(get(attrs, "points").unwrap_or(""))?;
            for (k, p) in v.as_chunks::<2>().0.iter().enumerate() {
                if k == 0 {
                    b.begin((p[0], p[1]))?;
                } else {
                    b.line_to((p[0], p[1]))?;
                }
            }
            if name == "polygon" {
                b.close();
            }
        }
        _ => return Ok(Vec::new()),
    }
    Ok(b.finish())
}

const SHAPES: [&str; 7] = [
    "path", "rect", "circle", "ellipse", "line", "polyline", "polygon",
];

/// The elements that have an `id`, with the place in the text where each one starts and ends, so that a `use` can read the element it refers to. Only what is easy to bound is done: the
/// number of elements and their depth stop at the same limits as the reading, and a file that is not well formed simply ends the index (the reading reports the mistake).
fn index_ids(text: &str, limits: &Limits) -> HashMap<String, (usize, usize)> {
    let mut ids: HashMap<String, (usize, usize)> = HashMap::new();
    let mut lexer = Lexer { s: text, i: 0 };
    let mut open: Vec<(String, usize, Option<String>)> = Vec::new();
    let mut nodes = 0usize;
    loop {
        let start = lexer.i;
        let Ok(Some(tok)) = lexer.token() else { break };
        match tok {
            Tok::Start { name, attrs, empty } => {
                nodes += 1;
                if nodes > limits.max_nodes || open.len() >= limits.max_depth {
                    break;
                }
                let id = get(&attrs, "id").map(str::to_string);
                if empty {
                    if let Some(id) = id {
                        ids.entry(id).or_insert((start, lexer.i));
                    }
                } else {
                    open.push((name, start, id));
                }
            }
            Tok::End(name) => match open.pop() {
                Some((opened, from, id)) if opened == name => {
                    if let Some(id) = id {
                        ids.entry(id).or_insert((from, lexer.i));
                    }
                }
                _ => break,
            },
        }
    }
    ids
}

/// The state of the reading of one file: what is shared by the file itself and by every `use` that is expanded inside it.
struct Reader<'a> {
    text: &'a str,
    opts: &'a ReadOptions,
    px_mm: f64,
    col: Collector,
    /// All the elements read, the ones that a `use` brings in again included, against `max_nodes`.
    nodes: usize,
    room: usize,
    root_seen: bool,
    /// Where each element with an `id` is in the text (only when the file has a `use`).
    ids: HashMap<String, (usize, usize)>,
    /// The ids that are being expanded, from the outermost: a `use` of one of them is a circular reference.
    expanding: Vec<String>,
    /// The rules of the `style` elements read so far, in the order of the file.
    rules: Vec<Rule>,
}

impl<'a> Reader<'a> {
    /// The next element that draws something is an object of the file: its `id` is its identity and its `inkscape:label` (or `data-name`) its name.
    fn begin_element(&mut self, attrs: &[(String, String)]) {
        let id = get(attrs, "id");
        let name = get(attrs, "inkscape:label").or_else(|| get(attrs, "data-name"));
        self.col.begin_object("s", id, name.or(id));
    }

    /// Reads the elements of `lexer` one after the other. `depth0` is how deep the elements already are (the `use` that brought them in counts), and `from_use` says that the first element
    /// is the one a `use` refers to: a `symbol` is then read as a group, scaled into `symbol_size` (the width and height of the `use`) when it has a view box.
    fn walk(
        &mut self,
        mut lexer: Lexer<'a>,
        base: &Ctx,
        depth0: usize,
        from_use: bool,
        symbol_size: Option<(f64, f64)>,
    ) -> Result<(), String> {
        let limits = self.opts.limits;
        let mut stack: Vec<(String, Ctx)> = Vec::new();
        let mut skip = 0usize;
        let mut first = from_use;
        while let Some(tok) = lexer.token()? {
            match tok {
                Tok::Start { name, attrs, empty } => {
                    self.nodes += 1;
                    self.col.tick()?;
                    if self.nodes > limits.max_nodes {
                        return Err(format!(
                            "the file has more than {} elements (max_nodes)",
                            limits.max_nodes
                        ));
                    }
                    if name == "style" && !empty {
                        if let Some(css) = style_content(&lexer) {
                            self.add_css(css);
                        }
                    }
                    let is_root = std::mem::take(&mut first);
                    if skip > 0 {
                        if !empty {
                            skip += 1;
                        }
                        continue;
                    }
                    if depth0 + stack.len() >= limits.max_depth {
                        return Err(format!(
                            "the elements are nested deeper than {} (max_depth)",
                            limits.max_depth
                        ));
                    }
                    let parent = stack
                        .last()
                        .map_or_else(|| base.clone(), |(_, c)| c.clone());
                    let attrs = self.styled(&name, &attrs, parent.inside.as_deref());
                    let symbol = is_root && name == "symbol";
                    if name == "svg" || name == "g" || name == "a" || name == "switch" || symbol {
                        let mut ctx = parent.derive(&attrs, &mut self.col);
                        ctx.inside = Some(Ancestor::of(&name, &attrs, parent.inside.clone()));
                        if symbol {
                            symbol_frame(&attrs, &mut ctx, symbol_size);
                        } else if name == "svg" && !self.root_seen {
                            self.root_seen = true;
                            root_frame(&attrs, &mut ctx, self.px_mm, &mut self.col);
                        } else if name == "svg" {
                            self.col.warn("an svg inside another svg is read as a group: its size and view box are ignored");
                        }
                        if ctx.hidden && !empty {
                            skip = 1;
                        } else if !empty {
                            stack.push((name, ctx));
                        }
                        continue;
                    }
                    if SHAPES.contains(&name.as_str()) {
                        if !empty {
                            skip = 1;
                        }
                        if !self.root_seen {
                            continue;
                        }
                        self.begin_element(&attrs);
                        let ctx = parent.derive(&attrs, &mut self.col);
                        if ctx.hidden {
                            continue;
                        }
                        let Some(color) = ctx.color() else {
                            continue;
                        };
                        if !ctx.seen() {
                            self.col.warn(NOT_SHOWN);
                            continue;
                        }
                        if ctx.clipped {
                            return Err(CLIPPED.to_string());
                        }
                        // a percent would need the size of the page: the shape is left out and said, not read as zero
                        let percent =
                            matches!(name.as_str(), "rect" | "circle" | "ellipse" | "line")
                                && [
                                    "x", "y", "width", "height", "cx", "cy", "r", "rx", "ry", "x1",
                                    "y1", "x2", "y2",
                                ]
                                .iter()
                                .any(|a| get(&attrs, a).is_some_and(|v| v.trim().ends_with('%')));
                        if percent {
                            self.col.warn(format!(
                                "a {name} was skipped: a length in percent is not read"
                            ));
                            continue;
                        }
                        match shape(&name, &attrs, &ctx, self.opts, &mut self.room) {
                            Ok(strokes) => {
                                for (pts, closed) in strokes {
                                    self.col
                                        .push(&ctx.layer, Some(color.as_str()), pts, closed)?;
                                }
                            }
                            Err(Fail::Bad(why)) => {
                                self.col.warn(format!("a {name} was skipped: {why}"));
                            }
                            Err(Fail::Limit(why)) => return Err(why),
                        }
                        continue;
                    }
                    if name == "text" && !empty && self.root_seen {
                        if let Some(content) = take_text_content(&mut lexer) {
                            self.begin_element(&attrs);
                            let ctx = parent.derive(&attrs, &mut self.col);
                            if !ctx.hidden {
                                self.text_element(&attrs, &ctx, &content)?;
                            }
                            continue;
                        }
                    }
                    if !empty {
                        skip = 1;
                    }
                    if name == "use" {
                        if self.root_seen {
                            self.expand_use(&attrs, &parent, depth0 + stack.len() + 1)?;
                        }
                        continue;
                    }
                    if SKIPPED.contains(&name.as_str()) {
                        if matches!(name.as_str(), "script" | "image" | "foreignObject") {
                            self.col
                                .warn(format!("{name} is not supported and was skipped"));
                        }
                    } else {
                        self.col.warn(format!(
                            "the element {name} is not supported and was skipped"
                        ));
                    }
                }
                Tok::End(name) => {
                    if skip > 0 {
                        skip -= 1;
                        continue;
                    }
                    match stack.pop() {
                        Some((open, _)) if open == name => {}
                        _ => {
                            return Err("the end of an element does not match its start".to_string())
                        }
                    }
                }
            }
        }
        if !stack.is_empty() || skip > 0 {
            return Err("the file ends before an element is closed".to_string());
        }
        Ok(())
    }

    /// Reads the rules of a `style` element: a tag, a class or an id (alone or joined, as `path.a`, or in a list with commas) with its declarations of paint (`fill`, `stroke`,
    /// `display`, `text-anchor` and `font-size`). A selector may also ask for what the element is inside of (`g path`, `.a > path`); a rule with another kind of selector (a sibling, an attribute, a pseudo class), an `@` rule and a property that is not
    /// listed are skipped, and the selectors that are skipped are said in a note.
    fn add_css(&mut self, css: &str) {
        let parsed = parse_css(css, self.rules.len());
        for rule in parsed.rules {
            if self.rules.len() >= MAX_RULES {
                self.col
                    .warn("a style has more rules than can be read: the rest were skipped");
                break;
            }
            self.rules.push(rule);
        }
        if parsed.skipped_selector {
            self.col.warn("a style rule with a selector that is not made of tags, classes and ids (a sibling, an attribute or a pseudo class) was skipped");
        }
        if parsed.skipped_at {
            self.col
                .warn("a style with an @ rule (media, font, import) skipped it");
        }
    }

    /// The attributes of an element with the declarations of the rules of the `style` elements that match it: the lowest specificity first and the last of the file winning among equals,
    /// each over the attribute of the same name (a rule beats a presentation attribute, the `style` attribute of the element still beats a rule).
    fn styled<'x>(
        &self,
        name: &str,
        attrs: &'x [(String, String)],
        inside: Option<&Ancestor>,
    ) -> std::borrow::Cow<'x, [(String, String)]> {
        if self.rules.is_empty() {
            return std::borrow::Cow::Borrowed(attrs);
        }
        let id = get(attrs, "id");
        let classes: Vec<&str> = get(attrs, "class")
            .map(|c| c.split_whitespace().collect())
            .unwrap_or_default();
        let mut hits: Vec<&Rule> = self
            .rules
            .iter()
            .filter(|r| r.selector.matches(name, id, &classes, inside))
            .collect();
        if hits.is_empty() {
            return std::borrow::Cow::Borrowed(attrs);
        }
        hits.sort_by_key(|r| (r.selector.specificity(), r.order));
        let mut decls: Vec<(String, String)> = Vec::new();
        for rule in hits {
            for (k, v) in &rule.decls {
                match decls.iter_mut().find(|(have, _)| have == k) {
                    Some(slot) => slot.1 = v.clone(),
                    None => decls.push((k.clone(), v.clone())),
                }
            }
        }
        let mut out: Vec<(String, String)> = attrs
            .iter()
            .filter(|(k, _)| !decls.iter().any(|(d, _)| d == k))
            .cloned()
            .collect();
        out.extend(decls);
        std::borrow::Cow::Owned(out)
    }

    /// A `text`: its letters are drawn with the font of strokes of the program (capitals and its own shapes), at the place of its first `x` and `y`, with a capital as high as 0.72 of
    /// `font-size` (16 pixels when it is not given), moved by `text-anchor` and under the transform of the element. That is a guess at the look of the text, not its font: the
    /// own size of a `tspan` and `letter-spacing` are not read (a `tspan` that moves, with `x`, `y`, `dx` or `dy`, starts a run of its own), and every difference is said in a note. A character that the font has not
    /// is left blank, and a text with nothing to draw is left out with a note.
    fn text_element(
        &mut self,
        attrs: &[(String, String)],
        ctx: &Ctx,
        raw: &str,
    ) -> Result<(), String> {
        let Some(color) = ctx.color() else {
            return Ok(());
        };
        if !ctx.seen() {
            self.col.warn(NOT_SHOWN);
            return Ok(());
        }
        let runs = text_runs(raw);
        if runs.iter().all(|r| plain_content(&r.raw).is_empty()) {
            return Ok(());
        }
        if ctx.clipped {
            return Err(CLIPPED.to_string());
        }
        let um = ctx.user_mm;
        // the size and the anchor of the text itself or of a group around it (`ctx` holds the nearest)
        let size = ctx
            .font_size
            .clone()
            .and_then(|v| user_len(&[("font-size".to_string(), v)], "font-size", um))
            .filter(|s| *s > 0.0)
            .unwrap_or(16.0 * self.px_mm / um);
        // the first of the values of a list (`x="1 2 3"` places letters one by one: only where the first goes is taken); `em` is of the size of the text
        let length = |v: &str| -> Option<f64> {
            let v = v.split([' ', ',']).find(|s| !s.is_empty())?;
            match v.strip_suffix("em") {
                Some(n) => n.trim().parse::<f64>().ok().map(|n| n * size),
                None => user_len(&[(String::new(), v.to_string())], "", um),
            }
            .filter(|n| n.is_finite())
        };
        // where the text stands: each run starts at its own place, or goes on where the one before ended
        let mut pen = (
            get(attrs, "x").and_then(length).unwrap_or(0.0),
            get(attrs, "y").and_then(length).unwrap_or(0.0),
        );
        let (mut blanked, mut any) = (0usize, false);
        for run in &runs {
            if let Some(x) = run.x.as_deref().and_then(length) {
                pen.0 = x;
            }
            if let Some(y) = run.y.as_deref().and_then(length) {
                pen.1 = y;
            }
            pen.0 += run.dx.as_deref().and_then(length).unwrap_or(0.0);
            pen.1 += run.dy.as_deref().and_then(length).unwrap_or(0.0);
            let content = plain_content(&run.raw);
            if content.is_empty() {
                continue;
            }
            let drawn = match crate::text::for_drawing(
                &content,
                size * 0.72,
                1.0,
                crate::vconfig::TextAlign::Left,
            ) {
                Ok(d) => d,
                Err(why) => {
                    self.col.warn(format!("a text was skipped: {why}"));
                    continue;
                }
            };
            let shift = match ctx.anchor.as_deref() {
                Some("middle") => drawn.width / 2.0,
                Some("end") => drawn.width,
                _ => 0.0,
            };
            for stroke in &drawn.strokes {
                if stroke.len() < 2 {
                    continue;
                }
                let pts: Vec<Pt> = stroke
                    .iter()
                    .map(|&(gx, gy)| apply(&ctx.m, (pen.0 + gx - shift, pen.1 - gy)))
                    .collect();
                self.col
                    .push(&ctx.layer, Some(color.as_str()), pts, false)?;
            }
            pen.0 += drawn.width - shift;
            blanked += drawn.blanked;
            any = true;
        }
        if !any {
            return Ok(());
        }
        self.col.warn(
            "texts are drawn with the stroke font of the program (capitals, its own shapes): the font, the size of the letters and the place of the text are a guess",
        );
        if blanked > 0 {
            self.col
                .warn("a character that the stroke font has not was left blank in a text");
        }
        Ok(())
    }

    /// A `use`: the element it refers to (`href="#id"` of this same file, never another file or an address) is read again where the `use` is, moved by its `x` and `y` and under its
    /// `transform` and its paint. The elements it brings in count against `max_nodes` and `max_depth` like any other, and a `use` that leads back to an element that is being expanded is
    /// an error: nothing is followed forever.
    fn expand_use(
        &mut self,
        attrs: &[(String, String)],
        parent: &Ctx,
        depth: usize,
    ) -> Result<(), String> {
        let Some(href) = get(attrs, "href")
            .or_else(|| get(attrs, "xlink:href"))
            .map(str::trim)
        else {
            self.col.warn("a use with no href was skipped");
            return Ok(());
        };
        let Some(id) = href.strip_prefix('#') else {
            self.col
                .warn("a use that refers to something outside the file was skipped");
            return Ok(());
        };
        let Some(&(from, to)) = self.ids.get(id) else {
            self.col.warn(format!(
                "a use refers to #{id}, which the file does not have, and was skipped"
            ));
            return Ok(());
        };
        if self.expanding.iter().any(|open| open == id) {
            return Err(format!(
                "a use refers to #{id} from inside it (a circular reference)"
            ));
        }
        let mut ctx = parent.derive(attrs, &mut self.col);
        if ctx.hidden {
            return Ok(());
        }
        let um = ctx.user_mm;
        let (x, y) = (
            user_len(attrs, "x", um).unwrap_or(0.0),
            user_len(attrs, "y", um).unwrap_or(0.0),
        );
        ctx.m = mul(&ctx.m, &[1.0, 0.0, 0.0, 1.0, x, y]);
        let size = match (user_len(attrs, "width", um), user_len(attrs, "height", um)) {
            (Some(w), Some(h)) if w > 0.0 && h > 0.0 => Some((w, h)),
            _ => None,
        };
        let text = self.text;
        let lexer = Lexer {
            s: &text[from..to],
            i: 0,
        };
        self.expanding.push(id.to_string());
        let done = self.walk(lexer, &ctx, depth, true, size);
        self.expanding.pop();
        done
    }
}

/// The note for what the drawing does not show.
const NOT_SHOWN: &str =
    "an element that the drawing does not show (visibility or opacity) was left out";
/// Why a drawing with a clip or a mask is not read.
const CLIPPED: &str = "a shape of the drawing is clipped or masked (clip-path or mask), which this program does not follow: it would cut the whole shape and not the part that is seen. Apply or remove the clip or the mask in your drawing program and save the file again";

/// The most rules of the `style` elements of a file that are kept.
const MAX_RULES: usize = 2000;
/// The longest style that is read (characters).
const MAX_CSS_CHARS: usize = 200_000;
/// The properties of a rule that are taken: the ones that change what is drawn and in which colour.
const CSS_PROPERTIES: [&str; 12] = [
    "fill",
    "stroke",
    "display",
    "text-anchor",
    "font-size",
    "color",
    "visibility",
    "opacity",
    "stroke-opacity",
    "fill-opacity",
    "clip-path",
    "mask",
];

/// What a rule picks: an element name (or any when none), an id and some classes.
#[derive(Debug, Clone, PartialEq)]
struct Selector {
    tag: Option<String>,
    id: Option<String>,
    classes: Vec<String>,
    /// What has to be around the element: the parts to the left of this one, the nearest first, and whether each is the parent (`>`) or any ancestor.
    around: Vec<(Selector, bool)>,
}

/// An element that others are inside of, for the selectors that look around: its name, its id, its classes and what it is inside of.
struct Ancestor {
    name: String,
    id: Option<String>,
    classes: Vec<String>,
    parent: Option<std::rc::Rc<Ancestor>>,
}

impl Ancestor {
    fn of(
        name: &str,
        attrs: &[(String, String)],
        parent: Option<std::rc::Rc<Ancestor>>,
    ) -> std::rc::Rc<Ancestor> {
        std::rc::Rc::new(Ancestor {
            name: name.to_string(),
            id: get(attrs, "id").map(str::to_string),
            classes: get(attrs, "class")
                .map(|c| c.split_whitespace().map(str::to_string).collect())
                .unwrap_or_default(),
            parent,
        })
    }
}

impl Selector {
    /// Whether the last part of the selector picks an element of this name, id and classes.
    fn picks(&self, name: &str, id: Option<&str>, classes: &[&str]) -> bool {
        self.tag.as_deref().is_none_or(|t| t == name)
            && self.id.as_deref().is_none_or(|want| id == Some(want))
            && self.classes.iter().all(|c| classes.contains(&c.as_str()))
    }

    fn matches(
        &self,
        name: &str,
        id: Option<&str>,
        classes: &[&str],
        inside: Option<&Ancestor>,
    ) -> bool {
        if !self.picks(name, id, classes) {
            return false;
        }
        if self.around.is_empty() {
            return true;
        }
        let mut chain: Vec<&Ancestor> = Vec::new();
        let mut at = inside;
        while let Some(a) = at {
            chain.push(a);
            at = a.parent.as_deref();
        }
        // the places of the chain (the element is at 0, its parent at 1) where the parts read so far can stand
        let mut places: Vec<usize> = vec![0];
        for (part, parent_only) in &self.around {
            let picks = |k: usize| {
                let a = chain[k - 1];
                let classes: Vec<&str> = a.classes.iter().map(String::as_str).collect();
                part.picks(&a.name, a.id.as_deref(), &classes)
            };
            places = if *parent_only {
                places
                    .iter()
                    .map(|p| p + 1)
                    .filter(|&k| k <= chain.len() && picks(k))
                    .collect()
            } else {
                let from = places.first().map_or(chain.len(), |p| p + 1);
                (from..=chain.len()).filter(|&k| picks(k)).collect()
            };
            if places.is_empty() {
                return false;
            }
        }
        true
    }

    /// The weight of a selector: an id counts more than any number of classes and a class more than a tag.
    fn specificity(&self) -> usize {
        self.around
            .iter()
            .map(|(part, _)| part.specificity())
            .sum::<usize>()
            + usize::from(self.id.is_some()) * 10_000
            + self.classes.len() * 100
            + usize::from(self.tag.is_some())
    }
}

/// One selector with its declarations, and where it stood in the file.
#[derive(Debug, Clone, PartialEq)]
struct Rule {
    selector: Selector,
    decls: Vec<(String, String)>,
    order: usize,
}

/// The rules of a style and what was skipped.
struct Css {
    rules: Vec<Rule>,
    skipped_selector: bool,
    skipped_at: bool,
}

/// A selector made of parts that are a tag, classes and an id (`path`, `.a`, `#b`, `path.a.b`, `*`), joined by a space (inside of) or by `>` (child of), or none when it is anything else.
fn parse_selector(text: &str) -> Option<Selector> {
    // the parts of the selector, from left to right, and whether each is the child (`>`) of the one before it
    let spaced = text.replace('>', " > ");
    let mut parts: Vec<(Selector, bool)> = Vec::new();
    let mut child = false;
    for word in spaced.split_whitespace() {
        if word == ">" {
            if child || parts.is_empty() {
                return None;
            }
            child = true;
            continue;
        }
        parts.push((parse_compound(word)?, child));
        child = false;
        if parts.len() > MAX_SELECTOR_PARTS {
            return None;
        }
    }
    if child {
        return None;
    }
    let (mut last, mut parent_only) = parts.pop()?;
    while let Some((part, next)) = parts.pop() {
        last.around.push((part, parent_only));
        parent_only = next;
    }
    Some(last)
}

/// The most parts of a selector that is read.
const MAX_SELECTOR_PARTS: usize = 8;

/// One part of a selector: a tag, classes and an id with no space between them.
fn parse_compound(text: &str) -> Option<Selector> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    let word = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    };
    let mut sel = Selector {
        tag: None,
        id: None,
        classes: Vec::new(),
        around: Vec::new(),
    };
    // cut `t` before each `.` or `#` and read the pieces
    let mut pieces: Vec<(char, &str)> = Vec::new();
    let mut kind = ' ';
    let mut start = 0usize;
    for (i, c) in t.char_indices() {
        if c == '.' || c == '#' {
            pieces.push((kind, &t[start..i]));
            kind = c;
            start = i + c.len_utf8();
        }
    }
    pieces.push((kind, &t[start..]));
    for (k, s) in pieces {
        match k {
            ' ' if s.is_empty() => {}
            ' ' if s == "*" => {}
            ' ' if word(s) => sel.tag = Some(s.to_string()),
            '.' if word(s) => sel.classes.push(s.to_string()),
            '#' if word(s) && sel.id.is_none() => sel.id = Some(s.to_string()),
            _ => return None,
        }
    }
    Some(sel)
}

/// Reads the rules of a style. Comments and the markers of a CDATA section are dropped; the nesting of braces is followed so that an `@` rule is skipped whole.
fn parse_css(css: &str, first_order: usize) -> Css {
    let limited: String = css.chars().take(MAX_CSS_CHARS).collect();
    let mut text = String::with_capacity(limited.len());
    let mut open_rest = limited.as_str();
    while let Some(a) = open_rest.find("/*") {
        text.push_str(&open_rest[..a]);
        text.push(' ');
        open_rest = match open_rest[a + 2..].find("*/") {
            Some(e) => &open_rest[a + 2 + e + 2..],
            None => "",
        };
    }
    text.push_str(open_rest);
    for marker in ["<![CDATA[", "]]>", "<!--", "-->"] {
        text = text.replace(marker, " ");
    }
    let mut out = Css {
        rules: Vec::new(),
        skipped_selector: false,
        skipped_at: false,
    };
    let mut rest = text.as_str();
    while let Some(open) = rest.find('{') {
        let head = rest[..open].trim();
        let mut depth = 1usize;
        let mut close = None;
        for (i, c) in rest[open + 1..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(open + 1 + i);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(close) = close else {
            break;
        };
        let body = &rest[open + 1..close];
        rest = &rest[close + 1..];
        if head.starts_with('@') {
            out.skipped_at = true;
            continue;
        }
        let mut decls: Vec<(String, String)> = Vec::new();
        for decl in body.split(';') {
            let Some((k, v)) = decl.split_once(':') else {
                continue;
            };
            let k = k.trim().to_ascii_lowercase();
            let v = v.trim().trim_end_matches("!important").trim().to_string();
            if CSS_PROPERTIES.contains(&k.as_str()) && !v.is_empty() {
                match decls.iter_mut().find(|(have, _)| *have == k) {
                    Some(slot) => slot.1 = v,
                    None => decls.push((k, v)),
                }
            }
        }
        for sel in head.split(',') {
            match parse_selector(sel) {
                Some(selector) => out.rules.push(Rule {
                    selector,
                    decls: decls.clone(),
                    order: first_order + out.rules.len(),
                }),
                None => out.skipped_selector = true,
            }
        }
    }
    out
}

/// The content of the `style` element whose start tag the lexer has just read: it stands before the lexer, which is at the end tag.
fn style_content<'a>(lexer: &Lexer<'a>) -> Option<&'a str> {
    let s: &'a str = lexer.s;
    if !s.get(lexer.i..)?.starts_with("</") {
        return None;
    }
    let before = &s[..lexer.i];
    let open = before.rfind("<style")?;
    let gt = before[open..].find('>')?;
    Some(&before[open + gt + 1..])
}

/// The content of the `text` element whose start tag the lexer has just read, up to its end tag, and the lexer moved past that end tag; none when the end tag is not there.
fn take_text_content(lexer: &mut Lexer<'_>) -> Option<String> {
    let rest = &lexer.s[lexer.i..];
    let mut from = 0usize;
    let end = loop {
        let at = from + rest[from..].find("</text")?;
        let after = rest[at + 6..].chars().next()?;
        if after == '>' || after.is_whitespace() {
            break at;
        }
        from = at + 6;
    };
    let close = rest[end..].find('>')?;
    let raw = rest[..end].to_string();
    lexer.i += end + close + 1;
    Some(raw)
}

/// A piece of the content of a `text` that is placed on its own: what a `tspan` that moves says, and what follows it.
#[derive(Default)]
struct Run {
    x: Option<String>,
    y: Option<String>,
    dx: Option<String>,
    dy: Option<String>,
    raw: String,
}

/// The content of a `text` cut before every `tspan` that says where it goes; comments and CDATA sections are not looked into.
fn text_runs(raw: &str) -> Vec<Run> {
    let mut runs = vec![Run::default()];
    let mut i = 0usize;
    let mut from = 0usize;
    while let Some(off) = raw[i..].find('<') {
        let at = i + off;
        let rest = &raw[at..];
        if let Some((open, close)) = [("<!--", "-->"), ("<![CDATA[", "]]>")]
            .iter()
            .find(|(open, _)| rest.starts_with(open))
        {
            let Some(end) = rest[open.len()..].find(close) else {
                break;
            };
            i = at + open.len() + end + close.len();
            continue;
        }
        i = at + 1;
        let mut lexer = Lexer { s: raw, i: at };
        let Ok(Tok::Start { name, attrs, .. }) = lexer.start_tag() else {
            continue;
        };
        i = lexer.i;
        let place = |key: &str| get(&attrs, key).map(str::to_string);
        let (x, y, dx, dy) = (place("x"), place("y"), place("dx"), place("dy"));
        if name != "tspan" || (x.is_none() && y.is_none() && dx.is_none() && dy.is_none()) {
            continue;
        }
        if let Some(run) = runs.last_mut() {
            run.raw.push_str(&raw[from..at]);
        }
        from = at;
        runs.push(Run {
            x,
            y,
            dx,
            dy,
            raw: String::new(),
        });
    }
    if let Some(run) = runs.last_mut() {
        run.raw.push_str(&raw[from..]);
    }
    runs
}

/// The letters of the content of a `text`: the tags (a `tspan`) and the comments are dropped, the entities are turned into their letters and the white space is one space.
fn plain_content(raw: &str) -> String {
    let mut bare = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(at) = rest.find('<') {
        bare.push_str(&rest[..at]);
        rest = &rest[at..];
        if let Some(inside) = rest.strip_prefix("<![CDATA[") {
            match inside.find("]]>") {
                Some(e) => {
                    bare.push_str(&inside[..e]);
                    rest = &inside[e + 3..];
                }
                None => return String::new(),
            }
        } else if let Some(inside) = rest.strip_prefix("<!--") {
            match inside.find("-->") {
                Some(e) => rest = &inside[e + 3..],
                None => return String::new(),
            }
        } else {
            match rest.find('>') {
                Some(e) => rest = &rest[e + 1..],
                None => return String::new(),
            }
        }
    }
    bare.push_str(rest);
    decode(&bare)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The view box of a `symbol` that a `use` brings in: it is scaled to fit the width and height of the `use` (keeping the shape, centred), when both are given.
fn symbol_frame(attrs: &[(String, String)], ctx: &mut Ctx, size: Option<(f64, f64)>) {
    let view = get(attrs, "viewBox")
        .or_else(|| get(attrs, "viewbox"))
        .and_then(|v| numbers(v).ok())
        .filter(|v| v.len() == 4 && v[2] > 0.0 && v[3] > 0.0);
    if let (Some(v), Some((w, h))) = (view, size) {
        let s = (w / v[2]).min(h / v[3]);
        let (ox, oy) = (
            (w - v[2] * s) / 2.0 - v[0] * s,
            (h - v[3] * s) / 2.0 - v[1] * s,
        );
        ctx.m = mul(&ctx.m, &[s, 0.0, 0.0, s, ox, oy]);
    }
}

/// Reads an SVG file.
pub fn read_svg(bytes: &[u8], opts: &ReadOptions) -> Result<Drawing, String> {
    opts.validate()?;
    let limits = opts.limits;
    if bytes.len() > limits.max_file_bytes {
        return Err(format!(
            "the file is larger than {} bytes (max_file_bytes)",
            limits.max_file_bytes
        ));
    }
    let text = crate::vector::decode_text(bytes)?;
    let px_mm = 25.4 / opts.dpi;
    let base = Ctx {
        m: IDENTITY,
        stroke: Paint::None,
        fill: Paint::Color("#000000".to_string()),
        layer: "default".to_string(),
        hidden: false,
        unseen: false,
        stroke_clear: false,
        fill_clear: false,
        clipped: false,
        user_mm: px_mm,
        current: "#000000".to_string(),
        font_size: None,
        anchor: None,
        inside: None,
    };
    let mut reader = Reader {
        text,
        opts,
        px_mm,
        col: Collector::new(Source::Svg, limits),
        nodes: 0,
        room: limits.max_points,
        root_seen: false,
        ids: if text.contains("use") {
            index_ids(text, &limits)
        } else {
            HashMap::new()
        },
        expanding: Vec::new(),
        rules: Vec::new(),
    };
    reader.walk(Lexer { s: text, i: 0 }, &base, 0, false, None)?;
    if !reader.root_seen {
        return Err("this is not an SVG file: there is no svg element".to_string());
    }
    Ok(reader.col.finish())
}

/// Tells what makes the size of a drawing a guess: no width, no height and no view box at all (a pixel is then read at the dpi of the settings), a width or a height that cannot be read as a length (a percentage, `auto`, damage), a view box that cannot be read, and a page and a view box
/// of another shape. Nothing here changes how the drawing is read; a part cut at the wrong scale is what these notes are for.
fn warn_of_scale(
    attrs: &[(String, String)],
    page: (Option<f64>, Option<f64>),
    view: (Option<&str>, Option<&[f64]>),
    px_mm: f64,
    col: &mut Collector,
) {
    let shown = |t: &str| t.trim().chars().take(24).collect::<String>();
    if get(attrs, "width").is_none() && get(attrs, "height").is_none() && view.0.is_none() {
        col.warn(fill(Msg::SvgNoSize.tr(Lang::En), &[&format!("{px_mm:.4}")]));
    }
    // a view box alone says the shape, not the size: the size it is read as is told
    if get(attrs, "width").is_none() && get(attrs, "height").is_none() {
        if let Some(v) = view.1 {
            col.warn(fill(
                Msg::SvgViewBoxOnly.tr(Lang::En),
                &[
                    &format!("{:.1}", v[2] * px_mm),
                    &format!("{:.1}", v[3] * px_mm),
                ],
            ));
        }
    }
    for (name, read) in [("width", page.0), ("height", page.1)] {
        if let (Some(text), None) = (get(attrs, name), read) {
            col.warn(format!(
                "the {name} of the svg ({}) is not a length that can be read: it is ignored and the size of the drawing may be wrong; a pixel is read as {:.4} mm",
                shown(text),
                px_mm
            ));
        }
    }
    match view {
        (Some(text), None) => col.warn(format!(
            "the view box of the svg ({}) cannot be read: it is ignored and the size of the drawing may be wrong",
            shown(text)
        )),
        (_, Some(v)) => {
            if let (Some(w), Some(h)) = page {
                let off = (w / h) / (v[2] / v[3]);
                if (off - 1.0).abs() > 0.01 {
                    col.warn("the page of the svg and its view box have another shape: the smaller scale is used and the drawing does not fill the page");
                }
            }
        }
        _ => {}
    }
}

/// The size of the page and the view box of the first `svg`: the matrix that takes the units of the drawing to millimetres.
fn root_frame(attrs: &[(String, String)], ctx: &mut Ctx, px_mm: f64, col: &mut Collector) {
    let width = get(attrs, "width").and_then(|v| page_mm(v, px_mm));
    let height = get(attrs, "height").and_then(|v| page_mm(v, px_mm));
    let raw_view = get(attrs, "viewBox").or_else(|| get(attrs, "viewbox"));
    let view = raw_view
        .and_then(|v| numbers(v).ok())
        .filter(|v| v.len() == 4 && v[2] > 0.0 && v[3] > 0.0);
    warn_of_scale(
        attrs,
        (width, height),
        (raw_view, view.as_deref()),
        px_mm,
        col,
    );
    let (scale, offset, page_h) = match view {
        Some(v) => {
            let by_width = width.map(|w| w / v[2]);
            let by_height = height.map(|h| h / v[3]);
            let s = match (by_width, by_height) {
                (Some(a), Some(c)) => a.min(c),
                (Some(a), None) => a,
                (None, Some(c)) => c,
                (None, None) => px_mm,
            };
            (s, (-v[0] * s, -v[1] * s), Some(v[3] * s))
        }
        None => (px_mm, (0.0, 0.0), height),
    };
    ctx.m = mul(&ctx.m, &[scale, 0.0, 0.0, scale, offset.0, offset.1]);
    ctx.user_mm = scale;
    if let Some(h) = page_h {
        col.set_page_height(h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One user unit is one millimetre: the arithmetic of the tests is then plain.
    fn mm() -> ReadOptions {
        ReadOptions {
            dpi: 25.4,
            ..ReadOptions::default()
        }
    }

    fn read(svg: &str) -> Drawing {
        read_svg(svg.as_bytes(), &mm()).unwrap()
    }

    fn close(a: Pt, b: Pt) -> bool {
        (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9
    }

    #[test]
    fn a_size_that_cannot_be_read_is_told_and_a_sound_one_is_not() {
        let body = r##"<path d="M0 0 L10 0" stroke="#f00"/>"##;
        let notes = |head: &str| read(&format!("<svg {head}>{body}</svg>")).warnings;
        assert!(notes(r#"width="40mm" height="30mm" viewBox="0 0 40 30""#).is_empty());
        for head in [
            r#"width="100%" height="30mm""#,
            r#"width="auto" height="auto" viewBox="0 0 40 30""#,
            r#"width="4O mm" height="30mm""#,
        ] {
            let n = notes(head);
            assert!(
                n.iter().any(|w| w.contains("not a length")),
                "{head}: {n:?}"
            );
        }
        let n = notes(r#"width="40mm" height="30mm" viewBox="0 0 forty 30""#);
        assert!(
            n.iter()
                .any(|w| w.contains("view box") && w.contains("cannot be read")),
            "{n:?}"
        );
        let n = notes(r#"width="40mm" height="30mm" viewBox="0 0 0 30""#);
        assert!(n.iter().any(|w| w.contains("cannot be read")), "{n:?}");
    }

    #[test]
    fn an_svg_with_no_size_at_all_says_that_its_size_is_a_guess() {
        let body = r##"<path d="M0 0 L10 0" stroke="#f00"/>"##;
        let notes = |head: &str| read(&format!("<svg {head}>{body}</svg>")).warnings;
        let n = notes("");
        assert_eq!(n.len(), 1, "{n:?}");
        assert!(n[0].starts_with(crate::lang::SVG_NO_SIZE_HEAD), "{n:?}");
        assert!(n[0].contains("a pixel is read as 1.0000 mm"), "{n:?}");
        // any one of the three is a size that was given, and there is no news about the others
        for head in [
            r#"width="40mm""#,
            r#"height="30mm""#,
            r#"viewBox="0 0 40 30""#,
            r#"viewbox="0 0 40 30""#,
        ] {
            let n = notes(head);
            assert!(
                n.iter()
                    .all(|w| !w.starts_with(crate::lang::SVG_NO_SIZE_HEAD)),
                "{head}: {n:?}"
            );
        }
        // the reading does not change: a pixel is a unit and a unit is a pixel of the dpi
        let d = read(&format!("<svg>{body}</svg>"));
        assert!(close(d.shapes[0].pts[1], (10.0, 0.0)));
        // at the dpi of the program by default the note gives the size of its pixel
        let d = read_svg(
            format!("<svg>{body}</svg>").as_bytes(),
            &ReadOptions::default(),
        )
        .unwrap();
        assert!(
            d.warnings.iter().any(|w| w.contains("read as 0.2646 mm")),
            "{:?}",
            d.warnings
        );
        // an svg inside another one is not the page: the note is told once, for the first
        let d = read(&format!("<svg><svg>{body}</svg></svg>"));
        assert_eq!(
            d.warnings
                .iter()
                .filter(|w| w.starts_with(crate::lang::SVG_NO_SIZE_HEAD))
                .count(),
            1,
            "{:?}",
            d.warnings
        );
    }

    #[test]
    fn a_page_and_a_view_box_of_another_shape_are_told_and_the_smaller_scale_is_kept() {
        let svg = r##"<svg width="100mm" height="100mm" viewBox="0 0 100 50"><path d="M0 0 L100 0" stroke="#f00"/></svg>"##;
        let d = read(svg);
        assert!(
            d.warnings.iter().any(|w| w.contains("another shape")),
            "{:?}",
            d.warnings
        );
        // the reading itself is unchanged: 100 mm over 100 units on the narrower side
        assert!(close(d.shapes[0].pts[1], (100.0, 0.0)));
        // a shape within one percent is no news
        let d = read(
            r##"<svg width="100mm" height="50.4mm" viewBox="0 0 100 50"><path d="M0 0 L1 0" stroke="#f00"/></svg>"##,
        );
        assert!(d.warnings.is_empty(), "{:?}", d.warnings);
    }

    #[test]
    fn a_closed_path_with_a_size_and_a_view_box_is_read_in_millimetres() {
        // 100 mm over 100 units: one unit is one mm
        let d = read(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="50mm" viewBox="0 0 100 50"><path d="M0 0 L10 0 L10 10 Z" stroke="#f00" fill="none"/></svg>"##,
        );
        assert_eq!(d.shapes.len(), 1);
        let s = &d.shapes[0];
        assert_eq!(s.pts, vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)]);
        assert!(s.closed);
        assert_eq!(s.color.as_deref(), Some("#ff0000"));
        assert_eq!(d.page_height_mm, Some(50.0));
    }

    #[test]
    fn the_view_box_scales_and_moves_the_drawing() {
        // 50 mm wide over 100 units: a unit is 0.5 mm; the box starts at (10, 20) so that point is the origin
        let d = read(
            r#"<svg width="50mm" height="50mm" viewBox="10 20 100 100"><line x1="10" y1="20" x2="110" y2="20" stroke="black"/></svg>"#,
        );
        assert_eq!(d.shapes[0].pts, vec![(0.0, 0.0), (50.0, 0.0)]);
        assert_eq!(d.page_height_mm, Some(50.0));
        // the smaller of the two scales is used when the shape of the page differs from the view box
        let d = read(
            r#"<svg width="100mm" height="20mm" viewBox="0 0 100 100"><line x1="0" y1="0" x2="100" y2="0" stroke="black"/></svg>"#,
        );
        assert!(close(d.shapes[0].pts[1], (20.0, 0.0)));
    }

    #[test]
    fn pixels_are_millimetres_at_the_dpi_of_the_settings() {
        let svg = r#"<svg><line x1="0" y1="0" x2="96" y2="0" stroke="red"/></svg>"#;
        let at96 = read_svg(svg.as_bytes(), &ReadOptions::default()).unwrap();
        assert!((at96.shapes[0].pts[1].0 - 25.4).abs() < 1e-9);
        let at72 = read_svg(
            svg.as_bytes(),
            &ReadOptions {
                dpi: 72.0,
                ..ReadOptions::default()
            },
        )
        .unwrap();
        assert!((at72.shapes[0].pts[1].0 - 96.0 * 25.4 / 72.0).abs() < 1e-9);
    }

    #[test]
    fn lengths_with_units_are_millimetres_whatever_the_dpi() {
        let svg = r#"<svg><line x1="0" y1="0" x2="1in" y2="2cm" stroke="red"/><rect x="5mm" y="0" width="10mm" height="1pc" stroke="red"/></svg>"#;
        let d = read_svg(
            svg.as_bytes(),
            &ReadOptions {
                dpi: 72.0,
                ..ReadOptions::default()
            },
        )
        .unwrap();
        assert!(close(d.shapes[0].pts[1], (25.4, 20.0)));
        // the rect: from x = 5 to 15, and a pica is 25.4 / 6 mm
        let r = &d.shapes[1].pts;
        assert!(close(r[0], (5.0, 0.0)) && close(r[1], (15.0, 0.0)));
        assert!((r[2].1 - 25.4 / 6.0).abs() < 1e-9);
    }

    #[test]
    fn translate_then_scale_moves_the_points_the_way_a_browser_does() {
        // scale first (it is the one nearest the point): (1,1) -> (2,2) -> (12,7), and (2,1) -> (4,2) -> (14,7)
        let d = read(
            r##"<svg><path d="M1 1 L2 1" stroke="#000" transform="translate(10 5) scale(2)"/></svg>"##,
        );
        assert_eq!(d.shapes[0].pts, vec![(12.0, 7.0), (14.0, 7.0)]);
    }

    #[test]
    fn a_rotation_turns_a_point_a_quarter_and_the_matrix_form_agrees() {
        let d = read(r#"<svg><path d="M0 0 L1 0" stroke="red" transform="rotate(90)"/></svg>"#);
        assert!(close(d.shapes[0].pts[1], (0.0, 1.0)));
        // rotate(90 10 10) takes (11, 10) to (10, 11)
        let d = read(
            r#"<svg><path d="M10 10 L11 10" stroke="red" transform="rotate(90 10 10)"/></svg>"#,
        );
        assert!(close(d.shapes[0].pts[0], (10.0, 10.0)) && close(d.shapes[0].pts[1], (10.0, 11.0)));
        let m = read(
            r#"<svg><path d="M1 2 L3 4" stroke="red" transform="matrix(0 1 -1 0 5 6)"/></svg>"#,
        );
        // x' = 0 x - y + 5 and y' = x + 0 y + 6: (1,2) -> (3,7) and (3,4) -> (1,9)
        assert_eq!(m.shapes[0].pts, vec![(3.0, 7.0), (1.0, 9.0)]);
    }

    #[test]
    fn the_transforms_of_nested_groups_are_multiplied() {
        let d = read(
            r#"<svg><g transform="translate(100 0)"><g transform="scale(2)"><path d="M1 1 L2 1" stroke="red"/></g></g></svg>"#,
        );
        assert_eq!(d.shapes[0].pts, vec![(102.0, 2.0), (104.0, 2.0)]);
    }

    #[test]
    fn relative_commands_and_the_implied_repeats() {
        // m 10 10 then the pairs 5 0 and 0 5 are two relative lines
        let d = read(r#"<svg><path d="m 10 10 l 5 0 0 5 z" stroke="red"/></svg>"#);
        assert_eq!(
            d.shapes[0].pts,
            vec![(10.0, 10.0), (15.0, 10.0), (15.0, 15.0)]
        );
        assert!(d.shapes[0].closed);
        // a pair after M is a line to
        let d = read(r#"<svg><path d="M 1 1 2 2 3 3" stroke="red"/></svg>"#);
        assert_eq!(d.shapes[0].pts.len(), 3);
        assert!(!d.shapes[0].closed);
    }

    #[test]
    fn horizontal_and_vertical_lines_keep_the_other_coordinate() {
        let d = read(r#"<svg><path d="M 0 0 H 10 V 10 H 0 Z" stroke="red"/></svg>"#);
        assert_eq!(
            d.shapes[0].pts,
            vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]
        );
        let rel = read(r#"<svg><path d="M 1 1 h 2 v 3 h -2 z" stroke="red"/></svg>"#);
        assert_eq!(
            rel.shapes[0].pts,
            vec![(1.0, 1.0), (3.0, 1.0), (3.0, 4.0), (1.0, 4.0)]
        );
    }

    #[test]
    fn numbers_may_be_written_together() {
        // 1.5.5 is 1.5 and .5; -1-2 is -1 and -2
        let d = read(r#"<svg><path d="M0,0L1.5.5-1-2" stroke="red"/></svg>"#);
        assert_eq!(d.shapes[0].pts, vec![(0.0, 0.0), (1.5, 0.5), (-1.0, -2.0)]);
        let e = read(r#"<svg><path d="M1e1 2E0 l5e-1 0" stroke="red"/></svg>"#);
        assert_eq!(e.shapes[0].pts, vec![(10.0, 2.0), (10.5, 2.0)]);
    }

    #[test]
    fn a_path_moves_again_after_z_from_the_start_of_the_shape() {
        let d = read(r#"<svg><path d="M 0 0 L 4 0 L 4 4 Z L 0 -4" stroke="red"/></svg>"#);
        assert_eq!(d.shapes.len(), 2);
        assert!(d.shapes[0].closed);
        assert_eq!(d.shapes[1].pts, vec![(0.0, 0.0), (0.0, -4.0)]);
    }

    #[test]
    fn arc_flags_may_be_written_without_spaces() {
        // the flags 1 and 0, then x = 10 and y = 0: a half circle of radius 5
        let d = read(r#"<svg><path d="M0 0 a5 5 0 1010 0" stroke="red"/></svg>"#);
        let pts = &d.shapes[0].pts;
        assert!(close(*pts.last().unwrap(), (10.0, 0.0)));
        for p in pts {
            assert!(
                (crate::vector::dist(*p, (5.0, 0.0)) - 5.0).abs() < 0.01 + 1e-9,
                "{p:?}"
            );
        }
    }

    #[test]
    fn a_smooth_cubic_reflects_the_last_control_point() {
        // the second curve starts at (10,0) with the control (10,-10) (the reflection of (10,10)) and ends at (20,0); at its middle x = 15 and y = -7.5
        let d = read_svg(
            br#"<svg><path d="M0 0 C 0 10 10 10 10 0 S 20 -10 20 0" stroke="red"/></svg>"#,
            &ReadOptions {
                tolerance_mm: 0.375,
                ..mm()
            },
        )
        .unwrap();
        assert!(
            d.shapes[0].pts.iter().any(|p| close(*p, (15.0, -7.5))),
            "{:?}",
            d.shapes[0].pts
        );
    }

    #[test]
    fn a_smooth_quadratic_reflects_the_last_control_point() {
        // the second curve has the control (15,-10); at its middle x = 15 and y = -5
        let d = read_svg(
            br#"<svg><path d="M0 0 Q 5 10 10 0 T 20 0" stroke="red"/></svg>"#,
            &ReadOptions {
                tolerance_mm: 0.1,
                ..mm()
            },
        )
        .unwrap();
        assert!(
            d.shapes[0].pts.iter().any(|p| close(*p, (15.0, -5.0))),
            "{:?}",
            d.shapes[0].pts
        );
    }

    #[test]
    fn the_basic_shapes() {
        let d = read(
            r#"<svg>
              <rect x="1" y="2" width="10" height="5" stroke="red"/>
              <line x1="0" y1="0" x2="3" y2="4" stroke="red"/>
              <polyline points="0,0 1,0 1,1" stroke="red"/>
              <polygon points="0,0 2,0 2,2 0,2" stroke="red"/>
            </svg>"#,
        );
        assert_eq!(d.shapes.len(), 4);
        assert_eq!(
            d.shapes[0].pts,
            vec![(1.0, 2.0), (11.0, 2.0), (11.0, 7.0), (1.0, 7.0)]
        );
        assert!(d.shapes[0].closed);
        assert_eq!(d.shapes[1].pts, vec![(0.0, 0.0), (3.0, 4.0)]);
        assert!(!d.shapes[2].closed);
        assert!(d.shapes[3].closed);
        assert_eq!(d.shapes[3].pts.len(), 4);
    }

    #[test]
    fn a_circle_and_an_ellipse_stay_within_the_tolerance() {
        let d = read(
            r#"<svg><circle cx="10" cy="10" r="5" stroke="blue"/><ellipse cx="0" cy="0" rx="8" ry="2" stroke="blue"/></svg>"#,
        );
        assert_eq!(d.shapes.len(), 2);
        let c = &d.shapes[0];
        assert!(c.closed);
        for p in &c.pts {
            assert!(
                (crate::vector::dist(*p, (10.0, 10.0)) - 5.0).abs() < 0.01 + 1e-9,
                "{p:?}"
            );
        }
        // the first point is the right end
        assert!(close(c.pts[0], (15.0, 10.0)));
        for p in &d.shapes[1].pts {
            let e = (p.0 / 8.0).powi(2) + (p.1 / 2.0).powi(2);
            assert!((e - 1.0).abs() < 0.01, "{p:?} {e}");
        }
    }

    #[test]
    fn a_rounded_rectangle_has_its_corners_cut_off() {
        let d =
            read(r#"<svg><rect x="0" y="0" width="20" height="10" rx="2" stroke="red"/></svg>"#);
        let pts = &d.shapes[0].pts;
        assert!(pts
            .iter()
            .all(|p| (-1e-9..=20.0 + 1e-9).contains(&p.0) && (-1e-9..=10.0 + 1e-9).contains(&p.1)));
        // the corner (0,0) is not a point of the shape, and (2,0) is
        assert!(!pts.iter().any(|p| close(*p, (0.0, 0.0))));
        assert!(pts.iter().any(|p| close(*p, (2.0, 0.0))));
    }

    #[test]
    fn colours_come_from_the_attributes_the_style_and_the_names() {
        let d = read(
            r##"<svg>
              <path d="M0 0 L1 0" stroke="red"/>
              <path d="M0 0 L2 0" style="stroke:#0F0;fill:none"/>
              <path d="M0 0 L3 0" stroke="rgb(0, 0, 255)"/>
              <path d="M0 0 L4 0" stroke="none" fill="#abc"/>
              <path d="M0 0 L5 0" stroke="none" fill="none"/>
              <path d="M0 0 L6 0" stroke="red" style="stroke:blue"/>
            </svg>"##,
        );
        let colors: Vec<_> = d.shapes.iter().map(|s| s.color.clone().unwrap()).collect();
        assert_eq!(
            colors,
            vec!["#ff0000", "#00ff00", "#0000ff", "#aabbcc", "#0000ff"]
        );
    }

    #[test]
    fn an_unstyled_shape_is_black_and_the_colour_is_inherited_from_the_group() {
        let d = read(
            r##"<svg><g stroke="#123456"><path d="M0 0 L1 0"/></g><path d="M0 0 L2 0"/></svg>"##,
        );
        assert_eq!(d.shapes[0].color.as_deref(), Some("#123456"));
        assert_eq!(d.shapes[1].color.as_deref(), Some("#000000"));
    }

    #[test]
    fn the_layers_of_inkscape_name_their_shapes() {
        let d = read(
            r#"<svg xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape">
              <g inkscape:groupmode="layer" inkscape:label="Holes"><path d="M0 0 L1 0" stroke="red"/></g>
              <g inkscape:groupmode="layer" id="outline"><g><path d="M0 0 L2 0" stroke="red"/></g></g>
              <path d="M0 0 L3 0" stroke="red"/>
            </svg>"#,
        );
        let layers: Vec<_> = d.shapes.iter().map(|s| s.layer.as_str()).collect();
        assert_eq!(layers, vec!["Holes", "outline", "default"]);
    }

    #[test]
    fn what_is_hidden_or_not_supported_is_skipped_with_a_note() {
        let d = read(
            r#"<svg>
              <defs><path d="M0 0 L9 0" stroke="red"/></defs>
              <g display="none"><path d="M0 0 L8 0" stroke="red"/></g>
              <path d="M0 0 L7 0" stroke="red" style="display:none"/>
              <script>if (a < b) { fetch("http://example.org/x") }</script>
              <image href="http://example.org/a.png" width="10" height="10"/>
              <use href="a"/>
              <style>.a { stroke: red }</style>
              <path d="M0 0 L1 0" stroke="red"/>
            </svg>"#,
        );
        assert_eq!(d.shapes.len(), 1);
        assert_eq!(d.shapes[0].pts[1], (1.0, 0.0));
        assert!(d.warnings.iter().any(|w| w.contains("script")));
        assert!(d.warnings.iter().any(|w| w.contains("image")));
        assert!(d.warnings.iter().any(|w| w.contains("use")));
        assert!(
            !d.warnings.iter().any(|w| w.starts_with("style")),
            "a rule of a class is read, so it is not said to be skipped"
        );
    }

    #[test]
    fn a_bad_path_is_skipped_and_the_rest_is_read() {
        let d = read(
            r#"<svg>
              <path d="M 0 0 L 5" stroke="red"/>
              <path d="L 1 1" stroke="red"/>
              <path d="M 0 0 X 1 1" stroke="red"/>
              <path d="M 0 0 L 1 0" stroke="red" transform="bogus(1)"/>
              <path d="M 0 0 L 2 0" stroke="red"/>
            </svg>"#,
        );
        assert_eq!(d.shapes.len(), 1);
        assert_eq!(d.shapes[0].pts[1], (2.0, 0.0));
        assert!(d.warnings.len() >= 4, "{:?}", d.warnings);
    }

    #[test]
    fn entities_are_never_expanded_and_declaring_one_is_an_error() {
        let bomb = r#"<?xml version="1.0"?><!DOCTYPE svg [<!ENTITY a "aaaa"><!ENTITY b "&a;&a;&a;">]><svg><path d="M0 0 L1 0" stroke="red"/></svg>"#;
        assert!(read_svg(bomb.as_bytes(), &mm())
            .unwrap_err()
            .contains("entities"));
        let external = r#"<!DOCTYPE svg [<!ENTITY x SYSTEM "file:///etc/passwd">]><svg/>"#;
        assert!(read_svg(external.as_bytes(), &mm()).is_err());
        // a doctype without entities is skipped, and the predefined ones in an attribute are decoded
        let d = read(
            r#"<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd"><svg><path d="M0 0 L1 0" stroke="red" id="a&amp;b&#x41;&other;"/></svg>"#,
        );
        assert_eq!(d.shapes.len(), 1);
        assert_eq!(decode("a&amp;b&#x41;&#66;&other;&lt;"), "a&bAB&other;<");
        assert_eq!(decode("a & b &;"), "a & b &;");
    }

    #[test]
    fn the_limits_stop_the_reading() {
        let deep = format!("<svg>{}{}</svg>", "<g>".repeat(10), "</g>".repeat(10));
        let lim = |f: fn(&mut ReadOptions)| {
            let mut o = mm();
            f(&mut o);
            o
        };
        assert!(read_svg(deep.as_bytes(), &lim(|o| o.limits.max_depth = 5))
            .unwrap_err()
            .contains("max_depth"));
        assert!(read_svg(deep.as_bytes(), &mm()).is_ok());
        assert!(read_svg(deep.as_bytes(), &lim(|o| o.limits.max_nodes = 5))
            .unwrap_err()
            .contains("max_nodes"));
        assert!(
            read_svg(deep.as_bytes(), &lim(|o| o.limits.max_file_bytes = 10))
                .unwrap_err()
                .contains("max_file_bytes")
        );
        let many = r#"<svg><path d="M0 0 L1 0 L2 0 L3 0 L4 0 L5 0" stroke="red"/></svg>"#;
        assert!(read_svg(many.as_bytes(), &lim(|o| o.limits.max_points = 4))
            .unwrap_err()
            .contains("max_points"));
        let shapes =
            r#"<svg><path d="M0 0 L1 0" stroke="red"/><path d="M0 0 L2 0" stroke="red"/></svg>"#;
        assert!(
            read_svg(shapes.as_bytes(), &lim(|o| o.limits.max_shapes = 1))
                .unwrap_err()
                .contains("max_shapes")
        );
    }

    #[test]
    fn a_long_curve_is_cut_at_the_limit_of_pieces() {
        let o = ReadOptions {
            tolerance_mm: 0.001,
            limits: crate::vector::Limits {
                max_curve_segments: 7,
                ..crate::vector::Limits::default()
            },
            ..mm()
        };
        let d = read_svg(
            br#"<svg><path d="M0 0 C 0 100 100 100 100 0" stroke="red"/></svg>"#,
            &o,
        )
        .unwrap();
        // the first point and 7 pieces
        assert_eq!(d.shapes[0].pts.len(), 8);
    }

    #[test]
    fn things_that_are_not_svg_or_are_cut_short_are_errors() {
        for bad in [
            "",
            "hello",
            "<svg",
            "<svg><g></svg>",
            "<svg></g></svg>",
            "<svg><path d=\"M0 0\" stroke=red/></svg>",
            "<svg><!-- never closed",
            "<g><path d=\"M0 0 L1 1\" stroke=\"red\"/></g>",
            "<svg a=\"1\" a",
        ] {
            assert!(read_svg(bad.as_bytes(), &mm()).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_file_cut_at_any_place_or_made_of_garbage_never_panics() {
        let svg = r##"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" width="10mm" height="10mm" viewBox="0 0 10 10"><g transform="translate(1 1)"><path d="M0 0 C 1 2 3 4 5 6 S 1 1 2 2 Q 1 1 2 2 T 3 3 A 1 2 3 1 0 4 4 Z" stroke="#f00" fill="none"/><circle cx="5" cy="5" r="2"/><rect x="1" y="1" width="3" height="3" rx="1"/><polygon points="0,0 1,1 2,0"/></g></svg>"##;
        for end in 0..=svg.len() {
            let _ = read_svg(&svg.as_bytes()[..end], &mm());
        }
        // random bytes and random damage to the valid file
        let mut seed = 12345u64;
        let mut next = move || {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) as usize
        };
        for _ in 0..300 {
            let mut bytes = svg.as_bytes().to_vec();
            for _ in 0..3 {
                let at = next() % bytes.len();
                bytes[at] = (next() % 256) as u8;
            }
            let _ = read_svg(&bytes, &mm());
        }
        for _ in 0..100 {
            let junk: Vec<u8> = (0..200).map(|_| (next() % 256) as u8).collect();
            let _ = read_svg(&junk, &mm());
        }
    }

    #[test]
    fn a_use_brings_in_the_element_it_refers_to_where_it_is_and_moved_by_x_and_y() {
        // the element can be in the defs, and it can come after the use
        let d = read(
            r##"<svg xmlns:xlink="http://www.w3.org/1999/xlink" width="100mm" height="100mm" viewBox="0 0 100 100">
              <use href="#r" x="10" y="5"/>
              <use xlink:href="#r" x="20"/>
              <defs><rect id="r" x="0" y="0" width="2" height="1" stroke="red" fill="none"/></defs>
            </svg>"##,
        );
        assert_eq!(d.shapes.len(), 2);
        assert!(close(d.shapes[0].pts[0], (10.0, 5.0)));
        assert!(close(d.shapes[0].pts[2], (12.0, 6.0)));
        assert!(close(d.shapes[1].pts[0], (20.0, 0.0)));
        assert!(d.warnings.is_empty(), "{:?}", d.warnings);
        // a shape in the open is drawn once more by the use
        let d =
            read(r##"<svg><path id="p" d="M0 0 L1 0" stroke="red"/><use href="#p" x="3"/></svg>"##);
        assert_eq!(d.shapes.len(), 2);
        assert_eq!(d.shapes[1].pts, vec![(3.0, 0.0), (4.0, 0.0)]);
    }

    #[test]
    fn a_use_has_its_transform_and_gives_its_paint_and_layer_to_what_it_brings() {
        let d = read(
            r##"<svg xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape">
              <defs><path id="p" d="M0 0 L1 0"/></defs>
              <g inkscape:groupmode="layer" inkscape:label="Holes" stroke="#0000ff" fill="none">
                <use href="#p" transform="scale(2)" x="1"/>
              </g>
            </svg>"##,
        );
        assert_eq!(d.shapes.len(), 1);
        // translate by x first, then the scale of the transform
        assert_eq!(d.shapes[0].pts, vec![(2.0, 0.0), (4.0, 0.0)]);
        assert_eq!(d.shapes[0].color.as_deref(), Some("#0000ff"));
        assert_eq!(d.shapes[0].layer, "Holes");
        // the paint of the element itself wins over the paint of the use
        let d = read(
            r##"<svg><defs><path id="p" d="M0 0 L1 0" stroke="#ff0000"/></defs><use href="#p" stroke="#00ff00"/></svg>"##,
        );
        assert_eq!(d.shapes[0].color.as_deref(), Some("#ff0000"));
        // a use that is hidden draws nothing
        let d = read(
            r##"<svg><defs><path id="p" d="M0 0 L1 0" stroke="red"/></defs><use href="#p" display="none"/></svg>"##,
        );
        assert!(d.shapes.is_empty());
    }

    #[test]
    fn a_symbol_is_scaled_to_the_size_of_the_use_that_brings_it() {
        let svg = |size: &str| {
            format!(
                r##"<svg><defs><symbol id="s" viewBox="0 0 10 10"><path d="M0 0 L10 0" stroke="red"/></symbol></defs><use href="#s" {size}/></svg>"##
            )
        };
        let d = read(&svg(r##"width="20" height="20""##));
        assert_eq!(d.shapes[0].pts, vec![(0.0, 0.0), (20.0, 0.0)]);
        // the shape is kept and centred when the use is taller than wide
        let d = read(&svg(r##"width="20" height="40""##));
        assert_eq!(d.shapes[0].pts, vec![(0.0, 10.0), (20.0, 10.0)]);
        // with no size the symbol is read as it is, and a symbol is never drawn where it is defined
        let d = read(&svg(""));
        assert_eq!(d.shapes[0].pts, vec![(0.0, 0.0), (10.0, 0.0)]);
        let d = read(r##"<svg><symbol id="s"><path d="M0 0 L1 0" stroke="red"/></symbol></svg>"##);
        assert!(d.shapes.is_empty());
    }

    #[test]
    fn a_use_can_bring_in_a_group_that_has_a_use() {
        let d = read(
            r##"<svg>
              <defs>
                <path id="a" d="M0 0 L1 0" stroke="red"/>
                <g id="b"><use href="#a" x="1"/><use href="#a" x="3"/></g>
              </defs>
              <use href="#b" y="1"/>
            </svg>"##,
        );
        assert_eq!(d.shapes.len(), 2);
        assert!(close(d.shapes[0].pts[0], (1.0, 1.0)));
        assert!(close(d.shapes[1].pts[0], (3.0, 1.0)));
    }

    #[test]
    fn a_use_that_leads_back_to_itself_is_an_error_and_a_use_never_followed_is_not() {
        for svg in [
            r##"<svg><g id="a"><use href="#a"/></g></svg>"##,
            r##"<svg><g id="a"><use href="#b"/></g><g id="b"><use href="#a"/></g></svg>"##,
            r##"<svg><defs><g id="a"><use href="#b"/></g><g id="b"><use href="#c"/></g><g id="c"><use href="#a"/></g></defs><use href="#a"/></svg>"##,
            r##"<svg><use id="u" href="#u"/></svg>"##,
        ] {
            let e = read_svg(svg.as_bytes(), &mm()).unwrap_err();
            assert!(e.contains("circular"), "{svg}: {e}");
        }
        // in the defs and not used, a loop is only text
        let d = read(
            r##"<svg><defs><g id="a"><use href="#a"/></g></defs><path d="M0 0 L1 0" stroke="red"/></svg>"##,
        );
        assert_eq!(d.shapes.len(), 1);
    }

    #[test]
    fn what_a_use_brings_in_counts_against_the_limits() {
        // each level uses the one before twice: 2 ^ 12 shapes from a file of a few hundred bytes
        let mut svg =
            String::from(r##"<svg><defs><rect id="l0" width="1" height="1" stroke="red"/>"##);
        for k in 1..=12 {
            let p = k - 1;
            svg.push_str(&format!(
                r##"<g id="l{k}"><use href="#l{p}"/><use href="#l{p}" x="1"/></g>"##
            ));
        }
        svg.push_str(r##"</defs><use href="#l12"/></svg>"##);
        let lim = |f: fn(&mut ReadOptions)| {
            let mut o = mm();
            f(&mut o);
            o
        };
        assert!(
            read_svg(svg.as_bytes(), &lim(|o| o.limits.max_nodes = 1000))
                .unwrap_err()
                .contains("max_nodes")
        );
        assert!(
            read_svg(svg.as_bytes(), &lim(|o| o.limits.max_shapes = 100))
                .unwrap_err()
                .contains("max_shapes")
        );
        // with room it is all there
        let d = read(&svg);
        assert_eq!(d.shapes.len(), 4096);
        // a chain of uses is as deep as the elements it brings in
        let mut chain = String::from(r##"<svg><defs><path id="c0" d="M0 0 L1 0" stroke="red"/>"##);
        for k in 1..=10 {
            chain.push_str(&format!(r##"<use id="c{k}" href="#c{}"/>"##, k - 1));
        }
        chain.push_str(r##"</defs><use href="#c10"/></svg>"##);
        assert_eq!(read(&chain).shapes.len(), 1);
        assert!(read_svg(chain.as_bytes(), &lim(|o| o.limits.max_depth = 5))
            .unwrap_err()
            .contains("max_depth"));
    }

    #[test]
    fn a_use_of_something_else_than_an_element_of_the_file_is_skipped_with_a_note() {
        let d = read(
            r##"<svg><path id="p" d="M0 0 L1 0" stroke="red"/>
              <use href="http://example.org/a.svg#p"/>
              <use href="file:///etc/passwd"/>
              <use href="other.svg#p"/>
              <use href="#nothing"/>
              <use/>
            </svg>"##,
        );
        assert_eq!(d.shapes.len(), 1);
        // the same note is told once
        assert_eq!(
            d.warnings.iter().filter(|w| w.contains("use")).count(),
            3,
            "{:?}",
            d.warnings
        );
        for want in ["outside the file", "#nothing", "no href"] {
            assert!(d.warnings.iter().any(|w| w.contains(want)), "{want}");
        }
    }
}

#[cfg(test)]
mod unseen_tests {
    use super::*;

    fn read(body: &str) -> Result<Drawing, String> {
        let svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100mm\" height=\"100mm\" viewBox=\"0 0 100 100\">{body}</svg>"
        );
        read_svg(svg.as_bytes(), &ReadOptions::default())
    }

    #[test]
    fn what_the_drawing_does_not_show_is_not_cut() {
        let rect = |a: &str| format!("<rect {a} x=\"1\" y=\"1\" width=\"10\" height=\"10\"/>");
        let body = [
            rect("visibility=\"hidden\""),
            rect("opacity=\"0\""),
            rect("style=\"fill:none;stroke:#000;stroke-opacity:0\""),
            "<g visibility=\"hidden\">".to_string()
                + &rect("")
                + &rect("visibility=\"visible\"")
                + "</g>",
        ]
        .concat();
        let d = read(&body).unwrap();
        assert_eq!(d.shapes.len(), 1, "{:?}", d.warnings);
        assert!(
            d.warnings.iter().any(|w| w == NOT_SHOWN),
            "{:?}",
            d.warnings
        );
    }

    #[test]
    fn a_clipped_or_masked_shape_refuses_the_drawing_and_says_why() {
        for attr in ["clip-path=\"url(#c)\"", "mask=\"url(#m)\""] {
            let e = read(&format!(
                "<g {attr}><rect x=\"1\" y=\"1\" width=\"10\" height=\"10\"/></g>"
            ))
            .unwrap_err();
            assert!(e.contains("clipped or masked"), "{e}");
        }
    }
}
