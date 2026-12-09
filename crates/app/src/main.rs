//! rustydocker — a fast, minimal Docker UI on GPUI Kit.

extern crate gpui_kit as gpui;

mod actions;
mod app;
mod config;
mod keys;
mod service;
mod state;
mod terminal;
mod views;

use std::path::PathBuf;

use gpui::{AppContext as _, WindowOptions, px, size};
use ui_kit::assets::AppAssets;

fn main() {
    let args = Args::parse(std::env::args().skip(1));
    if args.help {
        print_help();
        return;
    }

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("rustydocker=info")),
        )
        .with_target(false)
        .init();

    gpui_kit::application()
        .with_assets(AppAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            let theme_mode = match std::env::var("RUSTYDOCKER_THEME").as_deref() {
                Ok("light") => ui_kit::theme::Mode::Light,
                _ => ui_kit::theme::Mode::Dark,
            };
            ui_kit::theme::install(cx, theme_mode);
            cx.activate(true);

            let opts = window_options(cx, &args);
            let args_for_app = args.clone();
            gpui_kit::open_window(opts, cx, move |window, cx| {
                cx.new(|cx| app::RustyDocker::new(args_for_app.clone(), window, cx))
            })
            .expect("failed to open window");
        });
}

fn window_options(cx: &gpui::App, _args: &Args) -> WindowOptions {
    let mut opts = gpui_kit::component::TitleBar::window_options();
    opts.window_bounds = Some(gpui::WindowBounds::Windowed(gpui::Bounds::centered(
        None,
        size(px(1280.0), px(800.0)),
        cx,
    )));
    opts.window_min_size = Some(size(px(960.0), px(560.0)));
    opts.titlebar = Some(gpui_kit::component::TitleBar::title_bar_options());
    opts.icon = load_window_icon();
    opts.app_id = Some("rustydocker".to_owned());
    opts
}

fn load_window_icon() -> Option<std::sync::Arc<image::RgbaImage>> {
    const ICON_PNG: &[u8] = include_bytes!("../../../assets/rustydocker.png");
    let decoded = image::load_from_memory(ICON_PNG).ok()?.to_rgba8();
    Some(std::sync::Arc::new(decoded))
}

#[derive(Debug, Clone, Default)]
pub struct Args {
    pub socket: Option<PathBuf>,
    pub config: Option<PathBuf>,
    pub refresh_ms: Option<u64>,
    pub help: bool,
}

impl Args {
    fn parse(mut argv: impl Iterator<Item = String>) -> Self {
        let mut args = Args::default();
        while let Some(arg) = argv.next() {
            let (flag, inline) = match arg.split_once('=') {
                Some((flag, value)) => (flag.to_owned(), Some(value.to_owned())),
                None => (arg, None),
            };
            let mut value = || inline.clone().or_else(|| argv.next());
            match flag.as_str() {
                "--socket" => args.socket = value().map(PathBuf::from),
                "--config" => args.config = value().map(PathBuf::from),
                "--refresh-ms" => args.refresh_ms = value().and_then(|value| value.parse().ok()),
                "-h" | "--help" => args.help = true,
                other => eprintln!("unknown argument: {other}"),
            }
        }
        args
    }
}

fn print_help() {
    println!(
        "rustydocker {}\n\n\
         a fast, minimal Docker UI\n\n\
         USAGE:\n  rustydocker [OPTIONS]\n\n\
         OPTIONS:\n\
         \x20 --socket <PATH>      Docker socket (default: DOCKER_HOST or /var/run/docker.sock)\n\
         \x20 --config <PATH>      Config file (default: ~/.config/rustydocker/config.toml)\n\
         \x20 --refresh-ms <MS>    List refresh interval in milliseconds\n\
         \x20 -h, --help           Print help\n",
        env!("CARGO_PKG_VERSION")
    );
}
