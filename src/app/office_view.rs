use eframe::egui;

use super::office::art::{Art, BASE_SIZE, DRAW_ORDER};
use super::office::{matching_detail, Office, Seat, SEAT_COUNT};
use super::shell_watch::{ShellActivity, ShellStage};
use super::{
    agent_detail_tooltip, agent_display_name, attention_stroke, paint_outline, paint_title_strip,
    project_display_name, surface_rect, waiting_outline_rect,
};
use crate::state::SessionInfo;

pub(super) struct OfficeRenderParams<'a> {
    pub(super) sessions: &'a [SessionInfo],
    pub(super) project: Option<&'a str>,
    pub(super) office: &'a Office,
    pub(super) art: &'a Art,
    pub(super) shell: &'a ShellActivity,
    pub(super) current_size: f32,
    pub(super) speed: f32,
    pub(super) time_seconds: f64,
    pub(super) win_w: f32,
    pub(super) win_h: f32,
}

// Head positions in seat order on the 1500x1200 base canvas. Crops include
// shadows and neighboring furniture, so cues and hit boxes use these anchors.
const HEAD_ANCHORS: [[f32; 2]; SEAT_COUNT] = [
    [999.5, 328.7],  // orchestrator
    [616.7, 510.1],  // observer
    [700.6, 440.4],  // council
    [784.6, 370.9],  // oracle
    [943.9, 633.5],  // designer
    [1027.9, 564.1], // explorer
    [1111.6, 494.5], // fixer
    [415.3, 706.3],  // acp1
    [692.8, 810.9],  // acp2
    [494.7, 640.5],  // acp3
    [772.4, 745.0],  // acp4
];
const HEAD_HALF_BASE: f32 = 38.0;
const ORCHESTRATOR_HEAD_HALF_BASE: f32 = 80.0;

const SEAT_LABELS_ZH: [&str; SEAT_COUNT] = [
    "总控",  // 0: orchestrator
    "视觉",  // 1: observer
    "圆桌",  // 2: council
    "顾问",  // 3: oracle
    "设计",  // 4: designer
    "调研",  // 5: explorer
    "研发",  // 6: fixer
    "外援1", // 7: acp1
    "外援2", // 8: acp2
    "外援3", // 9: acp3
    "外援4", // 10: acp4
];

fn galley_visual_bounds(galley: &egui::Galley) -> egui::Rect {
    if galley.mesh_bounds.is_positive() && galley.mesh_bounds.height() > 0.0 {
        galley.mesh_bounds
    } else {
        galley.rect
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BadgeAlign {
    Center,
    RightEdge,
    LeftEdge,
}

pub(super) fn seat_chinese_name(seat_index: usize) -> &'static str {
    SEAT_LABELS_ZH[seat_index]
}

fn seat_badge_align(seat_index: usize) -> BadgeAlign {
    match seat_index {
        0 | 3 | 10 => BadgeAlign::Center,
        6 => BadgeAlign::LeftEdge,
        _ => BadgeAlign::RightEdge,
    }
}

fn overhead_badge_rect(
    canvas: egui::Rect,
    seat_index: usize,
    pill_size: egui::Vec2,
    pointer_h: f32,
) -> (egui::Rect, f32) {
    let head = head_rect(canvas, seat_index);
    let scale = canvas.width() / BASE_SIZE[0] as f32;
    let raw_x = match seat_badge_align(seat_index) {
        BadgeAlign::Center => head.center().x - pill_size.x * 0.5,
        BadgeAlign::RightEdge => head.right() - pill_size.x,
        BadgeAlign::LeftEdge => head.left() + 8.0 * scale,
    };
    let raw_y = head.top() - pointer_h - pill_size.y;
    let min_x = canvas.left() + 2.0;
    let max_x = (canvas.right() - 2.0 - pill_size.x).max(min_x);
    let min_y = canvas.top() + 2.0;
    let max_y = (canvas.bottom() - 2.0 - pill_size.y).max(min_y);
    let pill = egui::Rect::from_min_size(
        egui::pos2(raw_x.clamp(min_x, max_x), raw_y.clamp(min_y, max_y)),
        pill_size,
    );
    let pointer_x = head.center().x.clamp(pill.left() + 3.5, pill.right() - 3.5);
    (pill, pointer_x)
}

struct BadgeLayout {
    pill: egui::Rect,
    pointer_x: f32,
    pointer_h: f32,
    pointer_half_w: f32,
    pad_x: f32,
    dot_r: f32,
    dot_gap: f32,
    count_gap: f32,
    accent: egui::Color32,
    name_galley: std::sync::Arc<egui::Galley>,
    count_galley: Option<std::sync::Arc<egui::Galley>>,
}

fn layout_overhead_badge(
    painter: &egui::Painter,
    canvas: egui::Rect,
    seat_index: usize,
    count: usize,
    current_size: f32,
) -> BadgeLayout {
    let font_size = (current_size * 0.075).clamp(7.0, 13.5);
    let font = egui::FontId::proportional(font_size);
    let accent = match count {
        1 => egui::Color32::from_rgb(245, 190, 75),
        2 => egui::Color32::from_rgb(255, 219, 111),
        3 => egui::Color32::from_rgb(255, 169, 86),
        _ => egui::Color32::from_rgb(255, 129, 112),
    };
    let text_color = egui::Color32::from_rgb(255, 247, 234);
    let name_galley = painter.layout_no_wrap(
        seat_chinese_name(seat_index).to_string(),
        font.clone(),
        text_color,
    );
    let count_galley =
        (count > 1).then(|| painter.layout_no_wrap(format!("×{count}"), font, accent));

    let pad_x = (current_size * 0.028).clamp(2.5, 5.0);
    let pad_y = (current_size * 0.022).clamp(1.8, 3.4);
    let pointer_h = (current_size * 0.02).clamp(1.5, 3.0);
    let pointer_half_w = (pointer_h * 0.9).clamp(1.5, 2.8);
    let dot_r = (current_size * 0.015).clamp(1.3, 2.2);
    let dot_gap = (current_size * 0.02).clamp(1.8, 3.2);
    let count_gap = (current_size * 0.018).clamp(1.8, 3.0);

    let mut content_w = name_galley.size().x;
    if let Some(cg) = &count_galley {
        content_w += count_gap + cg.size().x;
    } else {
        content_w += dot_r * 2.0 + dot_gap;
    }
    let name_bounds = galley_visual_bounds(&name_galley);
    let count_bounds = count_galley.as_deref().map(galley_visual_bounds);
    let content_h = name_bounds
        .height()
        .max(count_bounds.map_or(0.0, |b| b.height()))
        .max(font_size * 0.85);
    let pill_size = egui::vec2(content_w + pad_x * 2.0, content_h + pad_y * 2.0);
    let (pill, pointer_x) = overhead_badge_rect(canvas, seat_index, pill_size, pointer_h);

    BadgeLayout {
        pill,
        pointer_x,
        pointer_h,
        pointer_half_w,
        pad_x,
        dot_r,
        dot_gap,
        count_gap,
        accent,
        name_galley,
        count_galley,
    }
}

fn head_half_base(seat_index: usize) -> f32 {
    if seat_index == 0 {
        ORCHESTRATOR_HEAD_HALF_BASE
    } else {
        HEAD_HALF_BASE
    }
}

fn head_rect(canvas: egui::Rect, seat_index: usize) -> egui::Rect {
    let anchor = HEAD_ANCHORS[seat_index];
    let scale = canvas.width() / BASE_SIZE[0] as f32;
    let center = egui::pos2(
        canvas.left() + anchor[0] * scale,
        canvas.top() + anchor[1] * scale,
    );
    let half = head_half_base(seat_index) * scale;
    egui::Rect::from_center_size(center, egui::vec2(half * 2.0, half * 2.0))
}

fn head_marker(canvas: egui::Rect, seat_index: usize) -> egui::Pos2 {
    head_rect(canvas, seat_index).right_top()
}

pub(super) fn seat_hover_text(
    office: &Office,
    seat: &Seat,
    sessions: &[SessionInfo],
) -> Option<String> {
    if !seat.is_active() {
        return seat.agent.as_deref().map(agent_display_name);
    }
    let mut projects = std::collections::BTreeMap::<&str, Vec<String>>::new();
    for &index in &seat.source_indices {
        let (publisher, task) = office.source(index)?;
        let session = sessions.get(publisher)?;
        let mut text = matching_detail(session, task)
            .map(agent_detail_tooltip)
            .or_else(|| {
                session
                    .active_agents
                    .get(task)
                    .map(|agent| agent_display_name(agent))
            })?;
        if sessions.len() > 1 {
            text = format!("{} · {text}", session.session_id);
        }
        projects.entry(&session.cwd).or_default().push(text);
    }
    let sections: Vec<_> = projects
        .into_iter()
        .map(|(cwd, tasks)| {
            let body = tasks.join("\n\n");
            if sessions.len() == 1 {
                body
            } else {
                format!("{cwd} ×{}\n{body}", tasks.len())
            }
        })
        .collect();
    Some(sections.join("\n\n"))
}

fn waiting_title(s: &SessionInfo, others: usize, title: &str) -> String {
    let more = if others == 0 {
        String::new()
    } else {
        format!(" (+{others})")
    };
    format!(
        "等待输入{more}：{} · {} | {title}",
        project_display_name(&s.cwd),
        s.session_id
    )
}

fn paint_coffee_steam(
    painter: &egui::Painter,
    origin: egui::Pos2,
    canvas_w: f32,
    time_seconds: f64,
    speed: f32,
) {
    let scale = canvas_w / BASE_SIZE[0] as f32;
    let speed = f64::from(crate::gifs::normalized_speed(speed));
    let stroke_w = (canvas_w * 0.0026).clamp(0.6, 1.1);
    let rise = 34.0 * scale;
    let sway = 5.5 * scale;
    for i in 0..3 {
        let phase = (time_seconds * 0.50 * speed + i as f64 * 0.33).rem_euclid(1.0) as f32;
        let alpha = ((phase * std::f32::consts::PI).sin() * 92.0).clamp(0.0, 92.0) as u8;
        if alpha < 6 {
            continue;
        }
        let x_offset = (i as f32 - 1.0) * 5.0 * scale;
        let base_y = origin.y - phase * rise * 0.42;
        let mut pts = Vec::with_capacity(7);
        for step in 0..=6 {
            let t = step as f32 / 6.0;
            let wave = (t * 4.2 + phase * std::f32::consts::TAU + i as f32 * 1.4).sin()
                * sway
                * (0.4 + 0.6 * t);
            pts.push(egui::pos2(
                origin.x + x_offset + wave,
                base_y - t * rise * 0.68,
            ));
        }
        painter.add(egui::Shape::line(
            pts,
            egui::Stroke::new(
                stroke_w,
                egui::Color32::from_rgba_unmultiplied(255, 250, 242, alpha),
            ),
        ));
    }
}

fn paint_shell_overhead_badge(
    painter: &egui::Painter,
    canvas: egui::Rect,
    shell: &ShellActivity,
    current_size: f32,
    time_seconds: f64,
    speed: f32,
) {
    let overtime = shell.stage() == ShellStage::Overtime;
    let prefix = if overtime { "加班" } else { "终端" };
    let text = if current_size <= 90.0 {
        prefix.to_string()
    } else {
        format!(
            "{prefix} {}",
            ShellActivity::format_elapsed(shell.max_elapsed_secs)
        )
    };
    let font_size = (current_size * 0.072).clamp(7.0, 13.0);
    let font = egui::FontId::proportional(font_size);
    let speed = f64::from(crate::gifs::normalized_speed(speed));
    let pulse = (0.5 + 0.5 * (time_seconds * 3.0 * speed).sin()) as f32;
    let base_accent = if overtime {
        egui::Color32::from_rgb(255, 210, 105)
    } else {
        egui::Color32::from_rgb(82, 229, 206)
    };
    let dot_color = egui::Color32::from_rgba_unmultiplied(
        base_accent.r(),
        base_accent.g(),
        base_accent.b(),
        (150.0 + 105.0 * pulse) as u8,
    );
    let label = painter.layout_no_wrap(text, font, egui::Color32::from_rgb(255, 247, 234));
    let bounds = galley_visual_bounds(&label);
    let pad_x = (current_size * 0.032).clamp(2.8, 5.5);
    let pad_y = (current_size * 0.022).clamp(1.8, 3.4);
    let pointer_h = (current_size * 0.02).clamp(1.5, 3.0);
    let pointer_half_w = (pointer_h * 0.9).clamp(1.5, 2.8);
    let dot_r = (current_size * 0.017).clamp(1.4, 2.4);
    let dot_gap = (current_size * 0.022).clamp(2.0, 3.5);
    let content_w = dot_r * 2.0 + dot_gap + label.size().x;
    let content_h = bounds.height().max(font_size * 0.85);
    let pill_size = egui::vec2(content_w + pad_x * 2.0, content_h + pad_y * 2.0);
    let (pill, pointer_x) = overhead_badge_rect(canvas, 0, pill_size, pointer_h);
    let rounding = (pill.height() * 0.42).clamp(3.0, 5.5);
    let bg = egui::Color32::from_rgba_unmultiplied(36, 42, 48, 232);
    let stroke = egui::Stroke::new(
        0.85_f32,
        egui::Color32::from_rgba_unmultiplied(
            base_accent.r(),
            base_accent.g(),
            base_accent.b(),
            200,
        ),
    );
    painter.rect_filled(
        pill.translate(egui::vec2(0.0, 1.0)),
        rounding,
        egui::Color32::from_black_alpha(80),
    );
    painter.rect(pill, rounding, bg, stroke);
    painter.add(egui::epaint::Shape::convex_polygon(
        vec![
            egui::pos2(pointer_x - pointer_half_w, pill.bottom() - 0.5),
            egui::pos2(pointer_x + pointer_half_w, pill.bottom() - 0.5),
            egui::pos2(pointer_x, pill.bottom() + pointer_h),
        ],
        bg,
        egui::Stroke::NONE,
    ));
    let center_y = pill.center().y;
    let cursor_x = pill.left() + pad_x;
    painter.circle_filled(egui::pos2(cursor_x + dot_r, center_y), dot_r, dot_color);
    let text_pos = egui::pos2(
        cursor_x + dot_r * 2.0 + dot_gap,
        center_y - bounds.center().y,
    );
    painter.galley(text_pos, label, egui::Color32::from_rgb(255, 247, 234));
}

pub(super) fn render_office_session(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    params: OfficeRenderParams<'_>,
) {
    let OfficeRenderParams {
        sessions,
        project,
        office,
        art,
        shell,
        current_size,
        speed,
        time_seconds,
        win_w,
        win_h,
    } = params;
    let surface = surface_rect(win_w, win_h);
    let canvas = art.base_rect(surface);
    let sheets = art.sheets();
    let seats = office.seats();
    let shell_running = shell.is_running();
    let shell_stage = shell.stage();

    {
        let painter = ui.painter();
        painter.rect_filled(surface, 0.0, egui::Color32::BLACK);
        painter.image(
            art.base_texture_id(),
            canvas,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );

        // Stage 3 (>= 30m): twilight night sky + crescent moon behind Holdout window mullions.
        if shell_stage >= ShellStage::Overtime {
            if let Some((moon_tex, moon_rect)) = art.shell_moon_prop(canvas) {
                painter.image(
                    moon_tex,
                    moon_rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            }
        }

        // DRAW_ORDER is camera depth; seat order still indexes sheets and anchors.
        // Derive the handover lead frame from the same integer seat frame to avoid float drift.
        let reporter = (1..SEAT_COUNT).find_map(|seat_index| {
            let elapsed = office.report_time(seat_index)?;
            let seat_frame = art.report_frame_index(elapsed)?;
            let frame = art.report_frame_at(seat_index, seat_frame, canvas)?;
            Some((seat_index, seat_frame, frame))
        });
        let lead = reporter.and_then(|(_, seat_frame, _)| {
            if (24..42).contains(&seat_frame) {
                art.report_frame_at(0, seat_frame - 24, canvas)
            } else {
                None
            }
        });
        let roomba = if shell_running && reporter.is_none() {
            art.shell_roomba_frame(time_seconds, speed, canvas)
        } else {
            None
        };
        let draw_replacements = |gap: usize| {
            if let Some((frame, rect, depth)) = roomba {
                if depth == gap {
                    painter.image(frame.texture_id, rect, frame.uv, egui::Color32::WHITE);
                }
            }
            if let Some((frame, rect, depth)) = lead {
                if depth == gap {
                    painter.image(frame.texture_id, rect, frame.uv, egui::Color32::WHITE);
                }
            }
            if let Some((_, _, (frame, rect, depth))) = reporter {
                if depth == gap {
                    painter.image(frame.texture_id, rect, frame.uv, egui::Color32::WHITE);
                }
            }
        };

        let draw_desk_props = || {
            if shell_stage >= ShellStage::Coffee {
                if let Some((coffee_tex, coffee_rect, steam_origin)) = art.shell_coffee_prop(canvas)
                {
                    painter.image(
                        coffee_tex,
                        coffee_rect,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                    paint_coffee_steam(painter, steam_origin, canvas.width(), time_seconds, speed);
                }
            }
            if shell_stage >= ShellStage::Pizza {
                if let Some((pizza_tex, pizza_rect)) = art.shell_pizza_prop(canvas) {
                    painter.image(
                        pizza_tex,
                        pizza_rect,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                }
            }
        };

        for (gap, &seat_index) in DRAW_ORDER.iter().enumerate() {
            draw_replacements(gap);
            let seat = &seats[seat_index];
            if seat.agent.is_none() {
                continue;
            }
            let skipped = reporter.is_some_and(|(s, _, _)| s == seat_index)
                || (seat_index == 0 && lead.is_some());
            if !skipped {
                let shell_swap = if shell_running && !seat.is_active() && seat_index == 0 {
                    art.shell_lead_sip_frame(time_seconds, speed, canvas)
                } else {
                    None
                };
                if let Some((frame, rect)) = shell_swap {
                    painter.image(frame.texture_id, rect, frame.uv, egui::Color32::WHITE);
                } else {
                    let sheet = &sheets[seat_index];
                    let frame = sheet.frame(time_seconds, speed, seat.source_indices.len());
                    painter.image(
                        frame.texture_id,
                        sheet.rect(canvas),
                        frame.uv,
                        egui::Color32::WHITE,
                    );
                }
            }
            if seat_index == 0 {
                draw_desk_props();
            }
        }
        draw_replacements(DRAW_ORDER.len());

        // Stage 3 (>= 30m): cozy indigo dusk veil + smooth radial wall-sconce glow texture.
        if shell_stage >= ShellStage::Overtime {
            painter.rect_filled(
                canvas,
                0.0,
                egui::Color32::from_rgba_unmultiplied(18, 24, 62, 46),
            );
            if let Some(glow_tex) = art.shell_sconce_glow() {
                let glow_scale = canvas.width() / BASE_SIZE[0] as f32;
                let breathe = 0.92 + 0.08 * (time_seconds * 1.4).sin() as f32;
                let half = 78.0_f32 * glow_scale * breathe;
                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                for sconce in art.shell_sconces(canvas) {
                    let rect =
                        egui::Rect::from_center_size(sconce, egui::vec2(half * 2.0, half * 2.0));
                    painter.image(glow_tex, rect, uv, egui::Color32::WHITE);
                }
            }
        }

        // Draw cues after every sprite so overlapping crops cannot hide them.
        // Idle residents keep a subtle hollow ring; working seats show a compact Chinese nameplate.
        let radius = (canvas.width() * 0.009).clamp(2.0, 4.0);
        for &seat_index in &DRAW_ORDER {
            let seat = &seats[seat_index];
            if seat.agent.is_none() {
                continue;
            }
            if !seat.is_active() {
                if seat_index == 0 && shell_running {
                    paint_shell_overhead_badge(
                        painter,
                        canvas,
                        shell,
                        current_size,
                        time_seconds,
                        speed,
                    );
                    continue;
                }
                let marker = head_marker(canvas, seat_index);
                painter.circle_filled(marker, radius + 1.0, egui::Color32::from_black_alpha(150));
                painter.circle_stroke(
                    marker,
                    radius,
                    egui::Stroke::new(
                        1.0_f32,
                        egui::Color32::from_rgba_unmultiplied(205, 210, 218, 160),
                    ),
                );
                continue;
            }

            let count = seat.source_indices.len();
            let badge = layout_overhead_badge(painter, canvas, seat_index, count, current_size);
            let rounding = (badge.pill.height() * 0.42).clamp(3.0, 5.5);
            let bg = egui::Color32::from_rgba_unmultiplied(54, 37, 31, 228);
            let stroke = egui::Stroke::new(
                0.75_f32,
                egui::Color32::from_rgba_unmultiplied(
                    badge.accent.r(),
                    badge.accent.g(),
                    badge.accent.b(),
                    185,
                ),
            );
            painter.rect_filled(
                badge.pill.translate(egui::vec2(0.0, 1.0)),
                rounding,
                egui::Color32::from_black_alpha(75),
            );
            painter.rect(badge.pill, rounding, bg, stroke);
            painter.add(egui::epaint::Shape::convex_polygon(
                vec![
                    egui::pos2(
                        badge.pointer_x - badge.pointer_half_w,
                        badge.pill.bottom() - 0.5,
                    ),
                    egui::pos2(
                        badge.pointer_x + badge.pointer_half_w,
                        badge.pill.bottom() - 0.5,
                    ),
                    egui::pos2(badge.pointer_x, badge.pill.bottom() + badge.pointer_h),
                ],
                bg,
                egui::Stroke::NONE,
            ));

            let mut cursor_x = badge.pill.left() + badge.pad_x;
            let center_y = badge.pill.center().y;
            if badge.count_galley.is_none() {
                painter.circle_filled(
                    egui::pos2(cursor_x + badge.dot_r, center_y),
                    badge.dot_r,
                    badge.accent,
                );
                cursor_x += badge.dot_r * 2.0 + badge.dot_gap;
            }
            let name_pos = egui::pos2(
                cursor_x,
                center_y - galley_visual_bounds(&badge.name_galley).center().y,
            );
            let name_w = badge.name_galley.size().x;
            painter.galley(
                name_pos,
                badge.name_galley,
                egui::Color32::from_rgb(255, 247, 234),
            );
            if let Some(count_galley) = badge.count_galley {
                let count_pos = egui::pos2(
                    cursor_x + name_w + badge.count_gap,
                    center_y - galley_visual_bounds(&count_galley).center().y,
                );
                painter.galley(count_pos, count_galley, badge.accent);
            }
        }
    }

    for (seat_index, seat) in seats.iter().enumerate() {
        if seat.agent.is_none() {
            continue;
        }
        let response = ui.interact(
            head_rect(canvas, seat_index),
            egui::Id::new(("companion-office-seat", project, seat_index)),
            egui::Sense::hover(),
        );
        if response.hovered() {
            if seat_index == 0 && !seat.is_active() && shell_running {
                if let Some(text) = shell.hover_text() {
                    response.on_hover_text(text);
                }
            } else if let Some(text) = seat_hover_text(office, seat, sessions) {
                response.on_hover_text(text);
            }
        }
    }

    let mut requests = sessions
        .iter()
        .rev()
        .filter(|s| s.status == "waiting-input");
    let waiting = requests.next();
    let title = match (project, sessions) {
        (Some(cwd), _) => project_display_name(cwd),
        (None, [only]) => project_display_name(&only.cwd),
        (None, _) => format!("全部项目 · {} 个会话", sessions.len()),
    };
    let title = if shell_running && seats[0].is_active() {
        let prefix = if shell_stage == ShellStage::Overtime {
            "加班"
        } else {
            "终端"
        };
        format!(
            "{title} · {prefix} {}",
            ShellActivity::format_elapsed(shell.max_elapsed_secs)
        )
    } else {
        title
    };
    let title = if let Some(s) = waiting {
        let rect = egui::Rect::from_min_max(
            egui::pos2(0.0, win_h - (current_size * 0.15).clamp(13.0, 30.0)),
            egui::pos2(win_w, win_h),
        );
        let response = ui.interact(rect, egui::Id::new("office-waiting"), egui::Sense::hover());
        if response.hovered() {
            let list: Vec<_> = sessions
                .iter()
                .filter(|s| s.status == "waiting-input")
                .map(|s| format!("{} · {}", s.cwd, s.session_id))
                .collect();
            response.on_hover_text(list.join("\n"));
        }
        waiting_title(s, requests.count(), &title)
    } else {
        title
    };
    paint_title_strip(
        ui,
        ctx,
        win_w,
        win_h,
        current_size,
        &title,
        office.overflow(),
    );
    if let Some(stroke) = waiting.and_then(|s| attention_stroke(&s.status)) {
        paint_outline(ui.painter(), waiting_outline_rect(win_w, win_h), stroke);
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{pos2, vec2, Rect};

    use super::{head_half_base, head_marker, head_rect, HEAD_ANCHORS, SEAT_COUNT};

    #[test]
    fn waiting_count_precedes_long_names_so_it_survives_truncation() {
        let s: super::SessionInfo = serde_json::from_str(
            r#"{"session_id":"child-2","cwd":"/work/alpha","status":"waiting-input"}"#,
        )
        .unwrap();
        assert_eq!(
            super::waiting_title(&s, 2, "全部项目"),
            "等待输入 (+2)：alpha · child-2 | 全部项目"
        );
    }

    #[test]
    fn head_boxes_and_markers_follow_base_anchors_without_overlap() {
        let full = Rect::from_min_size(
            pos2(0.0, 0.0),
            vec2(super::BASE_SIZE[0] as f32, super::BASE_SIZE[1] as f32),
        );
        let mut rects: Vec<Rect> = Vec::new();
        for (index, anchor) in HEAD_ANCHORS.iter().enumerate() {
            let rect = head_rect(full, index);
            assert!((rect.center().x - anchor[0]).abs() < 1e-3);
            assert!((rect.center().y - anchor[1]).abs() < 1e-3);
            assert!(full.contains_rect(rect));

            let marker = head_marker(full, index);
            assert_eq!(marker, rect.right_top());
            assert!(marker.x > rect.center().x && marker.y < rect.center().y);
            assert!(full.contains(marker));

            for (other_index, other) in rects.iter().enumerate() {
                assert!(
                    !rect.intersects(*other),
                    "head hit boxes {other_index} and {index} overlap"
                );
            }
            rects.push(rect);
        }
        assert!(rects[0].width() > rects[1].width());
        assert_eq!(head_half_base(0), 80.0);
        assert_eq!(head_half_base(1), 38.0);
    }

    #[test]
    fn head_boxes_scale_with_the_office_canvas() {
        for &width in &[240.0_f32, 360.0, 480.0, 600.0] {
            let canvas = Rect::from_min_size(pos2(10.0, 20.0), vec2(width, width * 4.0 / 5.0));
            let scale = width / super::BASE_SIZE[0] as f32;
            for (index, anchor) in HEAD_ANCHORS.iter().enumerate() {
                let rect = head_rect(canvas, index);
                let center = pos2(10.0 + anchor[0] * scale, 20.0 + anchor[1] * scale);
                assert!((rect.center() - center).length() < 1e-3);
                assert!((rect.width() - head_half_base(index) * 2.0 * scale).abs() < 1e-3);
                assert!(canvas.contains_rect(rect));
                assert!(canvas.contains(head_marker(canvas, index)));
            }
        }
    }

    fn test_session(id: &str, status: &str, agents: &[&str], ids: &[&str]) -> super::SessionInfo {
        super::SessionInfo {
            session_id: id.to_string(),
            cwd: "/proj".to_string(),
            active_agents: agents.iter().map(|a| (*a).to_string()).collect(),
            active_agent_details: agents
                .iter()
                .zip(ids.iter())
                .map(|(agent, sid)| crate::state::CompanionAgentDetail {
                    session_id: (*sid).to_string(),
                    agent: (*agent).to_string(),
                    model: None,
                    variant: None,
                })
                .collect(),
            active_agent: None,
            status: status.to_string(),
            attention_seq: 0,
            pid: Some(1),
            config: None,
            preset: None,
        }
    }

    fn collect_meshes_and_texts(
        shape: &eframe::egui::epaint::Shape,
        meshes: &mut Vec<(eframe::egui::TextureId, Rect, Rect)>,
        texts: &mut Vec<String>,
    ) {
        match shape {
            eframe::egui::epaint::Shape::Mesh(mesh) => {
                let mut min_p = pos2(f32::INFINITY, f32::INFINITY);
                let mut max_p = pos2(f32::NEG_INFINITY, f32::NEG_INFINITY);
                let mut min_u = pos2(f32::INFINITY, f32::INFINITY);
                let mut max_u = pos2(f32::NEG_INFINITY, f32::NEG_INFINITY);
                for v in &mesh.vertices {
                    min_p = min_p.min(v.pos);
                    max_p = max_p.max(v.pos);
                    min_u = min_u.min(v.uv);
                    max_u = max_u.max(v.uv);
                }
                meshes.push((
                    mesh.texture_id,
                    Rect::from_min_max(min_p, max_p),
                    Rect::from_min_max(min_u, max_u),
                ));
            }
            eframe::egui::epaint::Shape::Text(text) => texts.push(text.galley.text().to_string()),
            eframe::egui::epaint::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect_meshes_and_texts(shape, meshes, texts);
                }
            }
            _ => {}
        }
    }

    fn render_frame_with_shell(
        ctx: &eframe::egui::Context,
        sessions: &[super::SessionInfo],
        office: &super::Office,
        art: &super::Art,
        shell: &super::ShellActivity,
        time_seconds: f64,
    ) -> (
        Vec<(eframe::egui::TextureId, Rect, Rect)>,
        Vec<String>,
        Rect,
    ) {
        let raw = eframe::egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(360.0, 288.0))),
            ..Default::default()
        };
        let mut canvas = Rect::NOTHING;
        let output = ctx.run(raw, |ctx| {
            eframe::egui::CentralPanel::default().show(ctx, |ui| {
                canvas = art.base_rect(super::surface_rect(360.0, 288.0));
                super::render_office_session(
                    ui,
                    ctx,
                    super::OfficeRenderParams {
                        sessions,
                        project: None,
                        office,
                        art,
                        shell,
                        current_size: 120.0,
                        speed: 1.0,
                        time_seconds,
                        win_w: 360.0,
                        win_h: 288.0,
                    },
                );
            });
        });
        let mut meshes = Vec::new();
        let mut texts = Vec::new();
        for clipped in &output.shapes {
            collect_meshes_and_texts(&clipped.shape, &mut meshes, &mut texts);
        }
        (meshes, texts, canvas)
    }

    fn render_frame(
        ctx: &eframe::egui::Context,
        sessions: &[super::SessionInfo],
        office: &super::Office,
        art: &super::Art,
        time_seconds: f64,
    ) -> (
        Vec<(eframe::egui::TextureId, Rect, Rect)>,
        Vec<String>,
        Rect,
    ) {
        render_frame_with_shell(
            ctx,
            sessions,
            office,
            art,
            &super::ShellActivity::default(),
            time_seconds,
        )
    }

    fn expected_draw_list(
        office: &super::Office,
        art: &super::Art,
        canvas: Rect,
        time_seconds: f64,
        reporter: Option<(usize, f64)>,
    ) -> Vec<(eframe::egui::TextureId, Rect, Rect)> {
        let sheets = art.sheets();
        let seats = office.seats();
        let rep = reporter.and_then(|(seat, elapsed)| {
            let seat_frame = art.report_frame_index(elapsed)?;
            art.report_frame_at(seat, seat_frame, canvas)
                .map(|(anim, rect, depth)| (seat, seat_frame, anim, rect, depth))
        });
        let lead = rep.and_then(|(_, seat_frame, _, _, _)| {
            if (24..42).contains(&seat_frame) {
                art.report_frame_at(0, seat_frame - 24, canvas)
            } else {
                None
            }
        });

        let mut expected = vec![(
            art.base_texture_id(),
            canvas,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        )];
        for (gap, &seat_index) in super::DRAW_ORDER.iter().enumerate() {
            if let Some((anim, rect, depth)) = &lead {
                if *depth == gap {
                    expected.push((anim.texture_id, *rect, anim.uv));
                }
            }
            if let Some((_, _, anim, rect, depth)) = &rep {
                if *depth == gap {
                    expected.push((anim.texture_id, *rect, anim.uv));
                }
            }
            let seat = &seats[seat_index];
            if seat.agent.is_none()
                || rep.as_ref().is_some_and(|(s, _, _, _, _)| *s == seat_index)
                || (seat_index == 0 && lead.is_some())
            {
                continue;
            }
            let sheet = &sheets[seat_index];
            let frame = sheet.frame(time_seconds, 1.0, seat.source_indices.len());
            expected.push((frame.texture_id, sheet.rect(canvas), frame.uv));
        }
        if let Some((anim, rect, depth)) = &lead {
            if *depth == super::DRAW_ORDER.len() {
                expected.push((anim.texture_id, *rect, anim.uv));
            }
        }
        if let Some((_, _, anim, rect, depth)) = &rep {
            if *depth == super::DRAW_ORDER.len() {
                expected.push((anim.texture_id, *rect, anim.uv));
            }
        }
        expected
    }

    #[test]
    fn office_report_render_covers_all_ten_seats_lead_window_depth_and_no_duplicates() {
        let ctx = eframe::egui::Context::default();
        let art = super::Art::load(&ctx).expect("load embedded office art");
        let roles = [
            "observer", "council", "oracle", "designer", "explorer", "fixer", "v1", "v2", "v3",
            "v4",
        ];

        for (seat_offset, role) in roles.iter().enumerate() {
            let seat = seat_offset + 1;
            let mut office = super::Office::new();
            let (initial, departed) = if seat < super::super::office::RESIDENT_COUNT {
                (
                    vec![test_session("s1", "busy", &[role], &["t1"])],
                    vec![test_session("s1", "busy", &[], &[])],
                )
            } else {
                let all = ["v1", "v2", "v3", "v4"];
                let ids = ["t1", "t2", "t3", "t4"];
                let keep_idx: Vec<_> = (0..4).filter(|&i| all[i] != *role).collect();
                (
                    vec![test_session("s1", "busy", &all, &ids)],
                    vec![test_session(
                        "s1",
                        "busy",
                        &keep_idx.iter().map(|&i| all[i]).collect::<Vec<_>>(),
                        &keep_idx.iter().map(|&i| ids[i]).collect::<Vec<_>>(),
                    )],
                )
            };
            office.update_sessions(&initial, None);
            office.update_sessions(&departed, None);
            assert!(!office.advance_reports(0.0, 1.0));
            assert_eq!(office.report_time(seat), Some(0.0));

            for elapsed in [0.0_f64, 0.5, 1.9, 2.0, 2.7, 3.49, 3.5, 4.9] {
                assert!(!office.advance_reports(elapsed, 1.0));
                let (meshes, _, canvas) = render_frame(&ctx, &departed, &office, &art, 0.3);
                let expected =
                    expected_draw_list(&office, &art, canvas, 0.3, Some((seat, elapsed)));
                assert_eq!(meshes, expected, "seat={seat} elapsed={elapsed}");

                let lead_tex = art.sheets()[0].frame(0.3, 1.0, 0).texture_id;
                let seat_tex = art.sheets()[seat].frame(0.3, 1.0, 0).texture_id;
                let report_tex_ids: std::collections::HashSet<_> = (0..60)
                    .filter_map(|idx| {
                        art.report_frame_at(seat, idx, canvas)
                            .map(|(f, _, _)| f.texture_id)
                    })
                    .chain((0..18).filter_map(|idx| {
                        art.report_frame_at(0, idx, canvas)
                            .map(|(f, _, _)| f.texture_id)
                    }))
                    .collect();
                let in_handover = (2.0..3.5).contains(&elapsed);
                assert_eq!(
                    meshes.iter().any(|(id, _, _)| *id == lead_tex),
                    !in_handover,
                    "lead original visibility seat={seat} elapsed={elapsed}"
                );
                assert!(
                    !meshes.iter().any(|(id, _, _)| *id == seat_tex),
                    "reporter original must be skipped seat={seat} elapsed={elapsed}"
                );
                let report_draws = meshes
                    .iter()
                    .filter(|(id, _, _)| report_tex_ids.contains(id))
                    .count();
                assert_eq!(
                    report_draws,
                    if in_handover { 2 } else { 1 },
                    "exact replacement count seat={seat} elapsed={elapsed}"
                );
            }
        }
    }

    #[test]
    fn office_report_render_keeps_badges_waiting_prompt_and_returns_with_latest_load() {
        let ctx = eframe::egui::Context::default();
        let art = super::Art::load(&ctx).expect("load embedded office art");
        let mut office = super::Office::new();
        let two = vec![test_session(
            "s1",
            "waiting-input",
            &["fixer", "fixer"],
            &["f1", "f2"],
        )];
        office.update_sessions(&two, None);
        let one = vec![test_session("s1", "waiting-input", &["fixer"], &["f2"])];
        office.update_sessions(&one, None);
        assert!(!office.advance_reports(0.0, 1.0));

        // While reporting, fixer receives 4 tasks; badge shows ×4 and waiting text stays visible.
        let four = vec![test_session(
            "s1",
            "waiting-input",
            &["fixer", "fixer", "fixer", "fixer"],
            &["f2", "f3", "f4", "f5"],
        )];
        office.update_sessions(&four, None);
        assert!(!office.advance_reports(2.5, 1.0));
        let (meshes, texts, canvas) = render_frame(&ctx, &four, &office, &art, 0.3);
        assert!(texts.iter().any(|t| t == "研发"), "texts={texts:?}");
        assert!(texts.iter().any(|t| t == "×4"), "texts={texts:?}");
        assert!(
            texts.iter().any(|t| t.contains("等待输入：proj · s1")),
            "texts={texts:?}"
        );
        assert_eq!(
            meshes,
            expected_draw_list(&office, &art, canvas, 0.3, Some((6, 2.5)))
        );

        // On return (t = 5.0), original fixer sprite uses the fresh 4-task UV row.
        assert!(!office.advance_reports(5.0, 1.0));
        assert_eq!(office.report_time(6), None);
        let (after_meshes, after_texts, after_canvas) =
            render_frame(&ctx, &four, &office, &art, 0.3);
        assert!(
            after_texts.iter().any(|t| t == "研发"),
            "after_texts={after_texts:?}"
        );
        assert!(after_texts.iter().any(|t| t == "×4"));
        let fixer_expected = art.sheets()[6].frame(0.3, 1.0, 4);
        assert!(after_meshes
            .iter()
            .any(|(id, rect, uv)| *id == fixer_expected.texture_id
                && *rect == art.sheets()[6].rect(after_canvas)
                && *uv == fixer_expected.uv));
        assert_eq!(
            after_meshes,
            expected_draw_list(&office, &art, after_canvas, 0.3, None)
        );
    }

    #[test]
    fn office_report_render_handles_trailing_depth_eleven_and_disabled_fallback() {
        let ctx = eframe::egui::Context::default();
        let trailing_art = super::Art::test_with_report_depth(&ctx, super::DRAW_ORDER.len());
        let mut office = super::Office::new();
        let initial = vec![test_session("s1", "busy", &["observer"], &["o1"])];
        office.update_sessions(&initial, None);
        let done = vec![test_session("s1", "busy", &[], &[])];
        office.update_sessions(&done, None);
        assert!(!office.advance_reports(0.0, 1.0));
        let (meshes, _, canvas) = render_frame(&ctx, &done, &office, &trailing_art, 0.3);
        let report_frame = trailing_art.report_frame(1, 0.0, canvas).unwrap();
        assert_eq!(report_frame.2, super::DRAW_ORDER.len());
        assert_eq!(
            meshes.last().copied(),
            Some((report_frame.0.texture_id, report_frame.1, report_frame.0.uv))
        );

        // When report art is unavailable/disabled, active report_time falls back to seated sprites.
        let disabled_art = super::Art::test_without_reports(&ctx);
        assert!(!disabled_art.has_reports());
        assert!(!office.advance_reports(2.5, 1.0));
        let (fb_meshes, _, fb_canvas) = render_frame(&ctx, &done, &office, &disabled_art, 0.3);
        assert_eq!(
            fb_meshes,
            expected_draw_list(&office, &disabled_art, fb_canvas, 0.3, None)
        );
        let observer_tex = disabled_art.sheets()[1].frame(0.3, 1.0, 0).texture_id;
        let lead_tex = disabled_art.sheets()[0].frame(0.3, 1.0, 0).texture_id;
        assert!(fb_meshes.iter().any(|(id, _, _)| *id == observer_tex));
        assert!(fb_meshes.iter().any(|(id, _, _)| *id == lead_tex));
    }

    #[test]
    fn office_report_render_keeps_seat_and_lead_in_sync_at_12fps_boundaries() {
        let meta: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../animations/office/report/frames.json"))
                .unwrap();
        let page_sizes: Vec<(f32, f32)> = super::super::office::art::REPORT_PAGES
            .iter()
            .map(|(name, bytes)| {
                let page = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
                    .unwrap_or_else(|err| panic!("decode {name}: {err}"));
                (page.width() as f32, page.height() as f32)
            })
            .collect();
        let entry_uv = |entry: &serde_json::Value| {
            let page_idx = entry["page"].as_u64().unwrap() as usize;
            let (pw, ph) = page_sizes[page_idx];
            let src = entry["src"].as_array().unwrap();
            let sx = src[0].as_f64().unwrap() as f32;
            let sy = src[1].as_f64().unwrap() as f32;
            let sw = src[2].as_f64().unwrap() as f32;
            let sh = src[3].as_f64().unwrap() as f32;
            Rect::from_min_max(pos2(sx / pw, sy / ph), pos2((sx + sw) / pw, (sy + sh) / ph))
        };
        let uv_approx_eq = |a: Rect, b: Rect| {
            (a.min - b.min).abs().max_elem() < 1e-6 && (a.max - b.max).abs().max_elem() < 1e-6
        };

        let ctx = eframe::egui::Context::default();
        let art = super::Art::load(&ctx).expect("load embedded office art");
        let seat_entries = meta["seats"]["6"].as_array().unwrap();
        let lead_entries = meta["lead"].as_array().unwrap();
        let lead_sheet_tex = art.sheets()[0].frame(0.3, 1.0, 0).texture_id;
        let full_canvas = Rect::from_min_size(
            pos2(0.0, 0.0),
            vec2(super::BASE_SIZE[0] as f32, super::BASE_SIZE[1] as f32),
        );
        let report_tex_ids: std::collections::HashSet<_> = (0..60)
            .filter_map(|idx| {
                art.report_frame_at(6, idx, full_canvas)
                    .map(|(f, _, _)| f.texture_id)
            })
            .chain((0..18).filter_map(|idx| {
                art.report_frame_at(0, idx, full_canvas)
                    .map(|(f, _, _)| f.texture_id)
            }))
            .collect();

        let mut timestamps: Vec<(String, f64, usize)> = (24..42)
            .map(|k| (format!("{k}/12"), k as f64 / 12.0, k))
            .collect();
        for j in 0..18 {
            timestamps.push((format!("2+{j}/12"), 2.0 + j as f64 / 12.0, 24 + j));
        }

        for (label, elapsed, seat_idx) in timestamps {
            let lead_idx = seat_idx - 24;
            let mut office = super::Office::new();
            let initial = vec![test_session("s1", "busy", &["fixer"], &["f1"])];
            office.update_sessions(&initial, None);
            let done = vec![test_session("s1", "busy", &[], &[])];
            office.update_sessions(&done, None);
            assert!(!office.advance_reports(0.0, 1.0));
            assert!(!office.advance_reports(elapsed, 1.0));

            let (meshes, _, _) = render_frame(&ctx, &done, &office, &art, 0.3);
            assert!(
                !meshes.iter().any(|(id, _, _)| *id == lead_sheet_tex),
                "{label}: lead original sprite must be replaced"
            );
            let drawn_reports: Vec<_> = meshes
                .iter()
                .filter(|(id, _, _)| report_tex_ids.contains(id))
                .copied()
                .collect();
            assert_eq!(drawn_reports.len(), 2, "{label}: expected lead + seat");

            let expected_lead_uv = entry_uv(&lead_entries[lead_idx]);
            let expected_seat_uv = entry_uv(&seat_entries[seat_idx]);
            assert!(
                uv_approx_eq(drawn_reports[0].2, expected_lead_uv),
                "{label}: lead frame mismatch (expected idx {lead_idx} uv {expected_lead_uv:?}, got {:?})",
                drawn_reports[0].2
            );
            assert!(
                uv_approx_eq(drawn_reports[1].2, expected_seat_uv),
                "{label}: seat frame mismatch (expected idx {seat_idx} uv {expected_seat_uv:?}, got {:?})",
                drawn_reports[1].2
            );
        }

        // Boundaries just outside [24, 42) must not replace seat 0.
        for (label, elapsed) in [("23/12", 23.0_f64 / 12.0), ("42/12", 42.0_f64 / 12.0)] {
            let mut office = super::Office::new();
            let initial = vec![test_session("s1", "busy", &["fixer"], &["f1"])];
            office.update_sessions(&initial, None);
            let done = vec![test_session("s1", "busy", &[], &[])];
            office.update_sessions(&done, None);
            assert!(!office.advance_reports(0.0, 1.0));
            assert!(!office.advance_reports(elapsed, 1.0));
            let (meshes, _, _) = render_frame(&ctx, &done, &office, &art, 0.3);
            assert!(
                meshes.iter().any(|(id, _, _)| *id == lead_sheet_tex),
                "{label}: lead original sprite must be visible"
            );
            assert_eq!(
                meshes
                    .iter()
                    .filter(|(id, _, _)| report_tex_ids.contains(id))
                    .count(),
                1,
                "{label}: only reporter should draw from atlas"
            );
        }
    }

    #[test]
    fn seat_chinese_names_cover_all_eleven_seats() {
        let expected = [
            "总控", "视觉", "圆桌", "顾问", "设计", "调研", "研发", "外援1", "外援2", "外援3",
            "外援4",
        ];
        for (seat_index, name) in expected.iter().enumerate() {
            assert_eq!(super::seat_chinese_name(seat_index), *name);
        }
    }

    #[test]
    fn working_seats_show_chinese_nameplate_and_idle_seats_do_not() {
        let ctx = eframe::egui::Context::default();
        super::super::fonts::install_cjk_fallback(&ctx);
        let art = super::Art::load(&ctx).expect("load embedded office art");
        let sessions = vec![test_session(
            "s1",
            "busy",
            &["orchestrator", "fixer", "fixer", "fixer", "acp1"],
            &["o1", "f1", "f2", "f3", "v1"],
        )];
        let mut office = super::Office::new();
        office.update_sessions(&sessions, None);

        let (_, texts, _) = render_frame(&ctx, &sessions, &office, &art, 0.3);
        for expected in ["总控", "研发", "×3", "外援1"] {
            assert!(
                texts.iter().any(|t| t == expected),
                "missing {expected} in {texts:?}"
            );
        }
        for idle in [
            "视觉", "圆桌", "顾问", "设计", "调研", "外援2", "外援3", "外援4",
        ] {
            assert!(
                !texts.iter().any(|t| t == idle),
                "idle seat label {idle} should not render in {texts:?}"
            );
        }
    }

    #[test]
    fn overhead_badge_glyphs_are_vertically_centered_in_pill() {
        let ctx = eframe::egui::Context::default();
        super::super::fonts::install_cjk_fallback(&ctx);

        let sizes = [
            (120.0_f32, 360.0_f32, 288.0_f32),
            (160.0_f32, 480.0_f32, 384.0_f32),
        ];
        for count in [1usize, 4usize] {
            for (current_size, win_w, win_h) in sizes {
                let raw = eframe::egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(win_w, win_h))),
                    ..Default::default()
                };
                let canvas = super::surface_rect(win_w, win_h);
                let _ = ctx.run(raw, |ctx| {
                    eframe::egui::CentralPanel::default().show(ctx, |ui| {
                        let painter = ui.painter();
                        for seat_index in 0..SEAT_COUNT {
                            let layout = super::layout_overhead_badge(
                                painter,
                                canvas,
                                seat_index,
                                count,
                                current_size,
                            );
                            let center_y = layout.pill.center().y;
                            let name_bounds = super::galley_visual_bounds(&layout.name_galley);
                            let name_pos_y = center_y - name_bounds.center().y;
                            let ink_top = name_pos_y + name_bounds.top();
                            let ink_bottom = name_pos_y + name_bounds.bottom();
                            assert!(
                                ((ink_top + ink_bottom) * 0.5 - center_y).abs() < 0.5,
                                "seat={seat_index} count={count} size={current_size} name not centered"
                            );
                            assert!(
                                ink_top >= layout.pill.top() && ink_bottom <= layout.pill.bottom(),
                                "seat={seat_index} count={count} size={current_size} name [{ink_top}, {ink_bottom}] outside pill [{}, {}]",
                                layout.pill.top(),
                                layout.pill.bottom()
                            );
                            if let Some(count_galley) = &layout.count_galley {
                                let count_bounds = super::galley_visual_bounds(count_galley);
                                let count_pos_y = center_y - count_bounds.center().y;
                                let c_top = count_pos_y + count_bounds.top();
                                let c_bottom = count_pos_y + count_bounds.bottom();
                                assert!(
                                    ((c_top + c_bottom) * 0.5 - center_y).abs() < 0.5,
                                    "seat={seat_index} count={count} size={current_size} count not centered"
                                );
                                assert!(
                                    c_top >= layout.pill.top() && c_bottom <= layout.pill.bottom(),
                                    "seat={seat_index} count={count} size={current_size} count [{c_top}, {c_bottom}] outside pill [{}, {}]",
                                    layout.pill.top(),
                                    layout.pill.bottom()
                                );
                            }
                        }
                    });
                });
            }
        }
    }

    #[test]
    fn overhead_badges_stay_inside_canvas_and_avoid_overlap_for_all_active_seats() {
        let ctx = eframe::egui::Context::default();
        super::super::fonts::install_cjk_fallback(&ctx);

        let cases = [
            ("all-one", [1usize; SEAT_COUNT]),
            ("mixed", [1, 2, 1, 4, 2, 3, 4, 1, 1, 1, 1]),
        ];
        let sizes = [
            (120.0_f32, 360.0_f32, 288.0_f32),
            (160.0_f32, 480.0_f32, 384.0_f32),
            (200.0_f32, 600.0_f32, 480.0_f32),
        ];

        for (case_name, counts) in cases {
            for (current_size, win_w, win_h) in sizes {
                let raw = eframe::egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(win_w, win_h))),
                    ..Default::default()
                };
                let canvas = super::surface_rect(win_w, win_h);
                let mut pills: Vec<(usize, Rect)> = Vec::new();
                let _ = ctx.run(raw, |ctx| {
                    eframe::egui::CentralPanel::default().show(ctx, |ui| {
                        let painter = ui.painter();
                        for (seat_index, &count) in counts.iter().enumerate() {
                            let layout = super::layout_overhead_badge(
                                painter,
                                canvas,
                                seat_index,
                                count,
                                current_size,
                            );
                            pills.push((seat_index, layout.pill));
                        }
                    });
                });

                for &(seat_index, pill) in &pills {
                    assert!(
                        canvas.contains_rect(pill),
                        "{case_name} size={current_size} seat={seat_index} pill={pill:?} outside canvas={canvas:?}"
                    );
                    for other_seat in 0..SEAT_COUNT {
                        if other_seat == seat_index {
                            continue;
                        }
                        let other_head = head_rect(canvas, other_seat);
                        assert!(
                            !pill.intersects(other_head),
                            "{case_name} size={current_size} seat={seat_index} pill={pill:?} overlaps head={other_seat} {other_head:?}"
                        );
                    }
                }
                for i in 0..pills.len() {
                    for j in (i + 1)..pills.len() {
                        assert!(
                            !pills[i].1.intersects(pills[j].1),
                            "{case_name} size={current_size} seat={} pill={:?} overlaps seat={} pill={:?}",
                            pills[i].0,
                            pills[i].1,
                            pills[j].0,
                            pills[j].1
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn shell_running_switches_idle_lead_to_sip_adds_roomba_and_stage_props() {
        let ctx = eframe::egui::Context::default();
        super::super::fonts::install_cjk_fallback(&ctx);
        let art = super::Art::load(&ctx).expect("load embedded office art");
        let idle = vec![test_session("s1", "idle", &[], &[])];
        let mut office = super::Office::new();
        office.update_sessions(&idle, None);

        let full = Rect::from_min_size(pos2(0.0, 0.0), vec2(360.0, 288.0));
        let lead_sip_tex = art
            .shell_lead_sip_frame(0.3, 1.0, full)
            .unwrap()
            .0
            .texture_id;
        let roomba_tex = art.shell_roomba_frame(0.3, 1.0, full).unwrap().0.texture_id;
        let coffee_tex = art.shell_coffee_prop(full).unwrap().0;
        let pizza_tex = art.shell_pizza_prop(full).unwrap().0;
        let moon_tex = art.shell_moon_prop(full).unwrap().0;
        let glow_tex = art.shell_sconce_glow().unwrap();

        let shell_at = |secs: u64| super::ShellActivity {
            commands: vec![super::super::shell_watch::ShellCommand {
                label: "xcodebuild".into(),
                elapsed_secs: secs,
            }],
            max_elapsed_secs: secs,
        };

        // Stage Active (30s): Mira sips, idle residents keep resting sheets, Roomba visible.
        let (meshes, texts, _) =
            render_frame_with_shell(&ctx, &idle, &office, &art, &shell_at(30), 0.3);
        let has = |tex| meshes.iter().any(|(id, _, _)| *id == tex);
        assert!(has(lead_sip_tex));
        assert!(has(roomba_tex));
        for seat in 1..=6 {
            let idle_tex = art.sheets()[seat].frame(0.3, 1.0, 0).texture_id;
            assert!(has(idle_tex), "idle resident {seat} should keep resting");
        }
        assert!(!has(coffee_tex));
        assert!(!has(pizza_tex));
        assert!(!has(moon_tex));
        assert!(!has(glow_tex));
        assert!(texts.iter().any(|t| t == "终端 00:30"), "texts={texts:?}");

        // Stage Coffee (360s)
        let (meshes, _, _) =
            render_frame_with_shell(&ctx, &idle, &office, &art, &shell_at(360), 0.3);
        assert!(meshes.iter().any(|(id, _, _)| *id == coffee_tex));
        assert!(!meshes.iter().any(|(id, _, _)| *id == pizza_tex));
        assert!(!meshes.iter().any(|(id, _, _)| *id == moon_tex));

        // Stage Pizza (960s)
        let (meshes, _, _) =
            render_frame_with_shell(&ctx, &idle, &office, &art, &shell_at(960), 0.3);
        assert!(meshes.iter().any(|(id, _, _)| *id == coffee_tex));
        assert!(meshes.iter().any(|(id, _, _)| *id == pizza_tex));
        assert!(!meshes.iter().any(|(id, _, _)| *id == moon_tex));

        // Stage Overtime (1900s): moon + smooth sconce glow texture.
        let (meshes, texts, _) =
            render_frame_with_shell(&ctx, &idle, &office, &art, &shell_at(1900), 0.3);
        assert!(meshes.iter().any(|(id, _, _)| *id == coffee_tex));
        assert!(meshes.iter().any(|(id, _, _)| *id == pizza_tex));
        assert!(meshes.iter().any(|(id, _, _)| *id == moon_tex));
        assert!(meshes.iter().any(|(id, _, _)| *id == glow_tex));
        assert!(texts.iter().any(|t| t == "加班 31:40"), "texts={texts:?}");

        // During an active report trip, Roomba yields the carpet.
        let fixer_busy = vec![test_session("s1", "busy", &["fixer"], &["f1"])];
        office.update_sessions(&fixer_busy, None);
        office.update_sessions(&idle, None);
        assert!(!office.advance_reports(0.0, 1.0));
        let (meshes, _, _) =
            render_frame_with_shell(&ctx, &idle, &office, &art, &shell_at(30), 0.3);
        assert!(!meshes.iter().any(|(id, _, _)| *id == roomba_tex));
    }
}
