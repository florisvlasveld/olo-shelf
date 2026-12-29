//! Which of Olo's newer pieces the tree the Shelf is built in has. The
//! Shelf is built inside a checkout of an Olo release (tools/build), so
//! it looks at that release's own source:
//!
//! - `olo_tracker_trash` when its kit can ask Tracker to move files to
//!   the Trash and to empty it (`olo_kit::tracker::trash`, Olo pull
//!   request #66). Without it, the Shelf's Trash opens in Tracker and
//!   takes no files.
//! - `olo_tree_from` when its kit tells a window that its tree is being
//!   read (`olo_kit::agent::tree_from`, Olo v2026.12.17). The Shelf then
//!   keeps its icons at rest under app_server's keyboard hints
//!   (`ShelfView::read`). Without it, the icons magnify under the
//!   letters, as they did before.
//! - `olo_reduce_motion` when Preferences ▸ Appearance has Reduce motion
//!   (`olo_kit::reduce_motion`, Olo v2026.12.29). The Shelf's `still` goes
//!   by it.

fn main() {
    let kit = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates");
    let has = |file: &str, what: &str, cfg: &str| {
        let path = kit.join(file);
        println!("cargo::rerun-if-changed={}", path.display());
        println!("cargo::rustc-check-cfg=cfg({cfg})");
        if std::fs::read_to_string(&path).is_ok_and(|s| s.contains(what)) {
            println!("cargo::rustc-cfg={cfg}");
        }
    };
    has("kit-base/src/tracker.rs", "pub fn empty_trash(", "olo_tracker_trash");
    has("kit/src/agent.rs", "pub fn tree_from(", "olo_tree_from");
    has("interface/src/platform.rs", "pub fn reduce_motion(", "olo_reduce_motion");
}
