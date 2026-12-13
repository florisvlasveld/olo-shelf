//! Other programs' icons on the Shelf, standing at the angle Olo's own
//! stand at (`angle`), when the person turns on Tilt Other Apps’ Icons in
//! the Shelf's menu. An icon is another program's unless it is one of
//! Olo's drawings: Olo's apps, the generic application icon, and the
//! programs Olo draws its own take on (Chrome, Slack) stay as Olo draws
//! them. In the Flat icon set, whose icons face straight on, nothing is
//! tilted.
//!
//! Each picture is made for the exact size it's drawn at, on a worker
//! (milliseconds each), from the program's picture rendered larger, and
//! kept for the icon set, as the kit keeps its own icons
//! (`olo_kit::icons`). It's drawn a texture pixel to a device pixel.
//! What was drawn waiting for one is drawn again once it's made.

use std::{
    collections::HashMap,
    sync::{Arc, OnceLock, mpsc},
};

use olo_kit::{Bounds, Corners, DragImage, Hsla, Painter, Pixels, Point, RenderImage, point, px, size};
use olo_sync::Mutex;

use crate::angle::{self, Manner};

/// The icon set whose icons face straight on.
const FRONT_FACING: &str = "flat";
/// The largest a program's picture is rendered for a picture made from
/// it: larger costs time and adds nothing.
const LARGEST_SOURCE: u32 = 512;

/// What the worker is asked for: (icon set, icon, device pixels).
type Key = (&'static str, String, u32);

/// An icon's tilted picture at a size.
#[derive(Clone)]
pub enum Tilted {
    Ready(Arc<RenderImage>),
    /// Being made: nothing to draw yet.
    Loading,
    /// One of Olo's drawings: drawn as Olo draws it.
    Ours,
    /// There's no such icon.
    Missing,
}

/// The pictures, by icon set and size and then by icon: found by the name
/// as it's given, with nothing copied to ask (an icon is asked for at
/// every painting of the Shelf).
#[derive(Default)]
struct Cache {
    map: HashMap<(&'static str, u32), HashMap<String, Tilted>>,
    set: &'static str,
}

fn cache() -> &'static Mutex<Cache> {
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// Whether the icon set shown is one whose icons stand at an angle (all
/// but Flat): only there are other programs' icons tilted.
pub fn angled_set() -> bool {
    olo_xdg::themes::current().id != FRONT_FACING
}

/// Icon `name` tilted, for `px` device pixels: asked for if it isn't
/// made yet.
pub fn picture(name: &str, px: u32) -> Tilted {
    let set = olo_xdg::themes::current().id;
    let mut c = cache().lock().unwrap();
    if c.set != set {
        c.set = set;
        c.map.retain(|k, _| k.0 == set);
    }
    if let Some(t) = c.map.get(&(set, px)).and_then(|m| m.get(name)) {
        return t.clone();
    }
    c.map.entry((set, px)).or_default().insert(name.to_owned(), Tilted::Loading);
    drop(c);
    let _ = worker().lock().unwrap().send((set, name.to_owned(), px));
    Tilted::Loading
}

/// Draws `img` (a picture made by [`picture`]) filling `b`, a texture
/// pixel to a device pixel, its top left on a device pixel; its colours
/// multiplied by `tint` if there's one (an icon pressed).
pub fn draw(g: &mut Painter, b: Bounds<Pixels>, img: Arc<RenderImage>, tint: Option<Hsla>) {
    let scale = g.scale_factor();
    let s = img.size(0);
    let (w, h) = (s.width.0 as f32 / scale, s.height.0 as f32 / scale);
    let c = b.center();
    let x = px(((f32::from(c.x) - w / 2.0) * scale).round() / scale);
    let y = px(((f32::from(c.y) - h / 2.0) * scale).round() / scale);
    let at = Bounds { origin: point(x, y), size: size(px(w), px(h)) };
    match tint {
        None => {
            let _ = g.paint_image(at, Corners::default(), img, 0, false);
        }
        // (As the kit tints an icon: two triangles over the same pixels,
        // each texel sampled at its middle.)
        Some(tint) => {
            let (tl, tr, bl, br) = (at.origin, at.top_right(), at.bottom_left(), at.bottom_right());
            let (u0, u1) = (point(0.0, 0.0), point(1.0, 1.0));
            let tris = [[(tl, u0), (tr, point(1.0, 0.0)), (br, u1)], [(tl, u0), (br, u1), (bl, point(0.0, 1.0))]];
            let _ = g.paint_image_triangles(img, &tris, tint);
        }
    }
}

/// The picture a drag of icon `name` carries, `logical` points square at
/// the window's `window_scale`, the pointer at `hotspot`: tilted, faded a
/// little as the kit's drags are (`olo_kit::dnd::picture`). None while it
/// is made; asked for ahead as the press comes ([`drag_size`]).
pub fn drag_picture(name: &str, logical: f32, window_scale: f32, hotspot: Point<Pixels>) -> Option<DragImage> {
    let (scale, side) = drag_size(logical, window_scale);
    let Tilted::Ready(img) = picture(name, side) else { return None };
    let s = img.size(0);
    let (w, h) = (s.width.0 as u32, s.height.0 as u32);
    let src = img.as_bytes(0)?;
    // (BGRA straight, to RGBA premultiplied at three quarters.)
    let rgba: Vec<u8> = src
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| {
            let a = f32::from(p[3]) / 255.0 * 0.75;
            [p[2], p[1], p[0]].map(|c| (f32::from(c) * a).round() as u8).into_iter().chain([(a * 255.0).round() as u8])
        })
        .collect();
    Some(DragImage { rgba: Arc::from(rgba), width: w, height: h, scale, hotspot })
}

/// The whole scale a drag's picture is made at, and its side in device
/// pixels (a Wayland buffer's scale is a whole number).
pub fn drag_size(logical: f32, window_scale: f32) -> (u32, u32) {
    let scale = window_scale.ceil().max(1.0) as u32;
    (scale, (logical * scale as f32).round().max(1.0) as u32)
}

/// How icon set `set` draws what's added: the classic set's, or its own
/// from its colour rules (`themes/ID/icons/recolour.txt` in Olo's data).
/// Reads a file the first time: on the worker.
fn manner(set: &'static str) -> Manner {
    static KEPT: OnceLock<Mutex<HashMap<&'static str, Manner>>> = OnceLock::new();
    let kept = KEPT.get_or_init(Default::default);
    if let Some(m) = kept.lock().unwrap().get(set) {
        return *m;
    }
    let rules = (set != olo_xdg::themes::CLASSIC)
        .then(|| olo_xdg::data_dirs().iter().find_map(|d| std::fs::read_to_string(d.join("themes").join(set).join("icons/recolour.txt")).ok()))
        .flatten();
    let m = rules.map_or(Manner::CLASSIC, |r| Manner::of_rules(&r));
    kept.lock().unwrap().insert(set, m);
    m
}

/// Whether icon `name` is one of Olo's drawings, in icon set `set`: by its
/// name, or found among them. Looks on disk: on the worker.
fn ours(set: &str, name: &str) -> bool {
    olo_xdg::has_own_icon(name) || olo_xdg::find_icon_in(set, name, 64).is_some_and(|p| olo_xdg::svg::is_own(&p))
}

fn worker() -> &'static Mutex<mpsc::Sender<Key>> {
    static WORKER: OnceLock<Mutex<mpsc::Sender<Key>>> = OnceLock::new();
    WORKER.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Key>();
        std::thread::Builder::new()
            .name("shelf-tilt".into())
            .spawn(move || {
                while let Ok(first) = rx.recv() {
                    // (What came meanwhile, by icon: each program's
                    // picture rendered once for all its sizes.)
                    let mut by_icon: Vec<((&'static str, String), Vec<u32>)> = Vec::new();
                    for (set, name, px) in std::iter::once(first).chain(rx.try_iter()) {
                        match by_icon.iter_mut().find(|(k, _)| k.0 == set && k.1 == name) {
                            Some((_, sizes)) => sizes.push(px),
                            None => by_icon.push(((set, name), vec![px])),
                        }
                    }
                    for ((set, name), sizes) in by_icon {
                        let made = make(set, &name, &sizes);
                        let mut c = cache().lock().unwrap();
                        // (Made for a set no longer shown: not kept.)
                        if c.set != set {
                            continue;
                        }
                        for (px, t) in sizes.into_iter().zip(made) {
                            c.map.entry((set, px)).or_default().insert(name.clone(), t);
                        }
                    }
                    olo_kit::all_windows(|cx| cx.repaint_unfinished());
                }
            })
            .expect("the Shelf's tilting worker");
        Mutex::new(tx)
    })
}

/// Icon `name` tilted at each of `sizes`, in icon set `set`.
fn make(set: &'static str, name: &str, sizes: &[u32]) -> Vec<Tilted> {
    if ours(set, name) {
        // (Drawn as Olo draws them: asked for ahead from the kit instead.)
        for &px in sizes {
            let _ = olo_kit::icons::bitmap(name, px);
        }
        return vec![Tilted::Ours; sizes.len()];
    }
    let largest = sizes.iter().map(|&px| angle::worked_at(px)).max().unwrap_or(0).min(LARGEST_SOURCE);
    let Some(src) = olo_xdg::load_icon_in(set, name, largest) else { return vec![Tilted::Missing; sizes.len()] };
    let src = straight(src);
    let manner = manner(set);
    sizes.iter().map(|&px| render_image(angle::stand(&src, px, manner)).map_or(Tilted::Missing, Tilted::Ready)).collect()
}

/// A picture Olo loaded, its alpha straight.
fn straight(img: olo_xdg::Image) -> angle::Picture {
    let mut rgba = img.rgba;
    if img.premultiplied {
        for p in rgba.as_chunks_mut::<4>().0 {
            let a = u32::from(p[3]);
            if a > 0 && a < 255 {
                for c in &mut p[..3] {
                    *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
    }
    angle::Picture { width: img.width, height: img.height, rgba }
}

/// `p` as the renderer takes it: BGRA, straight alpha.
fn render_image(p: angle::Picture) -> Option<Arc<RenderImage>> {
    let mut bgra = p.rgba;
    for px in bgra.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    let buffer = image::RgbaImage::from_raw(p.width, p.height, bgra)?;
    Some(Arc::new(RenderImage::new([image::Frame::new(buffer)])))
}
