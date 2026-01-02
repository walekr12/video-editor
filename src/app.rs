//! Main application state and UI layout

use std::path::PathBuf;
use anyhow::Result;
use egui::{self, TextureHandle, Context};
use tracing::{info, warn, error};

use crate::video::{VideoInfo, VideoPlayer, VideoExporter, ExportStatus, get_video_info};
use crate::ui::{
    render_video_list, render_player_panel, render_trim_panel, render_export_panel,
    TrimSettings, ExportPanelState, create_export_params,
};
use crate::utils::scan_directory_for_videos;

/// Main application state
pub struct VideoEditorApp {
    /// List of loaded videos (lazy - only paths and metadata)
    videos: Vec<VideoInfo>,
    /// Currently selected video index
    selected_index: Option<usize>,
    /// Video player
    player: VideoPlayer,
    /// Video texture for display
    video_texture: Option<TextureHandle>,
    /// Trim settings
    trim_settings: TrimSettings,
    /// Export panel state
    export_state: ExportPanelState,
    /// Video exporter
    exporter: VideoExporter,
    /// Default export directory
    default_export_dir: PathBuf,
    /// Pending file dialog result
    pending_folder_dialog: bool,
    pending_file_dialog: bool,
    pending_output_dir_dialog: bool,
    /// Frame counter for periodic updates
    frame_counter: u32,
}

impl VideoEditorApp {
    pub fn new(_cc: &eframe::CreationContext<'_>, export_dir: PathBuf) -> Result<Self> {
        info!("Creating VideoEditorApp");
        
        Ok(Self {
            videos: Vec::new(),
            selected_index: None,
            player: VideoPlayer::new(),
            video_texture: None,
            trim_settings: TrimSettings::default(),
            export_state: ExportPanelState::new(export_dir.clone()),
            exporter: VideoExporter::new(),
            default_export_dir: export_dir,
            pending_folder_dialog: false,
            pending_file_dialog: false,
            pending_output_dir_dialog: false,
            frame_counter: 0,
        })
    }
    
    /// Load videos from a folder
    fn load_folder(&mut self, path: PathBuf) {
        info!("Loading folder: {:?}", path);
        
        match scan_directory_for_videos(&path) {
            Ok(video_paths) => {
                self.videos.clear();
                self.selected_index = None;
                self.player.unload();
                self.video_texture = None;
                
                // Load metadata for each video (lazy - just metadata, not content)
                for video_path in video_paths {
                    match get_video_info(&video_path) {
                        Ok(info) => {
                            self.videos.push(info);
                        }
                        Err(e) => {
                            warn!("Failed to get info for {:?}: {}", video_path, e);
                        }
                    }
                }
                
                info!("Loaded {} videos from folder", self.videos.len());
                
                // Auto-select first video if available
                if !self.videos.is_empty() {
                    self.select_video(0);
                }
            }
            Err(e) => {
                error!("Failed to scan folder: {}", e);
            }
        }
    }
    
    /// Load a single video file
    fn load_file(&mut self, path: PathBuf) {
        info!("Loading file: {:?}", path);
        
        match get_video_info(&path) {
            Ok(info) => {
                // Check if already in list
                let existing_index = self.videos.iter().position(|v| v.path == path);
                
                if let Some(index) = existing_index {
                    self.select_video(index);
                } else {
                    self.videos.push(info);
                    self.select_video(self.videos.len() - 1);
                }
            }
            Err(e) => {
                error!("Failed to load video: {}", e);
            }
        }
    }
    
    /// Select a video by index
    fn select_video(&mut self, index: usize) {
        if index >= self.videos.len() {
            return;
        }
        
        self.selected_index = Some(index);
        let video_info = self.videos[index].clone();
        
        info!("Selecting video: {}", video_info.filename());
        
        // Load into player
        if let Err(e) = self.player.load(video_info.clone()) {
            error!("Failed to load video into player: {}", e);
        }
        
        // Reset trim settings for new video
        self.trim_settings = TrimSettings::default();
        self.trim_settings.clamp_to_video(video_info.duration_ms);
        
        // Clear texture to force reload
        self.video_texture = None;
    }
    
    /// Select previous video
    fn select_prev(&mut self) {
        if let Some(index) = self.selected_index {
            if index > 0 {
                self.select_video(index - 1);
            }
        }
    }
    
    /// Select next video
    fn select_next(&mut self) {
        if let Some(index) = self.selected_index {
            if index < self.videos.len() - 1 {
                self.select_video(index + 1);
            }
        }
    }
    
    /// Start export
    fn start_export(&mut self) {
        let video_info = match &self.player.video_info {
            Some(info) => info.clone(),
            None => {
                error!("No video loaded for export");
                return;
            }
        };
        
        // Validate trim settings
        if !self.trim_settings.validate_start_time() || !self.trim_settings.validate_duration() {
            error!("Invalid trim settings");
            return;
        }
        
        self.trim_settings.clamp_to_video(video_info.duration_ms);
        
        let params = create_export_params(
            video_info.path.clone(),
            self.export_state.output_dir.clone(),
            self.trim_settings.start_ms,
            self.trim_settings.duration_ms,
        );
        
        if let Err(e) = self.exporter.start_export(params) {
            error!("Failed to start export: {}", e);
        }
    }
    
    /// Open folder dialog
    fn open_folder_dialog(&mut self) {
        self.pending_folder_dialog = true;
    }
    
    /// Open file dialog
    fn open_file_dialog(&mut self) {
        self.pending_file_dialog = true;
    }
    
    /// Open output directory dialog
    fn open_output_dir_dialog(&mut self) {
        self.pending_output_dir_dialog = true;
    }
}

impl eframe::App for VideoEditorApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.frame_counter = self.frame_counter.wrapping_add(1);
        
        // Handle file dialogs (non-blocking)
        if self.pending_folder_dialog {
            self.pending_folder_dialog = false;
            if let Some(path) = rfd::FileDialog::new()
                .set_title("选择视频文件夹")
                .pick_folder()
            {
                self.load_folder(path);
            }
        }
        
        if self.pending_file_dialog {
            self.pending_file_dialog = false;
            if let Some(path) = rfd::FileDialog::new()
                .set_title("选择视频文件")
                .add_filter("MP4 视频", &["mp4", "MP4"])
                .pick_file()
            {
                self.load_file(path);
            }
        }
        
        if self.pending_output_dir_dialog {
            self.pending_output_dir_dialog = false;
            if let Some(path) = rfd::FileDialog::new()
                .set_title("选择输出目录")
                .set_directory(&self.export_state.output_dir)
                .pick_folder()
            {
                self.export_state.output_dir = path;
                self.export_state.output_dir_set = true;
                info!("Output directory set to: {:?}", self.export_state.output_dir);
            }
        }
        
        // Update player
        if self.player.update() {
            // Extract frame periodically (every 5 frames while playing)
            if self.frame_counter % 5 == 0 {
                if let Err(e) = self.player.extract_frame() {
                    warn!("Failed to extract frame: {}", e);
                }
            }
        } else if self.player.frame_dirty {
            // Not playing but frame needs update (e.g., after seek)
            if let Err(e) = self.player.extract_frame() {
                warn!("Failed to extract frame: {}", e);
            }
        }
        
        // Get export status
        let export_status = self.exporter.get_status();
        
        // Request repaint if exporting
        if matches!(export_status, ExportStatus::Preparing | ExportStatus::Exporting { .. }) {
            ctx.request_repaint();
        }
        
        // Main layout
        egui::TopBottomPanel::top("top_panel").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("🎬 视频编辑器");
                ui.separator();
                ui.label(egui::RichText::new("Video Editor v0.1").small().color(egui::Color32::GRAY));
            });
        });
        
        // Left panel - Video list
        egui::SidePanel::left("video_list_panel")
            .min_width(200.0)
            .max_width(300.0)
            .resizable(true)
            .show(ctx, |ui| {
                let videos = &self.videos;
                let selected = self.selected_index;
                
                let mut select_action = None;
                let mut load_folder = false;
                let mut load_file = false;
                let mut prev = false;
                let mut next = false;
                
                render_video_list(
                    ui,
                    videos,
                    selected,
                    &mut |index| { select_action = Some(index); },
                    &mut || { load_folder = true; },
                    &mut || { load_file = true; },
                    &mut || { prev = true; },
                    &mut || { next = true; },
                );
                
                // Handle actions after rendering
                if let Some(index) = select_action {
                    self.select_video(index);
                }
                if load_folder {
                    self.open_folder_dialog();
                }
                if load_file {
                    self.open_file_dialog();
                }
                if prev {
                    self.select_prev();
                }
                if next {
                    self.select_next();
                }
            });
        
        // Right panel - Trim and Export
        egui::SidePanel::right("control_panel")
            .min_width(220.0)
            .max_width(300.0)
            .resizable(true)
            .show(ctx, |ui| {
                // Trim settings
                let current_pos = self.player.position_ms;
                let duration = self.player.duration_ms();
                
                render_trim_panel(
                    ui,
                    &mut self.trim_settings,
                    current_pos,
                    duration,
                );
                
                ui.add_space(20.0);
                
                // Export panel
                let can_export = self.player.is_loaded() && 
                    self.trim_settings.duration_ms > 0;
                
                let mut set_output_dir = false;
                let mut do_export = false;
                let mut reset_export = false;
                
                render_export_panel(
                    ui,
                    &mut self.export_state,
                    &export_status,
                    can_export,
                    &mut || { set_output_dir = true; },
                    &mut || { do_export = true; },
                    &mut || { reset_export = true; },
                );
                
                if set_output_dir {
                    self.open_output_dir_dialog();
                }
                if do_export {
                    self.start_export();
                }
                if reset_export {
                    self.exporter.reset();
                }
            });
        
        // Central panel - Video player
        egui::CentralPanel::default().show(ctx, |ui| {
            render_player_panel(
                ui,
                &mut self.player,
                &mut self.video_texture,
                ctx,
            );
        });
    }
}
