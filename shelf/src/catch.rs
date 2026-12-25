//! A strip a point deep along the Shelf's edge of a display the Shelf isn't
//! on: the pointer pushed against that edge for a moment (macOS's way of
//! moving its Dock) brings the Shelf there. Clear and drawn once; it only
//! takes the pointer, along its edge but where another display or
//! Deskbar meets it (`reach`).

use std::time::Duration;

use olo_kit::{Cx, Element, InteractiveElement as _, LayerShellLayer, Styled as _, View, WindowHandle, div};

use crate::{AppMsg, file::Edge, reach::Reach};

/// How long the pointer stays against the edge before the Shelf comes.
const DWELL: Duration = Duration::from_millis(300);

pub enum Msg {
    /// The pointer has been on the strip since its `n`-th coming.
    Due(u64),
    /// Where along its edge the strip takes the pointer.
    Reach(Reach),
}

pub struct Catcher {
    output: String,
    edge: Edge,
    on: bool,
    came: u64,
    reach: Option<Reach>,
    /// The input region as last asked of the compositor.
    region: Option<Vec<[f32; 4]>>,
}

impl View for Catcher {
    type Message = Msg;

    fn message(&mut self, msg: Msg, cx: &mut Cx<Self>) {
        match msg {
            Msg::Due(n) => {
                if self.on && n == self.came {
                    olo_kit::proxy().send(AppMsg::Catch(self.output.clone()));
                }
            }
            Msg::Reach(r) => {
                if self.reach.as_ref() != Some(&r) {
                    self.reach = Some(r);
                    cx.invalidate();
                }
            }
        }
    }

    /// Closed under it (its display went, or app_server refused it): the
    /// app opens another where a strip is still wanted.
    fn window_closing(&mut self, cx: &mut Cx<Self>) {
        olo_kit::proxy().send(AppMsg::Closed(cx.window_id()));
    }

    fn body(&mut self, cx: &mut Cx<Self>) -> Element {
        // (Its surface ignores the room other surfaces keep: it runs the
        // whole edge from its start. With Deskbar's column at an end of a
        // side edge, it keeps to the half away from it.)
        let s = cx.viewport_size();
        let along = f32::from(if self.edge.side() { s.height } else { s.width });
        let strip = self.reach.as_ref().map_or_else(|| vec![[0.0, along]], |r| r.strip(along, 0.0, [along / 2.0; 2]));
        let region: Vec<[f32; 4]> = strip
            .iter()
            .map(|[a, b]| {
                let (a, b) = (a.floor(), b.ceil());
                if self.edge.side() { [0.0, a, 1.0, b - a] } else { [a, 0.0, b - a, 1.0] }
            })
            .collect();
        if self.region.as_ref() != Some(&region) {
            cx.set_input_region(Some(region.iter().map(|r| crate::view::to_bounds(*r)).collect()));
            self.region = Some(region);
        }
        div().id("shelf-catcher").size_full().on_hover(cx.listener(|v: &mut Catcher, on: &bool, cx| {
            v.on = *on;
            v.came += 1;
            if *on {
                cx.after(DWELL, Msg::Due(v.came));
            }
        }))
    }
}

/// The strip along `edge` of `output`.
pub fn open(edge: Edge, output: String) -> WindowHandle<Catcher> {
    let (w, h) = if edge.side() { (1.0, 800.0) } else { (800.0, 1.0) };
    let anchor = edge.anchor();
    let on = output.clone();
    let options = olo_kit::WindowOptions::new("Shelf", w, h).layer("shelf-catcher", LayerShellLayer::Top, anchor).no_panel().layer_options(move |l| {
        // (On the very edge, whatever keeps room along it: Deskbar's row.)
        l.exclusive_zone = -1;
        l.keyboard = olo_kit::LayerKeyboard::None;
        l.output = Some(on);
    });
    olo_kit::open_window(options, move |_| Catcher { output, edge, on: false, came: 0, reach: None, region: None })
}
