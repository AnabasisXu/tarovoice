use egui::{
    vec2, Align, Color32, CornerRadius, CursorIcon, Frame, Layout, Margin, RichText, ScrollArea,
    Sense, Stroke, Ui,
};
use qingyu_core::{ui_text, CommitStyle, HotkeyPreset};
use qingyu_platform::MicPermissionStatus;

use crate::icons::{draw_icon, Icon};
use crate::state::{mic_permission_label, AppState, APP_VERSION};
use crate::theme::{with_alpha, Theme, TypeScale};
use crate::widgets::{
    checkbox_row, compact_switch, keycap_badge, pill_tag, primary_button, secondary_button,
    section_card, styled_button, ButtonStyle,
};

const PRESET_ORDER: [HotkeyPreset; 3] = [
    HotkeyPreset::RightOptionHold,
    HotkeyPreset::OptionSpace,
    HotkeyPreset::ControlShiftSpace,
];

pub fn render(ui: &mut Ui, theme: &Theme, state: &mut AppState) {
    ScrollArea::vertical()
        .id_salt("permissions_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            Frame::new().inner_margin(Margin::same(24)).show(ui, |ui| {
                let w = ui.available_width().max(560.0);
                ui.set_width(w);
                ui.spacing_mut().item_spacing.y = 18.0;

                // Header
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.label(
                            RichText::new(ui_text("权限与快捷键"))
                                .font(theme.font_bold(TypeScale::Title))
                                .color(theme.ink),
                        );
                        ui.label(
                            RichText::new(ui_text("管理语音触发快捷键、麦克风权限、焦点保护与本机数据目录。"))
                                .font(theme.font(TypeScale::Body))
                                .color(theme.ink_secondary),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if secondary_button(ui, theme, &ui_text("刷新状态"), Some(Icon::Refresh)).clicked() {
                            state.refresh_permissions();
                        }
                    });
                });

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
                        section_card(ui, theme, 16, |ui| {
                            ui.spacing_mut().item_spacing.y = 10.0;
                            ui.horizontal(|ui| {
                                draw_icon(ui, Icon::Mic, 16.0, theme.ink);
                                ui.label(RichText::new(ui_text("麦克风权限")).font(theme.font_bold(TypeScale::Section)).color(theme.ink));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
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
                        section_card(ui, theme, 16, |ui| {
                            ui.spacing_mut().item_spacing.y = 10.0;
                            ui.horizontal(|ui| {
                                draw_icon(ui, Icon::Shield, 16.0, theme.ink);
                                ui.label(RichText::new(ui_text("自动输入与焦点保护")).font(theme.font_bold(TypeScale::Section)).color(theme.ink));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    pill_tag(
                                        ui,
                                        theme,
                                        &ui_text("已启用"),
                                        theme.success,
                                        theme.success_soft,
                                        Color32::TRANSPARENT,
                                        Some(Icon::CheckCircle),
                                    );
                                });
                            });
                            ui.add(
                                egui::Label::new(
                                    RichText::new(ui_text(
                                        "自动上屏通过标准粘贴发送并在 450 ms 后恢复原剪贴板。遇到密码框或管理员权限窗口（UIPI 隔离）时，自动暂停粘贴并仅复制到剪贴板。",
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

                // Hotkey preset + insertion & startup switches
                section_card(ui, theme, 18, |ui| {
                    let iw = ui.available_width();
                    ui.spacing_mut().item_spacing.y = 12.0;
                    ui.label(RichText::new(ui_text("全局语音触发快捷键")).font(theme.font_bold(TypeScale::Section)).color(theme.ink));

                    let cw = ((iw - 20.0) / 3.0).max(170.0);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        for preset in PRESET_ORDER {
                            let active = state.settings.hotkey_preset == preset;
                            let r = Frame::new()
                                .fill(if active { with_alpha(theme.accent_soft, 0.65) } else { with_alpha(theme.surface_subtle, 0.65) })
                                .stroke(Stroke::new(if active { 1.4_f32 } else { 1.0_f32 }, if active { theme.accent_border } else { theme.border }))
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
                                            keycap_badge(ui, theme, &preset.title(), active);
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                draw_icon(
                                                    ui,
                                                    if active { Icon::CheckCircle } else { Icon::CircleOutline },
                                                    16.0,
                                                    if active { theme.accent } else { theme.ink_tertiary },
                                                );
                                            });
                                        });
                                        ui.add(egui::Label::new(RichText::new(preset.note()).font(theme.font(TypeScale::Note)).color(theme.ink_secondary)).wrap());
                                    });
                                })
                                .response
                                .interact(Sense::click())
                                .on_hover_cursor(CursorIcon::PointingHand);
                            if r.clicked() {
                                state.select_hotkey_preset(preset);
                            }
                        }
                    });

                    if state.hotkey_registration_failed {
                        ui.horizontal(|ui| {
                            draw_icon(ui, Icon::AlertTriangle, 14.0, theme.warning);
                            ui.label(
                                RichText::new(ui_text("快捷键注册失败，请检查按键冲突或切换组合后重试"))
                                    .font(theme.font(TypeScale::Action))
                                    .color(theme.warning),
                            );
                        });
                    }

                    let mut direct = state.settings.commit_style == CommitStyle::DirectWithUndo;
                    if checkbox_row(
                        ui,
                        theme,
                        &mut direct,
                        &ui_text("说完直接把文字插入当前输入框（关闭则先弹出浮窗确认）"),
                        false,
                    )
                    .changed()
                    {
                        state.settings.commit_style = if direct {
                            CommitStyle::DirectWithUndo
                        } else {
                            CommitStyle::CandidateBar
                        };
                        state.persist_settings();
                    }

                    let mut changed = false;
                    changed |= checkbox_row(
                        ui,
                        theme,
                        &mut state.settings.guard_focus_change,
                        &ui_text("手动上屏前也检测前台应用变化（自动上屏始终检测）"),
                        false,
                    )
                    .changed();
                    changed |= checkbox_row(
                        ui,
                        theme,
                        &mut state.settings.show_floating_hud,
                        &ui_text("显示录音、识别和完成浮窗（需确认或处理错误时仍会显示）"),
                        false,
                    )
                    .changed();
                    changed |= checkbox_row(
                        ui,
                        theme,
                        &mut state.settings.restore_clipboard,
                        &ui_text("自动上屏粘贴后恢复原剪贴板内容"),
                        false,
                    )
                    .changed();
                    if changed {
                        state.persist_settings();
                    }

                    ui.horizontal(|ui| {
                        let mut auto = state.app_autostart_enabled;
                        if compact_switch(ui, theme, "app_autostart_sw", &mut auto).changed() {
                            state.set_autostart(auto);
                        }
                        ui.label(
                            RichText::new(ui_text("开机自启（登录 Windows 后自动在系统托盘运行）"))
                                .font(theme.font(TypeScale::Action))
                                .color(theme.ink),
                        );
                    });
                });

                // Data directory & Version/Update (2 columns)
                let mut open_dir = false;
                let mut check_upd = false;
                let data_str = state.data_directory.display().to_string();
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    ui.allocate_ui_with_layout(vec2(half, 156.0), Layout::top_down(Align::LEFT), |ui| {
                        ui.set_width(half);
                        ui.set_max_width(half);
                        section_card(ui, theme, 16, |ui| {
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
                        section_card(ui, theme, 16, |ui| {
                            ui.spacing_mut().item_spacing.y = 8.0;
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(ui_text("版本与更新")).font(theme.font_bold(TypeScale::Section)).color(theme.ink));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    pill_tag(ui, theme, &format!("v{APP_VERSION}"), theme.accent, theme.accent_soft, Color32::TRANSPARENT, None);
                                });
                            });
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
                            ui.add(
                                egui::Label::new(
                                    RichText::new(ui_text("清语通过全局快捷键工作，无需在系统设置中添加输入法。"))
                                        .font(theme.font(TypeScale::Note))
                                        .color(theme.ink_tertiary),
                                )
                                .wrap(),
                            );
                            let lbl = ui_text(if state.checking_updates { "检查中…" } else { "检查更新" });
                            let st = ButtonStyle::secondary(theme);
                            if styled_button(ui, theme, &lbl, Some(Icon::Refresh), None, st, !state.checking_updates).clicked() {
                                check_upd = true;
                            }
                        });
                    });
                });
                if open_dir {
                    state.open_data_folder();
                }
                if check_upd {
                    state.check_updates(true);
                }

                // Privacy summary
                section_card(ui, theme, 16, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    ui.horizontal(|ui| {
                        draw_icon(ui, Icon::Lock, 15.0, theme.success);
                        ui.label(RichText::new(ui_text("隐私与安全承诺")).font(theme.font_bold(TypeScale::Section)).color(theme.ink));
                    });
                    ui.add(
                        egui::Label::new(
                            RichText::new(ui_text(
                                "• 默认全部离线运行，所有云端引擎均需逐项显式授权。\n\
                                 • API 密钥仅存于系统凭据管理器、当前进程内存或环境变量，绝不写入 JSON。\n\
                                 • 密码管理器、终端等隐私应用强制本机处理，不记录历史。",
                            ))
                            .font(theme.font(TypeScale::Action))
                            .color(theme.ink_secondary),
                        )
                        .wrap(),
                    );
                });
            });
        });
}
