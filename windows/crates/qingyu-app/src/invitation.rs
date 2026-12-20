use std::time::{Duration, Instant};

use egui::{vec2, Align2, CornerRadius, Frame, Id, Margin, RichText, Stroke};
use qingyu_core::{ui_text, EngineLocation, HistoryRecord};

use crate::state::AppState;
use crate::theme::{Theme, TypeScale};
use crate::widgets::primary_button;

const REPOSITORY: &str = "https://github.com/cloveric/tarovoice";
const IDLE: Duration = Duration::from_secs(30);
const DISPLAY: Duration = Duration::from_secs(20);

#[derive(Default)]
pub struct Invitation {
    waiting: Option<Instant>,
    visible: Option<Instant>,
}

fn eligible(dates: impl Iterator<Item = chrono::NaiveDate>) -> bool {
    let mut days = std::collections::HashSet::new();
    for (i, date) in dates.enumerate() {
        days.insert(date);
        if i >= 9 && days.len() >= 3 {
            return true;
        }
    }
    false
}

fn eligible_history(history: &[HistoryRecord]) -> bool {
    eligible(
        history
            .iter()
            .filter(|item| item.engine_location != EngineLocation::Simulated)
            .map(|item| item.timestamp.with_timezone(&chrono::Local).date_naive()),
    )
}

pub fn open_repository(state: &mut AppState) {
    if let Err(err) = qingyu_platform::open_url(REPOSITORY) {
        state.show_banner(err, false);
        return;
    }
    state.project_invitation.visible = None;
    if !state.ui_preferences.github_invitation_shown {
        state.ui_preferences.github_invitation_shown = true;
        state.persist_ui_preferences();
    }
}

pub fn render(ctx: &egui::Context, theme: &Theme, state: &mut AppState, sidebar: f32) {
    if state.preview.is_some()
        || !state.main_window_visible
        || !state.hud_mode.is_hidden()
        || state.show_onboarding
        || state.show_update_dialog
        || state.status_banner.is_some()
        || state.lexicon_editor.is_some()
        || state.lexicon_import.is_some()
        || state.history_draft.is_some()
        || state.capturing_hotkey
        || ctx.memory(|m| m.any_popup_open())
        || !ctx.input(|i| i.focused)
    {
        state.project_invitation = Invitation::default();
        return;
    }
    let now = Instant::now();
    if !state.ui_preferences.github_invitation_shown {
        let since = state.project_invitation.waiting.get_or_insert(now);
        if ctx.input(|i| {
            i.events.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::Key { .. }
                        | egui::Event::PointerButton { .. }
                        | egui::Event::MouseWheel { .. }
                        | egui::Event::Text(_)
                )
            })
        }) {
            *since = now;
        }
        if since.elapsed() < IDLE {
            ctx.request_repaint_after(IDLE.saturating_sub(since.elapsed()));
            return;
        }
        if !eligible_history(&state.history) {
            state.project_invitation.waiting = None;
            return;
        }
        state.ui_preferences.github_invitation_shown = true;
        state.project_invitation.visible = Some(now);
        state.persist_ui_preferences();
    }
    let Some(at) = state.project_invitation.visible else {
        return;
    };
    if at.elapsed() >= DISPLAY || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.project_invitation.visible = None;
        return;
    }
    ctx.request_repaint_after(DISPLAY.saturating_sub(at.elapsed()));
    egui::Area::new(Id::new("github_invitation"))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_BOTTOM, vec2(sidebar * 0.5, -18.0))
        .show(ctx, |ui| {
            Frame::new()
                .fill(theme.surface)
                .stroke(Stroke::new(1.0_f32, theme.border))
                .corner_radius(CornerRadius::same(14))
                .shadow(theme.soft_shadow())
                .inner_margin(Margin::symmetric(18, 12))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 14.0;
                        ui.label(RichText::new("★").size(20.0).color(theme.bird_flame));
                        ui.vertical(|ui| {
                            ui.set_max_width(310.0);
                            ui.label(
                                RichText::new(ui_text("喜欢清语吗？"))
                                    .font(theme.font_bold(TypeScale::Action))
                                    .color(theme.ink),
                            );
                            ui.label(
                                RichText::new(ui_text(
                                    "在 GitHub 上给项目加颗星，帮更多人发现它。",
                                ))
                                .font(theme.font(TypeScale::Note))
                                .color(theme.ink_secondary),
                            );
                        });
                        if primary_button(ui, theme, &ui_text("在 GitHub 加星"), None).clicked()
                        {
                            open_repository(state);
                        }
                        if ui.link(ui_text("不再提醒")).clicked() {
                            state.project_invitation.visible = None;
                        }
                    });
                });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_invitation_counts_active_days_and_survives_restart() {
        let dates = |n: usize, days: usize| {
            (0..n).map(move |i| {
                chrono::NaiveDate::from_ymd_opt(2026, 12, (i % days + 1) as u32).unwrap()
            })
        };
        assert!(!eligible(dates(9, 3)));
        assert!(!eligible(dates(11, 2)));
        assert!(eligible(dates(10, 3)));
        let mut prefs: qingyu_core::UiPreferences = serde_json::from_str("{}").unwrap();
        assert!(!prefs.github_invitation_shown);
        prefs.github_invitation_shown = true;
        let saved = serde_json::to_string(&prefs).unwrap();
        assert!(
            serde_json::from_str::<qingyu_core::UiPreferences>(&saved)
                .unwrap()
                .github_invitation_shown
        );
    }
}
