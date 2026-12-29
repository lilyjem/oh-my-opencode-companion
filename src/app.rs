use std::sync::mpsc::Receiver;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};
use std::time::Duration;

use eframe::egui;

use crate::gifs::{AnimationFrame, Gifs};
use crate::niri;
use crate::state::{
    read_state, start_watcher_with_wake, try_read_state, write_preset_request,
    CompanionConfigState, CompanionKnownProject, CompanionPresetRequest, SessionInfo,
    WindowPositionState,
};

use attention::{attention_change, attention_stroke, paint_outline};
#[cfg(test)]
use attention::{attention_key, attention_type_for_status};
#[cfg(test)]
use geometry::{grid_dims, saved_position_on_monitors, visible_on_monitor, window_size, GAP};
use geometry::{
    handle_drag_start, persist_window_position_async, restore_window_position, session_layout,
    should_apply_geometry, stack_window_position, surface_rect, validated_saved_window_position,
    waiting_outline_rect, ConfigKey, WindowGeometryKey,
};
pub(crate) use geometry::{office_window_size, place_window};
use grid::{agent_detail_tooltip, agent_display_name, paint_title_strip, render_session};
#[cfg(test)]
use menu::{
    companion_popup_builder, open_companion_menu_with_monitors, preset_request_completed,
    PresetMenuAction, PresetScope, MENU_POS_KEY, POPUP_H, POPUP_W,
};
use menu::{
    open_companion_menu, pending_preset_request_should_clear, render_companion_menu,
    CompanionMenuAction, PendingPresetRequest, MENU_OPEN_KEY,
};

pub(crate) const DEFAULT_SIZE: f32 = 120.0;

const SIZE_PRESETS: &[(&str, f32)] = &[("S", 80.0), ("M", 120.0), ("L", 160.0), ("XL", 200.0)];

const SIZE_KEY: &str = "companion_size";

fn size_from_config(size: &str) -> f32 {
    match size {
        "small" => 80.0,
        "medium" => 120.0,
        "large" => 160.0,
        "xl" | "xlarge" => 200.0,
        _ => DEFAULT_SIZE,
    }
}

fn config_key(config: Option<&CompanionConfigState>) -> Option<ConfigKey> {
    config.map(|cfg| ConfigKey {
        position: cfg.position.clone(),
        size: cfg.size.clone(),
        gif_pack: normalized_gif_pack(&cfg.gif_pack).to_string(),
        loop_style: normalized_loop_style(&cfg.loop_style).to_string(),
        speed_bits: normalized_speed(cfg.speed).to_bits(),
    })
}

fn config_for_owner<'a>(
    sessions: &'a [SessionInfo],
    owner_session_id: Option<&str>,
    global_config: Option<&'a CompanionConfigState>,
) -> Option<&'a CompanionConfigState> {
    owner_session_id
        .and_then(|owner| {
            sessions
                .iter()
                .find(|session| session.session_id == owner)
                .and_then(|session| session.config.as_ref())
        })
        .or(global_config)
}

fn normalized_gif_pack(pack: &str) -> &str {
    match pack {
        "default" => "default",
        _ => "default",
    }
}

fn normalized_loop_style(style: &str) -> &str {
    match style {
        "smooth" => "smooth",
        _ => "classic",
    }
}

fn normalized_speed(speed: f32) -> f32 {
    crate::gifs::normalized_speed(speed)
}

fn apply_config(
    key: Option<&ConfigKey>,
    position: &mut String,
    size: &mut f32,
    gif_pack: &mut String,
    loop_style: &mut String,
    speed: &mut f32,
) {
    if let Some(cfg) = key {
        *position = cfg.position.clone();
        *size = size_from_config(&cfg.size);
        *gif_pack = cfg.gif_pack.clone();
        *loop_style = cfg.loop_style.clone();
        *speed = f32::from_bits(cfg.speed_bits);
    } else {
        *position = "bottom-right".to_string();
        *size = DEFAULT_SIZE;
        *gif_pack = "default".to_string();
        *loop_style = "classic".to_string();
        *speed = normalized_speed(f32::NAN);
    }
}

fn canonical_project_key(cwd: &str) -> String {
    std::path::Path::new(cwd)
        .canonicalize()
        .ok()
        .and_then(|path| path.to_str().map(str::to_string))
        .unwrap_or_else(|| cwd.to_string())
}

fn cached_project_key(
    project_keys: &mut std::collections::BTreeMap<String, String>,
    cwd: &str,
) -> String {
    if let Some(key) = project_keys.get(cwd) {
        return key.clone();
    }
    let key = canonical_project_key(cwd);
    project_keys.insert(cwd.to_string(), key.clone());
    key
}

fn choose_session(sessions: &[SessionInfo]) -> Option<usize> {
    sessions
        .iter()
        .enumerate()
        .rev()
        .find(|(_, s)| s.status == "waiting-input")
        .map(|(i, _)| i)
        .or_else(|| {
            sessions
                .iter()
                .enumerate()
                .rev()
                .find(|(_, s)| s.active_agents.iter().any(|agent| agent != "intro"))
                .map(|(i, _)| i)
        })
        .or_else(|| {
            sessions
                .iter()
                .enumerate()
                .rev()
                .find(|(_, s)| s.status == "busy")
                .map(|(i, _)| i)
        })
        .or_else(|| sessions.last().map(|_| sessions.len() - 1))
}

fn selected_session_index(
    sessions: &[SessionInfo],
    pinned_session_id: Option<&str>,
) -> Option<usize> {
    pinned_session_id
        .and_then(|session_id| {
            sessions
                .iter()
                .position(|session| session.session_id == session_id)
        })
        .or_else(|| choose_session(sessions))
}

fn preset_target_session_index(
    sessions: &[SessionInfo],
    preset_target_id: Option<&str>,
    displayed_idx: usize,
) -> Option<usize> {
    // An explicitly selected editor session that has disappeared must stay
    // unavailable. Never silently target the displayed (different) project.
    match preset_target_id {
        Some(session_id) => sessions
            .iter()
            .position(|entry| entry.session_id == session_id),
        None => Some(displayed_idx),
    }
}

fn session_activity_rank(session: &SessionInfo) -> u8 {
    if session.status == "waiting-input" {
        3
    } else if session.active_agents.iter().any(|agent| agent != "intro") {
        2
    } else if session.status == "busy" {
        1
    } else {
        0
    }
}

fn project_session_indices(sessions: &[SessionInfo]) -> Vec<usize> {
    let mut indices: Vec<usize> = Vec::new();
    for (index, session) in sessions.iter().enumerate() {
        if let Some(existing) = indices
            .iter_mut()
            .find(|existing| sessions[**existing].cwd == session.cwd)
        {
            // Prefer an active/waiting session over the last idle publisher.
            // For equal priority keep the newest session for current state.
            if session_activity_rank(session) >= session_activity_rank(&sessions[*existing]) {
                *existing = index;
            }
        } else {
            indices.push(index);
        }
    }
    indices
}

fn project_display_name(cwd: &str) -> String {
    std::path::Path::new(cwd)
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or(cwd)
        .to_string()
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct OfficeAnchor {
    session_id: String,
    project_key: String,
    rank: usize,
}

fn retain_alive_sessions(
    sessions: &mut Vec<SessionInfo>,
    has_modern_config: bool,
    is_alive: impl Fn(u32) -> bool,
) -> bool {
    let before = sessions.len();
    sessions.retain(|s| s.pid.map(&is_alive).unwrap_or(!has_modern_config));
    before != sessions.len()
}

fn resolve_office_anchor(
    latched: &mut Option<OfficeAnchor>,
    sessions: &[SessionInfo],
    owner_session_id: Option<&str>,
    project_key_for: impl FnOnce(&str) -> String,
) -> (String, String, usize) {
    if let Some(anchor) = latched.as_ref() {
        return (
            anchor.session_id.clone(),
            anchor.project_key.clone(),
            anchor.rank,
        );
    }
    let idx = sessions
        .iter()
        .position(|s| Some(s.session_id.as_str()) == owner_session_id)
        .unwrap_or(0);
    let session = &sessions[idx];
    let anchor = OfficeAnchor {
        session_id: session.session_id.clone(),
        project_key: project_key_for(&session.cwd),
        rank: idx,
    };
    let result = (
        anchor.session_id.clone(),
        anchor.project_key.clone(),
        anchor.rank,
    );
    *latched = Some(anchor);
    result
}

pub struct CompanionApp {
    state_path: std::path::PathBuf,
    owner_session_id: Option<String>,
    sessions: Vec<SessionInfo>,
    known_projects: Vec<CompanionKnownProject>,
    gifs: Gifs,
    rx: Receiver<()>,
    registered: bool,
    size: f32,
    gif_pack: String,
    loop_style: String,
    speed: f32,
    screen: [f32; 2],
    position: String,
    has_modern_config: bool,
    applied_config: Option<ConfigKey>,
    applied_geometry: Option<WindowGeometryKey>,
    last_logged_selection: Option<String>,
    window_positions: std::collections::BTreeMap<String, WindowPositionState>,
    project_keys: std::collections::BTreeMap<String, String>,
    drag_project_key: Option<String>,
    menu_target_session_id: Option<String>,
    preset_target_session_id: Option<String>,
    preset_target_cwd: Option<String>,
    menu_known_target_cwd: Option<String>,
    attention_keys: Vec<(String, u64)>,
    preset_request_seq: u64,
    position_write_generation: Arc<AtomicU64>,
    pending_window_positions: std::collections::BTreeMap<String, (WindowPositionState, u64)>,
    pending_preset_request: Option<PendingPresetRequest>,
    niri_generation: Arc<AtomicU64>,
    office: office::Office,
    office_art: Option<office::art::Art>,
    office_project: Option<String>,
    office_anchor: Option<OfficeAnchor>,
    office_dirty: bool,
    office_reports_enabled: bool,
    shell_watcher: shell_watch::ShellWatcher,
}

impl CompanionApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let state_path = crate::state::state_file_path();
        let owner_session_id = std::env::var("OH_MY_OPENCODE_SLIM_COMPANION_SESSION_ID")
            .ok()
            .filter(|session_id| !session_id.trim().is_empty());
        let state = read_state(&state_path);
        crate::log::debug(format!(
            "app new owner={:?} initial_sessions={}",
            owner_session_id,
            state.sessions.len()
        ));
        let mut sessions = state.sessions;
        let known_projects = state.known_projects;
        let window_positions = state.window_positions;

        let mut initial_size = DEFAULT_SIZE;
        let mut position = "bottom-right".to_string();
        let mut gif_pack = "default".to_string();
        let mut loop_style = "classic".to_string();
        let mut speed = normalized_speed(f32::NAN);
        let has_modern_config = state.config.is_some();
        retain_alive_sessions(&mut sessions, has_modern_config, is_pid_alive);
        let applied_config = config_key(config_for_owner(
            &sessions,
            owner_session_id.as_deref(),
            state.config.as_ref(),
        ));
        apply_config(
            applied_config.as_ref(),
            &mut position,
            &mut initial_size,
            &mut gif_pack,
            &mut loop_style,
            &mut speed,
        );

        let wake_ctx = cc.egui_ctx.clone();
        let rx = start_watcher_with_wake(state_path.clone(), move || {
            wake_ctx.request_repaint();
        });
        let shell_wake_ctx = cc.egui_ctx.clone();
        let shell_watcher = shell_watch::ShellWatcher::start(move || {
            shell_wake_ctx.request_repaint();
        });

        cc.egui_ctx.set_theme(egui::Theme::Dark);
        fonts::install_cjk_fallback_async(cc.egui_ctx.clone());
        let office_art = office::art::Art::load_fast(&cc.egui_ctx);
        let office_reports_enabled = office_art
            .as_ref()
            .is_some_and(office::art::Art::has_reports);

        Self {
            state_path,
            owner_session_id,
            sessions,
            known_projects,
            gifs: Gifs::new(),
            rx,
            registered: false,
            size: initial_size,
            gif_pack,
            loop_style,
            speed,
            // The first update reads the viewport monitor before positioning, without waiting on Finder.
            screen: [1440.0, 900.0],
            position,
            has_modern_config,
            applied_config,
            applied_geometry: None,
            last_logged_selection: None,
            window_positions,
            project_keys: std::collections::BTreeMap::new(),
            drag_project_key: None,
            menu_target_session_id: None,
            preset_target_session_id: None,
            preset_target_cwd: None,
            menu_known_target_cwd: None,
            attention_keys: Vec::new(),
            preset_request_seq: 0,
            position_write_generation: Arc::new(AtomicU64::new(0)),
            pending_window_positions: std::collections::BTreeMap::new(),
            pending_preset_request: None,
            niri_generation: Arc::new(AtomicU64::new(0)),
            office: office::Office::new(),
            office_art,
            office_project: None,
            office_anchor: None,
            office_dirty: true,
            office_reports_enabled,
            shell_watcher,
        }
    }

    fn poll(&mut self) -> bool {
        if self.rx.try_recv().is_ok() {
            while self.rx.try_recv().is_ok() {}
            match try_read_state(&self.state_path) {
                Ok(state) => {
                    let mut next_sessions = state.sessions;
                    let has_modern_config = state.config.is_some();
                    retain_alive_sessions(&mut next_sessions, has_modern_config, is_pid_alive);
                    self.office_dirty = true;
                    self.sessions = next_sessions;
                    self.has_modern_config = has_modern_config;
                    let clear_pending = self
                        .pending_preset_request
                        .as_ref()
                        .map(|pending| pending_preset_request_should_clear(&self.sessions, pending))
                        .unwrap_or(false);
                    if clear_pending {
                        self.pending_preset_request = None;
                    }
                    self.known_projects = state.known_projects;
                    let owned_config = config_for_owner(
                        &self.sessions,
                        self.owner_session_id.as_deref(),
                        state.config.as_ref(),
                    );
                    crate::log::debug(format!(
                        "state update owner={:?} sessions={} global_config={:?} owned_config={:?}",
                        self.owner_session_id,
                        self.sessions.len(),
                        state.config,
                        owned_config
                    ));
                    let mut next_window_positions = state.window_positions;
                    self.pending_window_positions.retain(
                        |project, (pending_position, _generation)| {
                            if next_window_positions.get(project) == Some(pending_position) {
                                false
                            } else {
                                next_window_positions.insert(project.clone(), *pending_position);
                                true
                            }
                        },
                    );
                    self.window_positions = next_window_positions;
                    self.project_keys
                        .retain(|cwd, _| self.sessions.iter().any(|session| &session.cwd == cwd));
                    let next_config = config_key(owned_config);
                    let config_changed = self.applied_config != next_config;
                    if config_changed {
                        apply_config(
                            next_config.as_ref(),
                            &mut self.position,
                            &mut self.size,
                            &mut self.gif_pack,
                            &mut self.loop_style,
                            &mut self.speed,
                        );
                        self.applied_config = next_config;
                    }
                    return config_changed;
                }
                Err(err) => {
                    crate::log::debug(format!(
                        "state read failed path={:?}: {err}",
                        self.state_path
                    ));
                }
            }
        }

        self.office_dirty |=
            retain_alive_sessions(&mut self.sessions, self.has_modern_config, is_pid_alive);
        let clear_pending = self
            .pending_preset_request
            .as_ref()
            .map(|pending| pending_preset_request_should_clear(&self.sessions, pending))
            .unwrap_or(false);
        if clear_pending {
            self.pending_preset_request = None;
        }
        false
    }

    fn sync_office(&mut self, office_mode: bool, now: f64) {
        if !office_mode {
            self.office.reset_reports();
            self.office_dirty = true;
            return;
        }

        let mut scope_changed = false;
        if self
            .office_project
            .as_ref()
            .is_some_and(|cwd| !self.sessions.iter().any(|s| &s.cwd == cwd))
        {
            self.office_project = None;
            scope_changed = true;
        }

        if !self.office_reports_enabled {
            let had_reserved = self.office.seats()[office::RESIDENT_COUNT..]
                .iter()
                .any(|seat| seat.agent.is_some() && !seat.is_active());
            self.office.reset_reports();
            if self.office_dirty || scope_changed || had_reserved {
                self.office
                    .reseat(&self.sessions, self.office_project.as_deref());
                self.office_dirty = false;
            }
            return;
        }

        if self.office_dirty || scope_changed {
            if scope_changed {
                self.office.reset_reports();
            }
            self.office
                .update_sessions(&self.sessions, self.office_project.as_deref());
            self.office_dirty = false;
        }

        if self.office.advance_reports(now, self.speed) {
            self.office
                .reseat(&self.sessions, self.office_project.as_deref());
        }
    }

    fn update_screen_from_ctx(&mut self, ctx: &egui::Context) {
        if let Some(size) = ctx.input(|i| i.viewport().monitor_size) {
            if 1.0 < size.x && 1.0 < size.y {
                self.screen = [size.x, size.y];
            }
        }
    }

    fn project_key_for(&mut self, cwd: &str) -> String {
        cached_project_key(&mut self.project_keys, cwd)
    }
}

impl eframe::App for CompanionApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let config_changed = self.poll();
        self.update_screen_from_ctx(ctx);

        let quit = ctx.data(|d| {
            d.get_temp::<bool>(egui::Id::new("companion_quit"))
                .unwrap_or(false)
        });
        if quit || (self.registered && self.sessions.is_empty()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        if !self.registered {
            ctx.data_mut(|d| d.insert_temp(egui::Id::new(SIZE_KEY), self.size));
            self.registered = true;
        } else if config_changed {
            // Config/state changes are the source of truth. A right-click picker
            // selection remains local until the config tuple changes.
            ctx.data_mut(|d| d.insert_temp(egui::Id::new(SIZE_KEY), self.size));
        }

        self.size = ctx.data(|d| d.get_temp(egui::Id::new(SIZE_KEY)).unwrap_or(self.size));

        let menu_open = ctx.data(|d| {
            d.get_temp::<bool>(egui::Id::new(MENU_OPEN_KEY))
                .unwrap_or(false)
        });
        if !menu_open {
            self.menu_target_session_id = None;
            self.preset_target_session_id = None;
            self.preset_target_cwd = None;
            self.menu_known_target_cwd = None;
        }
        let pinned_session = if menu_open {
            self.menu_target_session_id.as_deref()
        } else {
            None
        };

        let Some(selected_idx) = selected_session_index(&self.sessions, pinned_session) else {
            egui::CentralPanel::default()
                .frame(egui::Frame::none().fill(egui::Color32::BLACK))
                .show(ctx, |ui| {
                    ui.centered_and_justified(|ui| {
                        ui.label("暂无活跃会话");
                    });
                });
            ctx.request_repaint_after(Duration::from_millis(150));
            return;
        };

        let session = self.sessions[selected_idx].clone();
        // A menu's editing target must never replace the displayed animation
        // session. Keeping the display pinned also prevents background activity
        // from stealing the visible session while the user edits presets.
        let preset_target_idx = preset_target_session_index(
            &self.sessions,
            self.preset_target_session_id.as_deref(),
            selected_idx,
        );
        let mut preset_target = self.sessions[preset_target_idx.unwrap_or(selected_idx)].clone();
        if preset_target_idx.is_none() {
            // Preserve the selected project identity for diagnostics and
            // actions, but disable preset writes until it is selected again.
            preset_target.session_id = self.preset_target_session_id.clone().unwrap_or_default();
            preset_target.cwd = self.preset_target_cwd.clone().unwrap_or_default();
            preset_target.preset = None;
            preset_target.status = "unavailable".to_string();
        }
        if let Some(cwd) = self.menu_known_target_cwd.as_deref() {
            if let Some(known) = self.known_projects.iter().find(|known| known.cwd == cwd) {
                // A remembered project has no running manager; route its action
                // via the currently displayed live manager without displaying it.
                preset_target.session_id = session.session_id.clone();
                preset_target.cwd = known.cwd.clone();
                preset_target.preset = known.preset.clone();
                preset_target.status = "offline".to_string();
            } else {
                // A remembered target can be evicted while the popup is open.
                // Preserve its name and block editing; never silently fall
                // back to the old live target or the displayed session.
                preset_target.cwd = cwd.to_string();
                preset_target.preset = None;
                preset_target.status = "unavailable".to_string();
            }
        }
        let office_mode = self.office_art.is_some() && self.gif_pack == "default";
        if self.office_dirty || !office_mode {
            let sources = if office_mode {
                &self.sessions[..]
            } else {
                std::slice::from_ref(&session)
            };
            if let Some(attention) = attention_change(&mut self.attention_keys, sources) {
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(attention));
            }
        }

        let selection_log_key = format!(
            "{}|{}|{}|{:?}",
            session.session_id, session.cwd, session.status, session.active_agents
        );
        if self.last_logged_selection.as_ref() != Some(&selection_log_key) {
            crate::log::debug(format!(
                "selected owner={:?} idx={} session_id={} cwd={} status={} agents={:?}",
                self.owner_session_id,
                selected_idx,
                session.session_id,
                session.cwd,
                session.status,
                session.active_agents
            ));
            self.last_logged_selection = Some(selection_log_key);
        }
        // Activity can switch the preset/attention target without moving the shared window.
        let (anchor_id, project_key, anchor_rank) = if office_mode {
            resolve_office_anchor(
                &mut self.office_anchor,
                &self.sessions,
                self.owner_session_id.as_deref(),
                |cwd| cached_project_key(&mut self.project_keys, cwd),
            )
        } else {
            let anchor_id = self.sessions[selected_idx].session_id.clone();
            let anchor_cwd = self.sessions[selected_idx].cwd.clone();
            let project_key = self.project_key_for(&anchor_cwd);
            (anchor_id, project_key, selected_idx)
        };
        let saved_position = self.window_positions.get(&project_key).copied();
        let time_seconds = ctx.input(|input| input.time);
        if let Some(art) = self.office_art.as_mut() {
            if art.poll_background_reports(ctx) {
                self.office_reports_enabled = art.has_reports();
            }
        }
        self.sync_office(office_mode, time_seconds);
        self.shell_watcher.update_session_pids(&self.sessions);
        let shell_activity = self.shell_watcher.snapshot();
        let office_art = self
            .office_art
            .as_ref()
            .filter(|_| self.gif_pack == "default");
        let agent_frames: Vec<(usize, AnimationFrame)> = if office_art.is_some() {
            Vec::new()
        } else if session.active_agents.is_empty() {
            self.gifs
                .frame(
                    ctx,
                    "intro",
                    &self.gif_pack,
                    self.speed,
                    &self.loop_style,
                    time_seconds,
                )
                .into_iter()
                .map(|frame| (usize::MAX, frame))
                .collect()
        } else {
            session
                .active_agents
                .iter()
                .enumerate()
                .filter_map(|(source_index, agent)| {
                    self.gifs
                        .frame(
                            ctx,
                            agent,
                            &self.gif_pack,
                            self.speed,
                            &self.loop_style,
                            time_seconds,
                        )
                        .map(|frame| (source_index, frame))
                })
                .collect()
        };
        let ([win_w, win_h], cols, rows) =
            session_layout(office_art.is_some(), self.size, agent_frames.len());
        let geometry = WindowGeometryKey {
            session_id: anchor_id,
            project_key: project_key.clone(),
            position: self.position.clone(),
            custom_x: saved_position.map(|pos| pos.x.round() as i32),
            custom_y: saved_position.map(|pos| pos.y.round() as i32),
            size_px: self.size.round() as u32,
            cols: cols as u32,
            rows: rows as u32,
            screen_w: self.screen[0].round() as u32,
            screen_h: self.screen[1].round() as u32,
        };
        // Never re-apply native window geometry while the user is dragging.
        // Crossing onto a monitor with a different logical size changes
        // viewport().monitor_size; treating that as a geometry change during
        // StartDrag can emit OuterPosition and snap the window back.
        if should_apply_geometry(
            self.drag_project_key.is_some(),
            self.applied_geometry.as_ref(),
            &geometry,
        ) {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(win_w, win_h)));
            let validated_position = saved_position.and_then(|pos| {
                validated_saved_window_position(ctx, [pos.x, pos.y], self.screen, [win_w, win_h])
            });
            if saved_position.is_some() && validated_position.is_none() {
                crate::log::debug(format!(
                    "invalid/off-screen saved geometry for project={project_key:?}; using visible anchor"
                ));
            }
            let pos = validated_position.unwrap_or_else(|| {
                stack_window_position(
                    place_window(&self.position, self.screen, [win_w, win_h]),
                    &self.position,
                    anchor_rank,
                    self.screen,
                    [win_w, win_h],
                )
            });
            crate::log::debug(format!(
                "geometry owner={:?} session_id={} saved_position={:?} pos={:?} win=({}, {}) screen={:?} selected_idx={}",
                self.owner_session_id,
                session.session_id,
                saved_position,
                pos,
                win_w,
                win_h,
                self.screen,
                selected_idx
            ));
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
                pos[0], pos[1],
            )));
            self.applied_geometry = Some(geometry);
            self.spawn_niri_fallback([win_w, win_h], saved_position);
        }

        handle_drag_start(ctx, menu_open, &project_key, &mut self.drag_project_key);
        if ctx.input(|i| i.pointer.primary_released()) {
            if let Some(project_key) = self.drag_project_key.take() {
                if let Some(rect) = ctx.input(|i| i.viewport().outer_rect) {
                    let position = WindowPositionState {
                        x: rect.min.x,
                        y: rect.min.y,
                    };
                    let write_generation = self
                        .position_write_generation
                        .fetch_add(1, Ordering::AcqRel)
                        + 1;
                    self.window_positions.insert(project_key.clone(), position);
                    self.pending_window_positions
                        .insert(project_key.clone(), (position, write_generation));
                    self.applied_geometry = None;
                    persist_window_position_async(
                        self.state_path.clone(),
                        project_key,
                        position,
                        Arc::clone(&self.position_write_generation),
                        write_generation,
                    );
                }
            }
        }

        if ctx.input(|i| i.pointer.secondary_released()) {
            let cursor = ctx.input(|i| i.pointer.interact_pos()).unwrap_or_default();
            self.menu_target_session_id = Some(session.session_id.clone());
            self.preset_target_session_id = Some(session.session_id.clone());
            self.preset_target_cwd = Some(session.cwd.clone());
            self.menu_known_target_cwd = None;
            open_companion_menu(ctx, cursor);
        }

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(egui::Color32::TRANSPARENT)
                    .inner_margin(egui::Margin::ZERO),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                if let Some(art) = office_art {
                    office_view::render_office_session(
                        ui,
                        ctx,
                        office_view::OfficeRenderParams {
                            sessions: &self.sessions,
                            project: self.office_project.as_deref(),
                            office: &self.office,
                            art,
                            shell: &shell_activity,
                            current_size: self.size,
                            speed: self.speed,
                            time_seconds,
                            win_w,
                            win_h,
                        },
                    );
                } else {
                    render_session(ui, ctx, &session, &agent_frames, self.size, win_w, win_h);
                }
            });

        if let Some(action) = render_companion_menu(
            ctx,
            &self.sessions,
            &self.known_projects,
            &preset_target,
            self.pending_preset_request.is_some(),
            office_mode.then_some(&mut self.office_project),
        ) {
            match action {
                CompanionMenuAction::OfficeChanged => {
                    self.office.reset_reports();
                    self.office_dirty = true;
                }
                CompanionMenuAction::SelectProject(session_id) => {
                    if self.sessions.iter().any(|s| s.session_id == session_id) {
                        self.preset_target_cwd = self
                            .sessions
                            .iter()
                            .find(|entry| entry.session_id == session_id)
                            .map(|entry| entry.cwd.clone());
                        self.preset_target_session_id = Some(session_id);
                        self.menu_known_target_cwd = None;
                    }
                }
                CompanionMenuAction::SelectKnownProject(cwd) => {
                    if self.known_projects.iter().any(|known| known.cwd == cwd) {
                        self.menu_known_target_cwd = Some(cwd);
                    }
                }
                CompanionMenuAction::SelectPreset(action) => {
                    if preset_target.status == "unavailable" {
                        crate::log::debug("preset request ignored: selected project exited");
                        return;
                    }
                    self.preset_request_seq = self.preset_request_seq.wrapping_add(1);
                    let request_id = format!("{}-{}", std::process::id(), self.preset_request_seq);
                    let request = CompanionPresetRequest {
                        request_id: request_id.clone(),
                        session_id: preset_target.session_id.clone(),
                        target_cwd: self.menu_known_target_cwd.clone(),
                        scope: action.scope.as_str().to_string(),
                        preset: action.preset,
                        inherit: action.inherit,
                    };
                    match write_preset_request(&self.state_path, request) {
                        Ok(()) => {
                            self.pending_preset_request = Some(PendingPresetRequest {
                                request_id,
                                session_id: preset_target.session_id.clone(),
                            });
                        }
                        Err(err) => {
                            crate::log::debug(format!("preset request write failed: {err}"));
                        }
                    }
                }
            }
        }
        let interactive = menu_open || self.drag_project_key.is_some();
        let delay = if office_mode {
            next_office_repaint_delay(
                time_seconds,
                self.speed,
                self.office.seats(),
                self.office.has_active_report(),
                shell_activity.is_running(),
                interactive,
            )
        } else if interactive {
            Duration::from_millis(16)
        } else {
            Duration::from_millis(33)
        };
        ctx.request_repaint_after(delay);
    }
}

fn next_office_repaint_delay(
    time_seconds: f64,
    speed: f32,
    seats: &[office::Seat; office::SEAT_COUNT],
    report_active: bool,
    shell_active: bool,
    interactive: bool,
) -> Duration {
    if interactive {
        return Duration::from_millis(16);
    }
    let speed = f64::from(normalized_speed(speed));
    let mut period_ms = seats
        .iter()
        .filter(|seat| seat.agent.is_some())
        .map(|seat| office::art::frame_ms(seat.source_indices.len()) / speed)
        .fold(250.0_f64 / speed, f64::min);
    if report_active {
        period_ms = period_ms.min((1000.0 / office::art::REPORT_FPS_F64) / speed);
    }
    if shell_active {
        let roomba_ms = (1000.0 / office::art::SHELL_ROOMBA_FPS) / speed;
        let sip_ms = office::art::SHELL_LEAD_SIP_FRAME_MS / speed;
        period_ms = period_ms.min(roomba_ms).min(sip_ms);
    }
    let period_ms = period_ms.clamp(16.0, 250.0);
    if !time_seconds.is_finite() || time_seconds <= 0.0 {
        return Duration::from_millis(period_ms.round() as u64);
    }
    let now_ms = time_seconds * 1000.0;
    let rem = now_ms.rem_euclid(period_ms);
    let wait_ms = (period_ms - rem).clamp(8.0, period_ms);
    Duration::from_millis(wait_ms.ceil() as u64)
}

impl CompanionApp {
    fn spawn_niri_fallback(&self, win_size: [f32; 2], saved_position: Option<WindowPositionState>) {
        let socket = match std::env::var("NIRI_SOCKET") {
            Ok(socket) if !socket.is_empty() => socket,
            _ => return,
        };
        let desired = saved_position
            .map(|pos| restore_window_position([pos.x, pos.y], self.screen, win_size))
            .unwrap_or_else(|| place_window(&self.position, self.screen, win_size));
        if !desired[0].is_finite() || !desired[1].is_finite() {
            return;
        }
        let generation = self.niri_generation.fetch_add(1, Ordering::Relaxed) + 1;
        let position = self.position.clone();
        let target_position = saved_position.map(|pos| [pos.x, pos.y]);
        let screen = self.screen;
        let niri_generation = Arc::clone(&self.niri_generation);
        std::thread::spawn(move || {
            niri::retry_move_current_window(niri::MoveWindowRequest {
                socket,
                pid: std::process::id(),
                generation,
                current_generation: niri_generation,
                position,
                target_position,
                screen,
                win_size,
            });
        });
    }
}

#[cfg(unix)]
fn is_pid_alive(pid: u32) -> bool {
    unsafe { libc::kill(pid as libc::pid_t, 0) == 0 }
}

#[cfg(not(unix))]
fn is_pid_alive(_pid: u32) -> bool {
    true
}

mod attention;
mod fonts;
mod geometry;
mod grid;
mod menu;
mod office;
mod office_scope;
mod office_view;
mod shell_watch;

#[cfg(test)]
mod popup_tests;

#[cfg(test)]
mod tests;
