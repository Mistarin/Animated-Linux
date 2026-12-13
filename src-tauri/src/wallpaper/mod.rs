// Copyright (C) 2026 Animated Linux Contributors
// GPL-3.0-or-later

pub mod backend;
pub mod kde_plasma;
pub mod kde_mpv;
pub mod mpv_engine;
pub mod plasma_dbus;

use backend::{DesktopWallpaperBackup, PlaybackSettings, WallpaperBackend, WallpaperItem};
use kde_plasma::KdePlasmaBackend;
use kde_mpv::KdePlasmaMpvBackend;
use mpv_engine::MpvBackend;
use crate::new_host_command;
use std::sync::Mutex;
use std::path::{Path, PathBuf};

fn atomic_write(path: &Path, content: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp_name = format!(
        ".{}.{}.tmp",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("file"),
        std::process::id()
    );
    let tmp_path = path.with_file_name(tmp_name);
    std::fs::write(&tmp_path, content)?;
    std::fs::rename(&tmp_path, path)
}

pub fn resolve_app_storage_dir() -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut check = Some(cwd.as_path());
    while let Some(dir) = check {
        if dir.join("setup").exists() || (dir.join("package.json").exists() && dir.join("src-tauri").exists()) {
            let app_wp = dir.join("wallpapers");
            let _ = std::fs::create_dir_all(&app_wp);
            let _ = std::fs::create_dir_all(app_wp.join("thumbnails"));
            return app_wp;
        }
        check = dir.parent();
    }

    if let Ok(exe) = std::env::current_exe() {
        let mut check_exe = exe.parent();
        while let Some(dir) = check_exe {
            if dir.join("setup").exists() || (dir.join("package.json").exists() && dir.join("src-tauri").exists()) {
                let app_wp = dir.join("wallpapers");
                let _ = std::fs::create_dir_all(&app_wp);
                let _ = std::fs::create_dir_all(app_wp.join("thumbnails"));
                return app_wp;
            }
            check_exe = dir.parent();
        }
    }

    let local_dir = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
    let default_dir = local_dir.join("animated-linux").join("wallpapers");
    let legacy_dir = local_dir.join("aetherpaper").join("wallpapers");

    if !default_dir.exists() && legacy_dir.exists() {
        let _ = std::fs::create_dir_all(&default_dir);
        let _ = std::fs::create_dir_all(default_dir.join("thumbnails"));
        if let Ok(entries) = std::fs::read_dir(&legacy_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() {
                    if let Some(name) = p.file_name() {
                        let _ = std::fs::copy(&p, default_dir.join(name));
                    }
                }
            }
        }
        let legacy_thumbs = legacy_dir.join("thumbnails");
        if legacy_thumbs.exists() {
            if let Ok(entries) = std::fs::read_dir(&legacy_thumbs) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.is_file() {
                        if let Some(name) = p.file_name() {
                            let _ = std::fs::copy(&p, default_dir.join("thumbnails").join(name));
                        }
                    }
                }
            }
        }
    }

    let _ = std::fs::create_dir_all(&default_dir);
    let _ = std::fs::create_dir_all(default_dir.join("thumbnails"));
    default_dir
}

pub struct WallpaperManager {
    plasma_backend: KdePlasmaBackend,
    plasma_mpv_backend: KdePlasmaMpvBackend,
    mpv_backend: MpvBackend,
    active_backend_type: Mutex<String>,
    pub current_settings: Mutex<PlaybackSettings>,
    pub active_wallpaper: Mutex<Option<WallpaperItem>>,
    storage_dir: PathBuf,
    library_path: PathBuf,
    settings_path: PathBuf,
}

impl WallpaperManager {
    pub fn new() -> Self {
        let storage_dir = resolve_app_storage_dir();
        Self::new_in_dir(storage_dir, true)
    }

    /// Creates the manager without running synchronous plugin patching so the tray icon can appear immediately.
    pub fn new_deferred() -> Self {
        let storage_dir = resolve_app_storage_dir();
        Self::new_in_dir(storage_dir, false)
    }

    pub fn ensure_plugins_patched() {
        KdePlasmaBackend::ensure_local_patch();
        KdePlasmaMpvBackend::ensure_local_patch();
    }

    fn new_in_dir(storage_dir: PathBuf, patch_plugins: bool) -> Self {
        let _ = std::fs::create_dir_all(&storage_dir);
        let _ = std::fs::create_dir_all(storage_dir.join("thumbnails"));
        let library_path = storage_dir.join("library.json");
        let settings_path = storage_dir.join("settings.json");

        // Migrate legacy ~/.config/aetherpaper/library.json if present.
        if patch_plugins && !library_path.exists() {
            if let Some(config_dir) = dirs::config_dir() {
                let legacy_lib = config_dir.join("aetherpaper").join("library.json");
                if legacy_lib.exists() {
                    if let Ok(content) = std::fs::read_to_string(&legacy_lib) {
                        if let Ok(mut items) = serde_json::from_str::<Vec<WallpaperItem>>(&content) {
                            for item in &mut items {
                                let old_video = PathBuf::from(&item.file_path);
                                if old_video.exists() {
                                    if let Some(file_name) = old_video.file_name() {
                                        let new_video = storage_dir.join(file_name);
                                        let _ = std::fs::copy(&old_video, &new_video);
                                        item.file_path = new_video.to_string_lossy().to_string();
                                    }
                                }
                                let old_thumb = PathBuf::from(&item.thumbnail_path);
                                if old_thumb.exists() {
                                    if let Some(file_name) = old_thumb.file_name() {
                                        let new_thumb = storage_dir.join("thumbnails").join(file_name);
                                        let _ = std::fs::copy(&old_thumb, &new_thumb);
                                        item.thumbnail_path = new_thumb.to_string_lossy().to_string();
                                    }
                                }
                            }
                            if let Ok(json) = serde_json::to_string_pretty(&items) {
                                let _ = atomic_write(&library_path, &json);
                            }
                        }
                    }
                }
            }
        }

        let active_path = storage_dir.join("active.json");
        let restored_active: Option<WallpaperItem> = if active_path.exists() {
            std::fs::read_to_string(&active_path)
                .ok()
                .and_then(|c| serde_json::from_str::<WallpaperItem>(&c).ok())
                .and_then(|mut wp| {
                    if wp.thumbnail_data.is_none() {
                        wp.thumbnail_data = backend::encode_thumbnail_base64(Path::new(&wp.thumbnail_path));
                    }
                    if Path::new(&wp.file_path).exists() {
                        Some(wp)
                    } else {
                        let original_path = storage_dir.join(format!("{}.{}", wp.id, wp.format));
                        let nested_path = storage_dir.join("wallpapers").join(format!("{}.{}", wp.id, wp.format));
                        if original_path.exists() {
                            wp.file_path = original_path.to_string_lossy().to_string();
                            Some(wp)
                        } else if nested_path.exists() {
                            wp.file_path = nested_path.to_string_lossy().to_string();
                            Some(wp)
                        } else {
                            let _ = std::fs::remove_file(&active_path);
                            None
                        }
                    }
                })
        } else {
            None
        };

        let backend_path = storage_dir.join("backend.json");
        let initial_backend = if let Ok(s) = std::fs::read_to_string(&backend_path) {
            let t = s.trim().to_lowercase();
            if t == "kde_mpv" || t == "plasma_mpv" {
                "kde_mpv".to_string()
            } else if t == "mpv" || t == "mpvpaper" {
                "mpv".to_string()
            } else {
                "kde".to_string()
            }
        } else {
            "kde".to_string()
        };

        let initial_settings = if settings_path.exists() {
            match std::fs::read_to_string(&settings_path)
                .ok()
                .and_then(|c| serde_json::from_str::<PlaybackSettings>(&c).ok())
            {
                Some(mut s) => {
                    s.blur_strength = s.blur_strength.clamp(1, 64);
                    s.quality_level = s.quality_level.clamp(1, 5);
                    s
                }
                None => PlaybackSettings::default(),
            }
        } else {
            PlaybackSettings::default()
        };

        let plasma_backend = if patch_plugins {
            KdePlasmaBackend::new()
        } else {
            KdePlasmaBackend
        };
        let plasma_mpv_backend = if patch_plugins {
            KdePlasmaMpvBackend::new()
        } else {
            KdePlasmaMpvBackend
        };

        Self {
            plasma_backend,
            plasma_mpv_backend,
            mpv_backend: MpvBackend::new(),
            active_backend_type: Mutex::new(initial_backend),
            current_settings: Mutex::new(initial_settings),
            active_wallpaper: Mutex::new(restored_active),
            storage_dir,
            library_path,
            settings_path,
        }
    }

    pub fn get_storage_dir(&self) -> PathBuf {
        self.storage_dir.clone()
    }

    pub fn get_active_backend_type(&self) -> String {
        self.active_backend_type
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn get_active_backend(&self) -> &dyn WallpaperBackend {
        let b = self.active_backend_type.lock().unwrap_or_else(|e| e.into_inner());
        match b.as_str() {
            "kde_mpv" => {
                if self.plasma_mpv_backend.is_available() {
                    &self.plasma_mpv_backend
                } else if self.plasma_backend.is_available() {
                    &self.plasma_backend
                } else {
                    &self.mpv_backend
                }
            }
            "mpv" => {
                if self.mpv_backend.is_available() {
                    &self.mpv_backend
                } else if self.plasma_mpv_backend.is_available() {
                    &self.plasma_mpv_backend
                } else {
                    &self.plasma_backend
                }
            }
            _ => {
                if self.plasma_backend.is_available() {
                    &self.plasma_backend
                } else if self.plasma_mpv_backend.is_available() {
                    &self.plasma_mpv_backend
                } else {
                    &self.mpv_backend
                }
            }
        }
    }

    pub fn switch_backend(&self, target_backend: &str) -> Result<(), String> {
        let target_lower = target_backend.to_lowercase();
        let normalized = if target_lower == "kde_mpv" || target_lower.contains("plasma_mpv") {
            "kde_mpv"
        } else if target_lower == "mpv" || target_lower.contains("mpvpaper") || target_lower.contains("standalone") {
            "mpv"
        } else {
            "kde"
        };

        {
            let current = self.active_backend_type.lock().unwrap_or_else(|e| e.into_inner());
            if *current == normalized {
                return Ok(());
            }
        }

        let old_backend = self.get_active_backend();
        let settings_for_stop = self
            .current_settings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let _ = old_backend.stop(None, &settings_for_stop);

        {
            let mut lock = self.active_backend_type.lock().unwrap_or_else(|e| e.into_inner());
            *lock = normalized.to_string();
        }
        let _ = atomic_write(&self.storage_dir.join("backend.json"), normalized);

        let active = self.active_wallpaper.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(wallpaper) = active {
            let settings = self
                .current_settings
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            let new_backend = self.get_active_backend();
            new_backend.apply(&wallpaper, None, &settings)?;
        }

        Ok(())
    }

    pub fn save_settings(&self, settings: &PlaybackSettings) {
        if let Ok(json) = serde_json::to_string_pretty(settings) {
            let _ = atomic_write(&self.settings_path, &json);
        }
    }

    pub fn ensure_previous_wallpaper_cached(&self) {
        let backup_file = self.storage_dir.join("previous_wallpaper.json");
        if backup_file.exists() {
            return;
        }

        let script = r##"
var allDesktops = desktops();
var results = [];
for (var i = 0; i < allDesktops.length; i++) {
    var d = allDesktops[i];
    var plugin = d.wallpaperPlugin;
    if (plugin === "com.github.catsout.wallpaperEngineKde" || plugin === "luisbocanegra.smart.video.wallpaper.reborn" || plugin === "org.kde.color") {
        d.currentConfigGroup = Array("Wallpaper", "org.kde.image", "General");
        var img = d.readConfig("Image");
        var fill = d.readConfig("FillMode");
        var col = d.readConfig("Color");
        results.push({
            screen: d.screen,
            plugin: "org.kde.image",
            config: {
                "Image": img ? img : "",
                "FillMode": fill ? fill : "2",
                "Color": col ? col : "#000000"
            }
        });
    } else {
        d.currentConfigGroup = Array("Wallpaper", plugin, "General");
        var img = d.readConfig("Image");
        var fill = d.readConfig("FillMode");
        var col = d.readConfig("Color");
        results.push({
            screen: d.screen,
            plugin: plugin,
            config: {
                "Image": img ? img : "",
                "FillMode": fill ? fill : "",
                "Color": col ? col : ""
            }
        });
    }
}
print(JSON.stringify(results));
"##;

        if let Ok(stdout) = plasma_dbus::evaluate_script(script) {
            if !stdout.is_empty() {
                if let Ok(backups) = serde_json::from_str::<Vec<DesktopWallpaperBackup>>(&stdout) {
                    if !backups.is_empty() {
                        let serialized = serde_json::to_string_pretty(&backups).unwrap_or(stdout);
                        let _ = atomic_write(&backup_file, &serialized);
                    }
                }
            }
        }
    }

    pub fn apply_wallpaper(&self, wallpaper: WallpaperItem, screen: Option<i32>) -> Result<(), String> {
        self.ensure_previous_wallpaper_cached();

        let settings_clone = {
            let mut settings = self.current_settings.lock().unwrap_or_else(|e| e.into_inner());
            settings.is_paused = false;
            settings.clone()
        };
        self.save_settings(&settings_clone);

        let backend = self.get_active_backend();

        let mut effective_wp = wallpaper;
        if settings_clone.quality_level < 5 {
            let variant_file = self
                .storage_dir
                .join(format!("{}_q{}.mp4", effective_wp.id, settings_clone.quality_level));
            if variant_file.exists() {
                effective_wp.file_path = variant_file.to_string_lossy().to_string();
            }
        }

        backend.apply(&effective_wp, screen, &settings_clone)?;
        let mut save_item = effective_wp.clone();
        save_item.thumbnail_data = None;
        if let Ok(json) = serde_json::to_string(&save_item) {
            let _ = atomic_write(&self.storage_dir.join("active.json"), &json);
        }
        *self.active_wallpaper.lock().unwrap_or_else(|e| e.into_inner()) = Some(effective_wp);
        Ok(())
    }

    pub fn set_paused(&self, paused: bool) -> Result<(), String> {
        let settings_clone = {
            let mut settings = self.current_settings.lock().unwrap_or_else(|e| e.into_inner());
            settings.is_paused = paused;
            settings.clone()
        };
        self.save_settings(&settings_clone);

        let active_wp = self.active_wallpaper.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let backend = self.get_active_backend();
        if paused {
            backend.pause(None, &settings_clone)
        } else {
            backend.resume(None, &settings_clone, active_wp.as_ref())
        }
    }

    pub fn is_paused(&self) -> bool {
        self.current_settings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_paused
    }

    pub fn set_volume(&self, volume: u32, muted: bool) -> Result<(), String> {
        let updated = {
            let mut settings = self.current_settings.lock().unwrap_or_else(|e| e.into_inner());
            settings.volume = volume.min(100);
            settings.is_muted = muted;
            settings.clone()
        };
        self.save_settings(&updated);
        let backend = self.get_active_backend();
        backend.set_volume(updated.volume, muted)
    }

    pub fn set_speed(&self, speed: f32) -> Result<(), String> {
        let clamped = speed.clamp(0.1, 4.0);
        let updated = {
            let mut settings = self.current_settings.lock().unwrap_or_else(|e| e.into_inner());
            settings.speed = clamped;
            settings.clone()
        };
        self.save_settings(&updated);
        let backend = self.get_active_backend();
        backend.set_speed(clamped)
    }

    pub fn get_settings(&self) -> PlaybackSettings {
        self.current_settings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn get_start_minimized(&self) -> bool {
        self.current_settings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .start_minimized
    }

    pub fn set_start_minimized(&self, enable: bool) -> Result<bool, String> {
        let updated = {
            let mut settings = self.current_settings.lock().unwrap_or_else(|e| e.into_inner());
            settings.start_minimized = enable;
            settings.clone()
        };
        self.save_settings(&updated);
        Ok(enable)
    }

    pub fn normalize_settings(
        settings: &mut PlaybackSettings,
        quality_level: u32,
        target_fps: u32,
        pause_on_fullscreen: bool,
        pause_policy: u32,
        hardware_accel: bool,
        inactive_black_screen: bool,
        inactive_blur: Option<bool>,
        blur_strength: Option<u32>,
        restart_on_resume: bool,
        pause_per_monitor: bool,
        pause_detection_mode: Option<String>,
        main_display_id: Option<i32>,
        debug_enabled: Option<bool>,
    ) {
        settings.quality_level = quality_level.clamp(1, 5);
        settings.target_fps = target_fps;
        settings.pause_on_fullscreen = pause_on_fullscreen;
        settings.pause_policy = pause_policy.min(4);
        settings.hardware_accel = hardware_accel;
        settings.inactive_black_screen = inactive_black_screen;
        if let Some(blur) = inactive_blur {
            settings.inactive_blur = blur;
        }
        if let Some(strength) = blur_strength {
            settings.blur_strength = strength.clamp(1, 64);
        }
        settings.restart_on_resume = restart_on_resume;
        settings.pause_per_monitor = pause_per_monitor;
        if let Some(mode) = pause_detection_mode {
            if matches!(mode.as_str(), "individual" | "main" | "all") {
                settings.pause_detection_mode = mode;
            }
        }
        if let Some(main_id) = main_display_id {
            settings.main_display_id = main_id.max(0);
        }
        if let Some(dbg) = debug_enabled {
            settings.debug_enabled = dbg;
        }
    }

    pub fn update_performance_settings(
        &self,
        quality_level: u32,
        target_fps: u32,
        pause_on_fullscreen: bool,
        pause_policy: u32,
        hardware_accel: bool,
        inactive_black_screen: bool,
        inactive_blur: Option<bool>,
        blur_strength: Option<u32>,
        restart_on_resume: bool,
        pause_per_monitor: bool,
        pause_detection_mode: Option<String>,
        main_display_id: Option<i32>,
        debug_enabled: Option<bool>,
    ) -> Result<PlaybackSettings, String> {
        let (prev, updated) = {
            let mut settings = self.current_settings.lock().unwrap_or_else(|e| e.into_inner());
            let prev = settings.clone();
            Self::normalize_settings(
                &mut settings,
                quality_level,
                target_fps,
                pause_on_fullscreen,
                pause_policy,
                hardware_accel,
                inactive_black_screen,
                inactive_blur,
                blur_strength,
                restart_on_resume,
                pause_per_monitor,
                pause_detection_mode,
                main_display_id,
                debug_enabled,
            );
            (prev, settings.clone())
        };

        self.save_settings(&updated);

        let active = self.active_wallpaper.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(wp) = active {
            let backend_type = self.get_active_backend_type();
            let backend = self.get_active_backend();
            // Standalone mpvpaper only accepts fps/hwdec/pause_policy at process spawn.
            let needs_mpv_respawn = backend_type == "mpv"
                && (prev.hardware_accel != updated.hardware_accel
                    || prev.target_fps != updated.target_fps
                    || prev.pause_policy != updated.pause_policy);

            if needs_mpv_respawn {
                backend.apply(&wp, None, &updated)?;
            } else {
                backend.update_settings(&updated)?;
            }
        } else if let Some(dbg) = debug_enabled {
            if self.get_active_backend_type() == "kde" {
                let _ = self.plasma_backend.set_debug_enabled(dbg);
            }
        }

        Ok(updated)
    }

    pub fn set_debug_enabled(&self, enabled: bool) -> Result<bool, String> {
        let updated = {
            let mut settings = self.current_settings.lock().unwrap_or_else(|e| e.into_inner());
            settings.debug_enabled = enabled;
            settings.clone()
        };
        self.save_settings(&updated);

        if self.get_active_backend_type() == "kde" {
            self.plasma_backend.set_debug_enabled(enabled)?;
        }
        Ok(enabled)
    }

    pub fn set_main_display(&self, display_id: i32) -> Result<PlaybackSettings, String> {
        let updated = {
            let mut settings = self.current_settings.lock().unwrap_or_else(|e| e.into_inner());
            settings.main_display_id = display_id.max(0);
            settings.clone()
        };
        self.save_settings(&updated);

        let has_active = self.active_wallpaper.lock().unwrap_or_else(|e| e.into_inner()).is_some();
        if has_active {
            let backend = self.get_active_backend();
            backend.update_settings(&updated)?;
        }

        Ok(updated)
    }

    pub fn set_geometry(&self, fill_mode: u32, pan_x: f32, pan_y: f32) -> Result<(), String> {
        let updated = {
            let mut settings = self.current_settings.lock().unwrap_or_else(|e| e.into_inner());
            settings.fill_mode = fill_mode.min(3);
            settings.pan_x = pan_x.clamp(-1.0, 1.0);
            settings.pan_y = pan_y.clamp(-1.0, 1.0);
            settings.clone()
        };

        self.save_settings(&updated);
        let backend = self.get_active_backend();
        backend.set_geometry(updated.fill_mode, updated.pan_x, updated.pan_y)
    }

    pub fn find_default_system_wallpaper() -> String {
        let candidates = [
            "/usr/share/wallpapers/Next/contents/images/5120x2880.png",
            "/usr/share/wallpapers/Next/contents/images/3840x2160.png",
            "/usr/share/wallpapers/cachyos-wallpapers/contents/images/3840x2160.png",
            "/usr/share/wallpapers/Next/contents/images/1920x1080.png",
        ];
        for c in &candidates {
            if Path::new(c).exists() {
                return c.to_string();
            }
        }
        if let Ok(entries) = std::fs::read_dir("/usr/share/wallpapers") {
            for entry in entries.flatten() {
                let path = entry.path().join("contents").join("images");
                if path.exists() {
                    if let Ok(imgs) = std::fs::read_dir(&path) {
                        for img in imgs.flatten() {
                            let p = img.path();
                            if let Some(ext) = p.extension() {
                                if ext == "png" || ext == "jpg" {
                                    return p.to_string_lossy().to_string();
                                }
                            }
                        }
                    }
                }
            }
        }
        "/usr/share/wallpapers/Next/contents/images/5120x2880.png".to_string()
    }

    pub fn restore_previous_wallpaper(&self) -> Result<(), String> {
        let backup_file = self.storage_dir.join("previous_wallpaper.json");
        let backups: Vec<DesktopWallpaperBackup> = if backup_file.exists() {
            std::fs::read_to_string(&backup_file)
                .ok()
                .and_then(|c| serde_json::from_str::<Vec<DesktopWallpaperBackup>>(&c).ok())
                .unwrap_or_default()
        } else {
            let alt_path = dirs::data_local_dir()
                .map(|p| p.join("animated-linux").join("wallpapers").join("previous_wallpaper.json"))
                .unwrap_or_else(|| PathBuf::from("."));
            let legacy_path = dirs::data_local_dir()
                .map(|p| p.join("aetherpaper").join("wallpapers").join("previous_wallpaper.json"))
                .unwrap_or_else(|| PathBuf::from("."));

            if alt_path.exists() {
                std::fs::read_to_string(&alt_path)
                    .ok()
                    .and_then(|c| serde_json::from_str::<Vec<DesktopWallpaperBackup>>(&c).ok())
                    .unwrap_or_default()
            } else if legacy_path.exists() {
                std::fs::read_to_string(&legacy_path)
                    .ok()
                    .and_then(|c| serde_json::from_str::<Vec<DesktopWallpaperBackup>>(&c).ok())
                    .unwrap_or_default()
            } else {
                Vec::new()
            }
        };

        let fallback_img = Self::find_default_system_wallpaper();
        let fallback_json = serde_json::to_string(&fallback_img).unwrap_or_else(|_| format!("\"{}\"", fallback_img));
        let backups_json = serde_json::to_string(&backups).unwrap_or_else(|_| "[]".to_string());
        let script = format!(
            r#"
var allDesktops = desktops();
var backups = {backups_json};

for (var i = 0; i < allDesktops.length; i++) {{
    var d = allDesktops[i];
    var backup = null;
    for (var j = 0; j < backups.length; j++) {{
        if (backups[j].screen === d.screen) {{
            backup = backups[j];
            break;
        }}
    }}
    if (!backup && backups.length > 0) {{
        backup = backups[0];
    }}

    var targetPlugin = "org.kde.image";
    if (backup && backup.plugin && backup.plugin.length > 0 &&
        backup.plugin !== "com.github.catsout.wallpaperEngineKde" &&
        backup.plugin !== "luisbocanegra.smart.video.wallpaper.reborn" &&
        backup.plugin !== "org.kde.color") {{
        targetPlugin = backup.plugin;
    }}

    d.wallpaperPlugin = targetPlugin;
    d.currentConfigGroup = Array("Wallpaper", targetPlugin, "General");

    if (backup && backup.config && backup.config.Image && backup.config.Image.length > 0) {{
        var fillMode = backup.config.FillMode ? parseInt(backup.config.FillMode) : 2;
        d.writeConfig("Image", backup.config.Image);
        d.writeConfig("FillMode", fillMode);
        if (backup.config.Color && backup.config.Color.length > 0) {{
            d.writeConfig("Color", backup.config.Color);
        }}
        d.reloadConfig();
    }} else {{
        var existingImg = d.readConfig("Image");
        if (existingImg && existingImg.length > 0) {{
            d.writeConfig("Image", existingImg);
            d.writeConfig("FillMode", 2);
        }} else {{
            d.writeConfig("Image", {fallback_json});
            d.writeConfig("FillMode", 2);
        }}
        d.reloadConfig();
    }}
}}
"#,
            backups_json = backups_json,
            fallback_json = fallback_json
        );

        if let Err(err) = plasma_dbus::evaluate_script(&script) {
            eprintln!("[AnimatedLinux] Warning restoring wallpaper: {}", err);
        }

        Ok(())
    }

    pub fn cleanup_on_quit(&self) -> Result<(), String> {
        let settings = self.current_settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let _ = self.mpv_backend.stop(None, &settings);
        let _ = self.restore_previous_wallpaper();

        // Keep active.json on quit so the next session restores the last wallpaper.
        let active = self.active_wallpaper.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(mut save_item) = active {
            save_item.thumbnail_data = None;
            if let Ok(json) = serde_json::to_string(&save_item) {
                let _ = atomic_write(&self.storage_dir.join("active.json"), &json);
            }
        }
        Ok(())
    }

    pub fn stop(&self) -> Result<(), String> {
        let settings = self.current_settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let _ = self.mpv_backend.stop(None, &settings);
        let _ = self.restore_previous_wallpaper();
        let _ = std::fs::remove_file(self.storage_dir.join("active.json"));
        *self.active_wallpaper.lock().unwrap_or_else(|e| e.into_inner()) = None;
        Ok(())
    }

    pub fn reset_desktop(&self) -> Result<(), String> {
        self.stop()
    }

    pub fn load_library(&self) -> Vec<WallpaperItem> {
        if let Ok(content) = std::fs::read_to_string(&self.library_path) {
            if let Ok(mut items) = serde_json::from_str::<Vec<WallpaperItem>>(&content) {
                for it in &mut items {
                    let mut cached = vec![5];
                    for q in 1..=4 {
                        let q_path = self.storage_dir.join(format!("{}_q{}.{}", it.id, q, it.format));
                        let q_mp4 = self.storage_dir.join(format!("{}_q{}.mp4", it.id, q));
                        if q_path.exists() || q_mp4.exists() {
                            cached.push(q);
                        }
                    }
                    cached.sort();
                    cached.dedup();
                    it.cached_qualities = cached;
                }
                return items;
            }
        }
        Vec::new()
    }

    pub fn load_library_with_thumbnails(&self) -> Vec<WallpaperItem> {
        let mut items = self.load_library();
        let mut library_dirty = false;
        let thumbs_dir = self.storage_dir.join("thumbnails");
        let _ = std::fs::create_dir_all(&thumbs_dir);

        for it in &mut items {
            let mut thumb_path = PathBuf::from(&it.thumbnail_path);
            if !thumb_path.exists() {
                let candidate = thumbs_dir.join(format!("{}.jpg", it.id));
                if candidate.exists() {
                    it.thumbnail_path = candidate.to_string_lossy().to_string();
                    thumb_path = candidate;
                    library_dirty = true;
                }
            }

            if !thumb_path.exists() {
                let video_path = PathBuf::from(&it.file_path);
                let actual_video = if video_path.exists() {
                    Some(video_path)
                } else {
                    let fallback_video = self.storage_dir.join(format!("{}.{}", it.id, it.format));
                    let q3_video = self.storage_dir.join(format!("{}_q3.{}", it.id, it.format));
                    if fallback_video.exists() {
                        Some(fallback_video)
                    } else if q3_video.exists() {
                        Some(q3_video)
                    } else {
                        None
                    }
                };

                if let Some(vid) = actual_video {
                    let gen_target = thumbs_dir.join(format!("{}.jpg", it.id));
                    let mut cmd = new_host_command("ffmpeg");
                    cmd.arg("-y")
                        .arg("-ss").arg("00:00:01")
                        .arg("-i").arg(&vid)
                        .arg("-vf").arg("scale=480:-2")
                        .arg("-vframes").arg("1")
                        .arg("-q:v").arg("2")
                        .arg(&gen_target);
                    let ok = cmd.status().map(|s| s.success()).unwrap_or(false);
                    if !ok || !gen_target.exists() || std::fs::metadata(&gen_target).map(|m| m.len()).unwrap_or(0) == 0 {
                        let mut fallback_cmd = new_host_command("ffmpeg");
                        fallback_cmd.arg("-y")
                            .arg("-ss").arg("00:00:00")
                            .arg("-i").arg(&vid)
                            .arg("-vf").arg("scale=480:-2")
                            .arg("-vframes").arg("1")
                            .arg("-q:v").arg("2")
                            .arg(&gen_target);
                        let _ = fallback_cmd.status();
                    }
                    if gen_target.exists() && std::fs::metadata(&gen_target).map(|m| m.len()).unwrap_or(0) > 0 {
                        it.thumbnail_path = gen_target.to_string_lossy().to_string();
                        thumb_path = gen_target;
                        library_dirty = true;
                    }
                }
            }

            if thumb_path.exists() {
                if let Ok(meta) = std::fs::metadata(&thumb_path) {
                    if meta.len() > 350_000 {
                        let tmp_target = thumbs_dir.join(format!("{}_tmp.jpg", it.id));
                        let mut comp_cmd = new_host_command("ffmpeg");
                        comp_cmd.arg("-y")
                            .arg("-i").arg(&thumb_path)
                            .arg("-vf").arg("scale=480:-2")
                            .arg("-q:v").arg("2")
                            .arg(&tmp_target);
                        if comp_cmd.status().map(|s| s.success()).unwrap_or(false) && tmp_target.exists() {
                            let _ = std::fs::rename(&tmp_target, &thumb_path);
                        } else {
                            let _ = std::fs::remove_file(&tmp_target);
                        }
                    }
                }
            }

            if it.thumbnail_data.is_none() {
                it.thumbnail_data = backend::encode_thumbnail_base64(&thumb_path);
            }
        }

        if library_dirty {
            let _ = self.save_library(&items);
        }

        items
    }

    pub fn save_library(&self, items: &[WallpaperItem]) -> Result<(), String> {
        let mut sanitized: Vec<WallpaperItem> = items.to_vec();
        for item in &mut sanitized {
            item.thumbnail_data = None;
        }
        let json = serde_json::to_string_pretty(&sanitized).map_err(|e| e.to_string())?;
        atomic_write(&self.library_path, &json).map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_test_dir(prefix: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "animated_linux_{}_{}",
            prefix,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn test_desktop_wallpaper_backup_serde() {
        let mut config = std::collections::HashMap::new();
        config.insert("Image".to_string(), "file:///tmp/test.jpg".to_string());
        config.insert("FillMode".to_string(), "2".to_string());
        config.insert("Color".to_string(), "#000000".to_string());

        let backup = DesktopWallpaperBackup {
            screen: 0,
            plugin: "org.kde.image".to_string(),
            config,
        };

        let json = serde_json::to_string(&vec![backup]).unwrap();
        let deserialized: Vec<DesktopWallpaperBackup> = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.len(), 1);
        assert_eq!(deserialized[0].screen, 0);
        assert_eq!(deserialized[0].plugin, "org.kde.image");
        assert_eq!(deserialized[0].config.get("Image").unwrap(), "file:///tmp/test.jpg");
    }

    #[test]
    fn test_active_wallpaper_persistence_across_quit() {
        let temp_dir = temp_test_dir("active");
        let dummy_video = temp_dir.join("test_video.mp4");
        let _ = std::fs::write(&dummy_video, b"dummy video content");
        let dummy_thumb = temp_dir.join("test_thumb.jpg");
        let _ = std::fs::write(&dummy_thumb, b"dummy thumb");

        let wp = WallpaperItem {
            id: "test-id-1".to_string(),
            title: "Test Wallpaper".to_string(),
            file_path: dummy_video.to_string_lossy().to_string(),
            thumbnail_path: dummy_thumb.to_string_lossy().to_string(),
            thumbnail_data: None,
            cached_qualities: vec![5],
            duration_secs: 10.0,
            resolution: "1920x1080".to_string(),
            format: "mp4".to_string(),
            is_workshop: false,
            workshop_id: None,
        };

        let active_file = temp_dir.join("active.json");
        atomic_write(&active_file, &serde_json::to_string(&wp).unwrap()).unwrap();
        assert!(active_file.exists());

        let loaded: WallpaperItem = serde_json::from_str(&std::fs::read_to_string(&active_file).unwrap()).unwrap();
        assert_eq!(loaded.id, "test-id-1");
        assert!(Path::new(&loaded.file_path).exists());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_start_minimized_settings_persistence() {
        let mut settings = PlaybackSettings::default();
        assert!(!settings.start_minimized);

        settings.start_minimized = true;
        let serialized = serde_json::to_string(&settings).unwrap();
        let deserialized: PlaybackSettings = serde_json::from_str(&serialized).unwrap();
        assert!(deserialized.start_minimized);

        let legacy_json = "{\"volume\":50,\"speed\":1.0}";
        let legacy_settings: PlaybackSettings = serde_json::from_str(legacy_json).unwrap();
        assert!(!legacy_settings.start_minimized);
        assert_eq!(legacy_settings.pause_detection_mode, "individual");
        assert_eq!(legacy_settings.main_display_id, 0);
    }

    #[test]
    fn test_pause_detection_mode_and_main_display_persistence() {
        let mut settings = PlaybackSettings::default();
        settings.pause_detection_mode = "main".to_string();
        settings.main_display_id = 2;

        let serialized = serde_json::to_string(&settings).unwrap();
        let deserialized: PlaybackSettings = serde_json::from_str(&serialized).unwrap();
        assert_eq!(deserialized.pause_detection_mode, "main");
        assert_eq!(deserialized.main_display_id, 2);
    }

    #[test]
    fn test_debug_enabled_persistence() {
        let mut settings = PlaybackSettings::default();
        settings.debug_enabled = true;
        let serialized = serde_json::to_string(&settings).unwrap();
        let deserialized: PlaybackSettings = serde_json::from_str(&serialized).unwrap();
        assert!(deserialized.debug_enabled);
    }

    #[test]
    fn test_inactive_blur_and_strength_persistence() {
        let mut settings = PlaybackSettings::default();
        assert!(!settings.inactive_blur);
        assert_eq!(settings.blur_strength, 32);

        settings.inactive_blur = true;
        settings.blur_strength = 48;
        let serialized = serde_json::to_string(&settings).unwrap();
        let deserialized: PlaybackSettings = serde_json::from_str(&serialized).unwrap();
        assert!(deserialized.inactive_blur);
        assert_eq!(deserialized.blur_strength, 48);

        let legacy_json = "{\"volume\":50,\"speed\":1.0}";
        let legacy_settings: PlaybackSettings = serde_json::from_str(legacy_json).unwrap();
        assert!(!legacy_settings.inactive_blur);
        assert_eq!(legacy_settings.blur_strength, 32);
    }

    #[test]
    fn test_black_screen_and_blur_independent_combination() {
        let dir = temp_test_dir("independent_effects");
        let mgr = WallpaperManager::new_in_dir(dir.clone(), false);

        // Black only
        let res = mgr.update_performance_settings(
            3, 30, false, 0, true, true, Some(false), None, false, true, None, None, None
        ).unwrap();
        assert!(res.inactive_black_screen);
        assert!(!res.inactive_blur);

        // Blur only
        let res2 = mgr.update_performance_settings(
            3, 30, false, 0, true, false, Some(true), Some(40), false, true, None, None, None
        ).unwrap();
        assert!(!res2.inactive_black_screen);
        assert!(res2.inactive_blur);
        assert_eq!(res2.blur_strength, 40);

        // Blur + Black + Restart all combined independently
        let res3 = mgr.update_performance_settings(
            3, 30, false, 0, true, true, Some(true), Some(48), true, true, None, None, None
        ).unwrap();
        assert!(res3.inactive_black_screen);
        assert!(res3.inactive_blur);
        assert!(res3.restart_on_resume);
        assert_eq!(res3.blur_strength, 48);

        // All off (keep frame)
        let res4 = mgr.update_performance_settings(
            3, 30, false, 0, true, false, Some(false), None, false, true, None, None, None
        ).unwrap();
        assert!(!res4.inactive_black_screen);
        assert!(!res4.inactive_blur);
        assert!(!res4.restart_on_resume);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_reborn_patcher_idempotent_and_valid() {
        let base = Path::new("/usr/share/plasma/wallpapers/luisbocanegra.smart.video.wallpaper.reborn/contents");
        let sys_qml = base.join("ui/main.qml");
        if sys_qml.exists() {
            let orig = std::fs::read_to_string(&sys_qml).unwrap();
            let once = KdePlasmaBackend::patch_main_qml(&orig);
            let twice = KdePlasmaBackend::patch_main_qml(&once);
            assert_eq!(once, twice);
            assert!(!once.contains(r#"\n    property"#));
            assert!(once.contains("ANIMATED_LINUX_PATCH_V5"));
            assert!(once.contains("import QtQuick.Effects"));
            assert!(once.contains("MultiEffect {"));
            assert!(once.contains("enabled: main.inactiveBlurScreen"));
            assert!(once.contains("enabled: main.inactiveBlackScreen"));
            assert!(once.contains("windowModel.fullScreenExists"));
            assert!(once.contains("wakeRecoveryTimer"));
        }

        let sys_tasks = base.join("ui/TasksModel.qml");
        if sys_tasks.exists() {
            let orig = std::fs::read_to_string(&sys_tasks).unwrap();
            let once = KdePlasmaBackend::patch_tasks_model_qml(&orig);
            let twice = KdePlasmaBackend::patch_tasks_model_qml(&once);
            assert_eq!(once, twice);
            assert!(once.contains("ANIMATED_LINUX_PATCH_V5"));
            assert!(once.contains("fullScreenExists"));
            assert!(once.contains("parsedMainRect"));
        }

        let sys_vp = base.join("ui/VideoPlayer.qml");
        if sys_vp.exists() {
            let orig = std::fs::read_to_string(&sys_vp).unwrap();
            let once = KdePlasmaBackend::patch_video_player_qml(&orig);
            let twice = KdePlasmaBackend::patch_video_player_qml(&once);
            assert_eq!(once, twice);
            assert!(once.contains("ANIMATED_LINUX_PATCH_V5"));
            assert!(once.contains("property real panX: 0.0"));
            assert!(once.contains("fillBlurLoader"));
        }

        let sys_fp = base.join("ui/FadePlayer.qml");
        if sys_fp.exists() {
            let orig = std::fs::read_to_string(&sys_fp).unwrap();
            let once = KdePlasmaBackend::patch_fade_player_qml(&orig);
            let twice = KdePlasmaBackend::patch_fade_player_qml(&once);
            assert_eq!(once, twice);
            assert!(once.contains("ANIMATED_LINUX_PATCH_V5"));
            assert!(once.contains("if (root.crossfadeDuration === 0)"));
            assert!(once.contains("panX: root.panX"));
        }
    }

    #[test]
    fn test_catsout_patcher_idempotent_and_no_duplicate_props() {
        let sys_qml = Path::new("/usr/share/plasma/wallpapers/com.github.catsout.wallpaperEngineKde/contents/ui/main.qml");
        if sys_qml.exists() {
            let orig = std::fs::read_to_string(sys_qml).unwrap();
            let once = KdePlasmaMpvBackend::patch_main_qml(&orig);
            let twice = KdePlasmaMpvBackend::patch_main_qml(&once);
            assert_eq!(once, twice);
            assert!(once.contains("ANIMATED_LINUX_PATCH_V5"));
            assert_eq!(once.matches("property int    blurMode:").count(), 1);
            assert_eq!(once.matches("property bool   restartOnResume:").count(), 1);
            assert_eq!(once.matches("property bool   userPaused:").count(), 1);
            assert!(once.contains("!background.userPaused"));
        }

        // Verify self-healing on a corrupted local-only V4+V3 main.qml with duplicate properties.
        let corrupted_v4_v3 = r#"Rectangle {
    id: background
    property int    pauseBatPercent: wallpaper.configuration.PauseBatPercent
    // ANIMATED_LINUX_PATCH_V4
    property int    blurMode: 5
    property bool   inactiveBlack: false
    property bool   inactiveBlur: false
    property int    blurRadius: 32
    property int    targetFps: 0
    property bool   restartOnResume: false
    property bool   userPaused: false
    property int    blurMode: wallpaper.configuration.BlurMode
    property bool   inactiveBlack: wallpaper.configuration.InactiveBlackScreen
    property bool   inactiveBlur: wallpaper.configuration.InactiveBlurScreen
    property int    blurRadius: wallpaper.configuration.BlurRadius
    property bool   restartOnResume: wallpaper.configuration.RestartOnResume
    property bool   userPaused: wallpaper.configuration.UserPaused

    property var curOpt: ({})
    onPerOptChangedChanged: {
        background.syncAnimatedLinuxConfig();
        background.inactiveBlack = false;
        pyext.read_wallpaper_config(workshopid).then((res) => this.curOpt = res);
    }
    property bool   ok: !windowModel.reqPause && !powerSource.reqPause && !userPaused
    Timer {
        id: hookTimer
        Component.onCompleted: {
        background.syncAnimatedLinuxConfig();
            background.hookMouse.connect(background.hookMouseSlot);
        }
    }
    function autoPause() {
        background.ok ? backendLoader.item.play() : backendLoader.item.pause();
    }
    Component.onCompleted: {
        // load first backend
        applySource();
    }
}"#;
        let healed = KdePlasmaMpvBackend::patch_main_qml(corrupted_v4_v3);
        let healed_twice = KdePlasmaMpvBackend::patch_main_qml(&healed);
        assert_eq!(healed, healed_twice);
        assert!(healed.contains("ANIMATED_LINUX_PATCH_V5"));
        assert_eq!(healed.matches("property int    blurMode:").count(), 1);
        assert_eq!(healed.matches("property bool   inactiveBlack:").count(), 1);
        assert_eq!(healed.matches("property bool   inactiveBlur:").count(), 1);
        assert_eq!(healed.matches("property int    blurRadius:").count(), 1);
        assert_eq!(healed.matches("property bool   restartOnResume:").count(), 1);
        assert_eq!(healed.matches("property bool   userPaused:").count(), 1);
        assert_eq!(healed.matches("background.syncAnimatedLinuxConfig();").count(), 4);
    }

    #[test]
    fn test_reborn_pause_policy_mapping() {
        assert_eq!(KdePlasmaBackend::map_pause_policy(0), (3, false, 10));
        assert_eq!(KdePlasmaBackend::map_pause_policy(1), (4, false, 10));
        assert_eq!(KdePlasmaBackend::map_pause_policy(2), (0, false, 10));
        assert_eq!(KdePlasmaBackend::map_pause_policy(3), (1, false, 10));
        assert_eq!(KdePlasmaBackend::map_pause_policy(4), (3, true, 101));
    }
}
