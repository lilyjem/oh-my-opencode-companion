use std::collections::BTreeMap;

use egui::{pos2, vec2, ColorImage, Context, Rect, TextureHandle, TextureId, TextureOptions};
use serde::Deserialize;

use crate::gifs::AnimationFrame;

use super::SEAT_COUNT;
pub(in crate::app) const DRAW_ORDER: [usize; SEAT_COUNT] = [3, 0, 2, 6, 1, 5, 4, 9, 7, 10, 8];

pub(in crate::app) const BASE_SIZE: [u32; 2] = [1500, 1200];
// Opaque office base benefits from hardware trilinear mipmaps during downscaling.
pub(in crate::app) const OFFICE_BASE_TEXTURE_OPTIONS: TextureOptions =
    TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));
// Transparent RGBA sprites use linear filtering without GL_SRGB8_ALPHA8 mipmaps
// so cutout edges never pick up white alpha halos.
pub(in crate::app) const OFFICE_SPRITE_TEXTURE_OPTIONS: TextureOptions = TextureOptions::LINEAR;
const SHEET_COLS: usize = 5;
const VISITOR_ROWS: usize = 2;
const RESIDENT_ROWS: usize = 5;
const PING_PONG: [usize; 8] = [0, 1, 2, 3, 4, 3, 2, 1];
const REPORT_VERSION: u32 = 1;
const REPORT_FPS: u32 = 12;
pub(in crate::app) const REPORT_FPS_F64: f64 = REPORT_FPS as f64;
pub(in crate::app) const SHELL_ROOMBA_FPS: f64 = 8.0;
pub(in crate::app) const SHELL_LEAD_SIP_FRAME_MS: f64 = 220.0;
const SHELL_META_BYTES: &[u8] = include_bytes!("../../../animations/office/shell/meta.json");
const SHELL_LEAD_SIP_BYTES: &[u8] = include_bytes!("../../../animations/office/shell/lead_sip.png");
const SHELL_ROOMBA_BYTES: &[u8] = include_bytes!("../../../animations/office/shell/roomba.png");
const SHELL_COFFEE_BYTES: &[u8] =
    include_bytes!("../../../animations/office/shell/prop_coffee.png");
const SHELL_PIZZA_BYTES: &[u8] = include_bytes!("../../../animations/office/shell/prop_pizza.png");
const SHELL_MOON_BYTES: &[u8] =
    include_bytes!("../../../animations/office/shell/overtime_moon.png");
const REPORT_SEAT_FRAMES: usize = 60;
const REPORT_LEAD_FRAMES: usize = 18;
const REPORT_META_BYTES: &[u8] = include_bytes!("../../../animations/office/report/frames.json");
#[cfg(test)]
pub(in crate::app) const REPORT_PAGES: &[(&str, &[u8])] = &[
    (
        "page_000.png",
        include_bytes!("../../../animations/office/report/page_000.png"),
    ),
    (
        "page_001.png",
        include_bytes!("../../../animations/office/report/page_001.png"),
    ),
    (
        "page_002.png",
        include_bytes!("../../../animations/office/report/page_002.png"),
    ),
];
#[cfg(not(test))]
const REPORT_PAGES: &[(&str, &[u8])] = &[
    (
        "page_000.png",
        include_bytes!("../../../animations/office/report/page_000.png"),
    ),
    (
        "page_001.png",
        include_bytes!("../../../animations/office/report/page_001.png"),
    ),
    (
        "page_002.png",
        include_bytes!("../../../animations/office/report/page_002.png"),
    ),
];

const BASE_BYTES: &[u8] = include_bytes!("../../../animations/office/office-base.png");
const SEATS: [SeatSpec<'static>; SEAT_COUNT] = [
    SeatSpec {
        name: "orchestrator",
        draw_rect: [876, 242, 207, 265],
        bytes: include_bytes!("../../../animations/office/sheets/role_orchestrator.png"),
    },
    SeatSpec {
        name: "observer",
        draw_rect: [520, 460, 151, 127],
        bytes: include_bytes!("../../../animations/office/sheets/role_observer.png"),
    },
    SeatSpec {
        name: "council",
        draw_rect: [604, 383, 152, 134],
        bytes: include_bytes!("../../../animations/office/sheets/role_council.png"),
    },
    SeatSpec {
        name: "oracle",
        draw_rect: [688, 312, 152, 135],
        bytes: include_bytes!("../../../animations/office/sheets/role_oracle.png"),
    },
    SeatSpec {
        name: "designer",
        draw_rect: [849, 585, 149, 125],
        bytes: include_bytes!("../../../animations/office/sheets/role_designer.png"),
    },
    SeatSpec {
        name: "explorer",
        draw_rect: [931, 510, 155, 131],
        bytes: include_bytes!("../../../animations/office/sheets/role_explorer.png"),
    },
    SeatSpec {
        name: "fixer",
        draw_rect: [1015, 454, 150, 117],
        bytes: include_bytes!("../../../animations/office/sheets/role_fixer.png"),
    },
    SeatSpec {
        name: "acp1",
        draw_rect: [325, 657, 130, 161],
        bytes: include_bytes!("../../../animations/office/sheets/visitor_acp1.png"),
    },
    SeatSpec {
        name: "acp2",
        draw_rect: [602, 762, 130, 160],
        bytes: include_bytes!("../../../animations/office/sheets/visitor_acp2.png"),
    },
    SeatSpec {
        name: "acp3",
        draw_rect: [404, 590, 133, 162],
        bytes: include_bytes!("../../../animations/office/sheets/visitor_acp3.png"),
    },
    SeatSpec {
        name: "acp4",
        draw_rect: [682, 696, 126, 160],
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

#[derive(Deserialize)]
struct RawReportAtlas {
    version: u32,
    canvas: [u32; 2],
    fps: u32,
    lead_seat: usize,
    pages: Vec<String>,
    seats: BTreeMap<String, Vec<RawReportFrame>>,
    lead: Vec<RawReportFrame>,
}

#[derive(Deserialize, Clone, Copy)]
struct RawReportFrame {
    page: usize,
    src: [u32; 4],
    dst: [u32; 4],
    depth: usize,
}

struct ReportPage {
    texture: TextureHandle,
    size: [usize; 2],
}

struct DecodedReportArt {
    fps: u32,
    pages: Vec<(&'static str, ColorImage)>,
    seats: [Vec<RawReportFrame>; SEAT_COUNT - 1],
    lead: Vec<RawReportFrame>,
}

struct ReportArt {
    fps: u32,
    pages: Vec<ReportPage>,
    seats: [Vec<RawReportFrame>; SEAT_COUNT - 1],
    lead: Vec<RawReportFrame>,
}

fn decode_report_art(
    meta_bytes: &[u8],
    pages: &[(&'static str, &[u8])],
) -> Option<DecodedReportArt> {
    let mut meta: RawReportAtlas = serde_json::from_slice(meta_bytes)
        .map_err(|err| crate::log::debug(format!("office report meta parse failed err={err}")))
        .ok()?;
    if meta.version != REPORT_VERSION
        || meta.canvas != BASE_SIZE
        || meta.fps != REPORT_FPS
        || meta.lead_seat != 0
    {
        crate::log::debug(format!(
            "office report meta header invalid version={} canvas={:?} fps={} lead_seat={}",
            meta.version, meta.canvas, meta.fps, meta.lead_seat
        ));
        return None;
    }
    if meta.pages.is_empty() || meta.pages.len() != pages.len() {
        crate::log::debug(format!(
            "office report page count mismatch meta={} embedded={}",
            meta.pages.len(),
            pages.len()
        ));
        return None;
    }

    let mut decoded_pages = Vec::with_capacity(pages.len());
    let mut page_sizes = Vec::with_capacity(pages.len());
    for (meta_name, &(expected_name, bytes)) in meta.pages.iter().zip(pages.iter()) {
        if meta_name != expected_name {
            crate::log::debug(format!(
                "office report page name mismatch meta={meta_name:?} expected={expected_name:?}"
            ));
            return None;
        }
        let image = decode_png(bytes)
            .map_err(|err| {
                crate::log::debug(format!(
                    "office report page decode failed name={expected_name} err={err}"
                ))
            })
            .ok()?;
        if image.size[0] == 0 || image.size[1] == 0 {
            crate::log::debug(format!(
                "office report page empty name={expected_name} size={:?}",
                image.size
            ));
            return None;
        }
        page_sizes.push(image.size);
        decoded_pages.push((expected_name, image));
    }

    if meta.seats.len() != SEAT_COUNT - 1 {
        crate::log::debug(format!(
            "office report seat count invalid count={}",
            meta.seats.len()
        ));
        return None;
    }
    let mut seats = Vec::with_capacity(SEAT_COUNT - 1);
    for seat in 1..SEAT_COUNT {
        let Some(frames) = meta.seats.remove(&seat.to_string()) else {
            crate::log::debug(format!("office report missing seat key={seat}"));
            return None;
        };
        if frames.len() != REPORT_SEAT_FRAMES {
            crate::log::debug(format!(
                "office report frame count invalid seat={seat} count={}",
                frames.len()
            ));
            return None;
        }
        for (idx, frame) in frames.iter().enumerate() {
            if !report_frame_valid(*frame, &page_sizes) {
                crate::log::debug(format!(
                    "office report frame invalid seat={seat} idx={idx} frame={{page:{} src:{:?} dst:{:?} depth:{}}}",
                    frame.page, frame.src, frame.dst, frame.depth
                ));
                return None;
            }
        }
        seats.push(frames);
    }
    if meta.lead.len() != REPORT_LEAD_FRAMES {
        crate::log::debug(format!(
            "office report lead frame count invalid count={}",
            meta.lead.len()
        ));
        return None;
    }
    for (idx, frame) in meta.lead.iter().enumerate() {
        if !report_frame_valid(*frame, &page_sizes) {
            crate::log::debug(format!(
                "office report lead frame invalid idx={idx} frame={{page:{} src:{:?} dst:{:?} depth:{}}}",
                frame.page, frame.src, frame.dst, frame.depth
            ));
            return None;
        }
    }

    Some(DecodedReportArt {
        fps: meta.fps,
        pages: decoded_pages,
        seats: seats.try_into().ok()?,
        lead: meta.lead,
    })
}

impl ReportArt {
    fn upload(ctx: &Context, decoded: DecodedReportArt) -> Self {
        let uploaded_pages = decoded
            .pages
            .into_iter()
            .map(|(name, image)| {
                let size = image.size;
                ReportPage {
                    texture: ctx.load_texture(
                        format!("office-report-{name}"),
                        image,
                        OFFICE_SPRITE_TEXTURE_OPTIONS,
                    ),
                    size,
                }
            })
            .collect();

        Self {
            fps: decoded.fps,
            pages: uploaded_pages,
            seats: decoded.seats,
            lead: decoded.lead,
        }
    }

    #[cfg(test)]
    fn load_from(
        ctx: &Context,
        meta_bytes: &[u8],
        pages: &[(&'static str, &[u8])],
    ) -> Option<Self> {
        let decoded = decode_report_art(meta_bytes, pages)?;
        Some(Self::upload(ctx, decoded))
    }

    fn frame_index(&self, elapsed: f64) -> Option<usize> {
        if !elapsed.is_finite() || elapsed < 0.0 {
            return None;
        }
        Some((elapsed * self.fps as f64).floor() as usize)
    }

    fn frame_at(
        &self,
        seat: usize,
        idx: usize,
        canvas: Rect,
    ) -> Option<(AnimationFrame, Rect, usize)> {
        let entry = if seat == 0 {
            self.lead.get(idx)?
        } else {
            self.seats.get(seat - 1)?.get(idx)?
        };
        let page = self.pages.get(entry.page)?;
        let [sx, sy, sw, sh] = entry.src;
        let [pw, ph] = page.size;
        let uv = Rect::from_min_max(
            pos2(sx as f32 / pw as f32, sy as f32 / ph as f32),
            pos2((sx + sw) as f32 / pw as f32, (sy + sh) as f32 / ph as f32),
        );
        Some((
            AnimationFrame {
                texture_id: page.texture.id(),
                uv,
            },
            seat_rect(entry.dst, canvas),
            entry.depth,
        ))
    }

    #[cfg(test)]
    fn frame(
        &self,
        seat: usize,
        elapsed: f64,
        canvas: Rect,
    ) -> Option<(AnimationFrame, Rect, usize)> {
        self.frame_at(seat, self.frame_index(elapsed)?, canvas)
    }
}

fn report_frame_valid(frame: RawReportFrame, page_sizes: &[[usize; 2]]) -> bool {
    let Some(&[pw, ph]) = page_sizes.get(frame.page) else {
        return false;
    };
    let [sx, sy, sw, sh] = frame.src;
    sw > 0
        && sh > 0
        && (sx as usize)
            .checked_add(sw as usize)
            .is_some_and(|end| end <= pw)
        && (sy as usize)
            .checked_add(sh as usize)
            .is_some_and(|end| end <= ph)
        && rect_in_bounds(frame.dst)
        && frame.depth <= SEAT_COUNT
}

#[derive(Deserialize)]
struct RawShellMeta {
    version: u32,
    canvas: [u32; 2],
    roomba_fps: f64,
    lead_sip_frame_ms: f64,
    lead_sip: RawShellStrip,
    roomba: RawShellRoomba,
    props: RawShellProps,
}

#[derive(Deserialize)]
struct RawShellStrip {
    file: String,
    dst: [u32; 4],
    cols: usize,
}

#[derive(Deserialize)]
struct RawShellRoomba {
    file: String,
    frames: Vec<RawShellRoombaFrame>,
}

#[derive(Deserialize, Clone, Copy)]
struct RawShellRoombaFrame {
    src: [u32; 4],
    dst: [u32; 4],
    depth: usize,
}

#[derive(Deserialize)]
struct RawShellProps {
    coffee: RawShellCoffee,
    pizza: RawShellProp,
    moon: RawShellProp,
    sconces: Vec<[f32; 2]>,
}

#[derive(Deserialize)]
struct RawShellCoffee {
    file: String,
    dst: [u32; 4],
    steam_anchor: [f32; 2],
}

#[derive(Deserialize)]
struct RawShellProp {
    file: String,
    dst: [u32; 4],
}

struct ShellStrip {
    texture: TextureHandle,
    dst: [u32; 4],
    cols: usize,
}

impl ShellStrip {
    fn frame(
        &self,
        time_seconds: f64,
        speed: f32,
        frame_ms: f64,
        canvas: Rect,
    ) -> (AnimationFrame, Rect) {
        let col = if !time_seconds.is_finite() || time_seconds <= 0.0 || self.cols <= 1 {
            0
        } else {
            let speed = f64::from(crate::gifs::normalized_speed(speed));
            let tick = (time_seconds * 1000.0 * speed / frame_ms.max(1.0)).floor() as usize;
            let cycle = (self.cols - 1) * 2;
            let pos = tick % cycle;
            if pos < self.cols {
                pos
            } else {
                cycle - pos
            }
        };
        let w = 1.0 / self.cols as f32;
        let uv = Rect::from_min_max(pos2(col as f32 * w, 0.0), pos2((col + 1) as f32 * w, 1.0));
        (
            AnimationFrame {
                texture_id: self.texture.id(),
                uv,
            },
            seat_rect(self.dst, canvas),
        )
    }
}

struct ShellProp {
    texture: TextureHandle,
    dst: [u32; 4],
}

struct ShellArt {
    roomba_fps: f64,
    lead_sip_frame_ms: f64,
    lead_sip: ShellStrip,
    roomba_tex: TextureHandle,
    roomba_size: [usize; 2],
    roomba_frames: Vec<RawShellRoombaFrame>,
    coffee: ShellProp,
    steam_anchor: [f32; 2],
    pizza: ShellProp,
    moon: ShellProp,
    sconces: Vec<[f32; 2]>,
    sconce_glow: TextureHandle,
}

fn build_sconce_glow_texture(ctx: &Context) -> TextureHandle {
    let size = 64usize;
    let mut raw = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        let ny = (y as f32 + 0.5) / size as f32 * 2.0 - 1.0;
        for x in 0..size {
            let nx = (x as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let r = (nx * nx + ny * ny).sqrt();
            let falloff = (1.0 - r).max(0.0).powf(2.6);
            let a = (falloff * 78.0).round().clamp(0.0, 255.0) as u8;
            raw.extend_from_slice(&[255, 214, 132, a]);
        }
    }
    let premul = premultiply_srgb(&raw);
    let image = ColorImage::from_rgba_premultiplied([size, size], &premul);
    ctx.load_texture(
        "office-shell-sconce-glow",
        image,
        OFFICE_SPRITE_TEXTURE_OPTIONS,
    )
}

impl ShellArt {
    fn load_from(
        ctx: &Context,
        meta_bytes: &[u8],
        lead_bytes: &[u8],
        roomba_bytes: &[u8],
        coffee_bytes: &[u8],
        pizza_bytes: &[u8],
        moon_bytes: &[u8],
    ) -> Option<Self> {
        let meta: RawShellMeta = serde_json::from_slice(meta_bytes)
            .map_err(|err| crate::log::debug(format!("shell meta parse failed err={err}")))
            .ok()?;
        if meta.version != 1
            || meta.canvas != BASE_SIZE
            || !meta.roomba_fps.is_finite()
            || meta.roomba_fps <= 0.0
            || !meta.lead_sip_frame_ms.is_finite()
            || meta.lead_sip_frame_ms <= 0.0
            || meta.lead_sip.cols == 0
            || !rect_in_bounds(meta.lead_sip.dst)
            || meta.roomba.frames.is_empty()
            || !rect_in_bounds(meta.props.coffee.dst)
            || !rect_in_bounds(meta.props.pizza.dst)
            || !rect_in_bounds(meta.props.moon.dst)
        {
            crate::log::debug("shell meta validation failed");
            return None;
        }
        let _ = (
            &meta.lead_sip.file,
            &meta.roomba.file,
            &meta.props.coffee.file,
            &meta.props.pizza.file,
            &meta.props.moon.file,
        );

        let load_strip = |name: &str, bytes: &[u8], spec: &RawShellStrip| -> Option<ShellStrip> {
            if spec.cols == 0 || !rect_in_bounds(spec.dst) {
                return None;
            }
            let image = decode_png(bytes).ok()?;
            let expected_w = (spec.dst[2] as usize).checked_mul(spec.cols)?;
            if image.size != [expected_w, spec.dst[3] as usize] {
                crate::log::debug(format!(
                    "shell strip size mismatch name={name} got={:?} expected=[{expected_w}, {}]",
                    image.size, spec.dst[3]
                ));
                return None;
            }
            Some(ShellStrip {
                texture: ctx.load_texture(name, image, OFFICE_SPRITE_TEXTURE_OPTIONS),
                dst: spec.dst,
                cols: spec.cols,
            })
        };

        let lead_sip = load_strip("office-shell-lead-sip", lead_bytes, &meta.lead_sip)?;

        let roomba_image = decode_png(roomba_bytes).ok()?;
        let roomba_size = roomba_image.size;
        for frame in &meta.roomba.frames {
            let [sx, sy, sw, sh] = frame.src;
            let ok = sw > 0
                && sh > 0
                && (sx as usize)
                    .checked_add(sw as usize)
                    .is_some_and(|e| e <= roomba_size[0])
                && (sy as usize)
                    .checked_add(sh as usize)
                    .is_some_and(|e| e <= roomba_size[1])
                && rect_in_bounds(frame.dst)
                && frame.depth <= SEAT_COUNT;
            if !ok {
                crate::log::debug("shell roomba frame invalid");
                return None;
            }
        }
        let roomba_tex = ctx.load_texture(
            "office-shell-roomba",
            roomba_image,
            OFFICE_SPRITE_TEXTURE_OPTIONS,
        );

        let load_prop = |name: &str, bytes: &[u8], dst: [u32; 4]| -> Option<ShellProp> {
            let image = decode_png(bytes).ok()?;
            if image.size != [dst[2] as usize, dst[3] as usize] {
                return None;
            }
            Some(ShellProp {
                texture: ctx.load_texture(name, image, OFFICE_SPRITE_TEXTURE_OPTIONS),
                dst,
            })
        };
        let coffee = load_prop("office-shell-coffee", coffee_bytes, meta.props.coffee.dst)?;
        let pizza = load_prop("office-shell-pizza", pizza_bytes, meta.props.pizza.dst)?;
        let moon = load_prop("office-shell-moon", moon_bytes, meta.props.moon.dst)?;
        let sconce_glow = build_sconce_glow_texture(ctx);

        Some(Self {
            roomba_fps: meta.roomba_fps,
            lead_sip_frame_ms: meta.lead_sip_frame_ms,
            lead_sip,
            roomba_tex,
            roomba_size,
            roomba_frames: meta.roomba.frames,
            coffee,
            steam_anchor: meta.props.coffee.steam_anchor,
            pizza,
            moon,
            sconces: meta.props.sconces,
            sconce_glow,
        })
    }

    fn roomba_frame(
        &self,
        time_seconds: f64,
        speed: f32,
        canvas: Rect,
    ) -> Option<(AnimationFrame, Rect, usize)> {
        if self.roomba_frames.is_empty() {
            return None;
        }
        let idx = if !time_seconds.is_finite() || time_seconds <= 0.0 {
            0
        } else {
            let speed = f64::from(crate::gifs::normalized_speed(speed));
            (time_seconds * self.roomba_fps * speed).floor() as usize % self.roomba_frames.len()
        };
        let entry = self.roomba_frames[idx];
        let [sx, sy, sw, sh] = entry.src;
        let [pw, ph] = self.roomba_size;
        let uv = Rect::from_min_max(
            pos2(sx as f32 / pw as f32, sy as f32 / ph as f32),
            pos2((sx + sw) as f32 / pw as f32, (sy + sh) as f32 / ph as f32),
        );
        Some((
            AnimationFrame {
                texture_id: self.roomba_tex.id(),
                uv,
            },
            seat_rect(entry.dst, canvas),
            entry.depth,
        ))
    }
}

pub(in crate::app) struct Art {
    base: TextureHandle,
    sheets: [SeatArt; SEAT_COUNT],
    reports: Option<ReportArt>,
    pending_reports: Option<std::sync::mpsc::Receiver<Option<DecodedReportArt>>>,
    shell: Option<ShellArt>,
}

impl Art {
    pub(in crate::app) fn load_fast(ctx: &Context) -> Option<Self> {
        let started = std::time::Instant::now();
        let mut art = Self::load_base(ctx, BASE_BYTES, &SEATS, None)?;
        art.shell = ShellArt::load_from(
            ctx,
            SHELL_META_BYTES,
            SHELL_LEAD_SIP_BYTES,
            SHELL_ROOMBA_BYTES,
            SHELL_COFFEE_BYTES,
            SHELL_PIZZA_BYTES,
            SHELL_MOON_BYTES,
        );
        let (tx, rx) = std::sync::mpsc::channel();
        let wake_ctx = ctx.clone();
        std::thread::spawn(move || {
            let t = std::time::Instant::now();
            let decoded = decode_report_art(REPORT_META_BYTES, REPORT_PAGES);
            crate::log::debug(format!(
                "office report atlas background decode ok={} elapsed_ms={}",
                decoded.is_some(),
                t.elapsed().as_millis()
            ));
            let _ = tx.send(decoded);
            wake_ctx.request_repaint();
        });
        art.pending_reports = Some(rx);
        crate::log::debug(format!(
            "office art fast load elapsed_ms={} shell={}",
            started.elapsed().as_millis(),
            art.shell.is_some()
        ));
        Some(art)
    }

    pub(in crate::app) fn poll_background_reports(&mut self, ctx: &Context) -> bool {
        let Some(rx) = self.pending_reports.as_ref() else {
            return false;
        };
        match rx.try_recv() {
            Ok(Some(decoded)) => {
                self.pending_reports = None;
                self.reports = Some(ReportArt::upload(ctx, decoded));
                true
            }
            Ok(None) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.pending_reports = None;
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => false,
        }
    }

    #[cfg(test)]
    pub(in crate::app) fn load(ctx: &Context) -> Option<Self> {
        let mut art =
            Self::load_from_with_reports(ctx, BASE_BYTES, &SEATS, REPORT_META_BYTES, REPORT_PAGES)?;
        art.shell = ShellArt::load_from(
            ctx,
            SHELL_META_BYTES,
            SHELL_LEAD_SIP_BYTES,
            SHELL_ROOMBA_BYTES,
            SHELL_COFFEE_BYTES,
            SHELL_PIZZA_BYTES,
            SHELL_MOON_BYTES,
        );
        Some(art)
    }

    #[cfg(test)]
    fn load_from(
        ctx: &Context,
        base_bytes: &[u8],
        seats: &[SeatSpec<'_>; SEAT_COUNT],
    ) -> Option<Self> {
        Self::load_base(ctx, base_bytes, seats, None)
    }

    #[cfg(test)]
    fn load_from_with_reports(
        ctx: &Context,
        base_bytes: &[u8],
        seats: &[SeatSpec<'_>; SEAT_COUNT],
        report_meta: &[u8],
        report_pages: &[(&'static str, &[u8])],
    ) -> Option<Self> {
        let reports = ReportArt::load_from(ctx, report_meta, report_pages);
        Self::load_base(ctx, base_bytes, seats, reports)
    }

    fn load_base(
        ctx: &Context,
        base_bytes: &[u8],
        seats: &[SeatSpec<'_>; SEAT_COUNT],
        reports: Option<ReportArt>,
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

        let base = ctx.load_texture("office-base", base_image, OFFICE_BASE_TEXTURE_OPTIONS);
        let sheets: [SeatArt; SEAT_COUNT] = decoded
            .into_iter()
            .map(|(name, draw_rect, rows, image)| SeatArt {
                texture: ctx.load_texture(
                    format!("office-sheet-{name}"),
                    image,
                    OFFICE_SPRITE_TEXTURE_OPTIONS,
                ),
                draw_rect,
                rows,
            })
            .collect::<Vec<_>>()
            .try_into()
            .ok()?;

        Some(Self {
            base,
            sheets,
            reports,
            pending_reports: None,
            shell: None,
        })
    }

    #[cfg(test)]
    pub(in crate::app) fn has_shell_art(&self) -> bool {
        self.shell.is_some()
    }

    pub(in crate::app) fn shell_lead_sip_frame(
        &self,
        time_seconds: f64,
        speed: f32,
        canvas: Rect,
    ) -> Option<(AnimationFrame, Rect)> {
        let shell = self.shell.as_ref()?;
        Some(
            shell
                .lead_sip
                .frame(time_seconds, speed, shell.lead_sip_frame_ms, canvas),
        )
    }

    pub(in crate::app) fn shell_sconce_glow(&self) -> Option<TextureId> {
        Some(self.shell.as_ref()?.sconce_glow.id())
    }

    pub(in crate::app) fn shell_roomba_frame(
        &self,
        time_seconds: f64,
        speed: f32,
        canvas: Rect,
    ) -> Option<(AnimationFrame, Rect, usize)> {
        self.shell
            .as_ref()?
            .roomba_frame(time_seconds, speed, canvas)
    }

    pub(in crate::app) fn shell_coffee_prop(
        &self,
        canvas: Rect,
    ) -> Option<(TextureId, Rect, egui::Pos2)> {
        let shell = self.shell.as_ref()?;
        let sx = canvas.width() / BASE_SIZE[0] as f32;
        let sy = canvas.height() / BASE_SIZE[1] as f32;
        let steam = pos2(
            canvas.min.x + shell.steam_anchor[0] * sx,
            canvas.min.y + shell.steam_anchor[1] * sy,
        );
        Some((
            shell.coffee.texture.id(),
            seat_rect(shell.coffee.dst, canvas),
            steam,
        ))
    }

    pub(in crate::app) fn shell_pizza_prop(&self, canvas: Rect) -> Option<(TextureId, Rect)> {
        let shell = self.shell.as_ref()?;
        Some((shell.pizza.texture.id(), seat_rect(shell.pizza.dst, canvas)))
    }

    pub(in crate::app) fn shell_moon_prop(&self, canvas: Rect) -> Option<(TextureId, Rect)> {
        let shell = self.shell.as_ref()?;
        Some((shell.moon.texture.id(), seat_rect(shell.moon.dst, canvas)))
    }

    pub(in crate::app) fn shell_sconces(&self, canvas: Rect) -> Vec<egui::Pos2> {
        let Some(shell) = self.shell.as_ref() else {
            return Vec::new();
        };
        let sx = canvas.width() / BASE_SIZE[0] as f32;
        let sy = canvas.height() / BASE_SIZE[1] as f32;
        shell
            .sconces
            .iter()
            .map(|p| pos2(canvas.min.x + p[0] * sx, canvas.min.y + p[1] * sy))
            .collect()
    }

    pub(in crate::app) fn has_reports(&self) -> bool {
        self.reports.is_some()
    }

    pub(in crate::app) fn report_frame_index(&self, elapsed: f64) -> Option<usize> {
        self.reports.as_ref()?.frame_index(elapsed)
    }

    pub(in crate::app) fn report_frame_at(
        &self,
        seat: usize,
        frame_index: usize,
        canvas: Rect,
    ) -> Option<(AnimationFrame, Rect, usize)> {
        self.reports.as_ref()?.frame_at(seat, frame_index, canvas)
    }

    #[cfg(test)]
    pub(in crate::app) fn report_frame(
        &self,
        seat: usize,
        elapsed: f64,
        canvas: Rect,
    ) -> Option<(AnimationFrame, Rect, usize)> {
        self.reports.as_ref()?.frame(seat, elapsed, canvas)
    }

    #[cfg(test)]
    pub(in crate::app) fn test_with_report_depth(ctx: &Context, depth: usize) -> Self {
        let (base_png, sheet_2) = tests::synthetic_office_assets();
        let specs = tests::synthetic_seat_specs(&sheet_2);
        let page_png = tests::encode_png(100, 60, [255, 0, 0, 128]);
        let meta = serde_json::to_vec(&tests::valid_synthetic_report_meta(100, 60, depth)).unwrap();
        let pages = [("page_000.png", page_png.as_slice())];
        Self::load_from_with_reports(ctx, &base_png, &specs, &meta, &pages).unwrap()
    }

    #[cfg(test)]
    pub(in crate::app) fn test_without_reports(ctx: &Context) -> Self {
        let (base_png, sheet_2) = tests::synthetic_office_assets();
        let specs = tests::synthetic_seat_specs(&sheet_2);
        Self::load_from(ctx, &base_png, &specs).unwrap()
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

pub(in crate::app) fn frame_ms(task_count: usize) -> f64 {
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

fn premultiply_srgb(rgba: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(rgba.len());
    for &px in rgba.as_chunks::<4>().0 {
        let a = u16::from(px[3]);
        if a == 0 {
            out.extend_from_slice(&[0, 0, 0, 0]);
        } else if a == 255 {
            out.extend_from_slice(&px);
        } else {
            out.push(((u16::from(px[0]) * a + 127) / 255) as u8);
            out.push(((u16::from(px[1]) * a + 127) / 255) as u8);
            out.push(((u16::from(px[2]) * a + 127) / 255) as u8);
            out.push(px[3]);
        }
    }
    out
}

fn decode_png(bytes: &[u8]) -> Result<ColorImage, image::ImageError> {
    let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)?.to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    // egui_glow 0.29 blends with ONE, ONE_MINUS_SRC_ALPHA in gamma space (FRAMEBUFFER_SRGB disabled).
    // Premultiplying in gamma space avoids the bright white fringes caused by
    // ColorImage::from_rgba_unmultiplied's linear-space premultiplication on anti-aliased sprites.
    let premul = premultiply_srgb(image.as_raw());
    Ok(ColorImage::from_rgba_premultiplied(size, &premul))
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

    pub(super) fn encode_png(width: u32, height: u32, rgba: [u8; 4]) -> Vec<u8> {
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
        let exact = Rect::from_min_size(pos2(10.0, 20.0), vec2(750.0, 600.0));
        assert_eq!(fit_canvas(exact), exact);

        let wide = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 400.0));
        let fitted_wide = fit_canvas(wide);
        assert_eq!(fitted_wide.size(), vec2(500.0, 400.0));
        assert_eq!(fitted_wide.center(), wide.center());

        let tall = Rect::from_min_size(pos2(0.0, 0.0), vec2(500.0, 800.0));
        let fitted_tall = fit_canvas(tall);
        assert_eq!(fitted_tall.size(), vec2(500.0, 400.0));
        assert_eq!(fitted_tall.center(), tall.center());

        let half = Rect::from_min_size(pos2(10.0, 20.0), vec2(750.0, 600.0));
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
        assert!(!rect_in_bounds([BASE_SIZE[0] - 10, 0, 20, 20]));
        assert!(!rect_in_bounds([0, BASE_SIZE[1] - 20, 80, 40]));
        assert!(!rect_in_bounds([u32::MAX, 0, 1, 1]));
    }

    #[test]
    fn decode_png_preserves_rgba_and_rejects_jpeg() {
        let png = encode_png(2, 2, [12, 34, 56, 78]);
        let image = decode_png(&png).expect("decode valid png");
        assert_eq!(image.size, [2, 2]);
        assert_eq!(
            image.pixels[0],
            Color32::from_rgba_premultiplied(4, 10, 17, 78)
        );

        let edge_png = encode_png(1, 1, [186, 141, 120, 24]);
        let edge_image = decode_png(&edge_png).expect("decode edge png");
        assert_eq!(
            edge_image.pixels[0],
            Color32::from_rgba_premultiplied(18, 13, 11, 24)
        );

        let opaque_png = encode_png(1, 1, [12, 34, 56, 255]);
        assert_eq!(
            decode_png(&opaque_png).unwrap().pixels[0],
            Color32::from_rgba_premultiplied(12, 34, 56, 255)
        );

        let transparent_png = encode_png(1, 1, [99, 88, 77, 0]);
        assert_eq!(
            decode_png(&transparent_png).unwrap().pixels[0],
            Color32::from_rgba_premultiplied(0, 0, 0, 0)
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
        let canvas = art.base_rect(Rect::from_min_size(pos2(0.0, 0.0), vec2(750.0, 600.0)));
        assert_eq!(canvas.size(), vec2(750.0, 600.0));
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
        bad_rect_specs[0].draw_rect = [BASE_SIZE[0] - 10, 0, 20, 20];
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
                    pixels.as_chunks::<4>().0.iter().any(|p| p[3] != 0),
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
        let bounds = Rect::from_min_size(
            pos2(0.0, 0.0),
            vec2(BASE_SIZE[0] as f32, BASE_SIZE[1] as f32),
        );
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

    pub(super) fn valid_synthetic_report_meta(
        page_w: u32,
        page_h: u32,
        depth: usize,
    ) -> serde_json::Value {
        let mut seats = serde_json::Map::new();
        for seat in 1..SEAT_COUNT {
            let frames: Vec<serde_json::Value> = (0..60)
                .map(|i| {
                    serde_json::json!({
                        "page": 0,
                        "src": [(i % 10) * 10, 0, 10, 20],
                        "dst": [seat * 20, 10, 10, 20],
                        "depth": depth,
                    })
                })
                .collect();
            seats.insert(seat.to_string(), serde_json::Value::Array(frames));
        }
        let lead: Vec<serde_json::Value> = (0..18)
            .map(|i| {
                serde_json::json!({
                    "page": 0,
                    "src": [(i % 5) * 20, 20, 20, 40],
                    "dst": [500, 150, 20, 40],
                    "depth": 1,
                })
            })
            .collect();
        assert!(page_w >= 100 && page_h >= 60);
        serde_json::json!({
            "version": 1,
            "canvas": BASE_SIZE,
            "fps": 12,
            "lead_seat": 0,
            "pages": ["page_000.png"],
            "seats": seats,
            "lead": lead,
        })
    }

    pub(super) fn synthetic_office_assets() -> (Vec<u8>, Vec<u8>) {
        (
            encode_png(10, 8, [5, 10, 15, 255]),
            encode_png(80, 32, [200, 100, 50, 128]),
        )
    }

    pub(super) fn synthetic_seat_specs(sheet_2: &[u8]) -> [SeatSpec<'_>; SEAT_COUNT] {
        std::array::from_fn(|i| SeatSpec {
            name: "seat",
            draw_rect: [i as u32 * 20, 10, 16, 16],
            bytes: sheet_2,
        })
    }

    #[test]
    fn office_report_embedded_atlas_loads_all_seats_lead_and_validates_linear() {
        let ctx = Context::default();
        let art = Art::load(&ctx).expect("load embedded office art");
        assert!(art.has_reports());

        for &(name, bytes) in super::REPORT_PAGES {
            let page_image = image::load_from_memory_with_format(bytes, ImageFormat::Png)
                .unwrap_or_else(|err| panic!("decode embedded report page {name}: {err}"));
            assert!(
                page_image.color().has_alpha(),
                "report page {name} lacks alpha"
            );
            let rgba = page_image.to_rgba8();
            assert!(
                rgba.pixels().any(|p| p[3] == 0),
                "report page {name} lacks transparent pixels"
            );
            assert!(
                rgba.pixels().any(|p| p[3] > 0),
                "report page {name} lacks visible pixels"
            );
        }

        // Verify texture upload used LINEAR filtering for report page textures.
        let full = Rect::from_min_size(
            pos2(0.0, 0.0),
            vec2(BASE_SIZE[0] as f32, BASE_SIZE[1] as f32),
        );
        let mut page_tex_ids = std::collections::HashSet::new();
        for seat in 1..SEAT_COUNT {
            for frame_idx in 0..60 {
                if let Some((frame, _, _)) = art.report_frame_at(seat, frame_idx, full) {
                    page_tex_ids.insert(frame.texture_id);
                }
            }
        }
        assert_eq!(page_tex_ids.len(), super::REPORT_PAGES.len());
        let mut saw_report_pages = 0usize;
        let output = ctx.run(egui::RawInput::default(), |_ctx| {});
        for (id, delta) in &output.textures_delta.set {
            if page_tex_ids.contains(id) {
                assert_eq!(delta.options, super::OFFICE_SPRITE_TEXTURE_OPTIONS);
                assert_eq!(delta.options.mipmap_mode, None);
                saw_report_pages += 1;
            }
        }
        assert_eq!(
            saw_report_pages,
            super::REPORT_PAGES.len(),
            "expected LINEAR texture delta for every embedded report page"
        );

        let canvas = Rect::from_min_size(pos2(10.0, 20.0), vec2(450.0, 360.0));
        for seat in 1..SEAT_COUNT {
            for frame_idx in 0..60 {
                let elapsed = (frame_idx as f64 + 0.25) / 12.0;
                let (frame, rect, depth) = art
                    .report_frame(seat, elapsed, canvas)
                    .unwrap_or_else(|| panic!("missing frame seat={seat} idx={frame_idx}"));
                assert!(depth <= SEAT_COUNT);
                assert!(rect.width() > 0.0 && rect.height() > 0.0);
                assert!(canvas.contains_rect(rect.shrink(-0.01)));
                assert!(frame.uv.min.x >= 0.0 && frame.uv.max.x <= 1.0);
                assert!(frame.uv.min.y >= 0.0 && frame.uv.max.y <= 1.0);
                assert!(frame.uv.width() > 0.0 && frame.uv.height() > 0.0);
            }
            assert!(art.report_frame(seat, 5.0, canvas).is_none());
            assert!(art.report_frame(seat, -0.01, canvas).is_none());
            assert!(art.report_frame(seat, f64::NAN, canvas).is_none());
        }
        for frame_idx in 0..18 {
            let elapsed = (frame_idx as f64 + 0.25) / 12.0;
            let (frame, rect, depth) = art
                .report_frame(0, elapsed, canvas)
                .unwrap_or_else(|| panic!("missing lead frame idx={frame_idx}"));
            assert!(depth <= SEAT_COUNT);
            assert!(canvas.contains_rect(rect.shrink(-0.01)));
            assert!(frame.uv.width() > 0.0 && frame.uv.height() > 0.0);
        }
        assert!(art.report_frame(0, 1.5, canvas).is_none());
        assert!(art.report_frame(0, -0.01, canvas).is_none());
        assert!(art.report_frame(SEAT_COUNT, 0.0, canvas).is_none());
    }

    #[test]
    fn office_report_load_rejects_invalid_metadata_and_keeps_office_art() {
        let ctx = Context::default();
        let (base_png, sheet_2) = synthetic_office_assets();
        let specs = synthetic_seat_specs(&sheet_2);
        let page_png = encode_png(100, 60, [255, 0, 0, 128]);
        let pages = [("page_000.png", page_png.as_slice())];

        // Valid arbitrary-size 1-page atlas with trailing depth 11 works without hardcoded dims.
        let valid_json =
            serde_json::to_vec(&valid_synthetic_report_meta(100, 60, SEAT_COUNT)).unwrap();
        let valid_art = Art::load_from_with_reports(&ctx, &base_png, &specs, &valid_json, &pages)
            .expect("office art should load");
        assert!(valid_art.has_reports());
        let canvas = Rect::from_min_size(
            pos2(0.0, 0.0),
            vec2(BASE_SIZE[0] as f32, BASE_SIZE[1] as f32),
        );
        let (frame, rect, depth) = valid_art.report_frame(1, 0.0, canvas).unwrap();
        assert_eq!(depth, SEAT_COUNT);
        assert_eq!(
            rect,
            Rect::from_min_size(pos2(20.0, 10.0), vec2(10.0, 20.0))
        );
        assert_eq!(
            frame.uv,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(0.1, 20.0 / 60.0))
        );

        type ReportMetaCase<'a> = (&'a str, Vec<u8>, Vec<(&'static str, &'a [u8])>);
        let mut cases: Vec<ReportMetaCase<'_>> = vec![
            ("malformed-json", b"{broken".to_vec(), pages.to_vec()),
            (
                "corrupt-page",
                valid_json.clone(),
                vec![("page_000.png", b"not-a-png")],
            ),
            ("missing-page", valid_json.clone(), Vec::new()),
            (
                "wrong-page-name",
                valid_json.clone(),
                vec![("other.png", page_png.as_slice())],
            ),
        ];

        let mutate = |label: &'static str, f: fn(&mut serde_json::Value)| {
            let mut value = valid_synthetic_report_meta(100, 60, 2);
            f(&mut value);
            (label, serde_json::to_vec(&value).unwrap(), pages.to_vec())
        };
        cases.push(mutate("bad-version", |v| {
            v["version"] = serde_json::json!(2)
        }));
        cases.push(mutate("bad-canvas", |v| {
            v["canvas"] = serde_json::json!([800, 600])
        }));
        cases.push(mutate("bad-fps", |v| v["fps"] = serde_json::json!(24)));
        cases.push(mutate("bad-lead-seat", |v| {
            v["lead_seat"] = serde_json::json!(1)
        }));
        cases.push(mutate("seat-keys-0-to-9", |v| {
            let removed = v["seats"].as_object_mut().unwrap().remove("10").unwrap();
            v["seats"]
                .as_object_mut()
                .unwrap()
                .insert("0".into(), removed);
        }));
        cases.push(mutate("missing-seat-10", |v| {
            v["seats"].as_object_mut().unwrap().remove("10");
        }));
        cases.push(mutate("extra-seat-11", |v| {
            let copy = v["seats"]["1"].clone();
            v["seats"]
                .as_object_mut()
                .unwrap()
                .insert("11".into(), copy);
        }));
        cases.push(mutate("short-seat-frames", |v| {
            v["seats"]["1"].as_array_mut().unwrap().pop();
        }));
        cases.push(mutate("short-lead-frames", |v| {
            v["lead"].as_array_mut().unwrap().pop();
        }));
        cases.push(mutate("page-index-oob", |v| {
            v["seats"]["1"][0]["page"] = serde_json::json!(1);
        }));
        cases.push(mutate("src-oob-width", |v| {
            v["seats"]["1"][0]["src"] = serde_json::json!([95, 0, 10, 20]);
        }));
        cases.push(mutate("src-zero-height", |v| {
            v["seats"]["1"][0]["src"] = serde_json::json!([0, 0, 10, 0]);
        }));
        cases.push(mutate("dst-oob-canvas", |v| {
            v["lead"][0]["dst"] = serde_json::json!([BASE_SIZE[0] - 10, 0, 20, 40]);
        }));
        cases.push(mutate("dst-zero-width", |v| {
            v["seats"]["1"][0]["dst"] = serde_json::json!([0, 0, 0, 20]);
        }));
        cases.push(mutate("depth-oob", |v| {
            v["seats"]["1"][0]["depth"] = serde_json::json!(SEAT_COUNT + 1);
        }));

        for (label, meta, case_pages) in cases {
            let art = Art::load_from_with_reports(&ctx, &base_png, &specs, &meta, &case_pages)
                .unwrap_or_else(|| panic!("{label}: office art must stay loaded"));
            assert!(!art.has_reports(), "{label}: reports must be disabled");
            assert!(
                art.report_frame(1, 0.0, canvas).is_none(),
                "{label}: report_frame must return None"
            );
        }
    }

    #[test]
    fn office_shell_art_loads_with_linear_sprites_and_base_mipmaps() {
        let ctx = Context::default();
        let art = Art::load(&ctx).expect("load embedded office art");
        assert!(art.has_shell_art());
        let canvas = Rect::from_min_size(pos2(0.0, 0.0), vec2(360.0, 288.0));
        let mut shell_tex_ids = std::collections::HashSet::new();

        let (lead, lead_rect) = art.shell_lead_sip_frame(0.3, 1.0, canvas).unwrap();
        assert!(canvas.contains_rect(lead_rect.shrink(-0.01)));
        shell_tex_ids.insert(lead.texture_id);

        for t in [0.0, 0.125, 1.5, 2.9] {
            let (rf, rr, depth) = art.shell_roomba_frame(t, 1.0, canvas).unwrap();
            assert!(depth <= SEAT_COUNT);
            assert!(canvas.contains_rect(rr.shrink(-0.01)));
            shell_tex_ids.insert(rf.texture_id);
        }

        let (coffee_id, coffee_rect, steam) = art.shell_coffee_prop(canvas).unwrap();
        let (pizza_id, pizza_rect) = art.shell_pizza_prop(canvas).unwrap();
        let (moon_id, moon_rect) = art.shell_moon_prop(canvas).unwrap();
        let glow_id = art.shell_sconce_glow().unwrap();
        assert!(canvas.contains_rect(coffee_rect.shrink(-0.01)));
        assert!(canvas.contains(steam));
        assert!(canvas.contains_rect(pizza_rect.shrink(-0.01)));
        assert!(canvas.contains_rect(moon_rect.shrink(-0.01)));
        assert_eq!(art.shell_sconces(canvas).len(), 2);
        shell_tex_ids.extend([coffee_id, pizza_id, moon_id, glow_id]);

        let base_id = art.base_texture_id();
        let output = ctx.run(egui::RawInput::default(), |_| {});
        let mut saw_shell = 0usize;
        let mut saw_base = false;
        for (id, delta) in &output.textures_delta.set {
            if *id == base_id {
                assert_eq!(delta.options, super::OFFICE_BASE_TEXTURE_OPTIONS);
                assert_eq!(delta.options.mipmap_mode, Some(egui::TextureFilter::Linear));
                saw_base = true;
            }
            if shell_tex_ids.contains(id) {
                assert_eq!(delta.options, super::OFFICE_SPRITE_TEXTURE_OPTIONS);
                assert_eq!(delta.options.mipmap_mode, None);
                saw_shell += 1;
            }
        }
        assert!(saw_base);
        assert_eq!(saw_shell, shell_tex_ids.len());
    }
}
