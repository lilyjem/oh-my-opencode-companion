use eframe::egui;

use super::office::art::{Art, BASE_SIZE, DRAW_ORDER};
use super::office::{matching_detail, Office, Seat, SEAT_COUNT};
use super::{
    agent_detail_tooltip, attention_stroke, paint_outline, paint_title_strip, project_display_name,
    surface_rect, waiting_outline_rect,
};
use crate::state::SessionInfo;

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
        return seat.agent.clone();
    }
    let mut projects = std::collections::BTreeMap::<&str, Vec<String>>::new();
    for &index in &seat.source_indices {
        let (publisher, task) = office.source(index)?;
        let session = sessions.get(publisher)?;
        let mut text = matching_detail(session, task)
            .map(agent_detail_tooltip)
            .or_else(|| session.active_agents.get(task).cloned())?;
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
        "Needs input{more}: {} · {} | {title}",
        project_display_name(&s.cwd),
        s.session_id
    )
}

pub(super) fn render_office_session(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    sessions: &[SessionInfo],
    project: Option<&str>,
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
        let draw_replacements = |gap: usize| {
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

        for (gap, &seat_index) in DRAW_ORDER.iter().enumerate() {
            draw_replacements(gap);
            let seat = &seats[seat_index];
            if seat.agent.is_none()
                || reporter.is_some_and(|(s, _, _)| s == seat_index)
                || (seat_index == 0 && lead.is_some())
            {
                continue;
            }
            let sheet = &sheets[seat_index];
            let frame = sheet.frame(time_seconds, speed, seat.source_indices.len());
            painter.image(
                frame.texture_id,
                sheet.rect(canvas),
                frame.uv,
                egui::Color32::WHITE,
            );
        }
        draw_replacements(DRAW_ORDER.len());

        // Draw cues after every sprite so overlapping crops cannot hide them.
        // Each dot sits just above-right of its head anchor.
        let radius = (canvas.width() * 0.009).clamp(2.0, 4.0);
        for (seat_index, seat) in seats.iter().enumerate() {
            if seat.agent.is_none() {
                continue;
            }
            let marker = head_marker(canvas, seat_index);
            let count = seat.source_indices.len();
            if count > 1 {
                let color = match count {
                    2 => egui::Color32::from_rgb(255, 219, 111),
                    3 => egui::Color32::from_rgb(255, 169, 86),
                    _ => egui::Color32::from_rgb(255, 129, 112),
                };
                let font = egui::FontId::proportional((current_size * 0.08).clamp(9.0, 13.0));
                let label = painter.layout_no_wrap(format!("×{count}"), font, color);
                let rect = egui::Rect::from_center_size(marker, label.size());
                painter.rect_filled(
                    rect.expand2(egui::vec2(2.0, 0.5)),
                    4.0,
                    egui::Color32::from_rgb(67, 45, 38),
                );
                painter.galley(rect.min, label, color);
                continue;
            }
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
            egui::Id::new(("companion-office-seat", project, seat_index)),
            egui::Sense::hover(),
        );
        if response.hovered() {
            if let Some(text) = seat_hover_text(office, seat, sessions) {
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
        (None, _) => format!("All projects · {} sessions", sessions.len()),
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
            super::waiting_title(&s, 2, "All projects"),
            "Needs input (+2): alpha · child-2 | All projects"
        );
    }

    #[test]
    fn head_boxes_and_markers_follow_base_anchors_without_overlap() {
        let full = Rect::from_min_size(
            pos2(0.0, 0.0),
            vec2(super::BASE_SIZE[0] as f32, super::BASE_SIZE[1] as f32),
        );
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
        assert_eq!(head_half_base(0), 80.0);
        assert_eq!(head_half_base(1), 38.0);
    }

    #[test]
    fn head_boxes_scale_with_the_office_canvas() {
        for &width in &[240.0_f32, 360.0, 480.0, 600.0] {
            let canvas = Rect::from_min_size(pos2(10.0, 20.0), vec2(width, width * 4.0 / 5.0));
            let scale = width / super::BASE_SIZE[0] as f32;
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
                    sessions,
                    None,
                    office,
                    art,
                    120.0,
                    1.0,
                    time_seconds,
                    360.0,
                    288.0,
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
        assert!(texts.iter().any(|t| t == "×4"), "texts={texts:?}");
        assert!(
            texts.iter().any(|t| t.contains("Needs input: proj · s1")),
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
}
