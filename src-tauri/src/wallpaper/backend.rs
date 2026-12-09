use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WallpaperItem {
    pub id: String,
    pub title: String,
    pub file_path: String,
    pub thumbnail_path: String,
    #[serde(default)]
    pub thumbnail_data: Option<String>,
    #[serde(default)]
    pub cached_qualities: Vec<u32>,
    pub duration_secs: f64,
    pub resolution: String,
    pub format: String,
    pub is_workshop: bool,
    pub workshop_id: Option<String>,
}

pub fn encode_thumbnail_base64(path: &Path) -> Option<String> {
    if let Ok(bytes) = std::fs::read(path) {
        if bytes.is_empty() {
            return None;
        }
        use base64::Engine;
        let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
        let mime = if path.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("png")).unwrap_or(false) {
            "image/png"
        } else {
            "image/jpeg"
        };
        Some(format!("data:{};base64,{}", mime, encoded))
    } else {
        None
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u32)]
pub enum FillMode {
    Stretch = 0,
    Fit = 1,
    Crop = 2,
    Center = 3,
}

impl From<u32> for FillMode {
    fn from(val: u32) -> Self {
        match val {
            0 => Self::Stretch,
            1 => Self::Fit,
            2 => Self::Crop,
            3 => Self::Center,
            _ => Self::Crop,
        }
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u32)]
pub enum PausePolicy {
    AlwaysPlay = 0,
    FullscreenGameOrApp = 1,
    MaximizedWindow = 2,
    AnyWindowFocused = 3,
    BatteryPower = 4,
}

impl From<u32> for PausePolicy {
    fn from(val: u32) -> Self {
        match val {
            0 => Self::AlwaysPlay,
            1 => Self::FullscreenGameOrApp,
            2 => Self::MaximizedWindow,
            3 => Self::AnyWindowFocused,
            4 => Self::BatteryPower,
            _ => Self::FullscreenGameOrApp,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PlaybackSettings {
    pub volume: u32,
    pub is_muted: bool,
    pub speed: f32,
    pub is_paused: bool,
    pub pause_on_fullscreen: bool,
    pub pause_policy: u32, // 0: Always Play, 1: Fullscreen Game/App, 2: Maximized Window, 3: Any Window Focused, 4: Battery
    pub fill_mode: u32,    // 0: Stretch, 1: Keep Aspect / Fit, 2: Crop / Zoom / Expand, 3: Center
    pub pan_x: f32,        // -1.0 to 1.0 (Horizontal position offset)
    pub pan_y: f32,        // -1.0 to 1.0 (Vertical position offset)
    pub quality_level: u32, // 1: HD or lower, 2: FULLHD, 3: 2K, 4: 4K, 5: Native Source
    pub target_fps: u32,    // 0: Source/Native, 15, 24, 30, 60
    pub hardware_accel: bool,
    pub inactive_black_screen: bool,
    pub inactive_blur: bool,
    pub blur_strength: u32,
    pub restart_on_resume: bool,
    pub start_minimized: bool,
    pub pause_per_monitor: bool, // true: individual monitor, false: all monitors (everyone)
    pub pause_detection_mode: String, // "individual", "main", "all"
    pub main_display_id: i32,    // ID of the designated main display source
    pub debug_enabled: bool,     // Show on-screen desktop debug overlay and print logs
}

impl Default for PlaybackSettings {
    fn default() -> Self {
        Self {
            volume: 0,
            is_muted: true,
            speed: 1.0,
            is_paused: false,
            pause_on_fullscreen: false,
            pause_policy: 0,
            fill_mode: 2,
            pan_x: 0.0,
            pan_y: 0.0,
            quality_level: 5,
            target_fps: 30,
            hardware_accel: true,
            inactive_black_screen: false,
            inactive_blur: false,
            blur_strength: 32,
            restart_on_resume: false,
            start_minimized: false,
            pause_per_monitor: true,
            pause_detection_mode: "individual".to_string(),
            main_display_id: 0,
            debug_enabled: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenInfo {
    pub id: i32,
    pub name: String,
    pub resolution: String,
    pub current_wallpaper: Option<String>,
    #[serde(default)]
    pub is_main: bool,
    #[serde(default = "default_scale")]
    pub scale: f64,
}

fn default_scale() -> f64 {
    1.0
}

pub trait WallpaperBackend: Send + Sync {
    fn name(&self) -> &'static str;
    fn is_available(&self) -> bool;
    fn apply(&self, wallpaper: &WallpaperItem, screen: Option<i32>, settings: &PlaybackSettings) -> Result<(), String>;
    fn update_settings(&self, settings: &PlaybackSettings) -> Result<(), String> {
        let _ = settings;
        Ok(())
    }
    fn pause(&self, screen: Option<i32>, settings: &PlaybackSettings) -> Result<(), String>;
    fn resume(&self, screen: Option<i32>, settings: &PlaybackSettings, wallpaper: Option<&WallpaperItem>) -> Result<(), String>;
    fn set_volume(&self, volume: u32, muted: bool) -> Result<(), String>;
    fn set_speed(&self, speed: f32) -> Result<(), String>;
    fn set_geometry(&self, fill_mode: u32, pan_x: f32, pan_y: f32) -> Result<(), String> {
        let _ = (fill_mode, pan_x, pan_y);
        Ok(())
    }
    fn stop(&self, screen: Option<i32>, settings: &PlaybackSettings) -> Result<(), String>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DesktopWallpaperBackup {
    pub screen: i32,
    pub plugin: String,
    pub config: std::collections::HashMap<String, String>,
}
