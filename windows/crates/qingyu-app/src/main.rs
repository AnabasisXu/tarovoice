#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod fonts;
mod hud;
mod icons;
mod local_setup;
mod onboarding;
mod quick_panel;
mod state;
mod theme;
mod views;
mod widgets;

use std::path::PathBuf;

use egui::{vec2, Color32, CornerRadius, Frame, Key, Margin, ViewportBuilder, ViewportCommand, ViewportId, WindowLevel};
use qingyu_core::{AppPalette, CommitStyle, InterfaceLanguage, LocalASRInstallation};
use qingyu_platform::{
    apply_hud_window_style, current_monitor_work_area, disable_dwm_blur_behind,
    enable_per_pixel_transparency, find_own_window_by_title, focus_existing_window_by_title,
    install_main_window_subclass, request_hide_main_window, request_show_main_window,
    set_window_position_no_activate, take_show_main_requested, window_handle_from_raw,
    LocalServiceController, NativeWindowId, SingleInstanceGuard,
};
use raw_window_handle::HasWindowHandle;

use crate::fonts::{install_fonts, load_app_icon_texture, load_window_icon, LOCAL_WORKER_PY};
use crate::hud::{compute_hud_rect, render_hud_mode};
use crate::quick_panel::{render_floating_launcher, render_quick_panel, QuickPanelAction};
use crate::state::{AppState, LauncherState, PreviewConfig, PreviewRunner, APP_VERSION};
use crate::views::main_window::render_main_window;
use crate::views::sandbox::apply_hud_actions;
use crate::views::showcase::{render_hud_showcase, render_panels_showcase};

struct CliArgs {
    render_previews: Option<PathBuf>,
    dark: bool,
    language: Option<InterfaceLanguage>,
    palette: Option<AppPalette>,
    local_agent: bool,
    version: bool,
}

fn parse_args() -> CliArgs {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out = CliArgs {
        render_previews: None,
        dark: false,
        language: None,
        palette: None,
        local_agent: false,
        version: false,
    };
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--render-previews" => {
                if let Some(dir) = args.get(i + 1) {
                    out.render_previews = Some(PathBuf::from(dir));
                    i += 1;
                }
            }
            "--dark" => out.dark = true,
            "--language" => {
                if let Some(code) = args.get(i + 1) {
                    out.language = Some(InterfaceLanguage::from_code(code));
                    i += 1;
                }
            }
            "--palette" => {
                if let Some(name) = args.get(i + 1) {
                    out.palette = Some(match name.to_ascii_lowercase().as_str() {
                        "orange" | "whiteorange" | "white-orange" => AppPalette::WhiteOrange,
                        "violet" | "whiteviolet" | "white-violet" => AppPalette::WhiteViolet,
                        "blue" | "whiteblue" | "white-blue" => AppPalette::WhiteBlue,
                        _ => AppPalette::MonoWarmGray,
                    });
                    i += 1;
                }
            }
            "--local-agent" => out.local_agent = true,
            "--version" | "-V" => out.version = true,
            _ => {}
        }
        i += 1;
    }
    out
}

fn run_local_agent_cli() -> i32 {
    let install = LocalASRInstallation::discover();
    let (Some(python), Some(model)) = (install.python, install.model) else {
        eprintln!("QingYu local ASR environment or model not found.");
        return 1;
    };
    let script = match LocalServiceController::ensure_worker_script_extracted(LOCAL_WORKER_PY) {
        Ok(p) => p,
        Err(err) => {
            eprintln!("Failed to extract local worker script: {err}");
            return 1;
        }
    };
    match LocalServiceController::start(&python, &model, &script) {
        Ok(pid) => {
            println!("QingYu local ASR started (pid {pid}).");
            0
        }
        Err(err) => {
            eprintln!("Failed to start local ASR service: {err}");
            1
        }
    }
}

fn main() {
    let cli = parse_args();
    if cli.version {
        println!("QingYu {APP_VERSION}");
        return;
    }
    if cli.local_agent {
        std::process::exit(run_local_agent_cli());
    }

    let _instance_guard = if cli.render_previews.is_none() {
        match SingleInstanceGuard::acquire(r"Local\QingYuIME.SingleInstance") {
            Some(guard) => Some(guard),
            None => {
                let _ = focus_existing_window_by_title("清语输入法");
                return;
            }
        }
    } else {
        if let Some(ref dir) = cli.render_previews {
            let _ = std::fs::create_dir_all(dir);
        }
        None
    };

    let preview_cfg = cli.render_previews.as_ref().map(|_| PreviewConfig {
        dark: cli.dark,
        language: cli.language.unwrap_or(InterfaceLanguage::ZhHans),
        palette: cli.palette.unwrap_or(AppPalette::MonoWarmGray),
    });

    let mut initial_size = vec2(1180.0, 780.0);
    if cli.render_previews.is_some() {
        initial_size = PreviewRunner::desired_size("sandbox");
    }

    let mut viewport = ViewportBuilder::default()
        .with_title("清语输入法 — TaroBird Voice")
        .with_inner_size(initial_size)
        .with_min_inner_size(vec2(1040.0, 640.0));
    // eframe 0.31 configures surface transparency globally from the root viewport's `transparent`
    // flag. Enable it on Windows so secondary HUD/tray viewports get RGBA8 per-pixel transparency;
    // the decorated main window immediately disables DWM blur-behind and fills opaque panels.
    if cfg!(windows) && cli.render_previews.is_none() {
        viewport = viewport.with_transparent(true);
    }
    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    #[cfg(windows)]
    let renderer = eframe::Renderer::Glow;
    #[cfg(not(windows))]
    let renderer = eframe::Renderer::Wgpu;

    let options = eframe::NativeOptions {
        viewport,
        renderer,
        ..Default::default()
    };

    let render_previews = cli.render_previews.clone();
    let dark_flag = cli.dark;
    let lang_override = cli.language;
    let palette_override = cli.palette;

    let run_res = eframe::run_native(
        "清语输入法 — TaroBird Voice",
        options,
        Box::new(move |cc| {
            let logo = load_app_icon_texture(&cc.egui_ctx);
            let mut state = AppState::new(render_previews, preview_cfg, dark_flag);
            if preview_cfg.is_none() {
                if let Some(lang) = lang_override {
                    state.select_language(lang);
                }
                if let Some(pal) = palette_override {
                    state.settings.palette = pal;
                    state.persist_settings();
                }
            } else {
                state.prepare_preview_screen("sandbox");
            }
            let init_lang = state.ui_preferences.interface_language.resolved();
            install_fonts(&cc.egui_ctx, init_lang);
            state.attach_context(&cc.egui_ctx, logo);
            state.theme().apply_to_egui_context(&cc.egui_ctx);
            Ok(Box::new(QingYuEframeApp {
                state,
                last_theme_key: None,
                last_font_lang: Some(init_lang),
                main_hwnd: None,
                main_initialized: false,
                main_was_cloaked: false,
                hud_hwnd_styled: false,
                tray_hwnd_styled: false,
                tray_was_focused: false,
                tray_opened_at: None,
            }))
        }),
    );

    if let Err(err) = run_res {
        eprintln!("eframe exited with error: {err}");
    }
}

struct QingYuEframeApp {
    state: AppState,
    last_theme_key: Option<(AppPalette, bool, bool)>,
    last_font_lang: Option<InterfaceLanguage>,
    main_hwnd: Option<NativeWindowId>,
    main_initialized: bool,
    main_was_cloaked: bool,
    hud_hwnd_styled: bool,
    tray_hwnd_styled: bool,
    tray_was_focused: bool,
    tray_opened_at: Option<std::time::Instant>,
}

impl eframe::App for QingYuEframeApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // Under eframe's Glow backend on Windows, `render_immediate_viewport` always clears
        // secondary viewports (HUD/tray) to `[0, 0, 0, 0]`, while `clear_color` only applies
        // to the decorated root window — keep it opaque to avoid resize flash.
        if cfg!(not(windows)) && (self.state.desktop_hud_should_show() || self.state.tray_popover_open) {
            [0.0, 0.0, 0.0, 0.0]
        } else {
            self.state.theme().canvas.to_normalized_gamma_f32()
        }
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if !self.main_initialized {
            if let Ok(wh) = frame.window_handle() {
                if let Some(hwnd) = window_handle_from_raw(wh.as_raw()) {
                    self.main_hwnd = Some(hwnd);
                    self.state.set_main_hwnd(hwnd);
                    install_main_window_subclass(hwnd);
                    if self.state.preview.is_none() {
                        disable_dwm_blur_behind(hwnd);
                    }
                    self.main_initialized = true;
                }
            }
        }

        if take_show_main_requested() {
            self.state.main_window_visible = true;
            self.main_was_cloaked = false;
        }

        self.state.tick(ctx);

        // Reload fonts on demand when interface language changes (saves startup RAM on Windows).
        let cur_lang = self.state.ui_preferences.interface_language.resolved();
        if self.last_font_lang != Some(cur_lang) {
            install_fonts(ctx, cur_lang);
            self.last_font_lang = Some(cur_lang);
        }

        // Apply theme visuals when palette / dark / large_text changes
        let key = (
            self.state.settings.palette,
            self.state.is_dark(),
            self.state.settings.prefers_large_text,
        );
        if self.last_theme_key != Some(key) {
            self.state.theme().apply_to_egui_context(ctx);
            self.last_theme_key = Some(key);
        }

        // Intercept close-to-tray on normal desktop sessions.
        // On Windows we cloak with `DWMWA_CLOAK` instead of `Visible(false)` so `WS_VISIBLE` stays 1
        // and `winit`'s `RedrawWindow(RDW_INTERNALPAINT)` still wakes `update()` for tray & hotkeys.
        let close_requested = ctx.input(|i| i.viewport().close_requested());
        if close_requested
            && !self.state.is_quitting
            && self.state.system_tray.is_some()
            && self.state.preview.is_none()
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.state.main_window_visible = false;
            if let Some(hwnd) = self.main_hwnd {
                request_hide_main_window(hwnd);
                self.main_was_cloaked = true;
            } else {
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            }
        }

        // Uncloak if tray / quick panel requested showing the main window.
        if self.state.main_window_visible && self.main_was_cloaked {
            if let Some(hwnd) = self.main_hwnd {
                request_show_main_window(hwnd);
            }
            self.main_was_cloaked = false;
        }

        let theme = self.state.theme();

        // Render main window or showcase frame
        if let Some(screen) = self.state.preview.as_ref().map(|p| p.active_screen) {
            match screen {
                "hud_showcase" => render_hud_showcase(ctx, &theme, &self.state),
                "panels_showcase" => render_panels_showcase(ctx, &theme, &self.state),
                _ => render_main_window(ctx, &theme, &mut self.state),
            }
            self.step_preview_runner(ctx);
            return;
        }

        // Sync visibility if another instance reactivated our window externally.
        if !self.state.main_window_visible && !self.main_was_cloaked && ctx.input(|i| i.viewport().focused == Some(true)) {
            self.state.main_window_visible = true;
        }
        if self.state.main_window_visible {
            render_main_window(ctx, &theme, &mut self.state);
        }

        // Secondary immediate viewport: desktop HUD / floating launcher
        self.render_hud_viewport(ctx, &theme);

        // Secondary immediate viewport: system tray popover
        self.render_tray_viewport(ctx, &theme);
    }

    #[cfg(windows)]
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.state.shutdown();
    }

    #[cfg(not(windows))]
    fn on_exit(&mut self) {
        self.state.shutdown();
    }
}

impl QingYuEframeApp {
    fn render_hud_viewport(&mut self, ctx: &egui::Context, theme: &crate::theme::Theme) {
        if !self.state.desktop_hud_should_show() {
            self.state.hud_last_editable = None;
            self.hud_hwnd_styled = false;
            return;
        }

        let show_live_hud = self.state.is_floating_panel_visible && !self.state.hud_mode.is_hidden();
        let editable = if show_live_hud {
            self.state.hud_mode.is_editable()
        } else {
            self.state.launcher == LauncherState::Expanded
        };

        let est_size = self.state.hud_last_size.max(vec2(170.0, 68.0));
        let mon = self.state.active_monitor();
        let target_rect = compute_hud_rect(
            est_size,
            mon.work_area,
            self.state.hud_position.as_ref(),
        );

        let vp_id = ViewportId::from_hash_of("qingyu_hud");
        let builder = ViewportBuilder::default()
            .with_title("QingYuHUD")
            .with_decorations(false)
            .with_transparent(true)
            .with_taskbar(false)
            .with_resizable(false)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_active(editable)
            .with_inner_size(est_size)
            .with_position(egui::pos2(target_rect.x as f32, target_rect.y as f32));

        let mut hud_actions = Vec::new();
        let mut panel_actions = Vec::new();
        let mut measured_size = est_size;

        ctx.show_viewport_immediate(vp_id, builder, |vctx, _class| {
            theme.apply_to_egui_context(vctx);
            if vctx.input(|i| i.key_pressed(Key::Escape)) {
                if show_live_hud {
                    hud_actions.push(crate::hud::HudAction::Cancel);
                } else if self.state.launcher == LauncherState::Expanded {
                    panel_actions.push(QuickPanelAction::SetLauncher(LauncherState::Compact));
                }
            }
            egui::CentralPanel::default()
                .frame(Frame::new().fill(Color32::TRANSPARENT).inner_margin(Margin::same(14)))
                .show(vctx, |ui| {
                    let resp = ui
                        .vertical(|ui| {
                            if show_live_hud {
                                let bars = self.state.recorder.meter_bars();
                                let elapsed = self.state.recorder.elapsed_secs();
                                let warning = self.state.candidate_warning.as_ref().map(|(s, _)| s.as_str());
                                hud_actions.extend(render_hud_mode(
                                    ui,
                                    theme,
                                    self.state.logo_texture.as_ref(),
                                    &self.state.hud_mode,
                                    &bars,
                                    elapsed,
                                    warning,
                                    true,
                                    true,
                                ));
                            } else if self.state.launcher == LauncherState::Expanded {
                                panel_actions.extend(render_quick_panel(ui, theme, &self.state, true, true, "desk_panel"));
                            } else {
                                panel_actions.extend(render_floating_launcher(ui, theme, &self.state, true));
                            }
                        })
                        .response;
                    measured_size = resp.rect.size() + vec2(28.0, 28.0);
                });
        });

        let size_changed = (measured_size - self.state.hud_last_size).length() > 3.0;
        let editable_changed = self.state.hud_last_editable != Some(editable) || !self.hud_hwnd_styled;
        if (size_changed || editable_changed) && !self.state.is_dragging_hud {
            self.state.hud_last_size = measured_size;
            let next_rect = compute_hud_rect(
                measured_size,
                mon.work_area,
                self.state.hud_position.as_ref(),
            );
            ctx.send_viewport_cmd_to(vp_id, ViewportCommand::InnerSize(measured_size));
            ctx.send_viewport_cmd_to(
                vp_id,
                ViewportCommand::OuterPosition(egui::pos2(next_rect.x as f32, next_rect.y as f32)),
            );
            if let Some(hwnd) = find_own_window_by_title("QingYuHUD") {
                if editable_changed {
                    apply_hud_window_style(hwnd, editable);
                    self.hud_hwnd_styled = true;
                    self.state.hud_last_editable = Some(editable);
                }
                let s = mon.scale_factor.max(1.0) as f64;
                set_window_position_no_activate(
                    hwnd,
                    (next_rect.x * s).round() as i32,
                    (next_rect.y * s).round() as i32,
                    (measured_size.x as f64 * s).round() as i32,
                    (measured_size.y as f64 * s).round() as i32,
                    true,
                );
            } else if cfg!(not(windows)) {
                self.hud_hwnd_styled = true;
                self.state.hud_last_editable = Some(editable);
            }
        }

        apply_hud_actions(&mut self.state, hud_actions, Some(ctx));
        self.apply_quick_panel_actions(ctx, panel_actions);
    }

    fn render_tray_viewport(&mut self, ctx: &egui::Context, theme: &crate::theme::Theme) {
        if !self.state.tray_popover_open {
            self.tray_hwnd_styled = false;
            self.tray_was_focused = false;
            self.tray_opened_at = None;
            return;
        }
        let opened_at = *self.tray_opened_at.get_or_insert_with(std::time::Instant::now);
        let panel_w = theme.quick_panel_width();
        let has_hist = !self.state.history.is_empty();
        let panel_h = if has_hist { 520.0 } else { 360.0 };
        let mon = current_monitor_work_area();
        let scale = mon.scale_factor.max(1.0) as f64;
        let (ax_phys, ay_phys) = self.state.tray_anchor;
        let ax = ax_phys as f64 / scale;
        let ay = ay_phys as f64 / scale;
        let x = (ax - panel_w as f64 * 0.5)
            .clamp(mon.work_area.x + 8.0, (mon.work_area.right() - panel_w as f64 - 24.0).max(mon.work_area.x));
        let y = if ay > 0.0 && ay > mon.work_area.y + mon.work_area.height * 0.5 {
            (ay - panel_h as f64 - 16.0).max(mon.work_area.y + 8.0)
        } else {
            (mon.work_area.bottom() - panel_h as f64 - 16.0).max(mon.work_area.y + 8.0)
        };

        let vp_id = ViewportId::from_hash_of("qingyu_tray");
        let builder = ViewportBuilder::default()
            .with_title("QingYuTray")
            .with_decorations(false)
            .with_transparent(true)
            .with_taskbar(false)
            .with_resizable(false)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_inner_size(vec2(panel_w + 16.0, panel_h + 16.0))
            .with_position(egui::pos2(x as f32, y as f32));

        let mut panel_actions = Vec::new();
        let mut close_tray = false;
        let mut tray_focused: Option<bool> = None;

        ctx.show_viewport_immediate(vp_id, builder, |vctx, _class| {
            theme.apply_to_egui_context(vctx);
            vctx.input(|i| {
                tray_focused = i.viewport().focused;
                if i.key_pressed(Key::Escape) || i.viewport().close_requested() {
                    close_tray = true;
                }
            });
            egui::CentralPanel::default()
                .frame(
                    Frame::new()
                        .fill(Color32::TRANSPARENT)
                        .corner_radius(CornerRadius::same(20))
                        .inner_margin(Margin::same(8)),
                )
                .show(vctx, |ui| {
                    panel_actions = render_quick_panel(ui, theme, &self.state, false, true, "tray_panel");
                });
        });

        if !self.tray_hwnd_styled {
            if let Some(hwnd) = find_own_window_by_title("QingYuTray") {
                enable_per_pixel_transparency(hwnd);
                self.tray_hwnd_styled = true;
            } else if cfg!(not(windows)) {
                self.tray_hwnd_styled = true;
            }
        }

        if tray_focused == Some(true) {
            self.tray_was_focused = true;
        } else if self.tray_was_focused
            && tray_focused == Some(false)
            && opened_at.elapsed().as_millis() > 250
        {
            close_tray = true;
        }
        if close_tray {
            self.state.tray_popover_open = false;
        }
        self.apply_quick_panel_actions(ctx, panel_actions);
    }

    fn apply_quick_panel_actions(&mut self, ctx: &egui::Context, actions: Vec<QuickPanelAction>) {
        for act in actions {
            match act {
                QuickPanelAction::ToggleRecording => {
                    self.state.tray_popover_open = false;
                    self.state.toggle_recording(false);
                }
                QuickPanelAction::CancelTranscribing => {
                    self.state.dismiss_hud();
                }
                QuickPanelAction::SetLauncher(next) => {
                    self.state.set_launcher(next);
                }
                QuickPanelAction::SetCommitDirect(direct) => {
                    self.state.settings.commit_style = if direct {
                        CommitStyle::DirectWithUndo
                    } else {
                        CommitStyle::CandidateBar
                    };
                    self.state.persist_settings();
                }
                QuickPanelAction::SetLargeText(large) => {
                    self.state.settings.prefers_large_text = large;
                    self.state.persist_settings();
                }
                QuickPanelAction::SelectEngine(mode) => {
                    let open_settings = self.state.select_quick_engine(mode);
                    if open_settings {
                        self.state.selected_tab = crate::state::AppTab::Engines;
                        self.state.tray_popover_open = false;
                        self.state.main_window_visible = true;
                        if cfg!(windows) {
                            if let Some(hwnd) = self.main_hwnd {
                                request_show_main_window(hwnd);
                            }
                            self.main_was_cloaked = false;
                        } else {
                            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                        }
                        ctx.send_viewport_cmd(ViewportCommand::Focus);
                    }
                }
                QuickPanelAction::OpenMain(tab) => {
                    if let Some(t) = tab {
                        self.state.selected_tab = t;
                    }
                    if self.state.launcher == LauncherState::Expanded {
                        self.state.launcher = LauncherState::Compact;
                    }
                    self.state.tray_popover_open = false;
                    self.state.main_window_visible = true;
                    if cfg!(windows) {
                        if let Some(hwnd) = self.main_hwnd {
                            request_show_main_window(hwnd);
                        }
                        self.main_was_cloaked = false;
                    } else {
                        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    }
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                QuickPanelAction::CopyHistory(id, text) => {
                    self.state.copy_history_item(id, &text);
                }
                QuickPanelAction::Quit => {
                    self.state.is_quitting = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }
    }

    fn step_preview_runner(&mut self, ctx: &egui::Context) {
        let events = ctx.input(|i| i.events.clone());
        let mut received_tag: Option<String> = None;

        for ev in events {
            if let egui::Event::Screenshot { user_data, image, .. } = ev {
                let tag = user_data
                    .data
                    .as_ref()
                    .and_then(|d| d.downcast_ref::<String>())
                    .cloned();
                if let (Some(tag), Some(ref pr)) = (tag, self.state.preview.as_ref()) {
                    let out_path = pr.output_dir.join(format!("{tag}.png"));
                    if let Err(err) = image::save_buffer(
                        &out_path,
                        image.as_raw(),
                        image.width() as u32,
                        image.height() as u32,
                        image::ColorType::Rgba8,
                    ) {
                        eprintln!("Failed to save preview {}: {err}", out_path.display());
                    } else {
                        received_tag = Some(tag);
                    }
                }
            }
        }

        let mut next_screen: Option<&'static str> = None;
        let mut finished = false;
        let mut send_shot: Option<&'static str> = None;

        if let Some(ref mut pr) = self.state.preview {
            if received_tag.as_deref() == Some(pr.active_screen) {
                pr.saved_count += 1;
                pr.current_index += 1;
                pr.settle_frames = 0;
                pr.screenshot_sent = false;
                if let Some(&sc) = pr.screens.get(pr.current_index) {
                    pr.active_screen = sc;
                    next_screen = Some(sc);
                } else {
                    finished = true;
                }
            } else if !pr.screenshot_sent {
                pr.settle_frames += 1;
                if pr.settle_frames >= 6 {
                    pr.screenshot_sent = true;
                    send_shot = Some(pr.active_screen);
                }
            }
        }

        if let Some(sc) = next_screen {
            self.state.prepare_preview_screen(sc);
            let sz = PreviewRunner::desired_size(sc);
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(sz));
        }
        if let Some(tag) = send_shot {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::UserData::new(tag.to_string())));
        }
        if finished {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        } else {
            ctx.request_repaint();
        }
    }
}
