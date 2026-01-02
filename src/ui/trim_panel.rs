//! Trim settings panel UI component

use egui::{self, Ui, Color32, RichText};
use tracing::info;

use crate::utils::{format_duration_with_ms, parse_time_string, parse_duration_seconds, seconds_to_ms, ms_to_seconds};

/// Trim settings state
#[derive(Debug, Clone)]
pub struct TrimSettings {
    /// Start time input string (editable)
    pub start_time_input: String,
    /// Start time in milliseconds (validated)
    pub start_ms: u64,
    /// Duration input string (editable)
    pub duration_input: String,
    /// Duration in milliseconds (validated)
    pub duration_ms: u64,
    /// Last input validation error
    pub error_message: Option<String>,
}

impl Default for TrimSettings {
    fn default() -> Self {
        Self {
            start_time_input: "00:00.00".to_string(),
            start_ms: 0,
            duration_input: "5.00".to_string(),
            duration_ms: 5000,
            error_message: None,
        }
    }
}

impl TrimSettings {
    /// Get end time in milliseconds
    pub fn end_ms(&self) -> u64 {
        self.start_ms.saturating_add(self.duration_ms)
    }
    
    /// Set start time from milliseconds
    pub fn set_start_ms(&mut self, ms: u64) {
        self.start_ms = ms;
        self.start_time_input = format_duration_with_ms(ms);
    }
    
    /// Set duration from milliseconds
    pub fn set_duration_ms(&mut self, ms: u64) {
        self.duration_ms = ms;
        self.duration_input = format!("{:.2}", ms_to_seconds(ms));
    }
    
    /// Validate and apply start time input
    pub fn validate_start_time(&mut self) -> bool {
        match parse_time_string(&self.start_time_input) {
            Ok(ms) => {
                self.start_ms = ms;
                self.error_message = None;
                true
            }
            Err(e) => {
                self.error_message = Some(e.to_string());
                false
            }
        }
    }
    
    /// Validate and apply duration input
    pub fn validate_duration(&mut self) -> bool {
        match parse_duration_seconds(&self.duration_input) {
            Ok(seconds) => {
                if seconds <= 0.0 {
                    self.error_message = Some("持续时间必须大于0".to_string());
                    return false;
                }
                self.duration_ms = seconds_to_ms(seconds);
                self.error_message = None;
                true
            }
            Err(e) => {
                self.error_message = Some(e.to_string());
                false
            }
        }
    }
    
    /// Clamp values to video duration
    pub fn clamp_to_video(&mut self, video_duration_ms: u64) {
        if self.start_ms > video_duration_ms {
            self.set_start_ms(video_duration_ms.saturating_sub(1000));
        }
        
        let max_duration = video_duration_ms.saturating_sub(self.start_ms);
        if self.duration_ms > max_duration {
            self.set_duration_ms(max_duration);
        }
    }
}

/// Render the trim settings panel
pub fn render_trim_panel(
    ui: &mut Ui,
    settings: &mut TrimSettings,
    current_position_ms: u64,
    video_duration_ms: u64,
) {
    ui.heading("✂️ 裁剪设置");
    ui.separator();
    
    let is_video_loaded = video_duration_ms > 0;
    
    // Start time section
    ui.horizontal(|ui| {
        ui.label(RichText::new("开始时间:").strong());
    });
    
    ui.horizontal(|ui| {
        // Start time input
        let text_edit = egui::TextEdit::singleline(&mut settings.start_time_input)
            .desired_width(100.0)
            .hint_text("MM:SS.ms");
        
        let response = ui.add_enabled(is_video_loaded, text_edit);
        
        if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            settings.validate_start_time();
        }
        
        // Set to current time button (amber/yellow color)
        let set_button = egui::Button::new("⏱️")
            .fill(Color32::from_rgb(245, 158, 11)); // Amber color
        
        if ui.add_enabled(is_video_loaded, set_button)
            .on_hover_text("设为当前播放时间")
            .clicked() 
        {
            settings.set_start_ms(current_position_ms);
            info!("Start time set to current position: {}ms", current_position_ms);
        }
    });
    
    ui.add_space(10.0);
    
    // Duration section
    ui.horizontal(|ui| {
        ui.label(RichText::new("持续时间 (秒):").strong());
    });
    
    ui.horizontal(|ui| {
        // Duration input
        let text_edit = egui::TextEdit::singleline(&mut settings.duration_input)
            .desired_width(80.0)
            .hint_text("秒");
        
        let response = ui.add_enabled(is_video_loaded, text_edit);
        
        if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            settings.validate_duration();
        }
        
        // Confirm duration button (green color)
        let confirm_button = egui::Button::new("✓")
            .fill(Color32::from_rgb(34, 197, 94)); // Green color
        
        if ui.add_enabled(is_video_loaded, confirm_button)
            .on_hover_text("确认持续时间")
            .clicked() 
        {
            if settings.validate_duration() {
                settings.clamp_to_video(video_duration_ms);
                info!("Duration confirmed: {}ms", settings.duration_ms);
            }
        }
    });
    
    ui.add_space(10.0);
    
    // Show calculated end time
    ui.horizontal(|ui| {
        ui.label("结束时间:");
        ui.label(RichText::new(format_duration_with_ms(settings.end_ms())).monospace());
    });
    
    // Error message
    if let Some(ref error) = settings.error_message {
        ui.add_space(5.0);
        ui.label(RichText::new(format!("⚠️ {}", error)).color(Color32::RED).small());
    }
    
    ui.add_space(10.0);
    ui.separator();
    
    // Visual timeline indicator
    if is_video_loaded {
        render_trim_preview(ui, settings, video_duration_ms);
    }
}

/// Render a visual preview of the trim range
fn render_trim_preview(ui: &mut Ui, settings: &TrimSettings, video_duration_ms: u64) {
    ui.label(RichText::new("裁剪预览:").small());
    
    let available_width = ui.available_width() - 10.0;
    let height = 20.0;
    
    let (rect, _response) = ui.allocate_exact_size(
        egui::vec2(available_width, height),
        egui::Sense::hover()
    );
    
    let painter = ui.painter();
    
    // Background (full video)
    painter.rect_filled(rect, 4.0, Color32::from_gray(60));
    
    // Trim range
    if video_duration_ms > 0 {
        let start_frac = settings.start_ms as f32 / video_duration_ms as f32;
        let end_frac = settings.end_ms() as f32 / video_duration_ms as f32;
        
        let trim_rect = egui::Rect::from_min_max(
            egui::pos2(
                rect.left() + rect.width() * start_frac,
                rect.top()
            ),
            egui::pos2(
                rect.left() + rect.width() * end_frac.min(1.0),
                rect.bottom()
            )
        );
        
        painter.rect_filled(trim_rect, 4.0, Color32::from_rgb(59, 130, 246)); // Blue
    }
    
    // Labels
    ui.horizontal(|ui| {
        ui.label(RichText::new("0:00").small().color(Color32::GRAY));
        ui.add_space(available_width - 80.0);
        ui.label(RichText::new(format_duration_with_ms(video_duration_ms)).small().color(Color32::GRAY));
    });
}
