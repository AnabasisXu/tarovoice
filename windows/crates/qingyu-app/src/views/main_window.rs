use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, CursorIcon, Frame, Id, Layout, Margin, Rect,
    RichText, ScrollArea, Sense, Stroke, Ui,
};
use qingyu_core::{ui_text, ui_text_fmt};

use crate::icons::{draw_icon, paint_icon, Icon};
use crate::onboarding::render_onboarding_modal;
use crate::porcelain::porcelain;
use crate::state::{AppState, AppTab, LauncherState, APP_VERSION};
use crate::theme::{with_alpha, Theme, TypeScale};
use crate::views::{engines, history, home, lexicon, modes, permissions, shortcuts, theme as theme_view};
use crate::widgets::{
    compact_switch, elided_galley, hairline_divider, icon_button, keyboard_focus_ring, language_menu_ui, logo_mark,
    styled_button, text_width, window_buttons, window_drag_area,
    ButtonStyle,
};

pub fn render_main_window(ctx: &egui::Context, theme: &Theme, state: &mut AppState) {
    // Snapshot popup state before any ComboBox/menu closes itself on Escape earlier in the frame.
    state.frame_had_popup = ctx.memory(|m| m.any_popup_open());
    // Back from the system settings, with the answer.
    if ctx.input(|i| i.events.contains(&egui::Event::WindowFocused(true))) {
        state.refresh_permissions();
    }
    let sidebar_w = theme.sidebar_width();

    egui::SidePanel::left("qingyu_sidebar")
        .exact_width(sidebar_w)
        .resizable(false)
        .show_separator_line(!theme.is_pearl())
        .frame(Frame::new().fill(theme.sidebar).inner_margin(Margin::ZERO))
        .show(ctx, |ui| {
            // Paint crisp 1px right border hairline
            let full_rect = ui.max_rect();
            if !theme.is_pearl() {
                ui.painter().line_segment(
                    [pos2(full_rect.right() - 0.5, full_rect.top()), pos2(full_rect.right() - 0.5, full_rect.bottom())],
                    Stroke::new(1.0_f32, theme.border),
                );
            }

            // Header, which also moves the window
            window_drag_area(ui, Rect::from_min_size(full_rect.min, vec2(sidebar_w, 72.0)), "sidebar_header");
            Frame::new()
                .inner_margin(Margin::symmetric(16, 14))
                .show(ui, |ui| {
                    ui.set_width(sidebar_w - 32.0);
                    // Selectable text would take the drag.
                    ui.style_mut().interaction.selectable_labels = false;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 11.0;
                        logo_mark(ui, theme, state.logo_texture.as_ref(), 44.0, false);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(
                                RichText::new(ui_text("清语输入法"))
                                    .font(theme.font_bold(TypeScale::Heading))
                                    .color(theme.ink),
                            );
                            ui.label(
                                RichText::new("TaroVoice")
                                    .font(theme.font(TypeScale::Caption))
                                    .color(theme.ink_tertiary),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if let Some(lang) = language_menu_ui(
                                ui,
                                theme,
                                state.ui_preferences.interface_language,
                                true,
                                "sidebar_lang",
                            ) {
                                state.select_language(lang);
                            }
                        });
                    });
                });

            // Footer pinned to bottom
            egui::TopBottomPanel::bottom("qingyu_sidebar_footer")
                .frame(
                    Frame::new()
                        .fill(theme.sidebar)
                        .inner_margin(Margin {
                            left: 12,
                            right: 12,
                            top: 4,
                            bottom: 12,
                        }),
                )
                .show_separator_line(false)
                .show_inside(ui, |ui| {
                    render_sidebar_footer(ui, theme, state, sidebar_w - 24.0);
                });

            // Scrollable nav section in between
            let nav_h = ui.available_height();
            ScrollArea::vertical()
                .id_salt("sidebar_nav")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    Frame::new().inner_margin(Margin::symmetric(12, 0)).show(ui, |ui| {
                        ui.set_width(sidebar_w - 24.0);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        // Lower rows in a small window, so that every page stays in view. The rest is gaps and the line.
                        let row_h = ((nav_h - 29.0) / AppTab::ALL.len() as f32).clamp(32.0, 38.0);
                        for tab in AppTab::ALL {
                            if tab == AppTab::Engines {
                                Frame::new().inner_margin(Margin::symmetric(10, 4)).show(ui, |ui| {
                                    hairline_divider(ui, theme.border);
                                });
                            }
                            if nav_row(ui, theme, tab, state.selected_tab == tab, vec2(sidebar_w - 24.0, row_h)) {
                                state.selected_tab = tab;
                            }
                        }
                    });
                });
        });

    // Main content canvas
    egui::CentralPanel::default()
        .frame(Frame::new().fill(theme.canvas).inner_margin(Margin::ZERO))
        .show(ctx, |ui| {
            match state.selected_tab {
                AppTab::Home => home::title_bar(ui, theme, state),
                AppTab::Shortcuts => shortcuts::title_bar(ui, theme, state),
                AppTab::Lexicon => lexicon::title_bar(ui, theme, state),
                AppTab::Modes => modes::title_bar(ui, theme, state),
                AppTab::Engines => engines::title_bar(ui, theme, state),
                AppTab::Theme => theme_view::title_bar(ui, theme, state),
                AppTab::History => history::title_bar(ui, theme, state),
                AppTab::Permissions => permissions::title_bar(ui, theme, state),
            }
            render_unfinished_strips(ui, theme, state);
            match state.selected_tab {
                AppTab::Home => home::render(ui, theme, state),
                AppTab::Shortcuts => shortcuts::render(ui, theme, state),
                AppTab::Lexicon => lexicon::render(ui, theme, state),
                AppTab::Modes => modes::render(ui, theme, state),
                AppTab::Engines => engines::render(ui, theme, state),
                AppTab::Theme => theme_view::render(ui, theme, state),
                AppTab::History => history::render(ui, theme, state),
                AppTab::Permissions => permissions::render(ui, theme, state),
            }
        });

    crate::invitation::render(ctx, theme, state, sidebar_w);

    // Bottom floating status banner
    if let Some((msg, can_undo, _)) = state.status_banner.clone() {
        let show_undo = can_undo
            && state.selected_tab == AppTab::Lexicon
            && state.latest_undo_label().is_some();
        let undo = ui_text("撤销");
        let mut clicked_undo = false;
        egui::Area::new(Id::new("status_banner"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_BOTTOM, vec2(sidebar_w * 0.5, -18.0))
            .show(ctx, |ui| {
                Frame::new()
                    .fill(theme.surface)
                    .stroke(Stroke::new(1.0_f32, theme.accent_border))
                    .corner_radius(CornerRadius::same(22))
                    .shadow(theme.soft_shadow())
                    .inner_margin(Margin::symmetric(14, 9))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            draw_icon(ui, Icon::Info, 16.0, theme.accent);
                            // Long messages wrap inside the page instead of running over the sidebar.
                            let undo_w = if show_undo { text_width(ui, &undo, theme.font(TypeScale::Action)) + 30.0 } else { 0.0 };
                            let text_w = (ctx.screen_rect().width() - sidebar_w - 48.0 - 28.0 - 26.0 - undo_w).max(160.0);
                            ui.label(ui.painter().layout(msg, theme.font(TypeScale::Action), theme.ink, text_w));
                            if show_undo {
                                let mut st = ButtonStyle::accent_soft(theme);
                                st.radius = 255;
                                st.min_height = 26.0;
                                st.pad_x = 10.0;
                                st.border = Color32::TRANSPARENT;
                                if styled_button(ui, theme, &undo, None, None, st, true).clicked() {
                                    clicked_undo = true;
                                }
                            }
                        });
                    });
            });
        if clicked_undo {
            state.undo_lexicon_action();
        }
    }

    // Modals (Lexicon editor / import are rendered from main window so they cover the full window)
    if state.lexicon_editor.is_some() {
        lexicon::render_editor_modal(ctx, theme, state);
    }
    if state.lexicon_import.is_some() {
        lexicon::render_import_modal(ctx, theme, state);
    }
    if state.show_onboarding {
        render_onboarding_modal(ctx, theme, state);
    }
    window_buttons(ctx, theme);
    keyboard_focus_ring(ctx, theme);
}

/// Unfinished dictations, shown on every page until the user deals with them.
fn render_unfinished_strips(ui: &mut Ui, theme: &Theme, state: &mut AppState) {
    if let Some((app, _)) = state.unconfirmed_private_text.front() {
        let msg = ui_text_fmt("「{0}」有一段文字尚未上屏。隐私应用的内容不写入历史，退出后即清除。", &[app]);
        match notice_strip(ui, theme, &msg, &[(ui_text("复制"), Some(Icon::Copy), false), (ui_text("丢弃"), None, true)]) {
            Some(0) => state.copy_unconfirmed_private_text(),
            Some(_) => { state.unconfirmed_private_text.pop_front(); }
            None => {}
        }
    }
    if state.recovered_audio_files.is_empty() {
        return;
    }
    let count = state.recovered_audio_files.len().to_string();
    // These recordings exist nowhere else, so deleting them takes a second click.
    let confirm_id = Id::new("recovered_audio_confirm_delete");
    if ui.data(|d| d.get_temp::<bool>(confirm_id)).unwrap_or(false) {
        let msg = format!("{}{}", ui_text_fmt("删除 {0} 段未识别的录音？", &[&count]), ui_text("删除后无法恢复。"));
        let clicked = notice_strip(ui, theme, &msg, &[(ui_text("确认删除"), None, true), (ui_text("取消"), None, false)]);
        if clicked == Some(0) {
            state.delete_recovered_audio_files();
        }
        if clicked.is_some() {
            ui.data_mut(|d| d.insert_temp(confirm_id, false));
        }
        return;
    }
    let buttons = [
        (ui_text("重试识别"), Some(Icon::Refresh), false),
        (ui_text("打开文件夹"), Some(Icon::Folder), false),
        (ui_text("删除"), None, true),
        (ui_text("忽略"), None, false),
    ];
    match notice_strip(ui, theme, &ui_text_fmt("{0} 段录音尚未完成识别（保留 7 天）", &[&count]), &buttons) {
        Some(0) => state.retry_recovered_audio(),
        Some(1) => state.open_recovered_audio_folder(),
        Some(2) => ui.data_mut(|d| d.insert_temp(confirm_id, true)),
        Some(_) => state.dismiss_recovered_audio_notice(),
        None => {}
    }
}

/// One-line warning with buttons that moves the buttons below the text when space is short.
/// Returns the index of the clicked button.
fn notice_strip(ui: &mut Ui, theme: &Theme, msg: &str, buttons: &[(String, Option<Icon>, bool)]) -> Option<usize> {
    let mut clicked = None;
    Frame::new()
        .fill(theme.warning_soft)
        .stroke(Stroke::new(1.0_f32, theme.warning_border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 8))
        .outer_margin(Margin {
            left: 24,
            right: 24,
            top: 14,
            bottom: 0,
        })
        .show(ui, |ui| {
            ui.set_width((ui.available_width()).max(200.0));
            let mut button = |ui: &mut Ui, i: usize| {
                let (label, icon, danger) = &buttons[i];
                let mut style = ButtonStyle::subtle(theme);
                style.min_height = 26.0;
                style.pad_x = 9.0;
                style.scale = TypeScale::Note;
                if *danger {
                    style.fg = theme.danger;
                }
                if styled_button(ui, theme, label, *icon, None, style, true).clicked() {
                    clicked = Some(i);
                }
            };
            let width = |text: &str, scale: TypeScale| {
                ui.painter().layout_no_wrap(text.to_owned(), theme.font(scale), theme.ink).size().x
            };
            let btns_w: f32 = buttons
                .iter()
                .map(|(label, icon, _)| width(label, TypeScale::Note) + 26.0 + if icon.is_some() { 18.0 } else { 0.0 })
                .sum::<f32>()
                + 6.0;
            let text_w = width(msg, TypeScale::Action) + 28.0;
            let avail = ui.available_width();
            let label = |ui: &mut Ui, wrap: bool| {
                draw_icon(ui, Icon::AlertCircle, 15.0, theme.warning);
                let text = egui::Label::new(RichText::new(msg).font(theme.font(TypeScale::Action)).color(theme.ink));
                ui.add(if wrap { text.wrap() } else { text.truncate() });
            };
            if text_w + btns_w <= avail {
                let btn_h = (theme.font(TypeScale::Note).size + 14.0).max(26.0);
                let row_h = (theme.font(TypeScale::Action).size + 14.0).max(btn_h + 2.0);
                ui.allocate_ui_with_layout(vec2(avail, row_h), Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for i in (0..buttons.len()).rev() {
                        button(ui, i);
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        label(ui, false);
                    });
                });
            } else {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    label(ui, true);
                });
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    for i in 0..buttons.len() {
                        button(ui, i);
                    }
                });
            }
        });
    clicked
}

fn nav_row(
    ui: &mut Ui,
    theme: &Theme,
    tab: AppTab,
    selected: bool,
    size: egui::Vec2,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if selected && theme.is_pearl() {
            p.add(porcelain(p, theme, rect, CornerRadius::same(11)));
        } else if selected {
            p.rect_filled(rect, CornerRadius::same(11), theme.surface);
            // Accent bar on the inner left edge of the pill, as on macOS.
            let bar = Rect::from_min_size(pos2(rect.left(), rect.center().y - 9.5), vec2(3.0, 19.0));
            p.rect_filled(bar, CornerRadius::same(2), theme.accent);
        } else if resp.hovered() {
            let shade = if theme.is_pearl() { with_alpha(theme.ink, 0.04) } else { with_alpha(theme.surface, 0.55) };
            p.rect_filled(rect, CornerRadius::same(11), shade);
        }

        let fg = if selected { theme.accent } else { theme.ink_secondary };
        let ic_rect = Rect::from_center_size(pos2(rect.left() + 23.0, rect.center().y), vec2(17.0, 17.0));
        paint_icon(p, ic_rect, tab.icon(), fg);

        let font = if selected { theme.font_bold(TypeScale::Body) } else { theme.font(TypeScale::Body) };
        p.text(pos2(rect.left() + 44.0, rect.center().y), Align2::LEFT_CENTER, tab.title(), font, if selected && theme.is_pearl() { theme.ink } else { fg });
    }
    resp.clicked()
}

enum FooterMark {
    Icon(Icon),
    Dot(Color32),
}

/// One line of the sidebar footer, in the same columns as `nav_row`. Returns the response of its text.
#[allow(clippy::too_many_arguments)]
fn footer_row(
    ui: &mut Ui,
    theme: &Theme,
    width: f32,
    mark: FooterMark,
    title: &str,
    note: Option<&str>,
    control_w: f32,
    control: impl FnOnce(&mut Ui),
) -> egui::Response {
    const GAP: f32 = 2.0;
    let id = ui.id().with(("footer_row", title));
    let title_font = theme.font(TypeScale::Action);
    let note_font = theme.font(TypeScale::Caption);
    let text_h = title_font.size + note.map_or(0.0, |_| GAP + note_font.size);
    let (rect, _) = ui.allocate_exact_size(vec2(width, (text_h + 18.0).max(38.0)), Sense::hover());
    let control_rect = Rect::from_min_max(pos2(rect.right() - 10.0 - control_w, rect.top()), pos2(rect.right() - 10.0, rect.bottom()));
    let text_left = rect.left() + 44.0;
    let text_w = control_rect.left() - 6.0 - text_left;

    let p = ui.painter();
    let mark_center = pos2(rect.left() + 23.0, rect.center().y);
    match mark {
        FooterMark::Icon(icon) => {
            paint_icon(p, Rect::from_center_size(mark_center, vec2(17.0, 17.0)), icon, theme.ink_secondary);
        }
        FooterMark::Dot(color) => {
            p.circle_filled(mark_center, 4.0, color);
        }
    }
    let title = elided_galley(p, title, title_font, theme.ink, text_w);
    let note = note.map(|note| {
        // Too long for “DeepSeek · Ready”: the name is enough, the dot already shows the state.
        let fits = p.layout_no_wrap(note.to_string(), note_font.clone(), theme.ink_tertiary).size().x <= text_w;
        let shown = if fits { note } else { note.split(" · ").next().unwrap_or(note) };
        elided_galley(p, shown, note_font, theme.ink_tertiary, text_w)
    });
    let total_h = title.size().y + note.as_ref().map_or(0.0, |g| GAP + g.size().y);
    let top = rect.center().y - total_h * 0.5;
    let note_top = top + title.size().y + GAP;
    p.galley(pos2(text_left, top), title, theme.ink);
    if let Some(note) = note {
        p.galley(pos2(text_left, note_top), note, theme.ink_tertiary);
    }

    let mut side = ui.new_child(
        egui::UiBuilder::new().id_salt(id).max_rect(control_rect).layout(Layout::right_to_left(Align::Center)),
    );
    control(&mut side);
    let text_rect = Rect::from_min_max(rect.min, pos2(control_rect.left() - 2.0, rect.bottom()));
    ui.interact(text_rect, id, Sense::click())
}

fn render_sidebar_footer(ui: &mut Ui, theme: &Theme, state: &mut AppState, width: f32) {
    ui.set_width(width);
    ui.spacing_mut().item_spacing.y = 2.0;
    Frame::new().inner_margin(Margin::symmetric(10, 4)).show(ui, |ui| {
        hairline_divider(ui, theme.border);
    });

    // 1. Desktop widget
    let mut widget_on = state.launcher != LauncherState::Closed;
    let mut widget_changed = false;
    footer_row(ui, theme, width, FooterMark::Icon(Icon::Panel), &ui_text("桌面浮标"), None, 40.0, |ui| {
        widget_changed = compact_switch(ui, theme, "sidebar_launcher_sw", &mut widget_on).changed();
    });
    if widget_changed {
        state.launcher = if widget_on { LauncherState::Compact } else { LauncherState::Closed };
    }

    // 2. AI polish
    let mut ai_on = state.settings.ai_polish_enabled;
    let ai_dot = if !ai_on {
        with_alpha(theme.ink_tertiary, 0.45)
    } else if !state.is_rewrite_configured_cached(None, None) || state.last_polish_failed {
        theme.warning
    } else {
        theme.ready()
    };
    let ai_summary = state.ai_polish_status_summary();
    let mut ai_changed = false;
    let ai_text = footer_row(ui, theme, width, FooterMark::Dot(ai_dot), &ui_text("AI 润色"), Some(&ai_summary), 40.0, |ui| {
        ai_changed = compact_switch(ui, theme, "sidebar_ai_polish_sw", &mut ai_on).changed();
    })
    .on_hover_cursor(CursorIcon::PointingHand);
    if ai_changed {
        state.toggle_ai_polish(ai_on);
    } else if ai_text.clicked() {
        state.open_rewrite_settings();
    }

    // 3. Speech recognition
    let health = state.engine_health.clone();
    let dot = if health.is_healthy { theme.ready() } else { theme.warning };
    let engine = state.current_asr_title();
    let mut refresh = false;
    footer_row(ui, theme, width, FooterMark::Dot(dot), &engine, Some(&health.title), 28.0, |ui| {
        let tip = ui_text("重新检测识别引擎");
        refresh = icon_button(ui, theme, Icon::Refresh, 28.0, 14.0, theme.ink_tertiary, Color32::TRANSPARENT, true, &tip)
            .clicked();
    })
    .on_hover_text(&health.detail);
    if refresh {
        state.recheck_engine();
    }

    // 4. Version, updates and the setup guide
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.vertical(|ui| render_sidebar_version_badge(ui, theme, state, width - 38.0));
        let tip = ui_text("快速上手向导");
        if icon_button(ui, theme, Icon::HelpCircle, 28.0, 16.0, theme.ink_tertiary, Color32::TRANSPARENT, true, &tip).clicked() {
            state.onboarding_step = 0;
            state.show_onboarding = true;
        }
    });
}

fn render_sidebar_version_badge(ui: &mut Ui, theme: &Theme, _state: &mut AppState, width: f32) {
    ui.add_sized(
        vec2(width, 28.0),
        egui::Label::new(
            RichText::new(format!("v{APP_VERSION}"))
                .font(theme.font(TypeScale::Caption))
                .color(theme.ink_tertiary),
        )
        .selectable(false),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use qingyu_core::AppPalette;

    fn test_ctx() -> egui::Context {
        let ctx = egui::Context::default();
        let mut fonts = egui::FontDefinitions::default();
        let prop = fonts
            .families
            .get(&egui::FontFamily::Proportional)
            .cloned()
            .unwrap_or_default();
        fonts
            .families
            .insert(egui::FontFamily::Name(crate::theme::FONT_BOLD.into()), prop);
        ctx.set_fonts(fonts);
        ctx
    }

    #[test]
    fn notice_strip_stays_compact_inside_central_panel() {
        for w in [1200.0_f32, 640.0] {
            let ctx = test_ctx();
            let theme = Theme::new(AppPalette::MonoWarmGray, qingyu_core::PearlColour::Dawn, false);
            let mut strip_h = 0.0_f32;
            let mut below_top = 0.0_f32;
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(w, 800.0))),
                ..Default::default()
            };
            let _ = ctx.run(raw, |ctx| {
                egui::CentralPanel::default()
                    .frame(Frame::new().fill(theme.canvas).inner_margin(Margin::ZERO))
                    .show(ctx, |ui| {
                        let before_y = ui.cursor().top();
                        let buttons = ["重试识别", "打开文件夹", "删除", "忽略"].map(|b| (b.to_owned(), Some(Icon::Folder), false));
                        let _ = notice_strip(ui, &theme, "3 段录音尚未完成识别（保留 7 天）", &buttons);
                        let after_y = ui.cursor().top();
                        strip_h = after_y - before_y;
                        below_top = after_y;
                    });
            });
            assert!(
                strip_h > 24.0 && strip_h < 120.0,
                "w={w}: strip height {strip_h} must stay compact, not fill panel"
            );
            assert!(
                below_top < 140.0,
                "w={w}: main content starts too low at {below_top}"
            );
        }
    }
}
