//! eframe application shell: tab strip, resource list, main pane, status bar,
//! confirm modal and help overlay.
//!
//! OWNER: worker W2 (shell). The event pump and layout skeleton are frozen.

use std::sync::Arc;
use std::time::{Duration, Instant};

use docker_core::{Event, Panel, Request, ServiceHandle, StatsPoint};
use eframe::egui::{self, Key, RichText};
use ui_kit::theme;

use crate::Args;
use crate::config::Config;
use crate::keys;
use crate::state::{AppState, InspectView, Toast};
use crate::views::Views;

const HELP: &[(&str, &str)] = &[
    (
        "1..5",
        "focus projects / containers / images / volumes / networks",
    ),
    ("[ / ]", "previous / next panel"),
    ("j / k", "move selection"),
    ("enter", "focus main panel"),
    ("/", "filter the list"),
    ("m", "view logs"),
    ("s", "start or stop"),
    ("r", "restart"),
    ("p", "pause / unpause"),
    ("d", "remove (with confirmation)"),
    ("E", "exec shell (external terminal)"),
    ("b", "bulk commands"),
    ("w", "open first HTTP port in browser"),
    ("+ / _", "screen mode"),
    ("?", "toggle this help"),
];

pub struct RustyDocker {
    state: AppState,
    views: Views,
    service: ServiceHandle,
    last_refresh: Instant,
    frames: u32,
    screenshot_done: bool,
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

        Self {
            state,
            views: Views::default(),
            service,
            last_refresh: Instant::now(),
            frames: 0,
            screenshot_done: false,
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
                self.state.toast = Some(Toast::error(reason));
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
                self.state.layers = Some(crate::state::LayersView { image, layers });
            }
            Event::ActionDone { message } => {
                self.state.busy = false;
                self.state.toast = Some(Toast::ok(message));
                self.service.send(Request::Refresh(self.state.active));
                self.last_refresh = Instant::now();
            }
            Event::ActionFailed { message } => {
                self.state.busy = false;
                self.state.toast = Some(Toast::error(message));
            }
            Event::Busy(busy) => self.state.busy = busy,
        }
    }

    fn global_keys(&mut self, ui: &egui::Ui, out: &mut Vec<Request>) {
        if ui.ctx().memory(|memory| memory.focused().is_some()) {
            return;
        }

        for key in [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5] {
            if ui.input(|i| i.key_pressed(key))
                && let Some(panel) = keys::panel_for_key(key)
            {
                self.state.active = panel;
                self.state.filter.clear();
                out.push(Request::Refresh(panel));
            }
        }

        if ui.input(|i| i.key_pressed(Key::CloseBracket)) {
            self.state.active = keys::next_panel(self.state.active);
            self.state.filter.clear();
            out.push(Request::Refresh(self.state.active));
        }
        if ui.input(|i| i.key_pressed(Key::OpenBracket)) {
            self.state.active = keys::prev_panel(self.state.active);
            self.state.filter.clear();
            out.push(Request::Refresh(self.state.active));
        }
        if ui.input(|i| i.key_pressed(Key::Questionmark)) {
            self.state.show_help = !self.state.show_help;
        }
        if ui.input(|i| i.modifiers.shift && i.key_pressed(Key::B)) {
            self.state.show_help = !self.state.show_help;
        }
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
                if ui.button(&confirm.confirm_label).clicked() {
                    answer = Some(true);
                }
                if ui.button("cancel").clicked() {
                    answer = Some(false);
                }
            });
        });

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
        let mut open = self.state.show_help;
        egui::Window::new("keybindings")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                for (keys, description) in HELP {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(*keys).color(theme::ACCENT));
                        ui.label(RichText::new(*description).small().color(theme::MUTED));
                    });
                }
            });
        self.state.show_help = open;
    }

    /// Deterministic screenshots for QA: set `RUSTYDOCKER_SCREENSHOT=<path.png>`
    /// and the app renders ~12 frames (long enough for the first daemon event),
    /// saves the framebuffer and exits.
    fn screenshot_tick(&mut self, ctx: &egui::Context) {
        if self.screenshot_done {
            return;
        }
        let Some(path) = std::env::var_os("RUSTYDOCKER_SCREENSHOT") else {
            return;
        };
        self.frames += 1;
        if self.frames < 12 {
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

        let toast_expired = self
            .state
            .toast
            .as_ref()
            .is_some_and(|toast| toast.at.elapsed() > Duration::from_secs(4));
        if toast_expired {
            self.state.toast = None;
        }

        ctx.request_repaint_after(Duration::from_millis(interval));
    }
}

impl eframe::App for RustyDocker {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.drain_events();

        let mut out: Vec<Request> = Vec::new();
        self.global_keys(ui, &mut out);

        let active = self.state.active;

        egui::Panel::top("tab-strip").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("rustydocker").color(theme::ACCENT).strong());
                ui.separator();
                for panel in Panel::ALL {
                    let selected = self.state.active == panel;
                    let label = format!("{} {}", panel.shortcut(), panel.title());
                    if ui.selectable_label(selected, label).clicked() {
                        self.state.active = panel;
                        self.state.filter.clear();
                        out.push(Request::Refresh(panel));
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (text, color) = if self.state.error.is_some() {
                        ("daemon error", theme::RED)
                    } else if self.state.busy {
                        ("working", theme::YELLOW)
                    } else if self.state.engine.is_some() {
                        ("connected", theme::GREEN)
                    } else {
                        ("connecting", theme::YELLOW)
                    };
                    ui.label(RichText::new(text).color(color).small());
                    if let Some(engine) = &self.state.engine {
                        ui.label(
                            RichText::new(format!("docker {engine}"))
                                .small()
                                .color(theme::MUTED),
                        );
                    }
                });
            });
        });

        egui::Panel::bottom("status-bar").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(self.views.hint(active))
                        .small()
                        .color(theme::MUTED),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(toast) = &self.state.toast {
                        ui.label(RichText::new(&toast.text).small().color(if toast.error {
                            theme::RED
                        } else {
                            theme::GREEN
                        }));
                    }
                    ui.label(RichText::new("? help").small().color(theme::MUTED));
                });
            });
        });

        let Self { state, views, .. } = self;

        egui::Panel::left("resource-list")
            .resizable(true)
            .default_size(340.0)
            .size_range(260.0..=560.0)
            .show(ui, |ui| {
                views.active_mut(active).draw_list(ui, state, &mut out);
            });

        egui::CentralPanel::default().show(ui, |ui| {
            views.active_mut(active).draw_main(ui, state, &mut out);
        });

        views.active_mut(active).handle_keys(ui, state, &mut out);

        let ctx = ui.ctx().clone();
        self.confirm_modal(&ctx, &mut out);
        self.help_window(&ctx);

        for request in out {
            self.service.send(request);
        }

        self.tick(&ctx);
        self.screenshot_tick(&ctx);
    }
}
