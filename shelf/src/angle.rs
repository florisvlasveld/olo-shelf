//! Another program's icon made one of Olo's objects, as Olo draws its own
//! takes on other programs' marks (Chrome, Slack, Telegram: Olo's
//! docs/ICONS.md, "Other people's marks", and `tools/dev/markicons`).
//! The picture is the face of a thick tile standing on the desk. Its front
//! plane rises 1 in 8, half the angle of Olo's other icons, so the mark
//! isn't bent. The tile's edge shows to the left and above, in the face's
//! own colours: darkest low on the left side, lightest at the right of the
//! top, turning from one to the other at the corner that comes forward. An
//! outline in the icon set's ink goes round it all, and a soft shadow lies
//! level under it from 48 pixels, in a set that draws one. A mark with
//! little to it (Slack's four pieces apart) stands on a white tile, as
//! Olo's Slack does.
//!
//! Pure pixels: `icon.rs` makes these on a worker for each size the Shelf
//! draws, at that size, from the program's picture rendered larger. Each
//! is worked out at two to four times its size and averaged down, so its
//! edges are as smooth as a drawing's.

/// The grid Olo's drawings are on.
const GRID: f32 = 64.0;
/// The face: its left, its top and its side on the grid (Olo's Slack
/// tile's).
const FACE: [f32; 3] = [11.5, 10.5, 47.0];
/// How far the edge shows, up and to the left.
const DEPTH: f32 = 4.2;
/// The front plane rises 1 in 8 (`LEAN` in `markicons`), turning about
/// this column.
const LEAN: f32 = 0.125;
const PIVOT: f32 = 34.0;
/// The shadow: its middle, its radii and how dark it is there.
const SHADOW: [f32; 5] = [34.0, 60.3, 24.44, 3.42, 0.32];
/// The white tile a sparse mark stands on: its corners' radius, its
/// colours at the top left and the bottom right, and how much of it the
/// mark takes.
const TILE_RADIUS: f32 = 10.0;
const TILE_LIGHT: [f32; 3] = [0xf8 as f32 / 255.0, 0xf8 as f32 / 255.0, 0xf6 as f32 / 255.0];
const TILE_DARK: [f32; 3] = [0xe1 as f32 / 255.0, 0xe0 as f32 / 255.0, 0xdd as f32 / 255.0];
const TILE_MARK: f32 = 0.64;
/// A mark covering less than this share of the box round its art stands
/// on a tile. Slack's four pieces cover 0.4 of theirs; Gmail's M, a disc
/// (0.79) and a rounded square cover more than 0.6.
const SPARSE: f32 = 0.6;

/// A picture: `width` × `height` pixels, RGBA, straight alpha.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// How an icon set draws what the Shelf adds: its outline's colour and
/// how much of it there is, whether faces are flat, and whether a shadow
/// lies under things.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Manner {
    pub ink: [u8; 3],
    pub ink_alpha: f32,
    /// Each face one colour: the edge's side and its top meet at the
    /// corner, with no soft turn.
    pub flat: bool,
    pub shadow: bool,
}

impl Manner {
    /// The classic set's: Olo's drawings as they are.
    pub const CLASSIC: Manner = Manner { ink: [0x1b, 0x1b, 0x1f], ink_alpha: 1.0, flat: false, shadow: true };

    /// The manner of the set whose colour rules (its `recolour.txt`) are
    /// `rules`: its `ink`, its `outline` (a colour and how much of it is
    /// there), `flat` and `no shadow`.
    pub fn of_rules(rules: &str) -> Manner {
        let mut m = Manner::CLASSIC;
        let mut outline = None;
        for line in rules.lines() {
            let line = line.split('#').next().unwrap_or_default().trim();
            let mut words = line.split_whitespace();
            match (words.next(), words.next(), words.next()) {
                (Some("ink"), Some(hex), _) => m.ink = colour(hex).unwrap_or(m.ink),
                (Some("outline"), Some(hex), alpha) => outline = Some((colour(hex), alpha.and_then(|a| a.parse::<f32>().ok()).unwrap_or(1.0))),
                (Some("flat"), None, _) => m.flat = true,
                (Some("no"), Some("shadow"), _) => m.shadow = false,
                _ => {}
            }
        }
        if let Some((ink, alpha)) = outline {
            m.ink = ink.unwrap_or(m.ink);
            m.ink_alpha = alpha.clamp(0.0, 1.0);
        }
        m
    }
}

/// A colour written as `rrggbb`.
fn colour(hex: &str) -> Option<[u8; 3]> {
    let hex = hex.trim_start_matches('#');
    let v = u32::from_str_radix(hex, 16).ok().filter(|_| hex.len() == 6)?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

/// The pixels a picture `px` across is worked out at, a side: more of
/// them small, where a pixel is a larger share of an edge.
pub fn worked_at(px: u32) -> u32 {
    px * match px {
        0..=64 => 4,
        65..=128 => 3,
        _ => 2,
    }
}

/// An outline's weight at `px` pixels, in pixels: Olo's (`svg::line`),
/// one up to 80 pixels and an eightieth of the size from there.
fn line(px: u32) -> f32 {
    (px as f32 / 80.0).max(1.0)
}

/// `src` made the face of a thick tile standing at Olo's angle, `px`
/// pixels square, in `manner`. A picture of any size: the box round its
/// art fills the face, so one with room round it stands as large as one
/// without. Best rendered at [`worked_at`]`(px)` or larger.
pub fn stand(src: &Picture, px: u32, manner: Manner) -> Picture {
    let px = px.max(1);
    let n = worked_at(px) as usize;
    let by = n / px as usize;
    let u = n as f32 / GRID;
    let at = |v: f32| (v * u).round() as usize;

    // The face, on its own layer (premultiplied, as all the layers are).
    let side = at(FACE[2]);
    let mut front = vec![[0.0f32; 4]; n * n];
    let face = face_of(src, side);
    let (fx, fy) = (at(FACE[0]), at(FACE[1]));
    for y in 0..side {
        for x in 0..side {
            if fy + y < n && fx + x < n {
                front[(fy + y) * n + fx + x] = face[y * side + x];
            }
        }
    }
    let solid: Vec<bool> = front.iter().map(|p| p[3] > 0.5).collect();
    // (The face's own colours, for its edge: without the light line.)
    let plain = front.clone();

    // A light line along the face's lit edges, its top and its left, as
    // Olo's drawings have one from 48 pixels.
    if px >= 48 {
        let h = (0.6 * u).round().max(1.0) as usize;
        for y in 0..n {
            for x in 0..n {
                let i = y * n + x;
                if solid[i] && (x < h || y < h || !solid[(y - h) * n + x - h]) {
                    front[i] = over([0.6, 0.6, 0.6, 0.6], front[i]);
                }
            }
        }
    }

    // The edge: each point behind the face takes the colour of the face
    // it is the edge of, the first solid point down and to the right,
    // within the depth. (Taken from a little inside the face, where there
    // is face: not from a thin rim round a program's picture.)
    let depth = at(DEPTH);
    let inset = at(0.75);
    let mut steps = vec![u16::MAX; n * n];
    for y in (0..n - 1).rev() {
        for x in (0..n - 1).rev() {
            let q = (y + 1) * n + x + 1;
            steps[y * n + x] = if solid[q] { 1 } else { steps[q].saturating_add(1) };
        }
    }
    let mut obj = front.clone();
    let mut inside = solid.clone();
    for y in 0..n {
        for x in 0..n {
            let i = y * n + x;
            let k = steps[i] as usize;
            if solid[i] || k > depth {
                continue;
            }
            let (sx, sy) = (x + k + inset, y + k + inset);
            let q = if sx < n && sy < n && solid[sy * n + sx] { sy * n + sx } else { (y + k) * n + x + k };
            let c = straight(plain[q]);
            // (Along the edge's gradient: from its far end low on the
            // left side to its far end at the right of the top.)
            let t = (((x as f32 + 0.5) / u - (FACE[0] - DEPTH)) + ((FACE[1] + FACE[2] - DEPTH) - (y as f32 + 0.5) / u)) / (2.0 * FACE[2]);
            let e = edge(c, t.clamp(0.0, 1.0), manner.flat);
            obj[i] = over(front[i], [e[0], e[1], e[2], 1.0]);
            inside[i] = true;
        }
    }

    // The outline: in the set's ink, round the whole thing, its weight
    // Olo's for the size; under the face's soft edges too.
    let reach = line(px) * by as f32;
    let r = reach.ceil() as isize;
    let mut outline = inside.clone();
    for y in 0..n {
        for x in 0..n {
            let i = y * n + x;
            let edge_point = inside[i] && [(0isize, -1isize), (-1, 0), (1, 0), (0, 1)].iter().any(|(dx, dy)| {
                let (xx, yy) = (x as isize + dx, y as isize + dy);
                xx < 0 || yy < 0 || xx >= n as isize || yy >= n as isize || !inside[yy as usize * n + xx as usize]
            });
            if !edge_point {
                continue;
            }
            for dy in -r..=r {
                for dx in -r..=r {
                    let (xx, yy) = (x as isize + dx, y as isize + dy);
                    if xx >= 0 && yy >= 0 && xx < n as isize && yy < n as isize && ((dx * dx + dy * dy) as f32) <= reach * reach {
                        outline[yy as usize * n + xx as usize] = true;
                    }
                }
            }
        }
    }
    let ink = manner.ink.map(|v| f32::from(v) / 255.0);
    let a = manner.ink_alpha;
    for (p, on) in obj.iter_mut().zip(&outline) {
        if *on {
            *p = over(*p, [ink[0] * a, ink[1] * a, ink[2] * a, a]);
        }
    }

    // Stood at the angle: each column raised by 1 in 8 of how far right of
    // the pivot it is.
    let mut out = vec![[0.0f32; 4]; n * n];
    for x in 0..n {
        let lift = LEAN * ((x as f32 + 0.5) - PIVOT * u);
        for y in 0..n {
            let sy = y as f32 + lift;
            let y0 = sy.floor();
            let w = sy - y0;
            let row = |r: f32| if r >= 0.0 && (r as usize) < n { obj[r as usize * n + x] } else { [0.0; 4] };
            let (a, b) = (row(y0), row(y0 + 1.0));
            out[y * n + x] = [0, 1, 2, 3].map(|c| a[c] * (1.0 - w) + b[c] * w);
        }
    }

    // The shadow, level, under it all.
    if manner.shadow && px >= 48 {
        let [cx, cy, rx, ry, dark] = SHADOW;
        for y in 0..n {
            for x in 0..n {
                let (dx, dy) = (((x as f32 + 0.5) / u - cx) / rx, ((y as f32 + 0.5) / u - cy) / ry);
                let d = (dx * dx + dy * dy).sqrt();
                if d < 1.0 {
                    let i = y * n + x;
                    out[i] = over(out[i], [0.0, 0.0, 0.0, dark * (1.0 - d)]);
                }
            }
        }
    }

    // Averaged down to its size.
    let px = px as usize;
    let mut rgba = vec![0u8; px * px * 4];
    for y in 0..px {
        for x in 0..px {
            let mut sum = [0.0f32; 4];
            for yy in y * by..(y + 1) * by {
                for xx in x * by..(x + 1) * by {
                    let p = out[yy * n + xx];
                    for c in 0..4 {
                        sum[c] += p[c];
                    }
                }
            }
            let s = straight(sum.map(|v| v / (by * by) as f32));
            let o = (y * px + x) * 4;
            for c in 0..4 {
                rgba[o + c] = (s[c] * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    Picture { width: px as u32, height: px as u32, rgba }
}

/// The face, `side` square (premultiplied): the box round `src`'s art
/// fitted into it, or a sparse mark on Olo's white tile.
fn face_of(src: &Picture, side: usize) -> Vec<[f32; 4]> {
    let (w, h) = (src.width as usize, src.height as usize);
    let alpha = |x: usize, y: usize| src.rgba[(y * w + x) * 4 + 3];
    // The box round what is there (a faint glow round it left out).
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if alpha(x, y) > 64 {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
            }
        }
    }
    if x0 >= x1 || y0 >= y1 {
        return vec![[0.0; 4]; side * side];
    }
    let covered = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| alpha(x, y) > 127).count();
    let sparse = (covered as f32) < SPARSE * ((x1 - x0) * (y1 - y0)) as f32;
    let mut face = vec![[0.0f32; 4]; side * side];
    let mark = if sparse {
        // The tile: rounded, white, lit from the top left.
        let s = side as f32;
        let r = TILE_RADIUS / FACE[2] * s;
        for y in 0..side {
            for x in 0..side {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let (dx, dy) = ((r - px).max(px - (s - r)).max(0.0), (r - py).max(py - (s - r)).max(0.0));
                if dx * dx + dy * dy <= r * r {
                    let t = (px + py) / (2.0 * s);
                    let c = [0, 1, 2].map(|i| TILE_LIGHT[i] + (TILE_DARK[i] - TILE_LIGHT[i]) * t);
                    face[y * side + x] = [c[0], c[1], c[2], 1.0];
                }
            }
        }
        (side as f32 * TILE_MARK).round() as usize
    } else {
        side
    };
    // The art, its box's long side the mark's, in the middle.
    let (bw, bh) = ((x1 - x0) as f32, (y1 - y0) as f32);
    let scale = mark as f32 / bw.max(bh);
    let (tw, th) = (((bw * scale).round() as usize).max(1), ((bh * scale).round() as usize).max(1));
    let art = resample(src, [x0 as f32, y0 as f32, bw, bh], tw, th);
    let (ox, oy) = ((side - tw.min(side)) / 2, (side - th.min(side)) / 2);
    for y in 0..th.min(side) {
        for x in 0..tw.min(side) {
            let i = (oy + y) * side + ox + x;
            face[i] = over(art[y * tw + x], face[i]);
        }
    }
    face
}

/// The part `[x, y, w, h]` of `src` as `tw` × `th` pixels (premultiplied):
/// each the average of the part of the picture under it, weighted by how
/// much of each pixel is.
fn resample(src: &Picture, [x, y, w, h]: [f32; 4], tw: usize, th: usize) -> Vec<[f32; 4]> {
    let sw = src.width as usize;
    let (sx, sy) = (w / tw as f32, h / th as f32);
    let mut out = vec![[0.0f32; 4]; tw * th];
    // (Where a pixel of the result begins and ends on the picture's, and
    // how much of each pixel it covers: worked out once a column.)
    let spans = |start: f32, step: f32, count: usize, limit: usize| -> Vec<Vec<(usize, f32)>> {
        (0..count)
            .map(|i| {
                let (a, b) = (start + i as f32 * step, start + (i + 1) as f32 * step);
                // (A result pixel smaller than a picture's still takes it.)
                let (a, b) = if b - a < 1.0 { (((a + b) / 2.0 - 0.5).max(0.0), ((a + b) / 2.0 + 0.5).min(limit as f32)) } else { (a, b) };
                let mut v = Vec::new();
                let mut p = a.floor() as usize;
                while (p as f32) < b && p < limit {
                    let cover = (b.min(p as f32 + 1.0) - a.max(p as f32)).max(0.0);
                    if cover > 0.0 {
                        v.push((p, cover));
                    }
                    p += 1;
                }
                v
            })
            .collect()
    };
    let cols = spans(x, sx, tw, sw);
    let rows = spans(y, sy, th, src.height as usize);
    for (ty, row) in rows.iter().enumerate() {
        for (tx, col) in cols.iter().enumerate() {
            let (mut sum, mut weight) = ([0.0f32; 4], 0.0f32);
            for &(py, wy) in row {
                for &(px, wx) in col {
                    let o = (py * sw + px) * 4;
                    let a = f32::from(src.rgba[o + 3]) / 255.0;
                    let k = wx * wy;
                    for c in 0..3 {
                        sum[c] += f32::from(src.rgba[o + c]) / 255.0 * a * k;
                    }
                    sum[3] += a * k;
                    weight += k;
                }
            }
            if weight > 0.0 {
                out[ty * tw + tx] = sum.map(|v| v / weight);
            }
        }
    }
    out
}

/// The colour of the edge of a face of colour `c` (straight), `t` of the
/// way along it from low on the left side (0) to the right of the top
/// (1): the side darker, the top lighter, as `markicons`' tile has them.
fn edge(c: [f32; 4], t: f32, flat: bool) -> [f32; 3] {
    let rgb = [c[0], c[1], c[2]];
    let side = rgb.map(|v| v * 0.6);
    let top = rgb.map(|v| v * 0.95);
    if flat {
        return if t < 0.5 { side } else { top };
    }
    let stops = [(0.0, side.map(|v| v * 0.78)), (0.44, side), (0.53, top), (1.0, top.map(|v| v + (1.0 - v) * 0.45))];
    let i = stops.iter().rposition(|(at, _)| *at <= t).unwrap_or(0).min(stops.len() - 2);
    let ((a, ca), (b, cb)) = (stops[i], stops[i + 1]);
    let f = ((t - a) / (b - a)).clamp(0.0, 1.0);
    [0, 1, 2].map(|k| ca[k] + (cb[k] - ca[k]) * f)
}

/// `top` over `under`, both premultiplied.
fn over(top: [f32; 4], under: [f32; 4]) -> [f32; 4] {
    let k = 1.0 - top[3];
    [top[0] + under[0] * k, top[1] + under[1] * k, top[2] + under[2] * k, top[3] + under[3] * k]
}

/// A premultiplied colour's straight one.
fn straight(p: [f32; 4]) -> [f32; 4] {
    if p[3] <= 0.0 {
        return [0.0; 4];
    }
    [p[0] / p[3], p[1] / p[3], p[2] / p[3], p[3]]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `w` × `h` picture, `fill` inside the rectangle `[x, y, w, h]` of it,
    /// clear elsewhere.
    fn picture(w: u32, h: u32, r: [u32; 4], fill: [u8; 4]) -> Picture {
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in r[1]..r[1] + r[3] {
            for x in r[0]..r[0] + r[2] {
                let o = ((y * w + x) * 4) as usize;
                rgba[o..o + 4].copy_from_slice(&fill);
            }
        }
        Picture { width: w, height: h, rgba }
    }

    fn at(p: &Picture, x: u32, y: u32) -> [u8; 4] {
        let o = ((y * p.width + x) * 4) as usize;
        p.rgba[o..o + 4].try_into().unwrap()
    }

    /// The rows of column `x` with something in them.
    fn inked(p: &Picture, x: u32) -> Option<(u32, u32)> {
        let rows: Vec<u32> = (0..p.height).filter(|&y| at(p, x, y)[3] > 127).collect();
        Some((*rows.first()?, *rows.last()?))
    }

    const RED: [u8; 4] = [220, 40, 30, 255];
    const NO_SHADOW: Manner = Manner { shadow: false, ..Manner::CLASSIC };

    /// The picture is its size, its face keeps the program's colour in its
    /// middle, and nothing reaches its edge: Olo's drawings keep within 2
    /// and 62 of 64 (docs/ICONS.md, "The grid").
    #[test]
    fn a_tile_stands_inside_its_square_in_its_own_colours() {
        let tile = picture(256, 256, [0, 0, 256, 256], RED);
        for px in [24, 32, 48, 64, 96, 160, 256] {
            let s = stand(&tile, px, Manner::CLASSIC);
            assert_eq!((s.width, s.height, s.rgba.len()), (px, px, (px * px * 4) as usize));
            let mid = at(&s, px * 35 / 64, px * 34 / 64);
            assert_eq!(mid, RED, "{px} px: the face's middle");
            // (Small, an outline's pixel is most of the margin.)
            if px >= 64 {
                let clear = stand(&tile, px, NO_SHADOW);
                for i in 0..px {
                    for (x, y) in [(i, 0), (i, px - 1), (0, i), (px - 1, i), (i, 1), (1, i), (px - 2, i)] {
                        assert_eq!(at(&clear, x, y)[3], 0, "{px} px: ink at {x},{y}");
                    }
                }
            }
        }
    }

    /// It leans as Olo's marks do: the right of the face higher than its
    /// left, by 1 in 8.
    #[test]
    fn the_face_rises_one_in_eight_to_the_right() {
        let tile = picture(128, 128, [0, 0, 128, 128], RED);
        let s = stand(&tile, 128, NO_SHADOW);
        let (left_top, left_bottom) = inked(&s, 40).unwrap();
        let (right_top, right_bottom) = inked(&s, 104).unwrap();
        let rise = (left_bottom - right_bottom) as f32;
        assert!((rise - 64.0 / 8.0).abs() <= 1.0, "the bottom rises {rise} pixels over 64");
        assert!(left_top > right_top, "the top rises too");
    }

    /// The edge shows above and to the left of the face, darker than it at
    /// the side and lighter than the side on top; nothing shows below or
    /// to the right but the outline.
    #[test]
    fn the_edge_shows_to_the_left_and_above() {
        let tile = picture(128, 128, [0, 0, 128, 128], [200, 200, 200, 255]);
        let s = stand(&tile, 128, NO_SHADOW);
        // (Just inside the outline: the side low down, the top at the right.)
        let left = (0..128).find(|&x| at(&s, x, 90)[3] == 255 && at(&s, x, 90)[0] > 60).unwrap();
        let side = at(&s, left + 1, 90);
        let top_row = (0..128).find(|&y| at(&s, 100, y)[3] == 255 && at(&s, 100, y)[0] > 60).unwrap();
        let top = at(&s, 100, top_row + 1);
        assert!(side[0] < 140, "the side is dark: {side:?}");
        assert!(top[0] > side[0] + 40, "the top is lighter than the side: {top:?} against {side:?}");
        // The face reaches the outline at the right: no edge there.
        let right = (0..128).rev().find(|&x| at(&s, x, 70)[3] > 127).unwrap();
        assert!(at(&s, right - 3, 70)[0] >= 190, "the face goes to its right side");
    }

    /// A picture with room round its art stands as large as one without:
    /// the box round the art fills the face.
    #[test]
    fn room_round_the_art_is_left_out() {
        // (Both larger than the face is worked out at, 188 pixels.)
        let full = stand(&picture(300, 300, [0, 0, 300, 300], RED), 64, NO_SHADOW);
        let padded = stand(&picture(400, 400, [50, 50, 300, 300], RED), 64, NO_SHADOW);
        let most = full.rgba.iter().zip(&padded.rgba).map(|(a, b)| a.abs_diff(*b)).max();
        assert!(most <= Some(1), "they differ by {most:?}");
    }

    /// Four pieces with room between them stand on a white tile; a square
    /// is its own tile.
    #[test]
    fn a_sparse_mark_stands_on_a_white_tile() {
        let mut pieces = picture(100, 100, [0, 0, 30, 30], RED);
        for (x, y) in [(70, 0), (0, 70), (70, 70)] {
            for yy in y..y + 30 {
                for xx in x..x + 30 {
                    let o = ((yy * 100 + xx) * 4) as usize;
                    pieces.rgba[o..o + 4].copy_from_slice(&RED);
                }
            }
        }
        let s = stand(&pieces, 64, NO_SHADOW);
        // (Between the pieces, in the face's middle: the tile.)
        let mid = at(&s, 35, 34);
        assert!(mid[0] > 220 && mid[1] > 220 && mid[2] > 220 && mid[3] == 255, "white between the pieces: {mid:?}");
        let square = stand(&picture(100, 100, [0, 0, 100, 100], RED), 64, NO_SHADOW);
        assert_eq!(at(&square, 35, 34), RED);
    }

    /// The shadow lies under it from 48 pixels, in a set that draws one.
    #[test]
    fn a_shadow_from_48_pixels() {
        let tile = picture(64, 64, [0, 0, 64, 64], RED);
        let below = |px: u32, m: Manner| {
            let s = stand(&tile, px, m);
            at(&s, px * 34 / 64, px * 61 / 64)[3]
        };
        assert!(below(64, Manner::CLASSIC) > 20);
        assert_eq!(below(64, NO_SHADOW), 0);
        assert_eq!(below(32, Manner::CLASSIC), 0);
    }

    /// A set's rules give its outline and whether it draws shadows.
    #[test]
    fn a_sets_manner_from_its_rules() {
        let beos = Manner::of_rules("# BeOS\nink 000000\nflat\nlevels 0 51 102 152 203 255\nno shadow\n");
        assert_eq!(beos, Manner { ink: [0, 0, 0], ink_alpha: 1.0, flat: true, shadow: false });
        let aqua = Manner::of_rules("ink 23303f\ngloss 0.10\noutline 30465f 0.55 # soft\n");
        assert_eq!(aqua, Manner { ink: [0x30, 0x46, 0x5f], ink_alpha: 0.55, flat: false, shadow: true });
        assert_eq!(Manner::of_rules(""), Manner::CLASSIC);
    }
}
