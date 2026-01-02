//! Export panel UI component

use std::path::PathBuf;
use egui::{self, Ui, Color32, RichText, ProgressBar};

use crate::video::{ExportStatus, ExportParams};

/// Export panel state
pub struct ExportPanelState {
    /// Output directory
    pub output_dir: PathBuf,
    /// Whether output directory has been custom set
    pub output_dir_set: bool,
}

impl ExportPanelState {
    pub fn new(default_dir: PathBuf) -> Self {
        Self {
            output_dir: default_dir,
            output_dir_set: false,
        }
    }
}

/// Render the export panel
pub fn render_export_panel(
    ui: &mut Ui,
    state: &mut ExportPanelState,
    export_status: &ExportStatus,
    can_export: bool,
    on_set_output_dir: &mut impl FnMut(),
    on_export: &mut impl FnMut(),
    on_reset: &mut impl FnMut(),
) {
    ui.heading("📤 导出");
    ui.separator();
    
    // Output directory setting
    ui.horizontal(|ui| {
        // Button color based on whether directory is set
        let button_color = if state.output_dir_set {
            Color32::from_rgb(34, 197, 94) // Green
        } else {
            Color32::from_rgb(100, 100, 100) // Gray
        };
        
        let dir_button = egui::Button::new("📁 设置输出目录")
            .fill(button_color);
        
        if ui.add(dir_button)
            .on_hover_text(format!("当前目录: {}", state.output_dir.display()))
            .clicked() 
        {
            on_set_output_dir();
        }
    });
    
    // Show current output directory
    ui.horizontal(|ui| {
        ui.label(RichText::new("输出到:").small());
        let dir_text = state.output_dir
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| state.output_dir.display().to_string());
        ui.label(RichText::new(dir_text).small().color(Color32::GRAY));
    });
    
    ui.add_space(10.0);
    
    // Export button
    let is_exporting = matches!(
        export_status, 
        ExportStatus::Preparing | ExportStatus::Exporting { .. }
    );
    
    let export_button = egui::Button::new(RichText::new("🎬 导出视频").size(16.0))
        .fill(Color32::from_rgb(59, 130, 246)) // Blue
        .min_size(egui::vec2(150.0, 35.0));
    
    if ui.add_enabled(can_export && !is_exporting, export_button).clicked() {
        on_export();
    }
    
    ui.add_space(10.0);
    
    // Export status display
    render_export_status(ui, export_status, on_reset);
}

/// Render export status
fn render_export_status(
    ui: &mut Ui, 
    status: &ExportStatus,
    on_reset: &mut impl FnMut(),
) {
    match status {
        ExportStatus::Idle => {
            ui.label(RichText::new("就绪").color(Color32::GRAY));
        }
        
        ExportStatus::Preparing => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("准备中...");
            });
        }
        
        ExportStatus::Exporting { progress } => {
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(format!("导出中: {:.0}%", progress * 100.0));
                });
                
                ui.add(ProgressBar::new(*progress)
                    .show_percentage()
                    .animate(true));
            });
        }
        
        ExportStatus::Completed { output_path } => {
            ui.vertical(|ui| {
                ui.label(RichText::new("✅ 导出完成!").color(Color32::GREEN));
                
                let filename = output_path
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                
                ui.label(RichText::new(format!("文件: {}", filename)).small());
                
                // Show full path on hover
                ui.label(RichText::new(format!("📂 {}", output_path.display())).small().color(Color32::GRAY))
                    .on_hover_text("点击下方按钮可以继续导出下一个片段");
                
                ui.add_space(5.0);
                
                if ui.button("继续导出").clicked() {
                    on_reset();
                }
            });
        }
        
        ExportStatus::Failed { error } => {
            ui.vertical(|ui| {
                ui.label(RichText::new("❌ 导出失败").color(Color32::RED));
                ui.label(RichText::new(error).small().color(Color32::RED));
                
                ui.add_space(5.0);
                
                if ui.button("重试").clicked() {
                    on_reset();
                }
            });
        }
    }
}

/// Create export parameters from current state
pub fn create_export_params(
    input_path: PathBuf,
    output_dir: PathBuf,
    start_ms: u64,
    duration_ms: u64,
) -> ExportParams {
    ExportParams {
        input_path,
        output_dir,
        start_ms,
        duration_ms,
    }
}
