//! Video information extraction using FFprobe

use std::path::Path;
use std::process::Command;
use anyhow::{Result, anyhow};
use serde::Deserialize;
use tracing::{info, error};

/// Video metadata information
#[derive(Debug, Clone)]
pub struct VideoInfo {
    pub path: std::path::PathBuf,
    pub duration_ms: u64,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub codec: String,
}

impl VideoInfo {
    /// Get duration in seconds
    pub fn duration_seconds(&self) -> f64 {
        self.duration_ms as f64 / 1000.0
    }
    
    /// Get filename without path
    pub fn filename(&self) -> String {
        self.path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Unknown".to_string())
    }
}

/// FFprobe JSON output structure
#[derive(Debug, Deserialize)]
struct FFprobeOutput {
    streams: Vec<FFprobeStream>,
    format: FFprobeFormat,
}

#[derive(Debug, Deserialize)]
struct FFprobeStream {
    codec_type: String,
    codec_name: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    r_frame_rate: Option<String>,
    avg_frame_rate: Option<String>,
    duration: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FFprobeFormat {
    duration: Option<String>,
    filename: String,
}

/// Get video information using FFprobe
pub fn get_video_info(path: &Path) -> Result<VideoInfo> {
    if !path.exists() {
        return Err(anyhow!("Video file does not exist: {:?}", path));
    }
    
    let path_str = path.to_str().ok_or_else(|| anyhow!("Invalid path"))?;
    
    info!("Getting video info for: {:?}", path);
    
    // Run ffprobe command
    let output = Command::new("ffprobe")
        .args([
            "-v", "quiet",
            "-print_format", "json",
            "-show_format",
            "-show_streams",
            path_str,
        ])
        .output()
        .map_err(|e| anyhow!("Failed to run ffprobe: {}. Is FFmpeg installed?", e))?;
    
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        error!("FFprobe failed: {}", stderr);
        return Err(anyhow!("FFprobe failed: {}", stderr));
    }
    
    let stdout = String::from_utf8_lossy(&output.stdout);
    
    // Parse JSON output
    let probe_output: FFprobeOutput = serde_json::from_str(&stdout)
        .map_err(|e| anyhow!("Failed to parse ffprobe output: {}", e))?;
    
    // Find video stream
    let video_stream = probe_output
        .streams
        .iter()
        .find(|s| s.codec_type == "video")
        .ok_or_else(|| anyhow!("No video stream found in file"))?;
    
    // Parse duration (prefer format duration, fallback to stream duration)
    let duration_str = probe_output
        .format
        .duration
        .as_ref()
        .or(video_stream.duration.as_ref())
        .ok_or_else(|| anyhow!("Could not determine video duration"))?;
    
    let duration_seconds: f64 = duration_str
        .parse()
        .map_err(|e| anyhow!("Failed to parse duration '{}': {}", duration_str, e))?;
    
    let duration_ms = (duration_seconds * 1000.0) as u64;
    
    // Parse frame rate
    let fps = parse_frame_rate(
        video_stream.r_frame_rate.as_deref()
            .or(video_stream.avg_frame_rate.as_deref())
            .unwrap_or("30/1")
    );
    
    let info = VideoInfo {
        path: path.to_path_buf(),
        duration_ms,
        width: video_stream.width.unwrap_or(0),
        height: video_stream.height.unwrap_or(0),
        fps,
        codec: video_stream.codec_name.clone().unwrap_or_else(|| "unknown".to_string()),
    };
    
    info!("Video info: {:?}", info);
    
    Ok(info)
}

/// Parse frame rate string like "30/1" or "29.97" to f64
fn parse_frame_rate(fps_str: &str) -> f64 {
    if fps_str.contains('/') {
        let parts: Vec<&str> = fps_str.split('/').collect();
        if parts.len() == 2 {
            let num: f64 = parts[0].parse().unwrap_or(30.0);
            let den: f64 = parts[1].parse().unwrap_or(1.0);
            if den != 0.0 {
                return num / den;
            }
        }
    }
    
    fps_str.parse().unwrap_or(30.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_parse_frame_rate() {
        assert!((parse_frame_rate("30/1") - 30.0).abs() < 0.01);
        assert!((parse_frame_rate("60000/1001") - 59.94).abs() < 0.01);
        assert!((parse_frame_rate("29.97") - 29.97).abs() < 0.01);
    }
}
