use super::office::Office;
use super::office_view::seat_hover_text;
use super::{
    agent_detail_tooltip, apply_config, attention_key, attention_stroke, attention_type_for_status,
    choose_session, config_key, grid_dims, handle_drag_start, pending_preset_request_should_clear,
    place_window, preset_request_completed, preset_target_session_index, project_session_indices,
    restore_window_position, selected_session_index, session_activity_rank, session_layout,
    should_apply_geometry, size_from_config, visible_on_monitor, waiting_outline_rect, window_size,
    ConfigKey, PendingPresetRequest, SessionInfo, WindowGeometryKey, GAP,
};
use crate::state::{CompanionAgentDetail, CompanionConfigState, CompanionPresetState};

fn session(id: &str, status: &str, agents: &[&str]) -> SessionInfo {
    SessionInfo {
        session_id: id.to_string(),
        cwd: format!("/{id}"),
        active_agents: agents.iter().map(|s| s.to_string()).collect(),
        active_agent_details: Vec::new(),
        status: status.to_string(),
        attention_seq: 0,
        pid: Some(1),
        active_agent: None,
        config: None,
        preset: None,
    }
}

fn agent_detail(session_id: &str, agent: &str, model: &str) -> CompanionAgentDetail {
    CompanionAgentDetail {
        session_id: session_id.to_string(),
        agent: agent.to_string(),
        model: Some(model.to_string()),
        variant: None,
    }
}

const FULL_HOUSE_AGENTS: &[&str] = &[
    "orchestrator",
    "observer",
    "council",
    "oracle",
    "designer",
    "explorer",
    "fixer",
    "visitor-1",
    "visitor-2",
    "visitor-3",
    "visitor-4",
];

fn preset_state(
    effective: Option<&str>,
    project: Option<&str>,
    global: Option<&str>,
    project_available: &[&str],
    global_available: &[&str],
) -> CompanionPresetState {
    CompanionPresetState {
        current: effective.map(str::to_string),
        available: project_available.iter().map(|v| (*v).to_string()).collect(),
        effective: effective.map(str::to_string),
        project: project.map(str::to_string),
        global: global.map(str::to_string),
        project_available: project_available.iter().map(|v| (*v).to_string()).collect(),
        global_available: global_available.iter().map(|v| (*v).to_string()).collect(),
        message: None,
        last_request_id: None,
        result_ok: None,
        last_scope: None,
    }
}

#[test]
fn pending_preset_request_clears_when_target_session_disappears() {
    let pending = PendingPresetRequest {
        request_id: "req-1".into(),
        session_id: "target".into(),
    };
    let target = session("target", "idle", &["intro"]);

    assert!(!pending_preset_request_should_clear(
        std::slice::from_ref(&target),
        &pending
    ));
    assert!(pending_preset_request_should_clear(&[], &pending));
}

#[test]
fn pending_edit_request_clears_when_target_exits_but_display_survives() {
    let sessions = vec![session("display", "busy", &["fixer"])];
    let pending = PendingPresetRequest {
        request_id: "preset-for-target".into(),
        session_id: "exited-edit-target".into(),
    };
    assert!(pending_preset_request_should_clear(&sessions, &pending));
    assert_eq!(selected_session_index(&sessions, Some("display")), Some(0));
}

#[test]
fn pending_preset_request_keeps_cross_session_completion_matching() {
    let pending = PendingPresetRequest {
        request_id: "req-handoff".into(),
        session_id: "target".into(),
    };
    let target = session("target", "idle", &["intro"]);
    let mut successor = session("successor", "idle", &["intro"]);
    let mut preset = preset_state(None, None, None, &[], &[]);
    preset.last_request_id = Some("req-handoff".into());
    successor.preset = Some(preset);

    assert!(pending_preset_request_should_clear(
        &[target, successor],
        &pending
    ));
}

#[test]
fn waiting_input_wins() {
    let sessions = vec![
        session("idle", "idle", &["intro"]),
        session("waiting", "waiting-input", &["input"]),
    ];
    assert_eq!(choose_session(&sessions), Some(1));
}

#[test]
fn non_intro_active_agents_win_over_idle_intro() {
    let sessions = vec![
        session("idle", "idle", &["intro"]),
        session("busy-agent", "idle", &["designer"]),
    ];
    assert_eq!(choose_session(&sessions), Some(1));
}

#[test]
fn busy_wins_when_no_active_agents() {
    let sessions = vec![
        session("idle", "idle", &["intro"]),
        session("busy", "busy", &[]),
    ];
    assert_eq!(choose_session(&sessions), Some(1));
}

#[test]
fn falls_back_to_newest_retained_session() {
    let sessions = vec![
        session("first", "idle", &["intro"]),
        session("second", "idle", &["intro"]),
    ];
    assert_eq!(choose_session(&sessions), Some(1));
}

#[test]
fn pinned_menu_target_wins_over_automatic_activity_selection() {
    let sessions = vec![
        session("active", "waiting-input", &["input"]),
        session("target", "idle", &["intro"]),
    ];
    assert_eq!(selected_session_index(&sessions, Some("target")), Some(1));
}

#[test]
fn missing_menu_target_falls_back_to_active_session() {
    let sessions = vec![
        session("idle", "idle", &["intro"]),
        session("active", "busy", &["fixer"]),
    ];
    assert_eq!(selected_session_index(&sessions, Some("gone")), Some(1));
}

#[test]
fn popup_renders_without_repositioning_the_animation_viewport() {
    let ctx = egui::Context::default();
    let sessions = vec![
        session("display", "busy", &["fixer"]),
        session("edit", "idle", &["intro"]),
    ];
    ctx.data_mut(|data| {
        data.insert_temp(egui::Id::new(super::MENU_OPEN_KEY), true);
        data.insert_temp(egui::Id::new(super::MENU_POS_KEY), [20.0, 20.0]);
    });
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::Vec2::new(1920.0, 1080.0),
        )),
        ..Default::default()
    };
    let output = ctx.run(input, |ctx| {
        assert!(
            super::render_companion_menu(ctx, &sessions, &[], &sessions[1], false, None).is_none()
        );
    });
    let commands = &output.viewport_output[&egui::ViewportId::ROOT].commands;
    assert!(!commands
        .iter()
        .any(|command| matches!(command, egui::ViewportCommand::OuterPosition(_))));
}

#[test]
fn popup_is_created_hidden_and_inactive_until_prepared() {
    let location = egui::pos2(125.0, 80.0);
    let first = super::companion_popup_builder(Some(location), false);
    assert_eq!(first.visible, Some(false));
    assert_eq!(first.active, Some(false));
    assert_eq!(first.position, Some(location));
    assert_eq!(first.resizable, Some(false));
    assert_eq!(
        first.inner_size,
        Some(egui::vec2(super::POPUP_W, super::POPUP_H))
    );

    let ready = super::companion_popup_builder(Some(location), true);
    assert_eq!(ready.visible, None);
    assert_eq!(ready.active, Some(false));
    assert_eq!(ready.position, first.position);
    assert_eq!(ready.inner_size, first.inner_size);
}

#[test]
fn editing_project_does_not_change_displayed_session_or_geometry() {
    let mut alpha = session("alpha", "idle", &["intro"]);
    alpha.cwd = "/work/alpha".into();
    let mut beta = session("beta", "waiting-input", &["input"]);
    beta.cwd = "/work/beta".into();
    let sessions = vec![alpha, beta];

    let displayed_idx = selected_session_index(&sessions, Some("alpha")).unwrap();
    let edit_idx = preset_target_session_index(&sessions, Some("beta"), displayed_idx);
    assert_eq!(displayed_idx, 0);
    assert_eq!(edit_idx, Some(1));
    assert_eq!(sessions[displayed_idx].cwd, "/work/alpha");
    assert_eq!(sessions[edit_idx.unwrap()].cwd, "/work/beta");
    assert_eq!(selected_session_index(&sessions, Some("alpha")), Some(0));
    assert_eq!(
        preset_target_session_index(&sessions, Some("gone"), 0),
        None
    );
    assert_eq!(preset_target_session_index(&sessions, None, 0), Some(0));

    let original = WindowGeometryKey {
        session_id: "alpha".into(),
        project_key: "/work/alpha".into(),
        position: "bottom-right".into(),
        custom_x: Some(100),
        custom_y: Some(100),
        size_px: 120,
        cols: 1,
        rows: 1,
        screen_w: 1920,
        screen_h: 1080,
    };
    assert!(!should_apply_geometry(false, Some(&original), &original));
}

#[test]
fn saved_position_visible_only_if_recoverable_on_actual_monitor() {
    let monitors = [[0.0, 0.0, 1920.0, 1080.0], [-1600.0, 0.0, 0.0, 900.0]];
    let size = [120.0, 120.0];
    assert!(visible_on_monitor([100.0, 100.0], size, 1.0, &monitors));
    assert!(visible_on_monitor([-1500.0, 120.0], size, 1.0, &monitors));
    assert!(visible_on_monitor([-750.0, 120.0], size, 2.0, &monitors));
    assert!(!visible_on_monitor([3000.0, 120.0], size, 1.0, &monitors));
    assert!(!visible_on_monitor([-1600.0, 901.0], size, 1.0, &monitors));
    assert!(!visible_on_monitor([1890.0, 1060.0], size, 1.0, &monitors));
    assert!(!visible_on_monitor([f32::NAN, 100.0], size, 1.0, &monitors));
    assert!(!visible_on_monitor([100.0, 100.0], size, 0.0, &monitors));
    assert!(!visible_on_monitor([100.0, 100.0], size, 1.0, &[]));
}

#[test]
fn saved_position_on_offset_monitor_uses_ui_zoom() {
    let ctx = egui::Context::default();
    ctx.set_zoom_factor(2.0);
    let mut input = egui::RawInput::default();
    input
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .native_pixels_per_point = Some(1.0);
    let monitors = [[0.0, 0.0, 1920.0, 1080.0], [-1920.0, 1080.0, 0.0, 2160.0]];

    let _ = ctx.run(input, |ctx| {
        // At 2x UI zoom, these points map to physical (-600, 1600),
        // fully on the left display. Native scale alone puts them in the gap.
        assert_eq!(
            super::saved_position_on_monitors(ctx, [-300.0, 800.0], [120.0, 120.0], &monitors),
            Some([-300.0, 800.0])
        );
    });
}

#[test]
fn vanished_editor_target_does_not_fall_back_to_displayed_project() {
    let mut alpha = session("displayed", "busy", &["fixer"]);
    alpha.cwd = "/projects/alpha".into();
    let sessions = vec![alpha];
    let displayed = selected_session_index(&sessions, Some("displayed")).unwrap();
    let editing = preset_target_session_index(&sessions, Some("gone-beta"), displayed);
    assert_eq!(
        editing, None,
        "the missing editor must never write to alpha"
    );
    assert_eq!(sessions[displayed].cwd, "/projects/alpha");
}

#[test]
fn project_picker_deduplicates_live_sessions_by_cwd() {
    let mut alpha_old = session("alpha-old", "busy", &["fixer"]);
    alpha_old.cwd = "/projects/alpha".into();
    let mut alpha_new = session("alpha-new", "idle", &["intro"]);
    alpha_new.cwd = "/projects/alpha".into();
    let mut beta = session("beta", "waiting-input", &["input"]);
    beta.cwd = "/projects/beta".into();
    let sessions = vec![alpha_old, alpha_new, beta];

    assert_eq!(project_session_indices(&sessions), vec![0, 2]);
    assert!(session_activity_rank(&sessions[project_session_indices(&sessions)[0]]) > 0);
}

#[test]
fn picker_favors_waiting_input_over_busy_and_idle_for_same_project() {
    let mut waiting = session("waiting", "waiting-input", &["input"]);
    waiting.cwd = "/projects/alpha".into();
    let mut busy = session("busy", "busy", &["fixer"]);
    busy.cwd = "/projects/alpha".into();
    let mut idle = session("idle", "idle", &["intro"]);
    idle.cwd = "/projects/alpha".into();

    let sessions = vec![waiting, busy, idle];
    assert_eq!(project_session_indices(&sessions), vec![0]);
    assert_eq!(session_activity_rank(&sessions[0]), 3);
}

#[test]
fn preset_completion_can_arrive_on_a_non_owner_session() {
    let mut owner = session("owner", "idle", &["intro"]);
    owner.preset = Some(preset_state(
        Some("one"),
        Some("one"),
        Some("one"),
        &["one", "two"],
        &["one", "two"],
    ));
    let mut displayed = session("displayed", "idle", &["intro"]);
    let mut displayed_preset = preset_state(
        Some("two"),
        Some("two"),
        Some("one"),
        &["one", "two"],
        &["one", "two"],
    );
    displayed_preset.last_request_id = Some("req-7".into());
    displayed_preset.result_ok = Some(true);
    displayed.preset = Some(displayed_preset);

    assert!(preset_request_completed(&[owner, displayed], "req-7"));
    assert!(!preset_request_completed(
        &[session("other", "idle", &["intro"])],
        "req-7"
    ));
}

#[test]
fn config_size_defaults_and_presets_work() {
    assert_eq!(size_from_config("small"), 80.0);
    assert_eq!(size_from_config("medium"), 120.0);
    assert_eq!(size_from_config("large"), 160.0);
    assert_eq!(size_from_config("xl"), 200.0);
    assert_eq!(size_from_config("unknown"), 120.0);
}

#[test]
fn top_left_is_gap_gap() {
    assert_eq!(
        place_window("top-left", [1440.0, 900.0], [240.0, 240.0]),
        [GAP, GAP]
    );
}

#[test]
fn bottom_right_stays_anchored_when_height_grows() {
    let small = place_window("bottom-right", [1440.0, 900.0], [240.0, 240.0]);
    let tall = place_window("bottom-right", [1440.0, 900.0], [240.0, 480.0]);
    assert!(tall[1] < small[1]);
    assert!((tall[1] + 480.0 + GAP - 900.0).abs() < 0.01);
}

#[test]
fn top_right_moves_left_when_width_grows() {
    let small = place_window("top-right", [1440.0, 900.0], [240.0, 240.0]);
    let wide = place_window("top-right", [1440.0, 900.0], [480.0, 240.0]);
    assert!(wide[0] < small[0]);
}

#[test]
fn bottom_right_stays_anchored_when_width_grows() {
    let small = place_window("bottom-right", [1440.0, 900.0], [240.0, 240.0]);
    let wide = place_window("bottom-right", [1440.0, 900.0], [480.0, 240.0]);
    assert!(wide[0] < small[0]);
    assert!((wide[0] + 480.0 + GAP - 1440.0).abs() < 0.01);
}

#[test]
fn bottom_left_stays_anchored_when_height_grows() {
    let small = place_window("bottom-left", [1440.0, 900.0], [240.0, 240.0]);
    let tall = place_window("bottom-left", [1440.0, 900.0], [240.0, 480.0]);
    assert_eq!(tall[0], GAP);
    assert!(tall[1] < small[1]);
    assert!((tall[1] + 480.0 + GAP - 900.0).abs() < 0.01);
}

#[test]
fn oversized_window_uses_best_effort_gap_anchor() {
    assert_eq!(
        place_window("bottom-right", [300.0, 300.0], [500.0, 500.0]),
        [GAP, GAP]
    );
}

#[test]
fn restore_clamps_origin_zero_positions() {
    assert_eq!(
        restore_window_position([1400.0, 850.0], [1440.0, 900.0], [120.0, 120.0]),
        [1310.0, 770.0]
    );
}

#[test]
fn restore_preserves_negative_origin_monitor_positions() {
    assert_eq!(
        restore_window_position([-900.0, 40.0], [1440.0, 900.0], [120.0, 120.0]),
        [-900.0, 40.0]
    );
}

#[test]
fn restore_preserves_positive_offset_secondary_monitor_positions() {
    assert_eq!(
        restore_window_position([2200.0, 80.0], [1440.0, 900.0], [120.0, 120.0]),
        [2200.0, 80.0]
    );
}

#[test]
fn geometry_reapply_is_suppressed_during_drag_and_resumes_after_release() {
    let applied = WindowGeometryKey {
        session_id: "owner".into(),
        project_key: "/project".into(),
        position: "bottom-right".into(),
        custom_x: None,
        custom_y: None,
        size_px: 120,
        cols: 1,
        rows: 1,
        screen_w: 1440,
        screen_h: 900,
    };
    let crossed_monitor = WindowGeometryKey {
        screen_w: 2560,
        screen_h: 1440,
        ..applied.clone()
    };

    assert!(!should_apply_geometry(
        true,
        Some(&applied),
        &crossed_monitor
    ));
    assert!(should_apply_geometry(
        false,
        Some(&applied),
        &crossed_monitor
    ));
    assert!(!should_apply_geometry(
        false,
        Some(&crossed_monitor),
        &crossed_monitor
    ));
}

#[test]
fn geometry_key_changes_with_layout_inputs() {
    let base = WindowGeometryKey {
        session_id: "a".into(),
        project_key: "/a".into(),
        position: "bottom-right".into(),
        custom_x: None,
        custom_y: None,
        size_px: 120,
        cols: 1,
        rows: 1,
        screen_w: 1440,
        screen_h: 900,
    };
    assert_ne!(
        base,
        WindowGeometryKey {
            cols: 2,
            ..base.clone()
        }
    );
    assert_ne!(
        base,
        WindowGeometryKey {
            rows: 2,
            ..base.clone()
        }
    );
    assert_ne!(
        base,
        WindowGeometryKey {
            size_px: 160,
            ..base.clone()
        }
    );
    assert_ne!(
        base,
        WindowGeometryKey {
            screen_w: 1600,
            ..base.clone()
        }
    );
    assert_ne!(
        base,
        WindowGeometryKey {
            position: "top-left".into(),
            ..base.clone()
        }
    );
    assert_ne!(
        base.clone(),
        WindowGeometryKey {
            session_id: "b".into(),
            ..base
        }
    );
}

#[test]
fn grid_dims_remains_stable() {
    assert_eq!(grid_dims(1), (1, 1));
    assert_eq!(grid_dims(4), (2, 2));
}

#[test]
fn window_size_scales_with_grid() {
    assert_eq!(window_size(120.0, 2, 3), [240.0, 360.0]);
}

#[test]
fn config_key_tracks_only_config_position_and_size() {
    let cfg = CompanionConfigState {
        enabled: true,
        position: "top-left".into(),
        size: "large".into(),
        gif_pack: "default".into(),
        loop_style: "classic".into(),
        speed: 1.0,
    };
    assert_eq!(
        config_key(Some(&cfg)),
        Some(ConfigKey {
            position: "top-left".into(),
            size: "large".into(),
            gif_pack: "default".into(),
            loop_style: "classic".into(),
            speed_bits: 1.0f32.to_bits(),
        })
    );
    assert_eq!(config_key(None), None);
}

#[test]
fn config_tuple_change_detection_preserves_local_picker_on_session_updates() {
    let previous = Some(ConfigKey {
        position: "bottom-right".into(),
        size: "medium".into(),
        gif_pack: "default".into(),
        loop_style: "classic".into(),
        speed_bits: 1.0f32.to_bits(),
    });
    let unchanged = Some(ConfigKey {
        position: "bottom-right".into(),
        size: "medium".into(),
        gif_pack: "default".into(),
        loop_style: "classic".into(),
        speed_bits: 1.0f32.to_bits(),
    });
    let moved = Some(ConfigKey {
        position: "top-left".into(),
        size: "medium".into(),
        gif_pack: "default".into(),
        loop_style: "classic".into(),
        speed_bits: 1.0f32.to_bits(),
    });
    let resized = Some(ConfigKey {
        position: "bottom-right".into(),
        size: "large".into(),
        gif_pack: "default".into(),
        loop_style: "classic".into(),
        speed_bits: 1.0f32.to_bits(),
    });

    assert_eq!(previous, unchanged);
    assert_ne!(previous, moved);
    assert_ne!(previous, resized);
}

#[test]
fn apply_config_updates_size_only_for_config_changes() {
    let mut position = "bottom-right".to_string();
    let mut size = 200.0;
    let mut gif_pack = "default".to_string();
    let mut loop_style = "classic".to_string();
    let mut speed = 1.0;
    let cfg = ConfigKey {
        position: "top-left".into(),
        size: "small".into(),
        gif_pack: "default".into(),
        loop_style: "smooth".into(),
        speed_bits: 2.0f32.to_bits(),
    };

    apply_config(
        Some(&cfg),
        &mut position,
        &mut size,
        &mut gif_pack,
        &mut loop_style,
        &mut speed,
    );
    assert_eq!(position, "top-left");
    assert_eq!(size, 80.0);
    assert_eq!(gif_pack, "default");
    assert_eq!(loop_style, "smooth");
    assert_eq!(speed, 2.0);

    apply_config(
        None,
        &mut position,
        &mut size,
        &mut gif_pack,
        &mut loop_style,
        &mut speed,
    );
    assert_eq!(position, "bottom-right");
    assert_eq!(size, 120.0);
    assert_eq!(gif_pack, "default");
    assert_eq!(loop_style, "classic");
    assert_eq!(speed, 1.0);
}

fn primary_button_event(pos: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::default(),
    }
}

fn run_drag_frame(
    ctx: &egui::Context,
    events: Vec<egui::Event>,
    menu_open: bool,
    project_key: &str,
    drag_key: &mut Option<String>,
) -> usize {
    let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::new(800.0, 600.0));
    let raw = egui::RawInput {
        screen_rect: Some(screen_rect),
        events,
        ..Default::default()
    };
    let full = ctx.run(raw, |ctx| {
        handle_drag_start(ctx, menu_open, project_key, drag_key);
    });
    full.viewport_output
        .get(&egui::ViewportId::ROOT)
        .map(|vo| {
            vo.commands
                .iter()
                .filter(|c| matches!(c, egui::ViewportCommand::StartDrag))
                .count()
        })
        .unwrap_or(0)
}

#[test]
fn drag_gesture_via_context_emits_exactly_one_start_drag() {
    use eframe::egui;
    let ctx = egui::Context::default();
    let mut drag_key: Option<String> = None;
    let project_key = "proj";
    let pos = egui::Pos2::new(10.0, 10.0);

    // idle
    assert_eq!(
        run_drag_frame(&ctx, vec![], false, project_key, &mut drag_key),
        0
    );
    assert_eq!(drag_key, None);
    // press edge — single StartDrag, arms drag key
    assert_eq!(
        run_drag_frame(
            &ctx,
            vec![primary_button_event(pos, true)],
            false,
            project_key,
            &mut drag_key
        ),
        1
    );
    assert_eq!(drag_key, Some(project_key.to_owned()));
    // held frames — primary_down stays true internally, primary_pressed false — must not re-emit
    for _ in 0..3 {
        assert_eq!(
            run_drag_frame(&ctx, vec![], false, project_key, &mut drag_key),
            0,
            "held frame must not emit StartDrag"
        );
    }
    // release — no StartDrag
    assert_eq!(
        run_drag_frame(
            &ctx,
            vec![primary_button_event(pos, false)],
            false,
            project_key,
            &mut drag_key
        ),
        0
    );
}

#[test]
fn drag_start_suppressed_when_menu_open_via_context() {
    use eframe::egui;
    let ctx = egui::Context::default();
    let mut drag_key: Option<String> = None;
    let project_key = "proj";
    let pos = egui::Pos2::new(20.0, 20.0);

    // press with menu open must not emit
    assert_eq!(
        run_drag_frame(
            &ctx,
            vec![primary_button_event(pos, true)],
            true,
            project_key,
            &mut drag_key
        ),
        0
    );
    assert_eq!(drag_key, None);
    // even subsequent held frames must not emit
    assert_eq!(
        run_drag_frame(&ctx, vec![], true, project_key, &mut drag_key),
        0
    );
}

#[test]
fn agent_detail_tooltip_includes_live_model_and_variant() {
    let detail = CompanionAgentDetail {
        session_id: "child".into(),
        agent: "fixer".into(),
        model: Some("provider/model".into()),
        variant: Some("high".into()),
    };
    assert_eq!(
        agent_detail_tooltip(&detail),
        "研发（fixer）\n模型：provider/model\n档位：high"
    );
}

#[test]
fn office_attention_tracks_each_publisher_even_if_another_is_still_waiting() {
    let mut a = session("a", "waiting-input", &["input"]);
    let b = session("b", "waiting-input", &["input"]);
    let mut previous = Vec::new();
    let notify = Some(egui::UserAttentionType::Informational);
    assert_eq!(
        super::attention_change(&mut previous, std::slice::from_ref(&b)),
        notify
    );
    assert_eq!(
        super::attention_change(&mut previous, &[a.clone(), b.clone()]),
        notify
    );
    assert_eq!(
        super::attention_change(&mut previous, &[b.clone(), a.clone()]),
        None
    );
    a.attention_seq += 1;
    assert_eq!(
        super::attention_change(&mut previous, &[a, b.clone()]),
        notify
    );
    assert_eq!(super::attention_change(&mut previous, &[b]), None);
    assert_eq!(
        super::attention_change(&mut previous, &[]),
        Some(egui::UserAttentionType::Reset)
    );
    assert_eq!(super::attention_change(&mut previous, &[]), None);
}

#[test]
fn attention_key_changes_for_each_waiting_input_generation() {
    let mut waiting = session("waiting", "waiting-input", &["input"]);
    waiting.attention_seq = 1;
    assert_eq!(attention_key(&waiting), Some(("waiting".into(), 1)));

    waiting.attention_seq = 2;
    assert_eq!(attention_key(&waiting), Some(("waiting".into(), 2)));

    waiting.status = "idle".into();
    assert_eq!(attention_key(&waiting), None);
}

#[test]
fn native_attention_is_reserved_for_waiting_input() {
    assert_eq!(
        attention_type_for_status("waiting-input"),
        Some(egui::UserAttentionType::Informational)
    );
    assert_eq!(attention_type_for_status("error"), None);
    assert_eq!(attention_type_for_status("failed"), None);
    assert_eq!(attention_type_for_status("busy"), None);
    assert_eq!(attention_type_for_status("idle"), None);
}

#[test]
fn attention_outline_is_reserved_for_waiting_input() {
    assert!(attention_stroke("waiting-input").is_some());
    assert!(attention_stroke("error").is_none());
    assert!(attention_stroke("failed").is_none());
    assert!(attention_stroke("busy").is_none());
    assert!(attention_stroke("idle").is_none());
}

fn occupied_seats(office: &Office) -> usize {
    office
        .residents()
        .iter()
        .chain(office.visitors().iter())
        .filter(|seat| seat.is_active())
        .count()
}

#[test]
fn office_layout_matches_size_presets_for_empty_and_full_sessions() {
    let empty_session = session("empty", "idle", &[]);
    let full_session = session("full", "busy", FULL_HOUSE_AGENTS);
    let mut empty_office = Office::new();
    empty_office.update(&empty_session);
    let mut full_office = Office::new();
    full_office.update(&full_session);
    assert_eq!(occupied_seats(&empty_office), 0);
    assert_eq!(occupied_seats(&full_office), 11);

    let presets = [
        (80.0, [240.0, 192.0]),
        (120.0, [360.0, 288.0]),
        (160.0, [480.0, 384.0]),
        (200.0, [600.0, 480.0]),
    ];
    for (cell, expected) in presets {
        let empty_layout = session_layout(true, cell, empty_session.active_agents.len());
        let full_layout = session_layout(true, cell, full_session.active_agents.len());
        assert_eq!(empty_layout, (expected, 0, 0));
        assert_eq!(empty_layout, full_layout);
    }
    // The grid fallback still sizes by active tile count.
    assert_eq!(session_layout(false, 120.0, 4), ([240.0, 240.0], 2, 2));
}

#[test]
fn office_waiting_attention_stays_visible_for_any_occupancy() {
    let waiting_empty = session("waiting", "waiting-input", &[]);
    let waiting_full = session("waiting", "waiting-input", FULL_HOUSE_AGENTS);
    let empty_layout = session_layout(true, 120.0, waiting_empty.active_agents.len());
    let full_layout = session_layout(true, 120.0, waiting_full.active_agents.len());

    assert_eq!(
        waiting_outline_rect(empty_layout.0[0], empty_layout.0[1]),
        waiting_outline_rect(full_layout.0[0], full_layout.0[1])
    );
    for layout in [empty_layout, full_layout] {
        let window =
            egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(layout.0[0], layout.0[1]));
        let outline = waiting_outline_rect(layout.0[0], layout.0[1]);
        assert!(outline.width() > 0.0 && outline.height() > 0.0);
        assert!(window.contains_rect(outline));
    }
    let stroke = attention_stroke(&waiting_full.status).expect("waiting input keeps its outline");
    assert_eq!(stroke.width, 2.0);
    assert_eq!(stroke.color, egui::Color32::from_rgb(245, 190, 75));
}

#[test]
fn office_global_load_groups_sources_without_losing_project_and_model() {
    let mut a = session("a", "busy", &["fixer", "fixer"]);
    a.active_agent_details = vec![agent_detail("first", "fixer", "model-A")];
    let mut b = session("b", "busy", &["fixer"]);
    b.active_agent_details = vec![agent_detail("second", "fixer", "model-B")];
    let sessions = [a, b];
    let mut office = Office::new();
    office.update_sessions(&sessions, None);
    let fixer = &office.residents()[6];
    assert_eq!(fixer.source_indices.len(), 3);
    let hover = seat_hover_text(&office, fixer, &sessions).unwrap();
    for expected in ["/a", "×2", "model-A", "/b", "model-B"] {
        assert!(hover.contains(expected), "{expected} absent in {hover}");
    }
}

#[test]
fn office_hover_shows_all_concurrent_details_or_known_agent_name() {
    let mut session = session(
        "s1",
        "busy",
        &["council", "councillor-alpha", "fixer", "guest"],
    );
    let mut second = agent_detail("c2", "councillor-alpha", "model-c2");
    second.variant = Some("high".to_string());
    session.active_agent_details = vec![
        agent_detail("c1", "council", "model-c1"),
        second,
        agent_detail("wrong-fixer", "other", "wrong"),
        agent_detail("wrong-guest", "other", "wrong"),
    ];
    let mut office = Office::new();
    office.update(&session);

    let council = &office.residents()[2];
    assert_eq!(council.agent.as_deref(), Some("council"));
    assert_eq!(
            seat_hover_text(&office, council, std::slice::from_ref(&session)).as_deref(),
            Some("圆桌（council）\n模型：model-c1\n\n圆桌（councillor-alpha）\n模型：model-c2\n档位：high")
        );
    assert_eq!(
        seat_hover_text(
            &office,
            &office.residents()[6],
            std::slice::from_ref(&session)
        )
        .as_deref(),
        Some("研发（fixer）")
    );
    let guest = &office.visitors()[0];
    assert_eq!(guest.agent.as_deref(), Some("guest"));
    assert_eq!(
        seat_hover_text(&office, guest, std::slice::from_ref(&session)).as_deref(),
        Some("guest")
    );
    assert_eq!(
        seat_hover_text(
            &office,
            &office.visitors()[1],
            std::slice::from_ref(&session)
        ),
        None
    );
    session.active_agent_details.truncate(1);
    assert_eq!(
        seat_hover_text(&office, council, std::slice::from_ref(&session)).as_deref(),
        Some("圆桌（council）\n模型：model-c1\n\n圆桌（councillor-alpha）")
    );
}

#[test]
fn reordered_office_visitors_keep_hover_details_with_their_seat() {
    let first = {
        let mut s = session("s1", "busy", &["acp-a", "acp-b", "acp-c"]);
        s.active_agent_details = vec![
            agent_detail("child-a", "acp-a", "model-child-a"),
            agent_detail("child-b", "acp-b", "model-child-b"),
            agent_detail("child-c", "acp-c", "model-child-c"),
        ];
        s
    };
    let second = {
        let mut s = session("s1", "busy", &["acp-c", "acp-a", "acp-b"]);
        s.active_agent_details = vec![
            agent_detail("child-c", "acp-c", "model-child-c"),
            agent_detail("child-a", "acp-a", "model-child-a"),
            agent_detail("child-b", "acp-b", "model-child-b"),
        ];
        s
    };
    let mut office = Office::new();
    office.update(&first);
    office.update(&second);

    let expected = [
        ("acp-a", "model-child-a"),
        ("acp-b", "model-child-b"),
        ("acp-c", "model-child-c"),
    ];
    for (seat, (agent, model)) in office.visitors()[..3].iter().zip(expected) {
        assert_eq!(seat.agent.as_deref(), Some(agent));
        let tooltip = seat_hover_text(&office, seat, std::slice::from_ref(&second))
            .expect("hover text for seated visitor");
        assert!(tooltip.contains(model), "seat {agent} got {tooltip:?}");
    }
    assert_eq!(
        seat_hover_text(
            &office,
            &office.visitors()[3],
            std::slice::from_ref(&second)
        ),
        None
    );
}

fn collect_shape(
    shape: &egui::epaint::Shape,
    meshes: &mut Vec<egui::TextureId>,
    texts: &mut Vec<String>,
) {
    match shape {
        egui::epaint::Shape::Mesh(mesh) => meshes.push(mesh.texture_id),
        egui::epaint::Shape::Text(text) => texts.push(text.galley.text().to_string()),
        egui::epaint::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_shape(shape, meshes, texts);
            }
        }
        _ => {}
    }
}

fn render_office_frame(
    ctx: &egui::Context,
    sessions: &[SessionInfo],
    project: Option<&str>,
    office: &Office,
    art: &super::office::art::Art,
) -> (Vec<egui::TextureId>, Vec<String>) {
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(360.0, 288.0),
        )),
        ..Default::default()
    };
    let output = ctx.run(raw, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            super::office_view::render_office_session(
                ui,
                ctx,
                super::office_view::OfficeRenderParams {
                    sessions,
                    project,
                    office,
                    art,
                    shell: &super::shell_watch::ShellActivity::default(),
                    current_size: 120.0,
                    speed: 1.0,
                    time_seconds: 0.3,
                    win_w: 360.0,
                    win_h: 288.0,
                },
            );
        });
    });
    let mut meshes = Vec::new();
    let mut texts = Vec::new();
    for clipped in &output.shapes {
        collect_shape(&clipped.shape, &mut meshes, &mut texts);
    }
    (meshes, texts)
}

#[test]
fn office_project_view_filters_counts_but_preserves_external_waiting_requests() {
    let ctx = egui::Context::default();
    let art = super::office::art::Art::load(&ctx).unwrap();
    let mut office = Office::new();
    let mut sessions = [
        session("alpha", "busy", &["fixer"]),
        session("sibling", "busy", &["fixer"]),
        session("beta", "waiting-input", &["fixer", "fixer"]),
    ];
    sessions[1].cwd = "/alpha".into();
    for (project, badge) in [(None, "×4"), (Some("/alpha"), "×2"), (None, "×4")] {
        office.update_sessions(&sessions, project);
        let (_, texts) = render_office_frame(&ctx, &sessions, project, &office, &art);
        assert!(texts.iter().any(|label| label == badge), "{texts:?}");
        assert!(
            texts
                .iter()
                .any(|label| label.contains("等待输入：beta · beta")),
            "{texts:?}"
        );
    }
}

#[test]
fn office_badge_tracks_task_count_even_above_the_last_animation_tier() {
    let ctx = egui::Context::default();
    let art = super::office::art::Art::load(&ctx).unwrap();
    let mut office = Office::new();
    for count in [2, 3, 4, 5, 1, 0] {
        let s = session("same", "busy", &vec!["fixer"; count]);
        office.update(&s);
        let (_, texts) = render_office_frame(&ctx, &[s], None, &office, &art);
        let badges: Vec<_> = texts.iter().filter(|text| text.starts_with('×')).collect();
        if count > 1 {
            assert_eq!(badges, [&format!("×{count}")]);
        } else {
            assert!(badges.is_empty());
        }
    }
}

#[test]
fn office_renderer_emits_real_art_meshes_and_overflow_badge() {
    use super::office::art::{Art, DRAW_ORDER};
    use super::office::{RESIDENT_COUNT, SEAT_COUNT};

    let ctx = egui::Context::default();
    let art = Art::load(&ctx).expect("load embedded office art");
    let expected_textures = |office: &Office| {
        let mut textures = vec![art.base_texture_id()];
        for &seat_index in &DRAW_ORDER {
            let seat = &office.seats()[seat_index];
            if seat.agent.is_some() {
                textures.push(art.sheets()[seat_index].frame(0.0, 1.0, 0).texture_id);
            }
        }
        textures
    };

    let sessions = [
        session("empty", "waiting-input", &[]),
        session("full", "busy", FULL_HOUSE_AGENTS),
        session("overflow", "idle", &["v1", "v2", "v3", "v4", "v5"]),
    ];
    for s in sessions {
        let mut office = Office::new();
        office.update(&s);
        let (meshes, texts) =
            render_office_frame(&ctx, std::slice::from_ref(&s), None, &office, &art);
        assert_eq!(
            meshes,
            expected_textures(&office),
            "session {}",
            s.session_id
        );
        let distinct: std::collections::HashSet<_> = meshes.iter().collect();
        assert_eq!(distinct.len(), meshes.len(), "session {}", s.session_id);
        match s.session_id.as_str() {
            "empty" => {
                assert_eq!(meshes.len(), 1 + RESIDENT_COUNT);
                assert!(!texts.iter().any(|text| text.starts_with('+')));
            }
            "full" => {
                assert_eq!(meshes.len(), 1 + SEAT_COUNT);
                assert!(!texts.iter().any(|text| text.starts_with('+')));
            }
            "overflow" => {
                assert_eq!(meshes.len(), 1 + SEAT_COUNT);
                assert_eq!(office.overflow(), 1);
                assert!(texts.iter().any(|text| text == "+1"), "texts: {texts:?}");
            }
            _ => unreachable!(),
        }
    }
}

#[test]
fn retain_alive_sessions_prunes_dead_and_modern_missing_pids() {
    let mut live = session("live", "idle", &[]);
    live.pid = Some(1);
    let mut dead = session("dead", "waiting-input", &["fixer"]);
    dead.pid = Some(2);
    let mut missing = session("missing", "busy", &[]);
    missing.pid = None;

    let mut modern = vec![live.clone(), dead.clone(), missing.clone()];
    assert!(super::retain_alive_sessions(&mut modern, true, |pid| pid == 1));
    assert_eq!(
        modern
            .iter()
            .map(|s| s.session_id.as_str())
            .collect::<Vec<_>>(),
        vec!["live"]
    );
    assert!(!super::retain_alive_sessions(&mut modern, true, |pid| pid == 1));

    let mut legacy = vec![live, dead, missing];
    assert!(super::retain_alive_sessions(&mut legacy, false, |pid| pid == 1));
    assert_eq!(
        legacy
            .iter()
            .map(|s| s.session_id.as_str())
            .collect::<Vec<_>>(),
        vec!["live", "missing"]
    );
}

#[test]
fn poll_reload_prunes_stale_sessions_before_returning() {
    let dir = std::env::temp_dir().join(format!(
        "companion-poll-prune-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let state_path = dir.join("companion-state.json");

    let mut live = session("live", "idle", &[]);
    live.pid = Some(std::process::id());
    let mut stale = session("stale", "waiting-input", &["fixer"]);
    stale.pid = None;

    let state = crate::state::CompanionState {
        version: 1,
        sessions: vec![live.clone(), stale],
        known_projects: Vec::new(),
        config: Some(CompanionConfigState {
            enabled: true,
            position: "bottom-right".to_string(),
            size: "medium".to_string(),
            gif_pack: "default".to_string(),
            loop_style: "classic".to_string(),
            speed: 1.0,
        }),
        window_positions: std::collections::BTreeMap::new(),
        preset_requests: Vec::new(),
    };
    std::fs::write(&state_path, serde_json::to_vec(&state).unwrap()).unwrap();

    let (tx, rx) = std::sync::mpsc::channel();
    let mut app = super::CompanionApp {
        state_path: state_path.clone(),
        owner_session_id: Some("live".to_string()),
        sessions: Vec::new(),
        known_projects: Vec::new(),
        gifs: super::Gifs::new(),
        rx,
        registered: false,
        size: super::DEFAULT_SIZE,
        gif_pack: "default".to_string(),
        loop_style: "classic".to_string(),
        speed: 1.0,
        screen: [1440.0, 900.0],
        position: "bottom-right".to_string(),
        has_modern_config: false,
        applied_config: None,
        applied_geometry: None,
        last_logged_selection: None,
        window_positions: std::collections::BTreeMap::new(),
        project_keys: std::collections::BTreeMap::new(),
        drag_project_key: None,
        menu_target_session_id: None,
        preset_target_session_id: None,
        preset_target_cwd: None,
        menu_known_target_cwd: None,
        attention_keys: Vec::new(),
        preset_request_seq: 0,
        position_write_generation: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),
        pending_window_positions: std::collections::BTreeMap::new(),
        pending_preset_request: None,
        niri_generation: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),
        office: Office::new(),
        office_art: None,
        office_project: None,
        office_anchor: None,
        office_dirty: false,
        office_reports_enabled: false,
        shell_watcher: super::shell_watch::ShellWatcher::start(|| {}),
    };

    tx.send(()).unwrap();
    let _ = app.poll();

    assert_eq!(
        app.sessions
            .iter()
            .map(|s| s.session_id.as_str())
            .collect::<Vec<_>>(),
        vec!["live"]
    );
    assert!(app.office_dirty);

    // No-read poll also prunes sessions that turn stale.
    app.office_dirty = false;
    let mut stale_later = session("stale-later", "waiting-input", &[]);
    stale_later.pid = None;
    app.sessions.push(stale_later);
    assert!(!app.poll());
    assert_eq!(
        app.sessions
            .iter()
            .map(|s| s.session_id.as_str())
            .collect::<Vec<_>>(),
        vec!["live"]
    );
    assert!(app.office_dirty);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn office_anchor_stays_latched_across_reorder_and_owner_exit() {
    let mut latched = None;
    let initial = vec![
        session("other", "idle", &[]),
        session("owner", "busy", &["fixer"]),
    ];
    let (id, key, rank) =
        super::resolve_office_anchor(&mut latched, &initial, Some("owner"), str::to_string);
    assert_eq!((id.as_str(), key.as_str(), rank), ("owner", "/owner", 1));

    let applied = WindowGeometryKey {
        session_id: id,
        project_key: key,
        position: "bottom-right".to_string(),
        custom_x: None,
        custom_y: None,
        size_px: 120,
        cols: 1,
        rows: 1,
        screen_w: 1440,
        screen_h: 900,
    };

    // Reordering sessions must not change the latched anchor or stack rank.
    let reordered = vec![
        session("owner", "busy", &["fixer"]),
        session("other", "idle", &[]),
    ];
    let (id, key, rank) =
        super::resolve_office_anchor(&mut latched, &reordered, Some("owner"), |cwd| {
            panic!("unexpected re-canonicalization for {cwd}")
        });
    assert_eq!((id.as_str(), key.as_str(), rank), ("owner", "/owner", 1));

    // Owner exiting must not fall back to index 0 or snap WindowGeometryKey.
    let after_exit = vec![session("other", "idle", &[])];
    let (id, key, rank) =
        super::resolve_office_anchor(&mut latched, &after_exit, Some("owner"), |cwd| {
            panic!("unexpected re-canonicalization for {cwd}")
        });
    assert_eq!((id.as_str(), key.as_str(), rank), ("owner", "/owner", 1));
    let next = WindowGeometryKey {
        session_id: id,
        project_key: key,
        ..applied.clone()
    };
    assert!(!should_apply_geometry(false, Some(&applied), &next));

    // When owner is absent on first frame, fallback index 0 is also latched permanently.
    let mut fallback_latched = None;
    let initial_no_owner = vec![
        session("first", "idle", &[]),
        session("second", "idle", &[]),
    ];
    let (id, key, rank) = super::resolve_office_anchor(
        &mut fallback_latched,
        &initial_no_owner,
        Some("missing"),
        str::to_string,
    );
    assert_eq!((id.as_str(), key.as_str(), rank), ("first", "/first", 0));

    let owner_arrived = vec![
        session("second", "idle", &[]),
        session("missing", "busy", &[]),
    ];
    let (id, key, rank) = super::resolve_office_anchor(
        &mut fallback_latched,
        &owner_arrived,
        Some("missing"),
        |cwd| panic!("unexpected re-canonicalization for {cwd}"),
    );
    assert_eq!((id.as_str(), key.as_str(), rank), ("first", "/first", 0));
}

fn report_session(
    session_id: &str,
    cwd: &str,
    pid: u32,
    agents: &[&str],
    ids: &[&str],
) -> SessionInfo {
    let mut s = session(session_id, "busy", agents);
    s.cwd = cwd.to_string();
    s.pid = Some(pid);
    s.active_agent_details = agents
        .iter()
        .zip(ids.iter())
        .map(|(agent, id)| CompanionAgentDetail {
            session_id: (*id).to_string(),
            agent: (*agent).to_string(),
            model: None,
            variant: None,
        })
        .collect();
    s
}

fn office_test_app(
    state_path: std::path::PathBuf,
    rx: std::sync::mpsc::Receiver<()>,
    sessions: Vec<SessionInfo>,
    reports_enabled: bool,
) -> super::CompanionApp {
    super::CompanionApp {
        state_path,
        owner_session_id: sessions.first().map(|s| s.session_id.clone()),
        sessions,
        known_projects: Vec::new(),
        gifs: super::Gifs::new(),
        rx,
        registered: true,
        size: super::DEFAULT_SIZE,
        gif_pack: "default".to_string(),
        loop_style: "classic".to_string(),
        speed: 1.0,
        screen: [1440.0, 900.0],
        position: "bottom-right".to_string(),
        has_modern_config: true,
        applied_config: None,
        applied_geometry: None,
        last_logged_selection: None,
        window_positions: std::collections::BTreeMap::new(),
        project_keys: std::collections::BTreeMap::new(),
        drag_project_key: None,
        menu_target_session_id: None,
        preset_target_session_id: None,
        preset_target_cwd: None,
        menu_known_target_cwd: None,
        attention_keys: Vec::new(),
        preset_request_seq: 0,
        position_write_generation: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),
        pending_window_positions: std::collections::BTreeMap::new(),
        pending_preset_request: None,
        niri_generation: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),
        office: Office::new(),
        office_art: None,
        office_project: None,
        office_anchor: None,
        office_dirty: true,
        office_reports_enabled: reports_enabled,
        shell_watcher: super::shell_watch::ShellWatcher::start(|| {}),
    }
}

fn write_test_state(path: &std::path::Path, sessions: Vec<SessionInfo>) {
    let state = crate::state::CompanionState {
        version: 1,
        sessions,
        known_projects: Vec::new(),
        config: Some(CompanionConfigState {
            enabled: true,
            position: "bottom-right".to_string(),
            size: "medium".to_string(),
            gif_pack: "default".to_string(),
            loop_style: "classic".to_string(),
            speed: 1.0,
        }),
        window_positions: std::collections::BTreeMap::new(),
        preset_requests: Vec::new(),
    };
    std::fs::write(path, serde_json::to_vec(&state).unwrap()).unwrap();
}

#[test]
fn office_report_poll_ignores_malformed_reads_and_preserves_valid_empty_shutdown() {
    let dir = std::env::temp_dir().join(format!(
        "companion-report-poll-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let state_path = dir.join("companion-state.json");
    let pid = std::process::id();

    let initial = vec![report_session(
        "s1",
        "/alpha",
        pid,
        &["fixer", "fixer"],
        &["f1", "f2"],
    )];
    write_test_state(&state_path, initial.clone());
    let (tx, rx) = std::sync::mpsc::channel();
    let mut app = office_test_app(state_path.clone(), rx, initial, true);
    app.sync_office(true, 0.0);
    assert!(!app.office_dirty);

    // Malformed / truncated / empty reads must keep prior sessions and never trigger exit or reports.
    for bad in ["", r#"{"version":1,"sess"#] {
        std::fs::write(&state_path, bad).unwrap();
        tx.send(()).unwrap();
        assert!(!app.poll());
        assert_eq!(app.sessions.len(), 1);
        assert!(!app.office_dirty);
        app.sync_office(true, 1.0);
        assert_eq!(app.office.report_time(6), None);
    }

    // Recovery to a valid reduced snapshot still diffs against the last valid baseline.
    let one_left = vec![report_session("s1", "/alpha", pid, &["fixer"], &["f2"])];
    write_test_state(&state_path, one_left);
    tx.send(()).unwrap();
    let _ = app.poll();
    assert!(app.office_dirty);
    app.sync_office(true, 2.0);
    assert_eq!(app.office.report_time(6), Some(0.0));

    // Valid empty shutdown JSON still clears sessions so the app closes normally.
    write_test_state(&state_path, Vec::new());
    tx.send(()).unwrap();
    let _ = app.poll();
    assert!(app.sessions.is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn office_report_clock_advances_and_releases_from_cached_sessions_without_reobserve() {
    let (_tx, rx) = std::sync::mpsc::channel();
    let pid = std::process::id();
    let four = vec![report_session(
        "s1",
        "/alpha",
        pid,
        &["v1", "v2", "v3", "v4"],
        &["d1", "d2", "d3", "d4"],
    )];
    let mut app = office_test_app(std::path::PathBuf::new(), rx, four, true);
    app.speed = 2.0;
    app.sync_office(true, 0.0);

    let v2_left_v5_joined = vec![report_session(
        "s1",
        "/alpha",
        pid,
        &["v1", "v3", "v4", "v5"],
        &["d1", "d3", "d4", "d5"],
    )];
    app.sessions = v2_left_v5_joined;
    app.office_dirty = true;
    app.sync_office(true, 10.0);
    assert_eq!(app.office.report_time(8), Some(0.0));
    assert_eq!(app.office.visitors()[1].agent.as_deref(), Some("v2"));
    assert!(!app.office.visitors()[1].is_active());
    assert_eq!(app.office.overflow(), 1);

    // At 2x speed, 1.0s wall time advances trip time by 2.0s without a new poll.
    assert!(!app.office_dirty);
    app.sync_office(true, 11.0);
    assert_eq!(app.office.report_time(8), Some(2.0));
    assert_eq!(app.office.visitors()[1].agent.as_deref(), Some("v2"));
    assert_eq!(app.office.overflow(), 1);

    // At 12.5s (elapsed 5.0s), release reseats cached sessions immediately without observing again.
    app.sync_office(true, 12.5);
    assert_eq!(app.office.report_time(8), None);
    assert_eq!(app.office.visitors()[0].agent.as_deref(), Some("v1"));
    assert_eq!(app.office.visitors()[1].agent.as_deref(), Some("v5"));
    assert!(app.office.visitors()[1].is_active());
    assert_eq!(app.office.visitors()[2].agent.as_deref(), Some("v3"));
    assert_eq!(app.office.visitors()[3].agent.as_deref(), Some("v4"));
    assert_eq!(app.office.overflow(), 0);

    app.sync_office(true, 15.0);
    assert_eq!(app.office.report_time(8), None);
    assert_eq!(app.office.visitors()[1].agent.as_deref(), Some("v5"));
}

#[test]
fn office_report_resets_and_clears_inactive_guests_on_scope_auto_revert_and_mode_exit() {
    let (_tx, rx) = std::sync::mpsc::channel();
    let pid = std::process::id();
    let both = vec![
        report_session("a", "/alpha", pid, &["v1"], &["d1"]),
        report_session("b", "/beta", pid, &["v2", "fixer"], &["d2", "f1"]),
    ];
    let mut app = office_test_app(std::path::PathBuf::new(), rx, both, true);
    app.sync_office(true, 0.0);

    // Scope change clears active trip and inactive reserved visitor identity.
    app.sessions = vec![
        report_session("a", "/alpha", pid, &[], &[]),
        report_session("b", "/beta", pid, &["v2", "fixer"], &["d2", "f1"]),
    ];
    app.office_dirty = true;
    app.sync_office(true, 1.0);
    assert_eq!(app.office.report_time(7), Some(0.0));
    assert_eq!(app.office.visitors()[0].agent.as_deref(), Some("v1"));
    assert!(!app.office.visitors()[0].is_active());

    app.office_project = Some("/beta".to_string());
    app.office.reset_reports();
    app.office_dirty = true;
    app.sync_office(true, 2.0);
    assert_eq!(app.office.report_time(7), None);
    assert_eq!(app.office.visitors()[0].agent, None);
    assert_eq!(app.office.visitors()[1].agent.as_deref(), Some("v2"));
    assert!(app.office.visitors()[1].is_active());

    // Auto-revert when selected project disappears resets trips, clears reserved guest, rebuilds baseline.
    app.sessions = vec![
        report_session("a", "/alpha", pid, &[], &[]),
        report_session("b", "/beta", pid, &["fixer"], &["f1"]),
    ];
    app.office_dirty = true;
    app.sync_office(true, 3.0);
    assert_eq!(app.office.report_time(8), Some(0.0));
    assert!(!app.office.visitors()[1].is_active());

    app.sessions = vec![report_session("a", "/alpha", pid, &["oracle"], &["o1"])];
    app.office_dirty = true;
    app.sync_office(true, 4.0);
    assert_eq!(app.office_project, None);
    assert_eq!(app.office.report_time(8), None);
    assert_eq!(app.office.report_time(6), None);
    assert_eq!(app.office.visitors()[1].agent, None);

    // Leaving and re-entering office mode resets trips and ignores departures while hidden.
    app.sessions = vec![report_session("a", "/alpha", pid, &[], &[])];
    app.office_dirty = true;
    app.sync_office(true, 5.0);
    assert_eq!(app.office.report_time(3), Some(0.0));

    app.sync_office(false, 6.0);
    assert_eq!(app.office.report_time(3), None);
    assert!(app.office_dirty);

    app.sessions = vec![report_session("a", "/alpha", pid, &["fixer"], &["f2"])];
    app.sync_office(true, 7.0);
    assert_eq!(app.office.report_time(3), None);
    assert_eq!(app.office.report_time(6), None);
    assert!(app.office.residents()[6].is_active());
}

#[test]
fn office_report_disabled_skips_observe_and_clears_reservations() {
    let (_tx, rx) = std::sync::mpsc::channel();
    let pid = std::process::id();
    let initial = vec![report_session(
        "s1",
        "/alpha",
        pid,
        &["v1", "fixer"],
        &["d1", "f1"],
    )];
    let mut app = office_test_app(std::path::PathBuf::new(), rx, initial, true);
    app.sync_office(true, 0.0);

    app.sessions = vec![report_session("s1", "/alpha", pid, &["fixer"], &["f1"])];
    app.office_dirty = true;
    app.sync_office(true, 1.0);
    assert_eq!(app.office.report_time(7), Some(0.0));
    assert_eq!(app.office.visitors()[0].agent.as_deref(), Some("v1"));
    assert!(!app.office.visitors()[0].is_active());

    // Disabling reporting clears active trip and inactive visitor reservation even without office_dirty.
    app.office_reports_enabled = false;
    app.sync_office(true, 2.0);
    assert_eq!(app.office.report_time(7), None);
    assert_eq!(app.office.visitors()[0].agent, None);

    // Further departures while disabled reseat live state without triggering reports.
    app.sessions = vec![report_session("s1", "/alpha", pid, &[], &[])];
    app.office_dirty = true;
    app.sync_office(true, 3.0);
    assert_eq!(app.office.report_time(6), None);
    assert!(!app.office.residents()[6].is_active());
}

#[test]
fn office_report_full_room_in_flight_overflow_and_queued_visitor_publisher_exit() {
    let (_tx, rx) = std::sync::mpsc::channel();
    let pid = std::process::id();
    let four = vec![report_session(
        "s1",
        "/alpha",
        pid,
        &["v1", "v2", "v3", "v4"],
        &["d1", "d2", "d3", "d4"],
    )];
    let mut app = office_test_app(std::path::PathBuf::new(), rx, four, true);
    app.sync_office(true, 0.0);

    // Full room: v2 leaves seat 8 in-flight while v5 and then v6 arrive -> overflow grows 1 -> 2.
    app.sessions = vec![report_session(
        "s1",
        "/alpha",
        pid,
        &["v1", "v3", "v4", "v5"],
        &["d1", "d3", "d4", "d5"],
    )];
    app.office_dirty = true;
    app.sync_office(true, 1.0);
    assert_eq!(app.office.report_time(8), Some(0.0));
    assert_eq!(app.office.overflow(), 1);

    app.sessions = vec![report_session(
        "s1",
        "/alpha",
        pid,
        &["v1", "v3", "v4", "v5", "v6"],
        &["d1", "d3", "d4", "d5", "d6"],
    )];
    app.office_dirty = true;
    app.sync_office(true, 3.0);
    assert_eq!(app.office.report_time(8), Some(2.0));
    assert_eq!(app.office.visitors()[1].agent.as_deref(), Some("v2"));
    assert!(!app.office.visitors()[1].is_active());
    assert_eq!(app.office.overflow(), 2);

    app.sync_office(true, 6.0);
    assert_eq!(app.office.report_time(8), None);
    assert_eq!(app.office.visitors()[1].agent.as_deref(), Some("v5"));
    assert!(app.office.visitors()[1].is_active());
    assert_eq!(app.office.overflow(), 1);

    // Queued visitor publisher exit: s1 owns in-flight seat 7; s2 owns queued seat 8.
    let (_tx2, rx2) = std::sync::mpsc::channel();
    let two_pubs = vec![
        report_session("s1", "/alpha", pid, &["v1"], &["d1"]),
        report_session("s2", "/beta", pid, &["v2"], &["d2"]),
    ];
    let mut app2 = office_test_app(std::path::PathBuf::new(), rx2, two_pubs, true);
    app2.sync_office(true, 0.0);

    app2.sessions = vec![
        report_session("s1", "/alpha", pid, &[], &[]),
        report_session("s2", "/beta", pid, &[], &[]),
    ];
    app2.office_dirty = true;
    app2.sync_office(true, 1.0);
    assert_eq!(app2.office.report_time(7), Some(0.0));
    assert_eq!(app2.office.report_time(8), None);
    assert_eq!(app2.office.visitors()[1].agent.as_deref(), Some("v2"));
    assert!(!app2.office.visitors()[1].is_active());

    // s2 exits while seat 8 is queued; s3 joins with v3 and takes seat 8 immediately.
    app2.sessions = vec![
        report_session("s1", "/alpha", pid, &[], &[]),
        report_session("s3", "/gamma", pid, &["v3"], &["d3"]),
    ];
    app2.office_dirty = true;
    app2.sync_office(true, 2.0);
    assert_eq!(app2.office.report_time(7), Some(1.0));
    assert_eq!(app2.office.visitors()[1].agent.as_deref(), Some("v3"));
    assert!(app2.office.visitors()[1].is_active());
    assert_eq!(app2.office.overflow(), 0);

    // Seat 7 finishes without starting a phantom trip for seat 8.
    app2.sync_office(true, 6.0);
    assert_eq!(app2.office.report_time(7), None);
    assert_eq!(app2.office.report_time(8), None);
    assert_eq!(app2.office.visitors()[0].agent, None);
    assert_eq!(app2.office.visitors()[1].agent.as_deref(), Some("v3"));
}

#[test]
fn next_office_repaint_delay_scales_with_activity_and_speed() {
    use std::time::Duration;

    let idle_office = Office::new();
    // Idle at 1x aligns to 250ms boundaries (not 16ms).
    let d_idle =
        super::next_office_repaint_delay(0.05, 1.0, idle_office.seats(), false, false, false);
    assert_eq!(d_idle, Duration::from_millis(200));
    // Interactive always runs at 16ms.
    let d_menu =
        super::next_office_repaint_delay(0.05, 1.0, idle_office.seats(), false, false, true);
    assert_eq!(d_menu, Duration::from_millis(16));
    // Shell running uses 8 fps (125ms).
    let d_shell =
        super::next_office_repaint_delay(0.0, 1.0, idle_office.seats(), false, true, false);
    assert_eq!(d_shell, Duration::from_millis(125));
    // Report trip uses 12 fps (~83ms).
    let d_report =
        super::next_office_repaint_delay(0.0, 1.0, idle_office.seats(), true, false, false);
    assert_eq!(d_report, Duration::from_millis(83));
    // 4+ task resident uses 75ms.
    let mut busy_office = Office::new();
    busy_office.update(&session(
        "s1",
        "busy",
        &["fixer", "fixer", "fixer", "fixer"],
    ));
    let d_busy =
        super::next_office_repaint_delay(0.0, 1.0, busy_office.seats(), false, false, false);
    assert_eq!(d_busy, Duration::from_millis(75));
    // Speed 2x halves the delay.
    let d_fast =
        super::next_office_repaint_delay(0.0, 2.0, idle_office.seats(), false, false, false);
    assert_eq!(d_fast, Duration::from_millis(125));
}
