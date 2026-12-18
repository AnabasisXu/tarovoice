use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use egui::{ColorImage, Context, FontData, FontDefinitions, FontFamily, FontTweak, IconData, TextureHandle, TextureOptions};
use qingyu_core::InterfaceLanguage;

use crate::theme::FONT_BOLD;

pub const APP_ICON_PNG: &[u8] = include_bytes!("../../../assets/icons/icon-256.png");
pub const TRAY_ICON_PNG: &[u8] = include_bytes!("../../../assets/icons/tray-32.png");
pub const LOCAL_WORKER_PY: &[u8] = include_bytes!("../../../assets/qingyu_local_win.py");

fn load_font_file_tweaked(path: &PathBuf, index: u32, tweak: FontTweak) -> Option<Arc<FontData>> {
    let bytes = fs::read(path).ok()?;
    let mut data = FontData::from_owned(bytes);
    data.index = index;
    data.tweak = tweak;
    Some(Arc::new(data))
}

#[allow(dead_code)]
fn load_font_file(path: &PathBuf, index: u32) -> Option<Arc<FontData>> {
    load_font_file_tweaked(path, index, FontTweak::default())
}

fn push_unique(list: &mut Vec<String>, name: &str) {
    if !list.iter().any(|existing| existing == name) {
        list.push(name.to_string());
    }
}

pub fn install_fonts(ctx: &Context, language: InterfaceLanguage) {
    let _resolved_lang = language.resolved();
    let mut defs = FontDefinitions::default();
    let default_prop = defs
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let default_mono = defs
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    let mut prop_chain: Vec<String> = Vec::new();
    let mut bold_chain: Vec<String> = Vec::new();
    let mut mono_chain: Vec<String> = Vec::new();

    #[cfg(target_os = "windows")]
    {
        let windir = std::env::var_os("WINDIR")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let dir = windir.join("Fonts");

        // Load Latin UI + monospace + symbol fonts plus only the CJK family needed for the active
        // interface language (re-installed if the user switches language), cutting startup RAM.
        let mut try_load = |name: &str, file: &str, idx: u32, in_prop: bool, in_bold: bool, in_mono: bool, tweak: FontTweak| -> bool {
            let Some(fd) = load_font_file_tweaked(&dir.join(file), idx, tweak) else {
                return false;
            };
            defs.font_data.insert(name.to_string(), fd);
            if in_prop {
                push_unique(&mut prop_chain, name);
            }
            if in_bold {
                push_unique(&mut bold_chain, name);
            }
            if in_mono {
                push_unique(&mut mono_chain, name);
            }
            true
        };
        let plain = FontTweak::default();

        try_load("win_consola", "consola.ttf", 0, false, false, true, plain);
        try_load("win_segoe_ui", "segoeui.ttf", 0, true, false, false, plain);
        if !try_load("win_segoe_sb", "seguisb.ttf", 0, false, true, false, plain) {
            try_load("win_segoe_b", "segoeuib.ttf", 0, false, true, false, plain);
        }

        match _resolved_lang {
            InterfaceLanguage::Ja => {
                // Yu Gothic document metrics sit ~0.14 em above Segoe UI in ab_glyph/egui.
                let yg_tweak = FontTweak {
                    y_offset_factor: 0.14,
                    ..Default::default()
                };
                if !try_load("win_yugoth", "YuGothR.ttc", 0, true, false, true, yg_tweak) {
                    try_load("win_meiryo", "meiryo.ttc", 0, true, false, true, plain);
                }
                if !try_load("win_yugoth_b", "YuGothB.ttc", 0, false, true, false, yg_tweak) {
                    try_load("win_meiryo_b", "meiryob.ttc", 0, false, true, false, plain);
                }
                // Keep Simplified Chinese regular fallback (including monospace paths) while in JA UI.
                try_load("win_msyh", "msyh.ttc", 0, true, false, true, plain);
            }
            InterfaceLanguage::En => {
                try_load("win_msyh", "msyh.ttc", 0, true, false, true, plain);
            }
            InterfaceLanguage::ZhHans | InterfaceLanguage::System => {
                try_load("win_msyh", "msyh.ttc", 0, true, false, true, plain);
                try_load("win_msyh_bd", "msyhbd.ttc", 0, false, true, false, plain);
            }
        }
        try_load("win_segoe_sym", "seguisym.ttf", 0, true, true, true, plain);
    }

    #[cfg(target_os = "macos")]
    {
        let sys = PathBuf::from("/System/Library/Fonts");
        let lib = PathBuf::from("/Library/Fonts");

        if let Some(fd) = load_font_file(&sys.join("Menlo.ttc"), 0) {
            defs.font_data.insert("mac_menlo".to_string(), fd);
            push_unique(&mut mono_chain, "mac_menlo");
        }

        let reg_candidates: &[(&str, &PathBuf, &str, u32)] = &[
            ("mac_pingfang_sc", &sys, "PingFang.ttc", 2),
            ("mac_hiragino_w3", &sys, "Hiragino Sans GB.ttc", 0),
            ("mac_stheiti_light", &sys, "STHeiti Light.ttc", 0),
            ("mac_hiragino_jp_w3", &sys, "ヒラギノ角ゴシック W3.ttc", 0),
            ("mac_sfns", &sys, "SFNS.ttf", 0),
            ("mac_lib_pingfang", &lib, "PingFang.ttc", 2),
            ("mac_cjk_sym", &sys, "CJKSymbolsFallback.ttc", 0),
            ("mac_symbols", &sys, "Apple Symbols.ttf", 0),
        ];

        for &(name, dir, file, idx) in reg_candidates {
            if let Some(fd) = load_font_file(&dir.join(file), idx) {
                defs.font_data.insert(name.to_string(), fd);
                push_unique(&mut prop_chain, name);
                push_unique(&mut mono_chain, name);
            }
        }

        let bold_candidates: &[(&str, &PathBuf, &str, u32)] = &[
            ("mac_pingfang_sc_semi", &sys, "PingFang.ttc", 8),
            ("mac_hiragino_w6", &sys, "Hiragino Sans GB.ttc", 2),
            ("mac_stheiti_med", &sys, "STHeiti Medium.ttc", 0),
            ("mac_hiragino_jp_w6", &sys, "ヒラギノ角ゴシック W6.ttc", 0),
        ];

        for &(name, dir, file, idx) in bold_candidates {
            if let Some(fd) = load_font_file(&dir.join(file), idx) {
                defs.font_data.insert(name.to_string(), fd);
                push_unique(&mut bold_chain, name);
            }
        }
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let linux_candidates: &[(&str, &str, u32, bool, bool)] = &[
            ("noto_cjk_sc", "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 2, true, false),
            ("noto_cjk_sc_b", "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc", 2, false, true),
            ("noto_cjk_alt", "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", 2, true, false),
            ("noto_cjk_alt_b", "/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc", 2, false, true),
            ("dejavu", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 0, true, false),
            ("dejavu_b", "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 0, false, true),
        ];
        for &(name, path, idx, in_prop, in_bold) in linux_candidates {
            if let Some(fd) = load_font_file(&PathBuf::from(path), idx) {
                defs.font_data.insert(name.to_string(), fd);
                if in_prop {
                    push_unique(&mut prop_chain, name);
                    push_unique(&mut mono_chain, name);
                }
                if in_bold {
                    push_unique(&mut bold_chain, name);
                }
            }
        }
    }

    // Fall back from bold to regular, then to egui's bundled default fonts.
    for name in prop_chain.clone() {
        push_unique(&mut bold_chain, &name);
    }
    for name in &default_prop {
        push_unique(&mut prop_chain, name);
        push_unique(&mut bold_chain, name);
    }
    for name in &default_mono {
        push_unique(&mut mono_chain, name);
    }

    defs.families.insert(FontFamily::Proportional, prop_chain);
    defs.families.insert(FontFamily::Name(FONT_BOLD.into()), bold_chain);
    defs.families.insert(FontFamily::Monospace, mono_chain);

    ctx.set_fonts(defs);
}

pub fn load_app_icon_texture(ctx: &Context) -> Option<TextureHandle> {
    let img = image::load_from_memory(APP_ICON_PNG).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let color_image = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
    Some(ctx.load_texture("qingyu_app_icon", color_image, TextureOptions::LINEAR))
}

pub fn load_window_icon() -> Option<Arc<IconData>> {
    let img = image::load_from_memory(APP_ICON_PNG).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some(Arc::new(IconData {
        rgba: img.into_raw(),
        width: w,
        height: h,
    }))
}
