//! What the Shelf keeps on disk: `~/.config/shelf/shelf.json` (the apps
//! and folders it keeps, in order, and its settings), and its login item
//! (`~/.config/autostart/shelf.desktop`), which Olo's session starts as
//! it starts any other. The login item is there while the Shelf is shown
//! and gone while it is off: there is no setting of its own. Both are
//! the Shelf's own, in no folder of Olo's: the Shelf isn't one of Olo's
//! programs.

use std::path::{Path, PathBuf};

use olo_kit::SharedString;
use serde::{Deserialize, Serialize};

use crate::{apps::Item, words};

/// The screen's edge the Shelf is along.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Edge {
    Left,
    #[default]
    Bottom,
    Right,
}

impl Edge {
    pub const ALL: [Edge; 3] = [Edge::Left, Edge::Bottom, Edge::Right];

    /// Its menu item's command.
    pub fn command(self) -> &'static str {
        match self {
            Edge::Left => "edge:left",
            Edge::Bottom => "edge:bottom",
            Edge::Right => "edge:right",
        }
    }

    /// Its menu item's words, in the person's language.
    pub fn words(self) -> SharedString {
        match self {
            Edge::Left => words::of("Left"),
            Edge::Bottom => words::of("Bottom"),
            Edge::Right => words::of("Right"),
        }
    }

    /// A surface's anchors along this edge, as long as the display (top,
    /// bottom, left, right).
    pub fn anchor(self) -> (bool, bool, bool, bool) {
        match self {
            Edge::Left => (true, true, true, false),
            Edge::Bottom => (false, true, true, true),
            Edge::Right => (true, true, false, true),
        }
    }

    /// Along the left or the right edge, not the bottom.
    pub fn side(self) -> bool {
        self != Edge::Bottom
    }
}

/// How fast the Shelf slides away and back, and its icons ease back to
/// their size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Speed {
    /// At once.
    Off,
    #[default]
    Fast,
    Normal,
    Slow,
}

impl Speed {
    pub const ALL: [Speed; 4] = [Speed::Off, Speed::Fast, Speed::Normal, Speed::Slow];

    /// How long a slide or an ease takes.
    pub fn duration(self) -> std::time::Duration {
        std::time::Duration::from_millis(match self {
            Speed::Off => 0,
            Speed::Fast => 120,
            Speed::Normal => 220,
            Speed::Slow => 400,
        })
    }

    /// Its menu item's command.
    pub fn command(self) -> &'static str {
        match self {
            Speed::Off => "speed:off",
            Speed::Fast => "speed:fast",
            Speed::Normal => "speed:normal",
            Speed::Slow => "speed:slow",
        }
    }

    /// Its menu item's words, in the person's language.
    pub fn words(self) -> SharedString {
        match self {
            Speed::Off => words::of("Off"),
            Speed::Fast => words::of("Fast"),
            Speed::Normal => words::of("Normal"),
            Speed::Slow => words::of("Slow"),
        }
    }
}

/// How much the icons grow under the pointer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Magnification {
    Off,
    Small,
    #[default]
    Medium,
    Large,
}

impl Magnification {
    pub const ALL: [Magnification; 4] = [Magnification::Off, Magnification::Small, Magnification::Medium, Magnification::Large];

    /// The size an icon `size` points across grows to: a third bigger
    /// (Small), two thirds (Medium: 48 to 80) or four thirds (Large: 48
    /// to 112), on even points (whole device pixels at 1×, 1.5× and 2×)
    /// and at most 128. None when off.
    pub fn of(self, size: f32) -> Option<f32> {
        let thirds = match self {
            Magnification::Off => return None,
            Magnification::Small => 4.0,
            Magnification::Medium => 5.0,
            Magnification::Large => 7.0,
        };
        Some(((size * thirds / 6.0).round() * 2.0).min(128.0))
    }

    /// Its menu item's command.
    pub fn command(self) -> &'static str {
        match self {
            Magnification::Off => "magnify:off",
            Magnification::Small => "magnify:small",
            Magnification::Medium => "magnify:medium",
            Magnification::Large => "magnify:large",
        }
    }

    /// Its menu item's words, in the person's language.
    pub fn words(self) -> SharedString {
        match self {
            Magnification::Off => words::of("Off"),
            Magnification::Small => words::of("Small"),
            Magnification::Medium => words::of("Medium"),
            Magnification::Large => words::of("Large"),
        }
    }
}

/// The icon sizes the Shelf's menu offers: their words, in the person's
/// language, and their points.
pub fn sizes() -> [(SharedString, u32); 3] {
    [(words::of("Small"), 32), (words::of("Medium"), 48), (words::of("Large"), 64)]
}

/// `shelf.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShelfFile {
    /// The Shelf is on, and starts at login. Off, it quits and no longer
    /// starts at login. A file written before the Shelf first started has
    /// it off.
    pub shown: bool,
    /// The apps kept, left to right (top to bottom on a side).
    pub kept: Vec<Item>,
    /// The folders kept, after the apps and before the Trash.
    pub folders: Vec<PathBuf>,
    /// The screen's edge it is along.
    pub edge: Edge,
    /// The icons' size, in points (32 to 64).
    pub size: u32,
    /// How much icons grow under the pointer.
    pub magnification: Magnification,
    /// The Shelf slides away while the pointer isn't on it, and leaves
    /// windows the whole screen.
    pub autohide: bool,
    /// How fast it slides and eases.
    pub speed: Speed,
    /// How long after the pointer leaves it the Shelf hides.
    pub hide_after_ms: u32,
    /// Other programs' icons stand at the angle Olo's own stand at
    /// (`tilted`). Off unless the person turns it on.
    pub tilt_icons: bool,
    /// The Shelf looks for newer releases of itself and tells the person
    /// (`update`).
    pub check_updates: bool,
}

impl Default for ShelfFile {
    fn default() -> Self {
        ShelfFile { shown: false, kept: Vec::new(), folders: Vec::new(), edge: Edge::Bottom, size: 48, magnification: Magnification::Medium, autohide: false, speed: Speed::Fast, hide_after_ms: 250, tilt_icons: false, check_updates: true }
    }
}

impl ShelfFile {
    /// The icons' size, held to what the Shelf can draw.
    pub fn size(&self) -> f32 {
        self.size.clamp(32, 64) as f32
    }

    /// The size icons grow to, if they do.
    pub fn magnified(&self) -> Option<f32> {
        self.magnification.of(self.size()).filter(|m| *m > self.size())
    }

    pub fn hide_after(&self) -> std::time::Duration {
        std::time::Duration::from_millis(u64::from(self.hide_after_ms.min(5000)))
    }
}

pub fn path() -> PathBuf {
    config_home().join("shelf").join("shelf.json")
}

/// The Shelf was built into a fork of Olo until it became a program of
/// its own, with its file in Olo's folder (`~/.config/olo/shelf.json`)
/// and the login item `olo-shelf.desktop`. Moves the file to the Shelf's
/// own folder (unless the Shelf has a file there already) and takes the
/// old login item away: the Shelf writes its own as its file says
/// (`set_login`). Run before the file is read.
pub fn move_from_olo() -> std::io::Result<()> {
    move_from_olo_in(&olo_xdg::config_dir().join("shelf.json"), &path(), &autostart_dir())
}

fn move_from_olo_in(old: &Path, new: &Path, autostart: &Path) -> std::io::Result<()> {
    if old.is_file() && !new.exists() {
        if let Some(dir) = new.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::rename(old, new)?;
    }
    match std::fs::remove_file(autostart.join("olo-shelf.desktop")) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// What `shelf.json` says: None if there is none yet (the Shelf's first
/// start). A file that can't be read as one is left as it is, and the
/// Shelf starts from the defaults. Reads a file: on a worker.
pub fn load() -> Option<ShelfFile> {
    let text = std::fs::read_to_string(path()).ok()?;
    match serde_json::from_str(&text) {
        Ok(f) => Some(f),
        Err(e) => {
            tracing::warn!("{} isn't the Shelf's file ({e}); starting from the defaults", path().display());
            Some(ShelfFile::default())
        }
    }
}

/// Writes `file` whole, in place of what was there. On a worker.
pub fn save(file: &ShelfFile) -> std::io::Result<()> {
    let text = serde_json::to_string_pretty(file).map_err(std::io::Error::other)? + "\n";
    replace_file(&path(), text.as_bytes())
}

/// Writes `bytes` to `path` in place of what was there, making its folder
/// if need be. They go into a new file beside it first, named for this
/// process and this write and never opened through a link left at that
/// name, which is then renamed over `path`: a reader sees the old file or
/// the new one whole, and two threads writing at once don't mix their
/// bytes. Writes to disk: on a worker.
pub fn replace_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    static WRITES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut name = path.file_name().ok_or_else(|| std::io::Error::other("no file name"))?.to_os_string();
    name.push(format!(".new.{}.{}", std::process::id(), WRITES.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let new = path.with_file_name(name);
    // (One left by an earlier process of this id that stopped mid-write:
    // removed, a link there too, rather than followed.)
    match std::fs::remove_file(&new) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let written = std::fs::OpenOptions::new().write(true).create_new(true).open(&new).and_then(|mut f| f.write_all(bytes));
    if let Err(e) = written.and_then(|()| std::fs::rename(&new, path)) {
        let _ = std::fs::remove_file(&new);
        return Err(e);
    }
    Ok(())
}

/// The person's configuration folder (`XDG_CONFIG_HOME`, else
/// `~/.config`).
fn config_home() -> PathBuf {
    let home = || PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(".config"))
}

/// Where login items are.
fn autostart_dir() -> PathBuf {
    config_home().join("autostart")
}

/// The Shelf's login item.
pub fn login_item() -> PathBuf {
    autostart_dir().join("shelf.desktop")
}

/// The argument the login item starts the Shelf with. A start without
/// it was asked for by the person (Deskbar's Olo menu, a terminal), and
/// turns a Shelf that was quit back on.
pub const AT_LOGIN: &str = "--at-login";

/// Whether the Shelf starts at login. Looks at a file: on a worker.
pub fn starts_at_login() -> bool {
    login_item().is_file()
}

/// Has the Shelf start at login, or not (`shown`). Before the Shelf's
/// window opens, or on a worker.
pub fn set_login(on: bool) -> std::io::Result<()> {
    let item = login_item();
    if !on {
        return match std::fs::remove_file(&item) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    if let Some(dir) = item.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let program = program();
    std::fs::write(
        item,
        format!(
            "[Desktop Entry]\nType=Application\nName=Shelf\nComment=Kept and running applications along an edge of the screen\nExec={program} {AT_LOGIN}\nIcon=io.github.florisvlasveld.Shelf\nOnlyShowIn=Olo;\n"
        ),
    )
}

/// The program the login item starts: this one, by its path, since Olo's
/// session has only its own folder on PATH and the Shelf may be installed
/// in another. By name where the path would need quoting in a desktop
/// entry.
fn program() -> String {
    let path = std::env::current_exe().ok().and_then(|p| p.to_str().map(str::to_owned));
    path.filter(|p| p.starts_with('/') && p.chars().all(|c| c.is_ascii_alphanumeric() || "/._-+".contains(c))).unwrap_or_else(|| "shelf".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::Item;

    /// Spacers are kept in `shelf.json` among the apps, as `"spacer"` or
    /// `"small_spacer"`, and read back in their places and widths: a
    /// change to how they are written would lose them, or make the whole
    /// file unreadable (the Shelf then starts from its defaults, and the
    /// person's kept apps are gone).
    #[test]
    fn spacers_keep_their_places() {
        let text = r#"{"kept": [{"ours": "olo-tracker"}, "spacer", {"entry": "org.gnome.Maps"}, "small_spacer", "spacer"]}"#;
        let file: ShelfFile = serde_json::from_str(text).expect("a Shelf file with spacers");
        assert_eq!(file.kept, [Item::Ours("olo-tracker".into()), Item::Spacer, Item::Entry("org.gnome.Maps".into()), Item::SmallSpacer, Item::Spacer]);
        let again: ShelfFile = serde_json::from_str(&serde_json::to_string(&file).expect("written")).expect("read back");
        assert_eq!(again, file);
    }

    /// A file written before the Shelf could tilt other programs' icons
    /// reads with them as they are; turned on, it's kept as on.
    #[test]
    fn tilting_icons_is_off_until_turned_on() {
        let old: ShelfFile = serde_json::from_str(r#"{"shown": true, "size": 48}"#).expect("an older Shelf file");
        assert!(!old.tilt_icons);
        let on = ShelfFile { tilt_icons: true, ..old };
        let again: ShelfFile = serde_json::from_str(&serde_json::to_string(&on).expect("written")).expect("read back");
        assert!(again.tilt_icons);
    }

    /// The Shelf built into a fork of Olo leaves `~/.config/olo/shelf.json`
    /// and a login item that starts `olo-shelf`. This Shelf takes the file
    /// over into its own folder, so the person's kept apps and settings
    /// carry over, and the old login item goes, so only one item starts a
    /// Shelf at login. A file of this Shelf's own is never overwritten by
    /// an old one.
    #[test]
    fn the_file_and_login_item_of_the_shelf_built_into_olo_move_over() {
        let root = crate::test_dir::new("shelf-move");
        let (old, new, autostart) = (root.path().join("olo/shelf.json"), root.path().join("shelf/shelf.json"), root.path().join("autostart"));
        std::fs::create_dir_all(old.parent().unwrap()).unwrap();
        std::fs::create_dir_all(&autostart).unwrap();
        std::fs::write(&old, r#"{"edge": "left"}"#).unwrap();
        std::fs::write(autostart.join("olo-shelf.desktop"), "[Desktop Entry]\nExec=olo-shelf\n").unwrap();
        move_from_olo_in(&old, &new, &autostart).unwrap();
        let moved = std::fs::read_to_string(&new).unwrap();
        let gone = (!old.exists(), !autostart.join("olo-shelf.desktop").exists());
        std::fs::write(&old, r#"{"edge": "right"}"#).unwrap();
        move_from_olo_in(&old, &new, &autostart).unwrap();
        let kept = std::fs::read_to_string(&new).unwrap();
        assert_eq!(moved, r#"{"edge": "left"}"#);
        assert_eq!(gone, (true, true));
        assert_eq!(kept, moved, "the Shelf's own file stays");
    }
}
