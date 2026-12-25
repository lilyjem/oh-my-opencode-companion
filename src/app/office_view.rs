use eframe::egui;

use super::office::art::{Art, BASE_SIZE, DRAW_ORDER};
use super::office::{matching_detail, Office, Seat, SEAT_COUNT};
use super::{
    agent_detail_tooltip, attention_stroke, paint_outline, paint_title_strip, project_display_name,
    surface_rect, waiting_outline_rect,
};
use crate::state::SessionInfo;

// Head positions in seat order on the 900x720 base canvas. Crops include
// shadows and neighboring furniture, so cues and hit boxes use these anchors.
const HEAD_ANCHORS: [[f32; 2]; SEAT_COUNT] = [
    [595.0, 211.0], // orchestrator
    [353.0, 300.0], // observer
    [418.0, 275.0], // council
    [457.0, 220.0], // oracle
    [548.0, 379.0], // designer
    [617.0, 343.0], // explorer
    [650.0, 295.0], // fixer
    [238.0, 418.0], // acp1
    [417.0, 490.0], // acp2
    [286.0, 379.0], // acp3
    [465.0, 447.0], // acp4
];
const HEAD_HALF_BASE: f32 = 23.0;
const ORCHESTRATOR_HEAD_HALF_BASE: f32 = 48.0;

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

pub(super) fn seat_hover_text(seat: &Seat, session: &SessionInfo) -> Option<String> {
    let details: Vec<String> = seat
        .source_indices
        .iter()
        .filter_map(|&index| {
            matching_detail(session, index)
                .map(agent_detail_tooltip)
                .or_else(|| session.active_agents.get(index).cloned())
        })
        .collect();
    if details.is_empty() {
        seat.agent.clone()
    } else {
        Some(details.join("\n\n"))
    }
}

pub(super) fn render_office_session(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    session: &SessionInfo,
    office: &Office,
    art: &Art,
    current_size: f32,
    speed: f32,
    time_seconds: f64,
    win_w: f32,
    win_h: f32,
) {
    let surface = surface_rect(win_w, win_h);
    let canvas = art.base_rect(surface);
    let sheets = art.sheets();
    let seats = office.seats();

    {
        let painter = ui.painter();
        painter.rect_filled(surface, 0.0, egui::Color32::BLACK);
        painter.image(
            art.base_texture_id(),
            canvas,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );

        // DRAW_ORDER is camera depth; seat order still indexes sheets and anchors.
        for &seat_index in &DRAW_ORDER {
            let seat = &seats[seat_index];
            if seat.agent.is_none() {
                continue;
            }
            let sheet = &sheets[seat_index];
            let frame = sheet.frame(time_seconds, speed, seat.is_active());
            painter.image(
                frame.texture_id,
                sheet.rect(canvas),
                frame.uv,
                egui::Color32::WHITE,
            );
        }

        // Draw cues after every sprite so overlapping crops cannot hide them.
        // Each dot sits just above-right of its head anchor.
        let radius = (canvas.width() * 0.009).clamp(2.0, 4.0);
        for (seat_index, seat) in seats.iter().enumerate() {
            if seat.agent.is_none() {
                continue;
            }
            let marker = head_marker(canvas, seat_index);
            painter.circle_filled(marker, radius + 1.0, egui::Color32::from_black_alpha(150));
            if seat.is_active() {
                painter.circle_filled(marker, radius, egui::Color32::from_rgb(245, 190, 75));
            } else {
                painter.circle_stroke(
                    marker,
                    radius,
                    egui::Stroke::new(
                        1.0_f32,
                        egui::Color32::from_rgba_unmultiplied(205, 210, 218, 160),
                    ),
                );
            }
        }
    }

    for (seat_index, seat) in seats.iter().enumerate() {
        if seat.agent.is_none() {
            continue;
        }
        let response = ui.interact(
            head_rect(canvas, seat_index),
            egui::Id::new(("companion-office-seat", &session.session_id, seat_index)),
            egui::Sense::hover(),
        );
        if response.hovered() {
            if let Some(text) = seat_hover_text(seat, session) {
                response.on_hover_text(text);
            }
        }
    }

    paint_title_strip(
        ui,
        ctx,
        win_w,
        win_h,
        current_size,
        &project_display_name(&session.cwd),
        office.overflow(),
    );
    if let Some(stroke) = attention_stroke(&session.status) {
        paint_outline(ui.painter(), waiting_outline_rect(win_w, win_h), stroke);
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{pos2, vec2, Rect};

    use super::{head_half_base, head_marker, head_rect, HEAD_ANCHORS, SEAT_COUNT};

    #[test]
    fn head_boxes_and_markers_follow_base_anchors_without_overlap() {
        let full = Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 720.0));
        let mut rects: Vec<Rect> = Vec::new();
        for index in 0..SEAT_COUNT {
            let rect = head_rect(full, index);
            let anchor = HEAD_ANCHORS[index];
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
        assert_eq!(head_half_base(0), 48.0);
        assert_eq!(head_half_base(1), 23.0);
    }

    #[test]
    fn head_boxes_scale_with_the_office_canvas() {
        for &width in &[240.0_f32, 360.0, 480.0, 600.0] {
            let canvas = Rect::from_min_size(pos2(10.0, 20.0), vec2(width, width * 4.0 / 5.0));
            let scale = width / 900.0;
            for index in 0..SEAT_COUNT {
                let rect = head_rect(canvas, index);
                let anchor = HEAD_ANCHORS[index];
                let center = pos2(10.0 + anchor[0] * scale, 20.0 + anchor[1] * scale);
                assert!((rect.center() - center).length() < 1e-3);
                assert!((rect.width() - head_half_base(index) * 2.0 * scale).abs() < 1e-3);
                assert!(canvas.contains_rect(rect));
                assert!(canvas.contains(head_marker(canvas, index)));
            }
        }
    }
}
