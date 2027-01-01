# Changelog

## 0.2.15

- Added a Show TracePlotter button to the already-running dialog to restore and focus the
  existing window from the taskbar or system tray.

## 0.2.14

- Fixed unselected tabs and Settings being double-dimmed in both Dark and Glass themes, and
  matched the protocol selector fill to the other toolbar inputs.
- Disabled the Start button while the host field is empty, hid summary table headers when no
  targets are open (adding a hairline below the header once populated), and seeded `example.com`
  on fresh `--demo` launches.
- Moved up-to-date and status notices into the top menu bar beside Help.
- Removed the leftover legacy webview folder after session load or migration.

## 0.2.13

- Fixed the hop table Latency column background to follow the transparency setting.
- Updated dependencies including `rusqlite` 0.44 (SQLite 3.55), `tray-icon` 0.29, `pdf-writer` 0.16,
  and `egui` 0.38.1.

## 0.2.12

- Hop table column headers can now be reordered by dragging, new columns like Trend are placed
  before Latency on existing installs, and Move left/Move right skip hidden columns.
- Redesigned single-target latency graphs with a left 4 px threshold bar, a vertical-fade shadow
  under the curve, cohesive threshold-colored strokes, and fixed raw packet-loss detection so
  full-height red loss blocks render reliably in live views.
- Redesigned the hop table Latency column with a dark inset surface, quarter grid ticks, a top
  3 px threshold bar, an `avg ± jitter` band over the `min–max` track, a crisp `last` tick, and a
  softer red loss wash with a 2 px bottom bar.
- Added vertical-fade shadows to Stacked all hops rows, colored healthy stacked-hop hover pills,
  unified colored Latency and Trend hover tooltips (with a cursor hairline on Latency), and
  colored the main graph hover readout.

## 0.2.11

- Added a Trend sparkline column to the hop table with centered per-hop latency scaling, full-height
  packet loss blocks, and a Trend scale menu (Default space-aware scale, Follow period, or fixed
  windows from 30 seconds to 1 hour).
- Added Stacked all hops and Split layouts under View > Layout and the period bar, with a
  synchronized hover crosshair, floating latency readouts, and a resizable hop column.
- Hid the duplicate Round trip (RT) row by default across layouts, with a Show Round trip row
  switch under Settings > Display.
- Filled un-aggregated packet loss breaks in the main latency graph with full-height red blocks
  and widened loss-bar merging to avoid thin seams from probe timing jitter.
- Buffered bulk history writes with `BufWriter`, and updated dependencies including `egui` 0.38,
  `egui_plot` 0.39, `tray-icon` 0.28, `auto-launch` 0.6.1 and `windows-sys` 0.101.

## 0.2.10

- Dependency and security updates, including `tray-icon` 0.27 (`muda` 0.22), `rusqlite` 0.43,
  `rfd` 0.18, `cookie` 0.18.3, `uuid` 1.29.3 and Rust 1.100.

## 0.2.9

- Target tabs can be reordered by dragging, with animated tab movement.
- Restored graph zone tint and grid colours.

## 0.2.8

- Target tabs are tinted with their status colour and follow the Dark theme's tab and dropdown
  styling.
- Added a desktop notifications toggle in the period bar, off by default.
- Improved graph line and band contrast over latency zones.
- Opening a new target keeps the entry field empty while the controller catches up.
- On Windows, maximizing the window keeps its frame clear of the taskbar.

## 0.2.7

- Preserved the latency scale during total packet loss instead of collapsing it until replies
  resume.
- Improved PDF report table layout and pagination.
- Reduced per-frame graph allocations and skipped redundant display updates for MCP reads.

## 0.2.6

- Added straight and dot graph styles alongside the stepped style.
- Fixed copy and paste in text fields using the system clipboard.
- Fixed update restarts closing to the tray instead of exiting to install the update.

## 0.2.5

- Fixed transparency on Linux so the Dark theme's panels follow the transparency slider and
  show compositor blur behind them, matching Windows.

## 0.2.4

- Added a start-anyway option when launching a second instance while TracePlotter is already
  running.
- Made Dark the default theme and polished startup and menus.
- Made the available-update notice more visible.
- Kept jitter history stable as the graph scrolls across overlapping history windows.

## 0.2.3

- Faster startup: the window opens while settings and system fonts load in the background,
  saved history is shown before DNS resolution finishes (visible tab first), and tray and
  sign-in checks wait until the first frame is drawn.
- History reads start from the end of each day file and share a bounded set of workers across
  the interface and MCP requests.
- Closing a tab while its history is still loading now erases its history cleanly.
- Matched the Dark theme to MonoCode Native and removed the experimental Glass theme.

## 0.2.2

- Moved the available-update notice to the menu bar beside Help, with an Update now button that
  installs the signed update and restarts on Windows (or opens the releases page elsewhere).
- Update checks that find no newer version no longer show a status message.

## 0.2.1

### Fixes

- Hops show their host names again. A hop lost its name when its address changed or its tab was
  reopened, and a name already looked up was never put back.
- The whois window shows the abuse contact's address instead of the address range.

### Interface

- The whois window looks as it did before 0.2.0: the main facts in two columns, the full record
  folded away below them, and Copy record and Close buttons. It returns to its size when the
  record is folded again.
- The hop table and the latency legend sit on the same dark surface as the graphs, and the
  latency bars use the same good, slow and bad tints as the hop graph.
- The play and pause buttons in the summary are round. Play and resume are green, pause amber.
- The status dots in the tabs line up with the host names.

## 0.2.0

TracePlotter is now a fully native application. The interface is drawn with
[egui](https://www.egui.rs) straight on the GPU, in the same Rust program that probes. Tauri,
the webview and the Svelte and TypeScript interface are gone, and so is the npm build.

### What changes for you

- **No webview.** Windows no longer needs the WebView2 runtime, and the Linux packages no longer
  need WebKitGTK 4.1. The app needs only the system's graphics drivers, and X11 or Wayland on
  Linux. The AppImage no longer carries its own WebKitGTK.
- **Your session comes along.** On its first launch the new version reads the tabs, settings and
  layout that the previous version kept in its browser storage, checks them and saves them as
  `native-state.json`. Trace history, events, `background.json` and `window.json` keep their
  files and formats, and session IDs stay the same, so graphs continue where they left off. The
  old browser profile is read from a copy and left as it was. Close the previous version before
  starting the new one.
- **Two themes.** Glass, the new default, has charcoal panels, soft borders and green accents.
  Its Transparency slider lets the desktop show through, blurred on Windows 11 and on KDE
  Plasma under Wayland. Ink is the previous near-black look, now with stronger state colours.
  Both are under **Settings > Appearance** and apply at once.
- **The same features.** Traces, the hop table, latency and loss graphs, route changes, alerts,
  incident timelines, support reports, background monitoring with the tray, image and PDF
  export, updates and the MCP server for AI agents all work as in 0.1.13.

### Fixes

- The history slider keeps its handle at the live end while a trace has less history than
  the time span.
- Screenshots of the window no longer show a grey veil over it.
- The menu bar's hover highlight leaves room around the menu names.

### For developers

The Rust crate moved from `src-tauri/` to the repository root: code in `src/`, builds in
`target/`. `cargo native -- --demo` runs the app in demo mode and `cargo native-test` runs the
interface tests; Node.js is no longer needed. `PORTING.md` describes the move and the session
import in more detail.
