use egui::{
    pos2, vec2, Align, Color32, CornerRadius, CursorIcon, Frame, Id, Key, Layout, Margin,
    Pos2, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, TextureHandle, Ui,
};
use qingyu_core::{
    ui_text, ui_text_fmt, AssociationItem, CandidateItem, CandidateSession, EditKind, EditRisk,
    EngineLocation, HUDPosition, SceneMode, ScreenRect, TextEditItem,
};

use crate::icons::{draw_icon, icon_for_location, paint_icon, paint_spinner, Icon};
use crate::state::{
    CommittedToast, FocusMismatchPrompt, FocusMismatchResolution, HUDDrawer, HUDErrorInfo, HUDMode,
};
use crate::theme::{lerp_color, with_alpha, Theme, TypeScale};
use crate::widgets::{
    hairline_divider, inline_diff_view, logo_mark, pill_tag, styled_button, truncate_chars,
    vertical_divider, ButtonStyle,
};

#[derive(Clone, Debug)]
pub enum HudAction {
    StopRecording,
    Cancel,
    ToggleDrawer(HUDDrawer),
    EditText(String),
    SwitchScene(SceneMode),
    ToggleEdit(String),
    LearnPair(String, String),
    RestoreRaw,
    UseAlternative(CandidateItem),
    ApplyAssociation(AssociationItem),
    CopyCurrent,
    Commit,
    ResolveFocusMismatch(FocusMismatchResolution),
    UndoCommit,
    RevertCommitToRaw,
    RetryAudio,
    RetryRecording,
    OpenMicSettings,
    RecheckEngine,
    CopyText(String),
    DragStarted(Option<(i32, i32)>),
    DragEnded(Pos2),
    DragMoved(Pos2),
}

pub fn location_color(theme: &Theme, loc: EngineLocation) -> Color32 {
    match loc {
        EngineLocation::Local => theme.success,
        EngineLocation::Cloud => theme.warning,
        EngineLocation::Simulated => theme.ink_tertiary,
    }
}

pub fn format_elapsed(secs: f32) -> String {
    let tenths_total = (secs.max(0.0) * 10.0) as u32;
    let mins = tenths_total / 600;
    let secs_part = (tenths_total % 600) / 10;
    let tenths = tenths_total % 10;
    format!("{mins}:{secs_part:02}.{tenths}")
}

/// Interactive drag overlay with a 3px threshold for repositioning the desktop HUD viewport.
pub fn attach_hud_drag(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    enabled: bool,
    actions: &mut Vec<HudAction>,
) -> bool {
    if !enabled {
        return false;
    }
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    attach_hud_drag_to_response(ui, &resp, id, actions)
}

/// Attaches the 3px-threshold HUD drag state machine to an existing `Sense::click_and_drag` response.
pub fn attach_hud_drag_to_response(
    ui: &mut Ui,
    resp: &egui::Response,
    id: Id,
    actions: &mut Vec<HudAction>,
) -> bool {
    let delta = resp.drag_delta();
    let dragging_now = resp.dragged() && (delta.length() > 0.0 || resp.drag_started());
    let active_key = id.with("drag_active");
    let total_key = id.with("drag_total");
    let press_offset_key = id.with("drag_press_offset");

    if resp.drag_started() {
        let press_offset = if cfg!(windows) {
            qingyu_platform::find_own_window_by_title("QingYuHUD").and_then(|hwnd| {
                let (cx, cy) = qingyu_platform::cursor_screen_pos_physical()?;
                let (wx, wy, _, _) = qingyu_platform::window_rect_physical(hwnd)?;
                Some((cx - wx, cy - wy))
            })
        } else {
            None
        };
        ui.data_mut(|d| {
            d.insert_temp(active_key, false);
            d.insert_temp(total_key, egui::Vec2::ZERO);
            d.insert_temp(press_offset_key, press_offset);
        });
    }
    if resp.dragged() {
        let mut total = ui.data_mut(|d| d.get_temp::<egui::Vec2>(total_key).unwrap_or_default());
        total += delta;
        let mut active = ui.data_mut(|d| d.get_temp::<bool>(active_key).unwrap_or(false));
        if !active && total.length() >= 3.0 {
            active = true;
            let press_offset = ui.data_mut(|d| d.get_temp::<Option<(i32, i32)>>(press_offset_key).flatten());
            actions.push(HudAction::DragStarted(press_offset));
        }
        ui.data_mut(|d| {
            d.insert_temp(active_key, active);
            d.insert_temp(total_key, total);
        });
        if active && (cfg!(windows) || delta.length() > 0.0) {
            if let Some(outer) = ui.ctx().input(|i| i.viewport().outer_rect) {
                let next = outer.min + delta;
                actions.push(HudAction::DragMoved(next));
            } else if cfg!(windows) {
                actions.push(HudAction::DragMoved(egui::Pos2::ZERO));
            }
            if cfg!(windows) {
                ui.ctx().request_repaint();
            }
        }
    }
    if resp.drag_stopped() {
        let was_active = ui.data_mut(|d| {
            let v = d.get_temp::<bool>(active_key).unwrap_or(false);
            d.remove_temp::<bool>(active_key);
            d.remove_temp::<egui::Vec2>(total_key);
            d.remove_temp::<Option<(i32, i32)>>(press_offset_key);
            v
        });
        if was_active {
            if let Some(outer) = ui.ctx().input(|i| i.viewport().outer_rect) {
                actions.push(HudAction::DragEnded(outer.min));
            } else if cfg!(windows) {
                actions.push(HudAction::DragEnded(egui::Pos2::ZERO));
            }
            return true;
        }
    }
    dragging_now
}

pub fn render_hud_mode(
    ui: &mut Ui,
    theme: &Theme,
    logo: Option<&TextureHandle>,
    mode: &HUDMode,
    meter_bars: &[f32],
    elapsed_secs: f32,
    warning: Option<&str>,
    is_desktop: bool,
    interactive: bool,
) -> Vec<HudAction> {
    let mut actions = Vec::new();
    match mode {
        HUDMode::Hidden => {}
        HUDMode::Recording {
            app_name,
            scene,
            location,
            ..
        } => {
            render_recording_capsule(
                ui,
                theme,
                logo,
                app_name,
                *scene,
                *location,
                elapsed_secs,
                meter_bars,
                is_desktop,
                interactive,
                &mut actions,
            );
        }
        HUDMode::Transcribing {
            engine_label,
            location,
            ..
        } => {
            render_transcribing_capsule(
                ui,
                theme,
                logo,
                engine_label,
                *location,
                is_desktop,
                interactive,
                &mut actions,
            );
        }
        HUDMode::Candidates {
            session,
            active_drawer,
            ..
        } => {
            render_candidate_hud(
                ui,
                theme,
                logo,
                session,
                *active_drawer,
                warning,
                is_desktop,
                interactive,
                "live_hud",
                &mut actions,
            );
        }
        HUDMode::FocusMismatch(prompt) => {
            render_focus_mismatch_card(ui, theme, prompt, is_desktop, &mut actions);
        }
        HUDMode::Committed(toast) => {
            render_committed_toast(ui, theme, toast, is_desktop, &mut actions);
        }
        HUDMode::Error(info) => {
            render_error_card(ui, theme, info, is_desktop, &mut actions);
        }
    }
    actions
}

#[allow(clippy::too_many_arguments)]
pub fn render_recording_capsule(
    ui: &mut Ui,
    theme: &Theme,
    logo: Option<&TextureHandle>,
    app_name: &str,
    scene: SceneMode,
    location: EngineLocation,
    elapsed: f32,
    levels: &[f32],
    is_desktop: bool,
    interactive: bool,
    actions: &mut Vec<HudAction>,
) {
    let frame = Frame::new()
        .fill(theme.hud_background)
        .stroke(Stroke::new(0.85_f32, theme.border))
        .corner_radius(theme.floating_radius(28))
        .shadow(theme.floating_shadow(theme.hud_shadow()))
        .inner_margin(Margin {
            left: 10,
            right: 8,
            top: 7,
            bottom: 7,
        });

    let inner = frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let drag_resp = ui
                .horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    logo_mark(ui, theme, logo, 26.0, true);

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        draw_icon(ui, Icon::RecordDot, 13.0, theme.danger);
                        ui.label(
                            RichText::new(ui_text("录音中"))
                                .font(theme.font_bold(TypeScale::Action))
                                .color(theme.danger),
                        );
                    });

                    // 14-bar live waveform in bird_flame matching macOS RecordingCapsuleView
                    let bar_count = 14usize;
                    let start_idx = levels.len().saturating_sub(bar_count);
                    let slice = &levels[start_idx..];
                    let bars_w = bar_count as f32 * 2.8 + (bar_count - 1) as f32 * 2.2;
                    let (bars_rect, _) = ui.allocate_exact_size(vec2(bars_w, 24.0), Sense::hover());
                    if ui.is_rect_visible(bars_rect) {
                        let p = ui.painter();
                        for i in 0..bar_count {
                            let lvl = slice.get(i).copied().unwrap_or(0.18).clamp(0.0, 1.0);
                            let h = (lvl * 23.0).max(4.0);
                            let x = bars_rect.left() + i as f32 * 5.0;
                            let r = Rect::from_min_size(pos2(x, bars_rect.center().y - h * 0.5), vec2(2.8, h));
                            p.rect_filled(r, CornerRadius::same(2), theme.bird_flame);
                        }
                    }

                    ui.label(
                        RichText::new(format_elapsed(elapsed))
                            .font(theme.font(TypeScale::Action))
                            .color(theme.ink_secondary),
                    );
                })
                .response;

            if is_desktop && interactive {
                attach_hud_drag(ui, drag_resp.rect, Id::new("hud_rec_drag"), true, actions);
            }

            vertical_divider(ui, 12.0, theme.border);

            let loc_col = location_color(theme, location);
            let loc_tip = ui_text_fmt(
                "目标：{0}（{1}）· {2}",
                &[app_name, &scene.title(), &location.detail_label()],
            );
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.5;
                draw_icon(ui, icon_for_location(location), 13.5, loc_col);
                ui.label(
                    RichText::new(location.label())
                        .font(theme.font(TypeScale::Note))
                        .color(loc_col),
                );
            })
            .response
            .on_hover_text(loc_tip);

            let mut cancel_style = ButtonStyle::ghost(theme);
            cancel_style.min_height = 30.0;
            cancel_style.pad_x = 8.0;
            if styled_button(ui, theme, &ui_text("取消"), None, None, cancel_style, true).clicked() && interactive {
                actions.push(HudAction::Cancel);
            }

            let mut done_style = ButtonStyle::primary(theme);
            done_style.radius = 255;
            done_style.min_height = 32.0;
            done_style.pad_x = 13.0;
            if styled_button(ui, theme, &ui_text("完成"), None, None, done_style, true).clicked() && interactive {
                actions.push(HudAction::StopRecording);
            }
        });
    });
    let _ = inner;
}

#[allow(clippy::too_many_arguments)]
pub fn render_transcribing_capsule(
    ui: &mut Ui,
    theme: &Theme,
    logo: Option<&TextureHandle>,
    engine_label: &str,
    location: EngineLocation,
    is_desktop: bool,
    interactive: bool,
    actions: &mut Vec<HudAction>,
) {
    let frame = Frame::new()
        .fill(theme.hud_background)
        .stroke(Stroke::new(0.85_f32, theme.border))
        .corner_radius(theme.floating_radius(26))
        .shadow(theme.floating_shadow(theme.hud_shadow()))
        .inner_margin(Margin::symmetric(13, 8));

    frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 9.0;
            let drag_resp = ui
                .horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 9.0;
                    logo_mark(ui, theme, logo, 24.0, false);
                    let (sp_rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                    let t = ui.input(|i| i.time);
                    paint_spinner(ui.painter(), sp_rect, theme.ink_secondary, t);
                    ui.label(
                        RichText::new(ui_text("识别中…"))
                            .font(theme.font(TypeScale::Action))
                            .color(theme.ink),
                    );
                })
                .response;

            if is_desktop && interactive {
                attach_hud_drag(ui, drag_resp.rect, Id::new("hud_tr_drag"), true, actions);
            }

            let loc_col = location_color(theme, location);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                draw_icon(ui, icon_for_location(location), 13.0, loc_col);
                ui.label(
                    RichText::new(location.label())
                        .font(theme.font(TypeScale::Note))
                        .color(loc_col),
                );
            })
            .response
            .on_hover_text(engine_label);

            let mut cancel_style = ButtonStyle::ghost(theme);
            cancel_style.fg = theme.ink_tertiary;
            cancel_style.scale = TypeScale::Note;
            cancel_style.min_height = 28.0;
            if styled_button(ui, theme, &ui_text("取消"), None, None, cancel_style, true).clicked() && interactive {
                actions.push(HudAction::Cancel);
            }
        });
    });
}

#[allow(clippy::too_many_arguments)]
pub fn render_candidate_hud(
    ui: &mut Ui,
    theme: &Theme,
    logo: Option<&TextureHandle>,
    session: &CandidateSession,
    active_drawer: Option<HUDDrawer>,
    warning: Option<&str>,
    is_desktop: bool,
    interactive: bool,
    id_prefix: &str,
    actions: &mut Vec<HudAction>,
) {
    let width = theme.hud_width();
    let applied = session.applied_edits();
    let suggested = session.suggested_edits();
    let alternatives = session.alternative_candidates();
    let latency_ms = if session.asr_latency_ms > 0 {
        session.asr_latency_ms
    } else {
        session.polish_latency_ms
    };
    let latency_text = format!("{latency_ms} ms");

    let mut available_drawers: Vec<HUDDrawer> = Vec::new();
    if !applied.is_empty() || session.has_changes_from_raw() {
        available_drawers.push(HUDDrawer::Changes);
    }
    if !suggested.is_empty() {
        available_drawers.push(HUDDrawer::Suggestions);
    }
    if !alternatives.is_empty() {
        available_drawers.push(HUDDrawer::Alternatives);
    }
    if !session.associations.is_empty() {
        available_drawers.push(HUDDrawer::Associations);
    }

    let mut inline_drawers: Vec<HUDDrawer> = available_drawers.iter().copied().take(2).collect();
    if let Some(act) = active_drawer {
        if available_drawers.contains(&act) && !inline_drawers.contains(&act) {
            if inline_drawers.len() >= 2 {
                inline_drawers.pop();
            }
            inline_drawers.push(act);
        }
    }
    let overflow_drawers: Vec<HUDDrawer> = available_drawers
        .iter()
        .copied()
        .filter(|d| !inline_drawers.contains(d))
        .collect();
    let visible_drawer = active_drawer.filter(|d| available_drawers.contains(d));

    let border_col = if theme.dark {
        Color32::from_white_alpha(28)
    } else {
        Color32::from_black_alpha(20)
    };

    let frame = Frame::new()
        .fill(theme.hud_background)
        .stroke(Stroke::new(0.85_f32, border_col))
        .corner_radius(theme.floating_radius(16))
        .shadow(theme.floating_shadow(theme.hud_shadow()))
        .inner_margin(Margin::ZERO);

    let card = frame.show(ui, |ui| {
        ui.vertical(|ui| {
            ui.set_width(width);
            ui.set_max_width(width);
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);

        // 1. Header row
        let hdr_resp = Frame::new()
            .inner_margin(Margin {
                left: 16,
                right: 16,
                top: 12,
                bottom: 8,
            })
            .show(ui, |ui| {
                ui.set_width(width - 32.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    logo_mark(ui, theme, logo, 22.0, false);

                    // Scene dropdown
                    let scene_popup_id = Id::new((id_prefix, "scene_menu"));
                    let scene_lbl = session.scene.short_title();
                    let scene_btn = ui
                        .horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            let r1 = ui.label(
                                RichText::new(&scene_lbl)
                                    .font(theme.font(TypeScale::Note))
                                    .color(theme.ink_secondary),
                            );
                            draw_icon(ui, Icon::ChevronDown, 10.0, theme.ink_tertiary);
                            r1
                        })
                        .response
                        .interact(Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(ui_text("切换场景（Tab）"));
                    if scene_btn.clicked() && interactive {
                        ui.memory_mut(|m| m.toggle_popup(scene_popup_id));
                    }
                    egui::popup_above_or_below_widget(
                        ui,
                        scene_popup_id,
                        &scene_btn,
                        egui::AboveOrBelow::Below,
                        egui::PopupCloseBehavior::CloseOnClick,
                        |ui| {
                            ui.set_min_width(120.0);
                            for mode in SceneMode::CONCRETE {
                                let sel = mode == session.scene;
                                let row = ui
                                    .horizontal(|ui| {
                                        draw_icon(
                                            ui,
                                            Icon::Check,
                                            12.0,
                                            if sel { theme.accent } else { Color32::TRANSPARENT },
                                        );
                                        if ui
                                            .selectable_label(
                                                sel,
                                                RichText::new(mode.title()).font(theme.font(TypeScale::Action)),
                                            )
                                            .clicked()
                                        {
                                            actions.push(HudAction::SwitchScene(mode));
                                            ui.close_menu();
                                        }
                                    })
                                    .response;
                                let _ = row;
                            }
                        },
                    );

                    ui.label(RichText::new("·").font(theme.font(TypeScale::Caption)).color(theme.ink_tertiary));
                    ui.label(
                        RichText::new(truncate_chars(&session.active_app_name, 18))
                            .font(theme.font(TypeScale::Note))
                            .color(theme.ink_tertiary),
                    );
                    if session.has_manual_edits {
                        ui.label(
                            RichText::new(ui_text("· 已编辑"))
                                .font(theme.font(TypeScale::Caption))
                                .color(theme.ink_tertiary),
                        );
                    }
                    if session.is_private_app {
                        draw_icon(ui, Icon::Lock, 11.5, theme.warning);
                        ui.label(
                            RichText::new(ui_text("隐私"))
                                .font(theme.font(TypeScale::Caption))
                                .color(theme.warning),
                        );
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let loc_col = location_color(theme, session.engine_location);
                        let tip = format!(
                            "{} · {} · {}",
                            session.engine_location.detail_label(),
                            session.asr_engine_label,
                            latency_text
                        );
                        ui.label(
                            RichText::new(session.engine_location.label())
                                .font(theme.font(TypeScale::Caption))
                                .color(loc_col),
                        )
                        .on_hover_text(&tip);
                        draw_icon(ui, icon_for_location(session.engine_location), 13.0, loc_col)
                            .on_hover_text(&tip);
                    });
                });
            })
            .response;

        if is_desktop && interactive {
            let drag_rect = Rect::from_min_max(
                pos2(hdr_resp.rect.left() + 92.0, hdr_resp.rect.top()),
                pos2(hdr_resp.rect.right() - 72.0, hdr_resp.rect.bottom()),
            );
            if drag_rect.width() > 24.0 {
                attach_hud_drag(ui, drag_rect, Id::new((id_prefix, "hdr_drag")), true, actions);
            }
        }

        // 2. Editable borderless multiline text
        Frame::new()
            .inner_margin(Margin {
                left: 16,
                right: 16,
                top: 2,
                bottom: 10,
            })
            .show(ui, |ui| {
                let inner_w = width - 32.0;
                ui.set_width(inner_w);
                if interactive {
                    let mut draft = session.edited_text.clone();
                    let max_h = if visible_drawer.is_some() { 130.0 } else { 200.0 };
                    let mut te_resp: Option<egui::Response> = None;
                    ScrollArea::vertical()
                        .id_salt((id_prefix, "editor_scroll"))
                        .max_height(max_h)
                        .show(ui, |ui| {
                            let te = TextEdit::multiline(&mut draft)
                                .id(Id::new((id_prefix, "editor")))
                                .frame(false)
                                .font(theme.font(TypeScale::Editor))
                                .text_color(theme.ink)
                                .hint_text(
                                    RichText::new(ui_text("识别结果（可直接编辑）"))
                                        .font(theme.font(TypeScale::Editor))
                                        .color(theme.ink_tertiary),
                                )
                                .desired_rows(2)
                                .desired_width(inner_w);
                            te_resp = Some(ui.add(te));
                        });
                    if draft != session.edited_text {
                        actions.push(HudAction::EditText(draft));
                    }
                    if let Some(r) = te_resp {
                        if r.has_focus() || is_desktop {
                            let commit_key = ui.input_mut(|i| {
                                (i.modifiers.ctrl || i.modifiers.command) && i.consume_key(i.modifiers, Key::Enter)
                            });
                            let esc_key = ui.input_mut(|i| {
                                i.modifiers.is_none() && i.consume_key(egui::Modifiers::NONE, Key::Escape)
                            });
                            let tab_key = is_desktop
                                && ui.input_mut(|i| {
                                    i.modifiers.is_none() && i.consume_key(egui::Modifiers::NONE, Key::Tab)
                                });
                            if commit_key {
                                actions.push(HudAction::Commit);
                            } else if esc_key {
                                actions.push(HudAction::Cancel);
                            } else if tab_key {
                                let idx = SceneMode::CONCRETE
                                    .iter()
                                    .position(|s| *s == session.scene)
                                    .unwrap_or(0);
                                let next = SceneMode::CONCRETE[(idx + 1) % SceneMode::CONCRETE.len()];
                                actions.push(HudAction::SwitchScene(next));
                            }
                        }
                    }
                } else {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&session.edited_text)
                                .font(theme.font(TypeScale::Editor))
                                .color(theme.ink),
                        )
                        .wrap(),
                    );
                }
            });

        // 3. Optional expandable drawer (max height 224)
        if let Some(drawer) = visible_drawer {
            Frame::new()
                .inner_margin(Margin {
                    left: 12,
                    right: 12,
                    top: 0,
                    bottom: 10,
                })
                .show(ui, |ui| {
                    let dw = width - 24.0;
                    Frame::new()
                        .fill(with_alpha(theme.surface_subtle, if theme.dark { 0.68 } else { 0.78 }))
                        .stroke(Stroke::new(0.6_f32, with_alpha(theme.border, 0.75)))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(12, 10))
                        .show(ui, |ui| {
                            ui.set_width(dw - 24.0);
                            ScrollArea::vertical()
                                .id_salt((id_prefix, "drawer_scroll", drawer))
                                .max_height(224.0)
                                .show(ui, |ui| {
                                    ui.set_width(dw - 24.0);
                                    ui.spacing_mut().item_spacing.y = 8.0;
                                    render_drawer_content(
                                        ui,
                                        theme,
                                        session,
                                        drawer,
                                        &alternatives,
                                        &latency_text,
                                        interactive,
                                        actions,
                                    );
                                });
                        });
                });
        }

        // 4. Thin divider
        hairline_divider(ui, with_alpha(theme.border, 0.75));

        // 5. Footer action bar
        Frame::new()
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_width(width - 24.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for &d in &inline_drawers {
                        render_footer_drawer_link(
                            ui,
                            theme,
                            d,
                            active_drawer == Some(d),
                            applied.len(),
                            suggested.len(),
                            alternatives.len(),
                            session.associations.len(),
                            interactive,
                            actions,
                        );
                    }

                    if !overflow_drawers.is_empty() || session.has_changes_from_raw() {
                        let more_id = Id::new((id_prefix, "more_menu"));
                        let (mr, mresp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
                        let mresp = mresp
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text(ui_text("更多选项（其他候选、联想、恢复原文）"));
                        if mresp.hovered() {
                            ui.painter().rect_filled(mr, CornerRadius::same(7), theme.surface_subtle);
                        }
                        paint_icon(ui.painter(), Rect::from_center_size(mr.center(), vec2(15.0, 15.0)), Icon::MoreHorizontal, theme.ink_secondary);
                        if mresp.clicked() && interactive {
                            ui.memory_mut(|m| m.toggle_popup(more_id));
                        }
                        egui::popup_above_or_below_widget(
                            ui,
                            more_id,
                            &mresp,
                            egui::AboveOrBelow::Above,
                            egui::PopupCloseBehavior::CloseOnClick,
                            |ui| {
                                ui.set_min_width(170.0);
                                for &d in &overflow_drawers {
                                    let lbl = drawer_label(
                                        d,
                                        applied.len(),
                                        suggested.len(),
                                        alternatives.len(),
                                        session.associations.len(),
                                    );
                                    if ui.button(RichText::new(lbl).font(theme.font(TypeScale::Action))).clicked() {
                                        actions.push(HudAction::ToggleDrawer(d));
                                        ui.close_menu();
                                    }
                                }
                                if session.has_changes_from_raw() {
                                    if !overflow_drawers.is_empty() {
                                        ui.separator();
                                    }
                                    if ui
                                        .button(RichText::new(ui_text("恢复原文")).font(theme.font(TypeScale::Action)))
                                        .clicked()
                                    {
                                        actions.push(HudAction::RestoreRaw);
                                        ui.close_menu();
                                    }
                                }
                                ui.separator();
                                ui.label(
                                    RichText::new(format!("{} · {}", session.asr_engine_label, latency_text))
                                        .font(theme.font(TypeScale::Caption))
                                        .color(theme.ink_tertiary),
                                );
                            },
                        );
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;

                        // Primary `上屏 Ctrl+↵` button with crisp vector return icon
                        let commit_text = format!("{}  Ctrl", ui_text("上屏"));
                        let mut cstyle = ButtonStyle::primary(theme);
                        cstyle.scale = TypeScale::Body;
                        cstyle.pad_x = 12.0;
                        cstyle.min_height = 34.0;
                        let cresp = styled_button(ui, theme, &commit_text, None, Some(Icon::CornerDownLeft), cstyle, true)
                            .on_hover_text(ui_text_fmt("上屏到「{0}」（⌘↵）", &[&session.active_app_name]));
                        if cresp.clicked() && interactive {
                            actions.push(HudAction::Commit);
                        }

                        // Cancel
                        let mut kstyle = ButtonStyle::ghost(theme);
                        kstyle.min_height = 32.0;
                        kstyle.pad_x = 8.0;
                        if styled_button(ui, theme, &ui_text("取消"), None, None, kstyle, true)
                            .on_hover_text(ui_text("取消（Esc）"))
                            .clicked()
                            && interactive
                        {
                            actions.push(HudAction::Cancel);
                        }

                        // Copy icon
                        let (cr, cpresp) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
                        let cpresp = cpresp
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text(ui_text("复制当前文本"));
                        if cpresp.hovered() {
                            ui.painter().rect_filled(cr, CornerRadius::same(7), theme.surface_subtle);
                        }
                        paint_icon(ui.painter(), Rect::from_center_size(cr.center(), vec2(16.0, 16.0)), Icon::Copy, theme.ink_secondary);
                        if cpresp.clicked() && interactive {
                            actions.push(HudAction::CopyCurrent);
                        }
                    });
                });
            });
        });
    });

    if let Some(msg) = warning {
        let galley = ui
            .painter()
            .layout_no_wrap(msg.to_string(), theme.font(TypeScale::Caption), theme.warning);
        let pill_rect = Rect::from_center_size(
            pos2(card.response.rect.center().x, card.response.rect.top() + 18.0),
            galley.size() + vec2(18.0, 10.0),
        );
        ui.painter().rect_filled(pill_rect, CornerRadius::same(14), theme.warning_soft);
        ui.painter().rect_stroke(pill_rect, CornerRadius::same(14), Stroke::new(1.0_f32, theme.warning_border), StrokeKind::Inside);
        ui.painter().galley(pill_rect.center() - galley.size() * 0.5, galley, theme.warning);
    }
}

fn drawer_label(
    drawer: HUDDrawer,
    applied: usize,
    suggested: usize,
    alternatives: usize,
    associations: usize,
) -> String {
    match drawer {
        HUDDrawer::Changes => {
            if applied > 0 {
                ui_text_fmt("改动 {0}", &[&applied.to_string()])
            } else {
                ui_text("原文")
            }
        }
        HUDDrawer::Suggestions => ui_text_fmt("建议 {0}", &[&suggested.to_string()]),
        HUDDrawer::Alternatives => ui_text_fmt("候选 {0}", &[&alternatives.to_string()]),
        HUDDrawer::Associations => ui_text_fmt("联想 {0}", &[&associations.to_string()]),
    }
}

#[allow(clippy::too_many_arguments)]
fn render_footer_drawer_link(
    ui: &mut Ui,
    theme: &Theme,
    drawer: HUDDrawer,
    is_open: bool,
    applied: usize,
    suggested: usize,
    alternatives: usize,
    associations: usize,
    interactive: bool,
    actions: &mut Vec<HudAction>,
) {
    let label = drawer_label(drawer, applied, suggested, alternatives, associations);
    let is_suggestion = drawer == HUDDrawer::Suggestions;
    let fg = if is_suggestion {
        theme.warning
    } else if is_open {
        if drawer == HUDDrawer::Associations {
            theme.assoc
        } else {
            theme.accent
        }
    } else {
        theme.ink_secondary
    };
    let bg = if !is_open {
        Color32::TRANSPARENT
    } else if is_suggestion {
        theme.warning_soft
    } else if drawer == HUDDrawer::Associations {
        theme.assoc_soft
    } else {
        theme.accent_soft
    };
    let style = ButtonStyle {
        bg,
        bg_hover: if bg == Color32::TRANSPARENT {
            theme.surface_subtle
        } else {
            lerp_color(bg, fg, 0.08)
        },
        bg_active: theme.accent_soft,
        fg,
        border: Color32::TRANSPARENT,
        radius: 255,
        pad_x: if is_open { 9.0 } else { 6.0 },
        min_height: 28.0,
        min_width: 0.0,
        scale: TypeScale::Action,
        bold: is_open || is_suggestion,
    };
    let ic = if is_suggestion { Some(Icon::AlertCircle) } else { None };
    if styled_button(ui, theme, &label, ic, None, style, true).clicked() && interactive {
        actions.push(HudAction::ToggleDrawer(drawer));
    }
}

#[allow(clippy::too_many_arguments)]
fn render_drawer_content(
    ui: &mut Ui,
    theme: &Theme,
    session: &CandidateSession,
    drawer: HUDDrawer,
    alternatives: &[&CandidateItem],
    latency_text: &str,
    interactive: bool,
    actions: &mut Vec<HudAction>,
) {
    match drawer {
        HUDDrawer::Changes => {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(ui_text("改动对比（删除线为移除，下划线为新增）"))
                        .font(theme.font_bold(TypeScale::Caption))
                        .color(theme.ink_secondary),
                );
                if session.has_changes_from_raw() {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let mut st = ButtonStyle::ghost(theme);
                        st.fg = theme.accent;
                        st.bold = true;
                        st.scale = TypeScale::Caption;
                        st.min_height = 24.0;
                        st.pad_x = 6.0;
                        if styled_button(ui, theme, &ui_text("一键恢复原文"), None, None, st, true).clicked()
                            && interactive
                        {
                            actions.push(HudAction::RestoreRaw);
                        }
                    });
                }
            });

            Frame::new()
                .fill(theme.surface)
                .stroke(Stroke::new(1.0_f32, theme.border))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    inline_diff_view(ui, theme, &session.diff_segments);
                });

            let applied = session.applied_edits();
            for edit in applied {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let ic = match edit.risk {
                        EditRisk::High => Icon::AlertCircle,
                        _ => Icon::Sparkles,
                    };
                    draw_icon(ui, ic, 13.0, theme.accent);
                    let summary = edit_summary(edit);
                    let text_w = (ui.available_width() - 62.0).max(80.0);
                    ui.allocate_ui(vec2(text_w, 24.0), |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(summary).font(theme.font(TypeScale::Note)).color(theme.ink),
                            )
                            .wrap(),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let mut st = ButtonStyle::secondary(theme);
                        st.scale = TypeScale::Caption;
                        st.min_height = 26.0;
                        st.pad_x = 9.0;
                        if styled_button(ui, theme, &ui_text("撤销"), None, None, st, true).clicked() && interactive {
                            actions.push(HudAction::ToggleEdit(edit.id.clone()));
                        }
                    });
                });
            }

            ui.label(
                RichText::new(format!(
                    "{} · {} · {}",
                    session.asr_engine_label,
                    latency_text,
                    session.primary_style.title()
                ))
                .font(theme.font(TypeScale::Caption))
                .color(theme.ink_tertiary),
            );
        }
        HUDDrawer::Suggestions => {
            ui.add(
                egui::Label::new(
                    RichText::new(ui_text("以下改动可能影响原意、人名或数字，默认未静默覆盖："))
                        .font(theme.font(TypeScale::Caption))
                        .color(theme.warning),
                )
                .wrap(),
            );
            for edit in session.suggested_edits() {
                Frame::new()
                    .fill(theme.surface)
                    .stroke(Stroke::new(1.0_f32, theme.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            draw_icon(ui, Icon::AlertCircle, 14.0, theme.warning);
                            let btn_reserve = if edit.learnable_pair { 142.0 } else { 62.0 };
                            let text_w = (ui.available_width() - btn_reserve).max(100.0);
                            ui.vertical(|ui| {
                                ui.set_max_width(text_w);
                                ui.spacing_mut().item_spacing.y = 3.0;
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(edit_summary(edit))
                                            .font(theme.font_bold(TypeScale::Action))
                                            .color(theme.ink),
                                    )
                                    .wrap(),
                                );
                                if let Some(ref note) = edit.protection_note {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(note)
                                                .font(theme.font(TypeScale::Caption))
                                                .color(theme.ink_tertiary),
                                        )
                                        .wrap(),
                                    );
                                }
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let apply_style = ButtonStyle {
                                    bg: theme.warning_soft,
                                    bg_hover: lerp_color(theme.warning_soft, theme.warning, 0.14),
                                    bg_active: lerp_color(theme.warning_soft, theme.warning, 0.22),
                                    fg: theme.warning,
                                    border: theme.warning_border,
                                    radius: 7,
                                    pad_x: 9.0,
                                    min_height: 28.0,
                                    min_width: 0.0,
                                    scale: TypeScale::Caption,
                                    bold: true,
                                };
                                if styled_button(ui, theme, &ui_text("应用"), None, None, apply_style, true).clicked()
                                    && interactive
                                {
                                    actions.push(HudAction::ToggleEdit(edit.id.clone()));
                                }
                                if edit.learnable_pair {
                                    let mut ls = ButtonStyle::secondary(theme);
                                    ls.scale = TypeScale::Caption;
                                    ls.min_height = 28.0;
                                    ls.pad_x = 8.0;
                                    if styled_button(ui, theme, &ui_text("记住词条"), None, None, ls, true).clicked()
                                        && interactive
                                    {
                                        actions.push(HudAction::LearnPair(
                                            edit.original.clone(),
                                            edit.replacement.clone(),
                                        ));
                                    }
                                }
                            });
                        });
                    });
            }
        }
        HUDDrawer::Alternatives => {
            for item in alternatives {
                Frame::new()
                    .fill(theme.surface)
                    .stroke(Stroke::new(1.0_f32, theme.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let text_w = (ui.available_width() - 68.0).max(100.0);
                            ui.vertical(|ui| {
                                ui.set_max_width(text_w);
                                ui.spacing_mut().item_spacing.y = 3.0;
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(item.style.title())
                                            .font(theme.font_bold(TypeScale::Caption))
                                            .color(if item.is_high_risk { theme.warning } else { theme.accent }),
                                    );
                                    if let Some(ref note) = item.note {
                                        ui.label(
                                            RichText::new(note)
                                                .font(theme.font(TypeScale::Caption))
                                                .color(theme.ink_tertiary),
                                        );
                                    }
                                });
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&item.text)
                                            .font(theme.font(TypeScale::Action))
                                            .color(theme.ink),
                                    )
                                    .wrap(),
                                );
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let mut st = ButtonStyle::accent_soft(theme);
                                st.scale = TypeScale::Caption;
                                st.min_height = 28.0;
                                st.border = Color32::TRANSPARENT;
                                if styled_button(ui, theme, &ui_text("采用"), None, None, st, true).clicked()
                                    && interactive
                                {
                                    actions.push(HudAction::UseAlternative((*item).clone()));
                                }
                            });
                        });
                    });
            }
        }
        HUDDrawer::Associations => {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for item in &session.associations {
                    let label = format!("{}  {}", item.display_text, item.source.label());
                    let st = ButtonStyle {
                        bg: theme.assoc_soft,
                        bg_hover: lerp_color(theme.assoc_soft, theme.assoc, 0.12),
                        bg_active: lerp_color(theme.assoc_soft, theme.assoc, 0.2),
                        fg: theme.ink,
                        border: with_alpha(theme.assoc_border, 0.65),
                        radius: 8,
                        pad_x: 9.0,
                        min_height: 28.0,
                        min_width: 0.0,
                        scale: TypeScale::Action,
                        bold: false,
                    };
                    if styled_button(ui, theme, &label, None, None, st, true).clicked() && interactive {
                        actions.push(HudAction::ApplyAssociation(item.clone()));
                    }
                }
            });
        }
    }
}

fn edit_summary(edit: &TextEditItem) -> String {
    match edit.kind {
        EditKind::PunctuationAndSpacing | EditKind::Enumeration | EditKind::TonePolish => {
            format!("{}：{}", edit.kind.label(), edit.reason)
        }
        EditKind::FillerRemoval => edit.reason.clone(),
        EditKind::AliasCorrection | EditKind::Homophone | EditKind::SpokenNumber => {
            format!("{} → {}（{}）", edit.original, edit.replacement, edit.kind.label())
        }
        EditKind::SelfCorrection | EditKind::LlmRewrite => {
            let orig = truncate_chars(&edit.original, 26);
            let rep = truncate_chars(&edit.replacement, 26);
            format!("{}：{} → {}", edit.reason, orig, rep)
        }
    }
}

pub fn render_focus_mismatch_card(
    ui: &mut Ui,
    theme: &Theme,
    prompt: &FocusMismatchPrompt,
    is_desktop: bool,
    actions: &mut Vec<HudAction>,
) {
    let width = theme.hud_width();
    Frame::new()
        .fill(theme.hud_background)
        .stroke(Stroke::new(1.2_f32, theme.warning_border))
        .corner_radius(theme.floating_radius(Theme::PANEL_RADIUS))
        .shadow(theme.floating_shadow(theme.hud_shadow()))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(width - 28.0);
                ui.set_max_width(width - 28.0);
                ui.spacing_mut().item_spacing = vec2(8.0, 10.0);

            let hdr = ui
                .horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    draw_icon(ui, Icon::AlertTriangle, 17.0, theme.warning);
                    ui.label(
                        RichText::new(ui_text("焦点已切换，已暂停自动上屏"))
                            .font(theme.font_bold(TypeScale::Body))
                            .color(theme.ink),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        pill_tag(
                            ui,
                            theme,
                            &ui_text("防误插入"),
                            theme.warning,
                            theme.warning_soft,
                            Color32::TRANSPARENT,
                            Some(Icon::ShieldAlert),
                        );
                    });
                })
                .response;
            if is_desktop {
                attach_hud_drag(ui, hdr.rect, Id::new("hud_fm_drag"), true, actions);
            }

            let explain = ui_text_fmt(
                "录音开始时你在「{0}」，当前前台是「{1}」。请选择上屏目标，或只复制文本。",
                &[&prompt.expected.target.app_name, &prompt.actual.target.app_name],
            );
            ui.add(egui::Label::new(RichText::new(explain).font(theme.font(TypeScale::Action)).color(theme.ink_secondary)).wrap());

            Frame::new()
                .fill(theme.surface_subtle)
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(
                        egui::Label::new(
                            RichText::new(truncate_chars(&prompt.text, 90))
                                .font(theme.font(TypeScale::Action))
                                .color(theme.ink),
                        )
                        .wrap(),
                    );
                });

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                let mut s1 = ButtonStyle::subtle(theme);
                s1.fg = theme.ink_secondary;
                s1.border = Color32::TRANSPARENT;
                if styled_button(ui, theme, &ui_text("仅复制到剪贴板"), None, None, s1, true).clicked() {
                    actions.push(HudAction::ResolveFocusMismatch(FocusMismatchResolution::CopyOnly));
                }

                let mut s2 = ButtonStyle::secondary(theme);
                s2.border = theme.border_strong;
                let act_lbl = ui_text_fmt("插入「{0}」", &[&prompt.actual.target.app_name]);
                if styled_button(ui, theme, &act_lbl, None, None, s2, true).clicked() {
                    actions.push(HudAction::ResolveFocusMismatch(FocusMismatchResolution::InsertIntoActual));
                }

                let s3 = ButtonStyle::primary(theme);
                let exp_lbl = ui_text_fmt("切回「{0}」上屏", &[&prompt.expected.target.app_name]);
                if styled_button(ui, theme, &exp_lbl, None, None, s3, true).clicked() {
                    actions.push(HudAction::ResolveFocusMismatch(FocusMismatchResolution::ReturnToExpected));
                }
            });
            });
        });
}

pub fn render_committed_toast(
    ui: &mut Ui,
    theme: &Theme,
    toast: &CommittedToast,
    is_desktop: bool,
    actions: &mut Vec<HudAction>,
) {
    Frame::new()
        .fill(theme.hud_background)
        .stroke(Stroke::new(1.0_f32, theme.success_border))
        .corner_radius(theme.floating_radius(28))
        .shadow(theme.floating_shadow(theme.hud_shadow()))
        .inner_margin(Margin::symmetric(14, 9))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let drag = ui
                    .horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        pill_tag(
                            ui,
                            theme,
                            &toast.outcome_title,
                            theme.success,
                            theme.success_soft,
                            Color32::TRANSPARENT,
                            Some(Icon::CheckCircle),
                        );
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.set_max_width(195.0);
                            ui.label(
                                RichText::new(truncate_chars(&toast.outcome_note, 22))
                                    .font(theme.font_bold(TypeScale::Action))
                                    .color(theme.ink),
                            );
                            ui.label(
                                RichText::new(truncate_chars(&toast.text, 24))
                                    .font(theme.font(TypeScale::Caption))
                                    .color(theme.ink_tertiary),
                            );
                        });
                    })
                    .response;
                if is_desktop {
                    attach_hud_drag(ui, drag.rect, Id::new("hud_toast_drag"), true, actions);
                }

                if toast.can_undo && !toast.is_clipboard_fallback {
                    let mut st = ButtonStyle::subtle(theme);
                    st.border = Color32::TRANSPARENT;
                    st.scale = TypeScale::Note;
                    st.min_height = 28.0;
                    if styled_button(ui, theme, &ui_text("撤销"), None, None, st, true).clicked() {
                        actions.push(HudAction::UndoCommit);
                    }
                }
                if toast.text != toast.raw_text {
                    let mut st = ButtonStyle::accent_soft(theme);
                    st.border = Color32::TRANSPARENT;
                    st.scale = TypeScale::Note;
                    st.min_height = 28.0;
                    let lbl = ui_text(if toast.is_clipboard_fallback { "复制原文" } else { "切回原文" });
                    if styled_button(ui, theme, &lbl, None, None, st, true).clicked() {
                        actions.push(HudAction::RevertCommitToRaw);
                    }
                }
                let mut cs = ButtonStyle::ghost(theme);
                cs.fg = theme.ink_tertiary;
                cs.scale = TypeScale::Caption;
                cs.min_height = 28.0;
                if styled_button(ui, theme, &ui_text("关闭"), None, None, cs, true).clicked() {
                    actions.push(HudAction::Cancel);
                }
            });
        });
}

pub fn render_error_card(
    ui: &mut Ui,
    theme: &Theme,
    info: &HUDErrorInfo,
    is_desktop: bool,
    actions: &mut Vec<HudAction>,
) {
    let width = theme.hud_width();
    Frame::new()
        .fill(theme.hud_background)
        .stroke(Stroke::new(1.2_f32, theme.danger_border))
        .corner_radius(theme.floating_radius(Theme::PANEL_RADIUS))
        .shadow(theme.floating_shadow(theme.hud_shadow()))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(width - 28.0);
                ui.set_max_width(width - 28.0);
                ui.spacing_mut().item_spacing = vec2(8.0, 10.0);

            let hdr = ui
                .horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    pill_tag(
                        ui,
                        theme,
                        &ui_text("操作未完成"),
                        theme.danger,
                        theme.danger_soft,
                        Color32::TRANSPARENT,
                        Some(Icon::AlertTriangle),
                    );
                    ui.label(
                        RichText::new(&info.title)
                            .font(theme.font_bold(TypeScale::Body))
                            .color(theme.ink),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        crate::widgets::engine_location_badge(ui, theme, info.location, true);
                    });
                })
                .response;
            if is_desktop {
                attach_hud_drag(ui, hdr.rect, Id::new("hud_err_drag"), true, actions);
            }

            ui.add(
                egui::Label::new(
                    RichText::new(&info.message)
                        .font(theme.font(TypeScale::Action))
                        .color(theme.ink_secondary),
                )
                .wrap(),
            );

            ui.allocate_ui_with_layout(
                vec2(width - 28.0, 34.0),
                Layout::right_to_left(Align::Center),
                |ui| {
                    ui.set_width(width - 28.0);
                    ui.spacing_mut().item_spacing.x = 8.0;
                let sec = ButtonStyle::subtle(theme);
                let pri = ButtonStyle::primary(theme);
                if styled_button(ui, theme, &ui_text("关闭"), None, None, sec, true).clicked() {
                    actions.push(HudAction::Cancel);
                }
                if info.can_retry_recording
                    && styled_button(ui, theme, &ui_text("重新录音"), None, None, pri, true).clicked()
                {
                    actions.push(HudAction::RetryRecording);
                }
                if info.can_retry_audio
                    && styled_button(ui, theme, &ui_text("重试识别"), None, None, pri, true).clicked()
                {
                    actions.push(HudAction::RetryAudio);
                }
                if let Some(ref text) = info.preserved_text {
                    if styled_button(ui, theme, &ui_text("再次复制"), None, None, sec, true).clicked() {
                        actions.push(HudAction::CopyText(text.clone()));
                    }
                }
                if info.can_open_mic_settings
                    && styled_button(ui, theme, &ui_text("打开麦克风设置"), None, None, pri, true).clicked()
                {
                    actions.push(HudAction::OpenMicSettings);
                }
                if info.can_recheck_engine
                    && styled_button(ui, theme, &ui_text("检测服务"), None, None, sec, true).clicked()
                {
                    actions.push(HudAction::RecheckEngine);
                }
            });
            });
        });
}

/// Computes HUD screen rect using `HUDPosition` fractions inside the active monitor work area.
pub fn compute_hud_rect(
    size: egui::Vec2,
    work_area: ScreenRect,
    position: Option<&HUDPosition>,
) -> ScreenRect {
    HUDPosition::frame_for(size.x as f64, size.y as f64, work_area, position)
}
