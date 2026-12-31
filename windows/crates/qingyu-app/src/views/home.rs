use egui::{vec2, Align, Frame, Id, Layout, Margin, ScrollArea, Sense, Ui};
use qingyu_core::{ui_text, CommitStyle};

use crate::hud::{clamp_physical_rect, HudAction};
use crate::icons::Icon;
use crate::pearl_views::stage;
use crate::porcelain::porcelain_frame;
use crate::state::{AppState, HUDMode};
use crate::theme::Theme;
use crate::widgets::{ghost_button, page_title_bar, segmented_control, segmented_width, PAGE_MARGIN};

pub fn title_bar(ui: &mut Ui, theme: &Theme, state: &mut AppState) {
    page_title_bar(ui, theme, &ui_text("首页"), |ui| {
        let mut style = state.settings.commit_style;
        let styles = [
            (CommitStyle::DirectWithUndo, ui_text("直接上屏")),
            (CommitStyle::CandidateBar, ui_text("浮窗确认")),
        ];
        let width = segmented_width(ui, theme, &styles, 76.0);
        if segmented_control(ui, theme, &mut style, &styles, width, 34.0) {
            state.settings.commit_style = style;
            state.persist_settings();
        }
        if ghost_button(ui, theme, &ui_text("音频文件转文字…"), Some(Icon::Waveform))
            .on_hover_text(ui_text("选一段录音，转出来的文字会出现在这一页"))
            .clicked()
        {
            pick_audio_file(state);
        }
    });
}

/// The first page: the pearl beside the keys.
pub fn render(ui: &mut Ui, theme: &Theme, state: &mut AppState) {
    let page_h = ui.available_height();
    ScrollArea::vertical()
        .id_salt("home_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            Frame::new().inner_margin(PAGE_MARGIN).show(ui, |ui| {
                let content_w = ui.available_width().max(520.0);
                ui.set_width(content_w);
                ui.spacing_mut().item_spacing.y = 16.0;

                ui.add_space(air(page_h));
                pearl_and_keys(ui, theme, state, content_w);
            });
        });
}

fn pearl_and_keys(ui: &mut Ui, theme: &Theme, state: &mut AppState, width: f32) {
    const STAGE_H: f32 = 260.0;
    let top = ui.cursor().min;
    let stage_w = (width * 0.37).min(330.0);
    // The pearl stands beside the middle of the card, as tall as that was last time.
    let id = Id::new("home_keys_height");
    let last: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(310.0);
    let place = egui::Rect::from_min_size(top + vec2(0.0, (last - STAGE_H) * 0.5), vec2(stage_w, STAGE_H));
    let mut left = ui.new_child(egui::UiBuilder::new().id_salt("home_pearl").max_rect(place).layout(Layout::top_down(Align::LEFT)));
    // Its waves run on into the margin and below the card, which is painted later.
    if stage(&mut left, theme, state, false, PAGE_MARGIN.leftf()).on_hover_text(ui_text("点一下开始说话，说完的文字打进当前窗口")).clicked() {
        state.toggle_recording(false);
    }
    let place = egui::Rect::from_min_size(top + vec2(stage_w + 18.0, 0.0), vec2(width - stage_w - 18.0, last));
    let mut right = ui.new_child(egui::UiBuilder::new().id_salt("home_keys").max_rect(place).layout(Layout::top_down(Align::LEFT)));
    let card = porcelain_frame(&mut right, theme, 18, Margin::ZERO, |ui| {
        ui.set_width(ui.available_width());
        super::shortcuts::home_keys(ui, theme, state);
    });
    let height = card.response.rect.height();
    if (height - last).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, height));
        ui.ctx().request_discard("the card with the keys changed its height");
    }
    ui.allocate_rect(egui::Rect::from_min_size(top, vec2(width, height.max(STAGE_H))), Sense::hover());
}

/// The pearl does not hang at the top of an empty page.
fn air(height: f32) -> f32 {
    ((height - 330.0) * 0.36).max(0.0)
}

fn pick_audio_file(state: &mut AppState) {
    if let Some(path) = rfd::FileDialog::new()
        .set_title(ui_text("选择本地音频文件"))
        .add_filter("Audio", &["wav", "mp3", "m4a", "flac", "ogg", "aiff"])
        .pick_file()
    {
        state.transcribe_local_audio_file(path);
    }
}

pub fn apply_hud_actions(state: &mut AppState, actions: Vec<HudAction>, ctx: Option<&egui::Context>) {
    for action in actions {
        match action {
            HudAction::StopRecording => state.stop_recording_and_transcribe(),
            HudAction::Cancel => state.cancel_transcription(),
            HudAction::CancelByKey => state.cancel_dictation_by_key(),
            HudAction::ToggleDrawer(d) => state.toggle_drawer(d),
            HudAction::EditText(t) => state.update_edited_text(t),
            HudAction::SwitchScene(s) => state.switch_candidate_scene(s),
            HudAction::ToggleEdit(id) => state.toggle_edit(&id),
            HudAction::LearnPair(a, b) => state.learn_pair(&a, &b),
            HudAction::RestoreRaw => state.restore_raw_text(),
            HudAction::UseAlternative(c) => state.use_alternative_candidate(&c),
            HudAction::ApplyAssociation(a) => state.append_association_to_candidate(&a),
            HudAction::CopyCurrent => {
                if let HUDMode::Candidates { ref session, .. } = state.hud_mode {
                    let t = session.edited_text.clone();
                    let copied = state.copy_text(&t);
                    state.show_banner(ui_text(if copied { "已复制到剪贴板" } else { "剪贴板写入失败，请重试" }), false);
                }
            }
            HudAction::Commit => state.commit_current_result(),
            HudAction::ManualPolish => state.trigger_manual_polish(),
            HudAction::ResolveFocusMismatch(r) => state.resolve_focus_mismatch(r),
            HudAction::UndoCommit => state.undo_last_commit(),
            HudAction::ActOnNotice => state.act_on_notice(),
            HudAction::ToggleToastMore => {
                if let HUDMode::Committed(toast) = &mut state.hud_mode {
                    toast.show_more = !toast.show_more;
                    toast.committed_at = std::time::Instant::now();
                }
            }
            HudAction::RevertCommitToRaw => state.revert_last_commit_to_raw(),
            HudAction::ApplyLatePolish => state.apply_late_polished_commit(),
            HudAction::RetryAudio => state.retry_preserved_audio(),
            HudAction::RetryRecording => state.retry_recording(),
            HudAction::OpenMicSettings => state.open_mic_settings(),
            HudAction::RecheckEngine => state.recheck_engine(),
            HudAction::CopyText(t) => {
                let copied = state.copy_text(&t);
                if let HUDMode::Committed(toast) = &mut state.hud_mode {
                    toast.outcome_note = ui_text(if copied { "已复制到剪贴板" } else { "剪贴板写入失败，请重试" });
                    toast.committed_at = std::time::Instant::now();
                }
            }
            HudAction::DragStarted(press_offset) => {
                state.is_dragging_hud = true;
                state.hud_drag_offset_phys = press_offset.or_else(|| {
                    let hwnd = qingyu_platform::find_own_window_by_title("QingYuHUD")?;
                    let (cx, cy) = qingyu_platform::cursor_screen_pos_physical()?;
                    let (wx, wy, _, _) = qingyu_platform::window_rect_physical(hwnd)?;
                    Some((cx - wx, cy - wy))
                });
            }
            HudAction::DragMoved(pos) => {
                if let (Some((ox, oy)), Some(hwnd), Some((cx, cy))) = (
                    state.hud_drag_offset_phys,
                    qingyu_platform::find_own_window_by_title("QingYuHUD"),
                    qingyu_platform::cursor_screen_pos_physical(),
                ) {
                    // Use SWP_NOSIZE during drag so crossing DPI boundaries doesn't clip to old size.
                    qingyu_platform::move_window_no_activate(hwnd, cx - ox, cy - oy, true);
                } else if let Some(c) = ctx {
                    c.send_viewport_cmd_to(
                        egui::ViewportId::from_hash_of("qingyu_hud"),
                        egui::ViewportCommand::OuterPosition(pos),
                    );
                }
            }
            HudAction::DragEnded(pos) => {
                state.is_dragging_hud = false;
                let hwnd = qingyu_platform::find_own_window_by_title("QingYuHUD");
                if let (Some(h), Some((ox, oy)), Some((cx, cy))) = (
                    hwnd,
                    state.hud_drag_offset_phys,
                    qingyu_platform::cursor_screen_pos_physical(),
                ) {
                    qingyu_platform::move_window_no_activate(h, cx - ox, cy - oy, true);
                }
                state.hud_drag_offset_phys = None;
                // Read monitor & DPI of the window's final position so cross-DPI drops scale once.
                let mon = hwnd
                    .map(qingyu_platform::window_monitor_work_area)
                    .unwrap_or_else(qingyu_platform::current_monitor_work_area);
                let scale = mon.scale_factor.max(1.0) as f64;
                let (lx, ly) = if let Some(h) = hwnd {
                    if let Some((wx, wy, _, _)) = qingyu_platform::window_rect_physical(h) {
                        (wx as f64 / scale, wy as f64 / scale)
                    } else {
                        (pos.x as f64, pos.y as f64)
                    }
                } else {
                    (pos.x as f64, pos.y as f64)
                };
                let raw_frame = qingyu_core::ScreenRect::new(
                    lx,
                    ly,
                    state.hud_last_size.x as f64,
                    state.hud_last_size.y as f64,
                );
                let hud_pos = qingyu_core::HUDPosition::from_frame(raw_frame, mon.work_area, Some(mon.id));
                let clamped = qingyu_core::HUDPosition::frame_for(
                    raw_frame.width,
                    raw_frame.height,
                    mon.work_area,
                    Some(&hud_pos),
                );
                state.hud_position = Some(hud_pos);
                if let Some(h) = hwnd {
                    let (px, py, pw, ph) = clamp_physical_rect(
                        clamped.x,
                        clamped.y,
                        clamped.width,
                        clamped.height,
                        mon.work_area,
                        scale,
                    );
                    qingyu_platform::set_window_position_no_activate(h, px, py, pw, ph, true);
                }
            }
        }
    }
}
