//! rustydocker — a fast, minimal Docker UI.

mod app;
mod config;
mod keys;
mod state;
mod terminal;
mod views;

use std::path::PathBuf;

use eframe::egui;

fn main() -> eframe::Result {
    let args = Args::parse(std::env::args().skip(1));
    if args.help {
        print_help();
        return Ok(());
    }

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("rustydocker=info")),
        )
        .with_target(false)
        .init();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([960.0, 560.0])
            .with_title("rustydocker"),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "rustydocker",
        options,
        Box::new(move |cc| {
            ui_kit::theme::apply(&cc.egui_ctx);
            Ok(Box::new(app::RustyDocker::new(cc, args)))
        }),
    )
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
