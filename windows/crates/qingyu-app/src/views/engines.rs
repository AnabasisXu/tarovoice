use egui::{
    vec2, Align, Color32, CornerRadius, CursorIcon, Frame, Layout, Margin, Rect, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, Ui,
};
use qingyu_core::{
    default_private_apps, ui_text, ui_text_fmt, ASREngineMode, AliyunQwenASRClient,
    CredentialStorageMode, EngineLocation, LocalQwenASRClient, RewriteEngineMode, SecretSlot,
    VolcengineAuthMode,
};

use crate::icons::{draw_icon, icon_for_provider, paint_icon, Icon};
use crate::local_setup::render_local_setup;
use crate::state::AppState;
use crate::theme::{with_alpha, Theme, TypeScale};
use crate::widgets::{
    checkbox_row, disclosure_header, extract_host, hairline_divider, is_loopback_host, pill_tag,
    primary_button_enabled, secondary_button, section_card, segmented_control, styled_button,
    styled_text_edit, ButtonStyle,
};

pub fn render(ui: &mut Ui, theme: &Theme, state: &mut AppState) {
    let active_mode = state.settings.asr_mode;
    ScrollArea::vertical()
        .id_salt("engines_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            Frame::new().inner_margin(Margin::same(24)).show(ui, |ui| {
                let w = ui.available_width().max(560.0);
                ui.set_width(w);
                ui.spacing_mut().item_spacing.y = 18.0;

                // Header (reserve exact width for right-hand Setup Guide button so EN/JA subtitles wrap)
                let guide_lbl = ui_text("快速上手向导");
                let guide_btn_w = ui
                    .painter()
                    .layout_no_wrap(guide_lbl.clone(), theme.font_bold(TypeScale::Action), theme.ink)
                    .size()
                    .x
                    + 54.0;
                let title_col_w = (w - guide_btn_w - 20.0).max(260.0);
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(vec2(title_col_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
                        ui.set_width(title_col_w);
                        ui.set_max_width(title_col_w);
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.label(
                            RichText::new(ui_text("识别与润色引擎"))
                                .font(theme.font_bold(TypeScale::Title))
                                .color(theme.ink),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(ui_text(
                                    "本地免费离线与主流在线识别自由切换。密钥仅存于本机钥匙串、内存或环境变量，绝不写入配置文件。",
                                ))
                                .font(theme.font(TypeScale::Body))
                                .color(theme.ink_secondary),
                            )
                            .wrap(),
                        );
                    });
                    let btn_slot_w = (w - title_col_w - ui.spacing().item_spacing.x).max(guide_btn_w);
                    ui.allocate_ui_with_layout(
                        vec2(btn_slot_w, 38.0),
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            ui.set_width(btn_slot_w);
                            if secondary_button(ui, theme, &guide_lbl, Some(Icon::Sparkles)).clicked() {
                                state.onboarding_step = 0;
                                state.show_onboarding = true;
                            }
                        },
                    );
                });

                // 1. Speech Recognition (ASR) card
                section_card(ui, theme, 18, |ui| {
                    let iw = ui.available_width();
                    ui.spacing_mut().item_spacing.y = 14.0;

                    ui.horizontal(|ui| {
                        draw_icon(ui, Icon::Waveform, 17.0, theme.ink);
                        ui.label(
                            RichText::new(ui_text("语音识别（ASR）"))
                                .font(theme.font_bold(TypeScale::Editor))
                                .color(theme.ink),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let lbl = if state.is_checking_health {
                                ui_text("检测中…")
                            } else if active_mode.is_cloud() {
                                ui_text("检查配置")
                            } else {
                                ui_text("测试连接")
                            };
                            let mut st = ButtonStyle::accent_soft(theme);
                            st.radius = 255;
                            st.border = Color32::TRANSPARENT;
                            st.min_height = 30.0;
                            if styled_button(ui, theme, &lbl, Some(Icon::Refresh), None, st, !state.is_checking_health)
                                .clicked()
                            {
                                state.refresh_engine_health();
                            }
                        });
                    });

                    // Local offline full-width card
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        ui.label(
                            RichText::new(ui_text("本地离线 · 免费且音频不出电脑"))
                                .font(theme.font_bold(TypeScale::Note))
                                .color(theme.ink_tertiary),
                        );
                        if local_provider_card(ui, theme, state, iw) {
                            state.select_asr_provider(ASREngineMode::LocalQwenHTTP);
                        }
                    });

                    // Online cloud 4×2 grid
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 8.0;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(ui_text("在线云端 · 免装模型，粘贴 API Key 即用"))
                                    .font(theme.font_bold(TypeScale::Note))
                                    .color(theme.ink_tertiary),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(ui_text("所有云端默认关闭，需逐项授权"))
                                        .font(theme.font(TypeScale::Caption))
                                        .color(theme.ink_tertiary),
                                );
                            });
                        });

                        let cols = if iw >= 680.0 && (!theme.large_text || iw >= 860.0) {
                            4usize
                        } else {
                            2usize
                        };
                        let gap = 10.0;
                        let card_w = ((iw - gap * (cols - 1) as f32) / cols as f32).max(150.0);
                        let providers = ASREngineMode::CLOUD_PROVIDERS;
                        for row_chunk in providers.chunks(cols) {
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for &mode in row_chunk {
                                    if cloud_provider_card(ui, theme, state, mode, card_w) {
                                        state.select_asr_provider(mode);
                                    }
                                }
                            });
                        }
                    });

                    hairline_divider(ui, theme.border);

                    if active_mode == ASREngineMode::LocalQwenHTTP {
                        render_local_config_panel(ui, theme, state, iw);
                    } else {
                        render_cloud_config_panel(ui, theme, state, active_mode, iw);
                    }
                });

                // 2. Rewrite & Privacy section
                render_rewrite_section(ui, theme, state, w);
            });
        });
}

fn local_provider_card(ui: &mut Ui, theme: &Theme, state: &AppState, width: f32) -> bool {
    let mode = ASREngineMode::LocalQwenHTTP;
    let active = state.settings.asr_mode == mode;
    let ready = active && state.engine_health.is_healthy && state.engine_health.location == EngineLocation::Local;
    let resp = Frame::new()
        .fill(if active {
            with_alpha(theme.accent_soft, 0.72)
        } else {
            with_alpha(theme.surface_subtle, 0.62)
        })
        .stroke(Stroke::new(if active { 1.4_f32 } else { 1.0_f32 }, if active { theme.accent_border } else { theme.border }))
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(width - 24.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let (ir, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
                let p = ui.painter();
                p.rect_filled(ir, CornerRadius::same(9), if active { theme.accent_button_bg } else { theme.surface });
                if !active {
                    p.rect_stroke(ir, CornerRadius::same(9), Stroke::new(1.0_f32, theme.border), StrokeKind::Inside);
                }
                paint_icon(
                    p,
                    Rect::from_center_size(ir.center(), vec2(17.0, 17.0)),
                    Icon::Laptop,
                    if active { theme.accent_button_fg } else { theme.ink_secondary },
                );

                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.label(
                            RichText::new(mode.title())
                                .font(theme.font_bold(TypeScale::Body))
                                .color(theme.ink),
                        );
                        pill_tag(ui, theme, &mode.badge(), theme.success, theme.success_soft, Color32::TRANSPARENT, None);
                    });
                    ui.label(
                        RichText::new(mode.subtitle())
                            .font(theme.font(TypeScale::Action))
                            .color(theme.ink_secondary),
                    );
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    draw_icon(
                        ui,
                        if active { Icon::CheckCircle } else { Icon::CircleOutline },
                        20.0,
                        if active { theme.accent } else { theme.border_strong },
                    );
                    if ready {
                        pill_tag(
                            ui,
                            theme,
                            &ui_text("本机已就绪"),
                            theme.success,
                            theme.success_soft,
                            Color32::TRANSPARENT,
                            Some(Icon::CheckCircle),
                        );
                    }
                });
            });
        })
        .response
        .interact(Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    resp.clicked()
}

fn cloud_provider_card(
    ui: &mut Ui,
    theme: &Theme,
    state: &AppState,
    mode: ASREngineMode,
    width: f32,
) -> bool {
    let active = state.settings.asr_mode == mode;
    let ready = state.is_provider_quick_ready(mode);
    let summary = compact_summary(state, mode);
    let min_h = if theme.large_text { 148.0 } else { 134.0 };

    let (rect, resp) = ui.allocate_exact_size(vec2(width, min_h), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let fill = if active {
            with_alpha(theme.accent_soft, 0.72)
        } else if resp.hovered() {
            with_alpha(theme.surface_subtle, 0.7)
        } else {
            theme.surface
        };
        let stroke = Stroke::new(
            if active { 1.4_f32 } else { 1.0_f32 },
            if active { theme.accent_border } else { theme.border },
        );
        p.rect(rect, CornerRadius::same(10), fill, stroke, StrokeKind::Inside);
    }
    let inner = rect.shrink(11.0);
    let iw = inner.width();
    {
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::top_down(Align::LEFT)),
        );
        let ui = &mut child;
            ui.style_mut().interaction.selectable_labels = false;
            ui.set_clip_rect(inner.intersect(ui.clip_rect()));
            ui.set_width(iw);
            ui.set_max_width(iw);
            ui.spacing_mut().item_spacing = vec2(6.0, 7.0);

            ui.horizontal(|ui| {
                draw_icon(
                    ui,
                    icon_for_provider(mode),
                    15.5,
                    if active { theme.accent } else { theme.ink_secondary },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ready {
                        pill_tag(
                            ui,
                            theme,
                            &ui_text("已就绪"),
                            theme.success,
                            theme.success_soft,
                            Color32::TRANSPARENT,
                            Some(Icon::Check),
                        );
                    } else {
                        pill_tag(
                            ui,
                            theme,
                            &mode.badge(),
                            if active { theme.accent } else { theme.ink_tertiary },
                            if active { theme.surface } else { theme.surface_subtle },
                            Color32::TRANSPARENT,
                            None,
                        );
                    }
                });
            });

            ui.horizontal(|ui| {
                ui.set_min_height(20.0);
                ui.label(
                    RichText::new(mode.short_title())
                        .font(theme.font_bold(TypeScale::Body))
                        .color(theme.ink),
                );
                if active {
                    let rem = (ui.available_width() - 16.0 - ui.spacing().item_spacing.x).max(0.0);
                    ui.add_space(rem);
                    draw_icon(ui, Icon::CheckCircle, 15.5, theme.accent);
                }
            });

            ui.add(
                egui::Label::new(
                    RichText::new(summary)
                        .font(theme.font(TypeScale::Caption))
                        .color(theme.ink_secondary),
                )
                .wrap(),
            );
    }
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn compact_summary(state: &AppState, mode: ASREngineMode) -> String {
    let model = state.settings.cloud_config(mode).model;
    match mode {
        ASREngineMode::AliyunQwen => ui_text_fmt("{0} · 中文与方言", &[&model]),
        ASREngineMode::VolcengineDoubao => ui_text("豆包极速版 · 口语与混排佳"),
        ASREngineMode::GoogleGemini => ui_text_fmt("{0} · 原生音频理解", &[&model]),
        ASREngineMode::GoogleCloudSTT => ui_text("Speech v1 · 稳定多语标准转写"),
        ASREngineMode::OpenAI => ui_text_fmt("{0} · 多语言", &[&model]),
        ASREngineMode::Groq => ui_text_fmt("{0} · 语音转写", &[&model]),
        ASREngineMode::Deepgram => ui_text_fmt("{0} · 智能标点", &[&model]),
        ASREngineMode::OpenAICompatibleCloud => ui_text("任意 OpenAI 兼容或本机服务"),
        ASREngineMode::LocalQwenHTTP => ui_text("本机离线"),
    }
}

fn render_local_config_panel(ui: &mut Ui, theme: &Theme, state: &mut AppState, width: f32) {
    Frame::new()
        .fill(with_alpha(theme.surface_subtle, 0.65))
        .stroke(Stroke::new(1.0_f32, theme.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            let iw = width - 32.0;
            ui.set_width(iw);
            ui.spacing_mut().item_spacing.y = 12.0;
            render_local_setup(ui, theme, state, true);

            disclosure_header(ui, theme, &mut state.engine_show_local_advanced, &ui_text("本机服务地址（高级）"));
            if state.engine_show_local_advanced {
                let mut url = state.settings.local_qwen_url.clone();
                ui.label(
                    RichText::new(ui_text("本机服务地址（仅限 127.0.0.1 / localhost）"))
                        .font(theme.font(TypeScale::Note))
                        .color(theme.ink_secondary),
                );
                if styled_text_edit(ui, theme, &mut url, LocalQwenASRClient::SHARED_ADDRESS, false, iw, None).changed() {
                    if state.settings.set_local_qwen_url(url).is_ok() {
                        state.persist_settings();
                    }
                }
                if secondary_button(ui, theme, &ui_text("恢复默认地址"), None).clicked() {
                    let _ = state.settings.set_local_qwen_url(LocalQwenASRClient::SHARED_ADDRESS);
                    state.persist_settings();
                    state.refresh_engine_health();
                }
            }
        });
}

fn render_cloud_config_panel(
    ui: &mut Ui,
    theme: &Theme,
    state: &mut AppState,
    mode: ASREngineMode,
    width: f32,
) {
    let cfg = state.settings.cloud_config(mode);
    let mut consented = state.settings.is_upload_consented(mode);
    let has_primary = state.has_configured_secret(mode, SecretSlot::Primary);
    let has_secondary = state.has_configured_secret(mode, SecretSlot::Secondary);
    let is_loopback_custom = mode == ASREngineMode::OpenAICompatibleCloud
        && extract_host(&cfg.endpoint).as_deref().is_some_and(is_loopback_host);

    Frame::new()
        .fill(with_alpha(theme.surface_subtle, 0.65))
        .stroke(Stroke::new(1.0_f32, theme.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            let iw = width - 28.0;
            ui.set_width(iw);
            ui.spacing_mut().item_spacing.y = 12.0;

            // Title row
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                draw_icon(ui, icon_for_provider(mode), 16.0, theme.accent);
                ui.label(
                    RichText::new(mode.title())
                        .font(theme.font_bold(TypeScale::Section))
                        .color(theme.ink),
                );
                let healthy = state.engine_health.is_healthy;
                pill_tag(
                    ui,
                    theme,
                    &state.engine_health.title,
                    if healthy { theme.success } else { theme.warning },
                    if healthy { theme.success_soft } else { theme.warning_soft },
                    Color32::TRANSPARENT,
                    Some(if healthy { Icon::CheckCircle } else { Icon::AlertTriangle }),
                );
                if let Some(url) = mode.console_url() {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let r = ui
                            .horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                draw_icon(ui, Icon::ExternalLink, 13.5, theme.accent);
                                ui.label(
                                    RichText::new(mode.console_label())
                                        .font(theme.font(TypeScale::Action))
                                        .color(theme.accent),
                                );
                            })
                            .response
                            .interact(Sense::click())
                            .on_hover_cursor(CursorIcon::PointingHand);
                        if r.clicked() {
                            state.open_external_url(url);
                        }
                    });
                }
            });

            if !is_loopback_custom {
                // Consent strip
                Frame::new()
                    .fill(if consented { theme.surface } else { with_alpha(theme.warning_soft, 0.72) })
                    .stroke(Stroke::new(1.0_f32, if consented { theme.border } else { theme.warning_border }))
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(iw - 20.0);
                        ui.horizontal(|ui| {
                            let recipient = state.upload_recipient(mode);
                            let lbl = ui_text_fmt("允许向「{0}」上传音频", &[&recipient]);
                            if checkbox_row(ui, theme, &mut consented, &lbl, true).changed() {
                                state.set_upload_consent(consented, mode);
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                pill_tag(
                                    ui,
                                    theme,
                                    &ui_text("隐私应用仍强制本机"),
                                    theme.success,
                                    theme.success_soft,
                                    Color32::TRANSPARENT,
                                    Some(Icon::Shield),
                                );
                            });
                        });
                    });

                // Credential storage mode segmented control
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    let cred_lbl = ui_text("密钥存放方式");
                    let cred_lbl_w = ui.painter().layout_no_wrap(cred_lbl.clone(), theme.font(TypeScale::Action), theme.ink).size().x;
                    let mut cred = cfg.credential_mode;
                    let opts: Vec<(CredentialStorageMode, String)> = CredentialStorageMode::ALL
                        .iter()
                        .map(|&m| (m, m.title()))
                        .collect();
                    let max_opt_w = opts
                        .iter()
                        .map(|(_, s)| ui.painter().layout_no_wrap(s.clone(), theme.font_bold(TypeScale::Action), theme.ink).size().x)
                        .fold(0.0_f32, f32::max);
                    let needed_seg_w = ((max_opt_w + 22.0) * opts.len() as f32 + 12.0).max(360.0);
                    let stack_vert = cred_lbl_w + 10.0 + needed_seg_w > iw;
                    let mut cred_changed = false;
                    if stack_vert {
                        ui.label(RichText::new(&cred_lbl).font(theme.font(TypeScale::Action)).color(theme.ink_secondary));
                        cred_changed = segmented_control(ui, theme, &mut cred, &opts, needed_seg_w.min(iw), 34.0);
                    } else {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            ui.label(RichText::new(&cred_lbl).font(theme.font(TypeScale::Action)).color(theme.ink_secondary));
                            cred_changed = segmented_control(ui, theme, &mut cred, &opts, needed_seg_w.min(iw - cred_lbl_w - 10.0), 34.0);
                        });
                    }
                    if cred_changed {
                        state.update_cloud_config(mode, |c| c.credential_mode = cred);
                        state.refresh_engine_health();
                    }
                    ui.label(
                        RichText::new(cfg.credential_mode.subtitle())
                            .font(theme.font(TypeScale::Caption))
                            .color(theme.ink_tertiary),
                    );
                });

                // Volcengine auth mode toggle
                if mode == ASREngineMode::VolcengineDoubao {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        ui.label(
                            RichText::new(ui_text("火山鉴权方式"))
                                .font(theme.font(TypeScale::Action))
                                .color(theme.ink_secondary),
                        );
                        let mut auth = cfg.volc_auth_mode;
                        let opts: Vec<(VolcengineAuthMode, String)> = VolcengineAuthMode::ALL
                            .iter()
                            .map(|&a| (a, a.title()))
                            .collect();
                        if segmented_control(ui, theme, &mut auth, &opts, 344.0_f32.min(iw - 110.0), 34.0) {
                            state.update_cloud_config(mode, |c| c.volc_auth_mode = auth);
                            state.refresh_engine_health();
                        }
                    });
                }

                // Secret input
                if cfg.credential_mode == CredentialStorageMode::Environment {
                    let needs_pair = mode == ASREngineMode::VolcengineDoubao
                        && cfg.volc_auth_mode == VolcengineAuthMode::AppKeyPair;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        let fw = if needs_pair { (iw - 12.0) * 0.5 } else { iw };
                        ui.vertical(|ui| {
                            ui.label(RichText::new(ui_text("API Key 环境变量名")).font(theme.font(TypeScale::Note)).color(theme.ink_secondary));
                            let mut v = cfg.api_key_env_var.clone();
                            if styled_text_edit(ui, theme, &mut v, "API_KEY", false, fw, None).changed() {
                                state.update_cloud_config(mode, |c| c.api_key_env_var = v);
                            }
                        });
                        if needs_pair {
                            ui.vertical(|ui| {
                                ui.label(RichText::new(ui_text("App ID 环境变量名")).font(theme.font(TypeScale::Note)).color(theme.ink_secondary));
                                let mut v = cfg.secondary_key_env_var.clone();
                                if styled_text_edit(ui, theme, &mut v, "APP_ID", false, fw, None).changed() {
                                    state.update_cloud_config(mode, |c| c.secondary_key_env_var = v);
                                }
                            });
                        }
                    });
                    let env_msg = if has_primary {
                        ui_text_fmt("✓ 当前进程已检测到环境变量 {0}。", &[&cfg.api_key_env_var])
                    } else {
                        ui_text_fmt(
                            "尚未检测到环境变量 {0}。普通用户建议改用上方「钥匙串保存」，无需配置终端。",
                            &[&cfg.api_key_env_var],
                        )
                    };
                    ui.label(
                        RichText::new(env_msg)
                            .font(theme.font(TypeScale::Note))
                            .color(if has_primary { theme.success } else { theme.ink_secondary }),
                    );
                } else {
                    if mode == ASREngineMode::VolcengineDoubao && cfg.volc_auth_mode == VolcengineAuthMode::AppKeyPair {
                        let ph = if has_secondary {
                            ui_text("已保存（输入新值可覆盖）")
                        } else {
                            ui_text("粘贴火山引擎 App ID")
                        };
                        let mut do_save = false;
                        let mut do_clear = false;
                        secret_input_row(
                            ui,
                            theme,
                            "App ID",
                            &ph,
                            has_secondary,
                            &mut state.engine_secondary_draft,
                            iw,
                            &mut do_save,
                            &mut do_clear,
                        );
                        if do_save {
                            let val = state.engine_secondary_draft.clone();
                            if state.save_secret(&val, mode, SecretSlot::Secondary) {
                                state.engine_secondary_draft.clear();
                            }
                        }
                        if do_clear {
                            state.engine_secondary_draft.clear();
                            state.clear_secret(mode, SecretSlot::Secondary);
                        }
                    }

                    let lbl = if mode == ASREngineMode::VolcengineDoubao
                        && cfg.volc_auth_mode == VolcengineAuthMode::AppKeyPair
                    {
                        "Access Token"
                    } else {
                        "API Key"
                    };
                    let ph = if has_primary {
                        ui_text("已保存（输入新密钥可覆盖）")
                    } else {
                        ui_text_fmt("粘贴 {0} 的 API Key", &[&mode.short_title()])
                    };
                    let mut do_save = false;
                    let mut do_clear = false;
                    secret_input_row(
                        ui,
                        theme,
                        lbl,
                        &ph,
                        has_primary,
                        &mut state.engine_primary_draft,
                        iw,
                        &mut do_save,
                        &mut do_clear,
                    );
                    if do_save {
                        let val = state.engine_primary_draft.clone();
                        if state.save_secret(&val, mode, SecretSlot::Primary) {
                            state.engine_primary_draft.clear();
                        }
                    }
                    if do_clear {
                        state.engine_primary_draft.clear();
                        state.clear_secret(mode, SecretSlot::Primary);
                    }
                }
            } else {
                ui.label(
                    RichText::new(ui_text_fmt(
                        "当前地址为本机回环（{0}），无需 API Key，音频不会离开本机。",
                        &[&cfg.endpoint],
                    ))
                    .font(theme.font(TypeScale::Action))
                    .color(theme.success),
                );
            }

            // Collapsible advanced parameters
            disclosure_header(
                ui,
                theme,
                &mut state.engine_show_advanced,
                &ui_text("高级参数（模型 / 接口地址 / 语言）"),
            );
            if state.engine_show_advanced {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 10.0;
                    if mode == ASREngineMode::AliyunQwen {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(ui_text("地域节点")).font(theme.font(TypeScale::Note)).color(theme.ink_secondary));
                            if quick_chip(ui, theme, &ui_text("中国北京（默认）")) {
                                state.update_cloud_config(mode, |c| {
                                    c.endpoint = "https://dashscope.aliyuncs.com/compatible-mode/v1/chat/completions".to_string();
                                });
                            }
                            if quick_chip(ui, theme, &ui_text("国际新加坡")) {
                                state.update_cloud_config(mode, |c| {
                                    c.endpoint = "https://dashscope-intl.aliyuncs.com/compatible-mode/v1/chat/completions".to_string();
                                });
                            }
                        });
                    }

                    if mode == ASREngineMode::OpenAICompatibleCloud {
                        ui.label(
                            RichText::new(ui_text("接口地址（HTTPS 或本机回环，不含查询参数）"))
                                .font(theme.font(TypeScale::Note))
                                .color(theme.ink_secondary),
                        );
                        let mut ep = cfg.endpoint.clone();
                        if styled_text_edit(ui, theme, &mut ep, "https://...", false, iw, None).changed() {
                            state.update_cloud_config(mode, |c| c.endpoint = ep);
                        }
                        ui.label(
                            RichText::new(ui_text("更换地址后需重新授权，并为新地址保存密钥。"))
                                .font(theme.font(TypeScale::Note))
                                .color(theme.ink_secondary),
                        );
                    } else {
                        let addr = if mode == ASREngineMode::AliyunQwen {
                            AliyunQwenASRClient::request_url(&cfg.endpoint, &cfg.model)
                                .ok()
                                .map(|u| u.as_str().to_string())
                        } else if mode.accepts_endpoint(&cfg.endpoint) {
                            Some(cfg.endpoint.clone())
                        } else {
                            None
                        };
                        ui.label(
                            RichText::new(addr.unwrap_or_else(|| ui_text("接口地址无效，请恢复默认参数")))
                                .font(theme.font_mono(TypeScale::Caption))
                                .color(theme.ink_secondary),
                        );
                    }

                    let half_w = (iw - 12.0) * 0.5;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        ui.vertical(|ui| {
                            if mode == ASREngineMode::VolcengineDoubao {
                                ui.label(RichText::new(ui_text("Resource ID（如 volc.bigasr.auc_turbo）")).font(theme.font(TypeScale::Note)).color(theme.ink_secondary));
                                let mut rid = cfg.resource_id.clone();
                                if styled_text_edit(ui, theme, &mut rid, "volc.bigasr.auc_turbo", false, half_w, None).changed() {
                                    state.update_cloud_config(mode, |c| c.resource_id = rid);
                                }
                            } else {
                                ui.label(RichText::new(ui_text("模型名")).font(theme.font(TypeScale::Note)).color(theme.ink_secondary));
                                let mut m = cfg.model.clone();
                                if styled_text_edit(ui, theme, &mut m, "", false, half_w, None).changed() {
                                    state.update_cloud_config(mode, |c| c.model = m);
                                }
                            }
                        });
                        ui.vertical(|ui| {
                            ui.label(RichText::new(ui_text("识别语言（如 zh / cmn-Hans-CN / multi）")).font(theme.font(TypeScale::Note)).color(theme.ink_secondary));
                            let mut lang = cfg.language.clone();
                            if styled_text_edit(ui, theme, &mut lang, "zh", false, half_w, None).changed() {
                                state.update_cloud_config(mode, |c| c.language = lang);
                            }
                        });
                    });

                    let presets = mode.preset_models();
                    if presets.len() > 1 && mode != ASREngineMode::VolcengineDoubao {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(ui_text("常用模型：")).font(theme.font(TypeScale::Caption)).color(theme.ink_tertiary));
                            for &m in presets {
                                if quick_chip(ui, theme, m) {
                                    state.update_cloud_config(mode, |c| c.model = m.to_string());
                                }
                            }
                        });
                    } else if mode == ASREngineMode::VolcengineDoubao {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(ui_text("常用资源 ID：")).font(theme.font(TypeScale::Caption)).color(theme.ink_tertiary));
                            if quick_chip(ui, theme, "volc.bigasr.auc_turbo") {
                                state.update_cloud_config(mode, |c| c.resource_id = "volc.bigasr.auc_turbo".to_string());
                            }
                        });
                    }

                    ui.horizontal(|ui| {
                        let show_itn = (mode == ASREngineMode::AliyunQwen && !AliyunQwenASRClient::uses_native_api(&cfg.model))
                            || mode == ASREngineMode::VolcengineDoubao
                            || mode == ASREngineMode::Deepgram;
                        if show_itn {
                            let mut itn = cfg.enable_itn;
                            let lbl = ui_text(if mode == ASREngineMode::Deepgram {
                                "启用智能格式与标点（smart_format）"
                            } else {
                                "启用云端数字与标点规整（ITN）"
                            });
                            if checkbox_row(ui, theme, &mut itn, &lbl, false).changed() {
                                state.update_cloud_config(mode, |c| c.enable_itn = itn);
                            }
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if secondary_button(ui, theme, &ui_text("恢复默认参数"), None).clicked() {
                                state.reset_cloud_config(mode);
                            }
                        });
                    });
                });
            }

            ui.add(
                egui::Label::new(
                    RichText::new(ui_text(
                        "提示：「检查配置」仅校验地址、授权与密钥是否填写，不会上传语音或产生 API 费用。个人词库与历史记录不会随在线请求外发。",
                    ))
                    .font(theme.font(TypeScale::Caption))
                    .color(theme.ink_tertiary),
                )
                .wrap(),
            );
        });
}

#[allow(clippy::too_many_arguments)]
fn secret_input_row(
    ui: &mut Ui,
    theme: &Theme,
    label: &str,
    placeholder: &str,
    is_saved: bool,
    draft: &mut String,
    width: f32,
    do_save: &mut bool,
    do_clear: &mut bool,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let lbl_w = 96.0;
        ui.allocate_ui(vec2(lbl_w, 30.0), |ui| {
            ui.label(RichText::new(label).font(theme.font(TypeScale::Action)).color(theme.ink_secondary));
        });
        let clear_w = if is_saved { 66.0 } else { 0.0 };
        let input_w = (width - lbl_w - 102.0 - clear_w - 24.0).max(160.0);
        let resp = styled_text_edit(ui, theme, draft, placeholder, true, input_w, None);
        let has_input = !draft.trim().is_empty();
        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && has_input {
            *do_save = true;
        }
        if primary_button_enabled(ui, theme, &ui_text("保存密钥"), None, has_input).clicked() {
            *do_save = true;
        }
        if is_saved && secondary_button(ui, theme, &ui_text("清除"), None).clicked() {
            *do_clear = true;
        }
    });
}

fn quick_chip(ui: &mut Ui, theme: &Theme, title: &str) -> bool {
    let mut st = ButtonStyle::secondary(theme);
    st.radius = 255;
    st.scale = TypeScale::Caption;
    st.min_height = 24.0;
    st.pad_x = 9.0;
    styled_button(ui, theme, title, None, None, st, true).clicked()
}

fn render_rewrite_section(ui: &mut Ui, theme: &Theme, state: &mut AppState, _width: f32) {
    section_card(ui, theme, 18, |ui| {
        let iw = ui.available_width();
        ui.spacing_mut().item_spacing.y = 14.0;

        ui.horizontal(|ui| {
            draw_icon(ui, Icon::Sparkles, 17.0, theme.ink);
            ui.label(
                RichText::new(ui_text("口语润色（后处理）"))
                    .font(theme.font_bold(TypeScale::Editor))
                    .color(theme.ink),
            );
        });

        let half = (iw - 12.0) * 0.5;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            for mode in RewriteEngineMode::ALL {
                let active = state.settings.rewrite_mode == mode;
                let r = Frame::new()
                    .fill(if active { with_alpha(theme.accent_soft, 0.6) } else { with_alpha(theme.surface_subtle, 0.65) })
                    .stroke(Stroke::new(1.0_f32, if active { theme.accent_border } else { theme.border }))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_min_size(vec2(half - 24.0, 68.0));
                        ui.set_max_width(half - 24.0);
                        ui.horizontal(|ui| {
                            draw_icon(
                                ui,
                                if active { Icon::CheckCircle } else { Icon::CircleOutline },
                                16.0,
                                if active { theme.accent } else { theme.ink_tertiary },
                            );
                            ui.label(RichText::new(mode.title()).font(theme.font_bold(TypeScale::Body)).color(theme.ink));
                        });
                        ui.add(egui::Label::new(RichText::new(mode.subtitle()).font(theme.font(TypeScale::Note)).color(theme.ink_secondary)).wrap());
                    })
                    .response
                    .interact(Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                if r.clicked() {
                    state.settings.rewrite_mode = mode;
                    state.persist_settings();
                }
            }
        });

        if state.settings.rewrite_mode == RewriteEngineMode::OpenAICompatibleLLM {
            let mut allow = state.settings.allow_external_text_polish;
            if checkbox_row(
                ui,
                theme,
                &mut allow,
                &ui_text("明确允许向非本机 LLM 接口发送转写文本（仅文本，不含音频）"),
                false,
            )
            .changed()
            {
                state.settings.allow_external_text_polish = allow;
                state.persist_settings();
            }

            ui.label(
                RichText::new(ui_text(
                    "Chat Completions 地址（支持本机 Ollama 如 http://127.0.0.1:11434/v1/chat/completions）",
                ))
                .font(theme.font(TypeScale::Note))
                .color(theme.ink_secondary),
            );
            let mut ep = state.settings.remote_llm_endpoint.clone();
            if styled_text_edit(ui, theme, &mut ep, "https://...", false, iw, None).changed() {
                if state.settings.set_remote_llm_endpoint(ep).is_ok() {
                    state.persist_settings();
                }
            }

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                ui.vertical(|ui| {
                    ui.label(RichText::new(ui_text("模型名（如 qwen-turbo）")).font(theme.font(TypeScale::Note)).color(theme.ink_secondary));
                    if styled_text_edit(ui, theme, &mut state.settings.remote_llm_model, "qwen-turbo", false, half, None).changed() {
                        state.persist_settings();
                    }
                });
                ui.vertical(|ui| {
                    ui.label(RichText::new(ui_text("API Key 环境变量名")).font(theme.font(TypeScale::Note)).color(theme.ink_secondary));
                    if styled_text_edit(ui, theme, &mut state.settings.remote_llm_key_env_var, "DASHSCOPE_API_KEY", false, half, None).changed() {
                        state.persist_settings();
                    }
                });
            });
            ui.add(
                egui::Label::new(
                    RichText::new(ui_text(
                        "更换外部地址后，请重新填写环境变量名并授权。未授权、超时或在隐私应用中听写时，使用本地规则。",
                    ))
                    .font(theme.font(TypeScale::Note))
                    .color(theme.ink_tertiary),
                )
                .wrap(),
            );
        }

        hairline_divider(ui, theme.border);
        render_private_apps_editor(ui, theme, state);
    });
}

pub fn render_private_apps_editor(ui: &mut Ui, theme: &Theme, state: &mut AppState) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(ui_text("隐私应用强制本地列表（仅本机识别和规则整理，不记录历史）"))
                    .font(theme.font(TypeScale::Action))
                    .color(theme.ink_secondary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut rs = ButtonStyle::ghost(theme);
                rs.scale = TypeScale::Caption;
                rs.min_height = 24.0;
                if styled_button(ui, theme, &ui_text("恢复默认"), None, None, rs, true).clicked() {
                    state.settings.private_app_bundle_ids = default_private_apps();
                    state.persist_settings();
                }
            });
        });

        let mut remove_idx: Option<usize> = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for (idx, bid) in state.settings.private_app_bundle_ids.iter().enumerate() {
                let resp = Frame::new()
                    .fill(theme.surface_subtle)
                    .stroke(Stroke::new(1.0_f32, theme.border))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            draw_icon(ui, Icon::Lock, 11.0, theme.ink_secondary);
                            ui.label(RichText::new(bid).font(theme.font(TypeScale::Caption)).color(theme.ink_secondary));
                            let x = ui
                                .add(egui::Label::new(RichText::new("×").font(theme.font(TypeScale::Caption)).color(theme.ink_tertiary)).sense(Sense::click()))
                                .on_hover_cursor(CursorIcon::PointingHand);
                            if x.clicked() {
                                remove_idx = Some(idx);
                            }
                        });
                    })
                    .response;
                let _ = resp;
            }
        });
        if let Some(i) = remove_idx {
            state.settings.private_app_bundle_ids.remove(i);
            state.persist_settings();
        }

        ui.horizontal(|ui| {
            let add_w = (ui.available_width() - 88.0).clamp(160.0, 280.0);
            styled_text_edit(
                ui,
                theme,
                &mut state.new_private_app_draft,
                &ui_text("添加进程名（如 keepass.exe）"),
                false,
                add_w,
                None,
            );
            let can_add = !state.new_private_app_draft.trim().is_empty();
            let mut st = ButtonStyle::secondary(theme);
            st.min_height = 30.0;
            if styled_button(ui, theme, &ui_text("添加"), Some(Icon::Plus), None, st, can_add).clicked() {
                let next = state.new_private_app_draft.trim().to_string();
                if !next.is_empty()
                    && !state
                        .settings
                        .private_app_bundle_ids
                        .iter()
                        .any(|b| b.eq_ignore_ascii_case(&next))
                {
                    state.settings.private_app_bundle_ids.push(next);
                    state.persist_settings();
                }
                state.new_private_app_draft.clear();
            }
        });
    });
}
