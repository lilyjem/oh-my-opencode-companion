# oh-my-opencode-companion

## Responsibility

Standalone Rust desktop companion showing live sessions as a shared animated office. The crate lives at the repository root, extracted with history from the plugin's former `companion/` directory. Runs as an accessory macOS app (invisible Dock) and visualizes agent activity through embedded sprite sheets.

## Design

The companion communicates with OpenCode host runtime via file-based state sharing (JSON files) and displays animated overlays for active agents:

- `src/app/office.rs` assigns seven permanent desks and four visitor desks across all publishers or one exact cwd. Council aliases share a resident seat. Visitors are keyed by publishing session, cwd, PID, agent and detail session ID, falling back to occurrence within that publisher. `intro` and `input` are not visitors. `src/app/office_scope.rs` filters the office independently of the preset target; the filter is not persisted.
- `src/app/office/reports.rs` compares active task IDs before reseating, falling back to counts when details are incomplete. It queues departures by desk, ignoring inactive reserved guests. `CompanionApp::sync_office` advances trips every frame and reseats guests from cached sessions on return. Invalid reads do not count as departures. Switching scope starts a new baseline.
- Agent tiles can expose live session model/variant metadata on hover; waiting-input uses an attention outline without changing the animation contract. Error attention is intentionally deferred until canonical terminal evidence is available.
- Each waiting-input request carries a monotonic attention generation; native informational attention deduplicates by session/generation so back-to-back questions cannot collapse into one notification. The plugin restores that generation/request fence across manager replacement; ordinary states reset the native request.
- Animated windows can be resized (S/M/L/XL presets), repositioned via drag-and-drop, and anchored to screen edges. Window-position persistence is dispatched off the egui thread with latest-write-wins generation fencing so shared-state lock contention cannot freeze animation or dragging.
- Right-click opens an independent native eframe viewport (rather than a tiny `egui::Area` inside the GIF window), using a compact scrollable body and header-only `StartDrag` handle with upper-right close control. The child is pre-rendered hidden and revealed using `ViewportCommand::Visible(true)`/Focus to avoid changing egui 0.29's recreation-prone `active` builder field. Windows opening freezes a physical desktop anchor and enumerates usable monitor areas once through `screen.rs`; the hidden child applies geometry using its own effective pixels-per-point and waits for the native rectangles and drawing area to settle before revealing. This avoids egui-winit 0.29's primary-monitor scaling of builder positions. Size is capped to the work area without a conflicting minimum-size constraint, and placement commands stop after reveal so manual dragging remains independent. The popup has searchable Active / All open / Known project views, full paths and a direct Project/Global preset selector with Inherit. The visible animation session remains independent of the editing target; preset navigation cannot move the root overlay. Known projects are a bounded history from real OpenCode instances, not a filesystem scan. The Rust UI sends typed scoped requests; only TypeScript validates and persists preset changes, including requests routed to remembered but inactive project directories. Pending request IDs fence acknowledgement/completion and rejection when the target manager exits.
- Project actions stay native and host-independent: open the published session cwd in the platform file manager or copy it through egui clipboard output. The opener is reaped off the UI thread; status is session-scoped, async completion never closes a later menu, and failures reuse the compact Open button instead of increasing menu height.
- Session state tracks window positions, sizes, and config per project directory using a hidden state file. Windows restoration checks saved rectangles against enumerated monitors (including negative origins) using egui's effective scale (native DPI times UI zoom) and uses a visible anchor when stale or off-screen; fallback does not overwrite the saved preference. The persisted x/y format is unchanged and does not record the scale at capture.
- `animations/office/` contains a 1500×1200 Cycles-rendered empty room (dim resting monitors, angled 3D role nameplates on all 11 desks, aligned chairs, high-contrast mechanical keyboards) and eleven cropped anti-aliased RGBA sheets (rendered with Cycles Holdout and transparent padding, sampled with `TextureOptions::LINEAR`). Each row contains five frames. The first two rows are normal work (glowing pastel monitor, typing hands) and rest (dim monitor, relaxed hands); residents have three more rows for two, three and four-or-more tasks with escalating typing energy and sweat drops at 4+. Furniture occlusion is baked into the alpha masks. `src/app/office/art.rs` defines the seat crops and back-to-front draw order, which differs from seat order where shadows overlap. Frames run forward and back at 250/150/120/95/75 ms for 0/1/2/3/4+ tasks before applying speed. If the camera or seating changes, update the crops and `src/app/office_view.rs` hover targets together.
- Working seats in `src/app/office_view.rs` render compact overhead Chinese role nameplates (with `×N` task counts kept as separate text galleys on multi-task seats), while idle residents keep a subtle hollow ring. `src/app/fonts.rs` safely probes and appends a system CJK fallback font to egui's proportional and monospace families at startup without displacing default Latin fonts.
- `animations/office/report/frames.json` indexes the transparent multi-page atlas (`page_000.png`–`page_002.png`, rendered with Cycles Holdout and feathered radial contact shadows, sampled with `TextureOptions::LINEAR`) at 12 fps. Seats 1–10 have 60 frames each. The lead replaces seat 0 for frames 24–41 of a trip. `src` is the atlas crop, `dst` is the destination on the 1500×1200 canvas, and `depth` is the insertion gap in `DRAW_ORDER`. All routes share the same reception point, so only one trip runs at a time.
- The legacy grid uses 72-frame JPEG sheets (12×6, 200×200 per frame) from `VIDEOS/*.mp4`.

## Flow

1. Companion reads OH_MY_OPENCODE_SLIM_COMPANION_SESSION_ID as the process that launched the singleton; display selection itself is activity-driven and may target any published live project.
2. Acquires a singleton lock via file-based coordination to prevent duplicate instances.
3. Loads embedded office PNGs and caches their textures. `src/gifs.rs` handles the legacy JPEG fallback.
4. Composites the in-scope sessions in one fixed-aspect window. Desk source indices map to publisher and task indices for hover details. All waiting publishers remain eligible for native attention. The launcher owns window placement independently of the office filter.
5. Persistent state stores window geometry, size, config per project directory in `$XDG_DATA_HOME/opencode/storage/oh-my-opencode-slim/companion-state.json` (XDG fallback: `~/.local/share`).

## Integration

- Acts as a UI visualization layer for OpenCode sessions, complementing the TS plugin.
- Injected into OpenCode runtime via OH_MY_OPENCODE_SLIM_COMPANION_SESSION_ID environment variable.
- `VIDEOS/` holds legacy MP4 source media. Release binaries embed the sheets from `animations/` via `include_bytes!` and never decode MP4s or open Blender files.
- Serves as the visual anchor for agent activity indicators in the oh-my-opencode-slim ecosystem.

## Build and release ownership

- Root `Cargo.toml`/`Cargo.lock` build `oh-my-opencode-slim-companion`; native runtime code remains in `src/`.
- `.github/workflows/companion-ci.yml` checks root-crate formatting/tests on Linux and native tests on Windows, plus dependency-free Node helper tests.
- `companion-auto-release.yml` requests automatic mode without precomputing a version or holding an outer lock. The reusable release workflow plans with `scripts/plan-companion-release.mjs` only after acquiring the publication lock shared with manual releases. Preparation resolves the current default-branch source and pins its SHA/version for all build/publication jobs. Unchanged complete releases skip both; drift or an incomplete/missing release advances one immutable patch; API failures stop automation.
- `companion-release.yml` builds the native five-platform matrix, stamps root Cargo versions with `scripts/prepare-companion-release.mjs`, and publishes new `companion-vX.Y.Z` tags/archives only. Partial manual builds remain workflow artifacts. Existing tags/assets cannot be replaced.
- `scripts/verify-companion-source.mjs` ignores only crate-version drift; `scripts/check-companion-release.mjs` validates supported targets and published archive completeness with fail-closed API lookups. `scripts/*.test.mjs` cover these helpers without network requests.
- Plugin downloads, manifest/checksum synchronization, and TS lifecycle/configuration remain in `alvinunreal/oh-my-opencode-slim`. There is no plugin synchronization stage in this repository. See `README.md` for build/release/protocol contracts.

## Shared-state locking

`state.rs` recovers abandoned `companion-state.json.lock` directories after a bounded stale interval. Native window-position writes run on a background worker, while the UI keeps the latest position in memory until the shared state reflects it. This prevents the previous one-second UI stall when a state writer was blocked.

## Popup regression coverage

`src/app/popup_tests.rs` drives the production menu through real egui parent/child frames with a thread-isolated immediate renderer. It checks hidden rendering, an ordered reveal/focus pair only after preparation and Windows geometry readiness, close/reopen state reset, primary-press-only header dragging (including a new drag after a consumed release), the separate close hit area, and root-window command isolation in both native and embedded modes. Windows placement fixtures cover negative and positive monitor offsets, different root/child DPI scales, UI zoom, work-area edges, constrained sizes with a published preset catalog and long names, and independent movement after reveal. These tests cover egui state and emitted commands; physical Windows/macOS/Linux smoke still verifies compositor-visible flashing, cross-monitor movement and native pointer release.

## Windows native dragging

`src/window_drag.rs` repairs the `WM_NCLBUTTONDOWN` caption message posted by winit 0.30.13, which passes a stack `POINTS` address where Win32 expects packed signed screen coordinates. The Windows event-loop message hook in `main.rs` copies the message, packs its recorded `MSG.pt` coordinates, dispatches the copy once, and suppresses the original. It never dereferences the faulty payload or reposts it; winit retains ownership of capture and native drag bookkeeping. Other messages pass through unchanged. This applies to both the root animation and popup header.

Portable tests verify signed coordinate packing. Windows CI also runs invisible message-only window tests that verify the corrected payload reaches a real window procedure exactly once, the original message stays untouched, and unrelated messages are not intercepted. These tests do not simulate an interactive move between physical displays.
