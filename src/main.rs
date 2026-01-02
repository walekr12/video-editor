//! Video Editor - A simple video trimming application
//! 
//! This application provides video loading, playback, and trimming capabilities
//! using egui for the GUI and FFmpeg for video processing.

use std::panic;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

use anyhow::Result;
use tracing::{info, error};
use tracing_subscriber::{fmt, EnvFilter};

mod app;
mod video;
mod ui;
mod utils;

use app::VideoEditorApp;

/// Setup fonts with Chinese support
fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    
    // Load a Chinese font - using SourceHanSansCN or similar
    // We'll embed a subset of NotoSansSC for Chinese support
    fonts.font_data.insert(
        "chinese_font".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/fonts/NotoSansSC-Regular.ttf"
        ))),
    );
    
    // Add Chinese font as fallback for proportional text
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .push("chinese_font".to_owned());
    
    // Add Chinese font as fallback for monospace text
    fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default()
        .push("chinese_font".to_owned());
    
    ctx.set_fonts(fonts);
    
    info!("Fonts loaded with Chinese support");
}

/// Setup panic hook to log crashes to file
fn setup_panic_hook() {
    panic::set_hook(Box::new(|panic_info| {
        let backtrace = std::backtrace::Backtrace::capture();
        
        let msg = if let Some(s) = panic_info.payload().downcast_ref::<&str>() {
            s.to_string()
        } else if let Some(s) = panic_info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "Unknown panic".to_string()
        };
        
        let location = if let Some(loc) = panic_info.location() {
            format!("{}:{}:{}", loc.file(), loc.line(), loc.column())
        } else {
            "Unknown location".to_string()
        };
        
        let crash_report = format!(
            "=== CRASH REPORT ===\n\
             Time: {}\n\
             Location: {}\n\
             Message: {}\n\
             Backtrace:\n{}\n\
             ====================\n",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
            location,
            msg,
            backtrace
        );
        
        // Print to stderr
        eprintln!("{}", crash_report);
        
        // Write to crash.log file
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open("crash.log")
        {
            let _ = file.write_all(crash_report.as_bytes());
        }
        
        error!("PANIC: {} at {}", msg, location);
    }));
}

/// Setup logging with tracing
fn setup_logging() -> Result<()> {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info"));
    
    fmt()
        .with_env_filter(filter)
        .with_target(true)
        .with_thread_ids(true)
        .with_file(true)
        .with_line_number(true)
        .init();
    
    info!("Logging initialized");
    Ok(())
}

/// Create the Export directory if it doesn't exist
fn ensure_export_directory() -> Result<PathBuf> {
    let export_dir = std::env::current_dir()?.join("Export");
    if !export_dir.exists() {
        std::fs::create_dir_all(&export_dir)?;
        info!("Created Export directory: {:?}", export_dir);
    }
    Ok(export_dir)
}

fn main() -> Result<()> {
    // Setup panic hook first
    setup_panic_hook();
    
    // Setup logging
    if let Err(e) = setup_logging() {
        eprintln!("Failed to setup logging: {}", e);
    }
    
    info!("Starting Video Editor");
    
    // Ensure export directory exists
    let export_dir = ensure_export_directory()?;
    info!("Export directory: {:?}", export_dir);
    
    // Check if FFmpeg is available
    match which::which("ffmpeg") {
        Ok(path) => info!("FFmpeg found at: {:?}", path),
        Err(e) => {
            error!("FFmpeg not found: {}. Please install FFmpeg.", e);
            return Err(anyhow::anyhow!("FFmpeg not found. Please install FFmpeg and add it to PATH."));
        }
    }
    
    // Create native options for the window
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 720.0])
            .with_min_inner_size([800.0, 600.0])
            .with_title("Video Editor"),
        ..Default::default()
    };
    
    // Run the application
    eframe::run_native(
        "Video Editor",
        native_options,
        Box::new(|cc| {
            // Setup custom fonts with Chinese support
            setup_fonts(&cc.egui_ctx);
            egui_extras::install_image_loaders(&cc.egui_ctx);
            
            match VideoEditorApp::new(cc, export_dir) {
                Ok(app) => Ok(Box::new(app)),
                Err(e) => {
                    error!("Failed to create application: {}", e);
                    Err(Box::new(std::io::Error::new(
                        std::io::ErrorKind::Other,
                        e.to_string(),
                    )))
                }
            }
        }),
    ).map_err(|e| anyhow::anyhow!("Failed to run application: {}", e))?;
    
    info!("Video Editor closed");
    Ok(())
}