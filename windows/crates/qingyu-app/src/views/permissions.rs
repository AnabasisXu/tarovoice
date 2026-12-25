use egui::{vec2, Align, Color32, Frame, Layout, RichText, ScrollArea, Ui};
use qingyu_core::{
    default_private_apps, default_terminal_processes, is_bundle_identifier, normalize_private_app_entry,
    normalize_terminal_process_entry, private_app_display_order, ui_text, ui_text_fmt, CommitStyle,
    DictationAction, HotkeyPreset, TerminalPaste,
};
use qingyu_platform::MicPermissionStatus;

use crate::hud::action_icon;
use crate::icons::{draw_icon, Icon};
use crate::state::{mic_permission_label, AppState, UpdateDownloadState, APP_VERSION};
use crate::theme::{Theme, TypeScale};
use crate::widgets::{
    centered_row, checkbox_row, choice_card, compact_switch, hairline_divider, keycap_badge, matched_card,
    page_subtitle, page_title_bar, picker, picker_width, pill_size, pill_tag, primary_button, radio_mark, removable_chip,
    secondary_button, section_card, segmented_control, set_button_row_height, setting_row, styled_button,
    styled_text_edit, text_width, title_row, wrapped_height, ButtonStyle, PAGE_MARGIN,
};

const PRESET_ORDER: [HotkeyPreset; 4] = HotkeyPreset::ALL;

pub fn shortcut_editor(ui: &mut Ui, theme: &Theme, state: &mut AppState) {
    let recording = state.capturing_hotkey && !state.capturing_cancel_key && state.capturing_action.is_none();
    let draft = if recording { state.hotkey_draft } else { state.settings.custom_hotkey };
    let active = !recording && state.settings.active_hotkey().is_some();
    set_button_row_height(ui, theme, TypeScale::Action, theme.control_height());
    ui.horizontal_wrapped(|ui| {
        if state.capturing_hotkey && !recording { ui.disable(); }
        ui.spacing_mut().item_spacing.x = 10.0;
        if let Some(mut k) = draft.filter(|k| k.is_valid()) {
            let color = if active { theme.accent } else { theme.ink };
            let label = RichText::new(k.title()).font(theme.font_bold(TypeScale::Body)).color(color);
            if ui.add(egui::Label::new(label).sense(egui::Sense::click())).clicked() && !recording {
                state.select_custom_hotkey(k);
            }
            let modes = [(true, ui_text("按住说话")), (false, ui_text("按键切换"))];
            let width = crate::widgets::segmented_width(ui, theme, &modes, 86.0);
            if segmented_control(ui, theme, &mut k.hold, &modes, width, theme.control_height()) {
                if recording { state.hotkey_draft = Some(k); } else { state.select_custom_hotkey(k); }
            }
        } else {
            draw_icon(ui, Icon::Keyboard, 17.0, theme.ink_secondary);
            let prompt = if !recording { "自定义快捷键" } else if draft.is_some() {
                "未识别这个按键，请换一个"
            } else {
                "按下快捷键，Esc 取消"
            };
            ui.label(RichText::new(ui_text(prompt)).font(theme.font(TypeScale::Action)).color(theme.ink_secondary));
        }
        if recording {
            if secondary_button(ui, theme, &ui_text("取消"), None).clicked() {
                state.end_hotkey_capture();
            }
            if let Some(k) = state.hotkey_draft.filter(|k| k.is_valid()) {
                if primary_button(ui, theme, &ui_text("保存"), None).clicked() {
                    state.select_custom_hotkey(k);
                }
            }
        } else if secondary_button(ui, theme, &ui_text("录制快捷键"), None).clicked() {
            state.begin_hotkey_capture();
        }
    });
    if recording && draft.is_some_and(|k| k.is_valid() && k.modifiers == 0 && !k.is_modifier() && !(112..=131).contains(&k.key)) {
        ui.label(RichText::new(ui_text("单独用这个键会影响正常打字，建议加修饰键。")).font(theme.font(TypeScale::Note)).color(theme.warning));
    }
}

/// Extra dictation keys. Each one gives its text one treatment: a translation or a style.
/// One of each is always listed. More can be added below them.
fn action_shortcuts(ui: &mut Ui, theme: &Theme, state: &mut AppState) {
    for shortcut in state.settings.main_shortcuts() {
        action_key_editor(ui, theme, state, shortcut.action, true);
    }
    let unready = !state.capturing_hotkey && state.settings.dictation_shortcuts.iter().any(|s| s.hotkey.is_some())
        && !state.is_rewrite_configured_cached(None, None);
    let (hint, color) = if unready {
        ("AI 润色服务还没有配置好，这些快捷键暂时用不了。", theme.warning)
    } else {
        ("用这些键说话，说完直接得到译文或对应的风格，原来的快捷键不受影响。由「识别与润色」里的 AI 润色服务生成。", theme.ink_secondary)
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(ui_text(hint)).font(theme.font(TypeScale::Note)).color(color));
        if unready && ui.link(RichText::new(ui_text("去设置")).font(theme.font(TypeScale::Note)).color(theme.accent)).clicked() {
            state.open_rewrite_settings();
        }
    });

    let listed = |action| state.settings.dictation_shortcuts.iter().any(|s| s.action == action);
    let choices: Vec<_> = DictationAction::all().filter(|a| !listed(*a)).map(|a| (a, a.title(), false)).collect();
    let adding = state.capturing_action.filter(|a| !listed(*a));
    ui.horizontal(|ui| {
        ui.label(RichText::new(ui_text("更多快捷键")).font(theme.font_bold(TypeScale::Action)).color(theme.ink));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if state.capturing_hotkey || choices.is_empty() { ui.disable(); }
            let width = picker_width(ui, theme, &choices, 130.0);
            if let Some(action) = picker(ui, theme, "add_shortcut", width, &ui_text("添加翻译或风格"), &choices) {
                state.begin_action_capture(action);
            }
        });
    });
    for action in state.settings.added_shortcuts().into_iter().map(|s| s.action).chain(adding) {
        action_key_editor(ui, theme, state, action, false);
    }
}

fn action_key_editor(ui: &mut Ui, theme: &Theme, state: &mut AppState, action: DictationAction, main: bool) {
    let recording = state.capturing_action == Some(action);
    let saved = state.settings.hotkey_for(action);
    let key = if recording { state.hotkey_draft } else { saved };
    let problem = key.and_then(|k| state.settings.shortcut_problem(k, action));
    set_button_row_height(ui, theme, TypeScale::Action, theme.control_height());
    ui.push_id(("shortcut", action.title()), |ui| ui.horizontal_wrapped(|ui| {
        if state.capturing_hotkey && !recording { ui.disable(); }
        ui.spacing_mut().item_spacing.x = 10.0;
        draw_icon(ui, action_icon(action), 17.0, theme.ink_secondary);
        let kinds = [ui_text("翻译"), ui_text("风格")];
        let kind = &kinds[usize::from(action.language().is_none())];
        // The same widths in every row, so the keys line up.
        let kind_width = kinds.iter().map(|k| text_width(ui, k, theme.font(TypeScale::Action))).fold(0.0, f32::max).ceil();
        let row = ui.spacing().interact_size.y;
        ui.allocate_ui_with_layout(vec2(kind_width, row), Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_width(kind_width);
            ui.label(RichText::new(kind).font(theme.font(TypeScale::Action)).color(theme.ink));
        });
        let every: Vec<_> = DictationAction::all().map(|a| (a, a.choice(), false)).collect();
        let choice_width = picker_width(ui, theme, &every, 74.0);
        // Leaves out what other rows already do.
        let choices: Vec<_> = DictationAction::all()
            .filter(|a| *a == action || a.is_same_kind(action) && !state.settings.dictation_shortcuts.iter().any(|s| s.action == *a))
            .map(|a| (a, a.choice(), a == action)).collect();
        ui.add_enabled_ui(!recording, |ui| {
            if let Some(next) = picker(ui, theme, "choice", choice_width, &action.choice(), &choices) {
                state.change_shortcut(action, next);
            }
        });
        if let Some(mut k) = key.filter(|k| k.is_valid()) {
            ui.label(RichText::new(k.title()).font(theme.font_bold(TypeScale::Body)).color(theme.accent));
            let modes = [(true, ui_text("按住说话")), (false, ui_text("按键切换"))];
            let width = crate::widgets::segmented_width(ui, theme, &modes, 86.0);
            if segmented_control(ui, theme, &mut k.hold, &modes, width, theme.control_height()) {
                if recording { state.hotkey_draft = Some(k); } else { state.select_action_key(action, k); }
            }
        } else {
            let (text, color) = if recording { ("按下快捷键，Esc 取消", theme.accent) } else { ("未设置", theme.ink_tertiary) };
            ui.label(RichText::new(ui_text(text)).font(theme.font(TypeScale::Action)).color(color));
        }
        if recording {
            if secondary_button(ui, theme, &ui_text("取消"), None).clicked() {
                state.end_hotkey_capture();
            }
            if let Some(k) = key.filter(|_| problem.is_none()) {
                if primary_button(ui, theme, &ui_text("保存"), None).clicked() {
                    state.select_action_key(action, k);
                }
            }
        } else {
            let label = ui_text(if saved.is_some() { "更改按键" } else { "录制快捷键" });
            if secondary_button(ui, theme, &label, None).clicked() {
                state.begin_action_capture(action);
            }
            if (saved.is_some() || !main) && secondary_button(ui, theme, &ui_text(if main { "清除" } else { "删除" }), None).clicked() {
                state.remove_shortcut(action);
            }
        }
    }));
    let note = |ui: &mut Ui, text: String| ui.label(RichText::new(text).font(theme.font(TypeScale::Note)).color(theme.warning));
    if let Some(problem) = problem {
        note(ui, problem);
    } else if recording && key.is_some_and(|k| k.modifiers == 0 && !k.is_modifier() && !(112..=131).contains(&k.key)) {
        note(ui, ui_text("单独用这个键会影响正常打字，建议加修饰键。"));
    }
}

fn cancel_key_editor(ui: &mut Ui, theme: &Theme, state: &mut AppState) {
    let recording = state.capturing_cancel_key;
    let key = if recording { state.hotkey_draft } else { Some(state.settings.active_cancel_hotkey()) };
    let conflict = recording && key.is_some_and(|k| state.settings.conflicts_with_trigger(k));
    set_button_row_height(ui, theme, TypeScale::Action, theme.control_height());
    ui.horizontal_wrapped(|ui| {
        if state.capturing_hotkey && !recording { ui.disable(); }
        ui.spacing_mut().item_spacing.x = 10.0;
        draw_icon(ui, Icon::Keyboard, 17.0, theme.ink_secondary);
        ui.label(RichText::new(ui_text("取消听写")).font(theme.font(TypeScale::Action)).color(theme.ink));
        if let Some(k) = key.filter(|k| !recording || k.is_valid()) {
            ui.label(RichText::new(k.title()).font(theme.font_bold(TypeScale::Body)).color(theme.accent));
        }
        if recording {
            if secondary_button(ui, theme, &ui_text("取消"), None).clicked() {
                state.end_hotkey_capture();
            }
            if let Some(k) = key.filter(|k| k.is_valid() && !conflict) {
                if primary_button(ui, theme, &ui_text("保存"), None).clicked() {
                    state.select_cancel_key(Some(k));
                }
            }
        } else {
            if secondary_button(ui, theme, &ui_text("更改按键"), None).clicked() {
                state.begin_cancel_capture();
            }
            if state.settings.cancel_hotkey.is_some() && secondary_button(ui, theme, &ui_text("恢复 Esc"), None).clicked() {
                state.select_cancel_key(None);
            }
        }
    });
    let (hint, color) = if conflict {
        ("与听写快捷键重复", theme.warning)
    } else if recording && key.is_some_and(|k| !k.is_valid()) {
        ("未识别这个按键，请换一个", theme.warning)
    } else if recording {
        ("按下快捷键，Esc 取消", theme.ink_secondary)
    } else {
        ("仅在录音、识别或上屏前润色时生效。", theme.ink_secondary)
    };
    ui.label(RichText::new(ui_text(hint)).font(theme.font(TypeScale::Note)).color(color));
}

pub fn title_bar(ui: &mut Ui, theme: &Theme, state: &mut AppState) {
    page_title_bar(ui, theme, &ui_text("权限与快捷键"), |ui| {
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

                page_subtitle(ui, theme, &ui_text("管理语音触发快捷键、麦克风权限、焦点保护与本机数据目录。"));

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

                // Hotkey preset + insertion & startup switches
                section_card(ui, theme, 18, |ui| {
                    let iw = ui.available_width();
                    ui.spacing_mut().item_spacing.y = 12.0;
                    ui.label(RichText::new(ui_text("全局语音触发快捷键")).font(theme.font_bold(TypeScale::Section)).color(theme.ink));

                    let cw = ((iw - 10.0) / 2.0).max(170.0);
                    let text_w = cw - 26.0;
                    let note_h = PRESET_ORDER
                        .iter()
                        .map(|p| wrapped_height(ui, &p.note(), theme.font(TypeScale::Note), text_w))
                        .fold(0.0_f32, f32::max);
                    let ch = (26.0 + 28.0 + 7.0 + note_h).ceil();
                    for pair in PRESET_ORDER.chunks(2) {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            for &preset in pair {
                                let active = state.settings.active_hotkey().is_none() && state.settings.hotkey_preset == preset;
                                let resp = choice_card(ui, theme, vec2(cw, ch), active, ("hotkey", preset.title()), |ui| {
                                    ui.spacing_mut().item_spacing.y = 7.0;
                                    centered_row(ui, text_w, 28.0, |ui| {
                                        keycap_badge(ui, theme, &preset.title(), active);
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| radio_mark(ui, theme, active));
                                    });
                                    ui.add(egui::Label::new(RichText::new(preset.note()).font(theme.font(TypeScale::Note)).color(theme.ink_secondary)).wrap());
                                });
                                if resp.clicked() {
                                    state.select_hotkey_preset(preset);
                                }
                            }
                        });
                    }

                    crate::views::permissions::shortcut_editor(ui, theme, state);
                    hairline_divider(ui, theme.border);
                    action_shortcuts(ui, theme, state);
                    hairline_divider(ui, theme.border);
                    cancel_key_editor(ui, theme, state);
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

                    ui.spacing_mut().item_spacing.y = 7.0;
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
                    ui.add_space(4.0);
                    ui.label(RichText::new(ui_text("终端与远程桌面粘贴快捷键"))
                        .font(theme.font_bold(TypeScale::Action)).color(theme.ink));
                    let choices = [TerminalPaste::CtrlV, TerminalPaste::CtrlShiftV, TerminalPaste::ShiftInsert]
                        .map(|key| (key, key.label().to_owned()));
                    changed |= segmented_control(ui, theme, &mut state.settings.terminal_paste,
                        &choices, iw.min(490.0), 36.0);
                    ui.label(RichText::new(ui_text("适用于 Windows Terminal、PuTTY、Xshell、远程桌面、Emacs 等，可在下方增删；其他应用仍用 Ctrl+V。"))
                        .font(theme.font(TypeScale::Note)).color(theme.ink_secondary));
                    let mut remove_terminal: Option<usize> = None;
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(6.0, 7.0);
                        for (idx, app) in state.settings.terminal_process_names.iter().enumerate() {
                            if removable_chip(ui, theme, Icon::Keyboard, app, false) {
                                remove_terminal = Some(idx);
                            }
                        }
                    });
                    if let Some(i) = remove_terminal {
                        state.settings.terminal_process_names.remove(i);
                        changed = true;
                    }
                    ui.horizontal_wrapped(|ui| {
                        let add_w = (ui.available_width() - 88.0).clamp(160.0, 280.0);
                        let field = styled_text_edit(
                            ui,
                            theme,
                            &mut state.new_terminal_app_draft,
                            &ui_text("添加进程名（如 emacs.exe）"),
                            false,
                            add_w,
                            None,
                        );
                        let can_add = !state.new_terminal_app_draft.trim().is_empty();
                        let mut st = ButtonStyle::secondary(theme);
                        st.min_height = 30.0;
                        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && can_add;
                        if styled_button(ui, theme, &ui_text("添加"), Some(Icon::Plus), None, st, can_add).clicked() || entered {
                            if let Some(next) = normalize_terminal_process_entry(&state.new_terminal_app_draft) {
                                if !state.settings.is_terminal_process(&next) {
                                    state.settings.terminal_process_names.push(next);
                                    changed = true;
                                }
                            }
                            state.new_terminal_app_draft.clear();
                        }
                        if ui.link(ui_text("恢复默认")).clicked() {
                            state.settings.terminal_process_names = default_terminal_processes();
                            changed = true;
                        }
                    });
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
