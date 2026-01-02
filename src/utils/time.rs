//! Time formatting and parsing utilities

use anyhow::{Result, anyhow};
use regex::Regex;

/// Format milliseconds to display string (MM:SS or HH:MM:SS)
pub fn format_duration(ms: u64) -> String {
    let total_seconds = ms / 1000;
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;
    
    if hours > 0 {
        format!("{:02}:{:02}:{:02}", hours, minutes, seconds)
    } else {
        format!("{:02}:{:02}", minutes, seconds)
    }
}

/// Format milliseconds to display string with milliseconds (MM:SS.ms or HH:MM:SS.ms)
pub fn format_duration_with_ms(ms: u64) -> String {
    let total_seconds = ms / 1000;
    let millis = (ms % 1000) / 10; // Show centiseconds
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;
    
    if hours > 0 {
        format!("{:02}:{:02}:{:02}.{:02}", hours, minutes, seconds, millis)
    } else {
        format!("{:02}:{:02}.{:02}", minutes, seconds, millis)
    }
}

/// Parse time string to milliseconds
/// Supports formats: MM:SS.ms, HH:MM:SS.ms, SS.ms, or just seconds
pub fn parse_time_string(time_str: &str) -> Result<u64> {
    let time_str = time_str.trim();
    
    // Try to parse as plain seconds (e.g., "5.5" or "30")
    if let Ok(seconds) = time_str.parse::<f64>() {
        return Ok((seconds * 1000.0) as u64);
    }
    
    // Regex for HH:MM:SS.ms or MM:SS.ms format
    let re_full = Regex::new(r"^(\d{1,2}):(\d{2}):(\d{2})\.(\d{1,3})$")?;
    let re_short = Regex::new(r"^(\d{1,2}):(\d{2})\.(\d{1,3})$")?;
    let re_no_ms_full = Regex::new(r"^(\d{1,2}):(\d{2}):(\d{2})$")?;
    let re_no_ms_short = Regex::new(r"^(\d{1,2}):(\d{2})$")?;
    
    // HH:MM:SS.ms format
    if let Some(caps) = re_full.captures(time_str) {
        let hours: u64 = caps.get(1).map_or(0, |m| m.as_str().parse().unwrap_or(0));
        let minutes: u64 = caps.get(2).map_or(0, |m| m.as_str().parse().unwrap_or(0));
        let seconds: u64 = caps.get(3).map_or(0, |m| m.as_str().parse().unwrap_or(0));
        let ms_str = caps.get(4).map_or("0", |m| m.as_str());
        let ms = parse_milliseconds(ms_str);
        
        return Ok(hours * 3600000 + minutes * 60000 + seconds * 1000 + ms);
    }
    
    // MM:SS.ms format
    if let Some(caps) = re_short.captures(time_str) {
        let minutes: u64 = caps.get(1).map_or(0, |m| m.as_str().parse().unwrap_or(0));
        let seconds: u64 = caps.get(2).map_or(0, |m| m.as_str().parse().unwrap_or(0));
        let ms_str = caps.get(3).map_or("0", |m| m.as_str());
        let ms = parse_milliseconds(ms_str);
        
        return Ok(minutes * 60000 + seconds * 1000 + ms);
    }
    
    // HH:MM:SS format (no milliseconds)
    if let Some(caps) = re_no_ms_full.captures(time_str) {
        let hours: u64 = caps.get(1).map_or(0, |m| m.as_str().parse().unwrap_or(0));
        let minutes: u64 = caps.get(2).map_or(0, |m| m.as_str().parse().unwrap_or(0));
        let seconds: u64 = caps.get(3).map_or(0, |m| m.as_str().parse().unwrap_or(0));
        
        return Ok(hours * 3600000 + minutes * 60000 + seconds * 1000);
    }
    
    // MM:SS format (no milliseconds)
    if let Some(caps) = re_no_ms_short.captures(time_str) {
        let minutes: u64 = caps.get(1).map_or(0, |m| m.as_str().parse().unwrap_or(0));
        let seconds: u64 = caps.get(2).map_or(0, |m| m.as_str().parse().unwrap_or(0));
        
        return Ok(minutes * 60000 + seconds * 1000);
    }
    
    Err(anyhow!("Invalid time format: '{}'. Use MM:SS.ms, HH:MM:SS.ms, or seconds", time_str))
}

/// Parse milliseconds string, handling different lengths (e.g., "5" -> 500, "50" -> 500, "500" -> 500)
fn parse_milliseconds(ms_str: &str) -> u64 {
    let ms_str = ms_str.trim();
    let len = ms_str.len();
    let value: u64 = ms_str.parse().unwrap_or(0);
    
    match len {
        1 => value * 100,  // "5" -> 500ms
        2 => value * 10,   // "50" -> 500ms
        _ => value,        // "500" -> 500ms
    }
}

/// Parse duration in seconds (e.g., "5.5" or "30")
pub fn parse_duration_seconds(duration_str: &str) -> Result<f64> {
    duration_str.trim().parse::<f64>()
        .map_err(|_| anyhow!("Invalid duration format: '{}'. Please enter a number in seconds", duration_str))
}

/// Convert milliseconds to seconds
pub fn ms_to_seconds(ms: u64) -> f64 {
    ms as f64 / 1000.0
}

/// Convert seconds to milliseconds
pub fn seconds_to_ms(seconds: f64) -> u64 {
    (seconds * 1000.0) as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_format_duration() {
        assert_eq!(format_duration(5000), "00:05");
        assert_eq!(format_duration(65000), "01:05");
        assert_eq!(format_duration(3665000), "01:01:05");
    }
    
    #[test]
    fn test_parse_time_string() {
        assert_eq!(parse_time_string("01:30.50").unwrap(), 90500);
        assert_eq!(parse_time_string("00:05.00").unwrap(), 5000);
        assert_eq!(parse_time_string("5.5").unwrap(), 5500);
        assert_eq!(parse_time_string("01:01:05.500").unwrap(), 3665500);
    }
}
