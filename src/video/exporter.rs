//! Video export functionality using FFmpeg

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::io::{BufRead, BufReader};
use anyhow::{Result, anyhow};
use tracing::{info, error};

use crate::utils::{get_next_export_sequence, generate_export_filename};

/// Export status
#[derive(Debug, Clone, PartialEq)]
pub enum ExportStatus {
    Idle,
    Preparing,
    Exporting { progress: f32 },
    Completed { output_path: PathBuf },
    Failed { error: String },
}

/// Export parameters
#[derive(Debug, Clone)]
pub struct ExportParams {
    pub input_path: PathBuf,
    pub output_dir: PathBuf,
    pub start_ms: u64,
    pub duration_ms: u64,
}

impl ExportParams {
    /// Calculate end time in milliseconds
    pub fn end_ms(&self) -> u64 {
        self.start_ms + self.duration_ms
    }
    
    /// Get duration in seconds
    pub fn duration_seconds(&self) -> f64 {
        self.duration_ms as f64 / 1000.0
    }
    
    /// Get start time in seconds
    pub fn start_seconds(&self) -> f64 {
        self.start_ms as f64 / 1000.0
    }
}

/// Video exporter
pub struct VideoExporter {
    pub status: Arc<Mutex<ExportStatus>>,
    export_thread: Option<thread::JoinHandle<()>>,
}

impl Default for VideoExporter {
    fn default() -> Self {
        Self::new()
    }
}

impl VideoExporter {
    pub fn new() -> Self {
        Self {
            status: Arc::new(Mutex::new(ExportStatus::Idle)),
            export_thread: None,
        }
    }
    
    /// Check if an export is currently in progress
    pub fn is_exporting(&self) -> bool {
        if let Ok(status) = self.status.lock() {
            matches!(*status, ExportStatus::Preparing | ExportStatus::Exporting { .. })
        } else {
            false
        }
    }
    
    /// Get current export status
    pub fn get_status(&self) -> ExportStatus {
        if let Ok(status) = self.status.lock() {
            status.clone()
        } else {
            ExportStatus::Failed { error: "Failed to get status".to_string() }
        }
    }
    
    /// Start export in background thread
    pub fn start_export(&mut self, params: ExportParams) -> Result<()> {
        if self.is_exporting() {
            return Err(anyhow!("Export already in progress"));
        }
        
        // Validate input
        if !params.input_path.exists() {
            return Err(anyhow!("Input file does not exist: {:?}", params.input_path));
        }
        
        if params.duration_ms == 0 {
            return Err(anyhow!("Duration must be greater than 0"));
        }
        
        // Ensure output directory exists
        if !params.output_dir.exists() {
            std::fs::create_dir_all(&params.output_dir)?;
        }
        
        // Get next sequence number
        let sequence = get_next_export_sequence(&params.output_dir)?;
        let filename = generate_export_filename(sequence, params.duration_seconds());
        let output_path = params.output_dir.join(&filename);
        
        info!("Starting export: {:?} -> {:?}", params.input_path, output_path);
        info!("Start: {}ms, Duration: {}ms", params.start_ms, params.duration_ms);
        
        // Set status to preparing
        if let Ok(mut status) = self.status.lock() {
            *status = ExportStatus::Preparing;
        }
        
        let status = Arc::clone(&self.status);
        let params_clone = params.clone();
        let output_path_clone = output_path.clone();
        
        // Spawn export thread
        let handle = thread::spawn(move || {
            let result = run_export(&params_clone, &output_path_clone, &status);
            
            if let Ok(mut status_lock) = status.lock() {
                match result {
                    Ok(()) => {
                        *status_lock = ExportStatus::Completed { 
                            output_path: output_path_clone 
                        };
                        info!("Export completed successfully");
                    }
                    Err(e) => {
                        let error_msg = e.to_string();
                        error!("Export failed: {}", error_msg);
                        *status_lock = ExportStatus::Failed { error: error_msg };
                    }
                }
            }
        });
        
        self.export_thread = Some(handle);
        Ok(())
    }
    
    /// Reset status to idle
    pub fn reset(&mut self) {
        if !self.is_exporting() {
            if let Ok(mut status) = self.status.lock() {
                *status = ExportStatus::Idle;
            }
        }
    }
}

/// Run the actual export using FFmpeg
fn run_export(
    params: &ExportParams, 
    output_path: &Path,
    status: &Arc<Mutex<ExportStatus>>
) -> Result<()> {
    let input_str = params.input_path.to_str()
        .ok_or_else(|| anyhow!("Invalid input path"))?;
    let output_str = output_path.to_str()
        .ok_or_else(|| anyhow!("Invalid output path"))?;
    
    // Format start time and duration for FFmpeg
    let start_time = format!("{:.3}", params.start_seconds());
    let duration = format!("{:.3}", params.duration_seconds());
    
    // Update status
    if let Ok(mut s) = status.lock() {
        *s = ExportStatus::Exporting { progress: 0.0 };
    }
    
    // Build FFmpeg command
    // Using -c copy for fast, lossless trim when possible
    // Fall back to re-encoding if copy doesn't work
    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-y",                           // Overwrite output
        "-ss", &start_time,             // Seek to start (before input for fast seek)
        "-i", input_str,                // Input file
        "-t", &duration,                // Duration
        "-c", "copy",                   // Copy codec (fast, no re-encoding)
        "-avoid_negative_ts", "make_zero",
        "-map", "0",                    // Map all streams
        "-progress", "pipe:1",          // Progress to stdout
        "-loglevel", "error",           // Only errors to stderr
        output_str,                     // Output file
    ]);
    
    info!("Running FFmpeg: {:?}", cmd);
    
    let mut child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| anyhow!("Failed to start FFmpeg: {}", e))?;
    
    // Read progress from stdout
    if let Some(stdout) = child.stdout.take() {
        let reader = BufReader::new(stdout);
        let duration_us = (params.duration_ms * 1000) as f64; // Convert to microseconds
        
        for line in reader.lines().flatten() {
            // Parse progress output
            if line.starts_with("out_time_us=") {
                if let Ok(time_us) = line.trim_start_matches("out_time_us=").parse::<f64>() {
                    let progress = (time_us / duration_us).clamp(0.0, 1.0) as f32;
                    if let Ok(mut s) = status.lock() {
                        *s = ExportStatus::Exporting { progress };
                    }
                }
            }
        }
    }
    
    // Wait for FFmpeg to finish
    let output = child.wait_with_output()
        .map_err(|e| anyhow!("Failed to wait for FFmpeg: {}", e))?;
    
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        
        // If copy failed, try re-encoding
        if stderr.contains("could not find codec") || stderr.contains("Invalid data") {
            info!("Copy failed, trying re-encoding...");
            return run_export_reencode(params, output_path, status);
        }
        
        return Err(anyhow!("FFmpeg failed: {}", stderr));
    }
    
    // Verify output file exists and has content
    if !output_path.exists() {
        return Err(anyhow!("Output file was not created"));
    }
    
    let metadata = std::fs::metadata(output_path)?;
    if metadata.len() == 0 {
        std::fs::remove_file(output_path)?;
        return Err(anyhow!("Output file is empty"));
    }
    
    Ok(())
}

/// Run export with re-encoding (slower but more compatible)
fn run_export_reencode(
    params: &ExportParams, 
    output_path: &Path,
    status: &Arc<Mutex<ExportStatus>>
) -> Result<()> {
    let input_str = params.input_path.to_str()
        .ok_or_else(|| anyhow!("Invalid input path"))?;
    let output_str = output_path.to_str()
        .ok_or_else(|| anyhow!("Invalid output path"))?;
    
    let start_time = format!("{:.3}", params.start_seconds());
    let duration = format!("{:.3}", params.duration_seconds());
    
    // Use H.264 encoding with hardware acceleration if available
    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-y",
        "-ss", &start_time,
        "-i", input_str,
        "-t", &duration,
        "-c:v", "libx264",              // H.264 codec
        "-preset", "fast",              // Encoding speed preset
        "-crf", "18",                   // Quality (lower = better)
        "-c:a", "aac",                  // AAC audio
        "-b:a", "192k",                 // Audio bitrate
        "-progress", "pipe:1",
        "-loglevel", "error",
        output_str,
    ]);
    
    info!("Running FFmpeg (re-encode): {:?}", cmd);
    
    let mut child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| anyhow!("Failed to start FFmpeg: {}", e))?;
    
    // Read progress
    if let Some(stdout) = child.stdout.take() {
        let reader = BufReader::new(stdout);
        let duration_us = (params.duration_ms * 1000) as f64;
        
        for line in reader.lines().flatten() {
            if line.starts_with("out_time_us=") {
                if let Ok(time_us) = line.trim_start_matches("out_time_us=").parse::<f64>() {
                    let progress = (time_us / duration_us).clamp(0.0, 1.0) as f32;
                    if let Ok(mut s) = status.lock() {
                        *s = ExportStatus::Exporting { progress };
                    }
                }
            }
        }
    }
    
    let output = child.wait_with_output()
        .map_err(|e| anyhow!("Failed to wait for FFmpeg: {}", e))?;
    
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!("FFmpeg re-encode failed: {}", stderr));
    }
    
    Ok(())
}
