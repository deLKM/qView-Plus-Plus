#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(any(not(windows), feature = "egui-backend"))]
mod app;
#[cfg(windows)]
mod bitmap;
#[cfg(windows)]
mod native;
mod platform;
#[cfg(windows)]
mod surface;

use std::{env, path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    let diagnostic = env::args_os()
        .nth(1)
        .is_some_and(|argument| argument.to_string_lossy().starts_with("--"));
    platform::initialize(diagnostic);
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            if diagnostic {
                eprintln!("qView++: {error}");
            } else {
                rfd::MessageDialog::new()
                    .set_title("qView++")
                    .set_description(&error)
                    .set_level(rfd::MessageLevel::Error)
                    .show();
            }
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut arguments = env::args_os().skip(1);
    let first = arguments.next();
    if first.as_deref() == Some(std::ffi::OsStr::new("--help")) {
        println!(
            "qView++ {}\n\nUsage: qview-plus-plus [IMAGE_OR_DIRECTORY]\n       qview-plus-plus --check IMAGE_OR_DIRECTORY\n       qview-plus-plus --version\n\nCtrl+O: open | Left/Right: browse | Wheel: zoom | Drag: pan\nF: fit | 1: actual size | R/Shift+R: rotate | H/V: mirror/flip\nF11: fullscreen | F5: reload | Escape: exit fullscreen",
            env!("CARGO_PKG_VERSION")
        );
        return Ok(());
    }
    if first.as_deref() == Some(std::ffi::OsStr::new("--version")) {
        println!("qView++ {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if first.as_deref() == Some(std::ffi::OsStr::new("--check")) {
        let path = arguments
            .next()
            .ok_or("--check needs an image or directory path")?;
        if arguments.next().is_some() {
            return Err("Too many arguments; use --help".into());
        }
        let album = qview_core::album::Album::open(&PathBuf::from(path))?;
        let image = qview_core::decode::decode(&album.files[album.index], 16384)?;
        println!(
            "OK: {} | {} x {} | {} bytes | {} images in directory",
            album.files[album.index].display(),
            image.width,
            image.height,
            image.file_bytes,
            album.files.len()
        );
        return Ok(());
    }
    if arguments.next().is_some() {
        return Err("Open one image or directory at a time; use --help".into());
    }
    if first
        .as_ref()
        .is_some_and(|a| a.to_string_lossy().starts_with('-'))
    {
        return Err("Unknown option; use --help".into());
    }
    #[cfg(windows)]
    if std::env::var_os("QVIEW_RENDERER").as_deref() != Some(std::ffi::OsStr::new("egui")) {
        return native::run(first.map(PathBuf::from));
    }
    #[cfg(all(windows, not(feature = "egui-backend")))]
    return Err("The optional egui backend was not built. Use the native renderer or build with --features egui-backend.".into());

    #[cfg(any(not(windows), feature = "egui-backend"))]
    {
        let icon = image::load_from_memory(include_bytes!("../../../../assets/qview.ico"))
            .map_err(|error| format!("Cannot load application icon: {error}"))?
            .into_rgba8();
        let options = eframe::NativeOptions {
            viewport: eframe::egui::ViewportBuilder::default()
                .with_inner_size([1000.0, 720.0])
                .with_min_inner_size([480.0, 320.0])
                .with_icon(eframe::egui::IconData {
                    width: icon.width(),
                    height: icon.height(),
                    rgba: icon.into_raw(),
                }),
            ..Default::default()
        };
        eframe::run_native(
            "qView++",
            options,
            Box::new(move |cc| {
                app::Viewer::new(cc, first.map(PathBuf::from))
                    .map(|app| Box::new(app) as Box<dyn eframe::App>)
                    .map_err(|e| {
                        Box::new(std::io::Error::other(e))
                            as Box<dyn std::error::Error + Send + Sync>
                    })
            }),
        )
        .map_err(|e| e.to_string())
    }
}
