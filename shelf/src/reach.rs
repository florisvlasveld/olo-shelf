//! Where along its edge a display takes the pointer for the Shelf: the
//! one-point strip that brings the Shelf out when it hides automatically,
//! and the strip on another display that moves the Shelf there. It runs
//! the whole edge, less the stretches another display meets and the
//! corner Deskbar sits in. Where another display meets the edge, the
//! pointer doesn't stop at it but goes on to that display, so a strip
//! there would bring the Shelf out whenever the pointer crossed. Deskbar
//! in a corner is a target the pointer is thrown at, and the Shelf's
//! surface, on the same layer and often mapped after it, would take the
//! pointer there first.

use olo_protocol::{
    OutputInfo,
    deskbar::{DeskbarSettings, Spot},
};

use crate::file::Edge;

/// Deskbar's column's width, in a corner.
const DESKBAR_WIDTH: f32 = olo_kit::metrics::DESKBAR_WIDTH;

/// Where Deskbar is, from app_server's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Deskbar {
    pub spot: Spot,
    /// On the main display alone (Preferences ▸ Deskbar).
    pub main_only: bool,
}

impl Deskbar {
    pub fn of(s: &DeskbarSettings) -> Deskbar {
        Deskbar { spot: s.spot(), main_only: s.main_display_only }
    }
}

/// An end of an edge: the left end of the bottom or the top of a side
/// (`Start`), or the other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End {
    Start,
    End,
}

/// Where along its edge a display takes the pointer, in points from the
/// edge's start.
#[derive(Clone, Debug, PartialEq)]
pub struct Reach {
    /// The edge's length.
    length: f32,
    /// The stretches no other display meets and Deskbar's corner leaves
    /// open.
    open: Vec<[f32; 2]>,
    /// Deskbar's column at an end of a side edge. How far along the edge
    /// it reaches changes with what it lists, and only Deskbar knows, so
    /// the strip leaves out the edge from that end to the panel.
    column: Option<End>,
    /// Deskbar as a row across the top: a side Shelf's surface starts
    /// under it.
    row_above: bool,
}

impl Reach {
    /// `o`'s `edge`, among the displays in the desktop (`all`), with
    /// Deskbar where it is. None while `o` has no mode.
    pub fn of(o: &OutputInfo, edge: Edge, all: &[&OutputInfo], deskbar: Option<Deskbar>) -> Option<Reach> {
        let [_, _, w, h] = rect(o)?;
        let length = (if edge.side() { h } else { w }) as f32;
        let mut open = vec![[0.0, length]];
        for [a, b] in shared(o, edge, all) {
            cut(&mut open, [a as f32, b as f32]);
        }
        let mut reach = Reach { length, open, column: None, row_above: false };
        let Some(spot) = deskbar.filter(|d| !d.main_only || o.main).map(|d| d.spot) else { return Some(reach) };
        match (edge, spot) {
            (Edge::Bottom, Spot::BottomLeft) => cut(&mut reach.open, [0.0, DESKBAR_WIDTH]),
            (Edge::Bottom, Spot::BottomRight) => cut(&mut reach.open, [length - DESKBAR_WIDTH, length]),
            (Edge::Left, Spot::TopLeft) | (Edge::Right, Spot::TopRight) => reach.column = Some(End::Start),
            (Edge::Left, Spot::BottomLeft) | (Edge::Right, Spot::BottomRight) => reach.column = Some(End::End),
            (Edge::Left | Edge::Right, Spot::Top) => reach.row_above = true,
            _ => {}
        }
        Some(reach)
    }

    /// Where the Shelf's surface, `along` points long, starts along the
    /// edge: under Deskbar's row when it runs across the top of a side
    /// edge. (A surface with no room of its own is placed in what other
    /// surfaces' room leaves; a strip that ignores their room, as the
    /// strips on other displays do, starts at 0.)
    pub fn start(&self, along: f32) -> f32 {
        if self.row_above { (self.length - along).max(0.0) } else { 0.0 }
    }

    /// The stretches of a surface `along` points long, starting `start`
    /// points along the edge, that take the pointer: those open, less
    /// Deskbar's column from its end to `keep` (the panel, or a point).
    pub fn strip(&self, along: f32, start: f32, keep: [f32; 2]) -> Vec<[f32; 2]> {
        let mut out: Vec<[f32; 2]> = self.open.iter().map(|[a, b]| [(a - start).max(0.0), (b - start).min(along)]).filter(|[a, b]| b > a).collect();
        match self.column {
            Some(End::Start) => cut(&mut out, [0.0, keep[0]]),
            Some(End::End) => cut(&mut out, [keep[1], along]),
            None => {}
        }
        out
    }
}

/// `stretches` less `[a, b]`.
fn cut(stretches: &mut Vec<[f32; 2]>, [a, b]: [f32; 2]) {
    *stretches = stretches.iter().flat_map(|&[s, e]| [[s, e.min(a)], [s.max(b), e]]).filter(|[s, e]| e > s).collect();
}

/// A display's place on the desktop, in points: x, y, width, height.
pub fn rect(o: &OutputInfo) -> Option<[i32; 4]> {
    let m = o.current_mode.as_ref()?;
    let (w, h) = if o.rotation % 180 == 90 { (m.height, m.width) } else { (m.width, m.height) };
    let scale = if o.scale > 0.0 { o.scale } else { 1.0 };
    Some([o.position.0, o.position.1, (f64::from(w) / scale).round() as i32, (f64::from(h) / scale).round() as i32])
}

/// The stretches of `o`'s `edge` that other displays of `all` meet, in
/// points from the edge's start (some may run past its ends). (Within a
/// point: at a fractional scale a display's size in points is rounded.)
pub fn shared(o: &OutputInfo, edge: Edge, all: &[&OutputInfo]) -> Vec<[i32; 2]> {
    let Some([x, y, w, h]) = rect(o) else { return Vec::new() };
    let meets = |a: i32, b: i32| (a - b).abs() <= 1;
    all.iter()
        .filter(|p| p.name != o.name)
        .filter_map(|p| rect(p))
        .filter_map(|[px, py, pw, ph]| match edge {
            Edge::Bottom => meets(py, y + h).then_some([px - x, px + pw - x]),
            Edge::Left => meets(px + pw, x).then_some([py - y, py + ph - y]),
            Edge::Right => meets(px, x + w).then_some([py - y, py + ph - y]),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::display;

    /// A built-in screen below the right end of an external one: the
    /// pointer pushed down over the built-in screen goes on to it, so the
    /// external display's strip stops where the built-in screen begins,
    /// and the built-in screen's own bottom edge takes the pointer whole.
    /// Along the right of two displays side by side, the left one higher,
    /// the left one's edge takes the pointer above the other one only.
    #[test]
    fn the_strip_leaves_out_what_another_display_meets() {
        let under_one_end = [display("HDMI-A-1", (0, 0), (3840, 2160), 1.5, true), display("eDP-1", (2082, 1440), (3024, 1890), 1.75, false)];
        let all: Vec<&OutputInfo> = under_one_end.iter().collect();
        let strip = |o: &OutputInfo| {
            let r = Reach::of(o, Edge::Bottom, &all, None).unwrap();
            r.strip(r.length, 0.0, [0.0; 2])
        };
        assert_eq!(strip(&under_one_end[0]), vec![[0.0, 2082.0]]);
        assert_eq!(strip(&under_one_end[1]), vec![[0.0, 1728.0]]);
        let offset = [display("DP-1", (0, 0), (1920, 1080), 1.0, true), display("DP-2", (1920, 700), (1920, 1080), 1.0, false)];
        let all: Vec<&OutputInfo> = offset.iter().collect();
        assert_eq!(Reach::of(&offset[0], Edge::Right, &all, None).unwrap().strip(1080.0, 0.0, [0.0; 2]), vec![[0.0, 700.0]]);
    }

    /// Deskbar in a corner of the Shelf's edge keeps that corner: along
    /// the bottom its column's width, along a side the edge from its
    /// corner to the panel. As a row across the top, it pushes a side
    /// Shelf's surface down by its height. Shown on the main display
    /// alone, it takes nothing from another.
    #[test]
    fn the_strip_keeps_clear_of_deskbar() {
        let one = [display("eDP-1", (0, 0), (2560, 1600), 2.0, true)];
        let all: Vec<&OutputInfo> = one.iter().collect();
        let at = |edge, spot| Reach::of(&one[0], edge, &all, Some(Deskbar { spot, main_only: false })).unwrap();
        assert_eq!(at(Edge::Bottom, Spot::BottomRight).strip(1280.0, 0.0, [500.0, 780.0]), vec![[0.0, 1108.0]]);
        assert_eq!(at(Edge::Bottom, Spot::BottomLeft).strip(1280.0, 0.0, [500.0, 780.0]), vec![[172.0, 1280.0]]);
        assert_eq!(at(Edge::Bottom, Spot::TopRight).strip(1280.0, 0.0, [500.0, 780.0]), vec![[0.0, 1280.0]]);
        assert_eq!(at(Edge::Right, Spot::TopRight).strip(800.0, 0.0, [250.0, 550.0]), vec![[250.0, 800.0]]);
        assert_eq!(at(Edge::Left, Spot::BottomLeft).strip(800.0, 0.0, [250.0, 550.0]), vec![[0.0, 550.0]]);
        let row = at(Edge::Left, Spot::Top);
        assert_eq!(row.start(770.0), 30.0);
        let two = [display("DP-1", (0, 0), (1920, 1080), 1.0, true), display("DP-2", (1920, 0), (1920, 1080), 1.0, false)];
        let all: Vec<&OutputInfo> = two.iter().collect();
        let other = Reach::of(&two[1], Edge::Bottom, &all, Some(Deskbar { spot: Spot::BottomRight, main_only: true })).unwrap();
        assert_eq!(other.strip(1920.0, 0.0, [800.0, 1100.0]), vec![[0.0, 1920.0]]);
    }
}
