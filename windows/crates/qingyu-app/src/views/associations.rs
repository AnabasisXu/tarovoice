use std::collections::BTreeSet;

use egui::{
    vec2, Align, Color32, CornerRadius, Frame, Id, Layout, Margin, RichText, ScrollArea, Stroke, Ui,
};
use qingyu_core::{
    ui_text, ui_text_fmt, AssociationRule, AssociationSource, ChineseFormatter,
};
use uuid::Uuid;

use crate::icons::Icon;
use crate::state::AppState;
use crate::theme::{with_alpha, Theme, TypeScale};
use crate::widgets::{
    compact_switch, hairline_divider, icon_button, matched_card, mini_switch, page_subtitle, page_title_bar, pill_tag,
    primary_button, primary_button_enabled, secondary_button, section_card, split_row, stepper_button, styled_button,
    styled_text_edit, suggestion_chip, text_width, wrapped_height, ButtonStyle, PAGE_MARGIN,
};

const SCROLL_TO_FORM: &str = "assoc_scroll_to_form";

/// Built-in groups are stored in Chinese and shown in the interface language.
fn category_label(rule: &AssociationRule) -> String {
    if rule.source == AssociationSource::Builtin { ui_text(&rule.category) } else { rule.category.clone() }
}

pub fn title_bar(ui: &mut Ui, theme: &Theme, state: &mut AppState) {
    page_title_bar(ui, theme, &ui_text("联想与短语"), |ui| {
        if primary_button(ui, theme, &ui_text("添加联想规则"), Some(Icon::Plus)).clicked() {
            state.assoc_adding = !state.assoc_adding;
            state.assoc_editing_id = None;
            state.assoc_new_trigger.clear();
            state.assoc_new_suggestion.clear();
            state.assoc_new_category.clear();
        }
    });
}

pub fn render(ui: &mut Ui, theme: &Theme, state: &mut AppState) {
    ScrollArea::vertical()
        .id_salt("associations_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            Frame::new().inner_margin(PAGE_MARGIN).show(ui, |ui| {
                let w = ui.available_width().max(560.0);
                ui.set_width(w);
                ui.spacing_mut().item_spacing.y = 18.0;

                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    page_subtitle(ui, theme, &ui_text("结合中文续写规则、词库前缀/拼音补全与个人历史习惯，在候选条下方提供一键续写。"));
                    let note = ui_text("AI 润色后的文字同样适用。联想和纠错建议只在确认浮窗里出现，直接上屏时不显示。");
                    let note = RichText::new(note).font(theme.font(TypeScale::Note)).color(theme.ink_tertiary);
                    ui.add(egui::Label::new(note).wrap());
                });

                // Toggles + live preview side by side
                let left_w = 356.0_f32.min(w * 0.44);
                let right_w = (w - left_w - 14.0).max(240.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    ui.allocate_ui_with_layout(vec2(left_w, 220.0), Layout::top_down(Align::LEFT), |ui| {
                        ui.set_width(left_w);
                        ui.set_max_width(left_w);
                        matched_card(ui, theme, 16, ("assoc_top", 0), false, |ui, _| {
                            ui.spacing_mut().item_spacing.y = 11.0;
                            ui.label(RichText::new(ui_text("联想行为设置")).font(theme.font_bold(TypeScale::Section)).color(theme.ink));
                            let mut changed = false;
                            changed |= toggle_row(ui, theme, "as_en", &ui_text("启用中文联想与续写"), &mut state.settings.enable_associations);
                            changed |= toggle_row(ui, theme, "as_ho", &ui_text("启用拼音同音纠错建议"), &mut state.settings.enable_homophone_hints);
                            changed |= toggle_row(ui, theme, "as_fz", &ui_text("启用模糊音匹配（z/zh、in/ing、n/l）"), &mut state.settings.enable_fuzzy_pinyin);
                            changed |= toggle_row(ui, theme, "as_ln", &ui_text("点击同音建议时自动记入词库"), &mut state.settings.auto_learn_corrections);
                            let font = theme.font(TypeScale::Action);
                            let label = ui_text("单次最多显示联想条数");
                            let count = ui_text_fmt("{0} 条", &[&state.settings.max_associations.to_string()]);
                            let stepper_w = text_width(ui, &count, font.clone()) + 2.0 * (26.0 + ui.spacing().item_spacing.x);
                            split_row(
                                ui,
                                vec2(stepper_w, 26.0),
                                |ui, w| wrapped_height(ui, &label, font.clone(), w),
                                |ui| {
                                    ui.add(egui::Label::new(RichText::new(&label).font(font.clone()).color(theme.ink)).wrap());
                                },
                                |ui| {
                                    if stepper_button(ui, theme, true, state.settings.max_associations < 8).clicked() {
                                        state.settings.max_associations = (state.settings.max_associations + 1).min(8);
                                        changed = true;
                                    }
                                    ui.label(RichText::new(&count).font(font.clone()).color(theme.ink_secondary));
                                    if stepper_button(ui, theme, false, state.settings.max_associations > 2).clicked() {
                                        state.settings.max_associations = state.settings.max_associations.saturating_sub(1).max(2);
                                        changed = true;
                                    }
                                },
                            );
                            if changed {
                                state.persist_settings();
                            }
                        });
                    });

                    ui.allocate_ui_with_layout(vec2(right_w, 220.0), Layout::top_down(Align::LEFT), |ui| {
                        ui.set_width(right_w);
                        ui.set_max_width(right_w);
                        matched_card(ui, theme, 16, ("assoc_top", 1), false, |ui, _| {
                            let iw = ui.available_width();
                            ui.spacing_mut().item_spacing.y = 10.0;
                            ui.label(RichText::new(ui_text("实时联想预览")).font(theme.font_bold(TypeScale::Section)).color(theme.ink));
                            styled_text_edit(
                                ui,
                                theme,
                                &mut state.assoc_preview_input,
                                &ui_text("输入任意中文或拼音前缀（如 收到 / 需求文 / qwe）…"),
                                false,
                                iw,
                                None,
                            );
                            let results = ChineseFormatter::predict_associations(
                                &state.assoc_preview_input,
                                &state.associations,
                                &state.entries,
                                &state.history,
                                state.settings.max_associations,
                            );
                            if results.is_empty() {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(ui_text("暂无命中联想，可以试试输入「收到」「原型」「已更新」或「产品评」。"))
                                            .font(theme.font(TypeScale::Action))
                                            .color(theme.ink_tertiary),
                                    )
                                    .wrap(),
                                );
                            } else {
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                                    for item in &results {
                                        suggestion_chip(ui, theme, &item.display_text, &item.source.label(), false);
                                    }
                                });
                            }
                            ui.label(
                                RichText::new(ui_text("优先级：拼音/前缀补全 > 句尾高权重规则 > 历史续写习惯。"))
                                    .font(theme.font(TypeScale::Caption))
                                    .color(theme.ink_tertiary),
                            );
                        });
                    });
                });

                // Inline add/edit form
                if state.assoc_adding {
                    let editing = state.assoc_editing_id.and_then(|id| state.associations.iter().find(|r| r.id == id).cloned());
                    let mut close = false;
                    let form = ui.scope(|ui| section_card(ui, theme, 16, |ui| {
                        let iw = ui.available_width();
                        ui.spacing_mut().item_spacing.y = 10.0;
                        ui.label(
                            RichText::new(ui_text(if editing.is_some() {
                                "编辑联想规则"
                            } else {
                                "新增联想规则"
                            }))
                            .font(theme.font_bold(TypeScale::Body))
                            .color(theme.ink),
                        );
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            let trig_w = 160.0;
                            let cat_w = 110.0;
                            let lbl = ui_text(if editing.is_some() { "保存" } else { "添加" });
                            let cancel = ui_text("取消");
                            let buttons_w = text_width(ui, &lbl, theme.font_bold(TypeScale::Action)) + 2.0 * ButtonStyle::primary(theme).pad_x
                                + text_width(ui, &cancel, theme.font(TypeScale::Action)) + 2.0 * ButtonStyle::secondary(theme).pad_x;
                            let sug_w = (iw - trig_w - cat_w - buttons_w - 4.0 * 10.0).max(160.0);
                            styled_text_edit(ui, theme, &mut state.assoc_new_trigger, &ui_text("触发词（如：周报）"), false, trig_w, None);
                            styled_text_edit(ui, theme, &mut state.assoc_new_suggestion, &ui_text("续写建议（如：我周五下班前同步。）"), false, sug_w, None);
                            styled_text_edit(ui, theme, &mut state.assoc_new_category, &ui_text("常用续写"), false, cat_w, None);
                            let valid = !state.assoc_new_trigger.trim().is_empty() && !state.assoc_new_suggestion.trim().is_empty();
                            if primary_button_enabled(ui, theme, &lbl, None, valid).clicked() {
                                let typed = state.assoc_new_category.trim();
                                let cat = match &editing {
                                    // Shown translated, kept as stored unless it was really changed.
                                    Some(rule) if typed == category_label(rule) => rule.category.clone(),
                                    _ if typed.is_empty() => ui_text("常用续写"),
                                    _ => typed.to_string(),
                                };
                                let (weight, enabled, source) =
                                    editing.as_ref().map_or((18, true, AssociationSource::Custom), |r| (r.weight, r.enabled, r.source));
                                let rule = AssociationRule::with_options(
                                    state.assoc_editing_id.unwrap_or_else(Uuid::new_v4),
                                    state.assoc_new_trigger.clone(),
                                    state.assoc_new_suggestion.clone(),
                                    cat,
                                    weight,
                                    enabled,
                                    source,
                                );
                                state.save_association(rule);
                                close = true;
                            }
                            close |= secondary_button(ui, theme, &cancel, None).clicked();
                        });
                    }));
                    if ui.data_mut(|d| d.remove_temp::<bool>(Id::new(SCROLL_TO_FORM))).is_some() {
                        form.response.scroll_to_me(Some(Align::Center));
                    }
                    if close {
                        state.assoc_new_trigger.clear();
                        state.assoc_new_suggestion.clear();
                        state.assoc_new_category.clear();
                        state.assoc_editing_id = None;
                        state.assoc_adding = false;
                    }
                }

                // Search & category filter
                let categories: BTreeSet<String> = state.associations.iter().map(|r| r.category.clone()).collect();
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    styled_text_edit(ui, theme, &mut state.assoc_search, &ui_text("搜索触发词或续写内容…"), false, 260.0, None);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                        let chip = |ui: &mut Ui, label: &str, active: bool| -> bool {
                            let st = ButtonStyle {
                                bg: if active { theme.accent_soft } else { theme.surface },
                                bg_hover: theme.surface_subtle,
                                bg_active: theme.accent_soft,
                                fg: if active { theme.accent } else { theme.ink_secondary },
                                border: if active { theme.accent_border } else { theme.border },
                                radius: 255,
                                pad_x: 10.0,
                                min_height: 28.0,
                                min_width: 0.0,
                                scale: TypeScale::Caption,
                                bold: active,
                            };
                            styled_button(ui, theme, label, None, None, st, true).clicked()
                        };
                        if chip(ui, &ui_text("全部"), state.assoc_category_filter.is_none()) {
                            state.assoc_category_filter = None;
                        }
                        for c in &categories {
                            if chip(ui, &ui_text(c), state.assoc_category_filter.as_deref() == Some(c.as_str())) {
                                state.assoc_category_filter = Some(c.clone());
                            }
                        }
                    });
                });

                // Table
                let q = state.assoc_search.trim().to_lowercase();
                let mut rows: Vec<AssociationRule> = state
                    .associations
                    .iter()
                    .filter(|r| {
                        if let Some(ref cf) = state.assoc_category_filter {
                            if &r.category != cf {
                                return false;
                            }
                        }
                        if q.is_empty() {
                            return true;
                        }
                        r.trigger.to_lowercase().contains(&q) || r.suggestion.to_lowercase().contains(&q)
                    })
                    .cloned()
                    .collect();
                rows.sort_by(|a, b| b.weight.cmp(&a.weight));

                let mut toggle_id: Option<Uuid> = None;
                let mut delete_id: Option<Uuid> = None;
                let mut edit_rule: Option<AssociationRule> = None;

                let col_trig = 128.0;
                let col_cat = 94.0;
                let col_src = 78.0;
                let col_wt = 48.0;
                let col_ops = 104.0;
                let col_sug = (w - 34.0 - col_trig - col_cat - col_src - col_wt - col_ops - 40.0).max(160.0);

                Frame::new()
                    .fill(theme.surface)
                    .stroke(Stroke::new(1.0_f32, theme.border))
                    .corner_radius(CornerRadius::same(Theme::CARD_RADIUS))
                    .inner_margin(Margin::ZERO)
                    .show(ui, |ui| {
                        ui.set_width(w - 2.0);
                        ui.spacing_mut().item_spacing.y = 0.0;

                        Frame::new()
                            .fill(with_alpha(theme.surface_subtle, 0.78))
                            .corner_radius(CornerRadius { nw: 16, ne: 16, sw: 0, se: 0 })
                            .inner_margin(Margin::symmetric(16, 10))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    for (cw, lbl, right) in [
                                        (col_trig, ui_text("触发词"), false),
                                        (col_sug, ui_text("联想续写内容"), false),
                                        (col_cat, ui_text("分组"), false),
                                        (col_src, ui_text("来源"), false),
                                        (col_wt, ui_text("权重"), true),
                                        (col_ops, ui_text("操作"), true),
                                    ] {
                                        let lay = if right { Layout::right_to_left(Align::Center) } else { Layout::left_to_right(Align::Center) };
                                        ui.allocate_ui_with_layout(vec2(cw, 20.0), lay, |ui| {
                                            ui.set_width(cw);
                                            ui.set_max_width(cw);
                                            ui.label(RichText::new(lbl).font(theme.font_bold(TypeScale::Note)).color(theme.ink_tertiary));
                                        });
                                    }
                                });
                            });
                        hairline_divider(ui, theme.border);

                        if rows.is_empty() {
                            Frame::new().inner_margin(Margin::symmetric(16, 28)).show(ui, |ui| {
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        RichText::new(ui_text("没有匹配的联想规则"))
                                            .font(theme.font_bold(TypeScale::Section))
                                            .color(theme.ink_secondary),
                                    );
                                });
                            });
                        }
                        for rule in &rows {
                            Frame::new().inner_margin(Margin::symmetric(16, 9)).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    ui.allocate_ui_with_layout(vec2(col_trig, 28.0), Layout::left_to_right(Align::Center), |ui| {
                                        ui.set_width(col_trig);
                                        ui.set_max_width(col_trig);
                                        ui.label(RichText::new(&rule.trigger).font(theme.font_bold(TypeScale::Body)).color(theme.accent));
                                    });
                                    ui.allocate_ui_with_layout(vec2(col_sug, 28.0), Layout::top_down(Align::LEFT), |ui| {
                                        ui.set_width(col_sug);
                                        ui.set_max_width(col_sug);
                                        let line_h = wrapped_height(ui, "Ag", theme.font(TypeScale::Body), f32::INFINITY);
                                        ui.add_space(((28.0 - line_h) * 0.5).max(0.0));
                                        ui.add(egui::Label::new(
                                            RichText::new(&rule.suggestion)
                                                .font(theme.font(TypeScale::Body))
                                                .color(if rule.enabled { theme.ink } else { theme.ink_tertiary }),
                                        ).wrap());
                                    });
                                    ui.allocate_ui_with_layout(vec2(col_cat, 28.0), Layout::left_to_right(Align::Center), |ui| {
                                        ui.set_width(col_cat);
                                        ui.set_max_width(col_cat);
                                        pill_tag(ui, theme, &category_label(rule), theme.ink_secondary, theme.surface_subtle, Color32::TRANSPARENT, None);
                                    });
                                    ui.allocate_ui_with_layout(vec2(col_src, 28.0), Layout::left_to_right(Align::Center), |ui| {
                                        ui.set_width(col_src);
                                        ui.set_max_width(col_src);
                                        pill_tag(ui, theme, &rule.source.label(), theme.assoc, theme.assoc_soft, Color32::TRANSPARENT, None);
                                    });
                                    ui.allocate_ui_with_layout(vec2(col_wt, 28.0), Layout::right_to_left(Align::Center), |ui| {
                                        ui.set_width(col_wt);
                                        ui.set_max_width(col_wt);
                                        ui.label(RichText::new(rule.weight.to_string()).font(theme.font(TypeScale::Action)).color(theme.ink_secondary));
                                    });
                                    ui.allocate_ui_with_layout(vec2(col_ops, 28.0), Layout::right_to_left(Align::Center), |ui| {
                                        ui.set_width(col_ops);
                                        ui.set_max_width(col_ops);
                                        ui.spacing_mut().item_spacing.x = 2.0;
                                        let mut button = |icon, tip| {
                                            icon_button(ui, theme, icon, 28.0, 14.0, theme.ink_tertiary, Color32::TRANSPARENT, false, &ui_text(tip)).clicked()
                                        };
                                        if button(Icon::Trash, "删除") {
                                            delete_id = Some(rule.id);
                                        }
                                        if button(Icon::Edit, "编辑") {
                                            edit_rule = Some(rule.clone());
                                        }
                                        let mut en = rule.enabled;
                                        if mini_switch(ui, theme, ("assoc_en", rule.id), &mut en).changed() {
                                            toggle_id = Some(rule.id);
                                        }
                                    });
                                });
                            });
                            hairline_divider(ui, with_alpha(theme.border, 0.6));
                        }
                    });

                if let Some(id) = toggle_id {
                    state.toggle_association_enabled(id);
                }
                if let Some(id) = delete_id {
                    state.delete_association(id);
                }
                if let Some(r) = edit_rule {
                    state.assoc_adding = true;
                    state.assoc_editing_id = Some(r.id);
                    state.assoc_new_category = category_label(&r);
                    state.assoc_new_trigger = r.trigger;
                    state.assoc_new_suggestion = r.suggestion;
                    ui.data_mut(|d| d.insert_temp(Id::new(SCROLL_TO_FORM), true));
                }
            });
        });
}

fn toggle_row(ui: &mut Ui, theme: &Theme, id: &str, label: &str, on: &mut bool) -> bool {
    let mut changed = false;
    let font = theme.font(TypeScale::Action);
    split_row(
        ui,
        vec2(40.0, 26.0),
        |ui, w| wrapped_height(ui, label, font.clone(), w),
        |ui| {
            ui.add(egui::Label::new(RichText::new(label).font(font.clone()).color(theme.ink)).wrap());
        },
        |ui| changed = compact_switch(ui, theme, id, on).changed(),
    );
    changed
}
