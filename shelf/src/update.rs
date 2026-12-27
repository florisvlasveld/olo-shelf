//! Newer Shelf releases: looked for on GitHub, offered to the person and
//! installed when they choose to. Each release is built for one Olo
//! release (`v2026.12.17-2` is the second for Olo v2026.12.17), so what is
//! offered depends on the Olo installed, not on what is newest (`offered`).
//!
//! It runs on a thread of its own (`run`), asleep between looks: 2 minutes
//! after the Shelf starts, then every 6 hours, or every hour while Olo has
//! moved on and no Shelf is out for it yet. Olo upgraded in place restarts
//! app_server, and the kit then starts the Shelf again, so an upgrade is
//! followed by a look without anything watching for one.
//!
//! Only a published release looks: `tools/build` is told which it is
//! (`SHELF_RELEASE`), and a Shelf built by hand knows of none and leaves
//! itself alone. So does one in a folder the person can't write to,
//! which something else keeps up to date.
//!
//! An update is the release's archive for this architecture, checked
//! against its published SHA-256, unpacked, and put in place by its own
//! `install.sh`, as by hand. The kit then restarts the Shelf as the new
//! program (`restart`), as it does Olo's own programs after an upgrade.

use std::{
    fmt,
    path::{Path, PathBuf},
    sync::{OnceLock, atomic::AtomicBool, mpsc},
    time::{Duration, Instant},
};

use olo_kit::notify::{Note, NoteEvent, NoteId, NoteKind, Notifier};
use serde::{Deserialize, Serialize};

use crate::{APP_ID, AppMsg, file, words};

/// The Shelf's repository on GitHub, and Olo's.
const REPO: &str = "florisvlasveld/olo-shelf";
const OLO_REPO: &str = "benmyles/olo";

/// The first look, once the desktop has settled and the network is up.
const FIRST: Duration = Duration::from_secs(2 * 60);
const EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// While no Shelf is out for the Olo installed.
const WAITING: Duration = Duration::from_secs(60 * 60);
/// After GitHub couldn't be asked.
const AGAIN: Duration = Duration::from_secs(30 * 60);

/// An Olo release: its date, and which of that day's it is (0 for the
/// first, whose tag has no number: `v2026.12.16`, then `v2026.12.16.2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Olo {
    date: [u16; 3],
    nth: u16,
}

impl Olo {
    /// From its tag, exactly as Olo writes it.
    fn parse(tag: &str) -> Option<Olo> {
        let parts: Vec<u16> = tag.strip_prefix('v')?.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
        let (date, nth) = match parts[..] {
            [y, m, d] => ([y, m, d], 0),
            [y, m, d, nth] => ([y, m, d], nth),
            _ => return None,
        };
        let olo = Olo { date, nth };
        (format!("v{olo}") == tag).then_some(olo)
    }
}

/// As the person reads it: `2026.12.16.2`.
impl fmt::Display for Olo {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let [y, m, d] = self.date;
        write!(f, "{y:04}.{m:02}.{d:02}")?;
        if self.nth > 0 { write!(f, ".{}", self.nth) } else { Ok(()) }
    }
}

/// A Shelf release: the Olo release it is built for, and which of the
/// Shelf's for that one it is, from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Release {
    olo: Olo,
    n: u32,
}

impl Release {
    /// From its tag, exactly as the release workflow writes it: a tag
    /// goes into addresses and file names, so nothing else passes.
    fn parse(tag: &str) -> Option<Release> {
        let (olo, n) = tag.rsplit_once('-')?;
        let release = Release { olo: Olo::parse(olo)?, n: n.parse().ok().filter(|n| *n > 0)? };
        (release.to_string() == tag).then_some(release)
    }

    /// Its archive for this computer, as `tools/package` names it.
    fn archive(self) -> String {
        format!("shelf-{}-{}-{}.tar.zst", self.olo, self.n, std::env::consts::ARCH)
    }
}

/// Its tag.
impl fmt::Display for Release {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "v{}-{}", self.olo, self.n)
    }
}

/// What the person is told of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Offer {
    /// One that suits the Olo installed, to install from here.
    Install(Release),
    /// One for a newer Olo release than this Shelf's, where the Olo
    /// installed doesn't say which release it is (built from source): the
    /// person knows whether it suits theirs.
    Mention(Release),
}

impl Offer {
    fn release(self) -> Release {
        match self {
            Offer::Install(r) | Offer::Mention(r) => r,
        }
    }
}

/// What to offer a Shelf that is release `own`, beside the Olo release
/// `olo` (None: it doesn't say), out of the releases `listed`. Beside an
/// Olo release, the newest Shelf for exactly that one: after Olo went
/// back to an older release, that is an older Shelf. Beside another Olo,
/// a fix to this same Shelf before word of one for a newer Olo.
fn offered(own: Release, olo: Option<Olo>, listed: &[Release]) -> Option<Offer> {
    let newest_for = |olo: Olo| listed.iter().copied().filter(|r| r.olo == olo).max();
    match olo {
        Some(olo) => newest_for(olo).filter(|r| r.olo != own.olo || r.n > own.n).map(Offer::Install),
        None => {
            let fix = newest_for(own.olo).filter(|r| r.n > own.n).map(Offer::Install);
            fix.or_else(|| listed.iter().copied().filter(|r| r.olo > own.olo).max().map(Offer::Mention))
        }
    }
}

/// The releases in GitHub's list of them that have an archive and its
/// checksum for this architecture.
fn releases_in(list: &serde_json::Value) -> Vec<Release> {
    let published = list.as_array().into_iter().flatten().filter(|r| r["draft"] != true && r["prerelease"] != true);
    published
        .filter_map(|r| {
            let release = Release::parse(r["tag_name"].as_str()?)?;
            let has = |name: &str| r["assets"].as_array().into_iter().flatten().any(|a| a["name"] == name);
            let archive = release.archive();
            (has(&archive) && has(&format!("{archive}.sha256"))).then_some(release)
        })
        .collect()
}

/// The Olo release installed, from what its installer recorded: None for
/// one built from source, from a fork's release, or from before Olo
/// recorded it (v2026.12.17). Reads a file.
fn installed_olo() -> Option<Olo> {
    let session = olo_xdg::find_program("olo-session")?;
    let record = session.parent()?.parent()?.join("share/olo/release.json");
    olo_in(&std::fs::read(record).ok()?)
}

fn olo_in(record: &[u8]) -> Option<Olo> {
    let record: serde_json::Value = serde_json::from_slice(record).ok()?;
    if record["repo"].as_str().is_some_and(|r| !r.eq_ignore_ascii_case(OLO_REPO)) {
        return None;
    }
    Olo::parse(record["tag"].as_str()?)
}

/// This Shelf, where it can be updated: the release it is, and the prefix
/// it is installed in (`~/.local`).
#[derive(Debug)]
struct Here {
    own: Release,
    prefix: PathBuf,
}

/// Looked at once, as the Shelf starts: after an update has replaced the
/// program, its path says it is deleted.
fn here() -> Option<&'static Here> {
    static HERE: OnceLock<Option<Here>> = OnceLock::new();
    HERE.get_or_init(|| {
        let own = Release::parse(option_env!("SHELF_RELEASE")?)?;
        let program = std::env::current_exe().ok()?;
        let bin = program.parent()?;
        if program.file_name()? != "shelf" || bin.file_name()? != "bin" || !writable(bin) {
            return None;
        }
        Some(Here { own, prefix: bin.parent()?.to_owned() })
    })
    .as_ref()
}

fn writable(dir: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt as _;
    let Ok(dir) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else { return false };
    // SAFETY: access(2) reads the string, which outlives the call.
    unsafe { libc::access(dir.as_ptr(), libc::W_OK) == 0 }
}

/// Whether this Shelf can look for updates at all, and its menu offers to.
pub fn possible() -> bool {
    here().is_some()
}

/// What the person has been told, kept between runs
/// (`~/.local/state/shelf/updates.json`): each release is told of once,
/// and one they skipped isn't offered again.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Told {
    told: Option<String>,
    skipped: Option<String>,
}

impl Told {
    fn path() -> PathBuf {
        olo_kit::state_dir().with_file_name("shelf").join("updates.json")
    }

    fn load() -> Told {
        std::fs::read(Self::path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    fn save(&self) {
        let written = serde_json::to_vec_pretty(self).map_err(std::io::Error::other).and_then(|b| file::replace_file(&Self::path(), &b));
        if let Err(e) = written {
            tracing::warn!("couldn't keep which updates were told of in {}: {e}", Self::path().display());
        }
    }
}

/// Where releases are listed and downloaded from.
struct Source {
    api: String,
    files: String,
    first: Duration,
}

impl Source {
    /// GitHub. A debug build can be pointed at a server standing in for it
    /// (`SHELF_UPDATES_FROM=http://127.0.0.1:PORT`, `tools/update-check`).
    fn new() -> Source {
        #[cfg(debug_assertions)]
        if let Ok(at) = std::env::var("SHELF_UPDATES_FROM") {
            return Source::at(&at);
        }
        Source { api: format!("https://api.github.com/repos/{REPO}"), files: format!("https://github.com/{REPO}/releases/download"), first: FIRST }
    }

    #[cfg(any(debug_assertions, test))]
    fn at(server: &str) -> Source {
        Source { api: server.to_owned(), files: format!("{server}/download"), first: Duration::from_secs(1) }
    }

    fn list(&self) -> Result<Vec<Release>, String> {
        // (A page of 30 is several weeks of Olo's releases.)
        let list = get(&format!("{}/releases?per_page=30", self.api))?.read_json().map_err(|e| format!("GitHub's answer couldn't be read: {e}"))?;
        Ok(releases_in(&list))
    }

    /// Downloads `release` into `cache`, checks it, unpacks it there and
    /// has its `install.sh` put it in `prefix`. `tell` hears how much of
    /// the download is in, from 0 to 1.
    fn install(&self, release: Release, prefix: &Path, cache: &Path, tell: &mut dyn FnMut(f32)) -> Result<(), String> {
        let archive = release.archive();
        let url = format!("{}/{release}/{archive}", self.files);
        let sums = get(&format!("{url}.sha256"))?.read_to_string().map_err(|e| format!("the checksum couldn't be read: {e}"))?;
        let want = olo_release::sums_of(&sums).into_iter().find(|(hash, name)| *name == archive && hash.len() == 64).map(|(hash, _)| hash);
        let want = want.ok_or_else(|| format!("{archive}.sha256 has no checksum for it"))?;
        let archive = olo_release::fetch_file(&archive, &url, &want, cache, &AtomicBool::new(false), &mut |got, total| {
            if total > 0 {
                tell(got as f32 / total as f32);
            }
        })?;
        let unpacked = unpack(&archive, &cache.join("unpacked")).map_err(|e| format!("the archive couldn't be unpacked: {e}"))?;
        let built_for = std::fs::read_to_string(unpacked.join("BUILT-FOR")).unwrap_or_default();
        if built_for.split_whitespace().nth(1) != Some(&format!("v{}", release.olo)) {
            return Err(format!("the archive isn't for Olo {}", release.olo));
        }
        let run = std::process::Command::new("sh").arg(unpacked.join("install.sh")).arg(prefix).stdin(std::process::Stdio::null()).output();
        let run = run.map_err(|e| format!("install.sh couldn't be run: {e}"))?;
        if !run.status.success() {
            return Err(format!("install.sh failed: {}", String::from_utf8_lossy(&run.stderr).trim()));
        }
        Ok(())
    }
}

/// `url`'s body, asked for again on the new network if this one changes.
fn get(url: &str) -> Result<ureq::Body, String> {
    olo_pqc::tls::install_default();
    let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    let agent: ureq::Agent = ureq::Agent::config_builder().tls_config(tls).user_agent("Shelf for Olo").timeout_global(Some(Duration::from_secs(60))).build().into();
    let answer = olo_net::http::request(url, Duration::from_secs(30), None, || agent.get(url).call());
    answer.map(|a| a.into_body()).map_err(|e| match e {
        ureq::Error::StatusCode(code) => format!("GitHub answered {code} for {url}"),
        e => format!("GitHub couldn't be reached: {e}"),
    })
}

/// Unpacks a release's archive into the folder `into`, made empty first:
/// the folder `shelf` in it. Refuses an archive with anything outside it.
fn unpack(archive: &Path, into: &Path) -> std::io::Result<PathBuf> {
    use std::path::Component;
    match std::fs::remove_dir_all(into) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => std::fs::create_dir_all(into)?,
    }
    let mut tar = tar::Archive::new(zstd::stream::read::Decoder::new(std::fs::File::open(archive)?)?);
    for entry in tar.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.into_owned();
        if !path.starts_with("shelf") || !path.components().all(|c| matches!(c, Component::Normal(_))) || !entry.unpack_in(into)? {
            return Err(std::io::Error::other(format!("it has {} in it", path.display())));
        }
    }
    Ok(into.join("shelf"))
}

/// Has the kit start the Shelf again as the program now in its place, as
/// olo-session asks Olo's own after an upgrade: SIGURG, on which the kit
/// looks whether its program was replaced (`olo_kit`'s upgrade.rs).
/// Outside a session of Olo's the kit doesn't listen, and the new Shelf
/// runs from the next start.
fn restart() {
    // SAFETY: a signal to this process, ignored unless the kit handles it.
    unsafe { libc::kill(libc::getpid(), libc::SIGURG) };
}

/// What the updates' thread is asked.
pub enum Ask {
    /// Check for Updates Automatically turned on or off.
    On(bool),
    /// Install what is offered (Update Shelf, in the Shelf's menu).
    Install,
    Note(NoteEvent),
}

/// Starts looking for updates, if `on`, where this Shelf can be updated.
/// The app is told (`AppMsg::Offer`) while there is one to install.
pub fn start(on: bool) -> Option<mpsc::Sender<Ask>> {
    let here = here()?;
    let (to, from) = mpsc::channel();
    let events = to.clone();
    let notes = Notifier::with_events("Shelf", APP_ID, move |e| {
        let _ = events.send(Ask::Note(e));
    });
    let updates = Updates { here, source: Source::new(), app: olo_kit::proxy(), notes, note: None, offer: None };
    std::thread::Builder::new().name("shelf-updates".into()).spawn(move || updates.run(on, &from)).ok()?;
    Some(to)
}

struct Updates {
    here: &'static Here,
    source: Source,
    app: olo_kit::Proxy,
    notes: Notifier,
    /// The notification that told of `offer`, while it can be answered.
    note: Option<NoteId>,
    offer: Option<Offer>,
}

impl Updates {
    fn run(mut self, on: bool, from: &mpsc::Receiver<Ask>) {
        let mut next = on.then(|| Instant::now() + self.source.first);
        loop {
            let asked = match next {
                Some(at) => from.recv_timeout(at.saturating_duration_since(Instant::now())),
                None => from.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected),
            };
            match asked {
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
                Err(mpsc::RecvTimeoutError::Timeout) => next = Some(Instant::now() + self.look()),
                Ok(Ask::On(true)) => next = Some(Instant::now()),
                Ok(Ask::On(false)) => {
                    next = None;
                    self.withdraw();
                }
                Ok(Ask::Install) => self.install(),
                Ok(Ask::Note(NoteEvent::Action { id, key, .. })) if Some(id) == self.note => match key.as_str() {
                    "update" => self.install(),
                    "skip" => {
                        Told { skipped: self.offer.map(|o| o.release().to_string()), ..Told::load() }.save();
                        self.withdraw();
                    }
                    "show" => self.show_release(),
                    _ => {}
                },
                Ok(Ask::Note(_)) => {}
            }
        }
    }

    /// Looks for an update, and tells the person of a new one. How long
    /// until the next look.
    fn look(&mut self) -> Duration {
        let listed = match self.source.list() {
            Ok(l) => l,
            Err(e) => {
                tracing::info!("couldn't look for a newer Shelf: {e}");
                return AGAIN;
            }
        };
        let olo = installed_olo();
        let told = Told::load();
        let found = offered(self.here.own, olo, &listed);
        let next = if found.is_none() && olo.is_some_and(|o| o != self.here.own.olo) { WAITING } else { EVERY };
        let offer = found.filter(|o| told.skipped != Some(o.release().to_string()));
        if offer == self.offer {
            return next;
        }
        self.withdraw();
        let Some(offer) = offer else { return next };
        self.offer = Some(offer);
        self.app.send(AppMsg::Offer(matches!(offer, Offer::Install(_))));
        let tag = offer.release().to_string();
        if told.told.as_ref() != Some(&tag) {
            self.note = Some(self.notes.show(None, note(offer)));
            Told { told: Some(tag), ..told }.save();
        }
        next
    }

    /// Nothing is offered any more: its notification and the menu's
    /// Update Shelf go.
    fn withdraw(&mut self) {
        if let Some(id) = self.note.take() {
            self.notes.close(id);
        }
        if self.offer.take().is_some() {
            self.app.send(AppMsg::Offer(false));
        }
    }

    /// Installs the release offered and restarts as it, a notification
    /// saying how far it is. If it can't, the Shelf runs on as it was, the
    /// menu still offers it, and the log says why.
    fn install(&mut self) {
        let Some(Offer::Install(release)) = self.offer else { return };
        let id = self.notes.show(self.note.take(), Note::progress(words::of("Updating…"), 0.0));
        let (notes, mut shown) = (self.notes.clone(), 0);
        let mut tell = |done: f32| {
            // (In steps of 5%: a notification an update, not one a read.)
            let step = (done * 20.0) as u32;
            if step > shown {
                shown = step;
                notes.show(Some(id), Note::progress(words::of("Updating…"), done));
            }
        };
        let cache = olo_xdg::cache_dir().with_file_name("shelf").join("update");
        let installed = self.source.install(release, &self.here.prefix, &cache, &mut tell);
        let _ = std::fs::remove_dir_all(&cache);
        match installed {
            Ok(()) => {
                tracing::info!("installed Shelf {release} in {}: restarting as it", self.here.prefix.display());
                self.note = Some(id);
                self.withdraw();
                self.notes.sync(Duration::from_secs(2));
                restart();
            }
            Err(e) => {
                tracing::warn!("couldn't install Shelf {release}: {e}");
                let body = words::of("The Shelf keeps running. To try again, choose Update Shelf in its menu.");
                self.notes.show(Some(id), Note::new(words::of("Couldn’t update")).body(body).kind(NoteKind::Error));
            }
        }
    }

    fn show_release(&self) {
        let Some(offer) = self.offer else { return };
        let page = format!("https://github.com/{REPO}/releases/tag/{}", offer.release());
        if let Err(e) = olo_xdg::open::open(&olo_xdg::open::Target::Url(page.clone())) {
            tracing::warn!("couldn't open {page}: {e}");
        }
    }
}

/// The notification that tells of `offer`.
fn note(offer: Offer) -> Note {
    let title = olo_kit::words::fill(&words::of("A new Shelf for Olo {} is available"), &[&offer.release().olo]);
    match offer {
        // (Short labels: with a longer one, only the first gets a button and
        // the other is left to the notification's menu.)
        Offer::Install(_) => Note::new(title).body(words::of("The Shelf restarts once it’s installed.")).action("update", words::of("Update")).action("skip", words::of("Skip")),
        Offer::Mention(_) => {
            Note::new(title).body(words::of("This Olo wasn’t installed from a release. Check that this Shelf suits it before you install it.")).action("show", words::of("Show Release"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str) -> Release {
        Release::parse(tag).unwrap_or_else(|| panic!("{tag} is a release"))
    }

    fn olo(tag: &str) -> Option<Olo> {
        Some(Olo::parse(tag).unwrap_or_else(|| panic!("{tag} is an Olo release")))
    }

    /// Tags go into addresses and file names, so only the form the release
    /// workflow writes is one, and it comes back as it was.
    #[test]
    fn only_a_tag_as_released_is_read() {
        for tag in ["v2026.12.17-1", "v2026.12.16.2-12"] {
            assert_eq!(release(tag).to_string(), tag);
        }
        for tag in ["2026.12.17-1", "v2026.12.17", "v2026.12.17-0", "v2026.12.17-01", "v2026.12.17-1/..", "v2026.12.7-1", "v2026.12.17.0-1", "v2026.12-1", "v2026.12.17-+1", ""] {
            assert_eq!(Release::parse(tag), None, "{tag}");
        }
    }

    /// Beside an Olo release, only a Shelf built for exactly that one is
    /// offered: a newer Shelf for a newer Olo may not work with it, and
    /// until the Shelf for an upgraded Olo is out there is nothing to say.
    #[test]
    fn a_shelf_is_offered_for_the_olo_installed() {
        let own = release("v2026.12.16.2-1");
        let listed = ["v2026.12.17-2", "v2026.12.17-1", "v2026.12.16.2-10", "v2026.12.16.2-2", "v2026.12.16.2-1", "v2026.12.16-3"].map(release);
        let offer = |olo: &str| offered(own, Olo::parse(olo), &listed);
        // (The tenth is newer than the second.)
        assert_eq!(offer("v2026.12.16.2"), Some(Offer::Install(release("v2026.12.16.2-10"))));
        assert_eq!(offer("v2026.12.17"), Some(Offer::Install(release("v2026.12.17-2"))));
        assert_eq!(offer("v2026.12.20"), None);
        assert_eq!(offer("v2026.12.16"), Some(Offer::Install(release("v2026.12.16-3"))));
        assert_eq!(offered(release("v2026.12.17-2"), olo("v2026.12.17"), &listed), None);
    }

    /// An Olo that doesn't say which release it is gets fixes to the same
    /// Shelf, and only word of one for a newer Olo.
    #[test]
    fn beside_an_olo_from_source_a_newer_olos_shelf_is_only_mentioned() {
        let listed = ["v2026.12.20-1", "v2026.12.17-2", "v2026.12.17-1"].map(release);
        assert_eq!(offered(release("v2026.12.17-1"), None, &listed), Some(Offer::Install(release("v2026.12.17-2"))));
        assert_eq!(offered(release("v2026.12.17-2"), None, &listed), Some(Offer::Mention(release("v2026.12.20-1"))));
        assert_eq!(offered(release("v2026.12.20-1"), None, &listed), None);
    }

    /// Olo's record of what is installed, as its installer and its build
    /// tree's write it. A fork's tag can be the same as an Olo release's.
    #[test]
    fn the_olo_installed_is_read_from_its_record() {
        assert_eq!(olo_in(br#"{"recorded":true,"version":"2026.12.25-d361e8ec","tag":"v2026.12.25","repo":"benmyles/olo"}"#), olo("v2026.12.25"));
        assert_eq!(olo_in(br#"{"recorded":true,"version":"2026.12.25-d361e8ec","tag":"v2026.12.25","repo":"studio/olo"}"#), None);
        assert_eq!(olo_in(br#"{"recorded":true,"folder":"/home/ann/olo/target/release"}"#), None);
        assert_eq!(olo_in(br#"{"recorded":true,"version":"2026.12.25-d361e8ec","tag":null,"repo":null}"#), None);
    }

    /// A release counts once its archive for this computer and the
    /// archive's checksum are both there.
    #[test]
    fn a_release_without_this_computers_archive_is_passed_over() {
        let whole = release("v2026.12.17-1").archive();
        let list = serde_json::json!([
            { "tag_name": "v2026.12.20-1", "assets": [{ "name": "shelf-2026.12.20-1-riscv64.tar.zst" }, { "name": "shelf-2026.12.20-1-riscv64.tar.zst.sha256" }] },
            { "tag_name": "v2026.12.17-3", "assets": [{ "name": release("v2026.12.17-3").archive() }] },
            { "tag_name": "v2026.12.17-2", "draft": true, "assets": [{ "name": release("v2026.12.17-2").archive() }, { "name": format!("{}.sha256", release("v2026.12.17-2").archive()) }] },
            { "tag_name": "v2026.12.17-1", "draft": false, "prerelease": false, "assets": [{ "name": whole }, { "name": format!("{whole}.sha256") }] },
            { "tag_name": "nightly", "assets": [] },
        ]);
        assert_eq!(releases_in(&list), [release("v2026.12.17-1")]);
    }

    /// A release's archive as `tools/package` packs one, its program
    /// `program` and an `install.sh` that copies it.
    fn packed(built_for: &str, program: &str) -> Vec<u8> {
        let mut tar = tar::Builder::new(zstd::stream::write::Encoder::new(Vec::new(), 1).unwrap());
        let install = "set -eu\nmkdir -p \"$1/bin\"\ncp \"$(dirname \"$0\")/bin/shelf\" \"$1/bin/shelf\"\n";
        for (path, text) in [("shelf/bin/shelf", program), ("shelf/install.sh", install), ("shelf/BUILT-FOR", built_for)] {
            let mut head = tar::Header::new_gnu();
            head.set_size(text.len() as u64);
            head.set_mode(0o755);
            tar.append_data(&mut head, path, text.as_bytes()).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap()
    }

    /// A server with `files`, by path, for as long as the test runs.
    fn serve(files: Vec<(String, Vec<u8>)>) -> String {
        use std::io::{BufRead as _, BufReader, Write as _};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let lines: Vec<String> = BufReader::new(&stream).lines().map_while(Result::ok).take_while(|l| !l.is_empty()).collect();
                let path = lines.first().and_then(|l| l.split(' ').nth(1)).unwrap_or_default();
                let (status, body) = files.iter().find(|(p, _)| p == path).map_or(("404 Not Found", &[][..]), |(_, b)| ("200 OK", &b[..]));
                let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = stream.write_all(body);
            }
        });
        at
    }

    fn sum(bytes: &[u8], folder: &Path) -> String {
        let file = folder.join("summed");
        std::fs::write(&file, bytes).unwrap();
        olo_release::sha256_of(&file).unwrap()
    }

    /// The archive is installed only when it is what was published, for
    /// the Olo release its tag names: a damaged download, or one for
    /// another Olo, leaves the Shelf installed as it was.
    #[test]
    fn a_release_is_installed_once_it_is_checked() {
        let root = crate::test_dir::new("shelf-update");
        let (prefix, cache) = (root.path().join("prefix"), root.path().join("cache"));
        std::fs::create_dir_all(prefix.join("bin")).unwrap();
        std::fs::write(prefix.join("bin/shelf"), "old").unwrap();
        let good = packed("Olo v2026.12.17 9e507699f\n", "new");
        let files = |tag: &str, archive: &[u8], hash: &str| {
            let name = release(tag).archive();
            [(format!("/download/{tag}/{name}"), archive.to_vec()), (format!("/download/{tag}/{name}.sha256"), format!("{hash}  {name}\n").into_bytes())]
        };
        let damaged = files("v2026.12.17-2", &good, &"0".repeat(64));
        let another = files("v2026.12.20-1", &good, &sum(&good, root.path()));
        let sound = files("v2026.12.17-3", &good, &sum(&good, root.path()));
        let source = Source::at(&serve([damaged, another, sound].into_iter().flatten().collect()));
        let program = || std::fs::read_to_string(prefix.join("bin/shelf")).unwrap();

        let refused = source.install(release("v2026.12.17-2"), &prefix, &cache, &mut |_| {});
        assert!(refused.is_err(), "installed an archive that isn't what its checksum says");
        assert_eq!(program(), "old");
        let refused = source.install(release("v2026.12.20-1"), &prefix, &cache, &mut |_| {});
        assert_eq!(refused, Err("the archive isn't for Olo 2026.12.20".to_owned()));
        assert_eq!(program(), "old");

        let mut done = 0.0;
        source.install(release("v2026.12.17-3"), &prefix, &cache, &mut |d| done = d).unwrap();
        assert_eq!(program(), "new");
        assert_eq!(done, 1.0);
    }

    /// Nothing in an archive is written outside the folder it is unpacked
    /// in.
    #[test]
    fn an_archive_that_reaches_outside_its_folder_is_refused() {
        let root = crate::test_dir::new("shelf-unpack");
        let archive = root.path().join("bad.tar.zst");
        let mut tar = tar::Builder::new(zstd::stream::write::Encoder::new(Vec::new(), 1).unwrap());
        let mut head = tar::Header::new_gnu();
        // (Written straight into the header: the builder refuses the path.)
        head.as_old_mut().name[..19].copy_from_slice(b"shelf/../../outside");
        head.set_size(3);
        head.set_mode(0o644);
        head.set_cksum();
        tar.append(&head, &b"bad"[..]).unwrap();
        std::fs::write(&archive, tar.into_inner().unwrap().finish().unwrap()).unwrap();
        assert!(unpack(&archive, &root.path().join("a/b")).is_err());
        assert!(!root.path().join("outside").exists() && !root.path().join("a/outside").exists());
    }
}
