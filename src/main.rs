#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod backup;
mod model;
mod store;

use std::path::PathBuf;

use anyhow::{Context, Result, ensure};
use eframe::egui;
use store::{SqliteStore, WorkspaceStore};

fn main() {
    let result = run();
    if let Err(error) = result {
        eprintln!("{error:#}");
        if std::env::args_os().nth(1).as_deref() != Some("--check-workspace".as_ref()) {
            rfd::MessageDialog::new()
                .set_title("VitoNotion gagal dibuka")
                .set_description(format!("{error:#}"))
                .set_level(rfd::MessageLevel::Error)
                .show();
        }
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let first = args.next();
    if first.as_deref() == Some("--check-workspace".as_ref()) {
        let path = args
            .next()
            .map_or_else(workspace_path, |path| Ok(PathBuf::from(path)))?;
        ensure!(
            args.next().is_none(),
            "Pemeriksaan menerima satu path SQLite"
        );
        SqliteStore::open(&path)?.load()?;
        return Ok(());
    }

    let demo = first.as_deref() == Some("--demo".as_ref());
    ensure!(
        (first.is_none() || demo) && args.next().is_none(),
        "Argumen tidak dikenali"
    );
    let demo_dir = demo.then(tempfile::tempdir).transpose()?;
    let path = demo_dir
        .as_ref()
        .map_or_else(workspace_path, |dir| Ok(dir.path().join("demo.sqlite3")))?;
    let store = SqliteStore::open(&path).with_context(|| {
        format!(
            "Gagal membuka {}. Jalankan EXE dari folder yang dapat ditulis.",
            path.display()
        )
    })?;
    let (workspace, revision) = store.load()?;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([700.0, 500.0]),
        ..Default::default()
    };
    let app = app::Editor::new(Box::new(store), workspace, revision, path, demo);
    eframe::run_native(
        "VitoNotion",
        options,
        Box::new(|cc| {
            app::configure(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
    .map_err(|error| anyhow::anyhow!("{error}"))
}

fn workspace_path() -> Result<PathBuf> {
    let exe = std::env::current_exe().context("Tidak dapat menemukan folder aplikasi")?;
    let folder = exe.parent().context("Folder aplikasi tidak tersedia")?;
    Ok(folder.join("vitonotion.sqlite3"))
}
