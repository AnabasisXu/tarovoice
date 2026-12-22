use egui::{pos2, vec2, Align, CornerRadius, CursorIcon, Frame, Id, Layout, Margin, Rect, RichText, Sense, Stroke, Ui};
use qingyu_core::{ui_text, ui_text_fmt, LearnedCorrection, LearnedState, LexiconDoubt};

use crate::icons::{draw_icon, paint_icon, Icon};
use crate::state::AppState;
use crate::theme::{Theme, TypeScale};
use crate::widgets::{
    compact_switch, elided_galley, elided_line, hairline_divider, section_card, set_button_row_height, styled_button, ButtonStyle,
};

const PAD_X: f32 = 16.0;
const WORD_W: f32 = 150.0;

/// Automatic learning on the lexicon page: two switches, what was learned lately, and what only the owner can decide.
pub fn render(ui: &mut Ui, theme: &Theme, state: &mut AppState) {
    let recent: Vec<_> =
        state.learned.iter().filter(|i| i.state == LearnedState::Learned).take(6).cloned().collect();
    let doubts: Vec<_> = state.doubts.iter().take(3).cloned().collect();
    section_card(ui, theme, 0, |ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
        switches(ui, theme, state);
        if !recent.is_empty() {
            hairline_divider(ui, theme.border);
            if let Some(item) = row(ui, |ui| learned_row(ui, theme, &recent)) {
                state.undo_learned(item);
            }
        }
        for doubt in &doubts {
            hairline_divider(ui, theme.border);
            if let Some(accept) = row(ui, |ui| doubt_row(ui, theme, doubt)) {
                state.resolve_doubt(doubt, accept);
            }
        }
    });
}

fn row<R>(ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new().inner_margin(Margin::symmetric(PAD_X as i8, 8)).show(ui, contents).inner
}

fn switches(ui: &mut Ui, theme: &Theme, state: &mut AppState) {
    let top = ui.cursor().top();
    let width = ui.available_width();
    let left = ui.max_rect().left();
    let mut changed = false;
    ui.columns(2, |halves| {
        let mut half = |i: usize, id, title, note, on: &mut bool| {
            Frame::new().inner_margin(Margin::symmetric(PAD_X as i8, 12)).show(&mut halves[i], |ui| {
                changed |= option(ui, theme, id, &ui_text(title), &ui_text(note), on);
            });
        };
        half(0, "learn_from_edits", "我改过的词自动记住",
             "上屏后留意约一分钟，只在本机处理。密码框和隐私应用不读。", &mut state.settings.learn_from_edits);
        half(1, "fix_sound_alikes", "读音很像的词直接改对",
             "对照词库里的词。常见的词不动，每处都能撤销。", &mut state.settings.fix_sound_alikes);
    });
    let x = (left + width * 0.5).round();
    ui.painter().line_segment(
        [pos2(x, top + 12.0), pos2(x, ui.min_rect().bottom() - 12.0)],
        Stroke::new(1.0_f32, theme.border),
    );
    if changed {
        if !state.settings.learn_from_edits {
            state.forget_edits();
        }
        state.persist_settings();
    }
}

/// The switch stays level with the title, so that both halves line up whatever the length of their notes.
fn option(ui: &mut Ui, theme: &Theme, id: &str, title: &str, note: &str, on: &mut bool) -> bool {
    let text_w = ui.available_width() - 40.0 - 12.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing = vec2(12.0, 3.0);
        ui.allocate_ui_with_layout(vec2(text_w, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(text_w);
            for (text, font, color) in [
                (title, theme.font_bold(TypeScale::Body), theme.ink),
                (note, theme.font(TypeScale::Caption), theme.ink_tertiary),
            ] {
                ui.add(egui::Label::new(RichText::new(text).font(font).color(color)).wrap());
            }
        });
        compact_switch(ui, theme, id, on).changed()
    })
    .inner
}

fn learned_row<'a>(ui: &mut Ui, theme: &Theme, recent: &'a [LearnedCorrection]) -> Option<&'a LearnedCorrection> {
    let mut undone = None;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.horizontal(|ui| {
            ui.set_height(chip_height(theme));
            elided_line(ui, &ui_text("最近记住"), theme.font(TypeScale::Caption), theme.ink_tertiary, WORD_W);
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for item in recent {
                if learned_chip(ui, theme, item) {
                    undone = Some(item);
                }
            }
        });
    });
    undone
}

fn chip_height(theme: &Theme) -> f32 {
    (theme.size(TypeScale::Action) + 13.0).round()
}

/// Painted in one piece, so that a chip moves to the next line as a whole. Returns `true` when it is taken back.
fn learned_chip(ui: &mut Ui, theme: &Theme, item: &LearnedCorrection) -> bool {
    const ARROW: f32 = 12.0;
    let h = chip_height(theme);
    let from = elided_galley(ui.painter(), &item.from, theme.font(TypeScale::Action), theme.ink_secondary, WORD_W);
    let to = elided_galley(ui.painter(), &item.to, theme.font_bold(TypeScale::Action), theme.ink, WORD_W);
    let w = 11.0 + from.size().x + 5.0 + ARROW + 5.0 + to.size().x + 2.0 + h;
    let (rect, _) = ui.allocate_exact_size(vec2(w.ceil(), h), Sense::hover());
    let close = Rect::from_min_max(pos2(rect.right() - h, rect.top()), rect.max);
    let resp = ui
        .interact(close, Id::new(("undo_learned", item.id)), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(ui_text("撤销，以后也不再学"));
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same((h * 0.5) as u8), theme.accent_soft);
        let y = rect.center().y;
        let mut x = rect.left() + 11.0;
        let from_w = from.size().x;
        p.galley(pos2(x, y - from.size().y * 0.5), from, theme.ink_secondary);
        x += from_w + 5.0;
        let arrow = Rect::from_center_size(pos2(x + ARROW * 0.5, y), vec2(ARROW, ARROW));
        paint_icon(p, arrow, Icon::ArrowRight, theme.ink_tertiary);
        x += ARROW + 5.0;
        p.galley(pos2(x, y - to.size().y * 0.5), to, theme.ink);
        let color = if resp.hovered() { theme.ink } else { theme.ink_tertiary };
        paint_icon(p, Rect::from_center_size(close.center(), vec2(11.0, 11.0)), Icon::X, color);
    }
    resp.clicked()
}

fn doubt_row(ui: &mut Ui, theme: &Theme, doubt: &LexiconDoubt) -> Option<bool> {
    let mut answer = None;
    let (question, yes, no) = if doubt.odd_rule {
        ("这条规则像是学错了", "删掉", "保留")
    } else {
        ("是不是听错了？", "是，以后都改", "不用改")
    };
    ui.push_id((&doubt.from, &doubt.to, doubt.odd_rule), |ui| {
        set_button_row_height(ui, theme, TypeScale::Action, 28.0);
        ui.horizontal(|ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.x = 8.0;
            draw_icon(ui, Icon::HelpCircle, 15.0, theme.warning);
            elided_line(ui, &ui_text(question), theme.font(TypeScale::Action), theme.ink_secondary, 260.0);
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                elided_line(ui, &doubt.from, theme.font(TypeScale::Action), theme.ink_secondary, WORD_W);
                draw_icon(ui, Icon::ArrowRight, 12.0, theme.ink_tertiary);
                elided_line(ui, &doubt.to, theme.font_bold(TypeScale::Action), theme.ink, WORD_W);
            });
            if doubt.count > 1 && !doubt.odd_rule {
                let times = ui_text_fmt("出现 {0} 次", &[&doubt.count.to_string()]);
                elided_line(ui, &times, theme.font(TypeScale::Caption), theme.ink_tertiary, WORD_W);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (text, accept) in [(no, false), (yes, true)] {
                    let mut st = if accept { ButtonStyle::accent_soft(theme) } else { ButtonStyle::ghost(theme) };
                    st.border = egui::Color32::TRANSPARENT;
                    st.radius = 255;
                    st.min_height = 28.0;
                    if styled_button(ui, theme, &ui_text(text), None, None, st, true).clicked() {
                        answer = Some(accept);
                    }
                }
            });
        });
    });
    answer
}
