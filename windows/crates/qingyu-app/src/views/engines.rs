use egui::{
    vec2, Align, Color32, CornerRadius, CursorIcon, Frame, Layout, Margin, Rect, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use qingyu_core::{
    default_private_apps, is_bundle_identifier, normalize_private_app_entry,
    private_app_display_order, ui_text, ui_text_fmt, ASREngineMode, AliyunQwenASRClient,
    CredentialStorageMode, EngineLocation, LocalQwenASRClient, RewritePreset, RewritePresetCatalog,
    RewriteTriggerMode, SecretSlot, VolcengineAuthMode,
};
use qingyu_platform::open_url;

use crate::icons::{draw_icon, icon_for_provider, paint_icon, Icon};
use crate::local_setup::render_local_setup;
use crate::state::AppState;
use crate::theme::{with_alpha, Theme, TypeScale};
use crate::widgets::{
    centered_row, checkbox_row, compact_switch, disclosure_header, extract_host, hairline_divider,
    is_loopback_host, page_header, pill_size, pill_tag, primary_button_enabled, removable_chip,
    secondary_button, section_card, segmented_control, split_row, styled_button, styled_text_edit,
    text_width, wrapped_height, ButtonStyle,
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

                page_header(
                    ui,
                    theme,
                    &ui_text("识别与润色引擎"),
                    &ui_text("本地免费离线与主流在线识别自由切换。密钥仅存于本机钥匙串、内存或环境变量，绝不写入配置文件。"),
                    |ui| {
                        if secondary_button(ui, theme, &ui_text("快速上手向导"), Some(Icon::Sparkles)).clicked() {
                            state.onboarding_step = 0;
                            state.show_onboarding = true;
                        }
                    },
                );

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
                        // All cards are as tall as the longest summary needs, so none is cut off.
                        let summary_font = theme.font(TypeScale::Caption);
                        let summary_h = providers
                            .iter()
                            .map(|&m| wrapped_height(ui, &compact_summary(state, m), summary_font.clone(), card_w - 22.0))
                            .fold(0.0_f32, f32::max);
                        let two_lines = wrapped_height(ui, "Ag\nAg", summary_font, f32::INFINITY);
                        let card_h = if theme.large_text { 148.0 } else { 134.0 } + (summary_h - two_lines).ceil();
                        for row_chunk in providers.chunks(cols) {
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for &mode in row_chunk {
                                    if cloud_provider_card(ui, theme, state, mode, vec2(card_w, card_h)) {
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
            ui.style_mut().interaction.selectable_labels = false;
            ui.set_width(width - 26.0);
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
    size: Vec2,
) -> bool {
    let active = state.settings.asr_mode == mode;
    let ready = state.is_provider_quick_ready(mode);
    let summary = compact_summary(state, mode);

    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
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
            let iw = width - 30.0;
            ui.set_width(iw);
            ui.spacing_mut().item_spacing.y = 12.0;

            // Title row
            let console_link = |ui: &mut Ui, state: &mut AppState, url: &str| {
                let r = ui
                    .horizontal(|ui| {
                        ui.style_mut().interaction.selectable_labels = false;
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
            };
            let mut link_below = false;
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
                    let link_w = text_width(ui, &mode.console_label(), theme.font(TypeScale::Action)) + 18.0;
                    link_below = link_w > ui.available_width();
                    if !link_below {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| console_link(ui, state, url));
                    }
                }
            });
            if let Some(url) = mode.console_url().filter(|_| link_below) {
                console_link(ui, state, url);
            }

            if !is_loopback_custom {
                // Consent strip
                Frame::new()
                    .fill(if consented { theme.surface } else { with_alpha(theme.warning_soft, 0.72) })
                    .stroke(Stroke::new(1.0_f32, if consented { theme.border } else { theme.warning_border }))
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(iw - 22.0);
                        let recipient = state.upload_recipient(mode);
                        let lbl = ui_text_fmt("允许向「{0}」上传音频", &[&recipient]);
                        let tag = ui_text("隐私应用仍强制本机");
                        let tag_size = pill_size(ui, theme, &tag, true);
                        // The recipient must stay readable in full: it is what the user agrees to.
                        split_row(
                            ui,
                            tag_size,
                            |ui, w| wrapped_height(ui, &lbl, theme.font_bold(TypeScale::Action), w - 26.0),
                            |ui| {
                                if checkbox_row(ui, theme, &mut consented, &lbl, true).changed() {
                                    state.set_upload_consent(consented, mode);
                                }
                            },
                            |ui| {
                                pill_tag(
                                    ui,
                                    theme,
                                    &tag,
                                    theme.success,
                                    theme.success_soft,
                                    Color32::TRANSPARENT,
                                    Some(Icon::Shield),
                                );
                            },
                        );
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
                        centered_row(ui, iw, 36.0, |ui| {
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
                    centered_row(ui, iw, 36.0, |ui| {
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

                    if mode == ASREngineMode::VolcengineDoubao {
                        let mut ddc = cfg.enable_ddc;
                        if checkbox_row(
                            ui,
                            theme,
                            &mut ddc,
                            &ui_text("启用豆包语义顺滑（enable_ddc，会直接去除原文中的停顿词与重复）"),
                            false,
                        )
                        .changed()
                        {
                            state.update_cloud_config(mode, |c| c.enable_ddc = ddc);
                        }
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
    let save_label = ui_text("保存密钥");
    let clear_label = ui_text("清除");
    centered_row(ui, width, 38.0, |ui| {
        const GAP: f32 = 8.0;
        ui.spacing_mut().item_spacing.x = GAP;
        ui.label(RichText::new(label).font(theme.font(TypeScale::Action)).color(theme.ink_secondary));
        // The buttons end exactly at the right edge, whatever the language and text size.
        let save_w = text_width(ui, &save_label, theme.font_bold(TypeScale::Action)) + 2.0 * ButtonStyle::primary(theme).pad_x;
        let clear_w = if is_saved {
            text_width(ui, &clear_label, theme.font(TypeScale::Action)) + 2.0 * ButtonStyle::secondary(theme).pad_x + GAP
        } else {
            0.0
        };
        let input_w = (ui.available_width() - save_w - clear_w - GAP).max(160.0);
        let resp = styled_text_edit(ui, theme, draft, placeholder, true, input_w, None);
        let has_input = !draft.trim().is_empty();
        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && has_input {
            *do_save = true;
        }
        if primary_button_enabled(ui, theme, &save_label, None, has_input).clicked() {
            *do_save = true;
        }
        if is_saved && secondary_button(ui, theme, &clear_label, None).clicked() {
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
    let catalog = RewritePresetCatalog::shared();
    let active_preset = state.settings.active_rewrite_preset();
    let active_id = active_preset.id.clone();
    let cfg = state.settings.rewrite_config(Some(&active_id));
    let is_configured = state.is_rewrite_configured_cached(Some(&active_id), Some(&cfg));

    section_card(ui, theme, 18, |ui| {
        let iw = ui.available_width();
        ui.spacing_mut().item_spacing.y = 14.0;

        let title_txt = ui_text("AI 后端润色（后处理）");
        let toggle_txt = ui_text("启用 AI 后端润色");
        let (badge_txt, badge_fg, badge_bg) = if state.settings.ai_polish_enabled {
            if is_configured {
                (ui_text("已开启"), theme.success, theme.success_soft)
            } else {
                (ui_text("待配置"), theme.warning, theme.warning_soft)
            }
        } else {
            (ui_text("默认关闭"), theme.ink_secondary, theme.surface_subtle)
        };
        let title_w = text_width(ui, &title_txt, theme.font_bold(TypeScale::Editor));
        let badge_w = pill_size(ui, theme, &badge_txt, false).x;
        let toggle_w = text_width(ui, &toggle_txt, theme.font_bold(TypeScale::Body)) + 48.0;
        let fits_single_row = iw >= title_w + badge_w + toggle_w + 56.0;

        let hdr_resp = if fits_single_row {
            ui.horizontal(|ui| {
                draw_icon(ui, Icon::Sparkles, 17.0, theme.ink);
                ui.label(
                    RichText::new(&title_txt)
                        .font(theme.font_bold(TypeScale::Editor))
                        .color(theme.ink),
                );
                pill_tag(ui, theme, &badge_txt, badge_fg, badge_bg, Color32::TRANSPARENT, None);

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let mut enabled = state.settings.ai_polish_enabled;
                    if compact_switch(ui, theme, "engines_ai_polish_sw", &mut enabled).changed() {
                        state.toggle_ai_polish(enabled);
                    }
                    ui.label(
                        RichText::new(&toggle_txt)
                            .font(theme.font_bold(TypeScale::Body))
                            .color(theme.ink),
                    );
                });
            })
            .response
        } else {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.horizontal_wrapped(|ui| {
                    draw_icon(ui, Icon::Sparkles, 17.0, theme.ink);
                    ui.label(
                        RichText::new(&title_txt)
                            .font(theme.font_bold(TypeScale::Editor))
                            .color(theme.ink),
                    );
                    pill_tag(ui, theme, &badge_txt, badge_fg, badge_bg, Color32::TRANSPARENT, None);
                });
                ui.horizontal(|ui| {
                    let mut enabled = state.settings.ai_polish_enabled;
                    if compact_switch(ui, theme, "engines_ai_polish_sw", &mut enabled).changed() {
                        state.toggle_ai_polish(enabled);
                    }
                    ui.label(
                        RichText::new(&toggle_txt)
                            .font(theme.font_bold(TypeScale::Body))
                            .color(theme.ink),
                    );
                });
            })
            .response
        };
        if state.scroll_to_rewrite_pending {
            state.scroll_to_rewrite_pending = false;
            hdr_resp.scroll_to_me(Some(Align::TOP));
        }

        ui.add(
            egui::Label::new(
                RichText::new(ui_text(
                    "关闭时 100% 保持本机规则整理（毫秒级）；开启后按下方条件自动触发轻量整理（默认仅长语音，也可选「全部」对每句润色）。每个预设独立保存配置，切换不会丢失。",
                ))
                .font(theme.font(TypeScale::Note))
                .color(theme.ink_secondary),
            )
            .wrap(),
        );

        // Threshold + direct timeout budget
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.label(
                RichText::new(ui_text("自动触发条件"))
                    .font(theme.font(TypeScale::Action))
                    .color(theme.ink_secondary),
            );
            {
                let selected = state.settings.rewrite_trigger_mode == RewriteTriggerMode::Always;
                let lbl = ui_text("全部（每句）");
                let mut st = if selected {
                    ButtonStyle::primary(theme)
                } else {
                    ButtonStyle::subtle(theme)
                };
                st.radius = 255;
                st.scale = TypeScale::Caption;
                st.min_height = 26.0;
                st.pad_x = 10.0;
                st.border = Color32::TRANSPARENT;
                if styled_button(ui, theme, &lbl, None, None, st, true).clicked() {
                    state.settings.rewrite_trigger_mode = RewriteTriggerMode::Always;
                    state.persist_settings();
                }
            }
            for chars in [40_usize, 60, 100] {
                let selected = state.settings.rewrite_trigger_mode == RewriteTriggerMode::Chars
                    && state.settings.rewrite_min_chars == chars;
                let lbl = if chars == 60 {
                    ui_text("≥ 60 字（默认）")
                } else {
                    ui_text_fmt("≥ {0} 字", &[&chars.to_string()])
                };
                let mut st = if selected {
                    ButtonStyle::primary(theme)
                } else {
                    ButtonStyle::subtle(theme)
                };
                st.radius = 255;
                st.scale = TypeScale::Caption;
                st.min_height = 26.0;
                st.pad_x = 10.0;
                st.border = Color32::TRANSPARENT;
                if styled_button(ui, theme, &lbl, None, None, st, true).clicked() {
                    state.settings.rewrite_trigger_mode = RewriteTriggerMode::Chars;
                    state.settings.rewrite_min_chars = chars;
                    state.persist_settings();
                }
            }
            for secs in [10_u32, 15] {
                let selected = state.settings.rewrite_trigger_mode == RewriteTriggerMode::Duration
                    && state.settings.rewrite_min_duration_seconds == secs;
                let lbl = ui_text_fmt("≥ {0} 秒语音", &[&secs.to_string()]);
                let mut st = if selected {
                    ButtonStyle::primary(theme)
                } else {
                    ButtonStyle::subtle(theme)
                };
                st.radius = 255;
                st.scale = TypeScale::Caption;
                st.min_height = 26.0;
                st.pad_x = 10.0;
                st.border = Color32::TRANSPARENT;
                if styled_button(ui, theme, &lbl, None, None, st, true).clicked() {
                    state.settings.rewrite_trigger_mode = RewriteTriggerMode::Duration;
                    state.settings.rewrite_min_duration_seconds = secs;
                    state.persist_settings();
                }
            }
        });

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label(
                RichText::new(ui_text("直出等待上限"))
                    .font(theme.font(TypeScale::Action))
                    .color(theme.ink_secondary),
            );
            for sec in [1.5_f64, 2.5, 4.0] {
                let selected = (state.settings.rewrite_direct_timeout_seconds - sec).abs() < 0.1;
                let lbl = if (sec - 2.5).abs() < 0.1 {
                    ui_text("2.5 秒（默认）")
                } else {
                    ui_text_fmt("{0} 秒", &[&format!("{sec:.1}")])
                };
                let mut st = if selected {
                    ButtonStyle::primary(theme)
                } else {
                    ButtonStyle::subtle(theme)
                };
                st.radius = 255;
                st.scale = TypeScale::Caption;
                st.min_height = 26.0;
                st.pad_x = 10.0;
                st.border = Color32::TRANSPARENT;
                if styled_button(ui, theme, &lbl, None, None, st, true).clicked() {
                    state.settings.rewrite_direct_timeout_seconds = sec;
                    state.persist_settings();
                }
            }
        });

        ui.add(
            egui::Label::new(
                RichText::new(ui_text(
                    "可选「全部（每句）」、按字数（默认 60 字，约 12–15 秒口语）或按录音时长（10 / 15 秒以上）自动触发；按时长模式至少需 12 字以避开长时间静音，试写区无录音时长时自动按约 4 字/秒换算。代码场景与超过 1500 字不自动触发，直出超时先上规则版，晚到会提示「换成润色版」。",
                ))
                .font(theme.font(TypeScale::Caption))
                .color(theme.ink_tertiary),
            )
            .wrap(),
        );

        hairline_divider(ui, theme.border);

        // Online presets
        ui.label(
            RichText::new(ui_text("在线轻量模型（推荐，已默认关闭深度思考）"))
                .font(theme.font_bold(TypeScale::Note))
                .color(theme.ink_tertiary),
        );
        let online = catalog.online_presets();
        render_rewrite_preset_grid(ui, theme, state, &online, iw, "rw_online");

        // Local + Custom presets
        ui.label(
            RichText::new(ui_text("本机小模型（免 Key 离线 · 推荐 4B–9B）与自定义"))
                .font(theme.font_bold(TypeScale::Note))
                .color(theme.ink_tertiary),
        );
        let mut local_and_custom = catalog.local_presets();
        local_and_custom.push(catalog.custom_preset());
        render_rewrite_preset_grid(ui, theme, state, &local_and_custom, iw, "rw_local");

        // Active preset configuration panel
        let refreshed_cfg = state.settings.rewrite_config(Some(&state.settings.rewrite_preset_id));
        let refreshed_preset = state.settings.active_rewrite_preset();
        let refreshed_ready = state
            .is_rewrite_configured_cached(Some(&refreshed_preset.id), Some(&refreshed_cfg));
        render_rewrite_config_panel(ui, theme, state, refreshed_preset, &refreshed_cfg, refreshed_ready, iw);

        hairline_divider(ui, theme.border);
        render_private_apps_editor(ui, theme, state);
    });
}

fn render_rewrite_preset_grid(
    ui: &mut Ui,
    theme: &Theme,
    state: &mut AppState,
    presets: &[&RewritePreset],
    width: f32,
    id_salt: &str,
) {
    let min_card = if theme.large_text { 232.0 } else { 196.0 };
    let gap = 10.0;
    let cols = (((width + gap) / (min_card + gap)).floor() as usize).clamp(1, 4);
    let card_w = (width - gap * (cols as f32 - 1.0)) / cols as f32;
    let inner_w = (card_w - 20.0).max(60.0);
    let base_h = if theme.large_text { 78.0 } else { 70.0 };
    let row_heights: Vec<f32> = presets
        .chunks(cols)
        .map(|row| {
            row.iter()
                .map(|preset| {
                    let sub_h = wrapped_height(
                        ui,
                        &preset.localized_subtitle(),
                        theme.font(TypeScale::Caption),
                        inner_w,
                    );
                    (18.0 + 20.0 + sub_h + 6.0).ceil().max(base_h)
                })
                .fold(base_h, f32::max)
        })
        .collect();
    let mut picked: Option<String> = None;

    egui::Grid::new(id_salt)
        .num_columns(cols)
        .spacing(vec2(gap, gap))
        .show(ui, |ui| {
            for (idx, preset) in presets.iter().enumerate() {
                let card_h = row_heights[idx / cols];
                let active = state.settings.rewrite_preset_id == preset.id;
                let ready = state.is_rewrite_configured_cached(Some(&preset.id), None);
                let (rect, resp) = ui.allocate_exact_size(vec2(card_w, card_h), Sense::click());
                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                if ui.is_rect_visible(rect) {
                    let p = ui.painter();
                    let bg = if active {
                        with_alpha(theme.accent_soft, 0.55)
                    } else if resp.hovered() {
                        with_alpha(theme.surface_subtle, 0.9)
                    } else {
                        with_alpha(theme.surface_subtle, 0.6)
                    };
                    let stroke = if active { theme.accent_border } else { theme.border };
                    p.rect(
                        rect,
                        CornerRadius::same(10),
                        bg,
                        Stroke::new(1.0_f32, stroke),
                        StrokeKind::Inside,
                    );
                    let inner = rect.shrink2(vec2(10.0, 9.0));
                    paint_icon(
                        p,
                        Rect::from_min_size(inner.min, vec2(14.0, 14.0)),
                        if active { Icon::CheckCircle } else { Icon::CircleOutline },
                        if active { theme.accent } else { theme.ink_tertiary },
                    );
                    if ready {
                        p.circle_filled(
                            egui::pos2(inner.right() - 4.0, inner.top() + 7.0),
                            3.0,
                            theme.success,
                        );
                    }
                    let title_w = (inner.width() - 30.0).max(40.0);
                    let tg = p.layout_no_wrap(
                        preset.localized_title(),
                        theme.font_bold(TypeScale::Action),
                        theme.ink,
                    );
                    p.with_clip_rect(Rect::from_min_size(
                        egui::pos2(inner.left() + 20.0, inner.top() - 2.0),
                        vec2(title_w, 22.0),
                    ))
                    .galley(egui::pos2(inner.left() + 20.0, inner.top() - 1.0), tg, theme.ink);
                    let sg = p.layout(
                        preset.localized_subtitle(),
                        theme.font(TypeScale::Caption),
                        theme.ink_secondary,
                        inner.width(),
                    );
                    p.with_clip_rect(Rect::from_min_max(
                        egui::pos2(inner.left(), inner.top() + 20.0),
                        inner.max,
                    ))
                    .galley(egui::pos2(inner.left(), inner.top() + 20.0), sg, theme.ink_secondary);
                }
                if resp.clicked() {
                    picked = Some(preset.id.clone());
                }
                if (idx + 1) % cols == 0 {
                    ui.end_row();
                }
            }
        });
    if let Some(pid) = picked {
        state.select_rewrite_preset(&pid);
    }
}

fn render_rewrite_config_panel(
    ui: &mut Ui,
    theme: &Theme,
    state: &mut AppState,
    preset: &RewritePreset,
    cfg: &qingyu_core::RewriteProviderConfig,
    is_configured: bool,
    outer_w: f32,
) {
    let pid = preset.id.clone();
    let effective_ep = state.settings.effective_rewrite_endpoint(Some(&pid), Some(cfg));
    let is_local = qingyu_core::EngineEndpoint::parse_allowed(&effective_ep)
        .map(|u| qingyu_core::EngineEndpoint::loopback(&u))
        .unwrap_or_else(|| preset.is_local && cfg.endpoint.trim().is_empty());
    let has_own_key = state.has_configured_llm_secret(&pid);

    Frame::new()
        .fill(with_alpha(theme.surface_subtle, 0.45))
        .stroke(Stroke::new(1.0_f32, theme.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            let iw = (outer_w - 28.0).max(200.0);
            ui.set_width(iw);
            ui.spacing_mut().item_spacing.y = 10.0;

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(preset.localized_title())
                        .font(theme.font_bold(TypeScale::Section))
                        .color(theme.ink),
                );
                pill_tag(
                    ui,
                    theme,
                    &ui_text(if is_configured { "已就绪" } else { "待配置" }),
                    if is_configured { theme.success } else { theme.warning },
                    if is_configured { theme.success_soft } else { theme.warning_soft },
                    Color32::TRANSPARENT,
                    None,
                );
                if let (Some(url), Some(lbl)) = (&preset.console_url, preset.localized_console_label()) {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let mut ls = ButtonStyle::ghost(theme);
                        ls.fg = theme.accent;
                        ls.scale = TypeScale::Caption;
                        ls.min_height = 24.0;
                        if styled_button(ui, theme, &lbl, Some(Icon::ExternalLink), None, ls, true).clicked() {
                            let _ = open_url(url);
                        }
                    });
                }
            });

            // Local port probe
            if preset.probe.is_some() {
                ui.horizontal_wrapped(|ui| {
                    let lbl = ui_text(if state.is_probing_local_llm {
                        "探测中…"
                    } else {
                        "探测本机服务"
                    });
                    if secondary_button(ui, theme, &lbl, Some(Icon::Search)).clicked()
                        && !state.is_probing_local_llm
                    {
                        state.probe_local_llm_models(&pid);
                    }
                    if let Some(ref probe) = state.local_llm_probe_result {
                        ui.label(
                            RichText::new(&probe.detail)
                                .font(theme.font(TypeScale::Caption))
                                .color(if probe.reachable { theme.success } else { theme.warning }),
                        );
                    }
                });
                if let Some(models) = state.local_llm_probe_result.as_ref().map(|p| p.models.clone()) {
                    if !models.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(ui_text("已安装模型："))
                                    .font(theme.font(TypeScale::Caption))
                                    .color(theme.ink_tertiary),
                            );
                            for m in models {
                                if quick_chip(ui, theme, &m) {
                                    state.update_rewrite_config(&pid, |c| c.model = m.clone());
                                }
                            }
                        });
                    }
                }
            }

            // Model field + suggested chips
            ui.label(
                RichText::new(ui_text("模型名"))
                    .font(theme.font(TypeScale::Note))
                    .color(theme.ink_secondary),
            );
            let mut model_val = cfg.model.clone();
            if styled_text_edit(ui, theme, &mut model_val, &preset.default_model, false, iw, None).changed() {
                state.update_rewrite_config(&pid, |c| c.model = model_val);
            }
            if !preset.suggested_models.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(ui_text("常用模型："))
                            .font(theme.font(TypeScale::Caption))
                            .color(theme.ink_tertiary),
                    );
                    for m in &preset.suggested_models {
                        if quick_chip(ui, theme, m) {
                            state.update_rewrite_config(&pid, |c| c.model = m.clone());
                        }
                    }
                });
            }
            if let Some(note) = preset.localized_model_note().filter(|s| !s.is_empty()) {
                Frame::new()
                    .fill(with_alpha(theme.surface, 0.72))
                    .stroke(Stroke::new(1.0_f32, theme.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(10, 7))
                    .show(ui, |ui| {
                        let note_w = (iw - 20.0).max(120.0);
                        ui.set_width(note_w);
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.vertical(|ui| {
                                ui.add_space(1.5);
                                draw_icon(ui, Icon::Info, 13.0, theme.accent);
                            });
                            ui.add(
                                egui::Label::new(
                                    RichText::new(note)
                                        .font(theme.font(TypeScale::Caption))
                                        .color(theme.ink_secondary),
                                )
                                .wrap(),
                            );
                        });
                    });
            }

            // Online credentials
            if !is_local {
                if let Some(asr_mode) = preset.reusable_asr() {
                    let asr_has = state
                        .pipeline
                        .resolve_credentials(asr_mode, None, true)
                        .has_primary;
                    let mut reuse = cfg.reuse_asr_key;
                    let short = asr_mode.short_title();
                    let lbl = if asr_has {
                        ui_text_fmt("复用已保存的 {0} 语音识别 Key（已检测到）", &[&short])
                    } else {
                        ui_text_fmt("复用已保存的 {0} 语音识别 Key（暂未配置）", &[&short])
                    };
                    if checkbox_row(ui, theme, &mut reuse, &lbl, false).changed() {
                        state.update_rewrite_config(&pid, |c| c.reuse_asr_key = reuse);
                    }
                }

                if !(cfg.reuse_asr_key && preset.reusable_asr().is_some()) {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(ui_text("密钥存放方式"))
                                .font(theme.font(TypeScale::Action))
                                .color(theme.ink_secondary),
                        );
                        let mut storage = cfg.credential_mode;
                        let items: Vec<(CredentialStorageMode, String)> = CredentialStorageMode::ALL
                            .into_iter()
                            .map(|m| (m, m.title()))
                            .collect();
                        if segmented_control(ui, theme, &mut storage, &items, 344.0, 32.0) {
                            state.llm_key_draft.clear();
                            state.update_rewrite_config(&pid, |c| c.credential_mode = storage);
                            state.refresh_llm_secret_presence(&pid);
                        }
                    });

                    if cfg.credential_mode == CredentialStorageMode::Environment {
                        ui.label(
                            RichText::new(ui_text("API Key 环境变量名"))
                                .font(theme.font(TypeScale::Note))
                                .color(theme.ink_secondary),
                        );
                        let mut env_name = cfg.api_key_env_var.clone();
                        if styled_text_edit(ui, theme, &mut env_name, &preset.env_var, false, iw, None).changed() {
                            state.update_rewrite_config(&pid, |c| c.api_key_env_var = env_name);
                        }
                    } else {
                        let placeholder = if has_own_key {
                            ui_text("已保存（输入新密钥可覆盖）")
                        } else {
                            ui_text_fmt("粘贴 {0} API Key", &[&preset.localized_short_title()])
                        };
                        let mut do_save = false;
                        let mut do_clear = false;
                        secret_input_row(
                            ui,
                            theme,
                            "API Key",
                            &placeholder,
                            has_own_key,
                            &mut state.llm_key_draft,
                            iw,
                            &mut do_save,
                            &mut do_clear,
                        );
                        if do_save {
                            let val = state.llm_key_draft.clone();
                            if state.save_llm_secret(&val, &pid) {
                                state.llm_key_draft.clear();
                            }
                        } else if do_clear {
                            state.llm_key_draft.clear();
                            state.clear_llm_secret(&pid);
                        }
                    }
                }
            }

            if pid == "custom" {
                ui.label(
                    RichText::new(ui_text("Chat Completions 接口地址"))
                        .font(theme.font(TypeScale::Note))
                        .color(theme.ink_secondary),
                );
                let mut ep = cfg.endpoint.clone();
                if styled_text_edit(ui, theme, &mut ep, "https://...", false, iw, None).changed() {
                    state.update_rewrite_config(&pid, |c| c.endpoint = ep);
                }
            }

            let mut disable_think = cfg.disable_thinking;
            if checkbox_row(
                ui,
                theme,
                &mut disable_think,
                &ui_text("关闭深度思考（推荐，响应更快）"),
                false,
            )
            .changed()
            {
                state.update_rewrite_config(&pid, |c| c.disable_thinking = disable_think);
            }

            disclosure_header(
                ui,
                theme,
                &mut state.rewrite_show_advanced,
                &ui_text("高级参数（接口地址 / extraBody JSON）"),
            );
            if state.rewrite_show_advanced {
                if pid != "custom" {
                    ui.label(
                        RichText::new(ui_text("Chat Completions 接口地址"))
                            .font(theme.font(TypeScale::Note))
                            .color(theme.ink_secondary),
                    );
                    let mut ep = cfg.endpoint.clone();
                    if styled_text_edit(ui, theme, &mut ep, &preset.endpoint, false, iw, None).changed() {
                        state.update_rewrite_config(&pid, |c| c.endpoint = ep);
                    }
                }
                ui.label(
                    RichText::new(ui_text("额外请求体 JSON（可选，例如 {\"top_p\": 0.9}）"))
                        .font(theme.font(TypeScale::Note))
                        .color(theme.ink_secondary),
                );
                let mut extra = cfg.extra_body_json.clone();
                if styled_text_edit(ui, theme, &mut extra, "{\"top_p\": 0.9}", false, iw, None).changed() {
                    state.update_rewrite_config(&pid, |c| c.extra_body_json = extra);
                }
                if secondary_button(ui, theme, &ui_text("恢复当前预设默认"), None).clicked() {
                    let def = preset.default_config();
                    state.update_rewrite_config(&pid, |c| *c = def);
                }
            }

            // Test connection
            ui.horizontal_wrapped(|ui| {
                let lbl = ui_text(if state.is_testing_rewrite {
                    "试跑中…"
                } else {
                    "测试连接（真实口语试跑）"
                });
                if primary_button_enabled(
                    ui,
                    theme,
                    &lbl,
                    Some(Icon::Sparkles),
                    !state.is_testing_rewrite && is_configured,
                )
                .clicked()
                {
                    state.test_rewrite_connection();
                }
                if let Some(ref outcome) = state.rewrite_test_outcome {
                    let txt = if outcome.ok {
                        if outcome.model.is_empty() {
                            ui_text_fmt("成功 · {0} ms", &[&outcome.latency_ms.to_string()])
                        } else {
                            ui_text_fmt(
                                "成功 · {0} · {1} ms",
                                &[&outcome.model, &outcome.latency_ms.to_string()],
                            )
                        }
                    } else {
                        outcome.error_message.clone().unwrap_or_else(|| ui_text("测试失败"))
                    };
                    let color = if !outcome.ok {
                        theme.danger
                    } else if outcome.quality_note.is_some() {
                        theme.warning
                    } else {
                        theme.success
                    };
                    ui.label(
                        RichText::new(txt)
                            .font(theme.font_bold(TypeScale::Caption))
                            .color(color),
                    );
                }
            });

            if let Some(ref outcome) = state.rewrite_test_outcome {
                if outcome.ok {
                    Frame::new()
                        .fill(theme.surface)
                        .stroke(Stroke::new(1.0_f32, theme.border))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width((iw - 20.0).max(160.0));
                            ui.spacing_mut().item_spacing.y = 6.0;
                            if let Some(ref note) = outcome.quality_note {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(ui_text_fmt(
                                            "提示：连接成功，但结果会被退回规则版（{0}）。",
                                            &[note],
                                        ))
                                        .font(theme.font_bold(TypeScale::Caption))
                                        .color(theme.warning),
                                    )
                                    .wrap(),
                                );
                            }
                            if outcome.thinking_detected {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(ui_text(
                                            "提示：检测到模型仍返回了思考内容，建议在高级参数中核对关思考字段。",
                                        ))
                                        .font(theme.font(TypeScale::Caption))
                                        .color(theme.warning),
                                    )
                                    .wrap(),
                                );
                            }
                            if outcome.thinking_patch_dropped {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(ui_text(
                                            "提示：该接口拒绝了默认关思考参数，已自动去掉并记住。",
                                        ))
                                        .font(theme.font(TypeScale::Caption))
                                        .color(theme.ink_secondary),
                                    )
                                    .wrap(),
                                );
                            }
                            ui.add(
                                egui::Label::new(
                                    RichText::new(ui_text_fmt("示例原文：{0}", &[&outcome.sample_input]))
                                        .font(theme.font(TypeScale::Caption))
                                        .color(theme.ink_tertiary),
                                )
                                .wrap(),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(ui_text_fmt("润色结果：{0}", &[&outcome.sample_output]))
                                        .font(theme.font(TypeScale::Note))
                                        .color(theme.ink),
                                )
                                .wrap(),
                            );
                        });
                }
            }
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
            ui.spacing_mut().item_spacing = vec2(6.0, 7.0);
            let apps = &state.settings.private_app_bundle_ids;
            for idx in private_app_display_order(apps) {
                let app = &apps[idx];
                // Bundle identifiers come from macOS and never match here, so they stay in the background.
                if removable_chip(ui, theme, Icon::Lock, app, is_bundle_identifier(app)) {
                    remove_idx = Some(idx);
                }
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
                if let Some(next) = normalize_private_app_entry(&state.new_private_app_draft) {
                    if !state.settings.is_private_app(&next) {
                        state.settings.private_app_bundle_ids.push(next);
                        state.persist_settings();
                    }
                }
                state.new_private_app_draft.clear();
            }
        });
    });
}
