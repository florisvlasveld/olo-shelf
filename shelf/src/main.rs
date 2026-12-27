//! Shelf for Olo: the applications and folders the person keeps, the
//! applications running and the Trash, along an edge of a display, for
//! starting apps and going to them (docs/SHELF.md). It is a program of
//! its own, not one of Olo's: it is built inside a checkout of an Olo
//! release (tools/build) and installed beside that release. Deskbar keeps
//! its menu, tray and clock, and its list of applications too.
//!
//! On olo-kit: the app's looper (`Hub`) keeps the connection to
//! app_server and opens the Shelf on the main display, and on each other
//! display a strip a point deep along the same edge (`catch::Catcher`):
//! the pointer pushed against it a moment moves the Shelf there. Each
//! strip, and the Shelf's own while it hides, takes the pointer along its
//! edge but where another display or Deskbar meets it (`reach`). The
//! Shelf's window (`view::ShelfView`, on a looper of its own) is told every
//! change of the windows and the workspaces as an event says it, and
//! draws only then and while something moves under the pointer. At rest
//! nothing runs.

mod angle;
mod apps;
mod catch;
mod file;
mod layout;
mod reach;
#[cfg(test)]
#[path = "../../../tools/dev/test_dir.rs"]
mod test_dir;
mod tilted;
mod update;
mod view;
mod words;

use std::{process::ExitCode, sync::mpsc, time::Duration};

use olo_kit::WindowHandle;
use olo_protocol::{Client, DisplayWorkspace, Event, OutputInfo, Reply, Request, WindowInfo};

use crate::{
    catch::Catcher,
    file::{Edge, ShelfFile},
    reach::{Deskbar, Reach},
    view::ShelfView,
};

/// Its windows' app id, its desktop entry's name and its icon's. Not
/// `olo.`: that prefix is for Olo's own programs.
const APP_ID: &str = "io.github.florisvlasveld.Shelf";

/// What the app's looper is told.
pub enum AppMsg {
    Outputs(Vec<OutputInfo>),
    Windows(Vec<WindowInfo>),
    Workspaces(Vec<DisplayWorkspace>),
    /// The Shelf's window or one of its strips closed under it: its
    /// display went, or app_server refused it.
    Closed(olo_kit::WindowId),
    /// The displays this program's Wayland connection knows changed: a
    /// window that waited for one of them opens now.
    Displays,
    /// The Shelf's file as the Shelf has it now (changed by its menu or
    /// by hand): along another edge, it opens again.
    File(Box<ShelfFile>),
    /// The pointer pushed against this display's edge: the Shelf goes
    /// there.
    Catch(String),
    /// Where Deskbar is, as app_server's settings have it.
    Deskbar(Deskbar),
    /// The newer Shelf there is to install (`update`).
    Offer(Option<olo_app_update::Release>),
    /// Chosen in the Shelf's menu, for the updates' thread.
    Updates(update::Ask),
}

/// The app's looper: what app_server says, kept to hand the Shelf's
/// window when it opens later, that window, and the strips that bring it
/// to the other displays.
struct Hub {
    file: ShelfFile,
    shelf: Option<(String, WindowHandle<ShelfView>)>,
    catchers: Vec<(String, WindowHandle<Catcher>)>,
    /// The display the pointer last took the Shelf to, while it is there.
    chosen: Option<String>,
    outputs: Vec<OutputInfo>,
    /// The windows, once app_server has listed them: a Shelf window
    /// opened before then is told when it has (it keeps no room from windows
    /// until it knows which of its apps run).
    windows: Option<Vec<WindowInfo>>,
    showing: Vec<DisplayWorkspace>,
    /// Where Deskbar is, once app_server has said.
    deskbar: Option<Deskbar>,
    /// The thread that looks for newer Shelf releases, where this one is a
    /// release itself, and the one it has to install.
    updates: Option<mpsc::Sender<update::Ask>>,
    offer: Option<olo_app_update::Release>,
}

impl Hub {
    fn message(&mut self, msg: AppMsg) {
        match msg {
            AppMsg::Outputs(o) => {
                self.outputs = o;
                self.place();
            }
            AppMsg::Windows(w) => {
                self.windows = Some(w.clone());
                self.tell(view::Msg::Windows(w));
            }
            AppMsg::Workspaces(s) => {
                self.showing.clone_from(&s);
                self.tell(view::Msg::Workspaces(s));
            }
            // A window the Hub closed itself (to move the Shelf, or a strip
            // no longer wanted) is out of its lists already. Another one is
            // dropped here, before its looper ends, and opened again where
            // it is still wanted.
            AppMsg::Closed(id) => {
                let shelf = self.shelf.as_ref().is_some_and(|(_, s)| s.id() == id);
                let strips = self.catchers.len();
                self.catchers.retain(|(_, c)| c.id() != id);
                if shelf {
                    self.shelf = None;
                }
                if shelf || self.catchers.len() != strips {
                    self.place();
                }
            }
            AppMsg::Displays => self.place(),
            AppMsg::File(f) => {
                // (Turned off: the Shelf goes.)
                if !f.shown {
                    olo_kit::quit();
                    return;
                }
                let moved = f.edge != self.file.edge;
                if f.check_updates != self.file.check_updates {
                    self.ask_updates(update::Ask::Automatic(f.check_updates));
                }
                self.file = *f;
                if moved {
                    self.close_all();
                    self.place();
                }
            }
            AppMsg::Catch(output) => {
                self.chosen = Some(output);
                self.place();
            }
            AppMsg::Deskbar(d) => {
                if self.deskbar != Some(d) {
                    self.deskbar = Some(d);
                    self.tell_reaches();
                }
            }
            AppMsg::Offer(offer) => {
                self.offer = offer;
                self.tell(view::Msg::Offer(offer));
            }
            AppMsg::Updates(ask) => self.ask_updates(ask),
        }
    }

    fn tell(&self, msg: view::Msg) {
        if let Some((_, shelf)) = &self.shelf {
            shelf.messenger().send(msg);
        }
    }

    fn ask_updates(&self, ask: update::Ask) {
        if let Some(updates) = &self.updates {
            let _ = updates.send(ask);
        }
    }

    fn close_all(&mut self) {
        if let Some((_, old)) = self.shelf.take() {
            old.close();
        }
        for (_, c) in self.catchers.drain(..) {
            c.close();
        }
    }

    /// The Shelf on the display the pointer took it to, else on the main
    /// one: opened there, or moved there; and a strip along the same edge
    /// of every other display whose edge is open (`displays`).
    fn place(&mut self) {
        // A window whose looper has ended is gone: app_server closed it,
        // or the kit refused it as it opened.
        if self.shelf.as_ref().is_some_and(|(_, s)| !s.is_open()) {
            self.shelf = None;
        }
        self.catchers.retain(|(_, c)| c.is_open());
        let Some((on, others)) = displays(&self.outputs, self.file.edge, self.chosen.as_deref()) else { return };
        if self.chosen.as_ref().is_some_and(|c| *c != on) {
            self.chosen = None;
        }
        // app_server can list a display before Wayland offers it to this
        // program, and the kit refuses a window on a display it doesn't
        // know yet. The Shelf stays where it is until the display comes
        // (`AppMsg::Displays`), and the display it stays on gets no strip.
        let known = olo_kit::display_names();
        let knows = |name: &str| known.iter().any(|k| k.as_deref() == Some(name));
        if knows(&on) && self.shelf.as_ref().is_none_or(|(at, _)| *at != on) {
            if let Some((_, old)) = self.shelf.take() {
                old.close();
            }
            // (The Shelf reads its file again as it opens: it may have
            // changed since this one started.)
            let file = self.file.clone();
            let shelf = olo_kit::open_window(view::window_options(&file, Some(on.clone())), move |cx| ShelfView::new(file, cx));
            if let Some(w) = &self.windows {
                shelf.messenger().send(view::Msg::Windows(w.clone()));
            }
            shelf.messenger().send(view::Msg::Workspaces(self.showing.clone()));
            shelf.messenger().send(view::Msg::Offer(self.offer));
            self.shelf = Some((on.clone(), shelf));
        }
        let shelf_at = self.shelf.as_ref().map(|(at, _)| at.clone());
        let others: Vec<String> = others.into_iter().filter(|o| Some(o) != shelf_at.as_ref()).collect();
        self.catchers.retain(|(at, c)| {
            let keep = others.contains(at);
            if !keep {
                c.close();
            }
            keep
        });
        for o in others {
            if knows(&o) && !self.catchers.iter().any(|(at, _)| *at == o) {
                let c = catch::open(self.file.edge, o.clone());
                self.catchers.push((o, c));
            }
        }
        self.tell_reaches();
    }

    /// The Shelf and each strip told where along its edge it takes the
    /// pointer (`reach`). Each takes it in only when that changed.
    fn tell_reaches(&self) {
        let shown: Vec<&OutputInfo> = self.outputs.iter().filter(|o| o.in_desktop()).collect();
        let of = |at: &str| shown.iter().find(|o| o.name == at).and_then(|o| Reach::of(o, self.file.edge, &shown, self.deskbar));
        if let Some((at, shelf)) = &self.shelf
            && let Some(r) = of(at)
        {
            shelf.messenger().send(view::Msg::Reach(r));
        }
        for (at, c) in &self.catchers {
            if let Some(r) = of(at) {
                c.messenger().send(catch::Msg::Reach(r));
            }
        }
    }
}

/// Which display the Shelf goes on, and which other displays get a strip
/// along the same edge. A display that mirrors another or is switched off
/// takes no part: it isn't in the desktop, and app_server refuses a window
/// on it. Of the rest, only displays whose edge is open in the middle,
/// where the Shelf sits, take part (`outer`): the pointer passes through
/// an edge two displays share, so it can't be pushed against it there,
/// and the Shelf there would sit between them (macOS also keeps a side Dock
/// on the outermost display). The Shelf goes
/// on `chosen`, the display the pointer last took it to, if that display
/// takes part; otherwise on the main display, or the first. If every
/// display shares the edge, all of them take part.
fn displays(outputs: &[OutputInfo], edge: Edge, chosen: Option<&str>) -> Option<(String, Vec<String>)> {
    let shown: Vec<&OutputInfo> = outputs.iter().filter(|o| o.in_desktop()).collect();
    let open: Vec<&OutputInfo> = shown.iter().copied().filter(|o| outer(o, edge, &shown)).collect();
    let open = if open.is_empty() { shown } else { open };
    let on = open.iter().find(|o| Some(o.name.as_str()) == chosen).or_else(|| open.iter().find(|o| o.main)).or(open.first())?.name.clone();
    let others = open.iter().map(|o| o.name.clone()).filter(|n| *n != on).collect();
    Some((on, others))
}

/// Whether the middle of `o`'s `edge`, where the Shelf sits, is open: no
/// other display of `all` meets it there. A display that meets only part
/// of the edge leaves the rest open (a built-in screen below one end of
/// an external one doesn't take the external one's Shelf).
fn outer(o: &OutputInfo, edge: Edge, all: &[&OutputInfo]) -> bool {
    let Some([_, _, w, h]) = reach::rect(o) else { return true };
    let mid = if edge.side() { h / 2 } else { w / 2 };
    !reach::shared(o, edge, all).iter().any(|[a, b]| (*a..*b).contains(&mid))
}

/// Follows app_server: the displays, the windows, the workspaces and
/// where Deskbar is, listed once and then as events say they changed;
/// connected again if app_server restarts.
fn watch_server(proxy: olo_kit::Proxy) {
    std::thread::Builder::new()
        .name("shelf-events".into())
        .spawn(move || {
            loop {
                follow(&proxy);
                // (app_server gone: tried again in a second.)
                std::thread::sleep(Duration::from_secs(1));
            }
        })
        .expect("thread");
}

/// One connection to app_server, for as long as it lasts. The Shelf
/// subscribes to the events first and asks for the lists after, on a
/// second connection, so a change that comes between the two still
/// arrives as an event. Each event carries the whole list, so the last
/// one read is the current one.
fn follow(proxy: &olo_kit::Proxy) {
    use olo_protocol::EventKind as K;
    let Ok(watch) = Client::connect() else { return };
    let Ok(events) = watch.into_events_of(&[K::Windows, K::Workspace, K::Outputs, K::Settings]) else { return };
    let Ok(mut c) = Client::connect() else { return };
    if let Ok(Reply::Outputs { outputs }) = c.request(&Request::Outputs) {
        proxy.send(AppMsg::Outputs(outputs));
    }
    if let Ok(Reply::Windows { windows }) = c.request(&Request::ListWindows) {
        proxy.send(AppMsg::Windows(windows));
    }
    if let Ok(Reply::Workspaces { displays, .. }) = c.request(&Request::Workspaces) {
        proxy.send(AppMsg::Workspaces(displays));
    }
    if let Ok(Reply::Settings { settings }) = c.request(&Request::GetSettings) {
        proxy.send(AppMsg::Deskbar(Deskbar::of(&settings.deskbar)));
    }
    drop(c);
    for e in events.flatten() {
        match e {
            Event::WindowsChanged { windows } => proxy.send(AppMsg::Windows(windows)),
            Event::WorkspaceChanged { displays, .. } => proxy.send(AppMsg::Workspaces(displays)),
            Event::OutputsChanged { outputs } => proxy.send(AppMsg::Outputs(outputs)),
            // (Any setting changed: the Hub looks only at Deskbar's place.)
            Event::SettingsChanged { settings } => proxy.send(AppMsg::Deskbar(Deskbar::of(&settings.deskbar))),
            _ => {}
        }
    }
}

fn main() -> ExitCode {
    olo_crash::install();
    let args: Vec<String> = std::env::args().skip(1).collect();
    // (Before a Shelf that runs is handed the arguments: these it answers
    // itself, also where no Shelf can open.)
    if let Some(answered) = update::command(&args) {
        return answered;
    }
    // One Shelf: started again, the running one is told and nothing more.
    if olo_kit::instance::forward(APP_ID, &args) {
        return ExitCode::SUCCESS;
    }
    // (The file and login item of the Shelf that was built into a fork of
    // Olo, taken over first.)
    if let Err(e) = file::move_from_olo() {
        tracing::warn!("couldn't take over the file and login item of the Shelf built into Olo: {e}");
    }
    // Its file read before the window opens (its edge, and its depth
    // from the icons' size): the first start keeps the starter apps.
    let file = match file::load() {
        // (Quit, then started again by the person rather than by its login
        // item: on again.)
        Some(f) if !f.shown && !args.iter().any(|a| a == file::AT_LOGIN) => {
            let f = ShelfFile { shown: true, ..f };
            if let Err(e) = file::save(&f) {
                tracing::warn!("couldn't write {}: {e}", file::path().display());
            }
            f
        }
        Some(f) => f,
        None => {
            // (Started with no file of its own, from Deskbar's Olo menu
            // or by hand: the person asked for it.)
            let f = ShelfFile { shown: true, kept: apps::starters(), ..ShelfFile::default() };
            if let Err(e) = file::save(&f) {
                tracing::warn!("couldn't write {}: {e}", file::path().display());
            }
            f
        }
    };
    // Shown, the Shelf starts at login; turned off, it doesn't (and one
    // started at login ends here). Its login item follows the file,
    // mended here if it was lost or left behind.
    if file::starts_at_login() != file.shown
        && let Err(e) = file::set_login(file.shown)
    {
        tracing::warn!("couldn't change the Shelf's login item: {e}");
    }
    if !file.shown {
        return ExitCode::SUCCESS;
    }
    olo_kit::run(APP_ID, move |app| {
        let proxy = olo_kit::proxy();
        olo_kit::instance::listen(APP_ID, proxy.clone());
        olo_kit::on_displays_changed(|| olo_kit::proxy().send(AppMsg::Displays));
        watch_server(proxy);
        let updates = update::start(file.check_updates);
        let mut hub = Hub { file, shelf: None, catchers: Vec::new(), chosen: None, outputs: Vec::new(), windows: None, showing: Vec::new(), deskbar: None, updates, offer: None };
        olo_kit::message_handler(app, move |message, _| {
            if let Ok(m) = message.downcast::<AppMsg>() {
                hub.message(*m);
            }
        });
        // The Shelf stays with no window open (between a display going and
        // another coming).
        olo_kit::stay_resident();
    });
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A display as app_server lists it: `w` × `h` pixels at `scale`.
    pub(crate) fn display(name: &str, at: (i32, i32), (w, h): (i32, i32), scale: f64, main: bool) -> OutputInfo {
        let mode = serde_json::json!({ "width": w, "height": h, "refresh": 60000 });
        serde_json::from_value(serde_json::json!({
            "name": name, "make": "", "model": "", "physical_size_mm": [0, 0], "modes": [mode],
            "current_mode": mode, "scale": scale, "position": [at.0, at.1], "main": main,
        }))
        .unwrap()
    }

    #[test]
    fn a_side_shelf_stays_off_an_edge_two_displays_share() {
        // The main display on the left, another (2×, so as big in points)
        // right of it.
        let two = [display("DP-1", (0, 0), (1920, 1080), 1.0, true), display("DP-2", (1920, 0), (3840, 2160), 2.0, false)];
        let at = |edge, chosen| displays(&two, edge, chosen).unwrap();
        // Along the right, the main display's edge is shared: the Shelf goes
        // to the other one's, and no strip waits where the pointer can't
        // be pushed.
        assert_eq!(at(Edge::Right, None), ("DP-2".into(), vec![]));
        assert_eq!(at(Edge::Right, Some("DP-1")), ("DP-2".into(), vec![]));
        assert_eq!(at(Edge::Left, None), ("DP-1".into(), vec![]));
        // Along the bottom, both edges are outer: the main one's, and a
        // strip on the other's, which brings the Shelf there.
        assert_eq!(at(Edge::Bottom, None), ("DP-1".into(), vec!["DP-2".into()]));
        assert_eq!(at(Edge::Bottom, Some("DP-2")), ("DP-2".into(), vec!["DP-1".into()]));
        // Stacked, the top display's bottom edge is the other's top.
        let stacked = [display("DP-1", (0, 0), (1920, 1080), 1.0, true), display("DP-2", (0, 1080), (1920, 1080), 1.0, false)];
        assert_eq!(displays(&stacked, Edge::Bottom, None).unwrap(), ("DP-2".into(), vec![]));
        // A built-in screen below the right end of an external one: the
        // external one's bottom edge is open in the
        // middle, so the Shelf stays on it, the main display.
        let under_one_end = [display("HDMI-A-1", (0, 0), (3840, 2160), 1.5, true), display("eDP-1", (2082, 1440), (3024, 1890), 1.75, false)];
        assert_eq!(displays(&under_one_end, Edge::Bottom, None).unwrap(), ("HDMI-A-1".into(), vec!["eDP-1".into()]));
        // Turned a quarter, a display is as wide as it was tall.
        let mut turned = [display("DP-1", (0, 0), (1920, 1080), 1.0, true), display("DP-2", (1080, 0), (1920, 1080), 1.0, false)];
        turned[0].rotation = 90;
        assert_eq!(displays(&turned, Edge::Right, None).unwrap(), ("DP-2".into(), vec![]));
    }

    /// A display switched off in Preferences is still listed, but
    /// app_server refuses a window on it: the Shelf goes on the other one,
    /// with no strip waiting on the dark one.
    #[test]
    fn a_display_switched_off_gets_neither_the_shelf_nor_a_strip() {
        let mut two = [display("HDMI-A-1", (0, 0), (3840, 2160), 1.5, true), display("eDP-1", (2560, 0), (3024, 1890), 2.0, false)];
        two[0].off = true;
        assert_eq!(displays(&two, Edge::Bottom, None).unwrap(), ("eDP-1".into(), vec![]));
        assert_eq!(displays(&two, Edge::Bottom, Some("HDMI-A-1")).unwrap(), ("eDP-1".into(), vec![]));
    }
}
