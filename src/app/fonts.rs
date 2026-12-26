use eframe::egui;

const CJK_FONT_NAME: &str = "cjk_fallback";
const CJK_PROBE_TEXT: &str = "总控视觉圆桌顾问设计调研研发外援";

fn system_cjk_candidates() -> &'static [(&'static str, u32)] {
    #[cfg(target_os = "macos")]
    {
        &[
            ("/System/Library/Fonts/Hiragino Sans GB.ttc", 2),
            ("/System/Library/Fonts/Hiragino Sans GB.ttc", 0),
            ("/System/Library/Fonts/PingFang.ttc", 0),
            ("/System/Library/Fonts/STHeiti Medium.ttc", 1),
            ("/System/Library/Fonts/STHeiti Medium.ttc", 0),
            ("/System/Library/Fonts/STHeiti Light.ttc", 1),
            ("/System/Library/Fonts/Supplemental/Arial Unicode.ttf", 0),
        ]
    }
    #[cfg(target_os = "windows")]
    {
        &[
            (r"C:\Windows\Fonts\msyhbd.ttc", 0),
            (r"C:\Windows\Fonts\msyh.ttc", 0),
            (r"C:\Windows\Fonts\simhei.ttf", 0),
        ]
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        &[
            ("/usr/share/fonts/opentype/noto/NotoSansCJK-Medium.ttc", 2),
            ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 2),
            ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 0),
            ("/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", 2),
            ("/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", 0),
            (
                "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
                2,
            ),
            ("/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc", 0),
            ("/usr/share/fonts/truetype/wqy/wqy-microhei.ttc", 0),
            (
                "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
                0,
            ),
        ]
    }
}

fn has_valid_font_header(bytes: &[u8], index: u32) -> bool {
    if bytes.len() < 12 {
        return false;
    }
    match &bytes[..4] {
        b"\0\x01\0\0" | b"true" | b"OTTO" => index == 0,
        b"ttcf" => index < u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]),
        _ => false,
    }
}

fn probe_cjk_font(bytes: Vec<u8>, index: u32) -> Option<egui::FontData> {
    if !has_valid_font_header(&bytes, index) {
        return None;
    }
    let mut data = egui::FontData::from_owned(bytes);
    data.index = index;

    let mut probe_defs = egui::FontDefinitions::empty();
    probe_defs
        .font_data
        .insert(CJK_FONT_NAME.to_owned(), data.clone());
    probe_defs.families.insert(
        egui::FontFamily::Proportional,
        vec![CJK_FONT_NAME.to_owned()],
    );

    // epaint 0.29 panics inside ab_glyph when given a corrupt or unsupported font.
    let fonts = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        egui::epaint::Fonts::new(1.0, 2048, probe_defs)
    }))
    .ok()?;

    if fonts.has_glyphs(&egui::FontId::proportional(10.0), CJK_PROBE_TEXT) {
        Some(data)
    } else {
        None
    }
}

fn install_cjk_fallback_from(ctx: &egui::Context, candidates: &[(&str, u32)]) -> bool {
    for &(path, index) in candidates {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let Some(font_data) = probe_cjk_font(bytes, index) else {
            continue;
        };
        let font_data = font_data.tweak(egui::FontTweak {
            y_offset_factor: 0.08,
            ..Default::default()
        });

        let mut defs = egui::FontDefinitions::default();
        defs.font_data.insert(CJK_FONT_NAME.to_owned(), font_data);
        defs.families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .push(CJK_FONT_NAME.to_owned());
        defs.families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .push(CJK_FONT_NAME.to_owned());
        ctx.set_fonts(defs);
        crate::log::debug(format!(
            "loaded CJK fallback font path={path:?} index={index}"
        ));
        return true;
    }

    crate::log::debug("no system CJK fallback font found");
    false
}

pub(super) fn install_cjk_fallback(ctx: &egui::Context) -> bool {
    let started = std::time::Instant::now();
    let loaded = install_cjk_fallback_from(ctx, system_cjk_candidates());
    crate::log::debug(format!(
        "CJK fallback font setup loaded={loaded} elapsed_ms={}",
        started.elapsed().as_millis()
    ));
    loaded
}

/// Loads and registers the system CJK fallback font on a background thread so
/// frame 1 renders without waiting on font file reads/parsing. Screenshot runs
/// stay synchronous so frame 1 always captures real Chinese glyphs.
pub(super) fn install_cjk_fallback_async(ctx: egui::Context) {
    if std::env::var_os("EFRAME_SCREENSHOT_TO").is_some() {
        install_cjk_fallback(&ctx);
        return;
    }
    std::thread::spawn(move || {
        if install_cjk_fallback(&ctx) {
            ctx.request_repaint();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_and_corrupt_candidates_fail_gracefully_without_panicking() {
        let ctx = egui::Context::default();
        assert!(!install_cjk_fallback_from(&ctx, &[]));

        let dir = std::env::temp_dir().join(format!(
            "companion-font-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();

        let missing = dir.join("missing.ttf");
        let garbage = dir.join("garbage.ttf");
        let truncated_ttc = dir.join("truncated.ttc");
        let oob_ttc = dir.join("oob.ttc");

        std::fs::write(&garbage, b"not a real font file at all").unwrap();
        std::fs::write(&truncated_ttc, b"ttcf\0\x01").unwrap();
        let mut oob_bytes = Vec::new();
        oob_bytes.extend_from_slice(b"ttcf");
        oob_bytes.extend_from_slice(&1u32.to_be_bytes());
        oob_bytes.extend_from_slice(&1u32.to_be_bytes()); // num_fonts = 1
        oob_bytes.extend_from_slice(&[0u8; 16]);
        std::fs::write(&oob_ttc, oob_bytes).unwrap();

        let candidates = [
            (missing.to_str().unwrap(), 0),
            (garbage.to_str().unwrap(), 0),
            (truncated_ttc.to_str().unwrap(), 0),
            (oob_ttc.to_str().unwrap(), 1),
        ];
        assert!(!install_cjk_fallback_from(&ctx, &candidates));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn system_cjk_fallback_resolves_chinese_glyphs_without_displacing_latin() {
        let ctx = egui::Context::default();
        let loaded = install_cjk_fallback(&ctx);
        #[cfg(target_os = "macos")]
        assert!(loaded, "expected a valid system CJK font on macOS");

        if loaded {
            let mut has_cjk = false;
            let mut has_latin = false;
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                let font = egui::FontId::proportional(10.0);
                has_cjk = ctx.fonts(|f| f.has_glyphs(&font, CJK_PROBE_TEXT));
                has_latin = ctx.fonts(|f| f.has_glyph(&font, 'A'));
            });
            assert!(
                has_cjk,
                "CJK probe glyphs missing after installing fallback"
            );
            assert!(has_latin, "Latin glyph missing after installing fallback");
        }
    }
}
