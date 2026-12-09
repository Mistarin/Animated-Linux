// Copyright (C) 2026 Animated Linux Contributors
// GPL-3.0-or-later

use super::backend::{PlaybackSettings, WallpaperBackend, WallpaperItem};
use crate::new_host_command;
use std::path::Path;

const REBORN_PLUGIN_ID: &str = "luisbocanegra.smart.video.wallpaper.reborn";
const PATCH_MARKER: &str = "// ANIMATED_LINUX_PATCH_V4";

pub struct KdePlasmaBackend;

impl KdePlasmaBackend {
    pub fn new() -> Self {
        Self::ensure_local_patch();
        Self
    }

    pub fn ensure_local_patch() {
        let local_dir = match dirs::data_local_dir() {
            Some(d) => d.join("plasma/wallpapers").join(REBORN_PLUGIN_ID),
            None => return,
        };
        let sys_dir = Path::new("/usr/share/plasma/wallpapers").join(REBORN_PLUGIN_ID);

        if !sys_dir.exists() && !local_dir.exists() {
            return;
        }

        if !local_dir.exists() && sys_dir.exists() {
            if let Err(e) = Self::copy_dir_recursive(&sys_dir, &local_dir) {
                eprintln!("[AnimatedLinux] Failed to mirror Reborn plugin: {}", e);
                return;
            }
        }

        let main_xml = local_dir.join("contents/config/main.xml");
        let main_qml = local_dir.join("contents/ui/main.qml");
        let tasks_qml = local_dir.join("contents/ui/TasksModel.qml");

        // Self-heal from upstream system files if the local copy is unpatched or corrupted.
        if sys_dir.exists() {
            let needs_reset = std::fs::read_to_string(&main_qml)
                .map(|c| !c.contains(PATCH_MARKER) || c.contains(r#"\n    property"#))
                .unwrap_or(true);
            if needs_reset {
                for rel in [
                    "contents/config/main.xml",
                    "contents/ui/main.qml",
                    "contents/ui/TasksModel.qml",
                ] {
                    let src = sys_dir.join(rel);
                    let dst = local_dir.join(rel);
                    if src.exists() {
                        if let Some(parent) = dst.parent() {
                            let _ = std::fs::create_dir_all(parent);
                        }
                        let _ = std::fs::copy(&src, &dst);
                    }
                }
            }
        }

        let mut changed = false;

        if main_xml.exists() {
            if let Ok(xml) = std::fs::read_to_string(&main_xml) {
                let patched = Self::patch_main_xml(&xml);
                if patched != xml {
                    let _ = std::fs::write(&main_xml, patched);
                    changed = true;
                }
            }
        }

        if tasks_qml.exists() {
            if let Ok(qml) = std::fs::read_to_string(&tasks_qml) {
                let patched = Self::patch_tasks_model_qml(&qml);
                if patched != qml {
                    let _ = std::fs::write(&tasks_qml, patched);
                    changed = true;
                }
            }
        }

        if main_qml.exists() {
            if let Ok(qml) = std::fs::read_to_string(&main_qml) {
                let patched = Self::patch_main_qml(&qml);
                if patched != qml {
                    let _ = std::fs::write(&main_qml, patched);
                    changed = true;
                }
            }
        }

        if changed {
            let _ = new_host_command("kbuildsycoca6").arg("--noincremental").output();
        }
    }

    pub(crate) fn patch_main_xml(xml: &str) -> String {
        let mut out = xml.to_string();
        let entries = [
            (
                "InactiveBlackScreen",
                "    <entry name=\"InactiveBlackScreen\" type=\"Bool\">\n      <label>Fade to black when inactive or paused</label>\n      <default>false</default>\n    </entry>\n",
            ),
            (
                "InactiveBlurScreen",
                "    <entry name=\"InactiveBlurScreen\" type=\"Bool\">\n      <label>Fade to blur when inactive or paused</label>\n      <default>false</default>\n    </entry>\n",
            ),
            (
                "RestartOnResume",
                "    <entry name=\"RestartOnResume\" type=\"Bool\">\n      <label>Restart video from beginning on resume</label>\n      <default>false</default>\n    </entry>\n",
            ),
            (
                "UserPaused",
                "    <entry name=\"UserPaused\" type=\"Bool\">\n      <label>Manual user pause state</label>\n      <default>false</default>\n    </entry>\n",
            ),
            (
                "ConfigRevision",
                "    <entry name=\"ConfigRevision\" type=\"Int\">\n      <label>Monotonic config sync revision</label>\n      <default>0</default>\n    </entry>\n",
            ),
        ];

        for (name, block) in entries {
            let marker = format!("name=\"{}\"", name);
            if !out.contains(&marker) {
                out = out.replacen("  </group>", &format!("{}  </group>", block), 1);
            }
        }
        out
    }

    pub(crate) fn patch_tasks_model_qml(qml: &str) -> String {
        if qml.contains("fullScreenExists") {
            return qml.to_string();
        }
        let mut out = qml.to_string();
        out = out.replacen(
            "property bool maximizedExists: false",
            "property bool maximizedExists: false\n    property bool fullScreenExists: false",
            1,
        );
        out = out.replacen(
            "let maximizedCount = 0;",
            "let maximizedCount = 0;\n        let fullScreenCount = 0;",
            1,
        );
        out = out.replacen(
            "if (model.data(currentTask, isMaximized) || model.data(currentTask, isFullScreen))\n                    maximizedCount += 1;",
            "if (model.data(currentTask, isMaximized) || model.data(currentTask, isFullScreen))\n                    maximizedCount += 1;\n                if (model.data(currentTask, isFullScreen))\n                    fullScreenCount += 1;",
            1,
        );
        out = out.replacen(
            "maximizedExists = maximizedCount > 0;",
            "maximizedExists = maximizedCount > 0;\n        fullScreenExists = fullScreenCount > 0;",
            1,
        );
        out
    }

    pub(crate) fn patch_main_qml(qml: &str) -> String {
        if qml.contains(PATCH_MARKER) {
            return qml.to_string();
        }
        let mut out = qml.to_string();

        let should_play_target = "        let play = false;\n        switch (main.configuration.PauseMode) {\n        case Enum.PauseMode.MaximizedOrFullScreen:\n            play = !windowModel.maximizedExists;\n            break;\n        case Enum.PauseMode.ActiveWindowPresent:\n            play = !windowModel.activeExists;\n            break;\n        case Enum.PauseMode.WindowVisible:\n            play = !windowModel.visibleExists;\n            break;\n        case Enum.PauseMode.Never:\n            play = true;\n        }\n        return play;";
        let should_play_replacement = "        if (main.userPaused) {\n            return false;\n        }\n        let play = false;\n        switch (main.configuration.PauseMode) {\n        case Enum.PauseMode.MaximizedOrFullScreen:\n            play = !windowModel.maximizedExists;\n            break;\n        case Enum.PauseMode.ActiveWindowPresent:\n            play = !windowModel.activeExists;\n            break;\n        case Enum.PauseMode.WindowVisible:\n            play = !windowModel.visibleExists;\n            break;\n        case Enum.PauseMode.Never:\n            play = true;\n            break;\n        case 4:\n            play = !windowModel.fullScreenExists;\n            break;\n        }\n        return play;";
        out = out.replacen(should_play_target, should_play_replacement, 1);

        let should_blur_target = "        if (videosConfig.length == 0) {\n            return false;\n        }";
        let should_blur_replacement = "        if (videosConfig.length == 0 || !main.inactiveBlurScreen) {\n            return false;\n        }";
        out = out.replacen(should_blur_target, should_blur_replacement, 1);

        let props_target = "    property bool debugEnabled: main.configuration.DebugEnabled";
        let props_replacement = concat!(
            "    // ANIMATED_LINUX_PATCH_V4\n",
            "    property bool debugEnabled: false\n",
            "    property bool inactiveBlackScreen: false\n",
            "    property bool inactiveBlurScreen: false\n",
            "    property int blurRadiusVal: 32\n",
            "    property bool restartOnResume: false\n",
            "    property bool userPaused: false\n",
            "    property int configRevision: main.configuration.ConfigRevision || 0\n\n",
            "    function readBoolCfg(val) {\n",
            "        return val === true || val === \"true\" || val === 1 || val === \"1\";\n",
            "    }\n\n",
            "    function syncAnimatedLinuxConfig() {\n",
            "        main.debugEnabled = readBoolCfg(main.configuration.DebugEnabled);\n",
            "        const rawBlack = readBoolCfg(main.configuration.InactiveBlackScreen);\n",
            "        const rawBlurFlag = readBoolCfg(main.configuration.InactiveBlurScreen);\n",
            "        const bm = main.configuration.BlurMode !== undefined ? parseInt(main.configuration.BlurMode) : 5;\n",
            "        const rawBlur = rawBlurFlag || bm === Enum.BlurMode.VideoPaused;\n",
            "        main.inactiveBlackScreen = rawBlack;\n",
            "        main.inactiveBlurScreen = rawBlur;\n",
            "        const parsedRadius = parseInt(main.configuration.BlurRadius);\n",
            "        main.blurRadiusVal = (!isNaN(parsedRadius) && parsedRadius > 0) ? Math.min(64, Math.max(1, parsedRadius)) : 32;\n",
            "        main.restartOnResume = readBoolCfg(main.configuration.RestartOnResume);\n",
            "        main.userPaused = readBoolCfg(main.configuration.UserPaused);\n",
            "    }\n\n",
            "    onConfigRevisionChanged: syncAnimatedLinuxConfig()\n\n",
            "    Connections {\n",
            "        target: main.configuration\n",
            "        ignoreUnknownSignals: true\n",
            "        function onValueChanged() {\n",
            "            main.syncAnimatedLinuxConfig();\n",
            "        }\n",
            "    }\n\n",
            "    Connections {\n",
            "        target: main\n",
            "        ignoreUnknownSignals: true\n",
            "        function onConfigurationChanged() {\n",
            "            main.syncAnimatedLinuxConfig();\n",
            "        }\n",
            "    }"
        );
        out = out.replacen(props_target, props_replacement, 1);

        let blur_target = "    FastBlur {\n        id: mainBlur\n        source: background\n        radius: main.showBlur ? main.configuration.BlurRadius : 0\n        visible: radius !== 0\n        anchors.fill: background\n        Behavior on radius {\n            NumberAnimation {\n                duration: main.blurAnimationDuration\n            }\n        }\n    }";
        let blur_replacement = concat!(
            "    FastBlur {\n",
            "        id: mainBlur\n",
            "        source: background\n",
            "        radius: (main.inactiveBlurScreen && main.showBlur) ? main.blurRadiusVal : 0\n",
            "        visible: main.inactiveBlurScreen && (main.showBlur || radius > 0.001)\n",
            "        anchors.fill: background\n",
            "        z: 998\n",
            "        Behavior on radius {\n",
            "            enabled: main.inactiveBlurScreen\n",
            "            NumberAnimation {\n",
            "                duration: main.blurAnimationDuration\n",
            "                easing.type: Easing.InOutQuad\n",
            "            }\n",
            "        }\n",
            "    }\n\n",
            "    Rectangle {\n",
            "        id: blackOverlay\n",
            "        anchors.fill: parent\n",
            "        color: \"#000000\"\n",
            "        opacity: (main.inactiveBlackScreen && !main.playing && main.videosConfig.length > 0) ? 1.0 : 0.0\n",
            "        visible: main.inactiveBlackScreen && (!main.playing || opacity > 0.001)\n",
            "        z: 999\n",
            "        Behavior on opacity {\n",
            "            enabled: main.inactiveBlackScreen\n",
            "            NumberAnimation {\n",
            "                duration: 350\n",
            "                easing.type: Easing.InOutQuad\n",
            "            }\n",
            "        }\n",
            "    }\n\n",
            "    Connections {\n",
            "        target: main\n",
            "        ignoreUnknownSignals: true\n",
            "        function onRestartOnResumeChanged() {\n",
            "            if (!main.playing && main.restartOnResume) {\n",
            "                try { player.player.position = 0; } catch(e) {}\n",
            "            }\n",
            "        }\n",
            "    }"
        );
        out = out.replacen(blur_target, blur_replacement, 1);

        let pause_timer_target = "    Timer {\n        id: pauseTimer\n        interval: showBlur ? blurAnimationDuration : 10\n        onTriggered: {\n            player.pause();\n        }\n    }";
        let pause_timer_replacement = concat!(
            "    Timer {\n",
            "        id: pauseTimer\n",
            "        interval: (main.inactiveBlackScreen || main.showBlur) ? Math.max(main.blurAnimationDuration, 360) : 50\n",
            "        onTriggered: {\n",
            "            player.pause();\n",
            "            if (main.restartOnResume) {\n",
            "                try { player.player.position = 0; } catch(e) {}\n",
            "            }\n",
            "        }\n",
            "    }"
        );
        out = out.replacen(pause_timer_target, pause_timer_replacement, 1);

        let play_timer_target = "    Timer {\n        id: playTimer\n        interval: 10\n        onTriggered: {\n            player.play();\n        }\n    }";
        let play_timer_replacement = concat!(
            "    Timer {\n",
            "        id: playTimer\n",
            "        interval: 10\n",
            "        onTriggered: {\n",
            "            if (main.restartOnResume) {\n",
            "                try { player.player.position = 0; } catch(e) {}\n",
            "            }\n",
            "            player.play();\n",
            "        }\n",
            "    }"
        );
        out = out.replacen(play_timer_target, play_timer_replacement, 1);

        let completed_target = "    Component.onCompleted: {\n        startTimer.start();";
        let completed_replacement = "    Component.onCompleted: {\n        syncAnimatedLinuxConfig();\n        startTimer.start();";
        out = out.replacen(completed_target, completed_replacement, 1);

        let urls_target = "        } else if (videosConfig.length == 1) {\n            player.next(true, true);\n            if (!wasPlaying) {\n                main.pause();\n            }\n        }";
        let urls_replacement = "        } else if (videosConfig.length == 1) {\n            player.next(true, true);\n            if (!main.playing) {\n                primePauseTimer.restart();\n            }\n        }";
        out = out.replacen(urls_target, urls_replacement, 1);

        let start_timer_anchor = "    Timer {\n        id: startTimer";
        let prime_timer_inject = "    Timer {\n        id: primePauseTimer\n        interval: 450\n        repeat: false\n        onTriggered: {\n            if (!main.playing) {\n                player.pause();\n                if (main.restartOnResume) {\n                    try { player.player.position = 0; } catch(e) {}\n                }\n            }\n        }\n    }\n\n    Timer {\n        id: startTimer";
        out = out.replacen(start_timer_anchor, prime_timer_inject, 1);

        out
    }

    fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dst)?;
        for entry in std::fs::read_dir(src)? {
            let entry = entry?;
            let ty = entry.file_type()?;
            if ty.is_dir() {
                Self::copy_dir_recursive(&entry.path(), &dst.join(entry.file_name()))?;
            } else {
                std::fs::copy(entry.path(), dst.join(entry.file_name()))?;
            }
        }
        Ok(())
    }

    fn run_plasma_script(script: &str) -> Result<String, String> {
        let output = new_host_command("qdbus")
            .arg("org.kde.plasmashell")
            .arg("/PlasmaShell")
            .arg("org.kde.PlasmaShell.evaluateScript")
            .arg(script)
            .output()
            .map_err(|e| format!("Failed to execute qdbus: {}", e))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Plasma D-Bus script error: {}", stderr));
        }

        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    pub(crate) fn map_pause_policy(policy: u32) -> (i32, bool, i32) {
        match policy {
            0 => (3, false, 10),  // Never pause
            1 => (4, false, 10),  // Patched fullscreen-only mode
            2 => (0, false, 10),  // Maximized or fullscreen
            3 => (1, false, 10),  // Any active window
            4 => (3, true, 101),  // Pause whenever discharging on battery
            _ => (3, false, 10),
        }
    }

    pub fn set_debug_enabled(&self, enabled: bool) -> Result<(), String> {
        let script = format!(
            r#"
var allDesktops = desktops();
for (var i = 0; i < allDesktops.length; i++) {{
    var d = allDesktops[i];
    if (d.wallpaperPlugin !== "{plugin_id}") continue;
    d.currentConfigGroup = Array("Wallpaper", "{plugin_id}", "General");
    d.writeConfig("DebugEnabled", {enabled});
    d.writeConfig("ConfigRevision", (parseInt(d.readConfig("ConfigRevision")) || 0) + 1);
    d.reloadConfig();
}}
"#,
            plugin_id = REBORN_PLUGIN_ID,
            enabled = enabled
        );
        Self::run_plasma_script(&script)?;
        Ok(())
    }
}

impl WallpaperBackend for KdePlasmaBackend {
    fn name(&self) -> &'static str {
        "KDE Plasma 6 Native Backend"
    }

    fn is_available(&self) -> bool {
        let plasma_ok = new_host_command("qdbus")
            .arg("org.kde.plasmashell")
            .arg("/PlasmaShell")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);

        if !plasma_ok {
            return false;
        }

        let local_path = dirs::data_local_dir()
            .map(|p| p.join("plasma/wallpapers").join(REBORN_PLUGIN_ID).exists())
            .unwrap_or(false);
        let system_path = Path::new("/usr/share/plasma/wallpapers").join(REBORN_PLUGIN_ID).exists();

        local_path || system_path
    }

    fn apply(&self, wallpaper: &WallpaperItem, screen: Option<i32>, settings: &PlaybackSettings) -> Result<(), String> {
        let video_url = if wallpaper.file_path.starts_with("file://") {
            wallpaper.file_path.clone()
        } else {
            format!("file://{}", wallpaper.file_path)
        };

        let target_screen = screen.unwrap_or(-1);
        let fill_mode = settings.fill_mode;
        let (pause_mode, battery_pauses, battery_level) = Self::map_pause_policy(settings.pause_policy);
        let check_active_screen = settings.pause_detection_mode == "individual";
        let debug_enabled = settings.debug_enabled;
        let mute_mode = if settings.is_muted { 5 } else { 4 };
        let volume_val = (settings.volume as f64) / 100.0;
        let speed_val = settings.speed;
        let inactive_black = settings.inactive_black_screen;
        let inactive_blur = settings.inactive_blur;
        let restart_on_resume = settings.restart_on_resume;
        let blur_mode = if inactive_blur { 3 } else { 5 };
        let blur_radius = settings.blur_strength.clamp(1, 64);
        let user_paused = settings.is_paused;

        let video_config_json = serde_json::json!([{
            "filename": video_url,
            "enabled": true,
            "duration": 0,
            "customDuration": 0,
            "playbackRate": speed_val,
            "loop": true
        }])
        .to_string();

        let video_url_json = serde_json::to_string(&video_url)
            .unwrap_or_else(|_| format!("\"{}\"", video_url));

        // 2-stage PauseMode kickstart forces QtQuick onPlayingChanged edge trigger.
        let kickstart_script = format!(
            r#"
var allDesktops = desktops();
var target = {target_screen};
for (var i = 0; i < allDesktops.length; i++) {{
    var d = allDesktops[i];
    if (target === -1 || d.screen === target) {{
        d.wallpaperPlugin = "{plugin_id}";
        d.currentConfigGroup = Array("Wallpaper", "{plugin_id}", "General");
        d.writeConfig("PauseMode", 99);
        d.reloadConfig();
    }}
}}
"#,
            target_screen = target_screen,
            plugin_id = REBORN_PLUGIN_ID
        );
        let _ = Self::run_plasma_script(&kickstart_script);
        std::thread::sleep(std::time::Duration::from_millis(30));

        let script = format!(
            r#"
var allDesktops = desktops();
var target = {target_screen};
var videoUrl = {video_url_json};
var videoConfig = {video_config_json};

for (var i = 0; i < allDesktops.length; i++) {{
    var d = allDesktops[i];
    if (target === -1 || d.screen === target) {{
        d.wallpaperPlugin = "{plugin_id}";
        d.currentConfigGroup = Array("Wallpaper", "{plugin_id}", "General");
        d.writeConfig("VideoUrls", JSON.stringify(videoConfig));
        d.writeConfig("LastVideo", videoUrl);
        d.writeConfig("ResumeLastVideo", false);
        d.writeConfig("LastVideoPosition", 0);
        d.writeConfig("PlaybackRate", {speed_val});
        d.writeConfig("FillMode", {fill_mode});
        d.writeConfig("CheckWindowsActiveScreen", {check_active_screen});
        d.writeConfig("DebugEnabled", {debug_enabled});
        d.writeConfig("InactiveBlackScreen", {inactive_black});
        d.writeConfig("InactiveBlurScreen", {inactive_blur});
        d.writeConfig("RestartOnResume", {restart_on_resume});
        d.writeConfig("BlurMode", {blur_mode});
        d.writeConfig("BlurRadius", {blur_radius});
        d.writeConfig("BatteryPausesVideo", {battery_pauses});
        d.writeConfig("PauseBatteryLevel", {battery_level});
        d.writeConfig("PauseMode", {pause_mode});
        d.writeConfig("UserPaused", {user_paused});
        d.writeConfig("MuteMode", {mute_mode});
        d.writeConfig("Volume", {volume_val});
        d.writeConfig("ConfigRevision", (parseInt(d.readConfig("ConfigRevision")) || 0) + 1);
        d.reloadConfig();
    }}
}}
"#,
            target_screen = target_screen,
            plugin_id = REBORN_PLUGIN_ID,
            video_url_json = video_url_json,
            video_config_json = video_config_json,
            speed_val = speed_val,
            fill_mode = fill_mode,
            check_active_screen = check_active_screen,
            debug_enabled = debug_enabled,
            inactive_black = inactive_black,
            inactive_blur = inactive_blur,
            restart_on_resume = restart_on_resume,
            blur_mode = blur_mode,
            blur_radius = blur_radius,
            battery_pauses = battery_pauses,
            battery_level = battery_level,
            pause_mode = pause_mode,
            user_paused = user_paused,
            mute_mode = mute_mode,
            volume_val = volume_val
        );

        Self::run_plasma_script(&script)?;
        Ok(())
    }

    fn update_settings(&self, settings: &PlaybackSettings) -> Result<(), String> {
        let (pause_mode, battery_pauses, battery_level) = Self::map_pause_policy(settings.pause_policy);
        let check_active_screen = settings.pause_detection_mode == "individual";
        let debug_enabled = settings.debug_enabled;
        let inactive_black = settings.inactive_black_screen;
        let inactive_blur = settings.inactive_blur;
        let restart_on_resume = settings.restart_on_resume;
        let blur_mode = if inactive_blur { 3 } else { 5 };
        let blur_radius = settings.blur_strength.clamp(1, 64);
        let user_paused = settings.is_paused;

        // Mutate settings without touching VideoUrls so playback never restarts or unpauses.
        let script = format!(
            r#"
var allDesktops = desktops();
for (var i = 0; i < allDesktops.length; i++) {{
    var d = allDesktops[i];
    if (d.wallpaperPlugin !== "{plugin_id}") continue;
    d.currentConfigGroup = Array("Wallpaper", "{plugin_id}", "General");
    d.writeConfig("CheckWindowsActiveScreen", {check_active_screen});
    d.writeConfig("DebugEnabled", {debug_enabled});
    d.writeConfig("InactiveBlackScreen", {inactive_black});
    d.writeConfig("InactiveBlurScreen", {inactive_blur});
    d.writeConfig("RestartOnResume", {restart_on_resume});
    d.writeConfig("BlurMode", {blur_mode});
    d.writeConfig("BlurRadius", {blur_radius});
    d.writeConfig("BatteryPausesVideo", {battery_pauses});
    d.writeConfig("PauseBatteryLevel", {battery_level});
    d.writeConfig("PauseMode", {pause_mode});
    d.writeConfig("UserPaused", {user_paused});
    d.writeConfig("ConfigRevision", (parseInt(d.readConfig("ConfigRevision")) || 0) + 1);
    d.reloadConfig();
}}
"#,
            plugin_id = REBORN_PLUGIN_ID,
            check_active_screen = check_active_screen,
            debug_enabled = debug_enabled,
            inactive_black = inactive_black,
            inactive_blur = inactive_blur,
            restart_on_resume = restart_on_resume,
            blur_mode = blur_mode,
            blur_radius = blur_radius,
            battery_pauses = battery_pauses,
            battery_level = battery_level,
            pause_mode = pause_mode,
            user_paused = user_paused
        );
        Self::run_plasma_script(&script)?;
        Ok(())
    }

    fn pause(&self, screen: Option<i32>, settings: &PlaybackSettings) -> Result<(), String> {
        let target_screen = screen.unwrap_or(-1);
        let inactive_black = settings.inactive_black_screen;
        let inactive_blur = settings.inactive_blur;
        let restart_on_resume = settings.restart_on_resume;
        let blur_mode = if inactive_blur { 3 } else { 5 };
        let blur_radius = settings.blur_strength.clamp(1, 64);

        let script = format!(
            r#"
var allDesktops = desktops();
var target = {target_screen};
for (var i = 0; i < allDesktops.length; i++) {{
    var d = allDesktops[i];
    if (target === -1 || d.screen === target) {{
        d.currentConfigGroup = Array("Wallpaper", "{plugin_id}", "General");
        d.writeConfig("InactiveBlackScreen", {inactive_black});
        d.writeConfig("InactiveBlurScreen", {inactive_blur});
        d.writeConfig("RestartOnResume", {restart_on_resume});
        d.writeConfig("BlurMode", {blur_mode});
        d.writeConfig("BlurRadius", {blur_radius});
        d.writeConfig("UserPaused", true);
        d.writeConfig("ConfigRevision", (parseInt(d.readConfig("ConfigRevision")) || 0) + 1);
        d.reloadConfig();
    }}
}}
"#,
            target_screen = target_screen,
            plugin_id = REBORN_PLUGIN_ID,
            inactive_black = inactive_black,
            inactive_blur = inactive_blur,
            restart_on_resume = restart_on_resume,
            blur_mode = blur_mode,
            blur_radius = blur_radius
        );
        Self::run_plasma_script(&script)?;
        Ok(())
    }

    fn resume(&self, screen: Option<i32>, settings: &PlaybackSettings, _wallpaper: Option<&WallpaperItem>) -> Result<(), String> {
        let target_screen = screen.unwrap_or(-1);
        let (pause_mode, battery_pauses, battery_level) = Self::map_pause_policy(settings.pause_policy);
        let check_active_screen = settings.pause_detection_mode == "individual";
        let debug_enabled = settings.debug_enabled;
        let inactive_black = settings.inactive_black_screen;
        let inactive_blur = settings.inactive_blur;
        let restart_on_resume = settings.restart_on_resume;
        let blur_mode = if inactive_blur { 3 } else { 5 };
        let blur_radius = settings.blur_strength.clamp(1, 64);

        let restart_script = if settings.restart_on_resume {
            "        d.writeConfig(\"ResumeLastVideo\", false);\n        d.writeConfig(\"LastVideoPosition\", 0);\n"
        } else {
            ""
        };

        let kickstart_script = format!(
            r#"
var allDesktops = desktops();
var target = {target_screen};
for (var i = 0; i < allDesktops.length; i++) {{
    var d = allDesktops[i];
    if (target === -1 || d.screen === target) {{
        d.currentConfigGroup = Array("Wallpaper", "{plugin_id}", "General");
        d.writeConfig("PauseMode", 99);
        d.reloadConfig();
    }}
}}
"#,
            target_screen = target_screen,
            plugin_id = REBORN_PLUGIN_ID
        );
        let _ = Self::run_plasma_script(&kickstart_script);
        std::thread::sleep(std::time::Duration::from_millis(30));

        let script = format!(
            r#"
var allDesktops = desktops();
var target = {target_screen};
for (var i = 0; i < allDesktops.length; i++) {{
    var d = allDesktops[i];
    if (target === -1 || d.screen === target) {{
        d.currentConfigGroup = Array("Wallpaper", "{plugin_id}", "General");
{restart_script}        d.writeConfig("CheckWindowsActiveScreen", {check_active_screen});
        d.writeConfig("DebugEnabled", {debug_enabled});
        d.writeConfig("InactiveBlackScreen", {inactive_black});
        d.writeConfig("InactiveBlurScreen", {inactive_blur});
        d.writeConfig("RestartOnResume", {restart_on_resume});
        d.writeConfig("BlurMode", {blur_mode});
        d.writeConfig("BlurRadius", {blur_radius});
        d.writeConfig("BatteryPausesVideo", {battery_pauses});
        d.writeConfig("PauseBatteryLevel", {battery_level});
        d.writeConfig("PauseMode", {pause_mode});
        d.writeConfig("UserPaused", false);
        d.writeConfig("ConfigRevision", (parseInt(d.readConfig("ConfigRevision")) || 0) + 1);
        d.reloadConfig();
    }}
}}
"#,
            target_screen = target_screen,
            plugin_id = REBORN_PLUGIN_ID,
            restart_script = restart_script,
            check_active_screen = check_active_screen,
            debug_enabled = debug_enabled,
            inactive_black = inactive_black,
            inactive_blur = inactive_blur,
            restart_on_resume = restart_on_resume,
            blur_mode = blur_mode,
            blur_radius = blur_radius,
            battery_pauses = battery_pauses,
            battery_level = battery_level,
            pause_mode = pause_mode
        );
        Self::run_plasma_script(&script)?;
        Ok(())
    }

    fn set_volume(&self, volume: u32, muted: bool) -> Result<(), String> {
        let mute_mode = if muted { 5 } else { 4 };
        let volume_val = (volume as f64) / 100.0;
        let script = format!(
            r#"
var allDesktops = desktops();
for (var i = 0; i < allDesktops.length; i++) {{
    var d = allDesktops[i];
    if (d.wallpaperPlugin !== "{plugin_id}") continue;
    d.currentConfigGroup = Array("Wallpaper", "{plugin_id}", "General");
    d.writeConfig("Volume", {volume_val});
    d.writeConfig("MuteMode", {mute_mode});
    d.writeConfig("ConfigRevision", (parseInt(d.readConfig("ConfigRevision")) || 0) + 1);
    d.reloadConfig();
}}
"#,
            plugin_id = REBORN_PLUGIN_ID,
            volume_val = volume_val,
            mute_mode = mute_mode
        );
        Self::run_plasma_script(&script)?;
        Ok(())
    }

    fn set_speed(&self, speed: f32) -> Result<(), String> {
        let script = format!(
            r#"
var allDesktops = desktops();
for (var i = 0; i < allDesktops.length; i++) {{
    var d = allDesktops[i];
    if (d.wallpaperPlugin !== "{plugin_id}") continue;
    d.currentConfigGroup = Array("Wallpaper", "{plugin_id}", "General");
    var current = d.readConfig("VideoUrls");
    try {{
        var parsed = JSON.parse(current);
        for (var j = 0; j < parsed.length; j++) {{
            parsed[j].playbackRate = {speed};
        }}
        d.writeConfig("VideoUrls", JSON.stringify(parsed));
    }} catch(e) {{}}
    d.writeConfig("PlaybackRate", {speed});
    d.writeConfig("ConfigRevision", (parseInt(d.readConfig("ConfigRevision")) || 0) + 1);
    d.reloadConfig();
}}
"#,
            plugin_id = REBORN_PLUGIN_ID,
            speed = speed
        );
        Self::run_plasma_script(&script)?;
        Ok(())
    }

    fn set_geometry(&self, fill_mode: u32, _pan_x: f32, _pan_y: f32) -> Result<(), String> {
        let script = format!(
            r#"
var allDesktops = desktops();
for (var i = 0; i < allDesktops.length; i++) {{
    var d = allDesktops[i];
    if (d.wallpaperPlugin !== "{plugin_id}") continue;
    d.currentConfigGroup = Array("Wallpaper", "{plugin_id}", "General");
    d.writeConfig("FillMode", {fill_mode});
    d.writeConfig("ConfigRevision", (parseInt(d.readConfig("ConfigRevision")) || 0) + 1);
    d.reloadConfig();
}}
"#,
            plugin_id = REBORN_PLUGIN_ID,
            fill_mode = fill_mode
        );
        Self::run_plasma_script(&script)?;
        Ok(())
    }

    fn stop(&self, screen: Option<i32>, _settings: &PlaybackSettings) -> Result<(), String> {
        let target_screen = screen.unwrap_or(-1);
        let fallback_img = crate::wallpaper::WallpaperManager::find_default_system_wallpaper();
        let fallback_json = serde_json::to_string(&fallback_img).unwrap_or_else(|_| format!("\"{}\"", fallback_img));
        let script = format!(
            r#"
var allDesktops = desktops();
var target = {target_screen};
for (var i = 0; i < allDesktops.length; i++) {{
    var d = allDesktops[i];
    if (target === -1 || d.screen === target) {{
        d.wallpaperPlugin = "org.kde.image";
        d.currentConfigGroup = Array("Wallpaper", "org.kde.image", "General");
        var existingImg = d.readConfig("Image");
        if (!existingImg || existingImg.length === 0) {{
            d.writeConfig("Image", {fallback_json});
        }}
        d.writeConfig("FillMode", 2);
        d.reloadConfig();
    }}
}}
"#,
            target_screen = target_screen,
            fallback_json = fallback_json
        );
        Self::run_plasma_script(&script)?;
        Ok(())
    }
}
