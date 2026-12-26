use eframe::egui;

use super::attention::{attention_stroke, paint_outline};
use super::geometry::{cell_rects, grid_dims, surface_rect, waiting_outline_rect, SURFACE_INSET};
use crate::gifs::AnimationFrame;
use crate::state::{CompanionAgentDetail, SessionInfo};

pub(super) fn agent_display_name(agent: &str) -> String {
    let lower = agent.trim();
    let zh = match lower {
        "orchestrator" => Some("总控"),
        "observer" => Some("视觉"),
        "council" | "councillor" => Some("圆桌"),
        "oracle" => Some("顾问"),
        "designer" => Some("设计"),
        "explorer" => Some("调研"),
        "fixer" => Some("研发"),
        _ if lower.starts_with("councillor-") => Some("圆桌"),
        _ => None,
    };
    match zh {
        Some(name) => format!("{name}（{lower}）"),
        None => lower.to_string(),
    }
}

pub(super) fn agent_detail_tooltip(detail: &CompanionAgentDetail) -> String {
    let mut lines = vec![agent_display_name(&detail.agent)];
    if let Some(model) = detail.model.as_deref() {
        lines.push(format!("模型：{model}"));
    }
    if let Some(variant) = detail.variant.as_deref() {
        lines.push(format!("档位：{variant}"));
    }
    lines.join("\n")
}

pub(super) fn render_session(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    session: &SessionInfo,
    agent_frames: &[(usize, AnimationFrame)],
    current_size: f32,
    win_w: f32,
    win_h: f32,
) {
    let cwd = &session.cwd;

    let project = std::path::Path::new(&cwd)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown")
        .to_string();

    let n = agent_frames.len().max(1);
    let (cols, rows) = grid_dims(n);
    let rects = cell_rects(n, cols, rows, current_size);

    let surface = surface_rect(win_w, win_h);
    ui.painter().rect_filled(surface, 0.0, egui::Color32::BLACK);

    for (i, (source_index, frame)) in agent_frames.iter().enumerate() {
        if let Some(&cell) = rects.get(i) {
            ui.painter().image(
                frame.texture_id,
                cell.shrink(SURFACE_INSET),
                frame.uv,
                egui::Color32::WHITE,
            );

            if let Some(detail) = session.active_agent_details.get(*source_index) {
                ui.interact(
                    cell,
                    egui::Id::new(("companion-agent-detail", &session.session_id, source_index)),
                    egui::Sense::hover(),
                )
                .on_hover_text(agent_detail_tooltip(detail));
            }
        }
    }

    paint_title_strip(ui, ctx, win_w, win_h, current_size, &project, 0);

    if let Some(stroke) = attention_stroke(&session.status) {
        paint_outline(ui.painter(), waiting_outline_rect(win_w, win_h), stroke);
    }
}

pub(super) fn paint_title_strip(
    ui: &egui::Ui,
    ctx: &egui::Context,
    win_w: f32,
    win_h: f32,
    current_size: f32,
    project: &str,
    overflow: usize,
) {
    let label_h = (current_size * 0.15).clamp(13.0, 30.0);
    let font_size = (current_size * 0.09).clamp(9.0, 13.0);
    let strip = egui::Rect::from_min_size(
        egui::pos2(SURFACE_INSET, win_h - label_h - SURFACE_INSET),
        egui::vec2(win_w - SURFACE_INSET * 2.0, label_h),
    );
    let painter = ui.painter();
    painter.rect_filled(strip, 0.0, egui::Color32::from_black_alpha(185));

    let fid = egui::FontId::proportional(font_size);
    if overflow == 0 {
        let label = fit_text(ctx, project, &fid, win_w - 10.0);
        painter.text(
            strip.center(),
            egui::Align2::CENTER_CENTER,
            &label,
            fid,
            egui::Color32::WHITE,
        );
        return;
    }

    // Keep the overflow count right-aligned so fit_text can only shorten the project name.
    let badge = format!("+{overflow}");
    let badge_width = ctx.fonts(|fonts| {
        fonts
            .layout_no_wrap(badge.clone(), fid.clone(), egui::Color32::WHITE)
            .rect
            .width()
    });
    let pad = 6.0;
    let project_width = (strip.width() - badge_width - pad * 3.0).max(0.0);
    let label = fit_text(ctx, project, &fid, project_width);
    let y = strip.center().y;
    painter.text(
        egui::pos2(strip.left() + pad, y),
        egui::Align2::LEFT_CENTER,
        &label,
        fid.clone(),
        egui::Color32::WHITE,
    );
    painter.text(
        egui::pos2(strip.right() - pad, y),
        egui::Align2::RIGHT_CENTER,
        &badge,
        fid,
        egui::Color32::from_rgb(245, 190, 75),
    );
}

pub(super) fn fit_text(
    ctx: &egui::Context,
    text: &str,
    font_id: &egui::FontId,
    max_width: f32,
) -> String {
    let measure = |s: &str| -> f32 {
        ctx.fonts(|f| f.layout_no_wrap(s.to_string(), font_id.clone(), egui::Color32::WHITE))
            .rect
            .width()
    };
    if measure(text) <= max_width {
        return text.to_string();
    }
    let ellipsis = "…";
    let budget = (max_width - measure(ellipsis)).max(0.0);
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let end = chars[mid - 1].0 + chars[mid - 1].1.len_utf8();
        if measure(&text[..end]) <= budget {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    if lo == 0 {
        return ellipsis.to_string();
    }
    let end = chars[lo - 1].0 + chars[lo - 1].1.len_utf8();
    format!("{}{ellipsis}", &text[..end])
}
