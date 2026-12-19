use egui::{Frame, Margin, RichText, ScrollArea, Ui};
use qingyu_core::{ui_text, ChineseFormatter, EditKind, PunctuationStyle, SceneMode};

use crate::state::AppState;
use crate::theme::{Theme, TypeScale};
use crate::widgets::{
    hairline_divider, page_title_bar, sample_box, section_card, setting_segments, setting_switch,
    PAGE_MARGIN,
};

const SAMPLE_RAW: &str = "嗯，那个，我们先把Windows上的原型跑通,不对,是先测一下延迟!第一，响应够快。第二，支持中文排版。";

#[derive(Clone, Copy, PartialEq)]
enum RepairMode {
    Off,
    Suggest,
    Auto,
}

pub fn title_bar(ui: &mut Ui, theme: &Theme, _state: &mut AppState) {
    page_title_bar(ui, theme, &ui_text("场景与排版"), |_| {});
}

pub fn render(ui: &mut Ui, theme: &Theme, state: &mut AppState) {
    ScrollArea::vertical()
        .id_salt("modes_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            Frame::new().inner_margin(Margin { top: 8, ..PAGE_MARGIN }).show(ui, |ui| {
                let w = ui.available_width().max(560.0);
                ui.set_width(w);
                ui.set_max_width(w);
                ui.spacing_mut().item_spacing.y = 10.0;

                group(ui, theme, "场景", "本机整理和 AI 润色都会参考");
                scene_card(ui, theme, state);

                group(ui, theme, "排版", "本机整理和 AI 润色都生效");
                typography_card(ui, theme, state);

                group(ui, theme, "口语整理", "只管本机整理，交给 AI 润色的句子由 AI 处理");
                spoken_card(ui, theme, state);
            });
        });
}

fn group(ui: &mut Ui, theme: &Theme, title: &str, note: &str) {
    ui.add_space(2.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.add_space(2.0);
        ui.label(RichText::new(ui_text(title)).font(theme.font_bold(TypeScale::Section)).color(theme.ink));
        ui.label(RichText::new(ui_text(note)).font(theme.font(TypeScale::Caption)).color(theme.ink_tertiary));
    });
}

fn scene_card(ui: &mut Ui, theme: &Theme, state: &mut AppState) {
    section_card(ui, theme, 16, |ui| {
        ui.spacing_mut().item_spacing.y = 12.0;
        let scene = state.settings.default_scene;
        let note = match scene {
            SceneMode::Auto => ui_text("按当前应用自动选，比如微信用聊天，VS Code 用代码"),
            SceneMode::Coding => ui_text("保留英文术语和代码格式，不自动触发 AI 润色"),
            _ => scene.subtitle(),
        };
        let scenes = SceneMode::ALL.map(|m| (m, m.short_title()));
        if let Some(next) = setting_segments(ui, theme, &ui_text("使用场景"), &note, scene, &scenes, 62.0) {
            state.settings.default_scene = next;
            state.persist_settings();
        }

        // Runs the real offline formatter, so every switch below shows its effect here.
        let sample_scene = if scene == SceneMode::Auto { SceneMode::General } else { scene };
        let output = ChineseFormatter::format(SAMPLE_RAW, sample_scene, &state.settings, &state.entries, None);
        let pending_repair = output.edits.iter().any(|e| e.kind == EditKind::SelfCorrection && !e.applied);
        let mut rows = vec![
            (ui_text("原话"), SAMPLE_RAW.to_string(), false),
            (ui_text("本机整理"), output.primary_text, true),
        ];
        if pending_repair {
            rows.push((ui_text("提示"), ui_text("检测到一处改口，可在浮窗的「建议」里确认"), false));
        }
        sample_box(ui, theme, &rows);
    });
}

fn typography_card(ui: &mut Ui, theme: &Theme, state: &mut AppState) {
    section_card(ui, theme, 16, |ui| {
        ui.spacing_mut().item_spacing.y = 12.0;
        let style = state.settings.punctuation_style;
        let styles = PunctuationStyle::ALL.map(|s| (s, s.title()));
        let mut changed = false;
        if let Some(next) = setting_segments(ui, theme, &ui_text("标点风格"), &style.summary(), style, &styles, 76.0) {
            state.settings.punctuation_style = next;
            changed = true;
        }
        if style != PunctuationStyle::Standard {
            hairline_divider(ui, theme.border);
            changed |= setting_switch(
                ui,
                theme,
                "punct_chat",
                &ui_text("只在聊天时用这种标点"),
                &ui_text("文档、邮件和代码保持标准标点"),
                &mut state.settings.punctuation_chat_only,
            );
        }
        hairline_divider(ui, theme.border);
        changed |= setting_switch(
            ui,
            theme,
            "cjk_sp",
            &ui_text("中英文之间加空格"),
            &ui_text("在 Mac 上用 Swift 开发"),
            &mut state.settings.auto_space_cjk,
        );
        hairline_divider(ui, theme.border);
        changed |= setting_switch(
            ui,
            theme,
            "norm_p",
            &ui_text("统一成中文标点"),
            &ui_text("中文旁边的 , ? ! 转成全角，网址和数字不变"),
            &mut state.settings.normalize_punctuation,
        );
        if changed {
            state.persist_settings();
        }
    });
}

fn spoken_card(ui: &mut Ui, theme: &Theme, state: &mut AppState) {
    section_card(ui, theme, 16, |ui| {
        ui.spacing_mut().item_spacing.y = 12.0;
        let mut changed = setting_switch(
            ui,
            theme,
            "rm_fill",
            &ui_text("去掉口水词"),
            &ui_text("去掉「嗯、啊、那个」，保留「那个文件」这类正常用语"),
            &mut state.settings.remove_fillers,
        );

        hairline_divider(ui, theme.border);
        let auto_apply = state.settings.auto_apply_high_risk_edits;
        let repair = match (state.settings.apply_self_correction, auto_apply) {
            (false, _) => RepairMode::Off,
            (true, false) => RepairMode::Suggest,
            (true, true) => RepairMode::Auto,
        };
        let note = ui_text(match repair {
            RepairMode::Suggest => "听到「不对，是……」时给出建议，由你确认",
            RepairMode::Auto => "直接删掉改口前的话，词库里的高风险别名也会自动替换",
            // Settings saved by older versions can still combine these two.
            RepairMode::Off if auto_apply => "不检测改口，词库里的高风险别名仍会自动替换",
            RepairMode::Off => "不检测「不对，是……」这类改口",
        });
        let modes = [
            (RepairMode::Off, ui_text("关")),
            (RepairMode::Suggest, ui_text("只提示")),
            (RepairMode::Auto, ui_text("自动改")),
        ];
        if let Some(next) = setting_segments(ui, theme, &ui_text("中途改口"), &note, repair, &modes, 62.0) {
            state.settings.apply_self_correction = next != RepairMode::Off;
            state.settings.auto_apply_high_risk_edits = next == RepairMode::Auto;
            changed = true;
        }

        hairline_divider(ui, theme.border);
        changed |= setting_switch(
            ui,
            theme,
            "bullet",
            &ui_text("自动分点"),
            &ui_text("说「第一、第二」或「首先、其次」时排成列表"),
            &mut state.settings.auto_bulleted_list,
        );
        if changed {
            state.persist_settings();
        }
    });
}
