use egui::{pos2, vec2, ColorImage, Context, Rect, TextureHandle, TextureId, TextureOptions};

use crate::gifs::AnimationFrame;

use super::SEAT_COUNT;
pub(in crate::app) const DRAW_ORDER: [usize; SEAT_COUNT] = [3, 0, 2, 6, 1, 5, 4, 9, 7, 10, 8];

pub(in crate::app) const BASE_SIZE: [u32; 2] = [900, 720];
const SHEET_COLS: usize = 5;
const VISITOR_ROWS: usize = 2;
const RESIDENT_ROWS: usize = 5;
const PING_PONG: [usize; 8] = [0, 1, 2, 3, 4, 3, 2, 1];

const BASE_BYTES: &[u8] = include_bytes!("../../../animations/office/office-base.png");
const SEATS: [SeatSpec<'static>; SEAT_COUNT] = [
    SeatSpec {
        name: "orchestrator",
        draw_rect: [447, 80, 278, 230],
        bytes: include_bytes!("../../../animations/office/sheets/role_orchestrator.png"),
    },
    SeatSpec {
        name: "observer",
        draw_rect: [295, 258, 119, 99],
        bytes: include_bytes!("../../../animations/office/sheets/role_observer.png"),
    },
    SeatSpec {
        name: "council",
        draw_rect: [355, 201, 122, 122],
        bytes: include_bytes!("../../../animations/office/sheets/role_council.png"),
    },
    SeatSpec {
        name: "oracle",
        draw_rect: [370, 167, 137, 106],
        bytes: include_bytes!("../../../animations/office/sheets/role_oracle.png"),
    },
    SeatSpec {
        name: "designer",
        draw_rect: [493, 344, 159, 114],
        bytes: include_bytes!("../../../animations/office/sheets/role_designer.png"),
    },
    SeatSpec {
        name: "explorer",
        draw_rect: [552, 292, 182, 119],
        bytes: include_bytes!("../../../animations/office/sheets/role_explorer.png"),
    },
    SeatSpec {
        name: "fixer",
        draw_rect: [595, 262, 151, 115],
        bytes: include_bytes!("../../../animations/office/sheets/role_fixer.png"),
    },
    SeatSpec {
        name: "acp1",
        draw_rect: [177, 343, 151, 180],
        bytes: include_bytes!("../../../animations/office/sheets/visitor_acp1.png"),
    },
    SeatSpec {
        name: "acp2",
        draw_rect: [380, 453, 116, 129],
        bytes: include_bytes!("../../../animations/office/sheets/visitor_acp2.png"),
    },
    SeatSpec {
        name: "acp3",
        draw_rect: [242, 343, 74, 127],
        bytes: include_bytes!("../../../animations/office/sheets/visitor_acp3.png"),
    },
    SeatSpec {
        name: "acp4",
        draw_rect: [428, 418, 102, 114],
        bytes: include_bytes!("../../../animations/office/sheets/visitor_acp4.png"),
    },
];

struct SeatSpec<'a> {
    name: &'static str,
    draw_rect: [u32; 4],
    bytes: &'a [u8],
}

pub(in crate::app) struct SeatArt {
    texture: TextureHandle,
    draw_rect: [u32; 4],
    rows: usize,
}

impl SeatArt {
    pub(in crate::app) fn rect(&self, canvas: Rect) -> Rect {
        seat_rect(self.draw_rect, canvas)
    }

    pub(in crate::app) fn frame(
        &self,
        time_seconds: f64,
        speed: f32,
        task_count: usize,
    ) -> AnimationFrame {
        let row = frame_row(task_count, self.rows);
        AnimationFrame {
            texture_id: self.texture.id(),
            uv: frame_uv(
                frame_column(time_seconds, speed, task_count),
                row,
                self.rows,
            ),
        }
    }
}

pub(in crate::app) struct Art {
    base: TextureHandle,
    sheets: [SeatArt; SEAT_COUNT],
}

impl Art {
    pub(in crate::app) fn load(ctx: &Context) -> Option<Self> {
        Self::load_from(ctx, BASE_BYTES, &SEATS)
    }

    fn load_from(
        ctx: &Context,
        base_bytes: &[u8],
        seats: &[SeatSpec<'_>; SEAT_COUNT],
    ) -> Option<Self> {
        let base_image = decode_png(base_bytes)
            .map_err(|err| crate::log::debug(format!("office base decode failed err={err}")))
            .ok()?;
        if !is_base_aspect_valid(base_image.size) {
            crate::log::debug(format!(
                "office base size invalid size={:?}",
                base_image.size
            ));
            return None;
        }

        // Decode and validate every sheet before uploading any textures to the GPU.
        let mut decoded = Vec::with_capacity(SEAT_COUNT);
        for spec in seats {
            if !rect_in_bounds(spec.draw_rect) {
                crate::log::debug(format!(
                    "office seat rect out of bounds name={} rect={:?}",
                    spec.name, spec.draw_rect
                ));
                return None;
            }
            let image = decode_png(spec.bytes)
                .map_err(|err| {
                    crate::log::debug(format!(
                        "office sheet decode failed name={} err={err}",
                        spec.name
                    ))
                })
                .ok()?;
            let Some(rows) = infer_sheet_rows(image.size, spec.draw_rect) else {
                crate::log::debug(format!(
                    "office sheet size invalid name={} size={:?} rect={:?}",
                    spec.name, image.size, spec.draw_rect
                ));
                return None;
            };
            decoded.push((spec.name, spec.draw_rect, rows, image));
        }

        let base = ctx.load_texture("office-base", base_image, TextureOptions::LINEAR);
        let sheets: [SeatArt; SEAT_COUNT] = decoded
            .into_iter()
            .map(|(name, draw_rect, rows, image)| SeatArt {
                texture: ctx.load_texture(
                    format!("office-sheet-{name}"),
                    image,
                    // Interpolating the binary cutout masks creates bright fringes on macOS.
                    TextureOptions::NEAREST,
                ),
                draw_rect,
                rows,
            })
            .collect::<Vec<_>>()
            .try_into()
            .ok()?;

        Some(Self { base, sheets })
    }

    pub(in crate::app) fn base_texture_id(&self) -> TextureId {
        self.base.id()
    }

    pub(in crate::app) fn base_rect(&self, bounds: Rect) -> Rect {
        fit_canvas(bounds)
    }

    pub(in crate::app) fn sheets(&self) -> &[SeatArt; SEAT_COUNT] {
        &self.sheets
    }
}

fn frame_ms(task_count: usize) -> f64 {
    match task_count {
        0 => 250.0,
        1 => 150.0,
        2 => 120.0,
        3 => 95.0,
        _ => 75.0,
    }
}

fn frame_row(task_count: usize, rows: usize) -> usize {
    match task_count {
        0 => 1,
        1 => 0,
        2 if rows == RESIDENT_ROWS => 2,
        3 if rows == RESIDENT_ROWS => 3,
        _ if rows == RESIDENT_ROWS => 4,
        _ => 0,
    }
}

fn frame_column(time_seconds: f64, speed: f32, task_count: usize) -> usize {
    if !time_seconds.is_finite() || time_seconds <= 0.0 {
        return 0;
    }
    let speed = f64::from(crate::gifs::normalized_speed(speed));
    let tick = (time_seconds * 1000.0 * speed / frame_ms(task_count)).floor() as usize;
    PING_PONG[tick % PING_PONG.len()]
}

fn frame_uv(col: usize, row: usize, rows: usize) -> Rect {
    let col = col.min(SHEET_COLS - 1);
    let row = row.min(rows - 1);
    let w = 1.0 / SHEET_COLS as f32;
    let h = 1.0 / rows as f32;
    Rect::from_min_max(
        pos2(col as f32 * w, row as f32 * h),
        pos2((col + 1) as f32 * w, (row + 1) as f32 * h),
    )
}

fn fit_canvas(bounds: Rect) -> Rect {
    let w = bounds.width().max(0.0);
    let h = bounds.height().max(0.0);
    let scale = (w / BASE_SIZE[0] as f32).min(h / BASE_SIZE[1] as f32);
    let size = vec2(BASE_SIZE[0] as f32 * scale, BASE_SIZE[1] as f32 * scale);
    Rect::from_center_size(bounds.center(), size)
}

fn seat_rect(draw_rect: [u32; 4], canvas: Rect) -> Rect {
    let [x, y, w, h] = draw_rect;
    let sx = canvas.width() / BASE_SIZE[0] as f32;
    let sy = canvas.height() / BASE_SIZE[1] as f32;
    Rect::from_min_size(
        pos2(canvas.min.x + x as f32 * sx, canvas.min.y + y as f32 * sy),
        vec2(w as f32 * sx, h as f32 * sy),
    )
}

fn rect_in_bounds(draw_rect: [u32; 4]) -> bool {
    let [x, y, w, h] = draw_rect;
    w > 0
        && h > 0
        && x.checked_add(w).is_some_and(|end| end <= BASE_SIZE[0])
        && y.checked_add(h).is_some_and(|end| end <= BASE_SIZE[1])
}

fn decode_png(bytes: &[u8]) -> Result<ColorImage, image::ImageError> {
    let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)?.to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    Ok(ColorImage::from_rgba_unmultiplied(size, image.as_raw()))
}

fn is_base_aspect_valid(size: [usize; 2]) -> bool {
    let [w, h] = size;
    w > 0 && h > 0 && w.checked_mul(BASE_SIZE[1] as usize) == h.checked_mul(BASE_SIZE[0] as usize)
}

fn infer_sheet_rows(size: [usize; 2], draw_rect: [u32; 4]) -> Option<usize> {
    let [w, h] = size;
    let [_, _, cell_w, cell_h] = draw_rect;
    let cell_w = cell_w as usize;
    let cell_h = cell_h as usize;
    if cell_w == 0 || cell_h == 0 || w != cell_w.checked_mul(SHEET_COLS)? {
        return None;
    }
    if h == cell_h.checked_mul(VISITOR_ROWS)? {
        Some(VISITOR_ROWS)
    } else if h == cell_h.checked_mul(RESIDENT_ROWS)? {
        Some(RESIDENT_ROWS)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use egui::{pos2, vec2, Color32, Context, Rect};
    use image::{ImageFormat, Rgba, RgbaImage};

    use super::super::{RESIDENT_AGENTS, RESIDENT_COUNT};
    use super::{
        decode_png, fit_canvas, frame_column, frame_ms, frame_row, frame_uv, infer_sheet_rows,
        rect_in_bounds, seat_rect, Art, SeatSpec, BASE_BYTES, BASE_SIZE, DRAW_ORDER, RESIDENT_ROWS,
        SEATS, SEAT_COUNT, VISITOR_ROWS,
    };

    fn encode_png(width: u32, height: u32, rgba: [u8; 4]) -> Vec<u8> {
        let img = RgbaImage::from_pixel(width, height, Rgba(rgba));
        let mut out = Cursor::new(Vec::new());
        img.write_to(&mut out, ImageFormat::Png)
            .expect("encode test png");
        out.into_inner()
    }

    fn encode_jpeg(width: u32, height: u32) -> Vec<u8> {
        let img = image::RgbImage::from_pixel(width, height, image::Rgb([20, 40, 60]));
        let mut out = Cursor::new(Vec::new());
        img.write_to(&mut out, ImageFormat::Jpeg)
            .expect("encode test jpeg");
        out.into_inner()
    }

    #[test]
    fn frame_column_uses_busyness_cadence_with_ping_pong_wrap() {
        let expected = [0, 1, 2, 3, 4, 3, 2, 1, 0, 1];
        for (task_count, ms) in [
            (0, 250.0),
            (1, 150.0),
            (2, 120.0),
            (3, 95.0),
            (4, 75.0),
            (5, 75.0),
        ] {
            assert_eq!(frame_ms(task_count), ms, "cadence for {task_count}");
            for (tick, col) in expected.iter().enumerate() {
                let time = (tick as f64 * ms) / 1000.0;
                assert_eq!(
                    frame_column(time, 1.0, task_count),
                    *col,
                    "tasks={task_count} tick={tick}"
                );
            }
            assert_eq!(
                frame_column((ms - 1.0) / 1000.0, 1.0, task_count),
                0,
                "just before boundary for tasks={task_count}"
            );
        }
        assert_eq!(frame_column(-1.0, 1.0, 1), 0);
        assert_eq!(frame_column(f64::NAN, 1.0, 0), 0);
        assert_eq!(frame_column(f64::INFINITY, 1.0, 4), 0);
    }

    #[test]
    fn frame_column_respects_normalized_speed() {
        assert_eq!(frame_column(0.075, 2.0, 1), 1);
        assert_eq!(frame_column(0.300, 0.5, 1), 1);
        assert_eq!(frame_column(0.500, 0.5, 0), 1);
        assert_eq!(frame_column(0.060, 2.0, 2), 1);
        assert_eq!(frame_column(0.190, 0.5, 3), 1);
        // Speed is clamped to [0.25, 4.0] via gifs::normalized_speed.
        assert_eq!(frame_column(0.0375, 99.0, 1), 1);
        assert_eq!(frame_column(0.600, 0.01, 1), 1);
    }

    #[test]
    fn frame_row_and_uv_cover_five_row_residents_and_two_row_visitors() {
        assert_eq!(
            (0..=5)
                .map(|n| frame_row(n, RESIDENT_ROWS))
                .collect::<Vec<_>>(),
            vec![1, 0, 2, 3, 4, 4]
        );
        assert_eq!(
            (0..=5)
                .map(|n| frame_row(n, VISITOR_ROWS))
                .collect::<Vec<_>>(),
            vec![1, 0, 0, 0, 0, 0]
        );

        let work_first = frame_uv(0, 0, VISITOR_ROWS);
        assert_eq!(
            work_first,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(0.2, 0.5))
        );
        let work_last = frame_uv(4, 0, VISITOR_ROWS);
        assert_eq!(
            work_last,
            Rect::from_min_max(pos2(0.8, 0.0), pos2(1.0, 0.5))
        );
        let rest_mid = frame_uv(2, 1, VISITOR_ROWS);
        assert!((rest_mid.min.x - 0.4).abs() < 1e-6);
        assert!((rest_mid.max.x - 0.6).abs() < 1e-6);
        assert_eq!(rest_mid.min.y, 0.5);
        assert_eq!(rest_mid.max.y, 1.0);
        assert_eq!(frame_uv(9, 7, VISITOR_ROWS), frame_uv(4, 1, VISITOR_ROWS));

        let overloaded = frame_uv(3, 4, RESIDENT_ROWS);
        assert!((overloaded.min.x - 0.6).abs() < 1e-6);
        assert!((overloaded.max.x - 0.8).abs() < 1e-6);
        assert!((overloaded.min.y - 0.8).abs() < 1e-6);
        assert!((overloaded.max.y - 1.0).abs() < 1e-6);
        assert_eq!(frame_uv(9, 9, RESIDENT_ROWS), frame_uv(4, 4, RESIDENT_ROWS));
    }

    #[test]
    fn geometry_preserves_5_to_4_canvas_and_scales_draw_rects() {
        let exact = Rect::from_min_size(pos2(10.0, 20.0), vec2(450.0, 360.0));
        assert_eq!(fit_canvas(exact), exact);

        let wide = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 400.0));
        let fitted_wide = fit_canvas(wide);
        assert_eq!(fitted_wide.size(), vec2(500.0, 400.0));
        assert_eq!(fitted_wide.center(), wide.center());

        let tall = Rect::from_min_size(pos2(0.0, 0.0), vec2(500.0, 800.0));
        let fitted_tall = fit_canvas(tall);
        assert_eq!(fitted_tall.size(), vec2(500.0, 400.0));
        assert_eq!(fitted_tall.center(), tall.center());

        let half = Rect::from_min_size(pos2(10.0, 20.0), vec2(450.0, 360.0));
        assert_eq!(
            seat_rect([100, 200, 120, 80], half),
            Rect::from_min_size(pos2(60.0, 120.0), vec2(60.0, 40.0))
        );
    }

    #[test]
    fn rect_in_bounds_rejects_empty_and_out_of_canvas_rects() {
        assert!(rect_in_bounds([0, 0, BASE_SIZE[0], BASE_SIZE[1]]));
        assert!(rect_in_bounds([10, 20, 100, 80]));
        assert!(!rect_in_bounds([0, 0, 0, 80]));
        assert!(!rect_in_bounds([0, 0, 80, 0]));
        assert!(!rect_in_bounds([850, 0, 100, 80]));
        assert!(!rect_in_bounds([0, 700, 80, 40]));
        assert!(!rect_in_bounds([u32::MAX, 0, 1, 1]));
    }

    #[test]
    fn decode_png_preserves_rgba_and_rejects_jpeg() {
        let png = encode_png(2, 2, [12, 34, 56, 78]);
        let image = decode_png(&png).expect("decode valid png");
        assert_eq!(image.size, [2, 2]);
        assert_eq!(
            image.pixels[0],
            Color32::from_rgba_unmultiplied(12, 34, 56, 78)
        );

        let jpeg = encode_jpeg(2, 2);
        assert!(decode_png(&jpeg).is_err());
    }

    #[test]
    fn infer_sheet_rows_accepts_only_exact_5x2_or_5x5() {
        assert_eq!(infer_sheet_rows([50, 20], [0, 0, 10, 10]), Some(2));
        assert_eq!(infer_sheet_rows([50, 50], [0, 0, 10, 10]), Some(5));
        assert_eq!(infer_sheet_rows([50, 30], [0, 0, 10, 10]), None);
        assert_eq!(infer_sheet_rows([50, 40], [0, 0, 10, 10]), None);
        assert_eq!(infer_sheet_rows([40, 20], [0, 0, 10, 10]), None);
        assert_eq!(infer_sheet_rows([50, 20], [0, 0, 0, 10]), None);
        assert_eq!(infer_sheet_rows([50, 20], [0, 0, 10, 0]), None);
    }

    #[test]
    fn art_load_from_caches_textures_infers_rows_and_rejects_invalid_inputs() {
        let ctx = Context::default();
        let base_png = encode_png(10, 8, [5, 10, 15, 255]);
        let sheet_2 = encode_png(80, 32, [200, 100, 50, 128]);
        let sheet_5 = encode_png(80, 80, [200, 100, 50, 128]);
        let specs: [SeatSpec<'_>; SEAT_COUNT] = std::array::from_fn(|i| SeatSpec {
            name: "seat",
            draw_rect: [i as u32 * 20, 10, 16, 16],
            bytes: if i == 0 { &sheet_5 } else { &sheet_2 },
        });

        let art = Art::load_from(&ctx, &base_png, &specs).expect("load valid in-memory png art");
        let canvas = art.base_rect(Rect::from_min_size(pos2(0.0, 0.0), vec2(450.0, 360.0)));
        assert_eq!(canvas.size(), vec2(450.0, 360.0));
        let first_id = art.base_texture_id();
        assert_eq!(art.base_texture_id(), first_id);

        let resident_5 = &art.sheets()[0];
        assert_eq!(
            resident_5.rect(canvas),
            Rect::from_min_size(pos2(0.0, 5.0), vec2(8.0, 8.0))
        );
        let rest_5 = resident_5.frame(0.250, 1.0, 0);
        let normal_5 = resident_5.frame(0.150, 1.0, 1);
        let double_5 = resident_5.frame(0.120, 1.0, 2);
        let triple_5 = resident_5.frame(0.095, 1.0, 3);
        let over_5 = resident_5.frame(0.075, 1.0, 4);
        let clamped_5 = resident_5.frame(0.075, 1.0, 5);
        assert_eq!(rest_5.texture_id, normal_5.texture_id);
        assert_eq!(rest_5.uv, frame_uv(1, 1, RESIDENT_ROWS));
        assert_eq!(normal_5.uv, frame_uv(1, 0, RESIDENT_ROWS));
        assert_eq!(double_5.uv, frame_uv(1, 2, RESIDENT_ROWS));
        assert_eq!(triple_5.uv, frame_uv(1, 3, RESIDENT_ROWS));
        assert_eq!(over_5.uv, frame_uv(1, 4, RESIDENT_ROWS));
        assert_eq!(clamped_5.uv, over_5.uv);

        let visitor_2 = &art.sheets()[7];
        assert_eq!(
            visitor_2.frame(0.250, 1.0, 0).uv,
            frame_uv(1, 1, VISITOR_ROWS)
        );
        assert_eq!(
            visitor_2.frame(0.150, 1.0, 1).uv,
            frame_uv(1, 0, VISITOR_ROWS)
        );
        assert_eq!(
            visitor_2.frame(0.075, 1.0, 5).uv,
            frame_uv(1, 0, VISITOR_ROWS)
        );

        let bad_base = encode_png(10, 10, [0, 0, 0, 255]);
        assert!(Art::load_from(&ctx, &bad_base, &specs).is_none());

        let mut bad_rect_specs: [SeatSpec<'_>; SEAT_COUNT] = std::array::from_fn(|i| SeatSpec {
            name: "seat",
            draw_rect: [i as u32 * 20, 10, 16, 16],
            bytes: &sheet_2,
        });
        bad_rect_specs[0].draw_rect = [890, 0, 20, 20];
        assert!(Art::load_from(&ctx, &base_png, &bad_rect_specs).is_none());

        let bad_sheet = encode_png(80, 48, [0, 0, 0, 255]);
        let mut bad_sheet_specs: [SeatSpec<'_>; SEAT_COUNT] = std::array::from_fn(|i| SeatSpec {
            name: "seat",
            draw_rect: [i as u32 * 20, 10, 16, 16],
            bytes: &sheet_2,
        });
        bad_sheet_specs[0].bytes = &bad_sheet;
        assert!(Art::load_from(&ctx, &base_png, &bad_sheet_specs).is_none());
    }

    #[test]
    fn embedded_seat_order_and_draw_order_match_contract() {
        let names: Vec<&str> = SEATS.iter().map(|s| s.name).collect();
        assert_eq!(&names[..RESIDENT_COUNT], &RESIDENT_AGENTS);
        assert_eq!(&names[RESIDENT_COUNT..], &["acp1", "acp2", "acp3", "acp4"]);

        assert_eq!(DRAW_ORDER, [3, 0, 2, 6, 1, 5, 4, 9, 7, 10, 8]);
        let mut seen = [false; SEAT_COUNT];
        for idx in DRAW_ORDER {
            assert!(idx < SEAT_COUNT, "draw index out of range: {idx}");
            assert!(!seen[idx], "duplicate draw index: {idx}");
            seen[idx] = true;
        }
        assert!(seen.into_iter().all(|v| v));
    }

    #[test]
    fn embedded_assets_have_exact_dimensions_alpha_and_distinct_states() {
        let base = image::load_from_memory_with_format(BASE_BYTES, ImageFormat::Png)
            .expect("decode embedded office-base.png");
        assert_eq!([base.width(), base.height()], BASE_SIZE);

        for (index, seat) in SEATS.iter().enumerate() {
            assert!(
                rect_in_bounds(seat.draw_rect),
                "seat {} rect out of bounds: {:?}",
                seat.name,
                seat.draw_rect
            );
            let sheet = image::load_from_memory_with_format(seat.bytes, ImageFormat::Png)
                .unwrap_or_else(|err| panic!("decode sheet {}: {err}", seat.name));
            assert!(
                sheet.color().has_alpha(),
                "sheet {} lacks PNG alpha channel",
                seat.name
            );
            let rgba = sheet.to_rgba8();
            let [_, _, cell_w, cell_h] = seat.draw_rect;
            let rows = infer_sheet_rows(
                [rgba.width() as usize, rgba.height() as usize],
                seat.draw_rect,
            )
            .unwrap_or_else(|| {
                panic!(
                    "sheet {} dimensions {}x{} must equal cell {}x{} * 5x2 or 5x5",
                    seat.name,
                    rgba.width(),
                    rgba.height(),
                    cell_w,
                    cell_h
                )
            });

            let has_transparent = rgba.pixels().any(|p| p[3] == 0);
            let has_visible = rgba.pixels().any(|p| p[3] > 0);
            assert!(
                has_transparent && has_visible,
                "sheet {} alpha must include transparent and visible pixels",
                seat.name
            );

            let row_bytes = rgba.width() as usize * cell_h as usize * 4;
            let raw = rgba.as_raw();
            let expected = if index < super::super::RESIDENT_COUNT {
                5
            } else {
                2
            };
            assert_eq!(rows, expected, "wrong workload tiers for {}", seat.name);
            for (row, pixels) in raw.chunks_exact(row_bytes).enumerate() {
                assert!(
                    pixels.chunks_exact(4).any(|p| p[3] != 0),
                    "empty {} row {row}",
                    seat.name
                );
                assert!(
                    !raw[..row * row_bytes]
                        .chunks_exact(row_bytes)
                        .any(|earlier| earlier == pixels),
                    "repeat of an earlier pose in {} row {row}",
                    seat.name
                );
            }
        }
    }

    #[test]
    fn art_load_loads_all_embedded_sheets_with_matching_rects() {
        let ctx = Context::default();
        let art = Art::load(&ctx).expect("load embedded office art");
        let bounds = Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 720.0));
        let canvas = art.base_rect(bounds);
        assert_eq!(canvas, bounds);

        for (seat, loaded) in SEATS.iter().zip(art.sheets().iter()) {
            assert_eq!(
                loaded.rect(canvas),
                seat_rect(seat.draw_rect, canvas),
                "rect mismatch for {}",
                seat.name
            );
            assert_ne!(
                loaded.frame(0.0, 1.0, 1).uv,
                loaded.frame(0.0, 1.0, 0).uv,
                "work/rest UV mismatch for {}",
                seat.name
            );
        }
    }
}
