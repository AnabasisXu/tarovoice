use egui::{
    vec2, Align, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Sense, Stroke,
    StrokeKind, Ui,
};
use qingyu_core::{ui_text, AppPalette, AppearanceMode, EngineLocation, SceneMode};

use crate::hud::{render_candidate_hud, render_recording_capsule};
use crate::state::AppState;
use crate::theme::{with_alpha, Theme, TypeScale};
use crate::widgets::{
    centered_row, choice_card, matched_card, page_subtitle, page_title_bar, radio_mark,
    section_card, segmented_control, text_width, title_row, wrapped_height, PAGE_MARGIN,
};

const SAMPLE_LEVELS: [f32; 24] = [
    0.16, 0.28, 0.48, 0.72, 0.56, 0.88, 0.94, 0.64,
    0.38, 0.74, 0.86, 0.52, 0.34, 0.50, 0.78, 0.60,
    0.28, 0.22, 0.46, 0.68, 0.52, 0.30, 0.18, 0.14,
];

pub fn title_bar(ui: &mut Ui, theme: &Theme, _state: &mut AppState) {
    page_title_bar(ui, theme, &ui_text("主题"), |_| {});
}

pub fn render(ui: &mut Ui, theme: &Theme, state: &mut AppState) {
    let preview_session = state.theme_preview_session().clone();

    ScrollArea::vertical()
        .id_salt("theme_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            Frame::new().inner_margin(PAGE_MARGIN).show(ui, |ui| {
                let w = ui.available_width().max(560.0);
                ui.set_width(w);
                ui.spacing_mut().item_spacing.y = 18.0;

                page_subtitle(ui, theme, &ui_text("统一调整字号、配色与深浅外观，并在下方实时预览浮窗样式。"));

                // 1. Palette selector
                section_card(ui, theme, 18, |ui| {
                    let iw = ui.available_width();
                    ui.spacing_mut().item_spacing.y = 10.0;
                    let title = ui_text("外观配色（TaroBird 系列）");
                    let note = ui_text("默认跟随 TaroBird 黑白 · 浅暖灰");
                    let note_w = text_width(ui, &note, theme.font(TypeScale::Note));
                    let note_rt = RichText::new(note)
                        .font(theme.font(TypeScale::Note))
                        .color(theme.ink_tertiary);
                    if text_width(ui, &title, theme.font_bold(TypeScale::Section)) + note_w + 24.0 <= iw {
                        title_row(ui, theme, None, &title, vec2(note_w, 18.0), |ui| {
                            ui.label(note_rt);
                        });
                    } else {
                        ui.label(
                            RichText::new(title)
                                .font(theme.font_bold(TypeScale::Section))
                                .color(theme.ink),
                        );
                        ui.add(egui::Label::new(note_rt).wrap());
                    }

                    let cols = if iw < 640.0 || (theme.large_text && iw < 760.0) { 2 } else { 4 };
                    let gap = 10.0;
                    let cw = ((iw - gap * (cols - 1) as f32) / cols as f32).max(150.0);
                    let line = |scale| wrapped_height(ui, "Ag", theme.font(scale), f32::INFINITY);
                    let ch = (26.0 + line(TypeScale::Action) + 2.0 + line(TypeScale::Caption)).ceil();
                    for chunk in AppPalette::ALL.chunks(cols) {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for &p in chunk {
                                let (rail, accent) = Theme::swatch_pair(p);
                                let active = state.settings.palette == p;
                                let (ptitle, sub) = if p == AppPalette::MonoWarmGray {
                                    (ui_text("浅暖灰"), ui_text("默认"))
                                } else {
                                    (p.title(), p.subtitle())
                                };
                                let resp = choice_card(ui, theme, vec2(cw, ch), active, ("theme_palette", p.as_str()), |ui| {
                                    centered_row(ui, cw - 26.0, ch - 26.0, |ui| {
                                        ui.spacing_mut().item_spacing.x = 10.0;
                                        let (sr, _) = ui.allocate_exact_size(vec2(30.0, 28.0), Sense::hover());
                                        ui.painter().rect_filled(sr, CornerRadius::same(7), rail);
                                        ui.painter().rect_stroke(
                                            sr,
                                            CornerRadius::same(7),
                                            Stroke::new(1.0_f32, theme.border),
                                            StrokeKind::Inside,
                                        );
                                        ui.painter().circle_filled(sr.center(), 6.0, accent);
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 2.0;
                                            ui.label(RichText::new(ptitle).font(theme.font_bold(TypeScale::Action)).color(theme.ink));
                                            ui.label(RichText::new(sub).font(theme.font(TypeScale::Caption)).color(theme.ink_tertiary));
                                        });
                                        if active {
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| radio_mark(ui, theme, true));
                                        }
                                    });
                                });
                                if resp.clicked() && !active {
                                    state.settings.palette = p;
                                    state.persist_settings();
                                }
                            }
                        });
                    }
                });

                // 2. Reading size + Appearance mode (2 equal columns)
                let half = ((w - 14.0) * 0.5).max(260.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    ui.allocate_ui_with_layout(vec2(half, 128.0), Layout::top_down(Align::LEFT), |ui| {
                        ui.set_width(half);
                        ui.set_max_width(half);
                        matched_card(ui, theme, 18, ("theme_mid", 0), false, |ui, _| {
                            let iw = ui.available_width();
                            ui.spacing_mut().item_spacing.y = 10.0;
                            ui.label(
                                RichText::new(ui_text("界面字号"))
                                    .font(theme.font_bold(TypeScale::Section))
                                    .color(theme.ink),
                            );
                            let gap = 10.0;
                            let cw = ((iw - gap) * 0.5).max(110.0);
                            let opts = [
                                (false, ui_text("标准"), ui_text("默认紧凑排版")),
                                (true, ui_text("大字"), ui_text("整体放大 2 pt，更易阅读")),
                            ];
                            let tw = cw - 26.0;
                            let th = wrapped_height(ui, "Ag", theme.font_bold(TypeScale::Body), f32::INFINITY).max(18.0);
                            let nh = opts
                                .iter()
                                .map(|(_, _, s)| wrapped_height(ui, s, theme.font(TypeScale::Note), tw))
                                .fold(0.0_f32, f32::max);
                            let ch = (26.0 + th + 4.0 + nh).ceil();
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for (is_large, label, desc) in opts {
                                    let active = state.settings.prefers_large_text == is_large;
                                    let resp = choice_card(ui, theme, vec2(cw, ch), active, ("theme_size", is_large), |ui| {
                                        centered_row(ui, tw, th, |ui| {
                                            ui.label(RichText::new(label).font(theme.font_bold(TypeScale::Body)).color(theme.ink));
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| radio_mark(ui, theme, active));
                                        });
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(desc)
                                                    .font(theme.font(TypeScale::Note))
                                                    .color(theme.ink_secondary),
                                            )
                                            .wrap(),
                                        );
                                    });
                                    if resp.clicked() && !active {
                                        state.settings.prefers_large_text = is_large;
                                        state.persist_settings();
                                    }
                                }
                            });
                        });
                    });

                    ui.allocate_ui_with_layout(vec2(half, 128.0), Layout::top_down(Align::LEFT), |ui| {
                        ui.set_width(half);
                        ui.set_max_width(half);
                        matched_card(ui, theme, 18, ("theme_mid", 1), false, |ui, _| {
                            let iw = ui.available_width();
                            ui.spacing_mut().item_spacing.y = 10.0;
                            ui.label(
                                RichText::new(ui_text("深浅外观"))
                                    .font(theme.font_bold(TypeScale::Section))
                                    .color(theme.ink),
                            );
                            let mut mode = state.settings.appearance_mode;
                            let items = [
                                (AppearanceMode::System, AppearanceMode::System.title()),
                                (AppearanceMode::Light, AppearanceMode::Light.title()),
                                (AppearanceMode::Dark, AppearanceMode::Dark.title()),
                            ];
                            if segmented_control(ui, theme, &mut mode, &items, iw, 38.0) {
                                state.settings.appearance_mode = mode;
                                state.persist_settings();
                            }
                            ui.add(
                                egui::Label::new(
                                    RichText::new(ui_text("选择「跟随系统」时会随系统浅深色自动切换"))
                                        .font(theme.font(TypeScale::Note))
                                        .color(theme.ink_tertiary),
                                )
                                .wrap(),
                            );
                        });
                    });
                });

                // 3. Static floating HUD style preview
                section_card(ui, theme, 18, |ui| {
                    let iw = ui.available_width();
                    ui.spacing_mut().item_spacing.y = 12.0;
                    let title = ui_text("浮窗样式预览");
                    let note = ui_text("预览会随上方设置变化");
                    let note_w = text_width(ui, &note, theme.font(TypeScale::Note));
                    let note_rt = RichText::new(note)
                        .font(theme.font(TypeScale::Note))
                        .color(theme.ink_tertiary);
                    if text_width(ui, &title, theme.font_bold(TypeScale::Section)) + note_w + 24.0 <= iw {
                        title_row(ui, theme, None, &title, vec2(note_w, 18.0), |ui| {
                            ui.label(note_rt);
                        });
                    } else {
                        ui.label(
                            RichText::new(title)
                                .font(theme.font_bold(TypeScale::Section))
                                .color(theme.ink),
                        );
                        ui.add(egui::Label::new(note_rt).wrap());
                    }

                    Frame::new()
                        .fill(with_alpha(theme.sidebar, 0.65))
                        .stroke(Stroke::new(1.0_f32, theme.border))
                        .corner_radius(CornerRadius::same(14))
                        .inner_margin(Margin::symmetric(16, 22))
                        .show(ui, |ui| {
                            let avail = ui.available_width();
                            ui.set_width(avail);
                            ui.style_mut().interaction.selectable_labels = false;
                            let mut dummy = Vec::new();

                            ui.vertical_centered(|ui| {
                                ui.spacing_mut().item_spacing.y = 8.0;
                                ui.label(
                                    RichText::new(ui_text("候选浮窗"))
                                        .font(theme.font(TypeScale::Caption))
                                        .color(theme.ink_tertiary),
                                );
                            });
                            let hud_w = theme.hud_width();
                            let pad_left = ((avail - hud_w) * 0.5).max(0.0);
                            ui.horizontal(|ui| {
                                if pad_left > 0.0 {
                                    ui.add_space(pad_left);
                                }
                                render_candidate_hud(
                                    ui,
                                    theme,
                                    state.logo_texture.as_ref(),
                                    &preview_session,
                                    None,
                                    None,
                                    false,
                                    false,
                                    "theme_preview_cand",
                                    &mut dummy,
                                );
                            });

                            ui.add_space(16.0);
                            ui.vertical_centered(|ui| {
                                ui.spacing_mut().item_spacing.y = 8.0;
                                ui.label(
                                    RichText::new(ui_text("录音胶囊"))
                                        .font(theme.font(TypeScale::Caption))
                                        .color(theme.ink_tertiary),
                                );
                                ui.horizontal(|ui| {
                                    let rec_w = if theme.large_text { 468.0 } else { 420.0 };
                                    let rec_pad = ((avail - rec_w) * 0.5).max(0.0);
                                    if rec_pad > 0.0 {
                                        ui.add_space(rec_pad);
                                    }
                                    render_recording_capsule(
                                        ui,
                                        theme,
                                        state.logo_texture.as_ref(),
                                        &ui_text("微信"),
                                        SceneMode::Chat,
                                        EngineLocation::Local,
                                        None,
                                        3.4,
                                        &SAMPLE_LEVELS,
                                        false,
                                        false,
                                        &mut dummy,
                                    );
                                });
                            });
                        });
                });
            });
        });
}
