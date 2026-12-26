use eframe::egui;

use crate::state::SessionInfo;

pub(super) fn attention_type_for_status(status: &str) -> Option<egui::UserAttentionType> {
    match status {
        "waiting-input" => Some(egui::UserAttentionType::Informational),
        _ => None,
    }
}

pub(super) fn attention_key(session: &SessionInfo) -> Option<(String, u64)> {
    attention_type_for_status(&session.status)
        .map(|_| (session.session_id.clone(), session.attention_seq))
}

pub(super) fn attention_change(
    previous: &mut Vec<(String, u64)>,
    sessions: &[SessionInfo],
) -> Option<egui::UserAttentionType> {
    let next: Vec<_> = sessions.iter().filter_map(attention_key).collect();
    let notify = next.iter().any(|key| !previous.contains(key));
    let reset = next.is_empty() && !previous.is_empty();
    *previous = next;
    if notify {
        attention_type_for_status("waiting-input")
    } else {
        reset.then_some(egui::UserAttentionType::Reset)
    }
}

pub(super) fn attention_stroke(status: &str) -> Option<egui::Stroke> {
    match status {
        "waiting-input" => Some(egui::Stroke::new(
            2.0_f32,
            egui::Color32::from_rgb(245, 190, 75),
        )),
        _ => None,
    }
}

pub(super) fn paint_outline(painter: &egui::Painter, rect: egui::Rect, stroke: egui::Stroke) {
    painter.line_segment([rect.left_top(), rect.right_top()], stroke);
    painter.line_segment([rect.right_top(), rect.right_bottom()], stroke);
    painter.line_segment([rect.right_bottom(), rect.left_bottom()], stroke);
    painter.line_segment([rect.left_bottom(), rect.left_top()], stroke);
}
