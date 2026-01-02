//! Video player using FFmpeg for frame extraction

use std::process::{Command, Stdio};
use std::time::Instant;
use anyhow::{Result, anyhow};
use tracing::{info, warn, debug};

use super::VideoInfo;

/// Playback state
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlaybackState {
    Stopped,
    Playing,
    Paused,
}

/// Video player state
pub struct VideoPlayer {
    /// Current video info
    pub video_info: Option<VideoInfo>,
    /// Current playback position in milliseconds
    pub position_ms: u64,
    /// Playback state
    pub state: PlaybackState,
    /// Playback speed multiplier
    pub speed: f64,
    /// Last frame update time
    last_update: Instant,
    /// Current frame data (RGB)
    current_frame: Option<Vec<u8>>,
    /// Frame width
    frame_width: u32,
    /// Frame height
    frame_height: u32,
    /// Frame needs update
    pub frame_dirty: bool,
}

impl Default for VideoPlayer {
    fn default() -> Self {
        Self::new()
    }
}

impl VideoPlayer {
    pub fn new() -> Self {
        Self {
            video_info: None,
            position_ms: 0,
            state: PlaybackState::Stopped,
            speed: 1.0,
            last_update: Instant::now(),
            current_frame: None,
            frame_width: 0,
            frame_height: 0,
            frame_dirty: true,
        }
    }
    
    /// Load a video file
    pub fn load(&mut self, info: VideoInfo) -> Result<()> {
        info!("Loading video: {:?}", info.path);
        
        self.video_info = Some(info);
        self.position_ms = 0;
        self.state = PlaybackState::Stopped;
        self.current_frame = None;
        self.frame_dirty = true;
        
        // Extract first frame
        self.extract_frame()?;
        
        Ok(())
    }
    
    /// Unload current video
    pub fn unload(&mut self) {
        self.video_info = None;
        self.position_ms = 0;
        self.state = PlaybackState::Stopped;
        self.current_frame = None;
        self.frame_width = 0;
        self.frame_height = 0;
        self.frame_dirty = true;
    }
    
    /// Check if a video is loaded
    pub fn is_loaded(&self) -> bool {
        self.video_info.is_some()
    }
    
    /// Get video duration in milliseconds
    pub fn duration_ms(&self) -> u64 {
        self.video_info.as_ref().map(|v| v.duration_ms).unwrap_or(0)
    }
    
    /// Play the video
    pub fn play(&mut self) {
        if self.video_info.is_some() {
            self.state = PlaybackState::Playing;
            self.last_update = Instant::now();
            info!("Playing video");
        }
    }
    
    /// Pause the video
    pub fn pause(&mut self) {
        self.state = PlaybackState::Paused;
        info!("Paused video");
    }
    
    /// Toggle play/pause
    pub fn toggle_play_pause(&mut self) {
        match self.state {
            PlaybackState::Playing => self.pause(),
            PlaybackState::Paused | PlaybackState::Stopped => self.play(),
        }
    }
    
    /// Stop and reset to beginning
    pub fn stop(&mut self) {
        self.state = PlaybackState::Stopped;
        self.position_ms = 0;
        self.frame_dirty = true;
        info!("Stopped video");
    }
    
    /// Seek to a specific position (in milliseconds)
    pub fn seek(&mut self, position_ms: u64) {
        let duration = self.duration_ms();
        self.position_ms = position_ms.min(duration);
        self.frame_dirty = true;
        debug!("Seeking to {}ms", self.position_ms);
    }
    
    /// Seek to a position as a fraction (0.0 to 1.0)
    pub fn seek_fraction(&mut self, fraction: f64) {
        let duration = self.duration_ms();
        let position = (fraction * duration as f64) as u64;
        self.seek(position);
    }
    
    /// Get current position as a fraction (0.0 to 1.0)
    pub fn position_fraction(&self) -> f64 {
        let duration = self.duration_ms();
        if duration == 0 {
            return 0.0;
        }
        self.position_ms as f64 / duration as f64
    }
    
    /// Set playback speed
    pub fn set_speed(&mut self, speed: f64) {
        self.speed = speed.clamp(0.25, 3.0);
        info!("Playback speed set to {}x", self.speed);
    }
    
    /// Update player state (call this every frame)
    pub fn update(&mut self) -> bool {
        if self.state != PlaybackState::Playing {
            return false;
        }
        
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_update);
        self.last_update = now;
        
        // Calculate how much time has passed (accounting for speed)
        let elapsed_ms = (elapsed.as_millis() as f64 * self.speed) as u64;
        self.position_ms = self.position_ms.saturating_add(elapsed_ms);
        
        // Check if we've reached the end
        let duration = self.duration_ms();
        if self.position_ms >= duration {
            self.position_ms = duration;
            self.state = PlaybackState::Stopped;
            info!("Video playback finished");
        }
        
        // Update frame periodically (e.g., every 100ms for performance)
        self.frame_dirty = true;
        true
    }
    
    /// Extract frame at current position
    pub fn extract_frame(&mut self) -> Result<()> {
        let video_info = match &self.video_info {
            Some(info) => info,
            None => return Ok(()),
        };
        
        if !self.frame_dirty {
            return Ok(());
        }
        
        let path_str = video_info.path.to_str()
            .ok_or_else(|| anyhow!("Invalid video path"))?;
        
        // Calculate timestamp
        let timestamp = self.position_ms as f64 / 1000.0;
        let timestamp_str = format!("{:.3}", timestamp);
        
        // Target size (scale down for performance)
        let target_width = 640;
        let target_height = (target_width as f64 * video_info.height as f64 / video_info.width as f64) as u32;
        
        debug!("Extracting frame at {}s", timestamp_str);
        
        // Use FFmpeg to extract a single frame
        let output = Command::new("ffmpeg")
            .args([
                "-ss", &timestamp_str,
                "-i", path_str,
                "-vframes", "1",
                "-f", "rawvideo",
                "-pix_fmt", "rgb24",
                "-s", &format!("{}x{}", target_width, target_height),
                "-loglevel", "error",
                "-"
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output();
        
        match output {
            Ok(output) => {
                if output.status.success() && !output.stdout.is_empty() {
                    self.current_frame = Some(output.stdout);
                    self.frame_width = target_width;
                    self.frame_height = target_height;
                    self.frame_dirty = false;
                } else {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    if !stderr.is_empty() {
                        debug!("FFmpeg stderr: {}", stderr);
                    }
                }
            }
            Err(e) => {
                warn!("Failed to extract frame: {}", e);
            }
        }
        
        Ok(())
    }
    
    /// Get current frame as RGB data
    pub fn get_frame(&self) -> Option<(&[u8], u32, u32)> {
        self.current_frame.as_ref().map(|data| {
            (data.as_slice(), self.frame_width, self.frame_height)
        })
    }
    
    /// Get frame dimensions
    pub fn frame_dimensions(&self) -> (u32, u32) {
        (self.frame_width, self.frame_height)
    }
}

/// Available playback speeds
pub const PLAYBACK_SPEEDS: &[(f64, &str)] = &[
    (0.25, "0.25x"),
    (0.5, "0.5x"),
    (0.75, "0.75x"),
    (1.0, "1x"),
    (1.25, "1.25x"),
    (1.5, "1.5x"),
    (2.0, "2x"),
    (2.5, "2.5x"),
    (3.0, "3x"),
];
