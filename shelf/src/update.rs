//! Newer Shelf releases, as the person hears of them. Finding, checking and
//! installing them is `olo-app-update`'s, the crate that the Shelf shares
//! with Datebook, Mailroom, Tickbox and Carbon; its SPEC.md says what all
//! five show and when. This is the Shelf's part:
//!
//! - One notification for each release, since the Shelf has no window to
//!   say it in.
//! - Install asks first where nothing tells whether the Olo here is the one
//!   that the release was made for (`Teller::sure`).
//! - Check for Updates… in the Shelf's menu, answered in an alert, and
//!   Install Shelf VERSION there while there is one to install.
//! - `--version`, `--check-update` and `--update` (`command`).
//!
//! All of it runs on a thread of its own, asleep between looks. It wakes
//! each hour at most to see whether it is time: how long it sleeps doesn't
//! count while the computer is suspended, and the crate goes by the clock.
//! Without a network it waits for one.
//!
//! Only a published release looks: `tools/build` is told which it is
//! (`SHELF_RELEASE`), and a Shelf built by hand has none of this.

use std::{
    process::ExitCode,
    sync::{Arc, OnceLock, mpsc},
    time::{Duration, Instant},
};

use olo_app_update::{Answer, App, Fault, Offer, Release, Step, Stop, Updates};
use olo_kit::{
    SharedString, WindowHandle,
    notify::{Note, NoteEvent, NoteId, NoteKind, Notifier},
    widgets::alert::{Alert, open_app_alert},
    words::fill,
};
use olo_sync::Mutex;

use crate::{APP_ID, AppMsg, words};

/// The first look, once the desktop has settled after login.
const FIRST: Duration = Duration::from_secs(2 * 60);
const HOUR: Duration = Duration::from_secs(60 * 60);
/// An answer that takes longer than this is waited for with a notification.
const SOON: Duration = Duration::from_secs(1);

/// The release this was built as, `v2026.12.25-6`: `tools/build` says so
/// when it is published.
const RELEASE: Option<&str> = option_env!("SHELF_RELEASE");

fn app() -> App {
    App {
        name: "Shelf",
        repo: "florisvlasveld/olo-shelf",
        program: "shelf",
        id: APP_ID,
        release: RELEASE.map(str::to_owned),
        state: olo_kit::state_dir().with_file_name("shelf"),
        // (An archive is 9 MB, and what is in it 40.)
        largest: 64 << 20,
        unpacked: 512 << 20,
        standin: "SHELF_UPDATES_FROM",
        clock: olo_app_update::now,
    }
}

/// None for a Shelf that never looks.
fn updates() -> Option<&'static Updates> {
    static UPDATES: OnceLock<Option<Updates>> = OnceLock::new();
    UPDATES.get_or_init(|| Updates::of(app())).as_ref()
}

/// Whether this Shelf can look for updates at all, and its menu offers to.
pub fn possible() -> bool {
    updates().is_some()
}

/// What the program answers by itself, without the Shelf: an update is
/// installed only after it said its version (`--version`).
pub fn command(args: &[String]) -> Option<ExitCode> {
    if args.first().is_some_and(|a| a == "--version") {
        let release = RELEASE.and_then(Release::parse);
        println!("shelf {}", release.map_or("(built from its source)".to_owned(), |r| r.to_string()));
        return Some(ExitCode::SUCCESS);
    }
    olo_app_update::command(app(), args, || None)
}

/// What the updates' thread is asked.
pub enum Ask {
    /// Check for Updates Automatically turned on or off.
    Automatic(bool),
    /// Check for Updates….
    Now,
    /// Install, in the menu and in an alert.
    Install(Release),
    /// Install, by a person who was asked whether their Olo has its release.
    Sure(Release),
    /// What’s New: its page on GitHub.
    Page(Release),
    Note(NoteEvent),
    /// The network came, went or changed.
    Network,
}

/// Starts looking for updates, if `automatic`, where this Shelf can look at
/// all. The app is told while there is one to install (`AppMsg::Offer`).
pub fn start(automatic: bool) -> Option<mpsc::Sender<Ask>> {
    let updates = updates()?;
    let (to, from) = mpsc::channel();
    let stopping = Stopping::default();
    // (Stop is heard here: the thread is busy with what it stops.)
    let (events, stops) = (to.clone(), stopping.clone());
    let itself = Arc::new(OnceLock::<Notifier>::new());
    let shown_by = itself.clone();
    let notes = Notifier::with_events("Shelf", APP_ID, move |e| match (e, shown_by.get()) {
        (NoteEvent::Action { id, key, .. }, Some(notes)) if key == "stop" => stops.stop(id, notes),
        (e, _) => _ = events.send(Ask::Note(e)),
    });
    _ = itself.set(notes.clone());
    let network = to.clone();
    olo_net::on_change(move || _ = network.send(Ask::Network));
    let teller = Teller { updates, app: olo_kit::proxy(), notes, ask: to.clone(), stopping, automatic, offer: None, unsure: None, sure: None, note: None, alert: None, installed: None };
    std::thread::Builder::new().name("shelf-updates".into()).spawn(move || teller.run(&from)).ok()?;
    Some(to)
}

/// What the Stop of a notification stops, until it is over or was stopped.
#[derive(Clone, Default)]
struct Stopping(Arc<Mutex<Option<(NoteId, Stop)>>>);

impl Stopping {
    fn begin(&self, id: NoteId) -> Stop {
        let stop = Stop::default();
        *self.0.lock().unwrap() = Some((id, stop.clone()));
        stop
    }

    /// Shows how far it is, unless it was stopped.
    fn show(&self, notes: &Notifier, note: Note) {
        if let Some((id, _)) = &*self.0.lock().unwrap() {
            notes.show(Some(*id), note);
        }
    }

    /// It is over. False: it was stopped before.
    fn end(&self) -> bool {
        self.0.lock().unwrap().take().is_some()
    }

    /// The person's Stop: its notification goes at once.
    fn stop(&self, id: NoteId, notes: &Notifier) {
        let stopped = self.0.lock().unwrap().take_if(|(at, _)| *at == id);
        if let Some((id, stop)) = stopped {
            notes.close(id);
            stop.stop();
        }
    }
}

/// The notification that tells of a release.
struct Told {
    id: NoteId,
    of: Release,
}

struct Teller {
    updates: &'static Updates,
    app: olo_kit::Proxy,
    notes: Notifier,
    /// To itself, for the buttons of an alert.
    ask: mpsc::Sender<Ask>,
    stopping: Stopping,
    automatic: bool,
    /// The one to install, as the Shelf's menu has it.
    offer: Option<Release>,
    /// The one for a newer Olo than this Shelf's, where nothing tells which
    /// Olo is here.
    unsure: Option<Release>,
    /// The one the person said is for their Olo.
    sure: Option<Release>,
    note: Option<Told>,
    alert: Option<WindowHandle<Alert>>,
    /// The one that is in this one's place, until the Shelf restarts.
    installed: Option<Release>,
}

impl Teller {
    fn run(mut self, from: &mpsc::Receiver<Ask>) {
        let settled = Instant::now() + FIRST;
        // (Found before this start: in the menu at once.)
        if self.automatic {
            match self.updates.offer() {
                Some(Offer::New(r)) => self.offers(Some(r), false),
                Some(Offer::NewerOlo(r)) => self.offers(Some(r), true),
                None => {}
            }
        }
        let mut next = self.automatic.then_some(settled);
        loop {
            let asked = match next {
                Some(at) => from.recv_timeout(at.saturating_duration_since(Instant::now())),
                None => from.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected),
            };
            let look = match asked {
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
                Err(mpsc::RecvTimeoutError::Timeout) => true,
                Ok(Ask::Automatic(on)) => {
                    self.automatic = on;
                    if !on {
                        next = None;
                        self.offers(None, false);
                        self.put_away();
                    }
                    on
                }
                Ok(Ask::Network) => self.automatic && Instant::now() >= settled && self.updates.wait().is_zero(),
                Ok(Ask::Now) => {
                    self.answer();
                    false
                }
                Ok(Ask::Install(r)) => {
                    self.wants(r);
                    false
                }
                Ok(Ask::Sure(r)) => {
                    self.sure = Some(r);
                    self.install(r);
                    false
                }
                Ok(Ask::Page(r)) => {
                    self.page(r);
                    false
                }
                Ok(Ask::Note(NoteEvent::Action { id, key, .. })) => {
                    if let Some(of) = self.note.as_ref().filter(|n| n.id == id).map(|n| n.of) {
                        match key.as_str() {
                            "install" => self.wants(of),
                            "page" => self.page(of),
                            _ => {}
                        }
                    }
                    false
                }
                Ok(Ask::Note(_)) => false,
            };
            if look {
                self.look();
                next = Some(Instant::now() + pause(self.updates.wait()));
            }
        }
    }

    /// Asks GitHub if it is time to, and tells the person of a release they
    /// weren't told of yet.
    fn look(&mut self) {
        if self.installed.is_some() {
            return;
        }
        match self.updates.wake(self.automatic) {
            Some(Offer::New(r)) => self.found(r, false),
            Some(Offer::NewerOlo(r)) => self.found(r, true),
            None => {
                self.offers(None, false);
                self.put_away();
            }
        }
    }

    fn found(&mut self, r: Release, unsure: bool) {
        self.offers(Some(r), unsure);
        if !self.updates.told(r) {
            self.put_away();
            self.note = Some(Told { id: self.notes.show(None, available(r, self.updates.prefix().is_some())), of: r });
            self.updates.tell(r);
        }
    }

    /// The notification that tells of a release goes.
    fn put_away(&mut self) {
        if let Some(n) = self.note.take() {
            self.notes.close(n.id);
        }
    }

    /// What the menu's Install Shelf installs: nothing where this Shelf can't
    /// be replaced. `unsure`: nothing tells whether it is for the Olo here.
    fn offers(&mut self, r: Option<Release>, unsure: bool) {
        self.unsure = r.filter(|_| unsure);
        let r = r.filter(|_| self.updates.prefix().is_some());
        if self.offer != r {
            self.offer = r;
            self.app.send(AppMsg::Offer(r));
        }
    }

    /// Check for Updates…: asks now, and says what there is in an alert.
    fn answer(&mut self) {
        if let Some(r) = self.installed {
            let [said, then] = installed(r);
            return self.say(&format!("{said}\n\n{then}"), "info", vec![Button::Ok]);
        }
        let id = self.notes.new_id();
        let stop = self.stopping.begin(id);
        let (updates, notes, stopping) = (self.updates, &self.notes, &self.stopping);
        let answer = std::thread::scope(|s| {
            let (said, hear) = mpsc::channel();
            s.spawn(move || said.send(updates.ask(&stop)));
            hear.recv_timeout(SOON).or_else(|_| {
                stopping.show(notes, Note::progress(words::of("Asking GitHub…"), 0.0).action("stop", words::of("Stop")).no_close());
                let answer = hear.recv();
                notes.close(id);
                answer
            })
        });
        let (true, Ok(answer)) = (self.stopping.end(), answer) else { return };
        if let Ok(answer) = answer {
            let new = if let Answer::New(r) | Answer::Beyond(r) = answer { Some(r) } else { None };
            self.offers(new, matches!(answer, Answer::Beyond(_)));
            // (The alert says it: no notification does as well.)
            if let Some(r) = new {
                self.put_away();
                self.updates.tell(r);
            }
        }
        if let Some((message, buttons)) = answered(self.updates.own(), &answer, self.offer.is_some()) {
            self.say(&message, if answer.is_ok() { "info" } else { "warning" }, buttons);
        }
    }

    /// An alert, in place of the one before.
    fn say(&mut self, message: &str, icon: &str, buttons: Vec<Button>) {
        if let Some(old) = self.alert.take() {
            old.close();
        }
        let labels: Vec<SharedString> = buttons.iter().map(|b| b.label()).collect();
        let labels: Vec<&str> = labels.iter().map(AsRef::as_ref).collect();
        // (None: closed from its tab, which is no answer.)
        let ask = self.ask.clone();
        self.alert = Some(open_app_alert(&words::of("Shelf"), icon, message, &labels, move |chosen| {
            _ = match chosen.and_then(|b| buttons.get(b)) {
                Some(Button::Install(r)) => ask.send(Ask::Install(*r)),
                Some(Button::Sure(r)) => ask.send(Ask::Sure(*r)),
                Some(Button::Page(r)) => ask.send(Ask::Page(*r)),
                _ => Ok(()),
            };
        }));
    }

    /// The person chose Install.
    fn wants(&mut self, r: Release) {
        if self.unsure == Some(r) && self.sure != Some(r) && self.installed.is_none() {
            let (question, buttons) = sure(r);
            self.say(&question, "warning", buttons);
        } else {
            self.install(r);
        }
    }

    /// Installs `r` and restarts as it, a notification saying how far it is.
    /// If it can't, the Shelf runs on as it was and the menu still offers it.
    fn install(&mut self, r: Release) {
        if self.installed.is_some() {
            return;
        }
        let id = self.note.take().map_or_else(|| self.notes.new_id(), |n| n.id);
        let stop = self.stopping.begin(id);
        let (notes, stopping, mut shown) = (&self.notes, &self.stopping, None);
        let mut tell = |step| {
            // (In steps of 5%: each is a notification sent.)
            let step = if let Step::Getting(percent) = step { Step::Getting(percent / 5 * 5) } else { step };
            if shown != Some(step) {
                shown = Some(step);
                stopping.show(notes, under_way(r, step));
            }
        };
        let ready = self.updates.prepare(r, &stop, &mut tell);
        if !self.stopping.end() {
            return;
        }
        let done = ready.and_then(|ready| ready.place());
        match done {
            Ok(()) => {
                self.installed = Some(r);
                self.offers(None, false);
                if olo_app_update::restarts() {
                    self.notes.close(id);
                    self.notes.sync(Duration::from_secs(2));
                    olo_app_update::restart();
                } else {
                    let [said, then] = installed(r);
                    self.notes.show(Some(id), Note::new(said).body(then));
                }
            }
            Err(Fault::Stopped) => self.notes.close(id),
            Err(e) => {
                self.notes.show(Some(id), failed(r, &e));
                self.note = Some(Told { id, of: r });
            }
        }
    }

    fn page(&self, r: Release) {
        let page = self.updates.page(r);
        if let Err(e) = olo_xdg::open::open(&olo_xdg::open::Target::Url(page.clone())) {
            tracing::warn!("couldn't open {page}: {e}");
        }
    }
}

/// How long the thread sleeps when it is `wait` until the next look: an hour
/// at most, and an hour when that look is due but couldn't be had (no
/// network, whose coming wakes it).
fn pause(wait: Duration) -> Duration {
    if wait.is_zero() { HOUR } else { wait.min(HOUR) }
}

/// A button of an alert.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Button {
    Ok,
    Later,
    Page(Release),
    Install(Release),
    /// Install, in the alert that asks whether it is for the Olo here.
    Sure(Release),
    Cancel,
}

impl Button {
    /// (Olo's own words in English: the alert says them in the person's
    /// language, and knows by “Cancel” what Escape is.)
    fn label(self) -> SharedString {
        match self {
            Button::Ok => words::olos("OK").into(),
            Button::Later => words::olos("Later").into(),
            Button::Page(_) => words::of("What’s New"),
            Button::Install(_) | Button::Sure(_) => words::olos("Install").into(),
            Button::Cancel => words::olos("Cancel").into(),
        }
    }
}

/// What Check for Updates… says to a Shelf that is `own`, and its buttons,
/// the default last. Nothing when the person stopped it.
fn answered(own: Release, answer: &Result<Answer, Fault>, installs: bool) -> Option<(String, Vec<Button>)> {
    use Button::{Install, Later, Page};
    Some(match answer {
        Ok(Answer::New(r) | Answer::Beyond(r)) => (fill(&words::of("Shelf {} is available."), &[r]), if installs { vec![Later, Page(*r), Install(*r)] } else { vec![Later, Page(*r)] }),
        Ok(Answer::Newest) => (fill(&words::of("You have the newest Shelf for your Olo ({})."), &[&own]), vec![Button::Ok]),
        Ok(Answer::NotYet(olo)) => (fill(&words::of("There is no Shelf for Olo {} yet. The one you have was made for Olo {}."), &[olo, &own.olo]), vec![Button::Ok]),
        Err(e) => (fill(&words::of("Shelf couldn’t look for a new version: {}."), &[&reason(e)?]), vec![Button::Ok]),
    })
}

/// What Install asks where nothing tells whether the Olo here has the
/// release that `r` was made for: only the person knows. With another Olo it
/// may not work, so the default is Cancel, and so is Escape.
fn sure(r: Release) -> (String, Vec<Button>) {
    let question = fill(&words::of("Does your Olo include release {}?"), &[&r.olo]);
    let why = fill(&words::of("Shelf {} is made for it. Shelf can’t tell, because your Olo was built from source. Without that release, Shelf may not work properly."), &[&r]);
    (format!("{question}\n\n{why}"), vec![Button::Sure(r), Button::Cancel])
}

/// Why something failed, for a person. The log has the detail.
fn reason(e: &Fault) -> Option<String> {
    let (english, folder) = e.words()?;
    Some(fill(&words::of(english), &[&folder]))
}

/// Where the kit can't restart the Shelf: what happened, and what to do.
fn installed(r: Release) -> [String; 2] {
    [fill(&words::of("Shelf {} is installed."), &[&r]), words::of("Quit Shelf and start it again.").to_string()]
}

fn available(r: Release, installs: bool) -> Note {
    let note = Note::new(fill(&words::of("Shelf {} is available."), &[&r]));
    // (Both always buttons, one above the other: side by side, the second
    // doesn't fit in some languages and is left to the notification's menu.)
    let note = if installs { note.action("install", words::of("Install")).answers() } else { note };
    note.action("page", words::of("What’s New"))
}

fn under_way(r: Release, step: Step) -> Note {
    match step {
        Step::Getting(percent) => Note::progress(fill(&words::of("Getting Shelf {}… {}%"), &[&r, &percent]), f32::from(percent) / 100.0).action("stop", words::of("Stop")).no_close(),
        Step::Installing => Note::progress(fill(&words::of("Installing Shelf {}…"), &[&r]), 1.0),
    }
}

fn failed(r: Release, e: &Fault) -> Note {
    let why = fill(&words::of("Shelf {} couldn’t be installed: {}. Nothing was changed."), &[&r, &reason(e).unwrap_or_default()]);
    Note::new(words::of("Couldn’t update")).body(why).kind(NoteKind::Error).action("install", words::of("Try Again"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str) -> Release {
        Release::parse(tag).unwrap_or_else(|| panic!("{tag} is a release"))
    }

    /// Each answer in the shared words, with an Install only where this
    /// Shelf can be replaced. The default button is the last.
    #[test]
    fn check_for_updates_always_answers() {
        let (own, new, beyond) = (release("v2026.12.25-5"), release("v2026.12.25-6"), release("v2026.12.30-1"));
        let says = |answer, installs| answered(own, &answer, installs).unwrap();
        assert_eq!(says(Ok(Answer::New(new)), true), ("Shelf 2026.12.25-6 is available.".into(), vec![Button::Later, Button::Page(new), Button::Install(new)]));
        assert_eq!(says(Ok(Answer::New(new)), false).1, [Button::Later, Button::Page(new)]);
        assert_eq!(says(Ok(Answer::Newest), true), ("You have the newest Shelf for your Olo (2026.12.25-5).".into(), vec![Button::Ok]));
        assert_eq!(says(Ok(Answer::NotYet(beyond.olo)), true).0, "There is no Shelf for Olo 2026.12.30 yet. The one you have was made for Olo 2026.12.25.");
        assert_eq!(says(Ok(Answer::Beyond(beyond)), true), ("Shelf 2026.12.30-1 is available.".into(), vec![Button::Later, Button::Page(beyond), Button::Install(beyond)]));
        assert_eq!(says(Err(Fault::Network("timed out".into())), true).0, "Shelf couldn’t look for a new version: GitHub couldn’t be reached.");
        assert_eq!(answered(own, &Err(Fault::Stopped), true), None);
    }

    /// Where nothing tells which Olo is here, Install asks. Return is the
    /// last button, and Olo finds Escape's by the English “Cancel”.
    #[test]
    fn a_question_that_only_the_person_can_answer_is_safe_to_dismiss() {
        let beyond = release("v2026.12.30-1");
        let (says, buttons) = sure(beyond);
        let buttons: [Button; 2] = buttons.try_into().unwrap();
        assert_eq!(
            says,
            "Does your Olo include release 2026.12.30?\n\nShelf 2026.12.30-1 is made for it. Shelf can’t tell, because your Olo was built from source. Without that release, Shelf may not work properly."
        );
        assert_eq!(buttons, [Button::Sure(beyond), Button::Cancel]);
        assert_eq!(buttons.map(|b| b.label().to_string()), ["Install", "Cancel"]);
    }

    /// A failure says why without the detail, which is for the log, and can
    /// be tried again. Only a download can be stopped.
    #[test]
    fn notifications_offer_what_can_be_done() {
        let new = release("v2026.12.25-6");
        let keys = |n: &Note| n.actions.iter().map(|(key, _)| key.clone()).collect::<Vec<_>>();
        let note = failed(new, &Fault::CantWrite("/opt/bin".into(), "/opt/bin/.shelf.new: Permission denied".into()));
        assert_eq!(note.body, "Shelf 2026.12.25-6 couldn’t be installed: it couldn’t write to /opt/bin. Nothing was changed.");
        assert_eq!(keys(&note), ["install"]);
        assert_eq!(keys(&available(new, true)), ["install", "page"]);
        assert_eq!(keys(&available(new, false)), ["page"]);
        let note = under_way(new, Step::Getting(40));
        assert_eq!((note.summary.as_str(), keys(&note)), ("Getting Shelf 2026.12.25-6… 40%", vec!["stop".to_owned()]));
        assert_eq!(keys(&under_way(new, Step::Installing)), [""; 0]);
    }

    /// It sleeps an hour at most (a suspended computer's sleep doesn't
    /// count), and never spins while there is no network.
    #[test]
    fn the_thread_sleeps_an_hour_at_most() {
        assert_eq!(pause(Duration::ZERO), HOUR);
        assert_eq!(pause(Duration::from_secs(90)), Duration::from_secs(90));
        assert_eq!(pause(24 * HOUR), HOUR);
    }
}
