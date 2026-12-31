// =============================================================================
// EH3D-PHOENIX-LASER - src/nest.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-LASER - nesting: the parts of a drawing laid out on a sheet.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
//! The parts of a drawing laid out on a sheet of material so that they waste less of it. A part is a closed outline with everything that lies inside it (its holes, the islands of the holes
//! and any line or engraving that is inside), so that a part always moves as one. The parts are put in rows (shelves) by the box of each, largest first, with a free gap between boxes and a
//! margin at the edge of the sheet; with `Rotate::Quarter` a part may also be turned a quarter turn, and each part is laid with its long side along the row. This is a fast and simple way of
//! nesting, not the tightest: it works on boxes, never on the shapes inside them. It never makes a part smaller, never copies or drops one (a part that does not fit is an error that says how
//! many did not), and the result is checked before it is given: every point inside the sheet less the margin and every pair of boxes at least `gap_mm` apart. The result is a drawing again,
//! so it goes through the same settings, limits and checks as any other, and the identity of every object is kept. The sheet starts at the origin of the file.

use crate::vector::{bounds_of, Drawing, Pt, Shape};

/// The most parts that are laid out.
pub const MAX_PARTS: usize = 2000;
/// The most strokes that are looked at.
pub const MAX_SHAPES: usize = 20_000;
/// The largest side of a sheet, mm.
pub const MAX_SHEET_MM: f64 = 10_000.0;
/// The widest gap or margin, mm.
pub const MAX_GAP_MM: f64 = 100.0;

/// How a part may be turned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Rotate {
    /// A part keeps the way it stands.
    #[default]
    None,
    /// A part may be turned a quarter turn, and is laid with its long side along the row.
    Quarter,
}

impl Rotate {
    pub fn from_word(word: &str) -> Option<Rotate> {
        match word.trim().to_ascii_lowercase().as_str() {
            "none" | "off" | "no" => Some(Rotate::None),
            "quarter" | "90" => Some(Rotate::Quarter),
            _ => None,
        }
    }
}

/// What the layout is asked for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NestSettings {
    pub sheet_w_mm: f64,
    pub sheet_h_mm: f64,
    /// The free space between the boxes of two parts: more than the kerf, or two parts would cut each other.
    pub gap_mm: f64,
    /// The free space between the parts and the edge of the sheet.
    pub margin_mm: f64,
    pub rotate: Rotate,
}

impl NestSettings {
    pub fn validate(&self) -> Result<(), String> {
        for (name, v) in [
            ("sheet width", self.sheet_w_mm),
            ("sheet height", self.sheet_h_mm),
        ] {
            if !(v.is_finite() && (1.0..=MAX_SHEET_MM).contains(&v)) {
                return Err(format!(
                    "the {name} is {v} mm: it is from 1 to {MAX_SHEET_MM}"
                ));
            }
        }
        for (name, v) in [("gap", self.gap_mm), ("margin", self.margin_mm)] {
            if !(v.is_finite() && (0.0..=MAX_GAP_MM).contains(&v)) {
                return Err(format!(
                    "the {name} is {v} mm: it is from 0 to {MAX_GAP_MM}"
                ));
            }
        }
        if 2.0 * self.margin_mm >= self.sheet_w_mm.min(self.sheet_h_mm) {
            return Err("the margin leaves no room on the sheet".to_string());
        }
        Ok(())
    }
}

/// The result: the drawing with its parts moved, and what was done.
#[derive(Debug, Clone)]
pub struct Nested {
    pub drawing: Drawing,
    pub parts: usize,
    /// How many parts were turned.
    pub turned: usize,
    /// The box that holds everything laid out (width, height) in mm.
    pub used_mm: (f64, f64),
    /// The share of the sheet that the boxes of the parts cover, from 0 to 1.
    pub fill: f64,
}

#[derive(Debug, Clone, Copy)]
struct Box2 {
    lo: Pt,
    hi: Pt,
}

impl Box2 {
    fn w(&self) -> f64 {
        self.hi.0 - self.lo.0
    }
    fn h(&self) -> f64 {
        self.hi.1 - self.lo.1
    }
    fn contains_box(&self, o: &Box2) -> bool {
        o.lo.0 >= self.lo.0 && o.lo.1 >= self.lo.1 && o.hi.0 <= self.hi.0 && o.hi.1 <= self.hi.1
    }
}

fn box_of(s: &Shape) -> Option<Box2> {
    bounds_of(s.pts.iter().copied()).map(|(lo, hi)| Box2 { lo, hi })
}

/// Whether a point is inside a closed outline (even-odd).
fn inside(poly: &[Pt], p: Pt) -> bool {
    let mut c = false;
    let mut j = poly.len().wrapping_sub(1);
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            c = !c;
        }
        j = i;
    }
    c
}

/// How near the ends of two strokes are to be one line of the same outline, in mm.
const LOOSE_END_MM: f64 = 0.01;

/// The most open strokes whose ends are compared with each other (the search is quadratic).
const MAX_LOOSE: usize = 4_000;

/// The outlines drawn with loose strokes (a square made of four lines): for the first stroke of each, the strokes that make it and the closed line they draw.
fn loops_of(shapes: &[Shape]) -> std::collections::BTreeMap<usize, (Vec<usize>, Vec<Pt>)> {
    let mut found = std::collections::BTreeMap::new();
    let open: Vec<usize> = (0..shapes.len())
        .filter(|&i| !shapes[i].closed && shapes[i].pts.len() >= 2)
        .collect();
    if open.len() > MAX_LOOSE {
        return found;
    }
    let ends = |i: usize| [shapes[i].pts[0], shapes[i].pts[shapes[i].pts.len() - 1]];
    let meet = |a: usize, b: usize| {
        ends(a).iter().any(|p| {
            ends(b)
                .iter()
                .any(|q| (p.0 - q.0).hypot(p.1 - q.1) <= LOOSE_END_MM)
        })
    };
    let mut taken = vec![false; open.len()];
    for (seed, &first) in open.iter().enumerate() {
        if taken[seed] {
            continue;
        }
        taken[seed] = true;
        let mut group = vec![first];
        let mut next = 0;
        while next < group.len() {
            for (&other, seen) in open.iter().zip(taken.iter_mut()) {
                if !*seen && meet(group[next], other) {
                    *seen = true;
                    group.push(other);
                }
            }
            next += 1;
        }
        group.sort_unstable();
        let contours = group
            .iter()
            .map(|&i| crate::order::Contour {
                pts: shapes[i].pts.clone(),
                closed: false,
            })
            .collect();
        let joined = crate::order::join(contours, LOOSE_END_MM, MAX_LOOSE);
        if let [one] = joined.as_slice() {
            if one.closed && one.pts.len() >= 3 {
                found.insert(group[0], (group, one.pts.clone()));
            }
        }
    }
    found
}

/// The line that stands for the part of the stroke `r` in a layout by outlines: the loop its loose strokes draw, or the stroke itself.
fn outline_points(
    shapes: &[Shape],
    loops: &std::collections::BTreeMap<usize, (Vec<usize>, Vec<Pt>)>,
    r: usize,
) -> (Vec<Pt>, bool) {
    match loops.get(&r) {
        Some((_, ring)) => (ring.clone(), true),
        None => (shapes[r].pts.clone(), shapes[r].closed),
    }
}

/// For each stroke, the part it belongs to: a closed stroke that lies inside another one belongs to the smallest one that holds it, and an open stroke belongs to the part that holds
/// its first point (or to a part of its own). Loose strokes that draw a closed line together are one outline.
fn parts_of(shapes: &[Shape]) -> Vec<usize> {
    let loops = loops_of(shapes);
    let mut leader: Vec<usize> = (0..shapes.len()).collect();
    for (&first, (members, _)) in &loops {
        for &i in members {
            leader[i] = first;
        }
    }
    let ring = |i: usize| loops.get(&i).map_or(&shapes[i].pts, |(_, ring)| ring);
    let closes = |i: usize| shapes[i].closed || loops.contains_key(&i);
    let boxes: Vec<Option<Box2>> = (0..shapes.len())
        .map(|i| bounds_of(ring(i).iter().copied()).map(|(lo, hi)| Box2 { lo, hi }))
        .collect();
    let area = |i: usize| boxes[i].map_or(0.0, |b| b.w() * b.h());
    let mut parent: Vec<Option<usize>> = vec![None; shapes.len()];
    for i in 0..shapes.len() {
        if leader[i] != i {
            parent[i] = Some(leader[i]);
            continue;
        }
        let Some(bi) = boxes[i] else { continue };
        let mut best: Option<usize> = None;
        for j in 0..shapes.len() {
            if i == j || leader[j] != j || !closes(j) || ring(j).len() < 3 {
                continue;
            }
            let Some(bj) = boxes[j] else { continue };
            // an outline holds a stroke when its box holds the box of the stroke, it is the larger one, and the first point of the stroke is inside
            let larger = area(j) > area(i) || (area(j) == area(i) && j < i && closes(i));
            if larger
                && bj.contains_box(&bi)
                && inside(ring(j), ring(i)[0])
                && best.is_none_or(|b| area(j) < area(b))
            {
                best = Some(j);
            }
        }
        parent[i] = best;
    }
    // the root of each stroke, with a guard against a loop
    (0..shapes.len())
        .map(|i| {
            let mut at = i;
            for _ in 0..shapes.len() {
                match parent[at] {
                    Some(p) => at = p,
                    None => break,
                }
            }
            at
        })
        .collect()
}

/// The most sides of holes that are looked at while small parts are put into holes; what is left then stays out of them.
const HOLE_BUDGET: usize = 40_000_000;

/// A hole of a part: a closed outline on the layer of the outline of the part, right inside it, with nothing drawn in it.
struct Hole {
    host: usize,
    shape: usize,
    lo: Pt,
    hi: Pt,
    /// The boxes of the parts that were put in it.
    used: Vec<(Pt, (f64, f64))>,
}

/// The sides of a stroke (the closing one too when it is closed).
fn sides(s: &Shape) -> impl Iterator<Item = (Pt, Pt)> + '_ {
    let n = s.pts.len();
    let count = if s.closed { n } else { n.saturating_sub(1) };
    (0..count).map(move |i| (s.pts[i], s.pts[(i + 1) % n]))
}

fn turn(a: Pt, b: Pt, c: Pt) -> f64 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

/// Whether two sides cross each other (an end that only touches is not a crossing).
fn cross(a: (Pt, Pt), b: (Pt, Pt)) -> bool {
    turn(a.0, a.1, b.0) * turn(a.0, a.1, b.1) < 0.0
        && turn(b.0, b.1, a.0) * turn(b.0, b.1, a.1) < 0.0
}

/// Whether a side touches the box from `lo` to `hi`.
fn side_in_box(a: Pt, b: Pt, lo: Pt, hi: Pt) -> bool {
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    let d = (b.0 - a.0, b.1 - a.1);
    for (p, q) in [
        (-d.0, a.0 - lo.0),
        (d.0, hi.0 - a.0),
        (-d.1, a.1 - lo.1),
        (d.1, hi.1 - a.1),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return false;
            }
        } else if p < 0.0 {
            t0 = t0.max(q / p);
        } else {
            t1 = t1.min(q / p);
        }
    }
    t0 <= t1
}

/// The first free place of a box of `size` in a hole, `gap` away from its outline and from the parts that are already in it, looking from the lower left corner.
fn place_in_hole(
    outline: &Shape,
    hole: &Hole,
    size: (f64, f64),
    gap: f64,
    budget: &mut usize,
) -> Option<Pt> {
    let room = (hole.hi.0 - hole.lo.0, hole.hi.1 - hole.lo.1);
    if size.0 + 2.0 * gap > room.0 || size.1 + 2.0 * gap > room.1 {
        return None;
    }
    let step = (room.0.max(room.1) / 200.0).max(0.25);
    let cost = outline.pts.len() + hole.used.len() + 1;
    // the box that must be clear is a hair smaller than the part with its gap, so that a part that fits exactly is taken
    let slack = gap - 1e-7;
    let mut y = hole.lo.1 + gap;
    while y + size.1 + gap <= hole.hi.1 + 1e-9 {
        let mut x = hole.lo.0 + gap;
        while x + size.0 + gap <= hole.hi.0 + 1e-9 {
            *budget = budget.checked_sub(cost)?;
            let apart = hole.used.iter().all(|(at, d)| {
                x + size.0 + gap <= at.0 + 1e-9
                    || at.0 + d.0 + gap <= x + 1e-9
                    || y + size.1 + gap <= at.1 + 1e-9
                    || at.1 + d.1 + gap <= y + 1e-9
            });
            let lo = (x - slack, y - slack);
            let hi = (x + size.0 + slack, y + size.1 + slack);
            if apart
                && inside(&outline.pts, (x + size.0 / 2.0, y + size.1 / 2.0))
                && !sides(outline).any(|(a, b)| side_in_box(a, b, lo, hi))
            {
                return Some((x, y));
            }
            x += step;
        }
        y += step;
    }
    None
}

/// Puts small parts into the holes of larger ones, before the layout: a part that is moved into a hole belongs to the part with the hole from then on, so it goes wherever that part is
/// laid. Only a part with a closed outline is moved, and only into a closed outline that is on the same layer as the outline of its part, right inside it and with nothing drawn in it
/// (an engraved shape on another layer is never taken for a hole), `gap_mm` away from the outline of the hole and from the others in it, also turned a quarter when the settings let
/// it. A part that was put in a hole is not given parts of its own. Returns the drawing and how many parts were put into holes.
pub fn fill_holes(drawing: &Drawing, s: &NestSettings) -> Result<(Drawing, usize), String> {
    s.validate()?;
    if drawing.shapes.len() > MAX_SHAPES {
        return Err(format!(
            "the drawing has {} strokes: nesting takes at most {MAX_SHAPES}",
            drawing.shapes.len()
        ));
    }
    if drawing
        .shapes
        .iter()
        .any(|x| x.pts.iter().any(|p| !p.0.is_finite() || !p.1.is_finite()))
    {
        return Err("a point of the drawing is not a number".to_string());
    }
    let shapes = &drawing.shapes;
    let root = parts_of(shapes);
    let mut members: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for (i, r) in root.iter().enumerate() {
        if !shapes[i].pts.is_empty() {
            members.entry(*r).or_default().push(i);
        }
    }
    if members.len() > MAX_PARTS {
        return Err(format!(
            "the drawing has {} parts: nesting takes at most {MAX_PARTS}",
            members.len()
        ));
    }
    let outline = |i: usize| shapes[i].closed && shapes[i].pts.len() >= 3;
    let mut boxes: std::collections::BTreeMap<usize, Box2> = Default::default();
    for (r, of) in &members {
        let pts = of.iter().flat_map(|&i| shapes[i].pts.iter().copied());
        if let Some((lo, hi)) = bounds_of(pts) {
            boxes.insert(*r, Box2 { lo, hi });
        }
    }
    let mut holes: Vec<Hole> = Vec::new();
    for (&r, of) in &members {
        if !outline(r) {
            continue;
        }
        for &i in of {
            if i == r || !outline(i) || shapes[i].layer != shapes[r].layer {
                continue;
            }
            let empty = of.iter().filter(|&&j| j != r && j != i).all(|&j| {
                !shapes[j].pts.iter().any(|&p| inside(&shapes[i].pts, p))
                    && !(outline(j) && inside(&shapes[j].pts, shapes[i].pts[0]))
                    && !sides(&shapes[j]).any(|a| sides(&shapes[i]).any(|b| cross(a, b)))
            });
            if let Some(b) = box_of(&shapes[i]).filter(|_| empty) {
                holes.push(Hole {
                    host: r,
                    shape: i,
                    lo: b.lo,
                    hi: b.hi,
                    used: Vec::new(),
                });
            }
        }
    }
    let area = |r: &usize| boxes.get(r).map_or(0.0, |b| b.w() * b.h());
    let mut order: Vec<usize> = members.keys().copied().collect();
    order.sort_by(|a, b| area(b).total_cmp(&area(a)).then(a.cmp(b)));
    let mut out = drawing.clone();
    let mut moved: Vec<(usize, usize)> = Vec::new();
    let mut budget = HOLE_BUDGET;
    for part in order {
        if !outline(part) {
            continue;
        }
        let Some(&b) = boxes.get(&part) else { continue };
        let mut ways = vec![((b.w(), b.h()), false)];
        if s.rotate == Rotate::Quarter {
            ways.push(((b.h(), b.w()), true));
        }
        let mut found = None;
        'holes: for (at, hole) in holes.iter().enumerate() {
            if hole.host == part || moved.iter().any(|&(p, _)| p == hole.host) {
                continue;
            }
            for &(size, turned) in &ways {
                if let Some(to) =
                    place_in_hole(&shapes[hole.shape], hole, size, s.gap_mm, &mut budget)
                {
                    found = Some((at, to, size, turned));
                    break 'holes;
                }
            }
        }
        let Some((at, to, size, turned)) = found else {
            continue;
        };
        for &i in members.get(&part).into_iter().flatten() {
            out.shapes[i].pts = shapes[i]
                .pts
                .iter()
                .map(|p| {
                    let (px, py) = (p.0 - b.lo.0, p.1 - b.lo.1);
                    if turned {
                        (to.0 + py, to.1 + (b.w() - px))
                    } else {
                        (to.0 + px, to.1 + py)
                    }
                })
                .collect();
        }
        holes[at].used.push((to, size));
        moved.push((part, holes[at].host));
    }
    // every part that was moved must now be seen as a piece of the part with the hole, or the layout would tear them apart
    let after = parts_of(&out.shapes);
    if moved.iter().any(|&(part, host)| after[part] != after[host]) {
        return Err("a part could not be kept inside its hole: nothing was laid out".to_string());
    }
    Ok((out, moved.len()))
}

/// Lays the parts of `drawing` out on the sheet. A drawing with nothing in it, or a part that does not fit the sheet, is an error and nothing is changed.
pub fn nest(drawing: &Drawing, s: &NestSettings) -> Result<Nested, String> {
    nest_boxes(drawing, s, &[], None)
}

/// A rectangle of the sheet that no part may touch, as its lower left and upper right corner, in the coordinates of the drawing.
pub type KeepOut = (Pt, Pt);

/// Whether a box at `lo` of `size` touches one of the rectangles that are kept out of.
fn kept(keep: &[KeepOut], lo: Pt, size: (f64, f64)) -> Option<&KeepOut> {
    keep.iter().find(|z| {
        lo.0 <= z.1 .0 && lo.0 + size.0 >= z.0 .0 && lo.1 <= z.1 .1 && lo.1 + size.1 >= z.0 .1
    })
}

/// The layout of one sheet: what [`nest`] or [`nest_by_shape`] does, with rectangles that are kept out of, and with what does not fit given back instead of being an error.
#[derive(Debug, Clone)]
pub struct Partial {
    pub nested: Nested,
    /// The strokes of the drawing that are not on this sheet, as a drawing of their own (empty when everything fits).
    pub left: Drawing,
}

/// Lays out what fits on one sheet, by boxes or by outlines. It is an error when nothing fits.
pub fn nest_partial(
    drawing: &Drawing,
    s: &NestSettings,
    keep: &[KeepOut],
    by_shape: bool,
) -> Result<Partial, String> {
    let mut left = Vec::new();
    let mut nested = if by_shape {
        nest_shapes(drawing, s, keep, Some(&mut left))?
    } else {
        nest_boxes(drawing, s, keep, Some(&mut left))?
    };
    nested.drawing.shapes.retain(|sh| !sh.pts.is_empty());
    let mut rest = drawing.clone();
    let mut i = 0usize;
    rest.shapes.retain(|_| {
        i += 1;
        left.contains(&(i - 1))
    });
    Ok(Partial { nested, left: rest })
}

fn nest_boxes(
    drawing: &Drawing,
    s: &NestSettings,
    keep: &[KeepOut],
    partial: Option<&mut Vec<usize>>,
) -> Result<Nested, String> {
    s.validate()?;
    if drawing.shapes.is_empty() || drawing.shapes.iter().all(|x| x.pts.is_empty()) {
        return Err("the drawing has no shape to lay out".to_string());
    }
    if drawing
        .shapes
        .iter()
        .any(|x| x.pts.iter().any(|p| !p.0.is_finite() || !p.1.is_finite()))
    {
        return Err("a point of the drawing is not a number".to_string());
    }
    if drawing.shapes.len() > MAX_SHAPES {
        return Err(format!(
            "the drawing has {} strokes: nesting takes at most {MAX_SHAPES}",
            drawing.shapes.len()
        ));
    }
    let root = parts_of(&drawing.shapes);
    let mut roots: Vec<usize> = root.clone();
    roots.sort_unstable();
    roots.dedup();
    if roots.len() > MAX_PARTS {
        return Err(format!(
            "the drawing has {} parts: nesting takes at most {MAX_PARTS}",
            roots.len()
        ));
    }
    // the box of each part: all its points
    let mut parts: Vec<(usize, Box2)> = Vec::new();
    for r in &roots {
        let pts = drawing
            .shapes
            .iter()
            .zip(&root)
            .filter(|(_, rr)| *rr == r)
            .flat_map(|(sh, _)| sh.pts.iter().copied());
        if let Some((lo, hi)) = bounds_of(pts) {
            parts.push((*r, Box2 { lo, hi }));
        }
    }
    let (inner_w, inner_h) = (
        s.sheet_w_mm - 2.0 * s.margin_mm,
        s.sheet_h_mm - 2.0 * s.margin_mm,
    );
    // each part is laid with its long side along the row when it may be turned
    let mut order: Vec<(usize, Box2, bool)> = parts
        .iter()
        .map(|(r, b)| {
            let turn = s.rotate == Rotate::Quarter && b.h() > b.w();
            (*r, *b, turn)
        })
        .collect();
    let size = |b: &Box2, turn: bool| if turn { (b.h(), b.w()) } else { (b.w(), b.h()) };
    order.sort_by(|a, b| {
        let (ha, hb) = (size(&a.1, a.2).1, size(&b.1, b.2).1);
        hb.partial_cmp(&ha)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.0.cmp(&b.0))
    });
    // the shelves
    let mut placed: Vec<(usize, Pt, bool, (f64, f64))> = Vec::new();
    let (mut x, mut y, mut shelf_h) = (0.0f64, 0.0f64, 0.0f64);
    let mut left_out: Vec<usize> = Vec::new();
    for (r, b, turn) in &order {
        let mut turn = *turn;
        let mut dim = size(b, turn);
        // a part that does not fit the sheet as it lies may fit the other way
        if (dim.0 > inner_w + 1e-9 || dim.1 > inner_h + 1e-9) && s.rotate == Rotate::Quarter {
            turn = !turn;
            dim = size(b, turn);
        }
        if dim.0 > inner_w + 1e-9 || dim.1 > inner_h + 1e-9 {
            left_out.push(*r);
            continue;
        }
        // where the search began: a part that does not fit moves nothing
        let before = (x, y, shelf_h);
        let fits = loop {
            if x > 0.0 && x + dim.0 > inner_w + 1e-9 {
                if shelf_h > 0.0 {
                    y += shelf_h + s.gap_mm;
                } else {
                    // nothing stands in this row: go on above the lowest rectangle that is in the way
                    let up = keep
                        .iter()
                        .map(|z| z.1 .1 - s.margin_mm + 1e-6)
                        .filter(|top| *top > y)
                        .fold(f64::INFINITY, f64::min);
                    y = up;
                }
                x = 0.0;
                shelf_h = 0.0;
            }
            if y + dim.1 > inner_h + 1e-9 {
                break false;
            }
            if x + dim.0 > inner_w + 1e-9 {
                continue;
            }
            match kept(keep, (s.margin_mm + x, s.margin_mm + y), dim) {
                Some(z) => {
                    x = z.1 .0 - s.margin_mm + 1e-6;
                    // past the right edge of the sheet: the next round starts a new row
                    x = x.max(1e-6);
                }
                None => break true,
            }
        };
        if !fits {
            (x, y, shelf_h) = before;
            left_out.push(*r);
            continue;
        }
        placed.push((*r, (s.margin_mm + x, s.margin_mm + y), turn, dim));
        x += dim.0 + s.gap_mm;
        shelf_h = shelf_h.max(dim.1);
    }
    if !left_out.is_empty() {
        match partial {
            Some(out) if !placed.is_empty() => out.extend(
                root.iter()
                    .enumerate()
                    .filter(|(_, r)| left_out.contains(r))
                    .map(|(i, _)| i),
            ),
            _ => {
                return Err(format!(
                    "{} of {} parts do not fit the sheet of {} x {} mm (the gap is {} mm and the margin {} mm): nothing was laid out",
                    left_out.len(),
                    parts.len(),
                    s.sheet_w_mm,
                    s.sheet_h_mm,
                    s.gap_mm,
                    s.margin_mm
                ));
            }
        }
    }
    // the move of each part: out of its box and into its place, turned a quarter turn when it is to be
    let mut out = drawing.clone();
    out.page_height_mm = None;
    for sh in &mut out.shapes {
        sh.pts.clear();
    }
    let mut turned = 0usize;
    for (r, to, turn, _) in &placed {
        let b = parts
            .iter()
            .find(|p| p.0 == *r)
            .map(|p| p.1)
            .unwrap_or(Box2 {
                lo: (0.0, 0.0),
                hi: (0.0, 0.0),
            });
        if *turn {
            turned += 1;
        }
        for (i, (src, rr)) in drawing.shapes.iter().zip(&root).enumerate() {
            if rr != r {
                continue;
            }
            out.shapes[i].pts = src
                .pts
                .iter()
                .map(|p| {
                    let (px, py) = (p.0 - b.lo.0, p.1 - b.lo.1);
                    if *turn {
                        (to.0 + py, to.1 + (b.w() - px))
                    } else {
                        (to.0 + px, to.1 + py)
                    }
                })
                .collect();
        }
    }
    let boxes: Vec<(Pt, (f64, f64))> = placed.iter().map(|(_, to, _, d)| (*to, *d)).collect();
    verify(&out, &boxes, s)?;
    let used = boxes.iter().fold((0.0f64, 0.0f64), |m, (to, d)| {
        (m.0.max(to.0 + d.0), m.1.max(to.1 + d.1))
    });
    let covered: f64 = boxes.iter().map(|(_, d)| d.0 * d.1).sum();
    Ok(Nested {
        drawing: out,
        parts: placed.len(),
        turned,
        used_mm: used,
        fill: covered / (s.sheet_w_mm * s.sheet_h_mm),
    })
}

/// The check that a layout is as it was asked: no point is outside the sheet less its margin and no two boxes of parts are closer than the gap.
pub fn verify(
    drawing: &Drawing,
    boxes: &[(Pt, (f64, f64))],
    s: &NestSettings,
) -> Result<(), String> {
    let eps = 1e-6;
    for sh in &drawing.shapes {
        for p in &sh.pts {
            if !(p.0.is_finite() && p.1.is_finite())
                || p.0 < s.margin_mm - eps
                || p.1 < s.margin_mm - eps
                || p.0 > s.sheet_w_mm - s.margin_mm + eps
                || p.1 > s.sheet_h_mm - s.margin_mm + eps
            {
                return Err(
                    "a point of the layout is outside of the sheet less its margin".to_string(),
                );
            }
        }
    }
    for (i, (a, da)) in boxes.iter().enumerate() {
        for (b, db) in &boxes[i + 1..] {
            let apart_x = a.0 + da.0 + s.gap_mm <= b.0 + eps || b.0 + db.0 + s.gap_mm <= a.0 + eps;
            let apart_y = a.1 + da.1 + s.gap_mm <= b.1 + eps || b.1 + db.1 + s.gap_mm <= a.1 + eps;
            if !(apart_x || apart_y) {
                return Err("two parts are closer than the gap".to_string());
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Nesting by shape
// ---------------------------------------------------------------------------------------------

/// The most parts that are laid out by their shapes (the search for a place is slower than the one of the boxes).
pub const MAX_SHAPE_PARTS: usize = 150;
/// The most steps of the search for a place, in tens of millions: a layout that needs more is refused and says so.
const SHAPE_WORK_LIMIT: u64 = 60_000_000;

/// The distance between two points.
fn dist(a: Pt, b: Pt) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// The distance from a point to a segment.
fn point_segment(p: Pt, a: Pt, b: Pt) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    if len2 <= 0.0 {
        return dist(p, a);
    }
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0);
    dist(p, (a.0 + t * dx, a.1 + t * dy))
}

/// The side of `c` seen from the line `a` to `b`: positive, negative or 0.
fn side(a: Pt, b: Pt, c: Pt) -> f64 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

/// The distance between two segments: 0 when they cross.
fn segment_segment(a: Pt, b: Pt, c: Pt, d: Pt) -> f64 {
    let (d1, d2, d3, d4) = (side(c, d, a), side(c, d, b), side(a, b, c), side(a, b, d));
    if ((d1 > 0.0) != (d2 > 0.0))
        && ((d3 > 0.0) != (d4 > 0.0))
        && d1 != 0.0
        && d2 != 0.0
        && d3 != 0.0
        && d4 != 0.0
    {
        return 0.0;
    }
    point_segment(a, c, d)
        .min(point_segment(b, c, d))
        .min(point_segment(c, a, b))
        .min(point_segment(d, a, b))
}

/// The outline of a part as it lies on the sheet.
#[derive(Debug, Clone)]
struct Outline {
    pts: Vec<Pt>,
    closed: bool,
    lo: Pt,
    hi: Pt,
}

impl Outline {
    fn new(pts: Vec<Pt>, closed: bool) -> Outline {
        let (lo, hi) = bounds_of(pts.iter().copied()).unwrap_or(((0.0, 0.0), (0.0, 0.0)));
        Outline {
            pts,
            closed,
            lo,
            hi,
        }
    }

    /// The outline moved by `by`.
    fn moved(&self, by: Pt) -> Outline {
        Outline {
            pts: self.pts.iter().map(|p| (p.0 + by.0, p.1 + by.1)).collect(),
            closed: self.closed,
            lo: (self.lo.0 + by.0, self.lo.1 + by.1),
            hi: (self.hi.0 + by.0, self.hi.1 + by.1),
        }
    }

    /// The segments of the outline (the last one back to the first for a closed one).
    fn segments(&self) -> impl Iterator<Item = (Pt, Pt)> + '_ {
        let n = self.pts.len();
        let count = if self.closed && n > 2 {
            n
        } else {
            n.saturating_sub(1)
        };
        (0..count).map(move |i| (self.pts[i], self.pts[(i + 1) % n]))
    }
}

/// Whether two outlines are closer than `gap` (or cross, or one lies inside the other).
fn too_close(a: &Outline, b: &Outline, gap: f64) -> bool {
    let tol = 1e-9;
    if a.hi.0 + gap <= b.lo.0 + tol
        || b.hi.0 + gap <= a.lo.0 + tol
        || a.hi.1 + gap <= b.lo.1 + tol
        || b.hi.1 + gap <= a.lo.1 + tol
    {
        return false;
    }
    for (p, q) in a.segments() {
        for (r, s) in b.segments() {
            if segment_segment(p, q, r, s) < gap - tol {
                return true;
            }
        }
    }
    (a.closed && a.pts.len() > 2 && b.pts.first().is_some_and(|p| inside(&a.pts, *p)))
        || (b.closed && b.pts.len() > 2 && a.pts.first().is_some_and(|p| inside(&b.pts, *p)))
}

/// The area of a closed outline (0 for an open one).
fn area_of(o: &Outline) -> f64 {
    if !o.closed || o.pts.len() < 3 {
        return 0.0;
    }
    let n = o.pts.len();
    (0..n)
        .map(|i| {
            let (a, b) = (o.pts[i], o.pts[(i + 1) % n]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum::<f64>()
        .abs()
        / 2.0
}

/// A point turned a quarter turn in a box that is `w` wide (the same turn as the one of the boxes).
fn quarter(p: Pt, w: f64) -> Pt {
    (p.1, w - p.0)
}

/// Lays the parts of `drawing` out on the sheet by their shapes: each part (its outline, the closed stroke that holds the rest of it, or its own stroke when it is open) is put at the place
/// nearest to the lower left corner of the sheet where its outline is at least `gap_mm` from the outlines already laid, trying the quarter turns when `rotate` is `Quarter`. A part is never
/// put into the hole of another one (only the outline is looked at), and the holes, islands and engravings of a part move with it. It never copies, drops or shrinks a part, and what it
/// gives is checked again before it is returned. At most [`MAX_SHAPE_PARTS`] parts; a layout that needs more search than the program allows is an error that says to use the boxes.
pub fn nest_by_shape(drawing: &Drawing, s: &NestSettings) -> Result<Nested, String> {
    nest_shapes(drawing, s, &[], None)
}

fn nest_shapes(
    drawing: &Drawing,
    s: &NestSettings,
    keep: &[KeepOut],
    partial: Option<&mut Vec<usize>>,
) -> Result<Nested, String> {
    s.validate()?;
    if drawing.shapes.is_empty() || drawing.shapes.iter().all(|x| x.pts.is_empty()) {
        return Err("the drawing has no shape to lay out".to_string());
    }
    if drawing
        .shapes
        .iter()
        .any(|x| x.pts.iter().any(|p| !p.0.is_finite() || !p.1.is_finite()))
    {
        return Err("a point of the drawing is not a number".to_string());
    }
    if drawing.shapes.len() > MAX_SHAPES {
        return Err(format!(
            "the drawing has {} strokes: nesting takes at most {MAX_SHAPES}",
            drawing.shapes.len()
        ));
    }
    let root = parts_of(&drawing.shapes);
    let mut roots: Vec<usize> = root.clone();
    roots.sort_unstable();
    roots.dedup();
    if roots.len() > MAX_SHAPE_PARTS {
        return Err(format!(
            "the drawing has {} parts: nesting by shape takes at most {MAX_SHAPE_PARTS} (nesting by box takes {MAX_PARTS})",
            roots.len()
        ));
    }
    let (inner_w, inner_h) = (
        s.sheet_w_mm - 2.0 * s.margin_mm,
        s.sheet_h_mm - 2.0 * s.margin_mm,
    );
    let loops = loops_of(&drawing.shapes);
    // the outline of each part, with its lower left corner at the origin, and the box of the whole part
    struct Part {
        root: usize,
        outline: Outline,
        whole: Box2,
    }
    let mut parts: Vec<Part> = Vec::new();
    for r in &roots {
        let pts = drawing
            .shapes
            .iter()
            .zip(&root)
            .filter(|(_, rr)| *rr == r)
            .flat_map(|(sh, _)| sh.pts.iter().copied());
        let Some((lo, hi)) = bounds_of(pts) else {
            continue;
        };
        let (line, closed) = outline_points(&drawing.shapes, &loops, *r);
        let outline = Outline::new(
            line.iter().map(|p| (p.0 - lo.0, p.1 - lo.1)).collect(),
            closed,
        );
        parts.push(Part {
            root: *r,
            outline,
            whole: Box2 { lo, hi },
        });
    }
    // the largest first: they are the hardest to place
    parts.sort_by(|a, b| {
        let (aa, ab) = (a.whole.w() * a.whole.h(), b.whole.w() * b.whole.h());
        ab.partial_cmp(&aa)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.root.cmp(&b.root))
    });
    let turns: &[u8] = if s.rotate == Rotate::Quarter {
        &[0, 1, 2, 3]
    } else {
        &[0]
    };
    // the step of the search: 1 mm, coarser on a big sheet so that the search stays short
    let step = (inner_w.max(inner_h) / 150.0).max(1.0);
    let mut work = 0u64;
    let mut laid: Vec<Outline> = Vec::new();
    // for each part, the turns it was given and where its box starts
    let mut placed: Vec<(usize, u8, Pt)> = Vec::new();
    let mut left_out: Vec<usize> = Vec::new();
    for part in &parts {
        let mut best: Option<(f64, f64, u8, Outline)> = None;
        for &k in turns {
            // the outline and the box turned k quarter turns
            let (mut pts, mut w, mut h) =
                (part.outline.pts.clone(), part.whole.w(), part.whole.h());
            for _ in 0..k {
                pts = pts.iter().map(|p| quarter(*p, w)).collect();
                std::mem::swap(&mut w, &mut h);
            }
            if w > inner_w + 1e-9 || h > inner_h + 1e-9 {
                continue;
            }
            let turned = Outline::new(pts, part.outline.closed);
            let (max_x, max_y) = (inner_w - w, inner_h - h);
            let mut y = 0.0f64;
            'rows: loop {
                let mut x = 0.0f64;
                loop {
                    if best.as_ref().is_some_and(|b| (b.1, b.0) <= (y, x)) {
                        break 'rows;
                    }
                    let at = turned.moved((s.margin_mm + x, s.margin_mm + y));
                    work += laid.len() as u64 + 1;
                    if work > SHAPE_WORK_LIMIT {
                        return Err("the layout by shape needs more search than the program allows: lay the parts out by their boxes (--by box) or on a bigger step".to_string());
                    }
                    if kept(keep, (s.margin_mm + x, s.margin_mm + y), (w, h)).is_none()
                        && !laid.iter().any(|o| too_close(&at, o, s.gap_mm))
                    {
                        best = Some((x, y, k, at));
                        break 'rows;
                    }
                    if x >= max_x - 1e-9 {
                        break;
                    }
                    x = (x + step).min(max_x);
                }
                if y >= max_y - 1e-9 {
                    break;
                }
                y = (y + step).min(max_y);
            }
        }
        match best {
            Some((x, y, k, at)) => {
                placed.push((part.root, k, (s.margin_mm + x, s.margin_mm + y)));
                laid.push(at);
            }
            None => left_out.push(part.root),
        }
    }
    if !left_out.is_empty() {
        match partial {
            Some(out) if !placed.is_empty() => out.extend(
                root.iter()
                    .enumerate()
                    .filter(|(_, r)| left_out.contains(r))
                    .map(|(i, _)| i),
            ),
            _ => {
                return Err(format!(
                    "{} of {} parts do not fit the sheet of {} x {} mm (the gap is {} mm and the margin {} mm): nothing was laid out",
                    left_out.len(),
                    parts.len(),
                    s.sheet_w_mm,
                    s.sheet_h_mm,
                    s.gap_mm,
                    s.margin_mm
                ));
            }
        }
    }
    // the move of each part: out of its box, turned, into its place
    let mut out = drawing.clone();
    out.page_height_mm = None;
    for sh in &mut out.shapes {
        sh.pts.clear();
    }
    let mut turned_parts = 0usize;
    for (r, k, to) in &placed {
        let part = parts.iter().find(|p| p.root == *r);
        let Some(part) = part else { continue };
        if *k != 0 {
            turned_parts += 1;
        }
        for (i, (src, rr)) in drawing.shapes.iter().zip(&root).enumerate() {
            if rr != r {
                continue;
            }
            out.shapes[i].pts = src
                .pts
                .iter()
                .map(|p| {
                    let mut q = (p.0 - part.whole.lo.0, p.1 - part.whole.lo.1);
                    let (mut w, mut h) = (part.whole.w(), part.whole.h());
                    for _ in 0..*k {
                        q = quarter(q, w);
                        std::mem::swap(&mut w, &mut h);
                    }
                    (to.0 + q.0, to.1 + q.1)
                })
                .collect();
        }
    }
    verify_shapes(&out, &placed.iter().map(|p| p.0).collect::<Vec<_>>(), s)?;
    let laid_loops = loops_of(&out.shapes);
    let outlines: Vec<Outline> = placed
        .iter()
        .map(|(r, _, _)| {
            let (line, closed) = outline_points(&out.shapes, &laid_loops, *r);
            Outline::new(line, closed)
        })
        .collect();
    let used = bounds_of(
        placed
            .iter()
            .flat_map(|(r, _, _)| {
                out.shapes
                    .iter()
                    .zip(&root)
                    .filter(move |(_, rr)| *rr == r)
                    .flat_map(|(sh, _)| sh.pts.iter().copied())
            })
            .collect::<Vec<_>>()
            .into_iter(),
    )
    .map_or((0.0, 0.0), |(_, hi)| (hi.0, hi.1));
    let covered: f64 = outlines.iter().map(area_of).sum();
    Ok(Nested {
        drawing: out,
        parts: placed.len(),
        turned: turned_parts,
        used_mm: used,
        fill: covered / (s.sheet_w_mm * s.sheet_h_mm),
    })
}

/// The check of a layout by shape: no point is outside the sheet less its margin and no two outlines of parts (`roots` are their strokes) are closer than the gap.
pub fn verify_shapes(drawing: &Drawing, roots: &[usize], s: &NestSettings) -> Result<(), String> {
    let eps = 1e-6;
    for sh in &drawing.shapes {
        for p in &sh.pts {
            if !(p.0.is_finite() && p.1.is_finite())
                || p.0 < s.margin_mm - eps
                || p.1 < s.margin_mm - eps
                || p.0 > s.sheet_w_mm - s.margin_mm + eps
                || p.1 > s.sheet_h_mm - s.margin_mm + eps
            {
                return Err(
                    "a point of the layout is outside of the sheet less its margin".to_string(),
                );
            }
        }
    }
    let loops = loops_of(&drawing.shapes);
    let outlines: Vec<Outline> = roots
        .iter()
        .map(|r| {
            let (line, closed) = outline_points(&drawing.shapes, &loops, *r);
            Outline::new(line, closed)
        })
        .collect();
    for (i, a) in outlines.iter().enumerate() {
        for b in &outlines[i + 1..] {
            if too_close(a, b, s.gap_mm) {
                return Err("two parts are closer than the gap".to_string());
            }
        }
    }
    Ok(())
}
