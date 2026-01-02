//! Video list panel UI component

use egui::{self, Ui, Color32, RichText};

use crate::video::VideoInfo;
use crate::utils::format_duration;

/// Render the video list panel
pub fn render_video_list(
    ui: &mut Ui,
    videos: &[VideoInfo],
    selected_index: Option<usize>,
    on_select: &mut impl FnMut(usize),
    on_load_folder: &mut impl FnMut(),
    on_load_file: &mut impl FnMut(),
    on_prev: &mut impl FnMut(),
    on_next: &mut impl FnMut(),
) {
    ui.heading("📁 视频列表");
    ui.separator();
    
    // Load buttons
    ui.horizontal(|ui| {
        if ui.button("📂 加载文件夹").clicked() {
            on_load_folder();
        }
        if ui.button("📄 加载文件").clicked() {
            on_load_file();
        }
    });
    
    ui.add_space(8.0);
    
    // Navigation buttons
    ui.horizontal(|ui| {
        let has_prev = selected_index.map(|i| i > 0).unwrap_or(false);
        let has_next = selected_index.map(|i| i < videos.len().saturating_sub(1)).unwrap_or(false);
        
        if ui.add_enabled(has_prev, egui::Button::new("⬅ 上一个")).clicked() {
            on_prev();
        }
        if ui.add_enabled(has_next, egui::Button::new("下一个 ➡")).clicked() {
            on_next();
        }
        
        ui.label(format!("共 {} 个视频", videos.len()));
    });
    
    ui.add_space(8.0);
    ui.separator();
    
    // Video list
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if videos.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(20.0);
                    ui.label(RichText::new("暂无视频").color(Color32::GRAY));
                    ui.label(RichText::new("点击上方按钮加载视频").color(Color32::GRAY).small());
                });
            } else {
                for (index, video) in videos.iter().enumerate() {
                    let is_selected = selected_index == Some(index);
                    
                    let response = ui.selectable_label(
                        is_selected,
                        format!(
                            "{}\n  ⏱ {}",
                            video.filename(),
                            format_duration(video.duration_ms)
                        )
                    );
                    
                    if response.clicked() {
                        on_select(index);
                    }
                    
                    // Tooltip with full path
                    response.on_hover_text(video.path.display().to_string());
                }
            }
        });
}
