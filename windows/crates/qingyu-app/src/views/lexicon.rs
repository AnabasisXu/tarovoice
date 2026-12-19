use std::collections::HashSet;

use egui::{
    pos2, vec2, Align, Color32, CornerRadius, CursorIcon, Frame, Id, Key, Layout, Margin, Rect,
    RichText, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui,
};
use qingyu_core::{
    ui_text, ui_text_fmt, ChineseFormatter, ConflictSeverity, EditRisk, ImportRowStatus,
    LexiconCategory, LexiconEntry,
};
use uuid::Uuid;

use crate::icons::{draw_icon, paint_icon, Icon};
use crate::state::{AppState, LexiconEditorModal, LexiconImportModal};
use crate::theme::{lerp_color, with_alpha, Theme, TypeScale};
use crate::widgets::{
    page_header, wrapped_height,
    combo_chevron,
    checkbox_row, hairline_divider, modal_card, pill_tag, primary_button, primary_button_enabled,
    secondary_button, styled_button, styled_multiline_edit, styled_text_edit, ButtonStyle,
};

pub fn render(ui: &mut Ui, theme: &Theme, state: &mut AppState) {
    let search_id = Id::new("lexicon_search_input");
    let no_modal = state.lexicon_editor.is_none() && state.lexicon_import.is_none() && !state.show_onboarding;
    let search_focused = ui.memory(|m| m.has_focus(search_id));

    if no_modal {
        let (ctrl_f, ctrl_n, ctrl_z) = ui.input_mut(|i| {
            let m = i.modifiers.ctrl || i.modifiers.command;
            let f = m && i.consume_key(i.modifiers, Key::F);
            let n = m && i.consume_key(i.modifiers, Key::N);
            let z = !search_focused && m && i.consume_key(i.modifiers, Key::Z);
            (f, n, z)
        });
        if ctrl_f {
            state.lexicon_focus_search = true;
        }
        if ctrl_n {
            state.lexicon_editor = Some(LexiconEditorModal::new_empty());
        }
        if ctrl_z && state.latest_undo_label().is_some() {
            state.undo_lexicon_action();
        }
    }

    let (all_conflicts, conflict_ids, filtered) = {
        let guard = state.store.lock().expect("store lock");
        let conflicts: Vec<_> = guard
            .all_conflicts()
            .into_iter()
            .filter(|c| c.severity >= ConflictSeverity::Warning)
            .collect();
        let cids: HashSet<Uuid> = guard.conflict_entry_ids();
        let mut base = guard.search_entries(&state.lexicon_search, state.lexicon_category);
        if state.lexicon_conflicts_only {
            base.retain(|e| cids.contains(&e.id));
        }
        (conflicts, cids, base)
    };

    if no_modal && !search_focused && !filtered.is_empty() {
        let (down, up, enter) = ui.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, Key::ArrowDown),
                i.consume_key(egui::Modifiers::NONE, Key::ArrowUp),
                i.consume_key(egui::Modifiers::NONE, Key::Enter),
            )
        });
        if down || up {
            let cur_idx = state
                .selected_lexicon_id
                .and_then(|id| filtered.iter().position(|e| e.id == id));
            let next_idx = match cur_idx {
                Some(idx) if down => (idx + 1).min(filtered.len() - 1),
                Some(idx) => idx.saturating_sub(1),
                None => 0,
            };
            state.selected_lexicon_id = Some(filtered[next_idx].id);
        } else if enter {
            if let Some(id) = state.selected_lexicon_id {
                if let Some(entry) = filtered.iter().find(|e| e.id == id) {
                    state.lexicon_editor = Some(LexiconEditorModal::from_entry(entry));
                }
            }
        }
    }

    let full_h = ui.available_height();
    Frame::new().inner_margin(Margin::same(24)).show(ui, |ui| {
        let w = ui.available_width().max(640.0);
        ui.set_width(w);
        ui.set_min_height((full_h - 48.0).max(400.0));
        ui.spacing_mut().item_spacing.y = 14.0;

        page_header(
            ui,
            theme,
            &ui_text("词库管理"),
            &ui_text("管理常用词和别名，高风险替换只作建议。"),
            |ui| {
                if primary_button(ui, theme, &ui_text("新建词条"), Some(Icon::Plus))
                    .on_hover_text(ui_text("新建词条 (⌘N)"))
                    .clicked()
                {
                    state.lexicon_editor = Some(LexiconEditorModal::new_empty());
                }
                if secondary_button(ui, theme, &ui_text("导出 JSON"), Some(Icon::Upload)).clicked() {
                    export_json(state);
                }
                if secondary_button(ui, theme, &ui_text("导入词库"), Some(Icon::Download))
                    .on_hover_text(ui_text("支持粘贴或读取 TXT、TSV、CSV 和清语 JSON，导入前先预览新增、合并与冲突"))
                    .clicked()
                {
                    state.lexicon_import = Some(LexiconImportModal::default());
                }
                if let Some(undo_lbl) = state.latest_undo_label().map(str::to_string) {
                    let st = ButtonStyle::accent_soft(theme);
                    if styled_button(ui, theme, &ui_text("撤销"), Some(Icon::Undo), None, st, true)
                        .on_hover_text(ui_text_fmt("撤销：{0} (⌘Z)", &[&undo_lbl]))
                        .clicked()
                    {
                        state.undo_lexicon_action();
                    }
                }
            },
        );

        // 2. Conflict banner
        if !all_conflicts.is_empty() {
            Frame::new()
                .fill(theme.warning_soft)
                .stroke(Stroke::new(1.0_f32, theme.warning_border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.set_width(w - 30.0);
                    ui.horizontal(|ui| {
                        draw_icon(ui, Icon::AlertTriangle, 16.0, theme.warning);
                        let summary: String = all_conflicts
                            .iter()
                            .take(2)
                            .map(|c| c.message.as_str())
                            .collect::<Vec<_>>()
                            .join("；");
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(ui_text_fmt(
                                    "检测到 {0} 处词条重复或别名冲突",
                                    &[&all_conflicts.len().to_string()],
                                ))
                                .font(theme.font_bold(TypeScale::Action))
                                .color(theme.ink),
                            );
                            ui.label(RichText::new(summary).font(theme.font(TypeScale::Note)).color(theme.ink_secondary));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let mut st = ButtonStyle::secondary(theme);
                            st.radius = 255;
                            st.fg = theme.warning;
                            st.border = theme.warning_border;
                            st.min_height = 28.0;
                            let lbl = ui_text(if state.lexicon_conflicts_only {
                                "显示全部词条"
                            } else {
                                "仅看冲突词条"
                            });
                            if styled_button(ui, theme, &lbl, None, None, st, true).clicked() {
                                state.lexicon_conflicts_only = !state.lexicon_conflicts_only;
                            }
                        });
                    });
                });
        }

        // 3. Search bar
        Frame::new()
            .fill(theme.surface)
            .stroke(Stroke::new(1.0_f32, if search_focused { theme.accent } else { theme.border }))
            .corner_radius(CornerRadius::same(9))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_width(w - 26.0);
                ui.horizontal(|ui| {
                    draw_icon(ui, Icon::Search, 15.0, theme.ink_tertiary);
                    let te = TextEdit::singleline(&mut state.lexicon_search)
                        .id(search_id)
                        .frame(false)
                        .font(theme.font(TypeScale::Body))
                        .text_color(theme.ink)
                        .hint_text(
                            RichText::new(ui_text("搜索词条、拼音、首字母或别名  ⌘F"))
                                .font(theme.font(TypeScale::Body))
                                .color(with_alpha(theme.ink_tertiary, 0.72)),
                        )
                        .desired_width((w - 84.0).max(160.0));
                    let resp = ui.add(te);
                    if state.lexicon_focus_search {
                        state.lexicon_focus_search = false;
                        resp.request_focus();
                    }
                    if !state.lexicon_search.is_empty() {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if draw_icon(ui, Icon::XCircle, 16.0, theme.ink_tertiary)
                                .interact(Sense::click())
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                state.lexicon_search.clear();
                            }
                        });
                    }
                });
            });

        // 4. Category filter chips
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            let all_title = ui_text_fmt("全部 ({0})", &[&state.entries.len().to_string()]);
            if category_chip(ui, theme, &all_title, state.lexicon_category.is_none() && !state.lexicon_conflicts_only) {
                state.lexicon_category = None;
                state.lexicon_conflicts_only = false;
            }
            for cat in LexiconCategory::ALL {
                let cnt = state.entries.iter().filter(|e| e.category == cat).count();
                let title = format!("{} ({cnt})", cat.title());
                if category_chip(ui, theme, &title, state.lexicon_category == Some(cat) && !state.lexicon_conflicts_only) {
                    state.lexicon_category = Some(cat);
                    state.lexicon_conflicts_only = false;
                }
            }
        });

        // 5. Table card
        let table_h = (ui.available_height()).max(220.0);
        let col_term = 172.0_f32;
        let col_cat = 86.0_f32;
        let col_freq = 48.0_f32;
        let fixed = 34.0 + col_term + col_cat + col_freq + 32.0;
        // In a narrow window the row actions shrink to icons (with tooltips), otherwise the table
        // would be wider than the window and "delete" out of reach.
        let full_ops = if theme.large_text { 306.0_f32 } else { 278.0_f32 };
        let icon_ops = w - fixed - full_ops < 160.0;
        let col_ops = if icon_ops { 150.0 } else { full_ops };
        let col_alias = (w - fixed - col_ops).max(160.0);

        let mut action_pin: Option<Uuid> = None;
        let mut action_edit: Option<LexiconEntry> = None;
        let mut action_toggle: Option<Uuid> = None;
        let mut action_delete: Option<Uuid> = None;

        Frame::new()
            .fill(theme.surface)
            .stroke(Stroke::new(1.0_f32, theme.border))
            .corner_radius(CornerRadius::same(Theme::CARD_RADIUS))
            .inner_margin(Margin::ZERO)
            .show(ui, |ui| {
                let (w, table_h) = (w - 2.0, table_h - 2.0); // border
                ui.set_min_size(vec2(w, table_h));
                ui.set_max_size(vec2(w, table_h));
                ui.spacing_mut().item_spacing.y = 0.0;

                // Table header
                Frame::new()
                    .fill(theme.surface_subtle)
                    .corner_radius(CornerRadius {
                        nw: Theme::CARD_RADIUS,
                        ne: Theme::CARD_RADIUS,
                        sw: 0,
                        se: 0,
                    })
                    .inner_margin(Margin::symmetric(16, 10))
                    .show(ui, |ui| {
                        ui.set_width(w - 32.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            let hdr = |ui: &mut Ui, width: f32, text: String, right: bool| {
                                let layout = if right {
                                    Layout::right_to_left(Align::Center)
                                } else {
                                    Layout::left_to_right(Align::Center)
                                };
                                ui.allocate_ui_with_layout(vec2(width, 20.0), layout, |ui| {
                                    ui.set_width(width);
                                    ui.set_max_width(width);
                                    ui.label(
                                        RichText::new(text)
                                            .font(theme.font_bold(TypeScale::Note))
                                            .color(theme.ink_secondary),
                                    );
                                });
                            };
                            hdr(ui, col_term, ui_text("词条 / 拼音 / 状态"), false);
                            hdr(ui, col_cat, ui_text("分类"), false);
                            hdr(ui, col_alias, ui_text("别名与备注"), false);
                            hdr(ui, col_freq, ui_text("词频"), true);
                            hdr(ui, col_ops, ui_text("操作"), true);
                        });
                    });
                hairline_divider(ui, theme.border);

                // Scrollable rows
                let body_h = (table_h - 42.0 - 34.0).max(120.0);
                if filtered.is_empty() {
                    ui.allocate_ui(vec2(w, body_h), |ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space(body_h * 0.34);
                            ui.label(
                                RichText::new(ui_text(if state.lexicon_conflicts_only {
                                    "当前没有冲突词条"
                                } else {
                                    "没有匹配的词条"
                                }))
                                .font(theme.font_bold(TypeScale::Section))
                                .color(theme.ink_secondary),
                            );
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(ui_text("可尝试按拼音首字母搜索，或点击右上角「新建词条」。"))
                                    .font(theme.font(TypeScale::Action))
                                    .color(theme.ink_tertiary),
                            );
                        });
                    });
                } else {
                    ScrollArea::vertical()
                        .id_salt("lexicon_rows_scroll")
                        .max_height(body_h)
                        .min_scrolled_height(body_h)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(w);
                            ui.spacing_mut().item_spacing.y = 0.0;
                            for entry in &filtered {
                                let selected = state.selected_lexicon_id == Some(entry.id);
                                let has_conflict = conflict_ids.contains(&entry.id);
                                let row_resp = Frame::new()
                                    .fill(if selected { with_alpha(theme.accent_soft, 0.48) } else { Color32::TRANSPARENT })
                                    .inner_margin(Margin::symmetric(16, 10))
                                    .show(ui, |ui| {
                                        ui.set_width(w - 32.0);
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 8.0;

                                            // Col 1: term + status pills + pinyin
                                            ui.allocate_ui_with_layout(vec2(col_term, 40.0), Layout::top_down(Align::LEFT), |ui| {
                                                ui.set_width(col_term);
                                                ui.set_max_width(col_term);
                                                ui.spacing_mut().item_spacing.y = 3.0;
                                                    ui.horizontal_wrapped(|ui| {
                                                        ui.spacing_mut().item_spacing = vec2(5.0, 2.0);
                                                        ui.label(
                                                            RichText::new(&entry.term)
                                                                .font(theme.font_bold(TypeScale::Body))
                                                                .color(if entry.enabled { theme.ink } else { theme.ink_tertiary }),
                                                        );
                                                        if entry.pinned {
                                                            pill_tag(ui, theme, &ui_text("置顶"), theme.accent, theme.accent_soft, Color32::TRANSPARENT, Some(Icon::PinFilled));
                                                        }
                                                        if !entry.enabled {
                                                            pill_tag(ui, theme, &ui_text("已停用"), theme.ink_tertiary, theme.surface_subtle, Color32::TRANSPARENT, Some(Icon::PauseCircle));
                                                        }
                                                        if has_conflict {
                                                            pill_tag(ui, theme, &ui_text("冲突"), theme.warning, theme.warning_soft, Color32::TRANSPARENT, Some(Icon::AlertTriangle));
                                                        }
                                                    });
                                                    ui.label(
                                                        RichText::new(ui_text_fmt("{0} · 首字母 {1}", &[&entry.pinyin, &entry.initials]))
                                                            .font(theme.font(TypeScale::Caption))
                                                            .color(theme.ink_tertiary),
                                                    );
                                            });

                                            // Col 2: category pill
                                            ui.allocate_ui_with_layout(vec2(col_cat, 32.0), Layout::left_to_right(Align::Center), |ui| {
                                                ui.set_width(col_cat);
                                                ui.set_max_width(col_cat);
                                                pill_tag(ui, theme, &entry.category.title(), theme.ink_secondary, theme.surface_subtle, Color32::TRANSPARENT, None);
                                            });

                                            // Col 3: aliases & note
                                            ui.allocate_ui_with_layout(vec2(col_alias, 36.0), Layout::top_down(Align::LEFT), |ui| {
                                                ui.set_width(col_alias);
                                                ui.set_max_width(col_alias);
                                                ui.spacing_mut().item_spacing.y = 4.0;
                                                if !entry.aliases.is_empty() {
                                                    alias_chips(ui, theme, entry, col_alias);
                                                }
                                                    if entry.aliases.is_empty() {
                                                        // Only text: center it like the other columns.
                                                        let note = if entry.note.is_empty() { "Ag" } else { entry.note.as_str() };
                                                        let text_h = wrapped_height(ui, note, theme.font(TypeScale::Note), col_alias);
                                                        ui.add_space(((36.0 - text_h) * 0.5).max(0.0));
                                                    }
                                                    if !entry.note.is_empty() {
                                                        ui.label(
                                                            RichText::new(&entry.note)
                                                                .font(theme.font(TypeScale::Note))
                                                                .color(theme.ink_secondary),
                                                        );
                                                    }
                                                    if entry.aliases.is_empty() && entry.note.is_empty() {
                                                        ui.label(
                                                            RichText::new(ui_text("仅参与同音建议与热词提示"))
                                                                .font(theme.font(TypeScale::Note))
                                                                .color(theme.ink_tertiary),
                                                        );
                                                    }
                                            });

                                            // Col 4: frequency
                                            ui.allocate_ui_with_layout(vec2(col_freq, 32.0), Layout::right_to_left(Align::Center), |ui| {
                                                ui.set_width(col_freq);
                                                ui.set_max_width(col_freq);
                                                ui.label(
                                                    RichText::new(entry.frequency.to_string())
                                                        .font(theme.font(TypeScale::Action))
                                                        .color(theme.ink_secondary),
                                                );
                                            });

                                            // Col 5: explicit labeled action buttons
                                            ui.allocate_ui_with_layout(vec2(col_ops, 34.0), Layout::right_to_left(Align::Center), |ui| {
                                                ui.set_width(col_ops);
                                                ui.set_max_width(col_ops);
                                                ui.spacing_mut().item_spacing.x = 5.0;
                                                if row_action_btn(ui, theme, icon_ops, &ui_text("删除"), Icon::Trash, false, theme.danger, theme.danger_soft, true).clicked() {
                                                    action_delete = Some(entry.id);
                                                }
                                                let en_lbl = ui_text(if entry.enabled { "启用" } else { "停用" });
                                                let en_ic = if entry.enabled { Icon::CheckCircle } else { Icon::PauseCircle };
                                                let en_tint = if entry.enabled { theme.success } else { theme.ink_tertiary };
                                                let en_bg = if entry.enabled { theme.success_soft } else { theme.surface_subtle };
                                                if row_action_btn(ui, theme, icon_ops, &en_lbl, en_ic, entry.enabled, en_tint, en_bg, false).clicked() {
                                                    action_toggle = Some(entry.id);
                                                }
                                                if row_action_btn(ui, theme, icon_ops, &ui_text("编辑"), Icon::Edit, false, theme.ink, theme.surface_subtle, false).clicked() {
                                                    action_edit = Some(entry.clone());
                                                }
                                                let pin_ic = if entry.pinned { Icon::PinFilled } else { Icon::Pin };
                                                if row_action_btn(ui, theme, icon_ops, &ui_text("置顶"), pin_ic, entry.pinned, theme.accent, theme.accent_soft, false).clicked() {
                                                    action_pin = Some(entry.id);
                                                }
                                            });
                                        });
                                    })
                                    .response;
                                let row_rect = row_resp.rect;
                                let click_rect = egui::Rect::from_min_max(
                                    row_rect.min,
                                    egui::pos2((row_rect.right() - col_ops - 20.0).max(row_rect.left() + 40.0), row_rect.bottom()),
                                );
                                let click_resp = ui.interact(click_rect, Id::new(("lex_row", entry.id)), Sense::click());
                                if click_resp.clicked() {
                                    state.selected_lexicon_id = Some(entry.id);
                                }
                                if click_resp.double_clicked() {
                                    action_edit = Some(entry.clone());
                                }
                                hairline_divider(ui, with_alpha(theme.border, 0.7));
                            }
                        });
                }

                // Footer keyboard shortcut bar
                hairline_divider(ui, theme.border);
                Frame::new()
                    .fill(with_alpha(theme.surface_subtle, 0.6))
                    .corner_radius(CornerRadius {
                        nw: 0,
                        ne: 0,
                        sw: Theme::CARD_RADIUS,
                        se: Theme::CARD_RADIUS,
                    })
                    .inner_margin(Margin::symmetric(16, 7))
                    .show(ui, |ui| {
                        ui.set_width(w - 32.0);
                        ui.horizontal(|ui| {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 12.0;
                                ui.label(
                                    RichText::new(ui_text_fmt("共显示 {0} 条", &[&filtered.len().to_string()]))
                                        .font(theme.font(TypeScale::Caption))
                                        .color(theme.ink_secondary),
                                );
                                // The hint gets what is left, so it never runs into the count.
                                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    draw_icon(ui, Icon::Keyboard, 13.5, theme.ink_tertiary);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(ui_text(
                                                "快捷键：⌘F 搜索 · ⌘N 新建 · ⌘Z 撤销 · ↑↓ 选择行 · 回车编辑（所有按钮均支持 Tab 聚焦）",
                                            ))
                                            .font(theme.font(TypeScale::Caption))
                                            .color(theme.ink_tertiary),
                                        )
                                        .truncate(),
                                    );
                                });
                            });
                        });
                    });
            });

        if let Some(id) = action_pin {
            state.toggle_entry_pinned(id);
        }
        if let Some(entry) = action_edit {
            state.lexicon_editor = Some(LexiconEditorModal::from_entry(&entry));
        }
        if let Some(id) = action_toggle {
            state.toggle_entry_enabled(id);
        }
        if let Some(id) = action_delete {
            state.delete_entry(id);
        }
    });
}

fn category_chip(ui: &mut Ui, theme: &Theme, title: &str, active: bool) -> bool {
    let st = ButtonStyle {
        bg: if active { theme.accent_soft } else { theme.surface },
        bg_hover: if active { theme.accent_soft } else { theme.surface_subtle },
        bg_active: theme.accent_soft,
        fg: if active { theme.accent } else { theme.ink_secondary },
        border: if active { theme.accent_border } else { theme.border },
        radius: 255,
        pad_x: 11.0,
        min_height: 29.0,
        min_width: 0.0,
        scale: TypeScale::Action,
        bold: active,
    };
    styled_button(ui, theme, title, None, None, st, true).clicked()
}

#[allow(clippy::too_many_arguments)]
fn row_action_btn(
    ui: &mut Ui,
    theme: &Theme,
    icon_only: bool,
    label: &str,
    icon: Icon,
    active: bool,
    tint: Color32,
    soft_bg: Color32,
    is_danger: bool,
) -> egui::Response {
    let fg = if active {
        tint
    } else if is_danger {
        theme.danger
    } else {
        theme.ink_secondary
    };
    let bg = if active { soft_bg } else { with_alpha(theme.surface_subtle, 0.78) };
    let st = ButtonStyle {
        bg,
        bg_hover: lerp_color(bg, tint, 0.12),
        bg_active: lerp_color(bg, tint, 0.20),
        fg,
        border: if active { with_alpha(tint, 0.45) } else { theme.border },
        radius: 7,
        pad_x: 7.5,
        min_height: theme.control_height() - 2.0,
        min_width: 0.0,
        scale: TypeScale::Note,
        bold: active,
    };
    if icon_only {
        styled_button(ui, theme, "", Some(icon), None, st, true).on_hover_text(label)
    } else {
        styled_button(ui, theme, label, Some(icon), None, st, true)
    }
}

fn export_json(state: &mut AppState) {
    let Some(path) = rfd::FileDialog::new()
        .set_title(&ui_text("导出清语词库与联想规则"))
        .set_file_name("qingyu-lexicon.json")
        .add_filter("JSON", &["json"])
        .save_file()
    else {
        return;
    };
    let json = {
        let guard = state.store.lock().expect("store lock");
        guard.export_json()
    };
    match json.map_err(|e| e.to_string()).and_then(|s| std::fs::write(&path, s).map_err(|e| e.to_string())) {
        Ok(()) => {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("qingyu-lexicon.json");
            state.show_banner(ui_text_fmt("已导出词库到 {0}", &[name]), false);
        }
        Err(err) => {
            state.show_banner(ui_text_fmt("导出失败：{0}", &[&err]), false);
        }
    }
}

pub fn render_editor_modal(ctx: &egui::Context, theme: &Theme, state: &mut AppState) {
    let Some(mut modal) = state.lexicon_editor.clone() else {
        return;
    };
    let draft = modal.to_draft_entry();
    let conflicts = {
        let guard = state.store.lock().expect("store lock");
        guard.detect_conflicts(&draft, modal.editing_id)
    };
    let has_blocking = conflicts.iter().any(|c| c.severity == ConflictSeverity::Error);
    let mut do_save = false;
    let mut do_cancel = false;

    let (_, backdrop) = modal_card(ctx, theme, "lexicon_editor_modal", vec2(580.0, 450.0), 16, |ui| {
        Frame::new().inner_margin(Margin::same(22)).show(ui, |ui| {
            let iw = ui.available_width();
            ui.set_width(iw);
            ui.spacing_mut().item_spacing.y = 12.0;

            ui.label(
                RichText::new(ui_text(if modal.editing_id.is_none() { "新建词条" } else { "编辑词条" }))
                    .font(theme.font_bold(TypeScale::Heading))
                    .color(theme.ink),
            );

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.label(RichText::new(ui_text("标准词条")).font(theme.font(TypeScale::Action)).color(theme.ink_secondary));
                styled_text_edit(
                    ui,
                    theme,
                    &mut modal.term,
                    &ui_text("例如：清语输入法 / Qwen3-ASR / 产品评审"),
                    false,
                    iw,
                    None,
                );
                if !draft.term.is_empty() {
                    ui.label(
                        RichText::new(ui_text_fmt(
                            "自动拼音：{0}   首字母：{1}",
                            &[&draft.pinyin, &draft.initials],
                        ))
                        .font(theme.font(TypeScale::Note))
                        .color(theme.accent),
                    );
                }
            });

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(ui_text("分类")).font(theme.font(TypeScale::Action)).color(theme.ink_secondary));
                    egui::ComboBox::from_id_salt("lex_edit_cat").icon(combo_chevron)
                        .width(150.0)
                        .selected_text(RichText::new(modal.category.title()).font(theme.font(TypeScale::Action)))
                        .show_ui(ui, |ui| {
                            for cat in LexiconCategory::ALL {
                                ui.selectable_value(&mut modal.category, cat, cat.title());
                            }
                        });
                });
                ui.add_space(20.0);
                ui.vertical(|ui| {
                    ui.add_space(18.0);
                    checkbox_row(ui, theme, &mut modal.pinned, &ui_text("置顶（提高热词与同音排序优先级）"), false);
                });
            });

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.label(
                    RichText::new(ui_text("误识别别名（用逗号分隔；拼写差异大或含数字/否定词时默认仅作建议）"))
                        .font(theme.font(TypeScale::Action))
                        .color(theme.ink_secondary),
                );
                styled_text_edit(
                    ui,
                    theme,
                    &mut modal.aliases_text,
                    &ui_text("例如：Git Hub, git hub, github"),
                    false,
                    iw,
                    None,
                );
            });

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.label(RichText::new(ui_text("备注（可选）")).font(theme.font(TypeScale::Action)).color(theme.ink_secondary));
                styled_text_edit(
                    ui,
                    theme,
                    &mut modal.note,
                    &ui_text("例如：常与某个同音词混淆"),
                    false,
                    iw,
                    None,
                );
            });

            if !conflicts.is_empty() {
                Frame::new()
                    .fill(if has_blocking { theme.danger_soft } else { theme.warning_soft })
                    .stroke(Stroke::new(1.0_f32, if has_blocking { theme.danger_border } else { theme.warning_border }))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(iw - 20.0);
                        for c in &conflicts {
                            let col = match c.severity {
                                ConflictSeverity::Error => theme.danger,
                                ConflictSeverity::Warning => theme.warning,
                                ConflictSeverity::Info => theme.accent,
                            };
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!("[{}] {}", c.severity.label(), c.message))
                                        .font(theme.font(TypeScale::Note))
                                        .color(col),
                                )
                                .wrap(),
                            );
                        }
                    });
            }

            ui.with_layout(Layout::bottom_up(Align::RIGHT), |ui| {
                ui.horizontal(|ui| {
                    let save_lbl = ui_text(if has_blocking { "合并到已有词条" } else { "保存" });
                    if primary_button_enabled(ui, theme, &save_lbl, None, !draft.term.is_empty()).clicked() {
                        do_save = true;
                    }
                    if secondary_button(ui, theme, &ui_text("取消"), None).clicked() {
                        do_cancel = true;
                    }
                    if has_blocking {
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.label(
                                RichText::new(ui_text("请修改词条名，或点击「合并到已有词条」"))
                                    .font(theme.font(TypeScale::Note))
                                    .color(theme.danger),
                            );
                        });
                    }
                });
            });
        });
    });

    if do_save {
        let entry = modal.to_draft_entry();
        state.lexicon_editor = None;
        state.save_entry(entry);
    } else if do_cancel || backdrop {
        state.lexicon_editor = None;
    } else {
        state.lexicon_editor = Some(modal);
    }
}

pub fn render_import_modal(ctx: &egui::Context, theme: &Theme, state: &mut AppState) {
    let Some(mut modal) = state.lexicon_import.take() else {
        return;
    };
    let entries_len = state.entries.len();
    let cache_valid = modal.preview_cache.as_ref().is_some_and(|c| {
        c.text_version == modal.text_version
            && c.file_extension == modal.file_extension
            && c.category == modal.category
            && c.entries_len == entries_len
    });
    if !cache_valid {
        let preview = {
            let guard = state.store.lock().expect("store lock");
            guard.preview_import(&modal.raw_text, modal.category, modal.file_extension.as_deref())
        };
        modal.preview_cache = Some(std::sync::Arc::new(crate::state::LexiconImportCache {
            text_version: modal.text_version,
            file_extension: modal.file_extension.clone(),
            category: modal.category,
            entries_len,
            preview,
        }));
    }
    let cached = std::sync::Arc::clone(modal.preview_cache.as_ref().expect("preview cache"));
    let preview = &cached.preview;
    let effective_count = preview.add_count()
        + if modal.merge_existing { preview.merge_count() } else { 0 }
        + if modal.skip_conflicts { 0 } else { preview.conflict_count() };

    let mut do_apply = false;
    let mut do_cancel = false;

    let (_, backdrop) = modal_card(ctx, theme, "lexicon_import_modal", vec2(842.0, 546.0), 16, |ui| {
        Frame::new().inner_margin(Margin::same(20)).show(ui, |ui| {
            let iw = ui.available_width();
            ui.set_width(iw);
            ui.spacing_mut().item_spacing.y = 12.0;

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(ui_text("批量导入词库（带预览）"))
                            .font(theme.font_bold(TypeScale::Heading))
                            .color(theme.ink),
                    );
                    ui.label(
                        RichText::new(ui_text("支持纯词、误识别 -> 标准词、TSV、CSV 和清语 JSON（只导入词条，不导入联想）。"))
                            .font(theme.font(TypeScale::Action))
                            .color(theme.ink_secondary),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if secondary_button(ui, theme, &ui_text("从文件读取…"), Some(Icon::Folder)).clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Lexicon", &["txt", "tsv", "csv", "json"])
                            .pick_file()
                        {
                            match std::fs::read_to_string(&path) {
                                Ok(text) => {
                                    modal.raw_text = text;
                                    modal.text_version = modal.text_version.wrapping_add(1);
                                    modal.file_extension = path.extension().and_then(|e| e.to_str()).map(str::to_string);
                                    modal.read_error = None;
                                }
                                Err(_) => {
                                    modal.raw_text.clear();
                                    modal.text_version = modal.text_version.wrapping_add(1);
                                    modal.file_extension = None;
                                    modal.read_error = Some(ui_text("无法读取文件，请检查 UTF-8 编码"));
                                }
                            }
                        }
                    }
                });
            });

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                ui.label(RichText::new(ui_text("默认分类：")).font(theme.font(TypeScale::Action)).color(theme.ink));
                egui::ComboBox::from_id_salt("lex_import_cat").icon(combo_chevron)
                    .width(120.0)
                    .selected_text(RichText::new(modal.category.title()).font(theme.font(TypeScale::Action)))
                    .show_ui(ui, |ui| {
                        for cat in LexiconCategory::ALL {
                            ui.selectable_value(&mut modal.category, cat, cat.title());
                        }
                    });
                checkbox_row(ui, theme, &mut modal.skip_conflicts, &ui_text("跳过冲突行"), false);
                checkbox_row(ui, theme, &mut modal.merge_existing, &ui_text("已有词条合并新增别名"), false);
            });

            let left_w = 270.0;
            let right_w = (iw - left_w - 12.0).max(280.0);
            let pane_h = 330.0;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                ui.allocate_ui_with_layout(vec2(left_w, pane_h + 26.0), Layout::top_down(Align::LEFT), |ui| {
                    ui.set_width(left_w);
                    ui.set_max_width(left_w);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(ui_text("输入内容")).font(theme.font_bold(TypeScale::Action)).color(theme.ink_secondary));
                        if let Some(ref err) = modal.read_error {
                            ui.label(RichText::new(err).font(theme.font(TypeScale::Caption)).color(theme.danger));
                        }
                        if styled_multiline_edit(
                            ui,
                            theme,
                            "lex_import_raw",
                            &mut modal.raw_text,
                            "词条1\n误识别 -> 标准词",
                            pane_h,
                            theme.surface,
                            TypeScale::Action,
                            true,
                        )
                        .changed()
                        {
                            modal.text_version = modal.text_version.wrapping_add(1);
                        }
                    });
                });

                ui.allocate_ui_with_layout(vec2(right_w, pane_h + 26.0), Layout::top_down(Align::LEFT), |ui| {
                    ui.set_width(right_w);
                    ui.set_max_width(right_w);
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(ui_text("导入预览")).font(theme.font_bold(TypeScale::Action)).color(theme.ink_secondary));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 5.0;
                                let bad = preview.conflict_count() + preview.invalid_count();
                                if bad > 0 {
                                    pill_tag(ui, theme, &ui_text_fmt("异常 {0}", &[&bad.to_string()]), theme.warning, theme.warning_soft, Color32::TRANSPARENT, None);
                                }
                                pill_tag(ui, theme, &ui_text_fmt("跳过 {0}", &[&preview.duplicate_count().to_string()]), theme.ink_secondary, theme.surface_subtle, Color32::TRANSPARENT, None);
                                pill_tag(ui, theme, &ui_text_fmt("合并 {0}", &[&preview.merge_count().to_string()]), theme.accent, theme.accent_soft, Color32::TRANSPARENT, None);
                                pill_tag(ui, theme, &ui_text_fmt("新增 {0}", &[&preview.add_count().to_string()]), theme.success, theme.success_soft, Color32::TRANSPARENT, None);
                            });
                        });
                        Frame::new()
                            .fill(theme.surface)
                            .stroke(Stroke::new(1.0_f32, theme.border))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::same(6))
                            .show(ui, |ui| {
                                ui.set_min_size(vec2(right_w - 12.0, pane_h - 12.0));
                                ScrollArea::vertical()
                                    .id_salt("lex_import_preview_scroll")
                                    .max_height(pane_h - 12.0)
                                    .show(ui, |ui| {
                                        ui.set_width(right_w - 12.0);
                                        ui.spacing_mut().item_spacing.y = 4.0;
                                        for row in &preview.rows {
                                            let (fg, bg, ic) = match row.status {
                                                ImportRowStatus::Add => (theme.success, theme.success_soft, Icon::Plus),
                                                ImportRowStatus::Merge => (theme.accent, theme.accent_soft, Icon::Refresh),
                                                ImportRowStatus::Duplicate => (theme.ink_tertiary, theme.surface_subtle, Icon::Info),
                                                ImportRowStatus::Conflict => (theme.warning, theme.warning_soft, Icon::AlertTriangle),
                                                ImportRowStatus::Invalid => (theme.danger, theme.danger_soft, Icon::XCircle),
                                            };
                                            Frame::new()
                                                .fill(with_alpha(theme.surface_subtle, 0.65))
                                                .corner_radius(CornerRadius::same(7))
                                                .inner_margin(Margin::same(7))
                                                .show(ui, |ui| {
                                                    ui.set_width(right_w - 26.0);
                                                    ui.horizontal(|ui| {
                                                        ui.label(
                                                            RichText::new(format!("L{}", row.line_number))
                                                                .font(theme.font_mono(TypeScale::Caption))
                                                                .color(theme.ink_tertiary),
                                                        );
                                                        pill_tag(ui, theme, &row.status.label(), fg, bg, Color32::TRANSPARENT, Some(ic));
                                                        ui.vertical(|ui| {
                                                            let heading = if row.term.is_empty() { &row.raw_line } else { &row.term };
                                                            ui.label(RichText::new(heading).font(theme.font_bold(TypeScale::Action)).color(theme.ink));
                                                            ui.label(RichText::new(&row.detail).font(theme.font(TypeScale::Caption)).color(theme.ink_secondary));
                                                        });
                                                    });
                                                });
                                        }
                                    });
                            });
                    });
                });
            });

            ui.with_layout(Layout::bottom_up(Align::RIGHT), |ui| {
                ui.horizontal(|ui| {
                    let lbl = ui_text_fmt("确认导入 {0} 项", &[&effective_count.to_string()]);
                    if primary_button_enabled(ui, theme, &lbl, None, effective_count > 0).clicked() {
                        do_apply = true;
                    }
                    if secondary_button(ui, theme, &ui_text("取消"), None).clicked() {
                        do_cancel = true;
                    }
                });
            });
        });
    });

    if do_apply {
        let apply_preview = if cached.text_version == modal.text_version
            && cached.file_extension == modal.file_extension
            && cached.category == modal.category
            && cached.entries_len == entries_len
        {
            cached.preview.clone()
        } else {
            let guard = state.store.lock().expect("store lock");
            guard.preview_import(&modal.raw_text, modal.category, modal.file_extension.as_deref())
        };
        state.apply_import_preview(&apply_preview, modal.skip_conflicts, modal.merge_existing);
        state.lexicon_import = None;
    } else if do_cancel || backdrop {
        state.lexicon_import = None;
    } else {
        state.lexicon_import = Some(modal);
    }
}

/// Alias chips of one entry. They wrap inside the column and are all laid out on the same line,
/// centered in the row when a single line is enough.
fn alias_chips(ui: &mut Ui, theme: &Theme, entry: &LexiconEntry, width: f32) {
    const GAP: f32 = 4.0;
    const PAD_X: f32 = 7.0;
    const RISK_ICON: f32 = 11.5;
    let font = theme.font(TypeScale::Caption);
    let height = (wrapped_height(ui, "Ag", font.clone(), f32::INFINITY) + 7.0).round();
    let chips: Vec<_> = entry
        .aliases
        .iter()
        .map(|alias| {
            let high = ChineseFormatter::classify_alias_risk(alias, entry).0 == EditRisk::High;
            let color = if high { theme.warning } else { theme.ink_secondary };
            let galley = ui.painter().layout_no_wrap(alias.clone(), font.clone(), color);
            let icon_w = if high { RISK_ICON + 3.0 } else { 0.0 };
            (high, color, icon_w, vec2((galley.size().x + icon_w + 2.0 * PAD_X).ceil(), height), galley)
        })
        .collect();

    let total = chips.iter().map(|c| c.3.x + GAP).sum::<f32>() - GAP;
    if total <= width && entry.note.is_empty() {
        ui.add_space(((36.0 - height) * 0.5).max(0.0));
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
        for (high, color, icon_w, size, galley) in chips {
            let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
            if ui.is_rect_visible(rect) {
                let p = ui.painter();
                let (fill, border) = if high {
                    (theme.warning_soft, theme.warning_border)
                } else {
                    (theme.surface_subtle, theme.border)
                };
                p.rect_filled(rect, CornerRadius::same(6), fill);
                p.rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0_f32, border), StrokeKind::Inside);
                let x = rect.left() + PAD_X;
                if high {
                    let center = pos2(x + RISK_ICON * 0.5, rect.center().y);
                    paint_icon(p, Rect::from_center_size(center, vec2(RISK_ICON, RISK_ICON)), Icon::ShieldAlert, color);
                }
                p.galley(pos2(x + icon_w, rect.center().y - galley.size().y * 0.5), galley, color);
            }
            resp.on_hover_text(ui_text(if high {
                "高风险别名：命中时仅作为建议，不静默替换"
            } else {
                "低风险别名：命中时自动替换并可撤销"
            }));
        }
    });
}
