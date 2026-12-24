# Sortypix

Sort thousands of photos fast: keep the good ones, set the rest aside.
Desktop app for Windows and Linux, written in Rust. Download and demos: https://mickaelmancini.com/sortypix/

Version 0.5.0 for Windows, and for Linux (x86_64 and ARM64). English and French interface, offline, free and open source (MIT).

Open one folder, then left-click to keep or right-click to reject. Photos move into
`rejected/` and `keep/`; nothing is deleted or overwritten. Swap mouse buttons using the mouse icon or the shortcut editor.

**One decision per scene.** Several shots of the same thing in a row show as one stack in the
grid. Click it: they stand side by side, the sharpest is already outlined, the blurred ones are
named. Click the one you like: it goes to `keep/`, the others to `rejected/`, in one gesture (one
Ctrl+Z puts them all back). Shift+click keeps several, right-click rejects them all
(nothing in a stack is decided before you see it), and G shows every photo on its own again. This needs no model: it compares small images on your
computer.

RAW + JPEG pairs stay together. Identical copies are set aside automatically.

| Shortcut | Action |
|---|---|
| Up / Down arrows | Keep / reject (in a series: keep the outlined shot / reject them all) |
| 1 to 9 | In a series: keep that shot, reject the others |
| Space or Shift+click | In a series: mark several shots to keep |
| Left / Right arrows | Previous / next photo |
| Ctrl+click or middle click | Reject through this photo |
| Ctrl+Z | Undo the whole last gesture, across folders, until the app closes |
| Enter / Escape | Full screen / grid |
| Z | Fit / 100% (in a series: magnifier on every shot at once) |
| G | Group similar shots, or show every photo |
| R / Shift+R | Rotate clockwise / counterclockwise |
| F5 | Refresh the folder: photos added or removed meanwhile, without losing your place |

All controls live in one icon toolbar at the top. Hover an icon for its action and shortcut.
The keyboard icon opens the shortcut editor: click a binding, press your keys, and it is saved immediately. Conflicts are rejected; clear a binding or restore defaults at any time. The mouse icon swaps left/right actions.
The green/red checklist icons keep/reject all remaining photos. The four folder icons are grouped on the left; the arrow icon opens the source folder, and the green/red ones open `keep/` and `rejected/` in the file manager once those folders exist. The two circling arrows beside them refresh the open folder.
Photos fill justified rows with their original proportions, without cropping. The last
partial row stays at the requested scale. The size slider reaches very large previews,
with resolution adjusted for the thumbnail size and display scale. Scroll over the thumbnail-size slider or use Ctrl+wheel over photos to resize the gallery. Expand a photo using its
bottom-right icon; the matching bottom-right control returns from full screen.

The app remembers the current photo position when reopening the same folder, plus the window size, position and screen. If that screen is disconnected, the window returns to an available screen. A local preview cache (up to 512 MiB) speeds up reopening; full-resolution inspection still reads the original. The next two rows are prefetched in the scrolling direction.

Drag the image to pan at 100%. Rotating a JPEG turns the file itself without any loss of quality; RAW and HEIC files are left untouched and turn on screen only. Undo turns them back.
RAW and HEIC decoding use the codecs installed in Windows; without a RAW codec, and on Linux,
RAW photos show the full-size preview the camera embedded in the file. HEIC and AVIF are not
shown on Linux yet. Unsupported images remain visible as placeholders and can still be sorted.
The application never downloads codecs.
For RAW + JPEG pairs, 100% inspects the native RAW when available; a JPEG fallback is explicitly labelled.
Windows 11 integration uses a small, signed Explorer extension to offer “Open with Sortypix” directly in the modern folder context menu. The classic menu also retains the command, including on folder backgrounds. The identity package must be signed with a certificate trusted by Windows; local development certificates are never trusted automatically.

## The optional AI pack (beta, Windows)

The AI pack is a separate 400 MB installer that adds a model to Sortypix. Without it, Sortypix is
complete and nothing about AI shows. With it, the same app looks at every photo of the open folder
and suggests which ones to set aside: a thin blue line runs under the toolbar while it analyses,
then the photos it would set aside get a red dashed outline with their rank in the folder
("Bottom 8%", or an amber "Off-topic" badge). "Suggest 20%" picks how many, and "Reject suggested"
moves them all to `rejected/` in one gesture. The score rates general visual appeal (the LAION
aesthetic predictor), not what a photo shows or means to you. Photos of a series are never
suggested: you compare them yourself.

The model also tags each photo with a few words (dog, beach, night, anime, 1girl...): click in the
search field to see the folder's tags with their counts, pick one or type several separated by
commas; other words search freely. The order menu adds "Lowest score first", "Highest score first"
and "Most varied first".

- **Everything stays on your computer.** The model ships inside the installer, the analysis runs
  locally and the app never goes online, not even to update itself.
- **The model only suggests.** It never moves, renames or deletes a photo by itself.
- **It keeps your processor busy while it analyses**: about 10 to 16 photos per second on a 16-core
  desktop, below normal priority, with about 1.5 GB of memory. Each photo is analysed once.
- **On disk**: about 0.6 GB, plus up to 1 GB of analysis cache (3 KB per photo).
- **It replaces the former Sortypix AI app**, whose model it reuses.

## Build

Build and verify with `powershell -NoProfile -ExecutionPolicy Bypass -File check.ps1`.
Requires Rust, Visual Studio C++ tools and Windows SDK. Full verification launches isolated
UI diagnostics and performance probes; all generated photographs stay under `target/`.
The RAW test also requires the Windows Raw Image Extension.

Build the installer after a successful check and clean commit:
`powershell -NoProfile -ExecutionPolicy Bypass -File packaging/build-installer.ps1`.
Requires Inno Setup 6 and a signed Explorer identity package. Run `packaging/build-explorer-package.ps1 -CertificateThumbprint <publisher-certificate>` before building the installer (the signing certificate must be in CurrentUser/My). Installer output: `packaging/out/`. No signing key is stored in the repository.
On a machine without an existing Sortypix installation, `check.ps1 -Installer` also builds,
installs into a test directory, checks Explorer commands and uninstalls the test copy.

## Linux

The Linux build is cross-compiled from Windows with `cargo-zigbuild` (glibc 2.31):
`powershell -NoProfile -ExecutionPolicy Bypass -File packaging/build-linux.ps1` writes
`sortypix-<version>-linux-{x86_64,arm64}.tar.gz` to `packaging/out/`. Each archive installs
for the current user with `sh install.sh` (no root) and adds a menu entry and “Open With >
Sortypix” on folders, without ever becoming the default folder handler.
`scripts/check-linux.ps1 -Diagnostic` runs the tests, the native UI probe and the install
scripts on an ARM64 Linux desktop over SSH; `check.ps1` includes it (`-SkipLinux` to skip).
Needs `rustup target add x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu`,
`cargo install cargo-zigbuild` and `pip install ziglang`.

Bug reports and ideas: see [CONTRIBUTING.md](CONTRIBUTING.md). Security: [SECURITY.md](SECURITY.md).
