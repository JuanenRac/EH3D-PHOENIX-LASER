// =============================================================================
// EH3D-PHOENIX-LASER - src/camera.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-LASER - the calibration of a camera over the bed: its lens and where its pixels are on the machine.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
//! A camera over the bed sees it in perspective and through a lens that bends straight lines. A board of dark dots in a grid, laid at a known place of the bed, tells both: the program finds the dots in a
//! picture, fits a perspective (a homography) and a radial lens distortion with two numbers, and says how far the dots are from where the fit puts them (the reprojection error). A fit that is worse
//! than the limit of the settings is refused. With a calibration a picture can be redrawn as if it were seen from straight above, which is what [`crate::register`] reads.
//!
//! The picture has the machine axes roughly along its rows and columns: the dot at the left of the bottom row of the picture is the first dot of the board (the one at `first_x_mm`, `first_y_mm`), and a
//! camera turned by 45 degrees or more is not read.
//!
//! **This is a simulator.** The program reads no camera: it reads picture files, and the pictures of the tests are drawn by [`simulate`] with a known perspective and lens. No real picture of a real
//! camera has been through it.

use crate::register::blobs;
use eh3d_image::Gray;

/// The fewest and the most dots along each side of a board.
pub const MIN_SIDE: u32 = 3;
pub const MAX_SIDE: u32 = 15;
/// The most pixels of a picture that is drawn here.
pub const MAX_PIXELS: usize = 16_000_000;
/// The largest calibration file that is read, bytes.
pub const MAX_FILE_BYTES: usize = 4096;
/// The first line of a calibration file.
pub const HEADER: &str = "# phoenix-laser camera calibration v1";

/// The board of dots (`[camera]` in the settings).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Board {
    pub columns: u32,
    pub rows: u32,
    /// The distance between two dots, mm.
    pub pitch_mm: f64,
    /// Where the first dot (lower left) is on the machine, mm.
    pub first_mm: (f64, f64),
    /// A fit whose dots are further than this from where it puts them (the root of the mean of the squares, pixels) is refused.
    pub max_error_px: f64,
}

impl Default for Board {
    fn default() -> Self {
        Board {
            columns: 5,
            rows: 4,
            pitch_mm: 50.0,
            first_mm: (20.0, 20.0),
            max_error_px: 1.0,
        }
    }
}

impl Board {
    pub fn validate(&self) -> Result<(), String> {
        let side = |n: u32| (MIN_SIDE..=MAX_SIDE).contains(&n);
        if !side(self.columns) || !side(self.rows) {
            return Err(format!(
                "the board of the camera needs {MIN_SIDE} to {MAX_SIDE} columns and rows"
            ));
        }
        if !(self.pitch_mm.is_finite() && (1.0..=1000.0).contains(&self.pitch_mm)) {
            return Err("pitch_mm of [camera] is from 1 to 1000".to_string());
        }
        let place = |v: f64| v.is_finite() && v.abs() <= 100_000.0;
        if !place(self.first_mm.0) || !place(self.first_mm.1) {
            return Err("first_x_mm and first_y_mm of [camera] are from -100000 to 100000".into());
        }
        if !(self.max_error_px.is_finite() && (0.05..=20.0).contains(&self.max_error_px)) {
            return Err("max_error_px of [camera] is from 0.05 to 20".to_string());
        }
        Ok(())
    }

    /// The dots on the machine, mm, row by row from the bottom and from the left.
    pub fn points(&self) -> Vec<(f64, f64)> {
        let mut out = Vec::new();
        for row in 0..self.rows {
            for col in 0..self.columns {
                out.push((
                    self.first_mm.0 + f64::from(col) * self.pitch_mm,
                    self.first_mm.1 + f64::from(row) * self.pitch_mm,
                ));
            }
        }
        out
    }
}

/// Where the pixels of a camera are on the machine.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Calibration {
    pub width_px: usize,
    pub height_px: usize,
    /// The place on the machine that the perspective is worked out around, and the length that stands for 1 in it, mm.
    pub centre_mm: (f64, f64),
    pub scale_mm: f64,
    /// The homography from the machine (less the centre, over the scale) to the picture without lens (less its middle, over half its diagonal); the ninth number is 1.
    pub h: [f64; 8],
    /// The radial distortion of the lens: a point at radius r is drawn at r (1 + k1 r^2 + k2 r^4).
    pub k1: f64,
    pub k2: f64,
    /// The reprojection error of the board, pixels: the root of the mean of the squares, and the worst dot.
    pub rms_px: f64,
    pub worst_px: f64,
}

fn apply_h(h: &[f64; 8], x: f64, y: f64) -> (f64, f64) {
    let w = h[6] * x + h[7] * y + 1.0;
    (
        (h[0] * x + h[1] * y + h[2]) / w,
        (h[3] * x + h[4] * y + h[5]) / w,
    )
}

fn distort(u: (f64, f64), k1: f64, k2: f64) -> (f64, f64) {
    let r2 = u.0 * u.0 + u.1 * u.1;
    let f = 1.0 + k1 * r2 + k2 * r2 * r2;
    (u.0 * f, u.1 * f)
}

fn undistort(d: (f64, f64), k1: f64, k2: f64) -> (f64, f64) {
    let mut u = d;
    for _ in 0..30 {
        let r2 = u.0 * u.0 + u.1 * u.1;
        let f = 1.0 + k1 * r2 + k2 * r2 * r2;
        if f <= 0.05 {
            break;
        }
        u = (d.0 / f, d.1 / f);
    }
    u
}

/// The middle of a picture and half its diagonal, pixels.
fn frame_of(width_px: usize, height_px: usize) -> ((f64, f64), f64) {
    let c = (width_px as f64 / 2.0, height_px as f64 / 2.0);
    (c, c.0.hypot(c.1))
}

impl Calibration {
    /// Where a point of the machine (mm) is drawn in the picture (pixels, the first row on top).
    pub fn pixel_of(&self, p: (f64, f64)) -> (f64, f64) {
        let (c, r) = frame_of(self.width_px, self.height_px);
        let x = (p.0 - self.centre_mm.0) / self.scale_mm;
        let y = (p.1 - self.centre_mm.1) / self.scale_mm;
        let d = distort(apply_h(&self.h, x, y), self.k1, self.k2);
        (c.0 + d.0 * r, c.1 + d.1 * r)
    }

    /// The point of the machine (mm) that a pixel shows; `None` when the pixel shows no point of the plane of the bed.
    pub fn machine_of(&self, px: (f64, f64)) -> Option<(f64, f64)> {
        let (c, r) = frame_of(self.width_px, self.height_px);
        let u = undistort(((px.0 - c.0) / r, (px.1 - c.1) / r), self.k1, self.k2);
        let h = &self.h;
        // the two equations of the homography, solved for the machine point
        let a = h[0] - u.0 * h[6];
        let b = h[1] - u.0 * h[7];
        let d = h[3] - u.1 * h[6];
        let e = h[4] - u.1 * h[7];
        let det = a * e - b * d;
        if !det.is_finite() || det.abs() < 1e-12 {
            return None;
        }
        let (m, n) = (u.0 - h[2], u.1 - h[5]);
        let x = (m * e - b * n) / det;
        let y = (a * n - m * d) / det;
        let out = (
            self.centre_mm.0 + x * self.scale_mm,
            self.centre_mm.1 + y * self.scale_mm,
        );
        (out.0.is_finite() && out.1.is_finite()).then_some(out)
    }

    fn validate(&self) -> Result<(), String> {
        let sides =
            (16..=20_000).contains(&self.width_px) && (16..=20_000).contains(&self.height_px);
        let numbers = [
            self.centre_mm.0,
            self.centre_mm.1,
            self.scale_mm,
            self.k1,
            self.k2,
            self.rms_px,
            self.worst_px,
        ]
        .iter()
        .chain(self.h.iter())
        .all(|v| v.is_finite() && v.abs() <= 1e7);
        // the lens must not fold the picture over itself anywhere inside it
        let lens = (0..=100).all(|i| {
            let r2 = f64::from(i * i) / 10_000.0;
            1.0 + 3.0 * self.k1 * r2 + 5.0 * self.k2 * r2 * r2 > 0.2
        });
        if sides && numbers && self.scale_mm > 0.0 && lens {
            Ok(())
        } else {
            Err("the calibration does not describe a camera: a side, a number or the lens is out of its range".to_string())
        }
    }

    /// The calibration as the text of its file.
    pub fn text(&self) -> String {
        let h: Vec<String> = self.h.iter().map(|v| v.to_string()).collect();
        format!(
            "{HEADER}\nwidth_px={}\nheight_px={}\ncentre_x_mm={}\ncentre_y_mm={}\nscale_mm={}\nh={}\nk1={}\nk2={}\nrms_px={}\nworst_px={}\n",
            self.width_px,
            self.height_px,
            self.centre_mm.0,
            self.centre_mm.1,
            self.scale_mm,
            h.join(","),
            self.k1,
            self.k2,
            self.rms_px,
            self.worst_px
        )
    }

    /// Reads the text of a calibration file.
    pub fn parse(text: &str) -> Result<Calibration, String> {
        if text.len() > MAX_FILE_BYTES {
            return Err(format!(
                "the calibration is larger than {MAX_FILE_BYTES} bytes"
            ));
        }
        let mut lines = text.lines();
        if lines.next() != Some(HEADER) {
            return Err(format!(
                "it is not a calibration: the first line is not '{HEADER}'"
            ));
        }
        let mut values = std::collections::BTreeMap::new();
        for line in lines.filter(|l| !l.trim().is_empty()) {
            let (k, v) = line
                .split_once('=')
                .ok_or_else(|| format!("'{line}' is not key=value"))?;
            if values.insert(k.trim(), v.trim()).is_some() {
                return Err(format!("'{}' is there twice", k.trim()));
            }
        }
        let number = |v: &str| {
            v.parse::<f64>()
                .map_err(|_| format!("'{v}' is not a number"))
        };
        let mut get = |k: &str| {
            values
                .remove(k)
                .ok_or_else(|| format!("the calibration has no {k}"))
        };
        let whole = |v: &str| {
            v.parse::<usize>()
                .map_err(|_| format!("'{v}' is not a whole number"))
        };
        let width_px = whole(get("width_px")?)?;
        let height_px = whole(get("height_px")?)?;
        let centre_mm = (number(get("centre_x_mm")?)?, number(get("centre_y_mm")?)?);
        let scale_mm = number(get("scale_mm")?)?;
        let list = get("h")?
            .split(',')
            .map(|v| number(v.trim()))
            .collect::<Result<Vec<f64>, String>>()?;
        let h: [f64; 8] = list
            .try_into()
            .map_err(|_| "h has eight numbers".to_string())?;
        let out = Calibration {
            width_px,
            height_px,
            centre_mm,
            scale_mm,
            h,
            k1: number(get("k1")?)?,
            k2: number(get("k2")?)?,
            rms_px: number(get("rms_px")?)?,
            worst_px: number(get("worst_px")?)?,
        };
        if let Some(k) = values.keys().next() {
            return Err(format!("'{k}' is not a key of a calibration"));
        }
        out.validate()?;
        Ok(out)
    }
}

/// Solves `a x = b` (n equations, n unknowns) by elimination with the largest pivot; `None` when there is no one answer.
fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for col in 0..n {
        let pivot = (col..n).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))?;
        if a[pivot][col].abs() < 1e-14 {
            return None;
        }
        a.swap(col, pivot);
        b.swap(col, pivot);
        for row in col + 1..n {
            let f = a[row][col] / a[col][col];
            let (top, rest) = a.split_at_mut(row);
            for (x, y) in rest[0][col..].iter_mut().zip(&top[col][col..]) {
                *x -= f * y;
            }
            b[row] -= f * b[col];
        }
    }
    let mut x = vec![0.0; n];
    for row in (0..n).rev() {
        let done: f64 = (row + 1..n).map(|k| a[row][k] * x[k]).sum();
        x[row] = (b[row] - done) / a[row][row];
    }
    Some(x)
}

/// The least squares answer of the rows `(coefficients, value)`, with `damping` added to the diagonal (in proportion to it).
fn least_squares(rows: &[(Vec<f64>, f64)], unknowns: usize, damping: f64) -> Option<Vec<f64>> {
    let mut a = vec![vec![0.0; unknowns]; unknowns];
    let mut b = vec![0.0; unknowns];
    for (row, value) in rows {
        for i in 0..unknowns {
            b[i] += row[i] * value;
            for j in 0..unknowns {
                a[i][j] += row[i] * row[j];
            }
        }
    }
    for (i, row) in a.iter_mut().enumerate() {
        row[i] += damping * row[i].max(1e-9);
    }
    solve(a, b)
}

/// The homography that best takes `from` to `to` (both already around zero and near 1 in size).
fn homography(from: &[(f64, f64)], to: &[(f64, f64)]) -> Option<[f64; 8]> {
    let mut rows = Vec::new();
    for (&(x, y), &(u, v)) in from.iter().zip(to) {
        rows.push((vec![x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y], u));
        rows.push((vec![0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y], v));
    }
    least_squares(&rows, 8, 0.0)?.try_into().ok()
}

/// The dots of the board in the picture, in the order of [`Board::points`].
fn ordered_dots(img: &Gray, board: &Board, threshold: u8) -> Result<Vec<(f64, f64)>, String> {
    let wanted = (board.columns * board.rows) as usize;
    let found: Vec<(f64, f64)> = blobs(img, threshold, 4)?
        .into_iter()
        .map(|b| (b.cx, b.cy))
        .collect();
    if found.len() != wanted {
        return Err(format!(
            "{} dark spots were found and the board has {wanted} dots: the whole board, and nothing else that is dark, must be in the picture",
            found.len()
        ));
    }
    // the four corners of the board in the picture, then every dot by the place the perspective of the corners gives it
    let corner = |key: &dyn Fn(&(f64, f64)) -> f64| {
        found
            .iter()
            .copied()
            .min_by(|a, b| key(a).total_cmp(&key(b)))
            .unwrap_or((0.0, 0.0))
    };
    let pixel = [
        corner(&|p| p.0 - p.1),  // lower left of the picture
        corner(&|p| -p.0 - p.1), // lower right
        corner(&|p| p.1 - p.0),  // upper right
        corner(&|p| p.0 + p.1),  // upper left
    ];
    let (last_col, last_row) = (f64::from(board.columns - 1), f64::from(board.rows - 1));
    let grid = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
    let (c, r) = frame_of(img.w, img.h);
    let near: Vec<(f64, f64)> = pixel
        .iter()
        .map(|p| ((p.0 - c.0) / r, (p.1 - c.1) / r))
        .collect();
    let back = homography(&near, &grid)
        .ok_or_else(|| "the four corners of the board do not make a shape".to_string())?;
    let mut out = vec![None; wanted];
    for p in &found {
        let (u, v) = apply_h(&back, (p.0 - c.0) / r, (p.1 - c.1) / r);
        let (col, row) = ((u * last_col).round(), (v * last_row).round());
        if !(0.0..=last_col).contains(&col) || !(0.0..=last_row).contains(&row) {
            return Err("a dot does not fall on the grid of the board".to_string());
        }
        let at = row as usize * board.columns as usize + col as usize;
        if out[at].replace(*p).is_some() {
            return Err("two dots fall on the same place of the grid: the picture is turned or bent too much to be read".to_string());
        }
    }
    out.into_iter()
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| "a dot of the board is missing".to_string())
}

/// The calibration from a picture of the board. It is refused when the reprojection error is more than `max_error_px` of the board.
pub fn calibrate(img: &Gray, board: &Board, threshold: u8) -> Result<Calibration, String> {
    board.validate()?;
    let seen = ordered_dots(img, board, threshold)?;
    let want = board.points();
    let (c, r) = frame_of(img.w, img.h);
    let centre = (
        board.first_mm.0 + f64::from(board.columns - 1) * board.pitch_mm / 2.0,
        board.first_mm.1 + f64::from(board.rows - 1) * board.pitch_mm / 2.0,
    );
    let scale = f64::from(board.columns.max(board.rows) - 1) * board.pitch_mm / 2.0;
    let from: Vec<(f64, f64)> = want
        .iter()
        .map(|p| ((p.0 - centre.0) / scale, (p.1 - centre.1) / scale))
        .collect();
    let to: Vec<(f64, f64)> = seen
        .iter()
        .map(|p| ((p.0 - c.0) / r, (p.1 - c.1) / r))
        .collect();
    let start =
        homography(&from, &to).ok_or_else(|| "the dots do not give a perspective".to_string())?;
    let mut p = [0.0f64; 10];
    p[..8].copy_from_slice(&start);
    // the lens is fitted only when the board has dots enough to tell it from the perspective
    let unknowns = if board.columns * board.rows >= 12 {
        10
    } else {
        8
    };
    let residuals = |p: &[f64; 10]| -> Vec<f64> {
        let mut h = [0.0; 8];
        h.copy_from_slice(&p[..8]);
        from.iter()
            .zip(&to)
            .flat_map(|(f, t)| {
                let d = distort(apply_h(&h, f.0, f.1), p[8], p[9]);
                [(t.0 - d.0) * r, (t.1 - d.1) * r]
            })
            .collect()
    };
    let cost = |v: &[f64]| v.iter().map(|x| x * x).sum::<f64>();
    let mut now = residuals(&p);
    let mut damping = 1e-3;
    for _ in 0..200 {
        // the slope of each residual by each unknown, by a small step
        let mut jac = vec![vec![0.0; unknowns]; now.len()];
        for k in 0..unknowns {
            let mut q = p;
            q[k] += 1e-6;
            for (row, (after, before)) in jac.iter_mut().zip(residuals(&q).iter().zip(&now)) {
                row[k] = (before - after) / 1e-6;
            }
        }
        let rows: Vec<(Vec<f64>, f64)> = jac.into_iter().zip(now.iter().copied()).collect();
        let Some(step) = least_squares(&rows, unknowns, damping) else {
            break;
        };
        let mut q = p;
        for (value, s) in q.iter_mut().zip(&step) {
            *value += s;
        }
        let next = residuals(&q);
        if cost(&next).is_finite() && cost(&next) < cost(&now) {
            let gain = cost(&now) - cost(&next);
            p = q;
            now = next;
            damping = (damping * 0.3).max(1e-9);
            if gain < 1e-10 {
                break;
            }
        } else {
            damping *= 10.0;
            if damping > 1e9 {
                break;
            }
        }
    }
    let rms_px = (cost(&now) / from.len() as f64).sqrt();
    let worst_px = now.chunks(2).map(|c| c[0].hypot(c[1])).fold(0.0, f64::max);
    let mut h = [0.0; 8];
    h.copy_from_slice(&p[..8]);
    let out = Calibration {
        width_px: img.w,
        height_px: img.h,
        centre_mm: centre,
        scale_mm: scale,
        h,
        k1: p[8],
        k2: p[9],
        rms_px,
        worst_px,
    };
    out.validate()?;
    if rms_px > board.max_error_px {
        return Err(format!(
            "the reprojection error is {rms_px:.2} pixels, more than max_error_px of [camera], which is {}: no calibration",
            board.max_error_px
        ));
    }
    Ok(out)
}

/// The picture that the camera of `cal` takes of the board, with dots of `dot_mm` of diameter: the simulator of this module.
pub fn simulate(cal: &Calibration, board: &Board, dot_mm: f64) -> Result<Gray, String> {
    board.validate()?;
    cal.validate()?;
    if !(dot_mm.is_finite() && dot_mm > 0.0 && dot_mm < board.pitch_mm) {
        return Err("a dot is more than 0 mm and less than the pitch".to_string());
    }
    if cal.width_px * cal.height_px > MAX_PIXELS {
        return Err(format!("the picture has more than {MAX_PIXELS} pixels"));
    }
    let mut img = Gray::blank(cal.width_px, cal.height_px, 230)?;
    let last = (f64::from(board.columns - 1), f64::from(board.rows - 1));
    for y in 0..cal.height_px {
        for x in 0..cal.width_px {
            let Some(p) = cal.machine_of((x as f64, y as f64)) else {
                continue;
            };
            let col = ((p.0 - board.first_mm.0) / board.pitch_mm).round();
            let row = ((p.1 - board.first_mm.1) / board.pitch_mm).round();
            if !(0.0..=last.0).contains(&col) || !(0.0..=last.1).contains(&row) {
                continue;
            }
            let dx = p.0 - board.first_mm.0 - col * board.pitch_mm;
            let dy = p.1 - board.first_mm.1 - row * board.pitch_mm;
            if dx.hypot(dy) <= dot_mm / 2.0 {
                img.data[y * cal.width_px + x] = 20;
            }
        }
    }
    Ok(img)
}

/// A camera for the simulator: it looks at the board from above and a little to one side (`tilt`, 0 for straight above) through a lens of `k1` and `k2`.
pub fn example_camera(
    board: &Board,
    width_px: usize,
    height_px: usize,
    tilt: f64,
    k1: f64,
    k2: f64,
) -> Result<Calibration, String> {
    board.validate()?;
    let centre = (
        board.first_mm.0 + f64::from(board.columns - 1) * board.pitch_mm / 2.0,
        board.first_mm.1 + f64::from(board.rows - 1) * board.pitch_mm / 2.0,
    );
    let scale = f64::from(board.columns.max(board.rows) - 1) * board.pitch_mm / 2.0;
    let cal = Calibration {
        width_px,
        height_px,
        centre_mm: centre,
        scale_mm: scale,
        // the picture's rows go down while the machine's Y goes up, hence the negative terms
        h: [0.6, tilt * 0.2, 0.0, 0.0, -0.6, 0.0, tilt * 0.3, tilt],
        k1,
        k2,
        rms_px: 0.0,
        worst_px: 0.0,
    };
    cal.validate()?;
    Ok(cal)
}

/// The picture redrawn as if it were seen from straight above, `px_per_mm` pixels to the millimetre, covering the bed from its origin: what [`crate::register`] reads. A place the camera did not see is white.
pub fn rectify(
    img: &Gray,
    cal: &Calibration,
    bed_mm: (f64, f64),
    px_per_mm: f64,
) -> Result<Gray, String> {
    cal.validate()?;
    if img.w != cal.width_px || img.h != cal.height_px {
        return Err(format!(
            "the picture is {} x {} pixels and the calibration was made with {} x {}",
            img.w, img.h, cal.width_px, cal.height_px
        ));
    }
    let ok = |v: f64, hi: f64| v.is_finite() && v > 0.0 && v <= hi;
    if !ok(bed_mm.0, 100_000.0) || !ok(bed_mm.1, 100_000.0) || !ok(px_per_mm, 1000.0) {
        return Err("the bed and the pixels to the millimetre must be more than 0".to_string());
    }
    let (w, h) = (
        (bed_mm.0 * px_per_mm).round(),
        (bed_mm.1 * px_per_mm).round(),
    );
    if w < 1.0 || h < 1.0 || w * h > MAX_PIXELS as f64 {
        return Err(format!(
            "the picture would have more than {MAX_PIXELS} pixels or none"
        ));
    }
    let (w, h) = (w as usize, h as usize);
    let mut out = Gray::blank(w, h, 255)?;
    for y in 0..h {
        for x in 0..w {
            let p = (x as f64 / px_per_mm, (h - y) as f64 / px_per_mm);
            let (u, v) = cal.pixel_of(p);
            // a point far outside of the picture is not asked of the lens, whose numbers hold inside it only
            if !(0.0..=(img.w - 1) as f64).contains(&u) || !(0.0..=(img.h - 1) as f64).contains(&v)
            {
                continue;
            }
            let (x0, y0) = (u.floor() as usize, v.floor() as usize);
            let (x1, y1) = ((x0 + 1).min(img.w - 1), (y0 + 1).min(img.h - 1));
            let (fx, fy) = (u - x0 as f64, v - y0 as f64);
            let at = |x: usize, y: usize| f64::from(img.data[y * img.w + x]);
            let top = at(x0, y0) * (1.0 - fx) + at(x1, y0) * fx;
            let low = at(x0, y1) * (1.0 - fx) + at(x1, y1) * fx;
            out.data[y * w + x] = (top * (1.0 - fy) + low * fy).round() as u8;
        }
    }
    Ok(out)
}
