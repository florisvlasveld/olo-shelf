//! The Shelf's name until 2026-12-12. A login item written before then
//! starts `olo-dock`, and a dock running when an upgrade comes executes
//! the new `olo-dock` (`olo_kit_base::restore::exec_new_version`): both
//! start the Shelf beside it, with the same arguments, and the Shelf
//! takes over the Dock's file and login item (`file::move_from_dock`).
//! Once no login item from before the rename can be left, this program
//! goes on `RETIRED` (crates/session/src/upgrade.rs and
//! tools/install-session.sh) and is removed.

use std::{os::unix::process::CommandExt as _, path::PathBuf, process::Command};

fn main() {
    // (The file it ran from may have been replaced: /proc names it
    // "(deleted)".)
    let me = std::env::current_exe().map(|p| PathBuf::from(p.to_string_lossy().trim_end_matches(" (deleted)"))).unwrap_or_default();
    let shelf = me.with_file_name("olo-shelf");
    let e = Command::new(&shelf).args(std::env::args_os().skip(1)).exec();
    eprintln!("olo-dock: couldn't start {}: {e}", shelf.display());
    std::process::exit(1);
}
