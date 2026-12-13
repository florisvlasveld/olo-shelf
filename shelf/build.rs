//! Which of Olo's newer pieces the tree the Shelf is built in has. The
//! Shelf is built inside a checkout of an Olo release (tools/build), so
//! it looks at that release's own source: `olo_tracker_trash` when its
//! kit can ask Tracker to move files to the Trash and to empty it
//! (`olo_kit::tracker::trash`, Olo pull request #66). Without it, the
//! Shelf's Trash opens in Tracker and takes no files.

fn main() {
    let tracker = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/kit-base/src/tracker.rs");
    println!("cargo::rerun-if-changed={}", tracker.display());
    println!("cargo::rustc-check-cfg=cfg(olo_tracker_trash)");
    if std::fs::read_to_string(&tracker).is_ok_and(|s| s.contains("pub fn empty_trash(")) {
        println!("cargo::rustc-cfg=olo_tracker_trash");
    }
}
