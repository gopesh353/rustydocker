//! Root view + service pumping.

use std::path::PathBuf;
use std::time::Duration;

use docker_core::{ContainerAction, Event, LogOptions, Panel, PruneKind, Request, ServiceHandle};
use gpui::Focusable as _;
use gpui::prelude::*;
use gpui::{
    App, Context, Entity, FocusHandle, Subscription, Task, UniformListScrollHandle, Window, px,
};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::{InputEvent, InputState};

use crate::actions;
use crate::config::{self, Config};
use crate::keys;
use crate::service::{self, send};
use crate::state::{AppState, Confirm, DetailTab, InspectView, LayersView, Toast};

pub struct RustyDocker {
    pub state: AppState,
    service: ServiceHandle,
    socket: Option<PathBuf>,
    pub config_path: PathBuf,
    pub project_selection: Option<crate::views::projects::ProjectKey>,
    pub project_ui: crate::views::project_dialogs::ProjectUi,
    service_pump: Task<()>,
    focus: FocusHandle,
    pub filter: Entity<InputState>,
    pub logs_search: Entity<InputState>,
    pub inspect_search: Entity<InputState>,
    /// Focus handle for the proper in-app terminal.
    pub terminal_focus: FocusHandle,
    _filter_sub: Subscription,
    _logs_sub: Subscription,
    _inspect_sub: Subscription,
    /// Per-panel selection index.
    pub selection: [usize; 5],
    container_selection: Option<String>,
    pub containers_loaded: bool,
    pub container_list_error: Option<String>,
    cleanup_pending: Option<PruneKind>,
    pub example_progress: Option<&'static str>,
    pub example_error: Option<String>,
    example_selection: Option<String>,
    /// Container whose logs are currently streamed.
    pub watched: Option<String>,
    pub logs_scroll: UniformListScrollHandle,
    // overlays
    pub show_help: bool,
    pub show_config: bool,
    pub show_bulk: bool,
    pub show_custom: bool,
    pub show_container_actions: bool,
    /// In-app container shell, if open.
    pub terminal: Option<crate::terminal::Terminal>,
    terminal_task: Option<Task<()>>,
    // config draft (simple fields)
    pub cfg: ConfigDraft,
    _tasks: Vec<Task<()>>,
}

pub struct ConfigDraft {
    pub refresh_ms: u64,
    pub show_stopped: bool,
    pub terminal: String,
}

impl RustyDocker {
    pub fn new(args: crate::Args, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let config_path = args.config.clone().unwrap_or_else(Config::path);
        let (cfg, _warning) = Config::load_reporting(Some(&config_path));
        let cfg = {
            let mut cfg = cfg;
            if let Some(ms) = args.refresh_ms {
                cfg.refresh_ms = ms;
            }
            cfg
        };
        let refresh_ms = cfg.refresh_ms;
        let socket = args.socket.clone();

        let (service, wake_rx) = service::connect_split(socket.clone());

        let state = AppState::new(cfg);

        let filter = cx.new(|cx| InputState::new(window, cx).placeholder("Search by name…"));
        let logs_search = cx.new(|cx| InputState::new(window, cx).placeholder("Search logs…"));
        let inspect_search = cx.new(|cx| InputState::new(window, cx).placeholder("Search fields…"));
        let filter_sub = cx.subscribe(&filter, |this, input, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                let previous = this.selected_container_id();
                this.state.filter = input.read(cx).value().to_string();
                this.clamp_selection();
                if this.state.active == Panel::Containers
                    && previous != this.selected_container_id()
                {
                    this.on_selection_changed(cx);
                }
                cx.notify();
            }
        });
        let logs_sub = cx.subscribe(&logs_search, |this, input, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                this.state.logs_search = input.read(cx).value().to_string();
                cx.notify();
            }
        });
        let inspect_sub = cx.subscribe(&inspect_search, |this, input, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                this.state.inspect_search = input.read(cx).value().to_string();
                cx.notify();
            }
        });

        let mut this = Self {
            cfg: ConfigDraft {
                refresh_ms,
                show_stopped: state.config.show_stopped,
                terminal: state.config.terminal.clone().unwrap_or_default(),
            },
            state,
            service,
            socket,
            config_path,
            project_selection: None,
            project_ui: Default::default(),
            service_pump: Self::pump(wake_rx, cx),
            focus: cx.focus_handle(),
            filter,
            logs_search,
            inspect_search,
            terminal_focus: cx.focus_handle(),
            _filter_sub: filter_sub,
            _logs_sub: logs_sub,
            _inspect_sub: inspect_sub,
            selection: [0; 5],
            container_selection: None,
            containers_loaded: false,
            container_list_error: None,
            cleanup_pending: None,
            example_progress: None,
            example_error: None,
            example_selection: None,
            watched: None,
            logs_scroll: UniformListScrollHandle::new(),
            show_help: false,
            show_config: false,
            show_bulk: false,
            show_custom: false,
            show_container_actions: false,
            terminal: None,
            terminal_task: None,
            _tasks: Vec::new(),
        };

        // restore persisted color scheme (env can override for QA screenshots)
        let mode = match std::env::var("RUSTYDOCKER_THEME").as_deref() {
            Ok("light") => ui_kit::theme::Mode::Light,
            Ok("dark") => ui_kit::theme::Mode::Dark,
            _ => this.state.mode,
        };
        this.state.mode = mode;
        ui_kit::theme::apply(cx, mode);

        // screenshot/QA seeds (no-op in normal use)
        if let Ok(panel) = std::env::var("RUSTYDOCKER_PANEL") {
            this.state.active = panel_for_key(&panel);
        }
        if std::env::var_os("RUSTYDOCKER_SELECT").is_some_and(|value| !value.is_empty()) {
            this.selection = [1; 5];
        }
        if std::env::var_os("RUSTYDOCKER_HELP").is_some_and(|value| !value.is_empty()) {
            this.show_help = true;
        }

        // toast expiry + refresh timer
        let expire = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(500))
                    .await;
                if this
                    .update(cx, |this, cx| {
                        this.state.expire_toasts();
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        this._tasks.push(expire);

        let refresh = cx.spawn(async move |this, cx| {
            let mut interval = refresh_ms.max(500);
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(interval))
                    .await;
                if this
                    .update(cx, |this, cx| {
                        interval = this.state.config.refresh_ms.max(500);
                        this.request_all();
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        this._tasks.push(refresh);

        this
    }

    fn pump(wake_rx: async_channel::Receiver<()>, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            while wake_rx.recv().await.is_ok() {
                loop {
                    let result = this.update(cx, |this, cx| {
                        let batch = service::drain(&this.service, 4096);
                        let more = batch.len() == 4096;
                        this.apply_events(batch, cx);
                        more
                    });
                    match result {
                        Ok(true) => {}
                        Ok(false) => break,
                        Err(_) => return,
                    }
                }
            }
        })
    }

    pub fn retry_connection(&mut self, cx: &mut Context<Self>) {
        let (service, wake_rx) = service::connect_split(self.socket.clone());
        self.service = service;
        self.service_pump = Self::pump(wake_rx, cx);
        self.state.error = None;
        self.containers_loaded = false;
        self.container_list_error = None;
        cx.notify();
    }

    fn request_all(&self) {
        if self.state.engine.is_none() {
            return;
        }
        send(&self.service, Request::Refresh(Panel::Projects));
        send(&self.service, Request::Refresh(Panel::Containers));
        send(&self.service, Request::Refresh(Panel::Images));
        send(&self.service, Request::Refresh(Panel::Volumes));
        send(&self.service, Request::Refresh(Panel::Networks));
    }

    fn clamp_selection(&mut self) {
        let panel = self.state.active;
        if matches!(panel, Panel::Containers | Panel::Projects) {
            return;
        }
        let n = self.filtered_len(panel);
        let idx = self.selected_index(panel);
        if idx >= n {
            self.set_selected(panel, n.saturating_sub(1));
        }
    }

    pub fn selected_index(&self, panel: Panel) -> usize {
        if panel == Panel::Projects {
            return crate::views::projects::filtered_projects(self)
                .iter()
                .position(|project| Some(&project.key) == self.project_selection.as_ref())
                .unwrap_or(usize::MAX);
        }
        if panel == Panel::Containers {
            return crate::views::filtered_container_ids(self)
                .iter()
                .position(|id| Some(id) == self.container_selection.as_ref())
                .unwrap_or(usize::MAX);
        }
        self.selection[panel.index()]
    }

    pub fn set_selected(&mut self, panel: Panel, idx: usize) {
        if panel == Panel::Projects {
            self.project_selection = crate::views::projects::filtered_projects(self)
                .get(idx)
                .map(|project| project.key.clone());
            return;
        }
        if panel == Panel::Containers {
            self.select_container(crate::views::filtered_container_ids(self).get(idx).cloned());
            return;
        }
        self.selection[panel.index()] = idx;
    }

    fn select_container(&mut self, id: Option<String>) {
        if self.container_selection != id {
            self.container_selection = id;
            self.clear_container_details();
        }
    }

    fn clear_container_details(&mut self) {
        self.show_container_actions = false;
        self.watched = None;
        self.state.logs.select("", true);
        self.state.stats = None;
        self.state.stats_container = None;
        self.state.stats_history.clear();
        self.state.inspect = None;
        self.terminal_task = None;
        if let Some(mut terminal) = self.terminal.take() {
            terminal.kill();
        }
    }

    pub fn send(&self, req: Request) {
        if self.state.engine.is_some() {
            send(&self.service, req);
        }
    }

    pub fn apply_events(&mut self, events: Vec<Event>, cx: &mut Context<Self>) {
        for ev in events {
            self.apply_event(ev, cx);
        }
        cx.notify();
    }

    fn apply_event(&mut self, event: Event, cx: &mut Context<Self>) {
        if self.state.engine.is_none()
            && !matches!(event, Event::Connected { .. } | Event::Disconnected { .. })
        {
            return;
        }
        match event {
            Event::Connected { engine } => {
                self.state.engine = Some(engine);
                self.state.error = None;
                self.request_all();
            }
            Event::Disconnected { reason } => {
                self.project_ui = Default::default();
                self.state.engine = None;
                self.state.error = Some(reason);
                self.state.busy = false;
                self.state.confirm = None;
                self.show_bulk = false;
                self.show_custom = false;
                self.cleanup_pending = None;
                self.example_progress = None;
                self.clear_container_details();
            }
            Event::Containers(items) => {
                let previous = self.selected_container_id();
                self.state.containers = items;
                self.container_list_error = None;
                if let Some(id) = self.example_selection.as_ref()
                    && self.state.selected_container(id).is_some()
                {
                    self.state.detail_tab = DetailTab::Logs;
                    let id = self.example_selection.take();
                    self.select_container(id);
                } else if let Some(id) = self.container_selection.as_deref() {
                    if self.state.selected_container(id).is_none() {
                        self.select_container(None);
                    }
                } else if !self.containers_loaded {
                    let initial = self.selection[Panel::Containers.index()];
                    self.set_selected(Panel::Containers, initial);
                }
                let first_load = !self.containers_loaded;
                self.containers_loaded = true;
                if first_load || previous != self.selected_container_id() {
                    self.on_selection_changed(cx);
                }
                // Screenshot QA seed: open the in-app terminal once a
                // container is known. No-op in normal use.
                if self.terminal.is_none()
                    && !self.state.containers.is_empty()
                    && std::env::var_os("RUSTYDOCKER_TERMINAL")
                        .is_some_and(|value| !value.is_empty())
                {
                    self.state.active = Panel::Containers;
                    self.open_terminal(cx);
                }
            }
            Event::ContainerListFailed(message) => self.container_list_error = Some(message),
            Event::Images(items) => {
                self.state.images = items;
                self.clamp_panel(Panel::Images);
            }
            Event::Volumes(items) => {
                self.state.volumes = items;
                self.clamp_panel(Panel::Volumes);
            }
            Event::Networks(items) => {
                self.state.networks = items;
                self.clamp_panel(Panel::Networks);
            }
            Event::Projects(items) => {
                self.state.projects = items;
                if self.project_selection.is_none() && self.state.active == Panel::Projects {
                    self.set_selected(Panel::Projects, self.selection[Panel::Projects.index()]);
                }
            }
            Event::ProjectFolderValidated { ticket, result } => {
                self.project_folder_validated(&ticket, result, cx)
            }
            Event::ProjectBuildProgress { id, message } => {
                self.project_build_progress(&id, message)
            }
            Event::ProjectBuildFinished { id, result } => {
                self.project_build_finished(&id, result, cx)
            }
            Event::Logs {
                container,
                lines,
                replace,
            } => {
                if self.watched.as_deref() != Some(container.as_str()) {
                    return;
                }
                if replace || self.state.logs.container() != Some(container.as_str()) {
                    self.state.logs.select(&container, true);
                }
                self.state.logs.push_batch(lines);
                if self.state.logs_follow {
                    self.logs_scroll.scroll_to_bottom();
                }
            }
            Event::Stats { container, stats } => {
                if self.state.stats_container.as_deref() == Some(container.as_str()) {
                    self.state.stats = Some(stats);
                    self.state.stats_history.push_back(docker_core::StatsPoint {
                        cpu_percent: stats.cpu_percent,
                        mem_bytes: stats.mem_used,
                    });
                    while self.state.stats_history.len() > 120 {
                        self.state.stats_history.pop_front();
                    }
                }
            }
            Event::Inspect { target, json } => {
                if crate::views::inspect_target_for_selection(self).as_ref() != Some(&target) {
                    return;
                }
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
                self.send(Request::Refresh(self.state.active));
            }
            Event::ActionFailed { message } => {
                self.state.busy = false;
                self.state.push_toast(Toast::error(message));
            }
            Event::Busy(busy) => self.state.busy = busy,
            Event::CleanupPreview { kind, result } => {
                if self.cleanup_pending.take() == Some(kind) {
                    self.show_cleanup_preview(kind, result);
                }
            }
            Event::ExampleProgress(progress) => self.example_progress = Some(progress),
            Event::ExampleFinished(result) => {
                self.example_progress = None;
                match result {
                    Ok(id) => {
                        self.example_selection = Some(id);
                        self.state.push_toast(Toast::ok("Example started."));
                        self.request_all();
                    }
                    Err(error) => self.example_error = Some(error),
                }
            }
        }
        let _ = cx;
    }

    fn clamp_panel(&mut self, panel: Panel) {
        let n = self.state.panel_len(panel);
        let idx = self.selected_index(panel);
        if idx >= n {
            self.set_selected(panel, n.saturating_sub(1));
        }
    }

    // ---- actions -----------------------------------------------------------

    pub fn focus_panel(&mut self, panel: Panel, cx: &mut Context<Self>, window: &mut Window) {
        let changed = self.state.active != panel;
        self.state.active = panel;
        if changed {
            self.show_container_actions = false;
        }
        // A filter typed in one section should not silently hide items in the
        // next one, especially for someone opening Docker for the first time.
        if changed && !self.state.filter.is_empty() {
            self.state.filter.clear();
            self.filter
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
        self.clamp_selection();
        self.send(Request::Refresh(panel));
        if panel == Panel::Containers {
            // re-arm detail streams for the active tab
            match self.state.detail_tab {
                DetailTab::Logs => {
                    if let Some(id) = self.selected_container_id()
                        && self.watched.as_deref() != Some(id.as_str())
                    {
                        self.watched = Some(id.clone());
                        self.send(Request::WatchLogs {
                            container: id,
                            opts: LogOptions::default(),
                        });
                    }
                }
                DetailTab::Stats => self.watch_stats_selected(),
                DetailTab::Inspect => self.request_inspect_selected(),
                // In-app terminal manages its own child process.
                DetailTab::Terminal => {}
            }
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let panel = self.state.active;
        let n = self.filtered_len(panel);
        if n == 0 {
            return;
        }
        let cur = self.selected_index(panel).min(n - 1) as isize;
        if matches!(panel, Panel::Containers | Panel::Projects)
            && self.selected_index(panel) == usize::MAX
        {
            self.set_selected(panel, if delta < 0 { n - 1 } else { 0 });
            self.on_selection_changed(cx);
            cx.notify();
            return;
        }
        let next = (cur + delta).clamp(0, n as isize - 1);
        self.set_selected(panel, next as usize);
        self.on_selection_changed(cx);
        cx.notify();
    }

    pub fn jump_selection(&mut self, to_bottom: bool, cx: &mut Context<Self>) {
        let panel = self.state.active;
        let n = self.filtered_len(panel);
        self.set_selected(panel, if to_bottom { n.saturating_sub(1) } else { 0 });
        self.on_selection_changed(cx);
        cx.notify();
    }

    pub fn filtered_len(&self, panel: Panel) -> usize {
        crate::views::filtered_len(self, panel)
    }

    pub fn on_selection_changed(&mut self, cx: &mut Context<Self>) {
        // re-arm log streaming when selection moves while on the logs tab
        if self.state.active == Panel::Containers
            && self.state.detail_tab == DetailTab::Logs
            && let Some(id) = self.selected_container_id()
            && self.watched.as_deref() != Some(id.as_str())
        {
            self.watched = Some(id.clone());
            self.send(Request::WatchLogs {
                container: id,
                opts: LogOptions::default(),
            });
        } else if self.state.active == Panel::Containers
            && self.state.detail_tab == DetailTab::Stats
        {
            self.watch_stats_selected();
        } else if self.state.active == Panel::Containers
            && self.state.detail_tab == DetailTab::Inspect
        {
            self.request_inspect_selected();
        }
        let _ = cx;
    }

    pub fn set_tab(&mut self, tab: DetailTab, cx: &mut Context<Self>) {
        self.state.detail_tab = tab;
        if tab == DetailTab::Logs {
            if let Some(id) = self.selected_container_id()
                && self.watched.as_deref() != Some(id.as_str())
            {
                self.watched = Some(id.clone());
                self.send(Request::WatchLogs {
                    container: id,
                    opts: LogOptions::default(),
                });
            }
        } else if tab == DetailTab::Inspect {
            self.request_inspect_selected();
        } else if tab == DetailTab::Stats {
            self.watch_stats_selected();
        }
        cx.notify();
    }

    pub fn selected_container_id(&self) -> Option<String> {
        let id = self.container_selection.as_ref()?;
        let container = self.state.selected_container(id)?;
        crate::views::container_is_visible(self, container).then(|| id.clone())
    }

    fn watch_stats_selected(&mut self) {
        if let Some(id) = self.selected_container_id() {
            self.state.stats_container = Some(id.clone());
            self.send(Request::WatchStats { container: id });
        }
    }

    fn request_inspect_selected(&mut self) {
        let target = crate::views::inspect_target_for_selection(self);
        if let Some(target) = target {
            self.send(Request::Inspect(target));
        }
    }

    // container actions (also used by the visible mouse toolbars)
    pub fn container_action(&mut self, action: ContainerAction, cx: &mut Context<Self>) {
        if let Some(id) = self.selected_container_id() {
            self.state.busy = true;
            self.send(Request::ContainerAction { id, action });
            cx.notify();
        }
    }

    pub fn start_stop_selected(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.selected_container_id() {
            let running = self
                .state
                .selected_container(&id)
                .map(|c| c.state.is_running())
                .unwrap_or(false);
            self.container_action(
                if running {
                    ContainerAction::Stop
                } else {
                    ContainerAction::Start
                },
                cx,
            );
        }
    }

    pub fn restart_selected(&mut self, cx: &mut Context<Self>) {
        self.container_action(ContainerAction::Restart, cx);
    }

    pub fn pause_unpause_selected(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.selected_container_id() {
            let paused = self
                .state
                .selected_container(&id)
                .map(|c| matches!(c.state, docker_core::ContainerState::Paused))
                .unwrap_or(false);
            self.container_action(
                if paused {
                    ContainerAction::Unpause
                } else {
                    ContainerAction::Pause
                },
                cx,
            );
        }
    }

    pub fn cycle_screen_mode(&mut self, cx: &mut Context<Self>) {
        self.state.screen_mode = self.state.screen_mode.next();
        cx.notify();
    }

    pub fn open_browser(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.selected_container_id()
            && let Some(c) = self.state.selected_container(&id)
        {
            match c.first_http_url() {
                Some(url) => {
                    let _ = std::process::Command::new("xdg-open").arg(&url).spawn();
                    self.state.push_toast(Toast::ok(format!("opening {url}")));
                }
                None => self
                    .state
                    .push_toast(Toast::error("no published HTTP port")),
            }
            cx.notify();
        }
    }

    pub fn exec_shell(&mut self, cx: &mut Context<Self>) {
        self.open_terminal(cx);
    }

    /// Open a proper in-app shell for the selected container.
    ///
    /// Spawns `docker exec -it <container> sh` in a pseudo-terminal, emulates
    /// VT100/xterm, and renders inside the app. No external terminal popup.
    pub fn open_terminal(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.selected_container_id() {
            match crate::terminal::Terminal::spawn(
                &docker_core::docker_host(self.socket.as_deref()),
                &id,
                crate::terminal::DEFAULT_ROWS,
                crate::terminal::DEFAULT_COLS,
            ) {
                Ok((term, rx)) => {
                    self.terminal_task = None;
                    if let Some(mut existing) = self.terminal.take() {
                        existing.kill();
                    }
                    self.terminal = Some(term);
                    self.state.detail_tab = DetailTab::Terminal;
                    let task = cx.spawn(async move |this, cx| {
                        while let Ok(bytes) = rx.recv().await {
                            let _ = this.update(cx, |app, cx| {
                                if let Some(t) = app.terminal.as_mut() {
                                    t.advance(&bytes);
                                    cx.notify();
                                }
                            });
                        }
                        let _ = this.update(cx, |app, cx| {
                            if let Some(t) = app.terminal.as_mut() {
                                t.ended = true;
                            }
                            cx.notify();
                        });
                    });
                    self.terminal_task = Some(task);
                }
                Err(e) => self
                    .state
                    .push_toast(Toast::error(format!("cannot open a terminal: {e}"))),
            }
            cx.notify();
        }
    }

    /// Forward a keystroke to the in-app terminal's PTY.
    pub fn terminal_key(&mut self, event: &gpui::KeyDownEvent, cx: &mut Context<Self>) {
        if let Some(term) = self.terminal.as_mut() {
            let m = &event.keystroke.modifiers;
            let key = event.keystroke.key.as_str();
            // paste into the shell (Ctrl+Shift+V or Shift+Insert)
            let paste = (m.control && m.shift && key == "v") || (m.shift && key == "insert");
            if paste {
                if let Some(item) = cx.read_from_clipboard()
                    && let Some(text) = clipboard_text(&item)
                {
                    term.paste(&text);
                }
                cx.stop_propagation();
                cx.notify();
                return;
            }
            let app_cursor = term.app_cursor();
            let bytes = crate::terminal::key_to_bytes(&event.keystroke, app_cursor);
            if !bytes.is_empty() {
                term.write_key(&bytes);
            }
            cx.stop_propagation();
            cx.notify();
        }
    }

    /// Scroll the terminal scrollback. Positive `lines` scrolls up.
    pub fn terminal_scroll(&mut self, lines: i32, cx: &mut Context<Self>) {
        if let Some(term) = self.terminal.as_mut() {
            term.scroll(lines);
            cx.notify();
        }
    }

    pub fn request_delete(&mut self, cx: &mut Context<Self>) {
        if let Some(req) = crate::views::delete_request_for_selection(self) {
            let (title, body) = crate::views::delete_prompt_for_selection(self);
            self.state.confirm = Some(Confirm {
                title,
                body,
                confirm_label: "Remove".into(),
                request: req,
            });
            cx.notify();
        }
    }

    pub fn confirm_accept(&mut self, cx: &mut Context<Self>) {
        if let Some(confirm) = self.state.confirm.take() {
            self.state.busy = true;
            self.send(confirm.request);
            cx.notify();
        }
    }

    pub fn confirm_cancel(&mut self, cx: &mut Context<Self>) {
        self.state.confirm = None;
        cx.notify();
    }

    pub fn toggle_theme(&mut self, cx: &mut Context<Self>, window: &mut Window) {
        let next = ui_kit::theme::toggle(cx, self.state.mode);
        self.state.mode = next;
        self.state.config.theme = if next.is_dark() {
            config::ThemeChoice::Dark
        } else {
            config::ThemeChoice::Light
        };
        let _ = self.state.config.save_to(&self.config_path);
        window.refresh();
        cx.notify();
    }

    pub fn refresh_all(&mut self, cx: &mut Context<Self>) {
        self.request_all();
        cx.notify();
    }

    pub fn save_config(&mut self, cx: &mut Context<Self>) {
        self.state.config.refresh_ms = self.cfg.refresh_ms;
        self.state.config.show_stopped = self.cfg.show_stopped;
        self.state.config.terminal = if self.cfg.terminal.trim().is_empty() {
            None
        } else {
            Some(self.cfg.terminal.clone())
        };
        self.state.show_stopped = self.cfg.show_stopped;
        match self.state.config.save_to(&self.config_path) {
            Ok(()) => {
                self.state.push_toast(Toast::ok("config saved"));
                self.show_config = false;
            }
            Err(e) => self
                .state
                .push_toast(Toast::error(format!("save failed: {e}"))),
        }
        cx.notify();
    }

    pub fn run_custom(&mut self, _name: String, command: String, cx: &mut Context<Self>) {
        if let Some(container) = self.selected_container_id() {
            self.send(Request::RunCustom { container, command });
            self.show_custom = false;
            cx.notify();
        }
    }

    pub fn review_cleanup(&mut self, kind: PruneKind, cx: &mut Context<Self>) {
        if self.state.engine.is_none() || self.cleanup_pending.is_some() {
            return;
        }
        self.cleanup_pending = Some(kind);
        self.send(Request::PreviewCleanup(kind));
        self.show_bulk = false;
        self.state
            .push_toast(Toast::ok("Checking which items can be removed…"));
        cx.notify();
    }

    fn show_cleanup_preview(
        &mut self,
        kind: PruneKind,
        result: Result<Vec<docker_core::CleanupItem>, String>,
    ) {
        let items = match result {
            Ok(items) => items,
            Err(error) => {
                self.state
                    .push_toast(Toast::error(format!("Could not review cleanup. {error}")));
                return;
            }
        };
        let body = if items.is_empty() {
            format!("No {} are eligible for cleanup.", kind.label())
        } else if kind == PruneKind::Volumes {
            "Deleting these volumes permanently deletes the data stored in them.".into()
        } else if kind == PruneKind::Containers {
            "Removing these containers deletes any files saved inside them outside mounted storage."
                .into()
        } else {
            "Only the items listed here will be removed.".into()
        };
        self.state.confirm = Some(Confirm {
            title: format!("Review {}", kind.label()),
            body,
            confirm_label: format!("Remove {}", items.len()),
            request: Request::RemoveReviewed { kind, items },
        });
    }

    pub fn run_example(&mut self, cx: &mut Context<Self>) {
        if self.state.engine.is_none() || self.example_progress.is_some() {
            return;
        }
        self.example_error = None;
        self.example_progress = Some("Preparing the example…");
        self.send(Request::RunExample);
        cx.notify();
    }

    pub fn clear_selection(&mut self, cx: &mut Context<Self>, window: &mut Window) {
        if self.project_ui.close_dialog() {
            cx.notify();
            return;
        }
        if self.show_help
            || self.show_config
            || self.show_bulk
            || self.show_custom
            || self.state.confirm.is_some()
        {
            self.show_help = false;
            self.show_config = false;
            self.show_bulk = false;
            self.show_custom = false;
            self.state.confirm = None;
        } else if !self.state.filter.is_empty() {
            self.state.filter.clear();
            self.filter
                .update(cx, |input, cx| input.set_value("", window, cx));
        } else if !self.state.logs_search.is_empty() {
            self.state.logs_search.clear();
            self.logs_search
                .update(cx, |input, cx| input.set_value("", window, cx));
        } else {
            // clear list selection
            let panel = self.state.active;
            if panel == Panel::Containers {
                self.select_container(None);
            } else {
                self.set_selected(panel, 0);
            }
        }
        cx.notify();
    }

    // ---- rendering ---------------------------------------------------------

    pub fn render_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        use ui_kit::widgets as w;

        if self.state.engine.is_none() {
            let content = if let Some(error) = &self.state.error {
                let reason = error.to_ascii_lowercase();
                let (title, next_step) = if reason.contains("permission denied") {
                    (
                        "RustyDocker can’t access Docker",
                        "Check your access to the Docker socket, then retry.",
                    )
                } else if reason.contains("no such file")
                    || reason.contains("socket not found")
                    || reason.contains("connection refused")
                {
                    (
                        "Docker isn’t reachable",
                        "Start Docker or check the configured socket, then retry.",
                    )
                } else {
                    (
                        "Couldn’t connect to Docker",
                        "Check that Docker is running and that RustyDocker can access it.",
                    )
                };
                w::v_flex()
                    .max_w(px(460.0))
                    .gap_3()
                    .child(w::title(title, cx))
                    .child(w::muted(next_step, cx))
                    .child(w::muted(error.clone(), cx))
                    .child(
                        w::button("docker-retry", "Retry", w::Btn::Accent, cx)
                            .on_click(cx.listener(|this, _, _, cx| this.retry_connection(cx))),
                    )
                    .into_any_element()
            } else {
                w::title("Connecting to Docker…", cx).into_any_element()
            };
            return w::v_flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .justify_center()
                .p_5()
                .child(content)
                .into_any_element();
        }
        match self.state.active {
            Panel::Projects => crate::views::projects::render(self, cx).into_any_element(),
            Panel::Containers => crate::views::containers::render(self, cx).into_any_element(),
            Panel::Images => crate::views::images::render(self, cx).into_any_element(),
            Panel::Volumes => crate::views::volumes::render(self, cx).into_any_element(),
            Panel::Networks => crate::views::networks::render(self, cx).into_any_element(),
        }
    }
}

fn clipboard_text(item: &gpui::ClipboardItem) -> Option<String> {
    item.entries.iter().find_map(|entry| match entry {
        gpui::ClipboardEntry::String(string) => Some(string.text.clone()),
        _ => None,
    })
}

impl Render for RustyDocker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let focus = self.focus.clone();
        let _ = &window;
        gpui::div()
            .id("root")
            .size_full()
            .flex()
            .flex_col()
            .bg(t.background)
            .text_color(t.foreground)
            .font_family(t.font_family.clone())
            .text_size(px(ui_kit::theme::SIZE_BASE))
            .track_focus(&focus)
            // Navigation and actions are pointer-first; the action handlers
            // below remain available for future accelerators but nothing in
            // the interface requires a keyboard shortcut.
            // navigation
            .on_action(cx.listener(|this, _: &actions::NextPanel, window, cx| {
                let p = keys::next_panel(this.state.active);
                this.focus_panel(p, cx, window);
            }))
            .on_action(cx.listener(|this, _: &actions::PrevPanel, window, cx| {
                let p = keys::prev_panel(this.state.active);
                this.focus_panel(p, cx, window);
            }))
            .on_action(cx.listener(|this, _: &actions::FocusPanel1, window, cx| {
                this.focus_panel(Panel::Projects, cx, window)
            }))
            .on_action(cx.listener(|this, _: &actions::FocusPanel2, window, cx| {
                this.focus_panel(Panel::Containers, cx, window)
            }))
            .on_action(cx.listener(|this, _: &actions::FocusPanel3, window, cx| {
                this.focus_panel(Panel::Images, cx, window)
            }))
            .on_action(cx.listener(|this, _: &actions::FocusPanel4, window, cx| {
                this.focus_panel(Panel::Volumes, cx, window)
            }))
            .on_action(cx.listener(|this, _: &actions::FocusPanel5, window, cx| {
                this.focus_panel(Panel::Networks, cx, window)
            }))
            // lists
            .on_action(cx.listener(|this, _: &actions::MoveDown, _, cx| this.move_selection(1, cx)))
            .on_action(cx.listener(|this, _: &actions::MoveUp, _, cx| this.move_selection(-1, cx)))
            .on_action(
                cx.listener(|this, _: &actions::JumpTop, _, cx| this.jump_selection(false, cx)),
            )
            .on_action(
                cx.listener(|this, _: &actions::JumpBottom, _, cx| this.jump_selection(true, cx)),
            )
            .on_action(
                cx.listener(|this, _: &actions::ClearSelection, window, cx| {
                    this.clear_selection(cx, window)
                }),
            )
            .on_action(cx.listener(|this, _: &actions::FocusFilter, window, cx| {
                let handle = this.filter.read(cx).focus_handle(cx);
                window.focus(&handle, cx);
            }))
            // detail tabs
            .on_action(
                cx.listener(|this, _: &actions::TabLogs, _, cx| this.set_tab(DetailTab::Logs, cx)),
            )
            .on_action(
                cx.listener(|this, _: &actions::TabStats, _, cx| {
                    this.set_tab(DetailTab::Stats, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &actions::TabInspect, _, cx| {
                this.set_tab(DetailTab::Inspect, cx)
            }))
            // containers
            .on_action(cx.listener(|this, _: &actions::StartStop, _, cx| {
                if let Some(id) = this.selected_container_id() {
                    let running = this
                        .state
                        .selected_container(&id)
                        .map(|c| c.state.is_running())
                        .unwrap_or(false);
                    this.container_action(
                        if running {
                            ContainerAction::Stop
                        } else {
                            ContainerAction::Start
                        },
                        cx,
                    );
                }
            }))
            .on_action(cx.listener(|this, _: &actions::Restart, _, cx| {
                this.container_action(ContainerAction::Restart, cx)
            }))
            .on_action(cx.listener(|this, _: &actions::PauseUnpause, _, cx| {
                if let Some(id) = this.selected_container_id() {
                    let paused = this
                        .state
                        .selected_container(&id)
                        .map(|c| matches!(c.state, docker_core::ContainerState::Paused))
                        .unwrap_or(false);
                    this.container_action(
                        if paused {
                            ContainerAction::Unpause
                        } else {
                            ContainerAction::Pause
                        },
                        cx,
                    );
                }
            }))
            .on_action(cx.listener(|this, _: &actions::Delete, _, cx| this.request_delete(cx)))
            .on_action(cx.listener(|this, _: &actions::ExecShell, _, cx| this.exec_shell(cx)))
            .on_action(cx.listener(|this, _: &actions::OpenBrowser, _, cx| this.open_browser(cx)))
            .on_action(
                cx.listener(|this, _: &actions::Attach, _, cx| this.set_tab(DetailTab::Logs, cx)),
            )
            // projects
            .on_action(cx.listener(|this, _: &actions::ComposeUp, _, cx| {
                crate::views::projects::compose(this, docker_core::ComposeAction::UpProject, cx)
            }))
            .on_action(cx.listener(|this, _: &actions::ComposeDown, _, cx| {
                if this.state.active == Panel::Projects {
                    this.request_delete(cx);
                }
            }))
            .on_action(cx.listener(|this, _: &actions::ComposeRestart, _, cx| {
                crate::views::projects::compose(
                    this,
                    docker_core::ComposeAction::RestartProject,
                    cx,
                )
            }))
            .on_action(cx.listener(|this, _: &actions::ComposeLogs, window, cx| {
                crate::views::projects::open_project_logs(this, window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &actions::Inspect, _, cx| {
                    this.set_tab(DetailTab::Inspect, cx)
                }),
            )
            // prune
            .on_action(cx.listener(|this, _: &actions::PrunePanel, _, cx| this.toggle_bulk(cx)))
            .on_action(cx.listener(|this, _: &actions::ToggleBulk, _, cx| this.toggle_bulk(cx)))
            // global overlays
            .on_action(cx.listener(|this, _: &actions::ToggleHelp, _, cx| {
                this.show_help = !this.show_help;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &actions::OpenConfig, _, cx| {
                this.open_config(cx);
            }))
            .on_action(cx.listener(|this, _: &actions::ToggleCustom, _, cx| {
                this.show_custom = !this.show_custom;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &actions::ToggleTheme, window, cx| {
                this.toggle_theme(cx, window)
            }))
            .on_action(cx.listener(|this, _: &actions::ScreenModeNext, _, cx| {
                this.state.screen_mode = this.state.screen_mode.next();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &actions::ScreenModePrev, _, cx| {
                this.state.screen_mode = this.state.screen_mode.prev();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &actions::RefreshAll, _, cx| this.refresh_all(cx)))
            .on_action(cx.listener(|_this, _: &actions::Quit, _, cx| cx.quit()))
            // chrome + body + overlays
            .child(crate::views::chrome::title_bar(self, cx))
            .child(
                ui_kit::widgets::h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(crate::views::chrome::rail(self, cx))
                    .child(self.render_panel(cx)),
            )
            .child(crate::views::chrome::status_bar(self, cx))
            .child(crate::views::overlays::render(self, cx))
            .child(crate::views::chrome::toasts(self, cx))
    }
}

impl RustyDocker {
    pub fn toggle_bulk(&mut self, cx: &mut Context<Self>) {
        if self.state.engine.is_some() {
            self.show_bulk = !self.show_bulk;
            cx.notify();
        }
    }
    pub fn open_config(&mut self, cx: &mut Context<Self>) {
        self.cfg.refresh_ms = self.state.config.refresh_ms;
        self.cfg.show_stopped = self.state.config.show_stopped;
        self.cfg.terminal = self.state.config.terminal.clone().unwrap_or_default();
        self.show_config = true;
        cx.notify();
    }
}

// keep Context import used
#[allow(unused)]
fn _assert_app(_: &mut App) {}

pub fn _refresh(_: Duration) {}

fn panel_for_key(name: &str) -> Panel {
    match name.trim().to_ascii_lowercase().as_str() {
        "projects" | "1" => Panel::Projects,
        "images" | "3" => Panel::Images,
        "volumes" | "4" => Panel::Volumes,
        "networks" | "5" => Panel::Networks,
        _ => Panel::Containers,
    }
}
