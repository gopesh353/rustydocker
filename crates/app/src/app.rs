//! eframe application shell: tab strip, resource list, main pane, status bar,
//! toasts, bulk/custom menus, config editor, confirm modal and help overlay.
//!
//! The event pump and the `PanelView` contract are frozen; this module owns the
//! chrome around them.

use std::sync::Arc;
use std::time::{Duration, Instant};

use docker_core::{Event, Panel, PruneKind, Request, ServiceHandle, StatsPoint};
use eframe::egui::{self, Key, Modifiers, RichText};
use ui_kit::theme;
use ui_kit::widgets::keycap;

use crate::Args;
use crate::config::{Config, EditorOutcome};
use crate::keys;
use crate::state::{AppState, InspectView, LayersView, ScreenMode, Toast};
use crate::views::Views;

pub struct RustyDocker {
    state: AppState,
    views: Views,
    service: ServiceHandle,
    last_refresh: Instant,
    frames: u32,
    screenshot_done: bool,
    started: Instant,
}

impl RustyDocker {
    pub fn new(cc: &eframe::CreationContext<'_>, args: Args) -> Self {
        let ctx = cc.egui_ctx.clone();
        let wake: docker_core::Wake = Arc::new(move || ctx.request_repaint());

        let mut config = match args.config.as_deref() {
            Some(path) => Config::load_from(Some(path)),
            None => Config::load_or_default(),
        };
        if let Some(ms) = args.refresh_ms {
            config.refresh_ms = ms.max(250);
        }
        let show_stopped = config.show_stopped;

        let service = docker_core::spawn(args.socket.clone(), wake);
        service.send(Request::Refresh(Panel::Containers));

        let mut state = AppState::new(config);
        state.show_stopped = show_stopped;

        // Debug hooks so screenshots can pick a panel/overlay deterministically.
        match std::env::var("RUSTYDOCKER_PANEL").as_deref() {
            Ok("projects") => state.active = Panel::Projects,
            Ok("containers") => state.active = Panel::Containers,
            Ok("images") => state.active = Panel::Images,
            Ok("volumes") => state.active = Panel::Volumes,
            Ok("networks") => state.active = Panel::Networks,
            _ => {}
        }
        if state.active != Panel::Containers {
            service.send(Request::Refresh(state.active));
        }
        if let Ok(filter) = std::env::var("RUSTYDOCKER_FILTER") {
            state.filter = filter;
        }
        match std::env::var("RUSTYDOCKER_OPEN").as_deref() {
            Ok("bulk") => state.bulk_menu = true,
            Ok("help") => state.show_help = true,
            Ok("config") => state.show_config = true,
            Ok("custom") => state.custom_menu = true,
            _ => {}
        }

        Self {
            state,
            views: Views::default(),
            service,
            last_refresh: Instant::now(),
            frames: 0,
            screenshot_done: false,
            started: Instant::now(),
        }
    }

    fn drain_events(&mut self) {
        while let Some(event) = self.service.try_recv() {
            self.apply_event(event);
        }
    }

    fn apply_event(&mut self, event: Event) {
        match event {
            Event::Connected { engine } => {
                self.state.engine = Some(engine);
                self.state.error = None;
            }
            Event::Disconnected { reason } => {
                self.state.error = Some(reason.clone());
                self.state.push_toast(Toast::error(reason));
            }
            Event::Containers(items) => {
                self.state.containers = items;
                self.state.error = None;
            }
            Event::Images(items) => self.state.images = items,
            Event::Volumes(items) => self.state.volumes = items,
            Event::Networks(items) => self.state.networks = items,
            Event::Projects(items) => self.state.projects = items,
            Event::Logs {
                container,
                lines,
                replace,
            } => {
                if replace || self.state.logs.container() != Some(container.as_str()) {
                    self.state.logs.select(&container, true);
                }
                self.state.logs.push_batch(lines);
            }
            Event::Stats { container, stats } => {
                if self.state.stats_container.as_deref() == Some(container.as_str())
                    || self.state.stats_container.is_none()
                {
                    self.state.stats = Some(stats);
                    self.state.stats_history.push_back(StatsPoint {
                        cpu_percent: stats.cpu_percent,
                        mem_bytes: stats.mem_used,
                    });
                    while self.state.stats_history.len() > 120 {
                        self.state.stats_history.pop_front();
                    }
                }
            }
            Event::Inspect { target, json } => {
                self.state.inspect = Some(InspectView {
                    title: format!("{} {}", target.kind(), target.id()),
                    json,
                });
            }
            Event::Layers { image, layers } => {
                self.state.layers = Some(LayersView { image, layers });
            }
            Event::ActionDone { message } => {
                self.state.busy = false;
                self.state.push_toast(Toast::ok(message));
                self.service.send(Request::Refresh(self.state.active));
                self.last_refresh = Instant::now();
            }
            Event::ActionFailed { message } => {
                self.state.busy = false;
                self.state.push_toast(Toast::error(message));
            }
            Event::Busy(busy) => self.state.busy = busy,
        }
    }

    /// Global keymap. Text fields win: while one has focus only `esc` (release
    /// focus) and normal typing are handled.
    fn shortcuts(&mut self, ctx: &egui::Context, out: &mut Vec<Request>) {
        if let Some(focused) = ctx.memory(|memory| memory.focused()) {
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                ctx.memory_mut(|memory| memory.surrender_focus(focused));
            }
            return;
        }

        let pressed = |key| ctx.input(|i| i.key_pressed(key));

        for key in [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5] {
            if pressed(key)
                && let Some(panel) = keys::panel_for_key(key)
            {
                self.state.active = panel;
                self.state.filter.clear();
                out.push(Request::Refresh(panel));
            }
        }

        let shift = ctx.input(|i| i.modifiers.shift);
        if ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::Tab)) {
            self.state.active = keys::prev_panel(self.state.active);
            self.state.filter.clear();
            out.push(Request::Refresh(self.state.active));
        } else if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab)) {
            self.state.active = keys::next_panel(self.state.active);
            self.state.filter.clear();
            out.push(Request::Refresh(self.state.active));
        }

        if pressed(Key::CloseBracket) {
            self.state.active = keys::next_panel(self.state.active);
            self.state.filter.clear();
            out.push(Request::Refresh(self.state.active));
        }
        if pressed(Key::OpenBracket) {
            self.state.active = keys::prev_panel(self.state.active);
            self.state.filter.clear();
            out.push(Request::Refresh(self.state.active));
        }

        if pressed(Key::Questionmark) {
            self.state.show_help = !self.state.show_help;
        }
        if pressed(Key::B) {
            self.state.bulk_menu = !self.state.bulk_menu;
            self.state.custom_menu = false;
        }
        if pressed(Key::C) {
            self.state.custom_menu = !self.state.custom_menu;
            self.state.bulk_menu = false;
        }
        if pressed(Key::F2) {
            self.state.show_config = !self.state.show_config;
        }
        if pressed(Key::Slash) {
            self.state.focus_filter = true;
        }

        let plus = pressed(Key::Plus) || (shift && pressed(Key::Equals));
        let minus = pressed(Key::Minus);
        if plus {
            self.state.screen_mode = self.state.screen_mode.next();
        }
        if minus {
            self.state.screen_mode = self.state.screen_mode.prev();
        }

        if pressed(Key::Escape) {
            let overlay_open = self.state.show_help
                || self.state.show_config
                || self.state.bulk_menu
                || self.state.custom_menu;
            if overlay_open {
                self.state.show_help = false;
                self.state.show_config = false;
                self.state.bulk_menu = false;
                self.state.custom_menu = false;
            } else if !self.state.filter.is_empty() {
                self.state.filter.clear();
            } else {
                self.views.clear_selection(self.state.active);
            }
        }

        if pressed(Key::Q) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn tab_strip(&mut self, ui: &mut egui::Ui, out: &mut Vec<Request>) {
        egui::Panel::top("tab-strip").show(ui, |ui| {
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    RichText::new("⬡ RustyDocker")
                        .color(theme::ACCENT)
                        .strong()
                        .size(14.0),
                );
                ui.add_space(12.0);
                for panel in Panel::ALL {
                    let selected = self.state.active == panel;
                    let icon = match panel {
                        Panel::Projects => "📦",
                        Panel::Containers => "▶",
                        Panel::Images => "💿",
                        Panel::Volumes => "💾",
                        Panel::Networks => "🔗",
                    };
                    let label = format!("{icon}  {}", panel.title());
                    let response = ui.selectable_label(selected, RichText::new(&label).size(13.0));
                    if response.clicked() {
                        self.state.active = panel;
                        self.state.filter.clear();
                        out.push(Request::Refresh(panel));
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(8.0);
                    // Status indicator
                    let (text, color) = if self.state.error.is_some() {
                        ("⬤ Error", theme::RED)
                    } else if self.state.busy {
                        ("◐ Working", theme::YELLOW)
                    } else if self.state.engine.is_some() {
                        ("⬤ Connected", theme::GREEN)
                    } else {
                        ("◐ Connecting", theme::YELLOW)
                    };
                    ui.label(RichText::new(text).color(color).size(12.0));
                    if let Some(engine) = &self.state.engine {
                        ui.label(
                            RichText::new(format!("Docker {engine}"))
                                .size(12.0)
                                .color(theme::MUTED),
                        );
                    }
                });
            });
            ui.add_space(2.0);
        });
    }

    fn toast_stack(&mut self, ui: &mut egui::Ui) {
        if self.state.toasts.is_empty() {
            return;
        }
        egui::Panel::bottom("toast-stack").show(ui, |ui| {
            for toast in self.state.toasts.iter().rev().take(3) {
                let (mark, color) = if toast.error {
                    ("✕", theme::RED)
                } else {
                    ("✓", theme::GREEN)
                };
                ui.horizontal(|ui| {
                    ui.label(RichText::new(mark).small().color(color));
                    ui.label(RichText::new(&toast.text).small().color(color));
                });
            }
        });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        let active = self.state.active;
        egui::Panel::bottom("status-bar").show(ui, |ui| {
            ui.horizontal(|ui| {
                // Reserve room for the fixed right-hand chips so a long panel
                // hint can never bleed into them.
                let budget = ((ui.available_width() - 360.0) / 6.6).max(10.0) as usize;
                ui.label(
                    RichText::new(crate::views::truncate(self.views.hint(active), budget))
                        .small()
                        .color(theme::MUTED),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(8.0);
                    if ui.small_button("? help").clicked() {
                        self.state.show_help = !self.state.show_help;
                    }
                    ui.separator();
                    if ui.small_button("config").clicked() {
                        self.state.show_config = !self.state.show_config;
                    }
                    ui.separator();
                    ui.label(
                        RichText::new(self.state.screen_mode.label())
                            .small()
                            .color(theme::ACCENT),
                    );
                    ui.separator();
                    if ui.small_button("bulk").clicked() {
                        self.state.bulk_menu = !self.state.bulk_menu;
                        self.state.custom_menu = false;
                    }
                    ui.separator();
                    if ui.small_button("cmds").clicked() {
                        self.state.custom_menu = !self.state.custom_menu;
                        self.state.bulk_menu = false;
                    }
                });
            });
        });
    }

    fn confirm_modal(&mut self, ctx: &egui::Context, out: &mut Vec<Request>) {
        let Some(confirm) = self.state.confirm.take() else {
            return;
        };
        let mut answer: Option<bool> = None;

        let response = egui::Modal::new(egui::Id::unique("confirm-modal")).show(ctx, |ui| {
            ui.set_min_width(380.0);
            ui.heading(&confirm.title);
            ui.add_space(6.0);
            ui.label(RichText::new(&confirm.body).color(theme::TEXT));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui
                    .add(egui::Button::new(
                        RichText::new(&confirm.confirm_label).color(theme::RED),
                    ))
                    .clicked()
                {
                    answer = Some(true);
                }
                if ui.button("cancel").clicked() {
                    answer = Some(false);
                }
                ui.label(RichText::new("y / esc").small().color(theme::MUTED));
            });
        });

        if ctx.input(|i| i.key_pressed(Key::Y)) {
            answer = Some(true);
        }
        if response.should_close() || ctx.input(|i| i.key_pressed(Key::Escape)) {
            answer = Some(false);
        }

        match answer {
            Some(true) => out.push(confirm.request),
            Some(false) => {}
            None => self.state.confirm = Some(confirm),
        }
    }

    fn help_window(&mut self, ctx: &egui::Context) {
        if !self.state.show_help {
            return;
        }
        let mut open = true;
        egui::Window::new("keybindings")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(460.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(520.0)
                    .show(ui, |ui| {
                        for (group, bindings) in keys::help_groups(self.state.active) {
                            ui.label(
                                RichText::new(group.to_ascii_uppercase())
                                    .small()
                                    .color(theme::ACCENT),
                            );
                            ui.add_space(4.0);
                            for binding in bindings {
                                ui.horizontal(|ui| {
                                    ui.allocate_ui_with_layout(
                                        egui::vec2(132.0, 20.0),
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            keycap(ui, binding.keys);
                                        },
                                    );
                                    ui.label(
                                        RichText::new(binding.label).small().color(theme::MUTED),
                                    );
                                });
                            }
                            ui.add_space(10.0);
                        }
                    });
            });
        self.state.show_help = open;
    }

    fn bulk_window(&mut self, ctx: &egui::Context) {
        if !self.state.bulk_menu {
            return;
        }
        let mut open = true;
        let mut chosen: Option<PruneKind> = None;
        let mut refresh = false;

        egui::Window::new("bulk commands")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(380.0)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("destructive actions ask for confirmation")
                        .small()
                        .color(theme::MUTED),
                );
                ui.add_space(6.0);
                for (label, kind) in [
                    ("prune stopped containers", PruneKind::Containers),
                    ("prune dangling images", PruneKind::Images),
                    ("prune unused volumes", PruneKind::Volumes),
                    ("prune unused networks", PruneKind::Networks),
                    ("prune everything unused", PruneKind::All),
                ] {
                    if ui.button(label).clicked() {
                        chosen = Some(kind);
                    }
                }
                ui.separator();
                if ui.button("refresh the current panel").clicked() {
                    refresh = true;
                }
            });

        if let Some(kind) = chosen {
            let body = match kind {
                PruneKind::Containers => "Remove every stopped container?",
                PruneKind::Images => "Remove every dangling image?",
                PruneKind::Volumes => "Remove every unused volume?",
                PruneKind::Networks => "Remove every unused network?",
                PruneKind::All => {
                    "Prune stopped containers, dangling images, unused volumes and unused networks?"
                }
            };
            self.state.confirm = Some(crate::state::Confirm {
                title: format!("Prune {}", prune_name(kind)),
                body: body.to_owned(),
                confirm_label: "prune".to_owned(),
                request: Request::Prune(kind),
            });
            self.state.bulk_menu = false;
        }
        if refresh {
            self.service.send(Request::Refresh(self.state.active));
            self.last_refresh = Instant::now();
            self.state.bulk_menu = false;
        }
        self.state.bulk_menu = open;
    }

    fn custom_window(&mut self, ctx: &egui::Context, out: &mut Vec<Request>) {
        if !self.state.custom_menu {
            return;
        }
        let panel_key = match self.state.active {
            Panel::Containers => "containers",
            Panel::Images => "images",
            Panel::Volumes => "volumes",
            Panel::Networks => "networks",
            Panel::Projects => "projects",
        };
        let commands: Vec<(String, String)> = self
            .state
            .config
            .commands_for_panel(panel_key)
            .filter(|command| command.validate().is_ok())
            .map(|command| (command.name.clone(), command.command.clone()))
            .collect();
        let container = self.views.selected_container_id();
        let mut run: Option<String> = None;
        let mut open = true;
        let mut open_config = false;

        egui::Window::new("custom commands")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(420.0)
            .show(ctx, |ui| {
                if commands.is_empty() {
                    ui.label(
                        RichText::new("no commands for this panel")
                            .small()
                            .color(theme::MUTED),
                    );
                    ui.label(
                        RichText::new("add them in the config editor (F2)")
                            .small()
                            .color(theme::MUTED),
                    );
                    if ui.button("open config").clicked() {
                        open_config = true;
                    }
                    return;
                }
                for (name, command) in &commands {
                    if ui
                        .button(name)
                        .on_hover_text(format!("docker exec … sh -lc {command}"))
                        .clicked()
                    {
                        run = Some(command.clone());
                    }
                }
                if container.is_none() {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("select a container to run these")
                            .small()
                            .color(theme::YELLOW),
                    );
                }
            });

        if let Some(command) = run {
            match container {
                Some(container) => out.push(Request::RunCustom { container, command }),
                None => self
                    .state
                    .push_toast(Toast::error("select a container first")),
            }
            self.state.custom_menu = false;
        }
        if open_config {
            self.state.show_config = true;
            self.state.custom_menu = false;
        }
        self.state.custom_menu = open;
    }

    fn config_window(&mut self, ctx: &egui::Context) {
        if !self.state.show_config {
            return;
        }
        let mut open = true;
        let mut outcome = EditorOutcome::default();
        let state = &mut self.state;

        egui::Window::new("config")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(660.0)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(Config::path().display().to_string())
                        .small()
                        .color(theme::MUTED),
                );
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height(480.0)
                    .show(ui, |ui| {
                        outcome = Config::editor_ui_outcome(ui, &mut state.config);
                    });
            });

        if let Some(error) = &outcome.save_error {
            state.push_toast(Toast::error(error.clone()));
        }
        if outcome.saved {
            state.push_toast(Toast::ok("config saved"));
        }
        if outcome.reloaded {
            state.show_stopped = state.config.show_stopped;
            match &outcome.reload_warning {
                Some(warning) => state.push_toast(Toast::error(warning.clone())),
                None => state.push_toast(Toast::ok("config reloaded")),
            }
        }
        if outcome.changed {
            state.show_stopped = state.config.show_stopped;
        }
        state.show_config = open;
    }

    /// Deterministic screenshots for QA: set `RUSTYDOCKER_SCREENSHOT=<path.png>`
    /// and the app waits for live data (`RUSTYDOCKER_SHOT_WAIT_MS`, default 0),
    /// renders a few frames, saves the framebuffer and exits.
    fn screenshot_tick(&mut self, ctx: &egui::Context) {
        if self.screenshot_done {
            return;
        }
        let Some(path) = std::env::var_os("RUSTYDOCKER_SCREENSHOT") else {
            return;
        };
        let wait = std::env::var("RUSTYDOCKER_SHOT_WAIT_MS")
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(600);
        if self.started.elapsed() < Duration::from_millis(wait) {
            ctx.request_repaint_after(Duration::from_millis(50));
            return;
        }
        self.frames += 1;
        if self.frames < 4 {
            ctx.request_repaint();
            return;
        }
        self.screenshot_done = true;
        ctx.request_screenshot(move |image| {
            let width = image.width() as u32;
            let height = image.height() as u32;
            match image::save_buffer(
                &path,
                image.as_raw(),
                width,
                height,
                image::ColorType::Rgba8,
            ) {
                Ok(()) => {
                    println!(
                        "screenshot saved to {}",
                        std::path::Path::new(&path).display()
                    );
                    std::process::exit(0);
                }
                Err(err) => {
                    eprintln!("screenshot failed: {err}");
                    std::process::exit(1);
                }
            }
        });
    }

    fn tick(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(|i| i.focused);
        let interval = if focused {
            self.state.config.refresh_ms.max(500)
        } else {
            10_000
        };

        if self.last_refresh.elapsed() >= Duration::from_millis(interval) {
            self.service.send(Request::Refresh(self.state.active));
            self.last_refresh = Instant::now();
        }

        self.state.expire_toasts();
        ctx.request_repaint_after(Duration::from_millis(interval));
    }
}

fn prune_name(kind: PruneKind) -> &'static str {
    match kind {
        PruneKind::Containers => "containers",
        PruneKind::Images => "images",
        PruneKind::Volumes => "volumes",
        PruneKind::Networks => "networks",
        PruneKind::All => "everything unused",
    }
}

impl eframe::App for RustyDocker {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.drain_events();

        let ctx = ui.ctx().clone();
        let mut out: Vec<Request> = Vec::new();
        self.shortcuts(&ctx, &mut out);

        let active = self.state.active;

        self.tab_strip(ui, &mut out);
        self.status_bar(ui);
        self.toast_stack(ui);

        {
            let Self { state, views, .. } = self;

            match state.screen_mode {
                ScreenMode::Full => {}
                ScreenMode::Half => {
                    egui::Panel::left("resource-list")
                        .resizable(false)
                        .exact_size(240.0)
                        .show(ui, |ui| {
                            views.active_mut(active).draw_list(ui, state, &mut out);
                        });
                }
                ScreenMode::Normal => {
                    egui::Panel::left("resource-list")
                        .resizable(true)
                        .default_size(340.0)
                        .size_range(200.0..=560.0)
                        .show(ui, |ui| {
                            views.active_mut(active).draw_list(ui, state, &mut out);
                        });
                }
            }

            egui::CentralPanel::default().show(ui, |ui| {
                views.active_mut(active).draw_main(ui, state, &mut out);
            });

            views.active_mut(active).handle_keys(ui, state, &mut out);
        }

        self.confirm_modal(&ctx, &mut out);
        self.help_window(&ctx);
        self.bulk_window(&ctx);
        self.custom_window(&ctx, &mut out);
        self.config_window(&ctx);

        for request in out {
            self.service.send(request);
        }

        self.tick(&ctx);
        self.screenshot_tick(&ctx);
    }
}
