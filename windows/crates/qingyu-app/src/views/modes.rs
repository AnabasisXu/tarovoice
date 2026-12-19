use egui::{vec2, Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Stroke, Ui};
use qingyu_core::{ui_text, ui_text_fmt, ChineseFormatter, CommitStyle, PunctuationStyle, SceneMode};

use crate::icons::{draw_icon, icon_for_scene};
use crate::state::AppState;
use crate::theme::{with_alpha, Theme, TypeScale};
use crate::views::engines::render_private_apps_editor;
use crate::widgets::{
    centered_row, checkbox_row, choice_card, combo_chevron, compact_switch, hairline_divider,
    matched_card, option_cards, page_header, pill_size, pill_tag, section_card, styled_button,
    text_width, title_row, wrapped_height, ButtonStyle,
};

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

                page_header(
                    ui,
                    theme,
                    &ui_text("场景与排版"),
                    &ui_text("按当前前台应用自动切换中文语气与标点；下方已区分「本机与 AI 均生效」的通用排版与「仅本机离线」的整理规则。"),
                    |ui| {
                        pill_tag(
                            ui,
                            theme,
                            &ui_text("默认纯本机离线 < 5 ms"),
                            theme.success,
                            theme.success_soft,
                            Color32::TRANSPARENT,
                            None,
                        );
                    },
                );

                // 1. Scene cards (all 6)
                section_card(ui, theme, 18, |ui| {
                    let iw = ui.available_width();
                    ui.spacing_mut().item_spacing.y = 12.0;
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(ui_text("默认场景模式")).font(theme.font_bold(TypeScale::Section)).color(theme.ink));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let prev = state.settings.default_scene;
                            egui::ComboBox::from_id_salt("modes_default_scene").icon(combo_chevron)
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
                    let text_w = cw - 26.0;
                    let title_h = wrapped_height(ui, "Ag", theme.font_bold(TypeScale::Body), f32::INFINITY).max(18.0);
                    let note_h = SceneMode::ALL
                        .iter()
                        .map(|m| wrapped_height(ui, &m.subtitle(), theme.font(TypeScale::Note), text_w))
                        .fold(0.0_f32, f32::max);
                    let ch = (26.0 + title_h + 5.0 + note_h).ceil();
                    for chunk in SceneMode::ALL.chunks(cols) {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for &mode in chunk {
                                let selected = state.modes_preview_scene == mode;
                                let resp = choice_card(ui, theme, vec2(cw, ch), selected, ("scene", mode.title()), |ui| {
                                    centered_row(ui, text_w, title_h, |ui| {
                                        draw_icon(ui, icon_for_scene(mode), 15.0, if selected { theme.accent } else { theme.ink_secondary });
                                        ui.label(RichText::new(mode.title()).font(theme.font_bold(TypeScale::Body)).color(theme.ink));
                                        let style = mode.default_style().title();
                                        let long = ui_text_fmt("首选：{0}", &[&style]);
                                        let room = ui.available_width() - 8.0;
                                        let fits = |s: &String| text_width(ui, s, theme.font(TypeScale::Caption)) <= room;
                                        if let Some(text) = [long, style].into_iter().find(fits) {
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                ui.label(
                                                    RichText::new(text)
                                                        .font(theme.font(TypeScale::Caption))
                                                        .color(theme.ink_tertiary),
                                                );
                                            });
                                        }
                                    });
                                    ui.add(egui::Label::new(RichText::new(mode.subtitle()).font(theme.font(TypeScale::Note)).color(theme.ink_secondary)).wrap());
                                });
                                if resp.clicked() {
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
                        matched_card(ui, theme, 16, ("modes_rules", 0), false, |ui, _| {
                            ui.spacing_mut().item_spacing.y = 11.0;
                            let mut changed = false;

                            // Group 1: Shared typography & punctuation (both local + AI)
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(ui_text("通用排版与标点"))
                                        .font(theme.font_bold(TypeScale::Section))
                                        .color(theme.ink),
                                );
                                pill_tag(
                                    ui,
                                    theme,
                                    &ui_text("本机与 AI 润色均生效"),
                                    theme.accent,
                                    theme.accent_soft,
                                    Color32::TRANSPARENT,
                                    None,
                                );
                            });

                            // Synced compact link to Punctuation Style inside "Speech & Style"
                            Frame::new()
                                .fill(theme.surface_subtle)
                                .stroke(Stroke::new(1.0_f32, theme.border))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::symmetric(10, 8))
                                .show(ui, |ui| {
                                    let row_w = (ui.available_width() - 2.0).max(160.0);
                                    ui.set_width(row_w);
                                    let punct_desc = if state.settings.punctuation_style
                                        == PunctuationStyle::Standard
                                    {
                                        format!(
                                            "{} · {}",
                                            state.settings.punctuation_style.title(),
                                            state.settings.punctuation_style.badge()
                                        )
                                    } else if state.settings.punctuation_chat_only {
                                        ui_text_fmt(
                                            "{0} · 仅聊天场景",
                                            &[&state.settings.punctuation_style.title()],
                                        )
                                    } else {
                                        ui_text_fmt(
                                            "{0} · 除代码外均生效",
                                            &[&state.settings.punctuation_style.title()],
                                        )
                                    };
                                    let btn_lbl = format!("{} →", ui_text("前往「识别与润色」调整"));
                                    let mut st = ButtonStyle::subtle(theme);
                                    st.radius = 255;
                                    st.scale = TypeScale::Caption;
                                    st.min_height = 26.0;
                                    st.pad_x = 10.0;
                                    let btn_w = text_width(ui, &btn_lbl, theme.font(TypeScale::Caption)) + 24.0;
                                    if row_w >= btn_w + 150.0 {
                                        ui.horizontal(|ui| {
                                            let lw = (row_w - btn_w - 8.0).max(120.0);
                                            ui.vertical(|ui| {
                                                ui.set_width(lw);
                                                ui.spacing_mut().item_spacing.y = 2.0;
                                                ui.label(
                                                    RichText::new(ui_text("标点风格"))
                                                        .font(theme.font_bold(TypeScale::Body))
                                                        .color(theme.ink),
                                                );
                                                ui.label(
                                                    RichText::new(&punct_desc)
                                                        .font(theme.font(TypeScale::Caption))
                                                        .color(theme.ink_secondary),
                                                );
                                            });
                                            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                                if styled_button(ui, theme, &btn_lbl, None, None, st, true)
                                                    .clicked()
                                                {
                                                    state.open_rewrite_settings();
                                                }
                                            });
                                        });
                                    } else {
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 4.0;
                                            ui.label(
                                                RichText::new(ui_text("标点风格"))
                                                    .font(theme.font_bold(TypeScale::Body))
                                                    .color(theme.ink),
                                            );
                                            ui.label(
                                                RichText::new(&punct_desc)
                                                    .font(theme.font(TypeScale::Caption))
                                                    .color(theme.ink_secondary),
                                            );
                                            if styled_button(ui, theme, &btn_lbl, None, None, st, true)
                                                .clicked()
                                            {
                                                state.open_rewrite_settings();
                                            }
                                        });
                                    }
                                });

                            changed |= rule_toggle(ui, theme, "cjk_sp", &ui_text("中英文之间自动加空格"), &ui_text("在 Mac 上用 Swift 开发（盘古之白）"), &mut state.settings.auto_space_cjk);
                            changed |= rule_toggle(ui, theme, "norm_p", &ui_text("规范中文全角标点"), &ui_text("紧邻中文的 , ? ! : 转为中文标点，保护 URL 与数字"), &mut state.settings.normalize_punctuation);

                            hairline_divider(ui, theme.border);

                            // Group 2: Local offline rule-only settings (never calls AI)
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(ui_text("本机离线整理规则"))
                                        .font(theme.font_bold(TypeScale::Section))
                                        .color(theme.ink),
                                );
                                pill_tag(
                                    ui,
                                    theme,
                                    &ui_text("仅本机规则 · 不调用 AI"),
                                    theme.success,
                                    theme.success_soft,
                                    Color32::TRANSPARENT,
                                    None,
                                );
                            });
                            ui.add(
                                egui::Label::new(
                                    RichText::new(ui_text("关闭 AI 润色或未触发 AI 时生效；触发 AI 后口水词、改口与分点由 AI 接管。"))
                                        .font(theme.font(TypeScale::Caption))
                                        .color(theme.ink_tertiary),
                                )
                                .wrap(),
                            );

                            changed |= rule_toggle(ui, theme, "rm_fill", &ui_text("去除句首/独立口水词"), &ui_text("清理「嗯、啊、那个、就是说」，保留「那个文件」等正常用语"), &mut state.settings.remove_fillers);
                            changed |= rule_toggle(ui, theme, "self_c", &ui_text("检测中途改口（默认仅作建议）"), &ui_text("如「……不对，是……」，默认放入「建议」抽屉供确认，不静默覆盖"), &mut state.settings.apply_self_correction);
                            changed |= rule_toggle(ui, theme, "auto_hr", &ui_text("允许自动应用高风险改写（不推荐）"), &ui_text("开启后会自动应用改口删句与高风险别名；默认关闭以保护原意、数字与否定词"), &mut state.settings.auto_apply_high_risk_edits);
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
                        matched_card(ui, theme, 16, ("modes_rules", 1), false, |ui, _| {
                            let iw = ui.available_width();
                            ui.spacing_mut().item_spacing.y = 12.0;
                            let title = ui_text_fmt("实时排版对比（{0}）", &[&state.modes_preview_scene.title()]);
                            let tag = ui_text("离线 < 5 ms");
                            let tag_size = pill_size(ui, theme, &tag, false);
                            title_row(ui, theme, None, &title, tag_size, |ui| {
                                pill_tag(ui, theme, &tag, theme.success, theme.success_soft, Color32::TRANSPARENT, None);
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
                                    ui.set_width(iw - 22.0);
                                    ui.add(egui::Label::new(RichText::new(&output.primary_text).font(theme.font(TypeScale::Body)).color(theme.ink)).wrap());
                                });
                        });
                    });
                });

                // 4. Commit style & clipboard/HUD toggles
                section_card(ui, theme, 18, |ui| {
                    ui.spacing_mut().item_spacing.y = 10.0;
                    ui.label(RichText::new(ui_text("上屏交互方式")).font(theme.font_bold(TypeScale::Section)).color(theme.ink));
                    let items = CommitStyle::ALL.map(|c| (c.title(), c.summary(), state.settings.commit_style == c));
                    if let Some(i) = option_cards(ui, theme, "commit_style", 12.0, &items) {
                        state.settings.commit_style = CommitStyle::ALL[i];
                        state.persist_settings();
                    }
                    let mut changed = false;
                    changed |= checkbox_row(ui, theme, &mut state.settings.restore_clipboard, &ui_text("自动上屏粘贴后恢复原剪贴板内容"), false).changed();
                    changed |= checkbox_row(ui, theme, &mut state.settings.show_floating_hud, &ui_text("显示录音、识别和完成浮窗（需确认或处理错误时仍会显示）"), false).changed();
                    if changed {
                        state.persist_settings();
                    }
                });

                // 5. Private apps card (AI polish settings live solely in Engines)
                section_card(ui, theme, 18, |ui| {
                    ui.spacing_mut().item_spacing.y = 10.0;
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
