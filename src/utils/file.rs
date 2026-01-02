//! File operation utilities

use std::path::{Path, PathBuf};
use anyhow::{Result, anyhow};
use tracing::{info, warn};

/// Video file extensions we support
const VIDEO_EXTENSIONS: &[&str] = &["mp4", "MP4"];

/// Check if a file is a supported video file
pub fn is_video_file(path: &Path) -> bool {
    if let Some(ext) = path.extension() {
        if let Some(ext_str) = ext.to_str() {
            return VIDEO_EXTENSIONS.contains(&ext_str);
        }
    }
    false
}

/// Scan a directory for video files (non-recursive)
pub fn scan_directory_for_videos(dir: &Path) -> Result<Vec<PathBuf>> {
    if !dir.is_dir() {
        return Err(anyhow!("Path is not a directory: {:?}", dir));
    }
    
    let mut videos = Vec::new();
    
    match std::fs::read_dir(dir) {
        Ok(entries) => {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() && is_video_file(&path) {
                    info!("Found video file: {:?}", path);
                    videos.push(path);
                }
            }
        }
        Err(e) => {
            warn!("Failed to read directory {:?}: {}", dir, e);
            return Err(anyhow!("Failed to read directory: {}", e));
        }
    }
    
    // Sort by filename
    videos.sort_by(|a, b| {
        a.file_name()
            .unwrap_or_default()
            .cmp(b.file_name().unwrap_or_default())
    });
    
    info!("Found {} video files in {:?}", videos.len(), dir);
    Ok(videos)
}

/// Get the next export sequence number by scanning the export directory
pub fn get_next_export_sequence(export_dir: &Path) -> Result<u32> {
    let mut max_sequence = 0;
    
    if !export_dir.exists() {
        return Ok(1);
    }
    
    match std::fs::read_dir(export_dir) {
        Ok(entries) => {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    if let Some(filename) = path.file_name() {
                        if let Some(filename_str) = filename.to_str() {
                            // Parse filename like "1_5s.mp4" or "23_30s.mp4"
                            if let Some(seq) = parse_export_sequence(filename_str) {
                                if seq > max_sequence {
                                    max_sequence = seq;
                                }
                            }
                        }
                    }
                }
            }
        }
        Err(e) => {
            warn!("Failed to read export directory {:?}: {}", export_dir, e);
        }
    }
    
    Ok(max_sequence + 1)
}

/// Parse export sequence number from filename (e.g., "1_5s.mp4" -> 1)
fn parse_export_sequence(filename: &str) -> Option<u32> {
    // Expected format: {sequence}_{duration}s.mp4
    let parts: Vec<&str> = filename.split('_').collect();
    if parts.is_empty() {
        return None;
    }
    
    parts[0].parse::<u32>().ok()
}

/// Generate export filename based on sequence and duration
pub fn generate_export_filename(sequence: u32, duration_seconds: f64) -> String {
    let duration_rounded = duration_seconds.round() as u32;
    format!("{}_{duration_rounded}s.mp4", sequence)
}

/// Get file name from path (without directory)
pub fn get_filename(path: &Path) -> String {
    path.file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "Unknown".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_is_video_file() {
        assert!(is_video_file(Path::new("test.mp4")));
        assert!(is_video_file(Path::new("test.MP4")));
        assert!(!is_video_file(Path::new("test.txt")));
        assert!(!is_video_file(Path::new("test.avi")));
    }
    
    #[test]
    fn test_parse_export_sequence() {
        assert_eq!(parse_export_sequence("1_5s.mp4"), Some(1));
        assert_eq!(parse_export_sequence("23_30s.mp4"), Some(23));
        assert_eq!(parse_export_sequence("invalid.mp4"), None);
    }
    
    #[test]
    fn test_generate_export_filename() {
        assert_eq!(generate_export_filename(1, 5.3), "1_5s.mp4");
        assert_eq!(generate_export_filename(2, 30.7), "2_31s.mp4");
    }
}
