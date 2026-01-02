//! Video player panel UI component

use egui::{self, Ui, Color32, RichText, TextureHandle, ColorImage, TextureOptions};

use crate::video::{VideoPlayer, PlaybackState, PLAYBACK_SPEEDS};
use crate::utils::format_duration_with_ms;

/// Render the player panel with video display and controls
pub fn render_player_panel(
    ui: &mut Ui,
    player: &mut VideoPlayer,
    video_texture: &mut Option<TextureHandle>,
    ctx: &egui::Context,
) {
    // Video display area
    let available_size = ui.available_size();
    let video_height = (available_size.y - 120.0).max(200.0);
    
    ui.vertical(|ui| {
        // Video frame display
        egui::Frame::none()
            .fill(Color32::BLACK)
            .show(ui, |ui| {
                ui.set_min_height(video_height);
                ui.set_min_width(available_size.x - 20.0);
                
                // Update texture from player frame
                if let Some((frame_data, width, height)) = player.get_frame() {
                    let expected_size = (width * height * 3) as usize;
                    if frame_data.len() == expected_size && width > 0 && height > 0 {
                        let image = ColorImage::from_rgb([width as usize, height as usize], frame_data);
                        
                        match video_texture {
                            Some(texture) => {
                                texture.set(image, TextureOptions::LINEAR);
                            }
                            None => {
                                *video_texture = Some(ctx.load_texture(
                                    "video_frame",
                                    image,
                                    TextureOptions::LINEAR
                                ));
                            }
                        }
                    }
                }
                
                // Display the texture
                if let Some(texture) = video_texture {
                    let tex_size = texture.size_vec2();
                    let aspect_ratio = tex_size.x / tex_size.y;
                    
                    let display_width = (video_height * aspect_ratio).min(available_size.x - 20.0);
                    let display_height = display_width / aspect_ratio;
                    
                    ui.centered_and_justified(|ui| {
                        ui.image((texture.id(), egui::vec2(display_width, display_height)));
                    });
                } else {
                    ui.centered_and_justified(|ui| {
                        ui.label(RichText::new("请选择视频").color(Color32::GRAY).size(20.0));
                    });
                }
            });
        
        ui.add_space(10.0);
        
        // Progress bar
        render_progress_bar(ui, player);
        
        ui.add_space(5.0);
        
        // Playback controls
        render_playback_controls(ui, player);
    });
    
    // Request repaint if playing
    if player.state == PlaybackState::Playing {
        ctx.request_repaint();
    }
}

/// Render the progress bar
fn render_progress_bar(ui: &mut Ui, player: &mut VideoPlayer) {
    let duration = player.duration_ms();
    let position = player.position_ms;
    
    ui.horizontal(|ui| {
        // Current time
        ui.label(format_duration_with_ms(position));
        
        // Progress slider
        let mut fraction = player.position_fraction();
        let slider_response = ui.add(
            egui::Slider::new(&mut fraction, 0.0..=1.0)
                .show_value(false)
                .trailing_fill(true)
        );
        
        if slider_response.changed() {
            player.seek_fraction(fraction);
        }
        
        // If dragging, pause playback
        if slider_response.dragged() {
            if player.state == PlaybackState::Playing {
                player.pause();
            }
        }
        
        // Total time
        ui.label(format_duration_with_ms(duration));
    });
}

/// Render playback control buttons
fn render_playback_controls(ui: &mut Ui, player: &mut VideoPlayer) {
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        
        // Stop button
        if ui.button("⏹ 停止").clicked() {
            player.stop();
        }
        
        // Play/Pause button
        let play_pause_text = match player.state {
            PlaybackState::Playing => "⏸ 暂停",
            _ => "▶ 播放",
        };
        
        let play_button = egui::Button::new(RichText::new(play_pause_text).size(16.0));
        if ui.add_enabled(player.is_loaded(), play_button).clicked() {
            player.toggle_play_pause();
        }
        
        ui.add_space(20.0);
        
        // Speed selector
        ui.label("速度:");
        
        let current_speed_label = PLAYBACK_SPEEDS
            .iter()
            .find(|(s, _)| (*s - player.speed).abs() < 0.01)
            .map(|(_, label)| *label)
            .unwrap_or("1x");
        
        egui::ComboBox::from_id_salt("speed_selector")
            .selected_text(current_speed_label)
            .width(70.0)
            .show_ui(ui, |ui| {
                for (speed, label) in PLAYBACK_SPEEDS {
                    if ui.selectable_label(
                        (player.speed - speed).abs() < 0.01,
                        *label
                    ).clicked() {
                        player.set_speed(*speed);
                    }
                }
            });
        
        ui.add_space(20.0);
        
        // Current video info
        if let Some(info) = &player.video_info {
            ui.label(RichText::new(format!(
                "📹 {} | {}x{} | {:.1}fps",
                info.codec.to_uppercase(),
                info.width,
                info.height,
                info.fps
            )).small().color(Color32::GRAY));
        }
    });
}
