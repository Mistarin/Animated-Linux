// Copyright (C) 2026 Animated Linux Contributors
// GPL-3.0-or-later

use crate::wallpaper::backend::{PlaybackSettings, WallpaperItem};
use crate::wallpaper::WallpaperManager;
use std::sync::Arc;
use tauri::AppHandle;
use tokio::sync::{mpsc, oneshot};

pub struct PerformanceSettingsUpdate {
    pub quality_level: u32,
    pub target_fps: u32,
    pub pause_on_fullscreen: bool,
    pub pause_policy: u32,
    pub hardware_accel: bool,
    pub inactive_black_screen: bool,
    pub inactive_blur: Option<bool>,
    pub blur_strength: Option<u32>,
    pub restart_on_resume: bool,
    pub pause_per_monitor: bool,
    pub pause_detection_mode: Option<String>,
    pub main_display_id: Option<i32>,
    pub debug_enabled: Option<bool>,
}

pub enum ActionRequest {
    ApplyWallpaper {
        wallpaper: WallpaperItem,
        screen: Option<i32>,
        responder: oneshot::Sender<Result<(), String>>,
    },
    StopWallpaper {
        responder: oneshot::Sender<Result<(), String>>,
    },
    ResetDesktop {
        responder: oneshot::Sender<Result<(), String>>,
    },
    SetPlaybackState {
        is_paused: bool,
        volume: u32,
        is_muted: bool,
        speed: f32,
        responder: oneshot::Sender<Result<(), String>>,
    },
    SetGeometry {
        fill_mode: u32,
        pan_x: f32,
        pan_y: f32,
        responder: oneshot::Sender<Result<(), String>>,
    },
    UpdatePerformanceSettings {
        update: PerformanceSettingsUpdate,
        responder: oneshot::Sender<Result<PlaybackSettings, String>>,
    },
    SetDebugEnabled {
        enabled: bool,
        responder: oneshot::Sender<Result<bool, String>>,
    },
    SetMainDisplay {
        display_id: i32,
        responder: oneshot::Sender<Result<PlaybackSettings, String>>,
    },
    SwitchBackend {
        backend: String,
        responder: oneshot::Sender<Result<(), String>>,
    },
    SafeQuit {
        app_handle: AppHandle,
        responder: oneshot::Sender<Result<(), String>>,
    },
}

/// Serializes all D-Bus and wallpaper backend mutations onto a single dedicated
/// OS thread so blocking qdbus calls never race or starve Tokio worker threads.
#[derive(Clone)]
pub struct RequestManager {
    sender: mpsc::Sender<ActionRequest>,
}

impl RequestManager {
    pub fn new(wallpaper_mgr: Arc<WallpaperManager>) -> Self {
        let (sender, mut receiver) = mpsc::channel::<ActionRequest>(128);

        std::thread::Builder::new()
            .name("wallpaper-request-actor".to_string())
            .spawn(move || {
                let mut pending_next: Option<ActionRequest> = None;

                loop {
                    let request = match pending_next.take() {
                        Some(req) => req,
                        None => match receiver.blocking_recv() {
                            Some(req) => req,
                            None => break,
                        },
                    };

                    match request {
                        ActionRequest::ApplyWallpaper { wallpaper, screen, responder } => {
                            let res = wallpaper_mgr.apply_wallpaper(wallpaper, screen);
                            let _ = responder.send(res);
                        }
                        ActionRequest::StopWallpaper { responder } => {
                            let res = wallpaper_mgr.stop();
                            let _ = responder.send(res);
                        }
                        ActionRequest::ResetDesktop { responder } => {
                            let res = wallpaper_mgr.reset_desktop();
                            let _ = responder.send(res);
                        }
                        ActionRequest::SetPlaybackState { is_paused, volume, is_muted, speed, responder } => {
                            let mut res = wallpaper_mgr.set_paused(is_paused);
                            if res.is_ok() {
                                res = wallpaper_mgr.set_volume(volume, is_muted);
                            }
                            if res.is_ok() {
                                res = wallpaper_mgr.set_speed(speed);
                            }
                            let _ = responder.send(res);
                        }
                        ActionRequest::SetGeometry { fill_mode, pan_x, pan_y, responder } => {
                            let res = wallpaper_mgr.set_geometry(fill_mode, pan_x, pan_y);
                            let _ = responder.send(res);
                        }
                        ActionRequest::UpdatePerformanceSettings { mut update, responder } => {
                            // Coalesce burst slider/toggle updates so only the latest state hits D-Bus.
                            let mut responders = vec![responder];
                            while let Ok(next_req) = receiver.try_recv() {
                                match next_req {
                                    ActionRequest::UpdatePerformanceSettings { update: newer, responder: r } => {
                                        update = newer;
                                        responders.push(r);
                                    }
                                    other => {
                                        pending_next = Some(other);
                                        break;
                                    }
                                }
                            }
                            let res = wallpaper_mgr.update_performance_settings(
                                update.quality_level,
                                update.target_fps,
                                update.pause_on_fullscreen,
                                update.pause_policy,
                                update.hardware_accel,
                                update.inactive_black_screen,
                                update.inactive_blur,
                                update.blur_strength,
                                update.restart_on_resume,
                                update.pause_per_monitor,
                                update.pause_detection_mode,
                                update.main_display_id,
                                update.debug_enabled,
                            );
                            for r in responders {
                                let _ = r.send(res.clone());
                            }
                        }
                        ActionRequest::SetDebugEnabled { enabled, responder } => {
                            let res = wallpaper_mgr.set_debug_enabled(enabled);
                            let _ = responder.send(res);
                        }
                        ActionRequest::SetMainDisplay { display_id, responder } => {
                            let res = wallpaper_mgr.set_main_display(display_id);
                            let _ = responder.send(res);
                        }
                        ActionRequest::SwitchBackend { backend, responder } => {
                            let res = wallpaper_mgr.switch_backend(&backend);
                            let _ = responder.send(res);
                        }
                        ActionRequest::SafeQuit { app_handle, responder } => {
                            let stop_res = wallpaper_mgr.cleanup_on_quit();
                            if let Err(ref e) = stop_res {
                                eprintln!("[AnimatedLinux] Warning during stop on quit: {}", e);
                            }
                            let _ = responder.send(stop_res);
                            app_handle.exit(0);
                            break;
                        }
                    }
                }
            })
            .expect("failed to spawn wallpaper request actor thread");

        Self { sender }
    }

    pub async fn apply_wallpaper(&self, wallpaper: WallpaperItem, screen: Option<i32>) -> Result<(), String> {
        let (responder, receiver) = oneshot::channel();
        self.sender
            .send(ActionRequest::ApplyWallpaper { wallpaper, screen, responder })
            .await
            .map_err(|e| format!("Failed to enqueue ApplyWallpaper request: {}", e))?;
        receiver.await.map_err(|e| format!("Failed to receive ApplyWallpaper response: {}", e))?
    }

    pub async fn stop_wallpaper(&self) -> Result<(), String> {
        let (responder, receiver) = oneshot::channel();
        self.sender
            .send(ActionRequest::StopWallpaper { responder })
            .await
            .map_err(|e| format!("Failed to enqueue StopWallpaper request: {}", e))?;
        receiver.await.map_err(|e| format!("Failed to receive StopWallpaper response: {}", e))?
    }

    pub async fn reset_desktop(&self) -> Result<(), String> {
        let (responder, receiver) = oneshot::channel();
        self.sender
            .send(ActionRequest::ResetDesktop { responder })
            .await
            .map_err(|e| format!("Failed to enqueue ResetDesktop request: {}", e))?;
        receiver.await.map_err(|e| format!("Failed to receive ResetDesktop response: {}", e))?
    }

    pub async fn set_playback_state(&self, is_paused: bool, volume: u32, is_muted: bool, speed: f32) -> Result<(), String> {
        let (responder, receiver) = oneshot::channel();
        self.sender
            .send(ActionRequest::SetPlaybackState { is_paused, volume, is_muted, speed, responder })
            .await
            .map_err(|e| format!("Failed to enqueue SetPlaybackState request: {}", e))?;
        receiver.await.map_err(|e| format!("Failed to receive SetPlaybackState response: {}", e))?
    }

    pub async fn set_geometry(&self, fill_mode: u32, pan_x: f32, pan_y: f32) -> Result<(), String> {
        let (responder, receiver) = oneshot::channel();
        self.sender
            .send(ActionRequest::SetGeometry { fill_mode, pan_x, pan_y, responder })
            .await
            .map_err(|e| format!("Failed to enqueue SetGeometry request: {}", e))?;
        receiver.await.map_err(|e| format!("Failed to receive SetGeometry response: {}", e))?
    }

    pub async fn update_performance_settings(&self, update: PerformanceSettingsUpdate) -> Result<PlaybackSettings, String> {
        let (responder, receiver) = oneshot::channel();
        self.sender
            .send(ActionRequest::UpdatePerformanceSettings { update, responder })
            .await
            .map_err(|e| format!("Failed to enqueue UpdatePerformanceSettings request: {}", e))?;
        receiver
            .await
            .map_err(|e| format!("Failed to receive UpdatePerformanceSettings response: {}", e))?
    }

    pub async fn set_debug_enabled(&self, enabled: bool) -> Result<bool, String> {
        let (responder, receiver) = oneshot::channel();
        self.sender
            .send(ActionRequest::SetDebugEnabled { enabled, responder })
            .await
            .map_err(|e| format!("Failed to enqueue SetDebugEnabled request: {}", e))?;
        receiver
            .await
            .map_err(|e| format!("Failed to receive SetDebugEnabled response: {}", e))?
    }

    pub async fn set_main_display(&self, display_id: i32) -> Result<PlaybackSettings, String> {
        let (responder, receiver) = oneshot::channel();
        self.sender
            .send(ActionRequest::SetMainDisplay { display_id, responder })
            .await
            .map_err(|e| format!("Failed to enqueue SetMainDisplay request: {}", e))?;
        receiver
            .await
            .map_err(|e| format!("Failed to receive SetMainDisplay response: {}", e))?
    }

    pub async fn switch_backend(&self, backend: String) -> Result<(), String> {
        let (responder, receiver) = oneshot::channel();
        self.sender
            .send(ActionRequest::SwitchBackend { backend, responder })
            .await
            .map_err(|e| format!("Failed to enqueue SwitchBackend request: {}", e))?;
        receiver.await.map_err(|e| format!("Failed to receive SwitchBackend response: {}", e))?
    }

    pub async fn safe_quit(&self, app_handle: AppHandle) -> Result<(), String> {
        let (responder, receiver) = oneshot::channel();
        self.sender
            .send(ActionRequest::SafeQuit { app_handle, responder })
            .await
            .map_err(|e| format!("Failed to enqueue SafeQuit request: {}", e))?;
        receiver.await.map_err(|e| format!("Failed to receive SafeQuit response: {}", e))?
    }

    pub fn send_safe_quit_detached(&self, app_handle: AppHandle) {
        let sender = self.sender.clone();
        tauri::async_runtime::spawn(async move {
            let (responder, receiver) = oneshot::channel();
            if let Ok(()) = sender.send(ActionRequest::SafeQuit { app_handle, responder }).await {
                let _ = receiver.await;
            }
        });
    }
}
