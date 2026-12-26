use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};
use std::time::Duration;

use eframe::egui;

use crate::state::{write_project_window_position, WindowPositionState};

pub(super) const GAP: f32 = 10.0;
pub(super) const SURFACE_INSET: f32 = 1.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct WindowGeometryKey {
    pub(super) session_id: String,
    pub(super) project_key: String,
    pub(super) position: String,
    pub(super) custom_x: Option<i32>,
    pub(super) custom_y: Option<i32>,
    pub(super) size_px: u32,
    pub(super) cols: u32,
    pub(super) rows: u32,
    pub(super) screen_w: u32,
    pub(super) screen_h: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ConfigKey {
    pub(super) position: String,
    pub(super) size: String,
    pub(super) gif_pack: String,
    pub(super) loop_style: String,
    pub(super) speed_bits: u32,
}

pub(super) fn should_apply_geometry(
    dragging: bool,
    applied: Option<&WindowGeometryKey>,
    next: &WindowGeometryKey,
) -> bool {
    !dragging && applied != Some(next)
}
pub(super) fn grid_cols(n: usize) -> usize {
    match n {
        0 | 1 => 1,
        2..=4 => 2,
        _ => 3,
    }
}

pub(super) fn grid_dims(n: usize) -> (usize, usize) {
    let n = n.max(1);
    let cols = grid_cols(n);
    let rows = n.div_ceil(cols);
    (cols, rows)
}

pub(super) fn window_size(cell: f32, cols: usize, rows: usize) -> [f32; 2] {
    [cell * cols as f32, cell * rows as f32]
}

pub(crate) fn office_window_size(cell: f32) -> [f32; 2] {
    [cell * 3.0, cell * 12.0 / 5.0]
}

pub(super) fn session_layout(
    office_mode: bool,
    cell: f32,
    agent_count: usize,
) -> ([f32; 2], usize, usize) {
    if office_mode {
        // Fixed 5:4 canvas. Zero columns/rows keep the geometry key distinct
        // from any variable grid layout using the same size preset.
        (office_window_size(cell), 0, 0)
    } else {
        let (cols, rows) = grid_dims(agent_count.max(1));
        (window_size(cell, cols, rows), cols, rows)
    }
}

pub(super) fn surface_rect(win_w: f32, win_h: f32) -> egui::Rect {
    egui::Rect::from_min_max(
        egui::pos2(SURFACE_INSET, SURFACE_INSET),
        egui::pos2(win_w - SURFACE_INSET, win_h - SURFACE_INSET),
    )
}

pub(super) fn waiting_outline_rect(win_w: f32, win_h: f32) -> egui::Rect {
    surface_rect(win_w, win_h).shrink(1.0)
}

pub(super) fn handle_drag_start(
    ctx: &egui::Context,
    menu_open: bool,
    project_key: &str,
    drag_project_key: &mut Option<String>,
) {
    if !menu_open && ctx.input(|i| i.pointer.primary_pressed()) {
        *drag_project_key = Some(project_key.to_owned());
        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
}

pub(super) fn persist_window_position_async(
    state_path: std::path::PathBuf,
    project_key: String,
    position: WindowPositionState,
    generation: Arc<AtomicU64>,
    write_generation: u64,
) {
    std::thread::spawn(move || {
        for _ in 0..6 {
            if generation.load(Ordering::Acquire) != write_generation {
                return;
            }
            match write_project_window_position(&state_path, &project_key, position) {
                Ok(()) => return,
                Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(250));
                }
                Err(err) => {
                    crate::log::debug(format!(
                        "window position write failed project={project_key:?}: {err}"
                    ));
                    return;
                }
            }
        }
        crate::log::debug(format!(
            "window position write timed out project={project_key:?}"
        ));
    });
}

pub(crate) fn place_window(position: &str, screen: [f32; 2], win: [f32; 2]) -> [f32; 2] {
    let (screen_w, screen_h) = (screen[0], screen[1]);
    let (win_w, win_h) = (win[0], win[1]);
    let (x, y) = match position {
        "bottom-left" => (GAP, screen_h - win_h - GAP),
        "top-right" => (screen_w - win_w - GAP, GAP),
        "top-left" => (GAP, GAP),
        _ => (screen_w - win_w - GAP, screen_h - win_h - GAP),
    };
    let x_max = (screen_w - win_w - GAP).max(GAP);
    let y_max = (screen_h - win_h - GAP).max(GAP);
    [x.clamp(GAP, x_max), y.clamp(GAP, y_max)]
}

pub(super) fn clamp_window_position(pos: [f32; 2], screen: [f32; 2], win: [f32; 2]) -> [f32; 2] {
    let x_max = (screen[0] - win[0] - GAP).max(GAP);
    let y_max = (screen[1] - win[1] - GAP).max(GAP);
    [pos[0].clamp(GAP, x_max), pos[1].clamp(GAP, y_max)]
}

pub(super) fn restore_window_position(pos: [f32; 2], screen: [f32; 2], win: [f32; 2]) -> [f32; 2] {
    // egui 0.29 exposes monitor size but not monitor origin. If a saved native
    // position is outside origin-zero bounds, it may be on a secondary monitor
    // with a positive or negative origin. Preserve it instead of snapping it
    // back to the primary monitor.
    if 0.0 <= pos[0] && pos[0] < screen[0] && 0.0 <= pos[1] && pos[1] < screen[1] {
        clamp_window_position(pos, screen, win)
    } else {
        pos
    }
}

#[cfg(any(target_os = "windows", test))]
pub(super) fn visible_on_monitor(
    position: [f32; 2],
    size: [f32; 2],
    pixels_per_point: f32,
    monitors: &[[f32; 4]],
) -> bool {
    if !position
        .iter()
        .chain(size.iter())
        .all(|value| value.is_finite())
        || !pixels_per_point.is_finite()
        || pixels_per_point <= 0.0
        || size[0] <= 0.0
        || size[1] <= 0.0
    {
        return false;
    }

    // egui viewport geometry is in logical points; Win32 EnumDisplayMonitors
    // returns physical virtual-desktop coordinates, including negative origins.
    let x = position[0] * pixels_per_point;
    let y = position[1] * pixels_per_point;
    let width = size[0] * pixels_per_point;
    let height = size[1] * pixels_per_point;
    let min_visible_w = width.min(48.0 * pixels_per_point);
    let min_visible_h = height.min(48.0 * pixels_per_point);

    monitors.iter().any(|rect| {
        let overlap_w = (x + width).min(rect[2]) - x.max(rect[0]);
        let overlap_h = (y + height).min(rect[3]) - y.max(rect[1]);
        overlap_w >= min_visible_w && overlap_h >= min_visible_h
    })
}

#[cfg(any(target_os = "windows", test))]
pub(super) fn saved_position_on_monitors(
    ctx: &egui::Context,
    position: [f32; 2],
    size: [f32; 2],
    monitors: &[[f32; 4]],
) -> Option<[f32; 2]> {
    // Match the effective scale egui-winit uses for outer_rect and OuterPosition,
    // including UI zoom as well as the native monitor's DPI scale.
    let pixels_per_point = ctx.pixels_per_point();
    visible_on_monitor(position, size, pixels_per_point, monitors).then_some(position)
}

pub(super) fn validated_saved_window_position(
    ctx: &egui::Context,
    position: [f32; 2],
    screen: [f32; 2],
    size: [f32; 2],
) -> Option<[f32; 2]> {
    if !position.iter().all(|value| value.is_finite()) {
        return None;
    }

    #[cfg(target_os = "windows")]
    {
        let monitors = crate::screen::monitor_rects_physical()?;
        let _ = screen;
        saved_position_on_monitors(ctx, position, size, &monitors)
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = ctx;
        Some(restore_window_position(position, screen, size))
    }
}

pub(super) fn stack_window_position(
    position: [f32; 2],
    anchor: &str,
    rank: usize,
    screen: [f32; 2],
    win: [f32; 2],
) -> [f32; 2] {
    let offset = (rank.min(8) as f32) * 18.0;
    let stacked = match anchor {
        "bottom-left" => [position[0] + offset, position[1] - offset],
        "top-right" => [position[0] - offset, position[1] + offset],
        "top-left" => [position[0] + offset, position[1] + offset],
        _ => [position[0] - offset, position[1] - offset],
    };
    clamp_window_position(stacked, screen, win)
}

pub(super) fn cell_rects(agents: usize, cols: usize, rows: usize, cell: f32) -> Vec<egui::Rect> {
    let mut rects = Vec::with_capacity(agents);
    let full_rows = agents / cols;
    let remainder = agents % cols;

    for row in 0..full_rows {
        for col in 0..cols {
            rects.push(egui::Rect::from_min_size(
                egui::pos2(col as f32 * cell, row as f32 * cell),
                egui::vec2(cell, cell),
            ));
        }
    }

    if remainder > 0 {
        let x_offset = (cols - remainder) as f32 * cell / 2.0;
        for col in 0..remainder {
            rects.push(egui::Rect::from_min_size(
                egui::pos2(x_offset + col as f32 * cell, full_rows as f32 * cell),
                egui::vec2(cell, cell),
            ));
        }
    }

    let _ = rows;
    rects
}
