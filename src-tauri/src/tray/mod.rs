// Copyright (C) 2026 Animated Linux Contributors
// GPL-3.0-or-later

use crate::AppState;
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, Wry,
};

const TRAY_ID: &str = "main-tray";
const SPINNER_SIZE: u32 = 32;
const SPINNER_FRAMES: usize = 12;

struct TrayRuntime {
    status_item: MenuItem<Wry>,
    default_icon: Image<'static>,
    idle_status: String,
}

static TRAY_RUNTIME: OnceLock<Mutex<Option<TrayRuntime>>> = OnceLock::new();
static SPINNER_RGBA_FRAMES: OnceLock<Vec<Vec<u8>>> = OnceLock::new();
static LOADING_OPS: AtomicUsize = AtomicUsize::new(0);
static SPINNER_RUNNING: AtomicBool = AtomicBool::new(false);

fn runtime_cell() -> &'static Mutex<Option<TrayRuntime>> {
    TRAY_RUNTIME.get_or_init(|| Mutex::new(None))
}

fn generate_spinner_frames() -> &'static Vec<Vec<u8>> {
    SPINNER_RGBA_FRAMES.get_or_init(|| {
        let mut frames = Vec::with_capacity(SPINNER_FRAMES);
        let size = SPINNER_SIZE as usize;
        let center = (SPINNER_SIZE as f32 - 1.0) * 0.5;
        let radius = 11.2_f32;
        let half_stroke = 1.65_f32;
        let arc_span = 110.0_f32.to_radians();

        for step in 0..SPINNER_FRAMES {
            let mut rgba = vec![0u8; size * size * 4];
            let head_angle = (step as f32 / SPINNER_FRAMES as f32) * TAU;

            for y in 0..size {
                for x in 0..size {
                    let dx = x as f32 - center;
                    let dy = y as f32 - center;
                    let dist = (dx * dx + dy * dy).sqrt();
                    let ring_dist = (dist - radius).abs();
                    if ring_dist > half_stroke + 1.0 {
                        continue;
                    }

                    // Smooth 1px anti-aliased edge coverage for the circular ring.
                    let ring_cov = (half_stroke + 0.5 - ring_dist).clamp(0.0, 1.0);
                    if ring_cov <= 0.0 {
                        continue;
                    }

                    let mut angle = dy.atan2(dx);
                    if angle < 0.0 {
                        angle += TAU;
                    }

                    let mut behind = head_angle - angle;
                    if behind < 0.0 {
                        behind += TAU;
                    }

                    let (r, g, b, a) = if behind <= arc_span {
                        let tail_fade = 1.0 - (behind / arc_span) * 0.55;
                        let alpha = (ring_cov * tail_fade * 255.0).round().clamp(0.0, 255.0) as u8;
                        (96u8, 165u8, 250u8, alpha)
                    } else {
                        let alpha = (ring_cov * 58.0).round().clamp(0.0, 255.0) as u8;
                        (244u8, 244u8, 245u8, alpha)
                    };

                    let idx = (y * size + x) * 4;
                    rgba[idx] = r;
                    rgba[idx + 1] = g;
                    rgba[idx + 2] = b;
                    rgba[idx + 3] = a;
                }
            }
            frames.push(rgba);
        }
        frames
    })
}

fn spinner_image(frame_idx: usize) -> Image<'static> {
    let frames = generate_spinner_frames();
    let frame = &frames[frame_idx % frames.len()];
    Image::new_owned(frame.clone(), SPINNER_SIZE, SPINNER_SIZE)
}

fn apply_status_ui(app: &AppHandle, status_text: &str, tooltip_text: &str) {
    if let Ok(guard) = runtime_cell().lock() {
        if let Some(rt) = guard.as_ref() {
            let _ = rt.status_item.set_text(status_text);
        }
    }
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(tooltip_text));
    }
}

fn restore_idle_tray(app: &AppHandle) {
    let (icon_opt, idle_status) = {
        let guard = runtime_cell().lock().unwrap_or_else(|e| e.into_inner());
        match guard.as_ref() {
            Some(rt) => (Some(rt.default_icon.clone()), rt.idle_status.clone()),
            None => (None, "Ready".to_string()),
        }
    };

    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        if let Some(icon) = icon_opt {
            let _ = tray.set_icon(Some(icon));
        }
    }

    let tooltip = if idle_status == "Ready" || idle_status.is_empty() {
        "Animated Linux".to_string()
    } else {
        format!("Animated Linux: {}", idle_status)
    };
    apply_status_ui(app, &idle_status, &tooltip);
}

pub fn begin_loading(app: &AppHandle, message: &str) {
    LOADING_OPS.fetch_add(1, Ordering::SeqCst);
    let tooltip = format!("Animated Linux: {}", message);
    apply_status_ui(app, message, &tooltip);

    if SPINNER_RUNNING
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }

    let app_handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut frame_idx: usize = 0;
        loop {
            if LOADING_OPS.load(Ordering::SeqCst) == 0 {
                break;
            }
            if let Some(tray) = app_handle.tray_by_id(TRAY_ID) {
                let _ = tray.set_icon(Some(spinner_image(frame_idx)));
            }
            frame_idx = (frame_idx + 1) % SPINNER_FRAMES;
            tokio::time::sleep(std::time::Duration::from_millis(95)).await;
        }
        SPINNER_RUNNING.store(false, Ordering::SeqCst);
        if LOADING_OPS.load(Ordering::SeqCst) == 0 {
            restore_idle_tray(&app_handle);
        }
    });
}

pub fn update_loading_status(app: &AppHandle, message: &str) {
    if LOADING_OPS.load(Ordering::SeqCst) > 0 {
        let tooltip = format!("Animated Linux: {}", message);
        apply_status_ui(app, message, &tooltip);
    }
}

pub fn end_loading(app: &AppHandle, idle_status: Option<&str>) {
    if let Some(status) = idle_status {
        if let Ok(mut guard) = runtime_cell().lock() {
            if let Some(rt) = guard.as_mut() {
                rt.idle_status = status.to_string();
            }
        }
    }

    let prev = LOADING_OPS.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |v| {
        Some(v.saturating_sub(1))
    });
    if prev.unwrap_or(0) <= 1 {
        restore_idle_tray(app);
    }
}

pub fn set_status(app: &AppHandle, status_text: &str) {
    if let Ok(mut guard) = runtime_cell().lock() {
        if let Some(rt) = guard.as_mut() {
            rt.idle_status = status_text.to_string();
        }
    }
    if LOADING_OPS.load(Ordering::SeqCst) == 0 {
        restore_idle_tray(app);
    }
}

pub struct TrayLoadingGuard {
    app: AppHandle,
    idle_status: Option<String>,
}

impl TrayLoadingGuard {
    pub fn new(app: &AppHandle, message: &str) -> Self {
        begin_loading(app, message);
        Self {
            app: app.clone(),
            idle_status: None,
        }
    }

    pub fn set_idle_status(&mut self, status: impl Into<String>) {
        self.idle_status = Some(status.into());
    }
}

impl Drop for TrayLoadingGuard {
    fn drop(&mut self) {
        end_loading(&self.app, self.idle_status.as_deref());
    }
}

pub fn setup_tray(app: &AppHandle, start_loading: bool) -> Result<(), Box<dyn std::error::Error>> {
    let initial_status = if start_loading {
        "Starting Animated Linux..."
    } else {
        "Ready"
    };

    let status_item = MenuItem::with_id(app, "status_item", initial_status, false, None::<&str>)?;
    let sep_top = PredefinedMenuItem::separator(app)?;
    let open_item = MenuItem::with_id(app, "open_window", "Open Animated Linux", true, None::<&str>)?;
    let play_pause_item = MenuItem::with_id(app, "toggle_pause", "Pause / Resume Wallpaper", true, None::<&str>)?;
    let stop_item = MenuItem::with_id(app, "stop_wallpaper", "Stop Wallpaper", true, None::<&str>)?;
    let sep_bottom = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit Animated Linux", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &status_item,
            &sep_top,
            &open_item,
            &play_pause_item,
            &stop_item,
            &sep_bottom,
            &quit_item,
        ],
    )?;

    let default_icon = app
        .default_window_icon()
        .map(|img| Image::new_owned(img.rgba().to_vec(), img.width(), img.height()))
        .unwrap_or_else(|| {
            let embedded = tauri::include_image!("icons/icon.png");
            Image::new_owned(embedded.rgba().to_vec(), embedded.width(), embedded.height())
        });

    let initial_icon = if start_loading {
        spinner_image(0)
    } else {
        default_icon.clone()
    };

    {
        let mut guard = runtime_cell().lock().unwrap_or_else(|e| e.into_inner());
        *guard = Some(TrayRuntime {
            status_item,
            default_icon,
            idle_status: "Ready".to_string(),
        });
    }

    let tooltip = if start_loading {
        "Animated Linux: Starting..."
    } else {
        "Animated Linux"
    };

    let _tray = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .tooltip(tooltip)
        .show_menu_on_left_click(false)
        .icon(initial_icon)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open_window" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.unminimize();
                    let _ = window.set_focus();
                }
            }
            "toggle_pause" => {
                if let Some(state) = app.try_state::<AppState>() {
                    let is_paused = state.wallpaper_mgr.is_paused();
                    let target_paused = !is_paused;
                    let (volume, is_muted, speed) = {
                        let s = state.wallpaper_mgr.get_settings();
                        (s.volume, s.is_muted, s.speed)
                    };
                    let active_title = state
                        .wallpaper_mgr
                        .active_wallpaper
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .as_ref()
                        .map(|w| w.title.clone());
                    let req_mgr = state.request_manager.clone();
                    let app_handle = app.clone();
                    tauri::async_runtime::spawn(async move {
                        if req_mgr
                            .set_playback_state(target_paused, volume, is_muted, speed)
                            .await
                            .is_ok()
                        {
                            if let Some(title) = active_title {
                                let label = if target_paused {
                                    format!("Paused: {}", title)
                                } else {
                                    format!("Playing: {}", title)
                                };
                                set_status(&app_handle, &label);
                            }
                            use tauri::Emitter;
                            let _ = app_handle.emit(
                                "wallpaper-playback-changed",
                                serde_json::json!({
                                    "is_paused": target_paused
                                }),
                            );
                        }
                    });
                }
            }
            "stop_wallpaper" => {
                if let Some(state) = app.try_state::<AppState>() {
                    let req_mgr = state.request_manager.clone();
                    let app_handle = app.clone();
                    tauri::async_runtime::spawn(async move {
                        if req_mgr.stop_wallpaper().await.is_ok() {
                            set_status(&app_handle, "Idle");
                            use tauri::Emitter;
                            let _ = app_handle.emit("wallpaper-stopped", ());
                        }
                    });
                }
            }
            "quit" => {
                if let Some(state) = app.try_state::<AppState>() {
                    state.request_manager.send_safe_quit_detached(app.clone());
                } else {
                    app.exit(0);
                }
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: tauri::tray::MouseButton::Left,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(window) = app.get_webview_window("main") {
                    let is_visible = window.is_visible().unwrap_or(false);
                    if is_visible {
                        let _ = window.hide();
                    } else {
                        let _ = window.show();
                        let _ = window.unminimize();
                        let _ = window.set_focus();
                    }
                }
            }
        })
        .build(app)?;

    if start_loading {
        begin_loading(app, "Starting Animated Linux...");
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_spinner_frames_rendered_and_distinct() {
        let frames = generate_spinner_frames();
        assert_eq!(frames.len(), SPINNER_FRAMES);
        for f in frames {
            assert_eq!(f.len(), (SPINNER_SIZE * SPINNER_SIZE * 4) as usize);
            assert!(f.iter().any(|&b| b > 0));
        }
        assert_ne!(frames[0], frames[3]);
    }
}
