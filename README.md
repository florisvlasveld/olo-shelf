# Shelf for Olo

![The Shelf along the bottom of the screen](docs/shelf.png)

Shelf for Olo is a dock for [Olo Desktop](https://olo-desktop.com), the
Linux desktop in the spirit of BeOS: a row of application icons along an
edge of the screen, like the Dock on macOS, for starting apps and
switching between them. It shows the apps you keep, the apps running,
the folders you keep and the Trash. Icons grow under the pointer, and
the Shelf can hide until the pointer reaches its edge.

Shelf for Olo is not part of Olo, and Olo's authors don't make it. It was
offered to Olo as pull request
[#49](https://github.com/benmyles/olo/pull/49), and Olo kept Deskbar as
its one list of apps, so the Shelf is published here as a program of its
own.

## Install

Each Shelf release is built for one Olo release. Install the one for the
Olo you run (Preferences ▸ About Olo shows its version).

1. Download `shelf-VERSION-x86_64.tar.zst` from the
   [releases](https://github.com/florisvlasveld/olo-shelf/releases) for
   your Olo version. The `aarch64` archive is for an Olo built from
   source at that release's tag, since Olo's own releases are x86_64
   only.
2. Unpack it and run its installer, which puts the program in
   `~/.local/bin` (or in the prefix you give it):

   ```
   tar --zstd -xf shelf-2026.12.13-1-x86_64.tar.zst
   shelf/install.sh
   ```

3. Start Shelf from Deskbar's Olo menu, under Other Applications ▸
   Accessories (Deskbar's Applications menu lists only Olo's own
   programs), or run `shelf` in Terminal. From then on it starts when
   you log in.

When you upgrade Olo, you need the Shelf built for the new release: a
Shelf built for an older Olo may misbehave with a newer one. The Shelf's
releases follow Olo's within about six hours, and the Shelf tells you when
there is one for your Olo (Updates, below).

## Updates

Once a day, the Shelf looks for a newer release of itself for the Olo you
run. After an Olo upgrade it looks soon after it starts, and then every
hour until there is one. A notification tells you of each release once.

- Install downloads the release, checks it, tries it out, puts it in
  place of the old one and restarts the Shelf. If any of that fails, the
  old Shelf stays. Nothing is installed until you choose it.
- What’s New opens the release's page, with what changed.
- In the Shelf's own menu, Install Shelf VERSION is there for as long as
  there is one to install, and Check for Updates… looks at once.
- To turn off the daily look, clear Check for Updates Automatically in the
  same menu.

An Olo built from source works too. The Shelf looks in the folder Olo was
built in and asks `git` which Olo release is in that source. It only reads
there. Where nothing tells, such as when that folder is gone, Install
first asks whether your Olo has the release that the new Shelf was made
for.

The Shelf asks GitHub for this repository's list of releases, and names
only itself: no version, no account and nothing about you. GitHub sees
your internet address, as with any download. An update is checked against
the SHA-256 published with it, which catches a damaged download. It is as
safe as downloading the archive yourself.

In Terminal, `shelf --version` prints the version, `shelf --check-update`
asks GitHub and prints the answer as JSON, and `shelf --update` also
installs what there is. That helps when the Shelf no longer opens after
an Olo upgrade.

A Shelf you built yourself doesn't look for updates. One in a folder you
can't write to tells you of them but can't install them. Releases up to
2026.12.25-1 don't look either, so update those by hand once, as in
Install.

## Use

- Click an app to start it, or to bring its windows forward.
  Middle-click or Ctrl-click opens a new window.
- Drag icons along the Shelf to put them in order, and drag one off the
  Shelf to remove it. Drag an app's desktop entry or an AppImage from
  Tracker onto the Shelf to keep it there.
- Right-click an icon for its windows, Keep on Shelf and Quit.
- Right-click the separator or an end of the panel for the Shelf's own
  menu: Magnification, Icon Size, Tilt Other Apps’ Icons, Position on
  Screen, Add Spacer, Hide Automatically, Animation, Check for Updates…,
  Check for Updates Automatically and Quit Shelf.
- Tilt Other Apps’ Icons stands other programs' icons (web apps,
  Flatpaks, AppImages) at the angle Olo's own icons stand at: each
  becomes a thick tile leaning back, with its edge showing and an
  outline, as Olo draws Chrome and Slack. Olo's own icons stay as they
  are. It's off until you turn it on, and the Flat icon set, whose icons
  face straight on, leaves every icon as it is.
- Quit Shelf turns the Shelf off, and it no longer starts at login.
  Start it again from Other Applications ▸ Accessories in Deskbar's Olo
  menu to turn it back on.

The Shelf keeps its apps and settings in `~/.config/shelf/shelf.json`.
If you ran the Shelf from a fork of Olo that had it built in, the
standalone Shelf takes over that Shelf's settings and login item at its
first start.

## What it can't change

The Shelf runs beside Olo's own programs and can't change them:

- **Deskbar still lists running apps.** Olo has no setting to leave that
  list to the Shelf. Folding Deskbar away at the top right is the
  nearest, and it hides the tray and the clock too.
- **Some apps get a second icon.** app_server records which desktop
  entry started an app only when Deskbar, Tracker or another of Olo's
  launchers started it. When the Shelf starts an app whose windows
  report a different id from its desktop entry (an AppImage, some Chrome
  apps), its windows get an icon of their own beside the kept one.
- **Only the Shelf tilts icons.** With Tilt Other Apps’ Icons on,
  Deskbar, Tracker and the rest of Olo still show other programs' icons
  as the programs ship them.
- **The Trash needs a newer Olo for drops.** With Olo v2026.12.13 and
  older, the Trash opens in Tracker but takes no dropped files and has
  no Empty Trash. Olo's `main` let Tracker take both requests from
  other programs on 2026-12-13 (pull request #66), after that release.
- **Keyboard hints after Esc.** While Olo's letters show (Control
  pressed twice), the Shelf keeps its icons still so each letter stays
  on its icon, and with Hide Automatically on it stays out. Olo doesn't
  tell the Shelf when the letters close, and the Shelf finds out by
  asking. After Esc with the pointer away from the Shelf, its icons
  stay small, and a hiding Shelf stays out, until the pointer passes
  over it or a window changes. With Olo v2026.12.16.2 and older, the
  icons swell under the letters, so a letter can sit off its icon.

## Uninstall

Choose Quit Shelf from the Shelf's menu, then remove what the installer
put in place:

```
rm ~/.local/bin/shelf \
   ~/.local/share/applications/io.github.florisvlasveld.Shelf.desktop \
   ~/.local/share/icons/hicolor/scalable/apps/io.github.florisvlasveld.Shelf.svg
rm -r ~/.config/shelf ~/.local/state/shelf
```

## Building

`tools/build v2026.12.13` builds the Shelf against that Olo release.
[docs/HACKING.md](docs/HACKING.md) has how the build works, how to test
the Shelf and how it works inside; [docs/SHELF.md](docs/SHELF.md) has its
design.

## Licence

MIT, as Olo is. The Shelf is built from Olo's crates, so each archive
also carries Olo's licence, as `LICENSE-OLO`.
