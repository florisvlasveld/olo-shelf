# Hacking on Shelf for Olo

Shelf for Olo is a crate of Olo's workspace that lives outside it. It is
built inside a checkout of an Olo release, from the crates of that
release, and runs beside that release's own programs. docs/SHELF.md has
what it does and why; this page has how to build it, test it and
change it, and how it works.

Olo's rules for design, look and words hold here too (Olo's CLAUDE.md
and HACKING.md): BeOS first, agents able to read and drive what people
see, nothing done at rest, pixel-perfect in light, dark and night at 1×,
1.5× and 2×, colours from the palette, spacing from `metrics`, text
through `style`, and Olo's writing rules for every word a person reads.
Olo's rules for its own lead agent, builders, releases and Jato don't
apply.

## Building

`tools/build TAG` builds the Shelf against an Olo release:

    tools/build v2026.12.13                 # target/debug/shelf in work/olo-v2026.12.13
    tools/build v2026.12.13 --test          # and its tests
    tools/build v2026.12.13 --tree DIR --release --clippy

It clones Olo at TAG (from `$OLO_SRC`, a local checkout, when set,
otherwise from GitHub), applies the patches, copies `shelf/` into the
checkout as `apps/shelf` and runs cargo there. The crate
`olo-app-update` goes in beside it, at the commit `tools/build` names
(from `$OLO_APP_UPDATE_SRC`, a local clone, when set, otherwise from
GitHub). A second run with the
same tag and patches only copies `shelf/` again and builds, so edits in
`shelf/` are built incrementally; a new tag or a changed patch resets the
checkout first. The checkout's rust-toolchain.toml picks the compiler.
Edit the Shelf in `shelf/`, never in the checkout's `apps/shelf`, which
the next run overwrites. A build folder takes about 3.5 GB for the dev
build of the Shelf alone.

What the Shelf needs from Olo that a release doesn't offer is in two
patches, kept small so that a new release rarely breaks them:

- `patches/olo-shelf.patch`: `olo_interface::moment_now`,
  `tip::hover_above` and `tip::hover_beside`, `olo_kit::review::panel`,
  `Lint::fractional`, and `launchers::read` and `open_path` made
  public. Only library code built into the Shelf: Olo's own programs
  stay as the release has them.
- `patches/input-region.patch`: `WindowCx::set_input_region`, as Olo's
  `main` has it since pull request #65. `tools/build` applies it only
  to a release without it; drop it once every release the Shelf is
  built for has it.

`shelf/build.rs` looks in the release's kit for
`olo_kit::tracker::empty_trash` (pull request #66) and sets the cfg
`olo_tracker_trash` where it finds it. Without it, the Shelf's Trash
takes no files and its menu has no Empty Trash.

To change `olo-shelf.patch`, apply it alone to a clean checkout, change
Olo's crates there and write the diff. The next `tools/build` sees the
new patch and prepares the checkout again.

    cd work/olo-v2026.12.13
    git checkout -f v2026.12.13 && git clean -fd
    git apply ../../patches/olo-shelf.patch
    # change crates/…
    git diff -- crates > ../../patches/olo-shelf.patch

## Releases

`.github/workflows/build.yml` builds for x86_64 and aarch64 in
`ci/Dockerfile`, a copy of Olo's release image (Fedora 44, so the
Shelf links the libraries an Olo release is for) that installs the
toolchain for either architecture. Every 6 hours it looks for an Olo
release the Shelf has none for, builds the Shelf for it and publishes
the release `vTAG-N` ("Shelf for Olo 2026.12.13"): its archive for each
architecture, made by `tools/package`, with `install.sh` inside. A build
that fails publishes nothing and opens an issue for that tag. Scheduled
releases run only while the repository variable `PUBLISH_RELEASES` is
`true`. Run the workflow by hand to build for a given tag, or to publish
a fix to the Shelf for the newest one.

A release's notes start with what changed since the release before it,
because the Shelf links to them. `tools/notes` writes them from the titles
of the commits that start with `Shelf:` or `Words:`, so write those titles
for the people who use the Shelf. To read the notes of the next one:

    tools/notes v2026.12.25-2 "$(git -C work/olo-v2026.12.25 rev-parse HEAD)"

A build that is published is told its release (`SHELF_RELEASE`, such as
`v2026.12.13-1`), and only a Shelf that knows its release looks for newer
ones (Updates, below). Every installed Shelf reads the release list, so
keep to the tags and archive names above: a Shelf passes over a release
named any other way.

## Testing

`tools/build TAG --test` runs the Shelf's tests: the layout's geometry,
its file and login item, the apps it reads, the tilted icons' pictures
(`angle::tests`: within the square, leaning 1 in 8, the edge above and
to the left, a sparse mark on its tile, each set's manner), and the
layout review of the Shelf along each edge
(`the_shelf_passes_the_layout_review_along_each_edge`).

To look at it, start a headless test desktop from the checkout with
Olo's `tools/dev/tsession`, never on your own desktop. Its folder must
be private (mode 0700). The test desktop needs `olo-app-server` and
`olo-bus` in the checkout's `target/debug`: build them there (`cargo
build -p app_server -p olo-bus`, several GB more), or put an installed
Olo's there with `cp --reflink=always` on btrfs.

    cd work/olo-v2026.12.13
    export TSESSION_DIR=$PWD/../ts; mkdir -p -m 700 $TSESSION_DIR
    tools/dev/tsession start shelf 1280x800 --light --scale 1 --owner none
    tools/dev/tsession run shelf shelf
    tools/dev/tsession shot shelf shelf.png
    tools/dev/tsession scale shelf 1.5; tools/dev/tsession theme shelf dark
    tools/dev/tsession stop shelf

The test desktop has a home of its own, so the Shelf starts there with
the starter set and writes its file and login item in it. Coordinates
are in points, so a scale of 2 halves the screen's size in points.

`tools/plug-check TREE` checks what the Shelf does when displays are
unplugged and plugged in again, on a test desktop with two screens from
the same checkout. It saves the first screen as the main display, as a
person's monitor is saved, then unplugs and replugs each screen three
times. After each step it checks, through app_server, which screen the
Shelf's zone is on and how many strips there are. It fails if any step
doesn't reach what it expects within 20 seconds. Run it after a change
to `main.rs` or `catch.rs`:

    tools/plug-check work/olo-v2026.12.16.2

`tools/hints-check TREE` checks that a letter of app_server's keyboard
hints clicks the icon it is on. On a test desktop from the same
checkout, it rests the pointer on an icon so the Shelf is magnified,
presses Control twice, moves the pointer along the Shelf and off it,
then types the letter of another icon and checks that its app starts.
It does the same with the Shelf hiding automatically, typing the letter
after the Shelf would have hidden. The apps of the starter set must be
installed. A Shelf that magnifies under the letters, or hides while
they show, misses both. Run it against a release with
`agent::tree_from` (v2026.12.17 or later) after a change to the layout,
magnification or hiding in `view.rs`:

    tools/hints-check work/olo-v2026.12.17

`tools/update-check TREE` checks updates from start to finish, with the
crate's stand-in for GitHub on this computer. It builds the Shelf as
`TAG-1`, installs it in a prefix of its own, and offers it a `TAG-2`. It
chooses Install Shelf in the menu, then checks that the same process runs
`TAG-2` and has nothing more to offer. Then `shelf --update` installs a
`TAG-3` beside the Shelf that runs, which goes on as it, and refuses a
damaged `TAG-4`. Last, a Shelf for a newer Olo comes out while nothing
tells which Olo is here: Install asks, Return installs nothing, and Install
in the alert goes on. Run it after a change to `update.rs`, to the crate's
commit, `tools/package` or `tools/install.sh`:

    tools/update-check work/olo-v2026.12.25

## How it works

The Shelf shows the applications the person keeps, a separator and the
running applications nobody keeps, then a separator, the folders the
person keeps and the Trash, on a panel along an edge of a display: the
bottom, the left or the right. docs/SHELF.md has its design and the
choices behind it.

- **The surface.** A layer surface (namespace `shelf`, the Top layer,
  anchored to its edge and both ends of it, `file::Edge::anchor`, no
  keyboard), as long as the edge and as deep as the panel plus the room
  a magnified icon rises into (`layout::surface_height`). Its exclusive
  zone is the panel's depth (`layout::zone`), its icons fitted to the
  edge as they are at rest (no drag's gap open), so tiled and zoomed
  windows stop beside it; while it hides automatically the zone is 0.
  It opens with no zone and asks for one once it knows what it shows
  (the installed apps read, the windows listed, its launchers read):
  app_server moves floating windows clear of a strip that grows and
  leaves them when it shrinks, so a zone that started at the chosen
  icon size and then shrank to fit a short edge would leave them too
  far from the panel.
  Its input region (`WindowCx::set_input_region`) is the panel, the
  magnified icons and the strip between the panel and the screen's
  edge. While it hides automatically, it also has a one-point strip
  along the edge, and while hidden it has only that strip. The strip
  leaves out what `reach` leaves out (Displays, below), and it falls
  back to the edge by the panel when nothing is left or before the Hub
  has said. With the pointer on the strip beside the panel (`beside`),
  the icons stay at rest, no tip shows, and clicks and drops do
  nothing. A
  fullscreen window covers it, because app_server draws no layer surface
  over one. Changing the edge opens it again (`AppMsg::File`).
- **Displays.** The app's looper (`main.rs`, `Hub`) opens the Shelf on
  the main display and, on every other, a clear strip one point deep
  along the same edge (`catch.rs`, namespace `shelf-catcher`, exclusive
  zone -1 so it is on the very edge). The pointer resting on a strip
  for 0.3 s moves the Shelf to that display; when the display goes, the
  Shelf goes back to the main one. Only displays whose edge is open in
  the middle, where the Shelf sits, take part (`displays` and `outer`,
  worked out from each display's position, mode, scale and rotation):
  where two displays share an edge, the pointer can't be pushed against
  it, it goes on to the other display. Displays that mirror another or
  are switched off take no part (`OutputInfo::in_desktop`).
  `reach.rs` works out where along its edge each display takes the
  pointer, and the Hub sends that to the Shelf (`view::Msg::Reach`) and
  each strip (`catch::Msg::Reach`) whenever the displays or Deskbar's
  place change. It covers the whole edge less the stretches other
  displays meet (`shared`, which `outer` also uses) and Deskbar's
  corner. The Hub reads Deskbar's place from app_server's settings
  (`GetSettings`, then `SettingsChanged`). Deskbar is in a corner (no
  exclusive zone), and its height there changes with what it lists, so
  along the bottom the strip leaves out its column's width
  (`metrics::DESKBAR_WIDTH`). Along a side, the Shelf's strip leaves out
  the edge from Deskbar's corner to the panel, and a strip on another
  display leaves out the half nearer Deskbar. Both surfaces are on the
  Top layer, and app_server gives the pointer to the one mapped last,
  usually the Shelf, so the strip has to stay clear of Deskbar itself.
  With Deskbar as a row across the top, a side Shelf's surface starts
  under the row (`Reach::start`), since app_server places a surface
  with no room of its own in what the others' room leaves. The strips on
  other displays ignore that room (exclusive zone -1) and start at the
  edge's start.
  The Hub follows app_server's display list (`OutputsChanged`) and also
  the displays its own Wayland connection knows
  (`olo_kit::display_names`, `on_displays_changed`, `AppMsg::Displays`).
  app_server can list a display before Wayland offers it to the Shelf,
  and the kit refuses a window on a display it doesn't know yet, so the
  Hub opens a window there only once the display is known. When
  app_server closes the Shelf or a strip (its display went, or the
  window asked for a display that has just gone), the window's
  `window_closing` tells the Hub (`AppMsg::Closed`), which opens another
  where one is still wanted. A window whose looper has ended (`is_open`)
  is dropped the same way. Deskbar keeps its bars on each display the
  same way.
- **Layout** (`layout.rs`). Pure geometry in points, which the drawing
  and the hit testing both use, worked out as if along the bottom and
  turned onto a side's surface (`layout::Turn`: `rect`, `point`,
  `back`). Icons are 48 points (32 to 64: Small, Medium and Large in its
  menu) and shrink to 24 to fit the screen. Magnification
  (`file::Magnification`: Off, Small, Medium or Large, an icon growing
  by a third, two thirds or four thirds, on even points and at most 128;
  Medium by default, 48 points to 80) grows each icon by a cosine bump
  of the distance from its place at rest to the pointer, a few icons
  wide. Cells widen smoothly; each icon is drawn at a size rounded to 2
  points, from a bitmap made at exactly that size and asked for ahead
  (`ask_bitmaps`). While one is being made the icon is drawn at its rest
  size, never scaled. Tips go above the icons along the bottom and
  beside them on a side (`tip::hover_beside`), over the icon as it is
  magnified with the pointer on its middle (`layout::tip_spot`), so the
  tip doesn't move as the pointer crosses the icon. When the icons move
  under a still pointer (an app starting or quitting, the edge's length
  or the display's scale changing: `ShelfView::placing`), the tip moves
  with its icon, or to the icon now under the pointer (`Msg::Relaid`).
  It stays put after a press and while a menu is open. Menus open
  up from the bottom and toward the screen's middle from a side. The
  panel is a `review::panel` to the layout review.
- **Clicks.** An app that isn't running is launched, and the running
  dot under its icon pulses until a window shows (10 s at most; `PULSE`,
  drawn again 30 times a second only while one pulses). A running
  app's windows come forward together (`ActivateAll`): those on the workspaces
  showing, else those on the workspace of its last window, which
  switches there. A click on the app in front does nothing. A middle
  click, or a click with Ctrl or Super held, opens a new window; the
  Shelf asks app_server which keys are held (`HeldModifiers`), since it
  never has the keyboard. A kept folder's click reads its 20 newest
  files on a worker (hidden ones left out) and shows them as a menu,
  with their kinds' icons (`olo_kit::files::kind_for`) and Open in
  Tracker. The Trash's click shows it in Tracker.
- **Spacers.** Gaps among the kept apps, the person's own (macOS has
  them only through `defaults`), as wide as an icon or half that, as
  macOS's spacer and small spacer: Add Spacer in a kept app's menu puts
  a full one after it, and in the Shelf's own menu at the kept apps' end;
  a spacer's menu sets its width (Full Width, Half Width). `shelf.json`
  keeps each in `kept` as `"spacer"` or `"small_spacer"`
  (`apps::Item::Spacer`, `Item::SmallSpacer`; `Item::space` says which),
  and the Shelf keys each by its place (`spacer:N`). A small one is a
  `layout::Cell::Narrow`: half an icon's cell, growing by half as much
  under the pointer and counted as half an icon when the Shelf shrinks
  its icons to fit. Nothing is drawn in a spacer but a dashed outline
  while it is pressed, open in its menu or dragged, not while it is only
  pointed at. It moves along the
  kept apps as they do; dragged off the panel it stays at the Shelf's edge
  (it has no picture for a system drag) and goes when let go, as it does
  on the Trash or by its menu's Remove Spacer.
- **Menus.** An app's menu lists its windows, then New Window, Keep on
  Shelf or Remove from Shelf (and Add Spacer), Open in Tracker (for an
  installed app, its desktop entry; for a launcher or an AppImage, its
  file), the Shelf's own menu as a submenu,
  and Quit, which closes
  each window. A folder's has Open in Tracker and Remove from Shelf; the
  Trash's, Open and Empty Trash. The separators and the panel's ends
  open the Shelf's own menu: Magnification (Off, Small, Medium, Large),
  Icon Size, Tilt Other Apps’ Icons, Position on Screen (Left, Bottom,
  Right), Add Spacer, Hide Automatically, Animation (Off, Fast, Normal,
  Slow), Check for Updates…, Check for Updates Automatically, Install
  Shelf VERSION while there is one to install, and Quit Shelf.
- **Drags.** An icon dragged along the Shelf moves among the kept apps
  (or the kept folders), and a running app nobody kept is kept where it
  lands. Dragged well off the panel it is lifted: a drag of the
  system's (`dnd::start`, its picture from `dnd::picture`, offered only
  as `application/x-shelf-icon`, which only the Shelf takes) follows
  the pointer anywhere. Let go off the Shelf (the drag ends with no
  action) or on the Trash, a kept app or folder is removed; let go on
  the Shelf, it is put there (`View::dropped`, the key in the drop's
  data). An installed app's own desktop entry dropped on the Shelf is
  kept as that app (`View::installed`); another launcher, or an AppImage
  in `~/AppImages`, by its path (`Item::File`); a folder among the
  folders. A launcher is read and opened as Tracker reads and opens one
  (`olo_folder_view::launchers::read` and `open_path`, Launchers above):
  until Olo can vouch for what it runs it shows its file's name and the
  application icon and owns no windows, and a click shows what it runs
  and asks first, with no starting dot. The question is a window of the
  Shelf's own, which the Shelf leaves out of its list and Deskbar names
  Shelf. The Shelf watches the allowed launches (`apps::trust_file`, Olo's
  list of allowed launchers in its state folder) and reads its launchers again when
  they change, so one allowed from the Shelf or from Tracker shows by its
  own name at once. An AppImage runs as Deskbar's menu runs the ones in
  `~/AppImages` (`olo_appimage::launch`). Files dropped on the Trash
  go to Tracker (`olo_kit::tracker::trash`, one job with its progress,
  Undo and leftovers), with an Olo that has it (`olo_tracker_trash`,
  below); with an older one the Trash takes no drop. Other files
  dropped on an icon open with that app when Open With offers it for
  every one of them.
- **The Trash.** Its icon is `trash-full` while the Trash's folder
  (`olo_files::trash::trash_files`) has anything in it, watched with
  inotify and looked at on a worker. Empty Trash asks Tracker
  (`olo_kit::tracker::empty_trash`), which opens its window of the Trash
  and asks there, with the same alert as its own Empty Trash. Both calls
  run on a thread of their own, and the menu item is there only with an
  Olo that has them (`olo_tracker_trash`).
- **Tilted icons** (`tilted.rs`, `angle.rs`). With Tilt Other Apps’
  Icons on (`tilt_icons`), an app's icon that isn't one of Olo's
  drawings is drawn from a picture the Shelf makes. `angle::stand` makes
  it, pure pixels, as Olo's `tools/dev/markicons` draws Chrome's and
  Slack's: the box round the program's art fills the face of a tile 47
  units square on Olo's 64 grid (a sparse mark, covering under 0.6 of
  its box, goes on Olo's white tile first); its edge, 4.2 units up and
  to the left, takes the colour of the face it is the edge of, darker
  at the side and lighter on top, turning at the corner that comes
  forward; an outline of Olo's weight (`svg::line`) goes round it all;
  the whole leans 1 in 8 about column 34; a level shadow lies under it
  from 48 pixels. It is worked out at two to four times the size
  (`worked_at`) and averaged down. `tilted::picture` keeps one picture an
  icon set, size and icon, and asks a worker for one it lacks; the
  worker renders the program's picture once for all the sizes asked
  together (at most 512 pixels, `olo_xdg::load_icon_in`), makes each
  (about 3 ms, measured at 32 to 160 pixels), and has what was drawn without it
  drawn again (`repaint_unfinished`). An icon that turns out to be one
  of Olo's drawings (`olo_xdg::has_own_icon`, or found among them:
  `svg::is_own`) is `Tilted::Ours` and drawn as Olo draws it. The icon
  set's manner (`angle::Manner`: its outline's ink and how much of it
  shows, flat faces, a shadow or none) is read from its
  `recolour.txt`. The Flat set (`tilted::angled_set`) tilts nothing.
  Magnified sizes are asked for ahead with the rest (`ask_bitmaps`), and
  a press asks for the drag's picture, which `tilted::drag_picture`
  makes from the tilted one, faded as the kit's drags are.
- **Hiding automatically.** The Shelf slides out of sight 0.25 s after
  the pointer leaves it (`hide_after_ms`) and comes back when the
  pointer reaches its edge anywhere the strip runs (The surface, above),
  at the Animation speed (Fast, 0.12 s, by default). The pointer on the
  strip keeps it out, as on the panel. An open menu, a press or a drag
  keeps it out too.
- **Reduce motion** (Preferences ▸ Appearance, Olo v2026.12.29 and later;
  `still` in `view.rs`, `olo_reduce_motion` in `build.rs`). While it is
  on, the Shelf is out or hidden at once, whatever its Animation says, and
  its icons take their size at once. A starting app's dot stands still at
  half its strength. The icons under the pointer are still magnified: the
  person chose that, and it follows the pointer.
- **Keyboard hints.** Control pressed twice letters what can be
  clicked. app_server reads each icon's place from the Shelf's tree
  once, when Control is let go the first time, and draws the letters
  there until they close, so a letter shown over a magnified icon would
  stay where that icon was. With an Olo whose kit tells a window that
  its tree is being read (`agent::tree_from`, `olo_tree_from` in
  `build.rs`, v2026.12.17 and later), the Shelf answers with its icons'
  places at rest and shrinks them to rest (`ShelfView::read`). They
  stay at rest wherever the pointer goes (`held`, `laid_pointer`).
  app_server tells no one when the letters close, so the Shelf asks it
  (`Request::Hints`, one question at a time): 1.1 s after the read
  (`AHEAD`), when the pointer moves over the Shelf, when the windows
  change and when the Shelf is due to hide. A Shelf that hides
  automatically stays out while letters show, since a hidden icon takes
  no click. An answer that no letters show, to a question asked within
  1.1 s of the read, can come before the second press of Control, so the
  Shelf asks again once that time is up. When the letters have gone, the
  Shelf magnifies under the pointer again, or hides if the pointer has
  left it. Esc pressed with the pointer away from the Shelf tells it
  nothing: its icons stay at rest, and a hiding Shelf stays out, until
  the pointer passes over it or a window changes. With an older Olo the
  icons magnify under the letters, as before.
- **Updates** (`update.rs`). What there is, when to ask, and how a release
  is fetched, checked, tried and put in place are the work of
  [olo-app-update](https://github.com/florisvlasveld/olo-app-update), a
  crate the Shelf shares with Datebook, Mailroom, Tickbox and Carbon. Its
  SPEC.md says what all five show, in which words, and when: change it
  there first. `tools/build` pins its commit (`APP_UPDATE`).

  The Shelf's part is a thread that sleeps between looks. The first look
  is 2 minutes after the Shelf starts, if one is due. The thread wakes
  every hour at most, because its sleep doesn't count the time a computer
  is suspended, and asks the crate whether it is time. A look that is due
  while there is no network happens when one comes. An Olo upgrade
  restarts app_server, on which the kit starts the Shelf again, so an
  upgrade is followed by a look.

  Which Olo is here the crate finds out, also for one built from source.
  Where nothing tells, it offers the newest Shelf for a newer Olo
  (`Offer::NewerOlo`, `Answer::Beyond`), and Install opens an alert that
  asks first (`Teller::wants`). Return, Escape and closing it are Cancel.
  An alert's buttons are given in English (`words::olos`), because the kit
  translates them itself and finds Escape's by the word “Cancel”.

  The Shelf has no window to say it in, so it sends one notification for
  each release. A notification's title is cut after two lines, so what
  must be read goes in its body. The Hub is told of a release to install
  (`AppMsg::Offer`), for the menu. Check for Updates… is answered in an
  alert, and after a second without an answer a notification says so.
  Stop is heard on the notifier's thread, since the updates' thread is
  busy with what it stops. Nothing is placed after it.

  `main` answers `--version`, `--check-update` and `--update` before it
  hands its arguments to a Shelf that runs. An older Shelf installs a
  newer one only after that one said its version. `--update` restarts the
  Shelf that runs, as the menu's Install does. A Shelf built without
  `SHELF_RELEASE` starts no thread and has none of this in its menu.
- **On disk.** `~/.config/shelf/shelf.json` (`file::ShelfFile`:
  `shown`, `kept`, `folders`, `edge`, `size`, `magnification`,
  `autohide`, `speed`, `hide_after_ms`, `tilt_icons`, `check_updates`) is written whole
  on a worker and watched, so an edit by hand shows at once. Started with no file, it
  writes one that is on and keeps the starter set (Tracker, Terminal,
  Chrome, Mail, Calendar, To-Do and Preferences, each if installed).
  The login item `~/.config/autostart/shelf.desktop` (`OnlyShowIn=Olo;`)
  starts the program by its path with `--at-login` (`file::AT_LOGIN`).
  It is there while `shown` is true and gone while it is false. Quit
  Shelf writes `"shown": false` and removes it, and the Shelf quits when
  it reads the file. A start without `--at-login` (Deskbar's
  Olo menu, a terminal) turns a Shelf that was quit back on; a
  start from the login item with `shown` false ends there. The Shelf
  mends its login item as it starts if it was lost or left behind. A
  file and login item left by the Shelf that was built into a fork of
  Olo (`~/.config/olo/shelf.json`, `olo-shelf.desktop`) are taken over
  at the first start (`file::move_from_olo`).
- **Agents.** Each icon is a button named for its app, its folder or
  the Trash, in the person's language. Its value gives its state ("running", "running, minimized",
  "starting" or "not running", then "unread" and "kept"; "folder";
  "empty" or "full"; "spacer" or "small spacer") and its key. `View::command` takes an icon's
  commands as `CMD:KEY` (`open`, `new-window`, `keep`, `unkeep`,
  `quit`, `open-in-tracker`, `empty-trash`, `spacer-after`; `unkeep`
  takes a spacer out, `full-width` and `half-width` set its width), a window brought forward
  as `win:ID`, and the Shelf menu's commands, which `menu::offer` also
  lists.
- **Words** (`words.rs`). Every word a person reads is handed over as
  `words::of` with the English as a literal, where it is shown: a menu's
  title and items, a tile's name. It looks the word up in the Shelf's
  catalog for the language Olo is set to (`shelf/words/CODE.txt`, in the
  format of Olo's catalogs, built into the program), and hands any other
  word to the kit's `words::of`, which finds it in Olo's catalogs. A new
  word goes into all 12 catalogs. The app's name isn't translated: it is
  Shelf in every language, also within a sentence. `words::tests` reads
  the code for the words handed over that way and fails for any word that
  neither the Shelf's catalog nor Olo's has in some language, for a
  translation without the name where the English has it, and for a catalog
  entry the Shelf no longer shows. To see the Shelf in a language, start
  it with `OLO_LANGUAGE=nl` (in a test desktop: `tsession run NAME
  OLO_LANGUAGE=nl shelf`). Values for agents ("running", "kept") stay
  English.
- **At rest** the Shelf does nothing. app_server's events tell it of
  windows, workspaces and displays, inotify of its file and the Trash,
  and it draws only for them and while something moves. The one timer is
  the updates', which wakes a thread every hour to read a small file
  (Updates, above).

