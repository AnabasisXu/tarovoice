use egui::{
    vec2, Align, Color32, CornerRadius, CursorIcon, Frame, Layout, Margin, RichText, ScrollArea,
    Sense, Stroke, StrokeKind, Ui,
};
use qingyu_core::{
    ui_text, ui_text_fmt, AppPalette, ChineseFormatter, CommitStyle, RewriteEngineMode, SceneMode,
};

use crate::icons::{draw_icon, icon_for_scene, Icon};
use crate::state::AppState;
use crate::theme::{with_alpha, Theme, TypeScale};
use crate::views::engines::render_private_apps_editor;
use crate::widgets::{checkbox_row, compact_switch, hairline_divider, pill_tag, section_card, styled_text_edit};

const SAMPLE_RAW: &str = "嗯，那个，我们今天把电脑上的原型跑通,不对,是先用Qwen 3 ASR测一下延迟!第一，响应够快。第二，支持中文排版。";

pub fn render(ui: &mut Ui, theme: &Theme, state: &mut AppState) {
    ScrollArea::vertical()
        .id_salt("modes_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            Frame::new().inner_margin(Margin::same(24)).show(ui, |ui| {
                let w = ui.available_width().max(560.0);
                ui.set_width(w);
                ui.spacing_mut().item_spacing.y = 18.0;

                // Header
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.label(
                        RichText::new(ui_text("场景与排版"))
                            .font(theme.font_bold(TypeScale::Title))
                            .color(theme.ink),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(ui_text(
                                "按当前前台应用自动切换中文语气与标点，并精细控制混排空格、口水词与分点规则。",
                            ))
                            .font(theme.font(TypeScale::Body))
                            .color(theme.ink_secondary),
                        )
                        .wrap(),
                    );
                });

                // 1. Palette selector
                section_card(ui, theme, 18, |ui| {
                    let iw = ui.available_width();
                    ui.spacing_mut().item_spacing.y = 10.0;
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(ui_text("外观配色（TaroBird 系列）")).font(theme.font_bold(TypeScale::Section)).color(theme.ink));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new(ui_text("默认跟随 TaroBird 黑白 · 浅暖灰，深浅色随系统")).font(theme.font(TypeScale::Note)).color(theme.ink_tertiary));
                        });
                    });
                    let cols = if theme.large_text && iw < 760.0 { 2 } else { 4 };
                    let gap = 10.0;
                    let cw = ((iw - gap * (cols - 1) as f32) / cols as f32).max(150.0);
                    for chunk in AppPalette::ALL.chunks(cols) {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for &p in chunk {
                                let (rail, accent) = Theme::swatch_pair(p);
                                let active = state.settings.palette == p;
                                let r = Frame::new()
                                    .fill(if active { theme.accent_soft } else { with_alpha(theme.surface_subtle, 0.65) })
                                    .stroke(Stroke::new(1.0_f32, if active { theme.accent_border } else { theme.border }))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(Margin::same(10))
                                    .show(ui, |ui| {
                                        let iw = cw - 20.0;
                                        ui.vertical(|ui| {
                                            ui.set_min_size(vec2(iw, 38.0));
                                            ui.set_max_width(iw);
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 10.0;
                                                let (sr, _) = ui.allocate_exact_size(vec2(30.0, 26.0), Sense::hover());
                                                ui.painter().rect_filled(sr, CornerRadius::same(7), rail);
                                                ui.painter().rect_stroke(sr, CornerRadius::same(7), Stroke::new(0.8_f32, theme.border), StrokeKind::Inside);
                                                ui.painter().circle_filled(sr.center(), 6.0, accent);
                                                ui.vertical(|ui| {
                                                    let title = if p == AppPalette::MonoWarmGray { ui_text("浅暖灰") } else { p.title() };
                                                    let sub = if p == AppPalette::MonoWarmGray { ui_text("默认") } else { p.subtitle() };
                                                    ui.label(RichText::new(title).font(theme.font_bold(TypeScale::Action)).color(theme.ink));
                                                    ui.label(RichText::new(sub).font(theme.font(TypeScale::Caption)).color(theme.ink_tertiary));
                                                });
                                                if active {
                                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                        draw_icon(ui, Icon::CheckCircle, 15.0, theme.accent);
                                                    });
                                                }
                                            });
                                        });
                                    })
                                    .response
                                    .interact(Sense::click())
                                    .on_hover_cursor(CursorIcon::PointingHand);
                                if r.clicked() {
                                    state.settings.palette = p;
                                    state.persist_settings();
                                }
                            }
                        });
                    }
                });

                // 2. Scene cards (all 6)
                section_card(ui, theme, 18, |ui| {
                    let iw = ui.available_width();
                    ui.spacing_mut().item_spacing.y = 12.0;
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(ui_text("默认场景模式")).font(theme.font_bold(TypeScale::Section)).color(theme.ink));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let prev = state.settings.default_scene;
                            egui::ComboBox::from_id_salt("modes_default_scene")
                                .width(140.0)
                                .selected_text(RichText::new(state.settings.default_scene.title()).font(theme.font(TypeScale::Action)))
                                .show_ui(ui, |ui| {
                                    for m in SceneMode::ALL {
                                        ui.selectable_value(&mut state.settings.default_scene, m, m.title());
                                    }
                                });
                            if state.settings.default_scene != prev {
                                state.persist_settings();
                            }
                        });
                    });

                    let cols = 3usize;
                    let gap = 10.0;
                    let cw = ((iw - gap * 2.0) / 3.0).max(170.0);
                    for chunk in SceneMode::ALL.chunks(cols) {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for &mode in chunk {
                                let selected = state.modes_preview_scene == mode;
                                let r = Frame::new()
                                    .fill(if selected { with_alpha(theme.accent_soft, 0.65) } else { with_alpha(theme.surface_subtle, 0.72) })
                                    .stroke(Stroke::new(1.0_f32, if selected { theme.accent_border } else { theme.border }))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(Margin::same(12))
                                    .show(ui, |ui| {
                                        let ciw = cw - 24.0;
                                        ui.allocate_ui_with_layout(vec2(ciw, 68.0), Layout::top_down(Align::LEFT), |ui| {
                                            ui.set_width(ciw);
                                            ui.set_max_width(ciw);
                                            ui.set_min_height(68.0);
                                            ui.spacing_mut().item_spacing.y = 6.0;
                                            ui.horizontal(|ui| {
                                                draw_icon(ui, icon_for_scene(mode), 15.0, if selected { theme.accent } else { theme.ink_secondary });
                                                ui.label(RichText::new(mode.title()).font(theme.font_bold(TypeScale::Body)).color(theme.ink));
                                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                    ui.label(
                                                        RichText::new(ui_text_fmt("首选：{0}", &[&mode.default_style().title()]))
                                                            .font(theme.font(TypeScale::Caption))
                                                            .color(theme.accent),
                                                    );
                                                });
                                            });
                                            ui.add(egui::Label::new(RichText::new(mode.subtitle()).font(theme.font(TypeScale::Note)).color(theme.ink_secondary)).wrap());
                                        });
                                    })
                                    .response
                                    .interact(Sense::click())
                                    .on_hover_cursor(CursorIcon::PointingHand);
                                if r.clicked() {
                                    state.modes_preview_scene = mode;
                                }
                            }
                        });
                    }
                });

                // 3. Formatting switches + live preview
                let half = ((w - 14.0) * 0.5).max(260.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    ui.allocate_ui_with_layout(vec2(half, 340.0), Layout::top_down(Align::LEFT), |ui| {
                        ui.set_width(half);
                        ui.set_max_width(half);
                        section_card(ui, theme, 16, |ui| {
                            ui.spacing_mut().item_spacing.y = 11.0;
                            ui.label(RichText::new(ui_text("中文整理规则")).font(theme.font_bold(TypeScale::Section)).color(theme.ink));
                            let mut changed = false;
                            changed |= rule_toggle(ui, theme, "rm_fill", &ui_text("去除句首/独立口水词"), &ui_text("清理「嗯、啊、那个、就是说」，保留「那个文件」等正常用语"), &mut state.settings.remove_fillers);
                            changed |= rule_toggle(ui, theme, "self_c", &ui_text("检测中途改口（默认仅作建议）"), &ui_text("如「……不对，是……」，默认放入「建议」抽屉供确认，不静默覆盖"), &mut state.settings.apply_self_correction);
                            changed |= rule_toggle(ui, theme, "auto_hr", &ui_text("允许自动应用高风险改写（不推荐）"), &ui_text("开启后会自动应用改口删句与高风险别名；默认关闭以保护原意、数字与否定词"), &mut state.settings.auto_apply_high_risk_edits);
                            changed |= rule_toggle(ui, theme, "cjk_sp", &ui_text("中英文之间自动加空格"), &ui_text("在 Mac 上用 Swift 开发（盘古之白）"), &mut state.settings.auto_space_cjk);
                            changed |= rule_toggle(ui, theme, "norm_p", &ui_text("规范中文全角标点"), &ui_text("紧邻中文的 , ? ! : 转为中文标点，保护 URL 与数字"), &mut state.settings.normalize_punctuation);
                            changed |= rule_toggle(ui, theme, "bullet", &ui_text("自动分点排版"), &ui_text("识别「第一/第二/第三」「首先/其次/最后」并生成列表"), &mut state.settings.auto_bulleted_list);
                            if changed {
                                state.persist_settings();
                            }
                        });
                    });

                    let output = ChineseFormatter::format(SAMPLE_RAW, state.modes_preview_scene, &state.settings, &state.entries, None);
                    ui.allocate_ui_with_layout(vec2(half, 340.0), Layout::top_down(Align::LEFT), |ui| {
                        ui.set_width(half);
                        ui.set_max_width(half);
                        section_card(ui, theme, 16, |ui| {
                            let iw = ui.available_width();
                            ui.spacing_mut().item_spacing.y = 12.0;
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(ui_text_fmt("实时排版对比（{0}）", &[&state.modes_preview_scene.title()]))
                                        .font(theme.font_bold(TypeScale::Section))
                                        .color(theme.ink),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    pill_tag(ui, theme, &ui_text("离线 < 5 ms"), theme.success, theme.success_soft, Color32::TRANSPARENT, None);
                                });
                            });
                            ui.label(RichText::new(ui_text("原始听写")).font(theme.font_bold(TypeScale::Caption)).color(theme.ink_tertiary));
                            Frame::new()
                                .fill(theme.surface_subtle)
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::same(10))
                                .show(ui, |ui| {
                                    ui.set_width(iw - 20.0);
                                    ui.add(egui::Label::new(RichText::new(SAMPLE_RAW).font(theme.font(TypeScale::Action)).color(theme.ink_secondary)).wrap());
                                });

                            let style_title = output.candidates.first().map(|c| c.style.title()).unwrap_or_else(|| "-".to_string());
                            ui.label(
                                RichText::new(ui_text_fmt("整理首选（{0}）", &[&style_title]))
                                    .font(theme.font_bold(TypeScale::Caption))
                                    .color(theme.accent),
                            );
                            Frame::new()
                                .fill(with_alpha(theme.accent_soft, 0.65))
                                .stroke(Stroke::new(1.0_f32, theme.accent_border))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::same(10))
                                .show(ui, |ui| {
                                    ui.set_width(iw - 20.0);
                                    ui.add(egui::Label::new(RichText::new(&output.primary_text).font(theme.font(TypeScale::Body)).color(theme.ink)).wrap());
                                });
                        });
                    });
                });

                // 4. Commit style & clipboard/HUD toggles
                section_card(ui, theme, 18, |ui| {
                    let iw = ui.available_width();
                    ui.spacing_mut().item_spacing.y = 10.0;
                    ui.label(RichText::new(ui_text("上屏交互方式")).font(theme.font_bold(TypeScale::Section)).color(theme.ink));
                    let chalf = (iw - 12.0) * 0.5;
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        for style in CommitStyle::ALL {
                            let active = state.settings.commit_style == style;
                            let r = Frame::new()
                                .fill(if active { with_alpha(theme.accent_soft, 0.6) } else { with_alpha(theme.surface_subtle, 0.65) })
                                .stroke(Stroke::new(1.0_f32, if active { theme.accent_border } else { theme.border }))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::same(12))
                                .show(ui, |ui| {
                                    ui.set_min_size(vec2(chalf - 24.0, 62.0));
                                    ui.set_max_width(chalf - 24.0);
                                    ui.horizontal(|ui| {
                                        draw_icon(ui, if active { Icon::CheckCircle } else { Icon::CircleOutline }, 16.0, if active { theme.accent } else { theme.ink_tertiary });
                                        ui.label(RichText::new(style.title()).font(theme.font_bold(TypeScale::Body)).color(theme.ink));
                                    });
                                    ui.add(egui::Label::new(RichText::new(style.summary()).font(theme.font(TypeScale::Note)).color(theme.ink_secondary)).wrap());
                                })
                                .response
                                .interact(Sense::click())
                                .on_hover_cursor(CursorIcon::PointingHand);
                            if r.clicked() {
                                state.settings.commit_style = style;
                                state.persist_settings();
                            }
                        }
                    });
                    let mut changed = false;
                    changed |= checkbox_row(ui, theme, &mut state.settings.restore_clipboard, &ui_text("自动上屏粘贴后恢复原剪贴板内容"), false).changed();
                    changed |= checkbox_row(ui, theme, &mut state.settings.show_floating_hud, &ui_text("显示录音、识别和完成浮窗（需确认或处理错误时仍会显示）"), false).changed();
                    if changed {
                        state.persist_settings();
                    }
                });

                // 5. Rewrite mode & Private apps quick card
                section_card(ui, theme, 18, |ui| {
                    let iw = ui.available_width();
                    ui.spacing_mut().item_spacing.y = 10.0;
                    ui.label(RichText::new(ui_text("口语润色（后处理）")).font(theme.font_bold(TypeScale::Section)).color(theme.ink));
                    let chalf = (iw - 12.0) * 0.5;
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
                                    ui.set_min_size(vec2(chalf - 24.0, 56.0));
                                    ui.set_max_width(chalf - 24.0);
                                    ui.horizontal(|ui| {
                                        draw_icon(ui, if active { Icon::CheckCircle } else { Icon::CircleOutline }, 15.0, if active { theme.accent } else { theme.ink_tertiary });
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
                        if checkbox_row(ui, theme, &mut state.settings.allow_external_text_polish, &ui_text("明确允许向非本机 LLM 接口发送转写文本（仅文本，不含音频）"), false).changed() {
                            state.persist_settings();
                        }
                        let mut ep = state.settings.remote_llm_endpoint.clone();
                        if styled_text_edit(ui, theme, &mut ep, "https://...", false, iw, None).changed() {
                            if state.settings.set_remote_llm_endpoint(ep).is_ok() {
                                state.persist_settings();
                            }
                        }
                    }
                    hairline_divider(ui, theme.border);
                    render_private_apps_editor(ui, theme, state);
                });
            });
        });
}

fn rule_toggle(ui: &mut Ui, theme: &Theme, id: &str, title: &str, desc: &str, on: &mut bool) -> bool {
    let mut changed = false;
    let w = ui.available_width();
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_max_width((w - 56.0).max(120.0));
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(title).font(theme.font_bold(TypeScale::Body)).color(theme.ink));
            ui.add(egui::Label::new(RichText::new(desc).font(theme.font(TypeScale::Note)).color(theme.ink_tertiary)).wrap());
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if compact_switch(ui, theme, id, on).changed() {
                changed = true;
            }
        });
    });
    changed
}
