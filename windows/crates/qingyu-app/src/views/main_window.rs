use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, CursorIcon, Frame, Id, Layout, Margin, Rect,
    RichText, ScrollArea, Sense, Stroke, Ui,
};
use qingyu_core::{format_byte_size, ui_text, ui_text_fmt};

use crate::icons::{draw_icon, paint_icon, Icon};
use crate::onboarding::render_onboarding_modal;
use crate::state::{AppState, AppTab, LauncherState, UpdateDownloadState, APP_VERSION};
use crate::theme::{with_alpha, Theme, TypeScale};
use crate::views::{associations, engines, history, lexicon, modes, permissions, sandbox, theme as theme_view};
use crate::widgets::{
    compact_switch, hairline_divider, icon_button, language_menu_ui, logo_mark, primary_button,
    secondary_button, styled_button, ButtonStyle,
};

pub fn render_main_window(ctx: &egui::Context, theme: &Theme, state: &mut AppState) {
    // Snapshot popup state before any ComboBox/menu closes itself on Escape earlier in the frame.
    state.frame_had_popup = ctx.memory(|m| m.any_popup_open());
    let sidebar_w = theme.sidebar_width();

    egui::SidePanel::left("qingyu_sidebar")
        .exact_width(sidebar_w)
        .resizable(false)
        .frame(Frame::new().fill(theme.sidebar).inner_margin(Margin::ZERO))
        .show(ctx, |ui| {
            // Paint crisp 1px right border hairline
            let full_rect = ui.max_rect();
            ui.painter().line_segment(
                [pos2(full_rect.right() - 0.5, full_rect.top()), pos2(full_rect.right() - 0.5, full_rect.bottom())],
                Stroke::new(1.0_f32, theme.border),
            );

            // Header
            Frame::new()
                .inner_margin(Margin::symmetric(16, 14))
                .show(ui, |ui| {
                    ui.set_width(sidebar_w - 32.0);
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
                                RichText::new("TaroBird Voice")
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
                            left: 16,
                            right: 16,
                            top: 8,
                            bottom: 16,
                        }),
                )
                .show_separator_line(false)
                .show_inside(ui, |ui| {
                    render_sidebar_footer(ui, theme, state, sidebar_w - 32.0);
                });

            // Scrollable nav section in between
            ScrollArea::vertical()
                .id_salt("sidebar_nav")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    Frame::new().inner_margin(Margin::symmetric(12, 0)).show(ui, |ui| {
                        ui.set_width(sidebar_w - 24.0);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for tab in AppTab::ALL {
                            if tab == AppTab::Engines {
                                Frame::new().inner_margin(Margin::symmetric(10, 4)).show(ui, |ui| {
                                    hairline_divider(ui, theme.border);
                                });
                            }
                            let count = match tab {
                                AppTab::Lexicon => Some(state.entries.len()),
                                AppTab::Associations => Some(state.associations.len()),
                                AppTab::History => {
                                    if state.history.is_empty() {
                                        None
                                    } else {
                                        Some(state.history.len())
                                    }
                                }
                                _ => None,
                            };
                            if nav_row(ui, theme, tab, state.selected_tab == tab, count, sidebar_w - 24.0) {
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
            if !state.recovered_audio_files.is_empty() {
                render_recovered_audio_strip(ui, theme, state);
            }
            match state.selected_tab {
                AppTab::Sandbox => sandbox::render(ui, theme, state),
                AppTab::Lexicon => lexicon::render(ui, theme, state),
                AppTab::Associations => associations::render(ui, theme, state),
                AppTab::Modes => modes::render(ui, theme, state),
                AppTab::Engines => engines::render(ui, theme, state),
                AppTab::Theme => theme_view::render(ui, theme, state),
                AppTab::History => history::render(ui, theme, state),
                AppTab::Permissions => permissions::render(ui, theme, state),
            }
        });

    // Bottom floating status banner
    if let Some((msg, can_undo, _)) = state.status_banner.clone() {
        let show_undo = can_undo && state.selected_tab == AppTab::Lexicon && state.latest_undo_label().is_some();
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
                            ui.label(
                                RichText::new(&msg)
                                    .font(theme.font(TypeScale::Action))
                                    .color(theme.ink),
                            );
                            if show_undo {
                                let mut st = ButtonStyle::accent_soft(theme);
                                st.radius = 255;
                                st.min_height = 26.0;
                                st.pad_x = 10.0;
                                st.border = Color32::TRANSPARENT;
                                if styled_button(ui, theme, &ui_text("撤销"), None, None, st, true).clicked() {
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
    if state.show_update_dialog {
        render_update_dialog(ctx, theme, state);
    }
}

fn render_recovered_audio_strip(ui: &mut Ui, theme: &Theme, state: &mut AppState) {
    let (open_clicked, delete_clicked, dismiss_clicked) =
        render_recovered_audio_strip_ui(ui, theme, state.recovered_audio_files.len());
    if open_clicked {
        state.open_recovered_audio_folder();
    } else if delete_clicked {
        state.delete_recovered_audio_files();
    } else if dismiss_clicked {
        state.dismiss_recovered_audio_notice();
    }
}

fn render_recovered_audio_strip_ui(ui: &mut Ui, theme: &Theme, count: usize) -> (bool, bool, bool) {
    let msg = ui_text_fmt("检测到 {0} 个上次中断保存的录音文件（保留 7 天）", &[&count.to_string()]);
    let mut open_clicked = false;
    let mut delete_clicked = false;
    let mut dismiss_clicked = false;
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
            let mut ghost = ButtonStyle::subtle(theme);
            ghost.min_height = 26.0;
            ghost.pad_x = 9.0;
            ghost.scale = TypeScale::Note;
            let mut del = ghost;
            del.fg = theme.danger;
            let lbl_open = ui_text("打开文件夹");
            let lbl_del = ui_text("删除");
            let lbl_dismiss = ui_text("忽略");
            let est_btn_w = |s: &str, has_icon: bool| {
                ui.painter()
                    .layout_no_wrap(s.to_string(), theme.font(TypeScale::Note), theme.ink)
                    .size()
                    .x
                    + 20.0
                    + if has_icon { 18.0 } else { 0.0 }
            };
            let btns_w = est_btn_w(&lbl_open, true)
                + est_btn_w(&lbl_del, false)
                + est_btn_w(&lbl_dismiss, false)
                + 24.0;
            let text_w = ui
                .painter()
                .layout_no_wrap(msg.clone(), theme.font(TypeScale::Action), theme.ink)
                .size()
                .x
                + 28.0;
            let avail = ui.available_width();
            if text_w + btns_w <= avail {
                let btn_h = (theme.font(TypeScale::Note).size + 14.0).max(26.0);
                let row_h = (theme.font(TypeScale::Action).size + 14.0).max(btn_h + 2.0);
                ui.allocate_ui_with_layout(
                    vec2(avail, row_h),
                    Layout::right_to_left(Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if styled_button(ui, theme, &lbl_dismiss, None, None, ghost, true).clicked()
                        {
                            dismiss_clicked = true;
                        }
                        if styled_button(ui, theme, &lbl_del, None, None, del, true).clicked() {
                            delete_clicked = true;
                        }
                        if styled_button(
                            ui,
                            theme,
                            &lbl_open,
                            Some(Icon::Folder),
                            None,
                            ghost,
                            true,
                        )
                        .clicked()
                        {
                            open_clicked = true;
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            draw_icon(ui, Icon::AlertCircle, 15.0, theme.warning);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&msg)
                                        .font(theme.font(TypeScale::Action))
                                        .color(theme.ink),
                                )
                                .truncate(),
                            );
                        });
                    },
                );
            } else {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    draw_icon(ui, Icon::AlertCircle, 15.0, theme.warning);
                    ui.add(
                        egui::Label::new(
                            RichText::new(&msg)
                                .font(theme.font(TypeScale::Action))
                                .color(theme.ink),
                        )
                        .wrap(),
                    );
                });
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    if styled_button(ui, theme, &lbl_open, Some(Icon::Folder), None, ghost, true)
                        .clicked()
                    {
                        open_clicked = true;
                    }
                    if styled_button(ui, theme, &lbl_del, None, None, del, true).clicked() {
                        delete_clicked = true;
                    }
                    if styled_button(ui, theme, &lbl_dismiss, None, None, ghost, true).clicked() {
                        dismiss_clicked = true;
                    }
                });
            }
        });
    (open_clicked, delete_clicked, dismiss_clicked)
}

fn nav_row(
    ui: &mut Ui,
    theme: &Theme,
    tab: AppTab,
    selected: bool,
    count: Option<usize>,
    width: f32,
) -> bool {
    let h = 38.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, h), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if selected {
            p.rect_filled(rect, CornerRadius::same(11), theme.surface);
            // Accent bar on the inner left edge of the pill, as on macOS.
            let bar = Rect::from_min_size(pos2(rect.left(), rect.center().y - 9.5), vec2(3.0, 19.0));
            p.rect_filled(bar, CornerRadius::same(2), theme.accent);
        } else if resp.hovered() {
            p.rect_filled(rect, CornerRadius::same(11), with_alpha(theme.surface, 0.55));
        }

        let fg = if selected { theme.accent } else { theme.ink_secondary };
        let ic_rect = Rect::from_center_size(pos2(rect.left() + 23.0, rect.center().y), vec2(17.0, 17.0));
        paint_icon(p, ic_rect, tab.icon(), fg);

        let font = if selected { theme.font_bold(TypeScale::Body) } else { theme.font(TypeScale::Body) };
        p.text(pos2(rect.left() + 44.0, rect.center().y), Align2::LEFT_CENTER, tab.title(), font, fg);

        if let Some(n) = count {
            let txt = n.to_string();
            let g = p.layout_no_wrap(txt, theme.font(TypeScale::Caption), theme.ink_secondary);
            let pw = (g.size().x + 14.0).max(24.0);
            let ph = 22.0;
            let pr = Rect::from_min_size(pos2(rect.right() - 10.0 - pw, rect.center().y - ph * 0.5), vec2(pw, ph));
            p.rect_filled(
                pr,
                CornerRadius::same(11),
                if selected { theme.accent_soft } else { with_alpha(theme.surface, 0.78) },
            );
            p.galley(pr.center() - g.size() * 0.5, g, theme.ink_secondary);
        }
    }
    resp.clicked()
}

fn render_sidebar_footer(ui: &mut Ui, theme: &Theme, state: &mut AppState, width: f32) {
    ui.set_width(width);
    ui.spacing_mut().item_spacing.y = 9.0;

    // 1. Desktop launcher toggle + `?` onboarding button
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let btn_w = (width - 47.0).max(100.0);
        let lbl = ui_text(if state.launcher == LauncherState::Closed {
            "打开桌面浮标"
        } else {
            "关闭桌面浮标"
        });
        let st = ButtonStyle {
            bg: theme.surface,
            bg_hover: with_alpha(theme.surface, 0.85),
            bg_active: theme.accent_soft,
            fg: theme.ink,
            border: Color32::TRANSPARENT,
            radius: 11,
            pad_x: 10.0,
            min_height: 39.0,
            min_width: btn_w,
            scale: TypeScale::Action,
            bold: false,
        };
        if styled_button(ui, theme, &lbl, Some(Icon::Panel), None, st, true).clicked() {
            state.launcher = if state.launcher == LauncherState::Closed {
                LauncherState::Compact
            } else {
                LauncherState::Closed
            };
        }

        if icon_button(
            ui,
            theme,
            Icon::HelpCircle,
            39.0,
            18.0,
            theme.ink,
            theme.surface,
            false,
            &ui_text("快速上手向导"),
        )
        .clicked()
        {
            state.onboarding_step = 0;
            state.show_onboarding = true;
        }
    });

    // 2. AI polish quick mini card
    let mut ai_on = state.settings.ai_polish_enabled;
    let ai_summary = state.ai_polish_status_summary();
    let ai_dot = if !ai_on {
        with_alpha(theme.ink_tertiary, 0.45)
    } else if !state.is_rewrite_configured_cached(None, None) || state.last_polish_failed {
        theme.warning
    } else {
        theme.success
    };
    let mut open_ai_settings = false;
    let mut ai_toggled_to: Option<bool> = None;
    Frame::new()
        .fill(theme.surface)
        .corner_radius(CornerRadius::same(13))
        .inner_margin(Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.set_width(width - 24.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (dr, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                ui.painter().circle_filled(dr.center(), 4.0, ai_dot);
                let text_w = (width - 24.0 - 8.0 - 38.0 - 20.0).max(60.0);
                let lbl_resp = ui
                    .vertical(|ui| {
                        ui.set_width(text_w);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.add(
                            egui::Label::new(
                                RichText::new(ui_text("AI 润色"))
                                    .font(theme.font_bold(TypeScale::Action))
                                    .color(theme.ink),
                            )
                            .truncate()
                            .selectable(false),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(&ai_summary)
                                    .font(theme.font(TypeScale::Caption))
                                    .color(theme.ink_secondary),
                            )
                            .truncate()
                            .selectable(false),
                        );
                    })
                    .response
                    .interact(Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                if lbl_resp.clicked() {
                    open_ai_settings = true;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if compact_switch(ui, theme, "sidebar_ai_polish_sw", &mut ai_on).changed() {
                        ai_toggled_to = Some(ai_on);
                    }
                });
            });
        });
    if let Some(next) = ai_toggled_to {
        state.toggle_ai_polish(next);
    } else if open_ai_settings {
        state.open_rewrite_settings();
    }

    // 4. Engine health mini card
    let healthy = state.engine_health.is_healthy;
    let detail = state.engine_health.detail.clone();
    let title = state.engine_health.title.clone();
    let mut refresh_clicked = false;
    Frame::new()
        .fill(theme.surface)
        .corner_radius(CornerRadius::same(13))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(width - 24.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (dr, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                ui.painter().circle_filled(dr.center(), 4.0, if healthy { theme.success } else { theme.warning });

                let text_w = (width - 24.0 - 8.0 - 32.0 - 20.0).max(60.0);
                ui.vertical(|ui| {
                    ui.set_max_width(text_w);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(
                        RichText::new(state.settings.asr_mode.short_title())
                            .font(theme.font_bold(TypeScale::Action))
                            .color(theme.ink),
                    );
                    ui.label(
                        RichText::new(&title)
                            .font(theme.font(TypeScale::Caption))
                            .color(theme.ink_secondary),
                    );
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(
                        ui,
                        theme,
                        Icon::Refresh,
                        32.0,
                        14.0,
                        theme.accent,
                        theme.surface_subtle,
                        true,
                        &ui_text("重新检测识别引擎"),
                    )
                    .clicked()
                    {
                        refresh_clicked = true;
                    }
                });
            });
        })
        .response
        .on_hover_text(detail);
    if refresh_clicked {
        state.refresh_engine_health();
    }

    // 4. Prominent version & update badge
    render_sidebar_version_badge(ui, theme, state, width);
}

fn render_sidebar_version_badge(ui: &mut Ui, theme: &Theme, state: &mut AppState, width: f32) {
    let available = state.available_release.as_ref().map(|r| r.tag_name.clone());
    let has_update = available.is_some();
    let is_active = state.update_state.is_active();
    let is_ready = state.update_state.is_ready();
    let (left_text, right_text, dot_color, fill, border, left_color, right_color) =
        match (&state.update_state, &available) {
            (UpdateDownloadState::Downloading { downloaded, total }, _) => {
                let pct = if *total > 0 {
                    ((*downloaded as f64 / *total as f64) * 100.0).round().clamp(0.0, 100.0) as u64
                } else {
                    0
                };
                (
                    ui_text_fmt("更新中 {0}%", &[&pct.to_string()]),
                    ui_text("查看更新"),
                    theme.accent,
                    theme.accent_soft,
                    theme.accent_border,
                    theme.ink,
                    theme.accent,
                )
            }
            (UpdateDownloadState::Verifying | UpdateDownloadState::Installing, _) => (
                ui_text("正在准备安装并重启…"),
                ui_text("查看更新"),
                theme.accent,
                theme.accent_soft,
                theme.accent_border,
                theme.ink,
                theme.accent,
            ),
            (UpdateDownloadState::ReadyToInstall(_), _) => (
                ui_text("更新已就绪"),
                ui_text("立即重启"),
                theme.success,
                theme.success_soft,
                theme.success_border,
                theme.ink,
                theme.success,
            ),
            (_, Some(tag)) => (
                ui_text_fmt("发现新版 {0}", &[tag]),
                ui_text("去更新"),
                theme.accent,
                theme.accent_soft,
                theme.accent_border,
                theme.ink,
                theme.accent,
            ),
            _ => (
                format!("v{APP_VERSION}"),
                ui_text(if state.checking_updates { "检查中…" } else { "检查更新" }),
                Color32::TRANSPARENT,
                theme.surface_subtle,
                theme.border,
                theme.ink_secondary,
                theme.ink_tertiary,
            ),
        };

    let resp = Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(11, 7))
        .show(ui, |ui| {
            let inner_w = (width - 24.0).max(80.0);
            let row_h = (theme.font(TypeScale::Caption).size + 6.0).max(18.0);
            ui.set_width(inner_w);
            ui.style_mut().interaction.selectable_labels = false;
            ui.allocate_ui_with_layout(
                vec2(inner_w, row_h),
                Layout::right_to_left(Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.label(
                        RichText::new(&right_text)
                            .font(if has_update || is_active {
                                theme.font_bold(TypeScale::Caption)
                            } else {
                                theme.font(TypeScale::Caption)
                            })
                            .color(right_color),
                    );
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if has_update || is_active {
                            let (dr, _) = ui.allocate_exact_size(vec2(7.0, 7.0), Sense::hover());
                            ui.painter().circle_filled(dr.center(), 3.5, dot_color);
                        }
                        ui.add(
                            egui::Label::new(
                                RichText::new(&left_text)
                                    .font(if has_update || is_active {
                                        theme.font_bold(TypeScale::Caption)
                                    } else {
                                        theme.font(TypeScale::Caption)
                                    })
                                    .color(left_color),
                            )
                            .truncate()
                            .selectable(false),
                        );
                    });
                },
            );
        })
        .response
        .interact(Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    if resp.clicked() {
        if has_update || is_active || is_ready {
            state.show_update_dialog = true;
        } else {
            state.check_updates(true);
        }
    }
}

fn render_update_dialog(ctx: &egui::Context, theme: &Theme, state: &mut AppState) {
    let Some(release) = state.available_release.clone() else {
        state.show_update_dialog = false;
        return;
    };
    let notes = release
        .body
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| crate::widgets::truncate_chars(s, 600))
        .unwrap_or_else(|| ui_text("前往 GitHub 查看更新说明并下载新版。"));
    let installed = state.windows_install_dir.is_some();
    let dl_state = state.update_state.clone();
    let is_active = dl_state.is_active();
    let can_install = installed && release.preferred_windows_setup_asset().is_some();

    let mut start_download = false;
    let mut apply_ready = false;
    let mut cancel_download = false;
    let mut open_page = false;
    let mut dismiss = false;
    let mut backdrop = false;

    let screen = ctx.screen_rect();
    egui::Area::new(Id::new("update_dialog_backdrop"))
        .order(egui::Order::Foreground)
        .fade_in(false)
        .fixed_pos(screen.min)
        .interactable(true)
        .show(ctx, |ui| {
            let resp = ui.allocate_rect(screen, Sense::click());
            let scrim = if theme.dark {
                Color32::from_black_alpha(150)
            } else {
                with_alpha(Color32::from_rgb(40, 36, 32), 0.34)
            };
            ui.painter().rect_filled(screen, CornerRadius::ZERO, scrim);
            if resp.clicked() {
                backdrop = true;
            }
        });

    let preferred_w: f32 = if theme.large_text { 620.0 } else { 560.0 };
    let card_w = preferred_w.min((screen.width() - 48.0).max(360.0));
    let max_h = (screen.height() - 48.0).max(300.0);
    let inner_w = (card_w - 44.0).max(280.0);

    egui::Area::new(Id::new("update_dialog"))
        .order(egui::Order::Foreground)
        .fade_in(false)
        .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            Frame::new()
                .fill(theme.surface)
                .stroke(Stroke::new(
                    1.0_f32,
                    if theme.dark {
                        with_alpha(Color32::WHITE, 0.11)
                    } else {
                        Color32::from_black_alpha(22)
                    },
                ))
                .corner_radius(CornerRadius::same(16))
                .shadow(egui::Shadow {
                    offset: [0, 12],
                    blur: 32,
                    spread: 0,
                    color: Color32::from_black_alpha(if theme.dark { 140 } else { 52 }),
                })
                .inner_margin(Margin::same(22))
                .show(ui, |ui| {
                    ui.set_width(inner_w);
                    ui.set_max_height((max_h - 44.0).max(220.0));
                    ui.spacing_mut().item_spacing.y = 12.0;

                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(10.0, 4.0);
                        ui.label(
                            RichText::new(ui_text_fmt("发现清语新版本 {0}", &[&release.tag_name]))
                                .font(theme.font_bold(TypeScale::Heading))
                                .color(theme.ink),
                        );
                        ui.label(
                            RichText::new(format!("v{APP_VERSION} → {}", release.tag_name))
                                .font(theme.font(TypeScale::Caption))
                                .color(theme.ink_tertiary),
                        );
                    });

                    Frame::new()
                        .fill(theme.surface_subtle)
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width((inner_w - 20.0).max(160.0));
                            ScrollArea::vertical()
                                .id_salt("update_notes_scroll")
                                .max_height(132.0)
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&notes)
                                                .font(theme.font(TypeScale::Action))
                                                .color(theme.ink_secondary),
                                        )
                                        .wrap(),
                                    );
                                });
                        });

                    match &dl_state {
                        UpdateDownloadState::Idle => {
                            if !installed {
                                Frame::new()
                                    .fill(theme.warning_soft)
                                    .stroke(Stroke::new(1.0_f32, theme.warning_border))
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(Margin::symmetric(10, 7))
                                    .show(ui, |ui| {
                                        ui.set_width((inner_w - 22.0).max(160.0));
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(ui_text(
                                                    "当前为便携版，暂不支持自动覆盖升级。请前往 GitHub 页面下载新版压缩包并解压替换。",
                                                ))
                                                .font(theme.font(TypeScale::Note))
                                                .color(theme.ink),
                                            )
                                            .wrap(),
                                        );
                                    });
                            }
                        }
                        UpdateDownloadState::Downloading { downloaded, total } => {
                            let frac = if *total > 0 {
                                (*downloaded as f32 / *total as f32).clamp(0.0, 1.0)
                            } else {
                                0.0
                            };
                            let mut bar = egui::ProgressBar::new(frac)
                                .desired_width(inner_w)
                                .desired_height(8.0)
                                .fill(theme.accent);
                            if *total == 0 {
                                bar = bar.animate(true);
                            }
                            ui.add(bar);
                            let status = if *total > 0 {
                                ui_text_fmt(
                                    "正在下载… {0} / {1}",
                                    &[&format_byte_size(*downloaded), &format_byte_size(*total)],
                                )
                            } else {
                                ui_text_fmt("正在下载… {0}", &[&format_byte_size(*downloaded)])
                            };
                            ui.label(
                                RichText::new(status)
                                    .font(theme.font(TypeScale::Note))
                                    .color(theme.ink_secondary),
                            );
                        }
                        UpdateDownloadState::Verifying => {
                            ui.add(
                                egui::ProgressBar::new(1.0)
                                    .desired_width(inner_w)
                                    .desired_height(8.0)
                                    .fill(theme.accent)
                                    .animate(true),
                            );
                            ui.label(
                                RichText::new(ui_text("正在校验 SHA-256…"))
                                    .font(theme.font(TypeScale::Note))
                                    .color(theme.ink_secondary),
                            );
                        }
                        UpdateDownloadState::ReadyToInstall(_) => {
                            Frame::new()
                                .fill(theme.success_soft)
                                .stroke(Stroke::new(1.0_f32, theme.success_border))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(10, 7))
                                .show(ui, |ui| {
                                    ui.set_width((inner_w - 22.0).max(160.0));
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(ui_text(
                                                "新版本已下载并校验完成。因当前正在听写或编辑候选，已暂缓重启，请完成后点击「立即重启安装」。",
                                            ))
                                            .font(theme.font(TypeScale::Note))
                                            .color(theme.ink),
                                        )
                                        .wrap(),
                                    );
                                });
                        }
                        UpdateDownloadState::Installing => {
                            ui.add(
                                egui::ProgressBar::new(1.0)
                                    .desired_width(inner_w)
                                    .desired_height(8.0)
                                    .fill(theme.success)
                                    .animate(true),
                            );
                            ui.label(
                                RichText::new(ui_text("正在准备安装并重启…"))
                                    .font(theme.font(TypeScale::Note))
                                    .color(theme.success),
                            );
                        }
                        UpdateDownloadState::Failed(err) => {
                            Frame::new()
                                .fill(theme.danger_soft)
                                .stroke(Stroke::new(1.0_f32, theme.danger_border))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(10, 7))
                                .show(ui, |ui| {
                                    ui.set_width((inner_w - 22.0).max(160.0));
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(err)
                                                .font(theme.font(TypeScale::Note))
                                                .color(theme.danger),
                                        )
                                        .wrap(),
                                    );
                                });
                        }
                    }

                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                        match dl_state {
                            UpdateDownloadState::Downloading { .. } => {
                                if primary_button(ui, theme, &ui_text("后台下载"), None).clicked() {
                                    dismiss = true;
                                }
                                if secondary_button(ui, theme, &ui_text("取消下载"), Some(Icon::X))
                                    .clicked()
                                {
                                    cancel_download = true;
                                }
                            }
                            UpdateDownloadState::ReadyToInstall(_) => {
                                if primary_button(ui, theme, &ui_text("立即重启安装"), Some(Icon::Refresh))
                                    .clicked()
                                {
                                    apply_ready = true;
                                }
                                if secondary_button(ui, theme, &ui_text("暂不重启"), None).clicked() {
                                    dismiss = true;
                                }
                            }
                            UpdateDownloadState::Verifying | UpdateDownloadState::Installing => {
                                let busy_lbl = if matches!(dl_state, UpdateDownloadState::Installing) {
                                    ui_text("正在准备安装并重启…")
                                } else {
                                    ui_text("正在校验 SHA-256…")
                                };
                                let _ = styled_button(
                                    ui,
                                    theme,
                                    &busy_lbl,
                                    None,
                                    None,
                                    ButtonStyle::secondary(theme),
                                    false,
                                );
                            }
                            UpdateDownloadState::Idle | UpdateDownloadState::Failed(_) => {
                                if can_install {
                                    let primary_lbl = if matches!(dl_state, UpdateDownloadState::Failed(_)) {
                                        ui_text("重试")
                                    } else {
                                        ui_text("下载并安装")
                                    };
                                    if primary_button(ui, theme, &primary_lbl, Some(Icon::Download))
                                        .clicked()
                                    {
                                        start_download = true;
                                    }
                                    if secondary_button(
                                        ui,
                                        theme,
                                        &ui_text("前往 GitHub 页面"),
                                        Some(Icon::ExternalLink),
                                    )
                                    .clicked()
                                    {
                                        open_page = true;
                                    }
                                    if secondary_button(ui, theme, &ui_text("稍后提醒"), None).clicked() {
                                        dismiss = true;
                                    }
                                } else {
                                    if primary_button(
                                        ui,
                                        theme,
                                        &ui_text("前往 GitHub 页面"),
                                        Some(Icon::ExternalLink),
                                    )
                                    .clicked()
                                    {
                                        open_page = true;
                                    }
                                    if secondary_button(ui, theme, &ui_text("稍后提醒"), None).clicked() {
                                        dismiss = true;
                                    }
                                }
                            }
                        }
                    });
                });
        });

    if apply_ready {
        state.apply_ready_update();
    } else if start_download {
        state.start_update_download();
    } else if cancel_download {
        state.cancel_update_download();
    } else if open_page {
        state.open_release_page();
    } else if dismiss || (backdrop && !matches!(dl_state, UpdateDownloadState::Installing | UpdateDownloadState::Verifying)) {
        if is_active || dl_state.is_ready() {
            state.show_update_dialog = false;
        } else {
            state.dismiss_update_dialog();
        }
    }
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
    fn recovered_audio_strip_stays_compact_inside_central_panel() {
        for &(w, large) in &[(1200.0_f32, false), (1200.0, true), (640.0, true)] {
            let ctx = test_ctx();
            let theme = Theme::new(AppPalette::MonoWarmGray, false, large);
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
                        let _ = render_recovered_audio_strip_ui(ui, &theme, 1);
                        let after_y = ui.cursor().top();
                        strip_h = after_y - before_y;
                        below_top = after_y;
                    });
            });
            assert!(
                strip_h > 24.0 && strip_h < 120.0,
                "w={w} large={large}: strip height {strip_h} must stay compact, not fill panel"
            );
            assert!(
                below_top < 140.0,
                "w={w} large={large}: main content starts too low at {below_top}"
            );
        }
    }
}
