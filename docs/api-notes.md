# API notes for this workspace (read before writing code)

Your training data is older than these crates. Confirm anything you are unsure
about against docs.rs or Context7; do not guess.

## GPUI Kit 0.11.0 (`gpui-kit`) — entity/retained model (breaking)

- `eframe::App` has **`fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame)`**.
  There is no `update(&mut self, ctx, frame)` anymore. Optional
  `fn logic(&mut self, ctx: &egui::Context, frame: &mut Frame)` runs before `ui`.
- Panels take a `Ui`, not a `Context`:
  ```rust
  egui::TopBottomPanel::top("tabs").show(ui, |ui| { ... });
  egui::SidePanel::left("list").resizable(true).show(ui, |ui| { ... });
  egui::CentralPanel::default().show(ui, |ui| { ... });
  ```
- `egui::Window::show` and `egui::Modal::show` still take `&Context`
  (`ui.ctx()`).
- From inside `App::ui`, use `ui.ctx()` for repaint/requests.
- The root `Ui` has no margin/background; `CentralPanel` supplies it.
- Widgets (`ui.label`, `TextEdit`, `ScrollArea`, `Grid`, `RichText`) are unchanged.

## GPUI renderer + screenshots

- We build with `default-features = false` + `glow`, and set
  `NativeOptions { renderer: eframe::Renderer::Glow, .. }`.
- `EFRAME_SCREENSHOT_TO=/path.png` (feature `__screenshot`) only works with the
  **glow** backend and exits after the first frame. `scripts/ui-shot.sh` does this.

## bollard 0.21

- All query options live in `bollard::query_parameters` and are built with
  builders: `ListContainersOptionsBuilder::new().all(true).build()`.
- `logs` / `stats` return `impl Stream<Item = Result<_, bollard::errors::Error>>`,
  so use `futures_util::StreamExt` / `TryStreamExt`.
- `LogOutput` is an enum of `StdOut { message } | StdErr { message } | ...`.
- Model types are `Option`-heavy (generated from the OpenAPI spec), e.g.
  `ContainerSummary { id: Option<String>, names: Option<Vec<String>>, ... }`.
- Dates are `bollard::models::BollardDate` = `time::OffsetDateTime`.
- `Docker::connect_with_local_defaults()` honours `DOCKER_HOST` for unix sockets.

## Contracts in this repo

`crates/docker-core/src/types.rs` and `command.rs` are frozen. The UI only ever
sends `Request` and consumes `Event`; it never calls bollard directly.

## Fastest way to check an exact API (offline)

The real sources are already vendored by cargo:

```bash
ls ~/.cargo/registry/src/*/bollard-0.21.1/src
ls ~/.cargo/registry/src/*/egui-0.37.0/src
```

Read those instead of guessing; they are the exact versions we build against.
