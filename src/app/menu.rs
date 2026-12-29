use eframe::egui;

use super::{
    office_scope, project_display_name, project_session_indices, session_activity_rank,
    DEFAULT_SIZE, SIZE_KEY, SIZE_PRESETS,
};
use crate::state::{CompanionKnownProject, CompanionPresetState, SessionInfo};

pub(super) const POPUP_W: f32 = 352.0;
pub(super) const POPUP_H: f32 = 396.0;
pub(super) const MENU_OPEN_KEY: &str = "companion_menu_open";
pub(super) const MENU_POS_KEY: &str = "companion_menu_pos";
pub(super) const MENU_POPUP_PLACEMENT_KEY: &str = "companion_menu_popup_placement";
pub(super) const MENU_PROJECT_QUERY_KEY: &str = "companion_menu_project_query";
pub(super) const MENU_SHOW_KNOWN_KEY: &str = "companion_menu_show_known";
pub(super) const MENU_POPUP_FOCUSED_KEY: &str = "companion_menu_popup_focused";
pub(super) const MENU_POPUP_PREPARED_KEY: &str = "companion_menu_popup_prepared";
pub(super) const MENU_POPUP_REVEALED_KEY: &str = "companion_menu_popup_revealed";
pub(super) const PRESET_SCOPE_GLOBAL_KEY: &str = "companion_preset_scope_global";
pub(super) const PROJECT_OPEN_PENDING_KEY: &str = "companion_project_open_pending";
pub(super) const PROJECT_OPEN_ERROR_KEY: &str = "companion_project_open_error";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PresetScope {
    Project,
    Global,
}

impl PresetScope {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Project => "project",
            Self::Global => "global",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PresetMenuAction {
    pub(super) scope: PresetScope,
    pub(super) preset: Option<String>,
    pub(super) inherit: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum CompanionMenuAction {
    OfficeChanged,
    SelectProject(String),
    SelectKnownProject(String),
    SelectPreset(PresetMenuAction),
}

pub(super) fn has_scoped_preset_state(state: &CompanionPresetState) -> bool {
    state.effective.is_some()
        || state.project.is_some()
        || state.global.is_some()
        || !state.project_available.is_empty()
        || !state.global_available.is_empty()
}

pub(super) fn project_catalog(state: &CompanionPresetState) -> &[String] {
    if state.project_available.is_empty() && !has_scoped_preset_state(state) {
        &state.available
    } else {
        &state.project_available
    }
}

pub(super) fn project_current(state: &CompanionPresetState) -> Option<&str> {
    if has_scoped_preset_state(state) {
        state.project.as_deref()
    } else {
        state.current.as_deref()
    }
}

pub(super) fn preset_request_completed(sessions: &[SessionInfo], request_id: &str) -> bool {
    sessions.iter().any(|session| {
        session
            .preset
            .as_ref()
            .and_then(|preset| preset.last_request_id.as_deref())
            == Some(request_id)
    })
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct PendingPresetRequest {
    pub(super) request_id: String,
    pub(super) session_id: String,
}

pub(super) fn pending_preset_request_should_clear(
    sessions: &[SessionInfo],
    pending: &PendingPresetRequest,
) -> bool {
    preset_request_completed(sessions, &pending.request_id)
        || !sessions
            .iter()
            .any(|session| session.session_id == pending.session_id)
}

pub(super) fn open_project_directory(path: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let status = std::process::Command::new("explorer.exe")
            .arg(path)
            .status()
            .map_err(|err| err.to_string())?;
        return if status.success() {
            Ok(())
        } else {
            Err(format!("file manager exited with {status}"))
        };
    }

    #[cfg(target_os = "macos")]
    {
        let status = std::process::Command::new("open")
            .arg(path)
            .status()
            .map_err(|err| err.to_string())?;
        return if status.success() {
            Ok(())
        } else {
            Err(format!("file manager exited with {status}"))
        };
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let status = std::process::Command::new("xdg-open")
            .arg(path)
            .status()
            .map_err(|err| err.to_string())?;
        return if status.success() {
            Ok(())
        } else {
            Err(format!("file manager exited with {status}"))
        };
    }

    #[allow(unreachable_code)]
    Err("opening project folders is not supported on this platform".to_string())
}

pub(super) fn project_open_pending_id(session_id: &str) -> egui::Id {
    egui::Id::new((PROJECT_OPEN_PENDING_KEY, session_id))
}

pub(super) fn project_open_error_id(session_id: &str) -> egui::Id {
    egui::Id::new((PROJECT_OPEN_ERROR_KEY, session_id))
}

pub(super) fn start_project_directory_open(ctx: &egui::Context, session_id: &str, path: &str) {
    let pending_id = project_open_pending_id(session_id);
    let error_id = project_open_error_id(session_id);
    ctx.data_mut(|d| {
        d.insert_temp(pending_id, true);
        d.insert_temp(error_id, String::new());
    });

    let ctx_for_thread = ctx.clone();
    let path = path.to_string();
    let worker_path = path.clone();
    let spawn_result = std::thread::Builder::new()
        .name("companion-project-open".to_string())
        .spawn(move || {
            let result = open_project_directory(&worker_path);
            if let Err(err) = &result {
                crate::log::debug(format!(
                    "open project folder failed path={worker_path:?}: {err}"
                ));
            }
            ctx_for_thread.data_mut(|d| {
                d.insert_temp(pending_id, false);
                d.insert_temp(
                    error_id,
                    result
                        .err()
                        .map(|err| format!("打开失败：{err}"))
                        .unwrap_or_default(),
                );
            });
            ctx_for_thread.request_repaint();
        });

    if let Err(err) = spawn_result {
        crate::log::debug(format!(
            "open project folder worker failed path={path:?}: {err}"
        ));
        ctx.data_mut(|d| {
            d.insert_temp(pending_id, false);
            d.insert_temp(error_id, format!("打开失败：{err}"));
        });
    }
}

pub(super) fn open_companion_menu(ctx: &egui::Context, cursor: egui::Pos2) {
    #[cfg(target_os = "windows")]
    let monitors = Some(crate::screen::monitor_work_areas_physical().unwrap_or_default());
    #[cfg(not(target_os = "windows"))]
    let monitors: Option<Vec<[f32; 4]>> = None;
    open_companion_menu_with_monitors(ctx, cursor, monitors.as_deref());
}

#[derive(Clone, Copy, Debug)]
pub(super) struct PopupPlacement {
    anchor_pixels: egui::Pos2,
    monitor_pixels: Option<[f32; 4]>,
}

impl PopupPlacement {
    fn new(anchor_pixels: egui::Pos2, monitors: &[[f32; 4]]) -> Self {
        // Work areas exclude taskbars. A click in that excluded strip still
        // belongs near this monitor, so choose the nearest work area.
        let monitor_pixels = monitors
            .iter()
            .filter(|rect| {
                rect.iter().all(|coordinate| coordinate.is_finite())
                    && rect[0] < rect[2]
                    && rect[1] < rect[3]
            })
            .min_by(|a, b| {
                let distance = |rect: &[f32; 4]| {
                    let closest = egui::pos2(
                        anchor_pixels.x.clamp(rect[0], rect[2]),
                        anchor_pixels.y.clamp(rect[1], rect[3]),
                    );
                    anchor_pixels.distance_sq(closest)
                };
                distance(a).total_cmp(&distance(b))
            })
            .copied();
        Self {
            anchor_pixels,
            monitor_pixels,
        }
    }

    fn geometry(&self, pixels_per_point: f32) -> (egui::Pos2, egui::Vec2) {
        let mut size = egui::vec2(POPUP_W, POPUP_H);
        let mut position = self.anchor_pixels / pixels_per_point;
        if let Some(rect) = self.monitor_pixels {
            let gap = 8.0;
            size.x = size
                .x
                .min(((rect[2] - rect[0]) / pixels_per_point - 2.0 * gap).max(1.0));
            size.y = size
                .y
                .min(((rect[3] - rect[1]) / pixels_per_point - 2.0 * gap).max(1.0));
            let left = rect[0] / pixels_per_point + gap;
            let top = rect[1] / pixels_per_point + gap;
            let right = (rect[2] / pixels_per_point - size.x - gap).max(left);
            let bottom = (rect[3] / pixels_per_point - size.y - gap).max(top);
            position.x = position.x.clamp(left, right);
            position.y = position.y.clamp(top, bottom);
        }
        (position, size)
    }

    fn prepare(&self, ctx: &egui::Context) -> bool {
        let pixels_per_point = ctx.pixels_per_point();
        let (position, size) = self.geometry(pixels_per_point);
        let (outer_rect, inner_rect) =
            ctx.input(|input| (input.viewport().outer_rect, input.viewport().inner_rect));
        let (Some(outer_rect), Some(inner_rect)) = (outer_rect, inner_rect) else {
            return false;
        };

        // Native rectangles are rounded to whole physical pixels. Use the
        // child's effective scale (including egui zoom), never the root's.
        let matches = |delta: egui::Vec2| (delta * pixels_per_point).abs().max_elem() <= 1.0;
        let position_ready = matches(outer_rect.min - position);
        let size_ready = matches(inner_rect.size() - size);
        if !size_ready {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        }
        if !position_ready {
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(position));
        }
        // A command issued in this frame is applied after painting. Wait for
        // the native geometry and the canvas to report the final size before
        // revealing the frame painted at that geometry.
        position_ready && size_ready && matches(ctx.screen_rect().size() - size)
    }
}

pub(super) fn open_companion_menu_with_monitors(
    ctx: &egui::Context,
    cursor: egui::Pos2,
    monitors: Option<&[[f32; 4]]>,
) {
    let origin = ctx
        .input(|input| input.viewport().inner_rect.or(input.viewport().outer_rect))
        .map(|rect| rect.min)
        .unwrap_or(egui::Pos2::ZERO);
    let position = origin + cursor.to_vec2();
    let placement =
        monitors.map(|monitors| PopupPlacement::new(position * ctx.pixels_per_point(), monitors));
    if let Some(placement) = placement {
        crate::log::debug(format!("popup opening placement={placement:?}"));
    }
    ctx.data_mut(|data| {
        // Freeze the opening anchor; later root movement must not move the
        // menu, including after its header has been dragged independently.
        data.insert_temp(egui::Id::new(MENU_POS_KEY), [position.x, position.y]);
        data.remove::<PopupPlacement>(egui::Id::new(MENU_POPUP_PLACEMENT_KEY));
        if let Some(placement) = placement {
            data.insert_temp(egui::Id::new(MENU_POPUP_PLACEMENT_KEY), placement);
        }
        data.insert_temp(egui::Id::new(MENU_OPEN_KEY), true);
        data.insert_temp(egui::Id::new(MENU_POPUP_FOCUSED_KEY), false);
        // Each opening starts with a hidden child, including after focus loss.
        data.insert_temp(egui::Id::new(MENU_POPUP_PREPARED_KEY), false);
        data.insert_temp(egui::Id::new(MENU_POPUP_REVEALED_KEY), false);
    });
}

pub(super) fn companion_popup_builder(
    position: Option<egui::Pos2>,
    prepared: bool,
) -> egui::ViewportBuilder {
    let mut builder = egui::ViewportBuilder::default()
        .with_title("伴侣设置")
        .with_inner_size([POPUP_W, POPUP_H])
        .with_decorations(false)
        .with_resizable(false)
        .with_always_on_top()
        .with_active(false);
    if let Some(position) = position {
        builder = builder
            .with_position(position)
            .with_min_inner_size([POPUP_W, POPUP_H]);
    }
    // On Windows egui-winit 0.29 interprets builder positions first with the
    // primary monitor's scale, then with the new child's scale. Position the
    // hidden child explicitly once its own scale is observed instead. Omit a
    // minimum size there so the popup can fit a small/high-DPI work area.

    // egui 0.29 recreates a viewport if its 'active' builder field changes.
    // Create it hidden, then reveal with an explicit command after rendering.
    // Never set visible=true in the builder, which also has an older patch bug
    // comparing visibility against the 'active' rather than 'visible' field.
    if prepared {
        builder
    } else {
        builder.with_visible(false)
    }
}

pub(super) fn render_companion_menu(
    ctx: &egui::Context,
    sessions: &[SessionInfo],
    known_projects: &[CompanionKnownProject],
    target: &SessionInfo,
    preset_pending: bool,
    mut office_project: Option<&mut Option<String>>,
) -> Option<CompanionMenuAction> {
    let open = ctx.data(|d| {
        d.get_temp::<bool>(egui::Id::new(MENU_OPEN_KEY))
            .unwrap_or(false)
    });
    if !open {
        return None;
    }

    let menu_pos: [f32; 2] = ctx.data(|d| {
        d.get_temp(egui::Id::new(MENU_POS_KEY))
            .unwrap_or([20.0, 20.0])
    });
    let placement =
        ctx.data(|data| data.get_temp::<PopupPlacement>(egui::Id::new(MENU_POPUP_PLACEMENT_KEY)));
    let popup_position = placement
        .is_none()
        .then(|| egui::pos2(menu_pos[0], menu_pos[1]));
    let mut selected: Option<CompanionMenuAction> = None;
    let mut geometry_pending = false;
    let popup_prepared = ctx.data(|data| {
        data.get_temp::<bool>(egui::Id::new(MENU_POPUP_PREPARED_KEY))
            .unwrap_or(false)
    });

    // Native eframe viewport: no clipping to the GIF-sized root viewport,
    // no WindowGeometryKey updates, and readable independent menu controls.
    ctx.show_viewport_immediate(
        egui::ViewportId::from_hash_of("companion-controls"),
        companion_popup_builder(popup_position, popup_prepared),
        |popup_ctx, viewport_class| {
            let revealed = ctx.data(|data| {
                data.get_temp::<bool>(egui::Id::new(MENU_POPUP_REVEALED_KEY))
                    .unwrap_or(false)
            });
            // Hiding a reused HWND can cause focus loss during preparation.
            // Only focus observed after reveal can arm native dismissal.
            let track_focus = revealed || matches!(viewport_class, egui::ViewportClass::Embedded);
            let was_focused = ctx.data(|data| {
                data.get_temp::<bool>(egui::Id::new(MENU_POPUP_FOCUSED_KEY))
                    .unwrap_or(false)
            });
            let focused = popup_ctx.input(|input| input.viewport().focused);
            if track_focus && focused == Some(true) {
                ctx.data_mut(|data| {
                    data.insert_temp(egui::Id::new(MENU_POPUP_FOCUSED_KEY), true);
                });
            }
            let should_close = popup_ctx.input(|input| {
                input.key_pressed(egui::Key::Escape)
                    || input.viewport().close_requested()
                    || (track_focus && was_focused && focused == Some(false))
            });
            if should_close {
                ctx.data_mut(|d| d.insert_temp(egui::Id::new(MENU_OPEN_KEY), false));
                return;
            }

            popup_ctx.set_theme(egui::Theme::Dark);
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::none()
                        .fill(egui::Color32::from_rgb(25, 25, 29))
                        .inner_margin(egui::Margin::same(12.0)),
                )
                .show(popup_ctx, |ui| {
                    let available = ui.available_width();
                    ui.horizontal(|ui| {
                        // Keep most of the header as a drag handle, excluding
                        // the close control at the right edge.
                        // Text selection adds click sensing and delays dragging;
                        // native drag must start on the primary press (#1219).
                        let handle = ui
                            .add_sized(
                                [(available - 40.0).max(100.0), 28.0],
                                egui::Label::new(
                                    egui::RichText::new("伴侣设置")
                                        .size(16.0)
                                        .strong(),
                                )
                                .selectable(false)
                                .sense(egui::Sense::drag()),
                            )
                            .on_hover_text("拖动标题栏移动窗口");
                        // Native dragging may consume the release, leaving egui's
                        // dragged-widget state stale. A fresh press must still work.
                        if handle.contains_pointer()
                            && popup_ctx.input(|input| input.pointer.primary_pressed())
                            && matches!(viewport_class, egui::ViewportClass::Immediate)
                        {
                            popup_ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                        }
                        if ui
                            .add_sized([28.0, 28.0], egui::Button::new("×"))
                            .on_hover_text("关闭面板")
                            .clicked()
                        {
                            ctx.data_mut(|data| {
                                data.insert_temp(egui::Id::new(MENU_OPEN_KEY), false);
                            });
                        }
                    });
                    ui.separator();

                    // Compact fixed-size viewport; scroll contents rather than
                    // allocating a tall blank panel or clipping error states.
                    egui::ScrollArea::vertical()
                        .id_salt("companion-controls-body")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if let Some(project) = office_project.as_deref_mut() {
                                let previous = project.clone();
                                office_scope::picker(ui, sessions, project);
                                if *project != previous {
                                    selected = Some(CompanionMenuAction::OfficeChanged);
                                }
                            }
                            ui.label(egui::RichText::new("预设目标").strong());
                            let mut view = ctx
                                .data(|d| d.get_temp::<u8>(egui::Id::new(MENU_SHOW_KNOWN_KEY)))
                                .unwrap_or(0);
                            ui.horizontal(|ui| {
                                ui.selectable_value(&mut view, 0, "活跃");
                                ui.selectable_value(&mut view, 1, "已打开");
                                ui.selectable_value(&mut view, 2, "历史项目");
                            });
                            ctx.data_mut(|d| {
                                d.insert_temp(egui::Id::new(MENU_SHOW_KNOWN_KEY), view);
                            });

                            let mut query: String = ctx
                                .data(|d| d.get_temp(egui::Id::new(MENU_PROJECT_QUERY_KEY)))
                                .unwrap_or_default();
                            ui.add(
                                egui::TextEdit::singleline(&mut query)
                                    .hint_text("搜索项目名或路径"),
                            );
                            ctx.data_mut(|d| {
                                d.insert_temp(egui::Id::new(MENU_PROJECT_QUERY_KEY), query.clone());
                            });

                            let mut matches = 0;
                            egui::ScrollArea::vertical()
                                .id_salt("companion-project-list")
                                .max_height(104.0)
                                .show(ui, |ui| {
                                    if view == 2 {
                                        for known in known_projects.iter().rev() {
                                            let name = project_display_name(&known.cwd);
                                            if !query.trim().is_empty()
                                                && !name
                                                    .to_lowercase()
                                                    .contains(&query.to_lowercase())
                                                && !known
                                                    .cwd
                                                    .to_lowercase()
                                                    .contains(&query.to_lowercase())
                                            {
                                                continue;
                                            }
                                            matches += 1;
                                            let live = project_session_indices(sessions)
                                                .into_iter()
                                                .map(|index| &sessions[index])
                                                .find(|session| session.cwd == known.cwd);
                                            let label =
                                                if live.is_some() { "已打开" } else { "历史记录" };
                                            if ui
                                                .selectable_label(
                                                    target.cwd == known.cwd,
                                                    format!("{name}  ·  {label}"),
                                                )
                                                .on_hover_text(&known.cwd)
                                                .clicked()
                                            {
                                                selected = Some(match live {
                                                    Some(live) => {
                                                        CompanionMenuAction::SelectProject(
                                                            live.session_id.clone(),
                                                        )
                                                    }
                                                    None => {
                                                        CompanionMenuAction::SelectKnownProject(
                                                            known.cwd.clone(),
                                                        )
                                                    }
                                                });
                                            }
                                            ui.label(
                                                egui::RichText::new(&known.cwd)
                                                    .size(11.0)
                                                    .color(egui::Color32::GRAY),
                                            );
                                        }
                                    }
                                    for index in project_session_indices(sessions) {
                                        if view == 2 {
                                            continue;
                                        }
                                        let project = &sessions[index];
                                        let active = session_activity_rank(project) > 0;
                                        if view == 0 && !active {
                                            continue;
                                        }
                                        let name = project_display_name(&project.cwd);
                                        if !query.trim().is_empty()
                                            && !name.to_lowercase().contains(&query.to_lowercase())
                                            && !project
                                                .cwd
                                                .to_lowercase()
                                                .contains(&query.to_lowercase())
                                        {
                                            continue;
                                        }
                                        matches += 1;
                                        let status = if project.status == "waiting-input" {
                                            "等待输入"
                                        } else if active {
                                            "工作中"
                                        } else {
                                            "空闲"
                                        };
                                        if ui
                                            .selectable_label(
                                                project.session_id == target.session_id,
                                                format!("{name}  ·  {status}"),
                                            )
                                            .on_hover_text(&project.cwd)
                                            .clicked()
                                        {
                                            selected = Some(CompanionMenuAction::SelectProject(
                                                project.session_id.clone(),
                                            ));
                                        }
                                        ui.label(
                                            egui::RichText::new(&project.cwd)
                                                .size(11.0)
                                                .color(egui::Color32::GRAY),
                                        );
                                    }
                                });
                            if matches == 0 {
                                ui.label(
                                    egui::RichText::new("当前视图下没有匹配的项目。")
                                        .color(egui::Color32::GRAY),
                                );
                            }

                            ui.separator();
                            ui.label(
                                egui::RichText::new(format!(
                                    "正在编辑：{}",
                                    project_display_name(&target.cwd)
                                ))
                                .strong(),
                            );
                            let mut scope = if ctx.data(|d| {
                                d.get_temp::<bool>(egui::Id::new(PRESET_SCOPE_GLOBAL_KEY))
                                    .unwrap_or(false)
                            }) {
                                PresetScope::Global
                            } else {
                                PresetScope::Project
                            };
                            ui.horizontal(|ui| {
                                ui.label("作用范围：");
                                ui.selectable_value(&mut scope, PresetScope::Project, "当前项目");
                                ui.selectable_value(&mut scope, PresetScope::Global, "全局");
                            });
                            ctx.data_mut(|d| {
                                d.insert_temp(
                                    egui::Id::new(PRESET_SCOPE_GLOBAL_KEY),
                                    scope == PresetScope::Global,
                                );
                            });

                            if target.status == "unavailable" {
                                ui.colored_label(
                                egui::Color32::LIGHT_RED,
                                "所选项目已关闭，请选择一个已打开的项目以编辑预设。",
                            );
                            }
                            if target.status == "offline" {
                                ui.label(
                                    egui::RichText::new(
                                        "历史项目 · 预设列表可能不是最新",
                                    )
                                    .size(11.0)
                                    .color(egui::Color32::YELLOW),
                                );
                            }
                            if let Some(preset_state) = &target.preset {
                                let current = match scope {
                                    PresetScope::Project => {
                                        project_current(preset_state).unwrap_or("继承全局")
                                    }
                                    PresetScope::Global => {
                                        preset_state.global.as_deref().unwrap_or("无")
                                    }
                                };
                                ui.add_enabled_ui(!preset_pending, |ui| {
                                    let combo_width = ui.available_width();
                                    let menu_inner_width = (combo_width
                                        - egui::Frame::popup(ui.style()).total_margin().sum().x)
                                        .max(0.0);
                                    egui::ComboBox::from_id_salt("companion-preset-combobox")
                                        .selected_text(current)
                                        .width(combo_width)
                                        .truncate()
                                        .show_ui(ui, |ui| {
                                            // A previously opened catalog caches its width.
                                            // Let it shrink with the current popup's cap.
                                            ui.set_max_width(menu_inner_width.min(ui.available_width()));
                                            // ComboBox defaults its catalog to Extend;
                                            // wrap full names within the popup width.
                                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                                            if scope == PresetScope::Project
                                                && ui
                                                    .selectable_label(
                                                        project_current(preset_state).is_none(),
                                                        "继承全局",
                                                    )
                                                    .clicked()
                                            {
                                                selected = Some(CompanionMenuAction::SelectPreset(
                                                    PresetMenuAction {
                                                        scope,
                                                        preset: None,
                                                        inherit: true,
                                                    },
                                                ));
                                            }
                                            let choices = match scope {
                                                PresetScope::Project => {
                                                    project_catalog(preset_state)
                                                }
                                                PresetScope::Global => {
                                                    &preset_state.global_available
                                                }
                                            };
                                            for name in choices {
                                                let is_active = match scope {
                                                    PresetScope::Project => {
                                                        project_current(preset_state) == Some(name)
                                                    }
                                                    PresetScope::Global => {
                                                        preset_state.global.as_deref() == Some(name)
                                                    }
                                                };
                                                if ui.selectable_label(is_active, name).clicked() {
                                                    selected =
                                                        Some(CompanionMenuAction::SelectPreset(
                                                            PresetMenuAction {
                                                                scope,
                                                                preset: Some(name.clone()),
                                                                inherit: false,
                                                            },
                                                        ));
                                                }
                                            }
                                        })
                                        .response
                                        .on_hover_text(current);
                                });
                                if let Some(message) = preset_state.message.as_deref() {
                                    ui.label(egui::RichText::new(message).size(11.0));
                                } else if preset_pending {
                                    ui.label("正在应用预设…");
                                }
                            } else {
                                ui.label("该项目尚未上报预设状态。");
                            }

                            ui.separator();
                            let size = ctx.data(|d| {
                                d.get_temp::<f32>(egui::Id::new(SIZE_KEY))
                                    .unwrap_or(DEFAULT_SIZE)
                            });
                            ui.horizontal(|ui| {
                                ui.label("窗口尺寸：");
                                for (label, preset) in SIZE_PRESETS {
                                    if ui
                                        .selectable_label((size - preset).abs() < 0.5, *label)
                                        .clicked()
                                    {
                                        ctx.data_mut(|d| {
                                            d.insert_temp(egui::Id::new(SIZE_KEY), *preset)
                                        });
                                    }
                                }
                            });

                            let opening = popup_ctx.data(|data| {
                                data.get_temp::<bool>(project_open_pending_id(&target.cwd))
                                    .unwrap_or(false)
                            });
                            let open_error = popup_ctx.data(|data| {
                                data.get_temp::<String>(project_open_error_id(&target.cwd))
                                    .unwrap_or_default()
                            });
                            ui.horizontal(|ui| {
                                if ui
                                    .add_enabled(
                                        !opening,
                                        egui::Button::new(if opening {
                                            "正在打开…"
                                        } else {
                                            "打开目录"
                                        }),
                                    )
                                    .clicked()
                                {
                                    start_project_directory_open(
                                        popup_ctx,
                                        &target.cwd,
                                        &target.cwd,
                                    );
                                }
                                if ui.button("复制路径").clicked() {
                                    popup_ctx.copy_text(target.cwd.clone());
                                }
                                if ui.button("退出").on_hover_text("退出伴侣").clicked() {
                                    ctx.data_mut(|data| {
                                        data.insert_temp(egui::Id::new("companion_quit"), true);
                                    });
                                }
                            });
                            if !open_error.is_empty() {
                                ui.colored_label(egui::Color32::LIGHT_RED, open_error);
                            }
                        });
                });
            if matches!(viewport_class, egui::ViewportClass::Immediate) && !revealed {
                if !popup_prepared && placement.is_some() {
                    // Reopening can reuse a still-visible child. The egui 0.29
                    // builder visibility bug cannot hide it, so hide explicitly
                    // before any corrective move or resize is applied.
                    popup_ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                }
                let geometry_ready = placement.map(|placement| placement.prepare(popup_ctx)).unwrap_or(true);
                geometry_pending = !geometry_ready;
                if !popup_prepared || !geometry_ready {
                    return;
                }
                // The child has been rendered at least once while hidden.
                // Avoid switching ViewportBuilder.active: egui 0.29 would
                // destroy/recreate the window and repeat the flash.
                // Embedded callbacks share ROOT and must never reveal/focus it.
                if placement.is_some() {
                    let (outer_rect, inner_rect) = popup_ctx.input(|input| {
                        (input.viewport().outer_rect, input.viewport().inner_rect)
                    });
                    crate::log::debug(format!(
                        "popup revealing outer_rect_points={outer_rect:?} inner_rect_points={inner_rect:?} pixels_per_point={}",
                        popup_ctx.pixels_per_point()
                    ));
                }
                popup_ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                popup_ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                ctx.data_mut(|data| {
                    data.insert_temp(egui::Id::new(MENU_POPUP_REVEALED_KEY), true);
                });
            }
        },
    );
    if !popup_prepared {
        // eframe already hides its ROOT window until its first render,
        // but an immediate child viewport is otherwise visible on creation.
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::new(MENU_POPUP_PREPARED_KEY), true);
        });
    }
    if !popup_prepared || geometry_pending {
        ctx.request_repaint();
    }
    selected
}
