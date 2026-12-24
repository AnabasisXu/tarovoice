use egui::{vec2, Align, Color32, Frame, Layout, RichText, ScrollArea, Ui};
use qingyu_core::{
    default_private_apps, is_bundle_identifier, normalize_private_app_entry,
    private_app_display_order, ui_text, ui_text_fmt, CommitStyle,
};
use qingyu_platform::MicPermissionStatus;

use crate::icons::{draw_icon, Icon};
use crate::state::{mic_permission_label, AppState, UpdateDownloadState, APP_VERSION};
use crate::theme::{Theme, TypeScale};
use crate::widgets::{
    checkbox_row, matched_card,
    page_subtitle, page_title_bar, pill_size, pill_tag, primary_button, removable_chip,
    secondary_button, section_card, setting_row, styled_button,
    styled_text_edit, text_width, title_row, ButtonStyle, PAGE_MARGIN,
};

pub fn title_bar(ui: &mut Ui, theme: &Theme, state: &mut AppState) {
    page_title_bar(ui, theme, &ui_text("权限与隐私"), |ui| {
        if secondary_button(ui, theme, &ui_text("刷新状态"), Some(Icon::Refresh)).clicked() {
            state.refresh_permissions();
        }
    });
}

pub fn render(ui: &mut Ui, theme: &Theme, state: &mut AppState) {
    ScrollArea::vertical()
        .id_salt("permissions_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            Frame::new().inner_margin(PAGE_MARGIN).show(ui, |ui| {
                let w = ui.available_width().max(560.0);
                ui.set_width(w);
                ui.spacing_mut().item_spacing.y = 18.0;

                page_subtitle(ui, theme, &ui_text("管理麦克风权限、隐私应用、本机数据目录与版本更新。"));

                // Permission cards (2 columns)
                let half = ((w - 14.0) * 0.5).max(260.0);
                let mic_ok = state.mic_permission == MicPermissionStatus::Granted;
                let mic_status = mic_permission_label(state.mic_permission);
                let mut open_mic = false;
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    ui.allocate_ui_with_layout(vec2(half, 162.0), Layout::top_down(Align::LEFT), |ui| {
                        ui.set_width(half);
                        ui.set_max_width(half);
                        matched_card(ui, theme, 16, ("perm_top", 0), false, |ui, _| {
                            ui.spacing_mut().item_spacing.y = 10.0;
                            let tag_size = pill_size(ui, theme, &mic_status, true);
                            title_row(ui, theme, Some(Icon::Mic), &ui_text("麦克风权限"), tag_size, |ui| {
                                pill_tag(
                                    ui,
                                    theme,
                                    &mic_status,
                                    if mic_ok { theme.success } else { theme.warning },
                                    if mic_ok { theme.success_soft } else { theme.warning_soft },
                                    Color32::TRANSPARENT,
                                    Some(if mic_ok { Icon::CheckCircle } else { Icon::AlertCircle }),
                                );
                            });
                            let reason = if !state.has_input_device {
                                ui_text("未检测到可用麦克风输入设备，请检查系统音频设置。")
                            } else {
                                ui_text("仅在你开始听写后录音。识别成功后删除录音，失败时暂存以便重试。")
                            };
                            ui.add(egui::Label::new(RichText::new(reason).font(theme.font(TypeScale::Action)).color(theme.ink_secondary)).wrap());
                            ui.add_space(4.0);
                            if mic_ok {
                                if secondary_button(ui, theme, &ui_text("打开系统设置"), Some(Icon::ExternalLink)).clicked() {
                                    open_mic = true;
                                }
                            } else if primary_button(ui, theme, &ui_text("打开系统设置"), Some(Icon::ExternalLink)).clicked() {
                                open_mic = true;
                            }
                        });
                    });

                    ui.allocate_ui_with_layout(vec2(half, 162.0), Layout::top_down(Align::LEFT), |ui| {
                        ui.set_width(half);
                        ui.set_max_width(half);
                        matched_card(ui, theme, 16, ("perm_top", 1), false, |ui, _| {
                            ui.spacing_mut().item_spacing.y = 10.0;
                            // Automatic insertion always checks the target; confirming by hand only does when asked to.
                            let on = state.settings.commit_style == CommitStyle::DirectWithUndo || state.settings.guard_focus_change;
                            let tag = ui_text(if on { "已启用" } else { "已关闭" });
                            let (fg, bg) = if on { (theme.success, theme.success_soft) } else { (theme.ink_secondary, theme.surface_subtle) };
                            let icon = on.then_some(Icon::CheckCircle);
                            let tag_size = pill_size(ui, theme, &tag, on);
                            title_row(ui, theme, Some(Icon::Shield), &ui_text("自动输入与焦点保护"), tag_size, |ui| {
                                pill_tag(ui, theme, &tag, fg, bg, Color32::TRANSPARENT, icon);
                            });
                            ui.add(
                                egui::Label::new(
                                    RichText::new(ui_text(
                                        "发出粘贴请求后，若目标窗口未收到文字，可在浮窗点「复制」后手动粘贴。密码框或管理员权限窗口只复制。",
                                    ))
                                    .font(theme.font(TypeScale::Action))
                                    .color(theme.ink_secondary),
                                )
                                .wrap(),
                            );
                        });
                    });
                });
                if open_mic {
                    state.open_mic_settings();
                }

                section_card(ui, theme, 18, |ui| render_private_apps(ui, theme, state));

                // Data directory & Version/Update (2 columns)
                let mut open_dir = false;
                let mut check_upd = false;
                let mut open_upd_dialog = false;
                let available_tag = state.available_release.as_ref().map(|r| r.tag_name.clone());
                let upd_active = state.update_state.is_active();
                let upd_ready = state.update_state.is_ready();
                let upd_pct = match state.update_state {
                    UpdateDownloadState::Downloading { downloaded, total } if total > 0 => {
                        Some(((downloaded as f64 / total as f64) * 100.0).round().clamp(0.0, 100.0) as u64)
                    }
                    _ => None,
                };
                let data_str = state.data_directory.display().to_string();
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    ui.allocate_ui_with_layout(vec2(half, 156.0), Layout::top_down(Align::LEFT), |ui| {
                        ui.set_width(half);
                        ui.set_max_width(half);
                        matched_card(ui, theme, 16, ("perm_bottom", 0), false, |ui, _| {
                            ui.spacing_mut().item_spacing.y = 8.0;
                            ui.horizontal(|ui| {
                                draw_icon(ui, Icon::Folder, 16.0, theme.ink);
                                ui.label(RichText::new(ui_text("本机数据")).font(theme.font_bold(TypeScale::Section)).color(theme.ink));
                            });
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&data_str)
                                        .font(theme.font_mono(TypeScale::Caption))
                                        .color(theme.ink_secondary),
                                )
                                .selectable(true)
                                .wrap(),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(ui_text("词库、联想、设置和历史记录保存在本机独立目录，API 密钥不写入配置文件。"))
                                        .font(theme.font(TypeScale::Note))
                                        .color(theme.ink_tertiary),
                                )
                                .wrap(),
                            );
                            if secondary_button(ui, theme, &ui_text("打开文件夹"), Some(Icon::Folder)).clicked() {
                                open_dir = true;
                            }
                        });
                    });

                    ui.allocate_ui_with_layout(vec2(half, 156.0), Layout::top_down(Align::LEFT), |ui| {
                        ui.set_width(half);
                        ui.set_max_width(half);
                        matched_card(ui, theme, 16, ("perm_bottom", 1), false, |ui, _| {
                            ui.spacing_mut().item_spacing.y = 8.0;
                            let version = if let Some(ref tag) = available_tag {
                                format!("v{APP_VERSION} → {tag}")
                            } else {
                                format!("v{APP_VERSION}")
                            };
                            let tag_size = pill_size(ui, theme, &version, false);
                            title_row(ui, theme, None, &ui_text("版本与更新"), tag_size, |ui| {
                                pill_tag(ui, theme, &version, theme.accent, theme.accent_soft, Color32::TRANSPARENT, None);
                            });
                            if ui.link(ui_text("在 GitHub 加星")).clicked() {
                                crate::invitation::open_repository(state);
                            }
                            if checkbox_row(
                                ui,
                                theme,
                                &mut state.ui_preferences.automatically_check_for_updates,
                                &ui_text("自动检查 GitHub 新版本"),
                                false,
                            )
                            .changed()
                            {
                                state.persist_ui_preferences();
                            }
                            let note_text = if let Some(ref tag) = available_tag {
                                ui_text_fmt("发现新版本 {0}", &[tag])
                            } else {
                                ui_text("从 GitHub Releases 检查并下载校验后的新版安装包。")
                            };
                            ui.add(
                                egui::Label::new(
                                    RichText::new(note_text)
                                        .font(theme.font(TypeScale::Note))
                                        .color(if available_tag.is_some() { theme.accent } else { theme.ink_tertiary }),
                                )
                                .wrap(),
                            );
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                                if upd_ready {
                                    if primary_button(ui, theme, &ui_text("立即重启安装"), Some(Icon::Refresh)).clicked() {
                                        open_upd_dialog = true;
                                    }
                                } else if upd_active {
                                    let lbl = match upd_pct {
                                        Some(p) => ui_text_fmt("更新中 {0}%", &[&p.to_string()]),
                                        None => ui_text("正在准备安装并重启…"),
                                    };
                                    if primary_button(ui, theme, &lbl, Some(Icon::Download)).clicked() {
                                        open_upd_dialog = true;
                                    }
                                } else {
                                    if available_tag.is_some()
                                        && primary_button(ui, theme, &ui_text("立即更新"), Some(Icon::Download)).clicked()
                                    {
                                        open_upd_dialog = true;
                                    }
                                    let lbl = ui_text(if state.checking_updates { "检查中…" } else { "检查更新" });
                                    let st = ButtonStyle::secondary(theme);
                                    if styled_button(ui, theme, &lbl, Some(Icon::Refresh), None, st, !state.checking_updates).clicked() {
                                        check_upd = true;
                                    }
                                }
                            });
                        });
                    });
                });
                if open_dir {
                    state.open_data_folder();
                }
                if open_upd_dialog {
                    state.show_update_dialog = true;
                } else if check_upd {
                    state.check_updates(true);
                }

                // Privacy summary
                section_card(ui, theme, 16, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    ui.horizontal(|ui| {
                        draw_icon(ui, Icon::Lock, 15.0, theme.success);
                        ui.label(RichText::new(ui_text("隐私与安全承诺")).font(theme.font_bold(TypeScale::Section)).color(theme.ink));
                    });
                    let bullets = ui_text(
                        "• 默认全部离线运行，所有云端引擎均需逐项显式授权。\n\
                         • API 密钥仅存于系统凭据管理器、当前进程内存或环境变量，绝不写入 JSON。\n\
                         • 密码管理器、终端等隐私应用强制本机处理，不记录历史。",
                    );
                    for line in bullets.lines().map(str::trim).filter(|l| !l.is_empty()) {
                        let body = line.strip_prefix('•').map(str::trim_start).unwrap_or(line);
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label(
                                RichText::new("•")
                                    .font(theme.font(TypeScale::Action))
                                    .color(theme.ink_secondary),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(body)
                                        .font(theme.font(TypeScale::Action))
                                        .color(theme.ink_secondary),
                                )
                                .wrap(),
                            );
                        });
                    }
                });
            });
        });
}

fn render_private_apps(ui: &mut Ui, theme: &Theme, state: &mut AppState) {
    ui.spacing_mut().item_spacing.y = 10.0;
    let reset = ui_text("恢复默认");
    let style = ButtonStyle::secondary(theme);
    let size = vec2(text_width(ui, &reset, theme.font(TypeScale::Action)) + 2.0 * style.pad_x, style.min_height);
    let mut reset_clicked = false;
    setting_row(
        ui,
        theme,
        &ui_text("隐私应用"),
        &ui_text("在这些应用里只用本机识别和规则整理，也不记录历史。"),
        size,
        |ui| reset_clicked = styled_button(ui, theme, &reset, None, None, style, true).clicked(),
    );
    if reset_clicked {
        // Brings back what was removed and keeps what was added.
        for app in default_private_apps() {
            if !state.settings.private_app_bundle_ids.contains(&app) {
                state.settings.private_app_bundle_ids.push(app);
            }
        }
        state.persist_settings();
    }

    let mut remove_idx: Option<usize> = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 7.0);
        let apps = &state.settings.private_app_bundle_ids;
        let defaults = default_private_apps();
        for idx in private_app_display_order(apps) {
            let app = &apps[idx];
            // The macOS defaults never match here. Bundle identifiers the user added stay in the background.
            if is_bundle_identifier(app) && defaults.contains(app) {
                continue;
            }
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
        let field = styled_text_edit(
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
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && can_add;
        if styled_button(ui, theme, &ui_text("添加"), Some(Icon::Plus), None, st, can_add).clicked() || entered {
            if let Some(next) = normalize_private_app_entry(&state.new_private_app_draft) {
                if !state.settings.is_private_app(&next) {
                    state.settings.private_app_bundle_ids.push(next);
                    state.persist_settings();
                }
            }
            state.new_private_app_draft.clear();
        }
    });
}
