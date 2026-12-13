// Copyright (C) 2026 Animated Linux Contributors
// GPL-3.0-or-later

use super::backend::{PlaybackSettings, WallpaperBackend, WallpaperItem};
use crate::new_host_command;
use std::path::Path;

const CATSOUT_PLUGIN_ID: &str = "com.github.catsout.wallpaperEngineKde";
const PATCH_MARKER: &str = "// ANIMATED_LINUX_PATCH_V5";

pub const MPV_BACKEND_QML: &str = r##"// ANIMATED_LINUX_PATCH_V4
import QtQuick 2.15
import Qt5Compat.GraphicalEffects
import com.github.catsout.wallpaperEngineKde 1.2
import ".."

Item {
    id: videoItem
    anchors.fill: parent
    property alias source: player.source
    property alias fadeRect: fadeRect
    property alias blurEffect: blurEffect
    readonly property int displayMode: background.displayMode
    readonly property real videoRate: background.speed
    readonly property int targetFps: background.targetFps
    readonly property bool stats: background.mpvStats
    property bool primed: false

    property var volumeFade: Common.createVolumeFade(
        videoItem,
        Qt.binding(function() { return (background.mute || !background.ok) ? 0 : background.volume; }),
        (volume) => { player.volume = volume; }
    )

    onDisplayModeChanged: {
        if (videoItem.displayMode == Common.DisplayMode.Crop) {
            player.setProperty("keepaspect", true);
            player.setProperty("panscan", 1.0);
        } else if (videoItem.displayMode == Common.DisplayMode.Aspect) {
            player.setProperty("keepaspect", true);
            player.setProperty("panscan", 0.0);
        } else if (videoItem.displayMode == Common.DisplayMode.Scale) {
            player.setProperty("keepaspect", false);
            player.setProperty("panscan", 0.0);
        }
    }

    onStatsChanged: {
        player.command(["script-binding", "stats/display-stats-toggle"]);
    }

    onVideoRateChanged: player.setProperty("speed", videoRate)

    function applyTargetFps() {
        player.setProperty("vf", targetFps > 0 ? ("fps=" + targetFps) : "");
    }

    onTargetFpsChanged: applyTargetFps()

    onSourceChanged: {
        if (source && source.toString().length > 0) {
            primed = false;
            pauseTimer.stop();
            player.play();
            primeSafetyTimer.restart();
        }
    }

    Timer {
        id: primeSafetyTimer
        interval: 1500
        repeat: false
        running: false
        onTriggered: {
            videoItem.primed = true;
            if (!background.ok) {
                player.pause();
                if (background.restartOnResume) {
                    player.command(["seek", "0", "absolute"]);
                }
            }
        }
    }

    Mpv {
        id: player
        anchors.fill: parent
        mute: background.mute || !background.ok
        volume: 0
        Connections {
            ignoreUnknownSignals: true
            function onFirstFrame() {
                videoItem.primed = true;
                primeSafetyTimer.stop();
                background.sig_backendFirstFrame("mpv");
                if (!background.ok) {
                    player.pause();
                    if (background.restartOnResume) {
                        player.command(["seek", "0", "absolute"]);
                    }
                }
            }
        }
    }

    FastBlur {
        id: blurEffect
        anchors.fill: player
        source: player
        radius: (background.inactiveBlur && !background.ok) ? background.blurRadius : 0
        visible: background.inactiveBlur && (!background.ok || radius > 0.001)
        z: 998
        Behavior on radius {
            enabled: background.inactiveBlur
            NumberAnimation { duration: 350; easing.type: Easing.InOutQuad }
        }
    }

    Rectangle {
        id: fadeRect
        anchors.fill: parent
        color: "#000000"
        opacity: (background.inactiveBlack && !background.ok) ? 1.0 : 0.0
        visible: background.inactiveBlack && (!background.ok || opacity > 0.001)
        z: 999
        Behavior on opacity {
            enabled: background.inactiveBlack
            NumberAnimation { duration: 350; easing.type: Easing.InOutQuad }
        }
    }

    Component.onCompleted: {
        background.nowBackend = "mpv";
        videoItem.displayModeChanged();
        videoItem.applyTargetFps();
        if (source && source.toString().length > 0) {
            primed = false;
            player.play();
            primeSafetyTimer.restart();
        }
    }

    function play() {
        pauseTimer.stop();
        if (background.restartOnResume) {
            player.command(["seek", "0", "absolute"]);
        }
        player.play();
        volumeFade.start();
    }

    function pause() {
        volumeFade.stop();
        if (!primed && primeSafetyTimer.running) {
            return;
        }
        pauseTimer.restart();
    }

    Timer {
        id: pauseTimer
        running: false
        repeat: false
        interval: (background.inactiveBlack || background.inactiveBlur) ? 360 : 50
        onTriggered: {
            if (!background.ok) {
                player.pause();
                if (background.restartOnResume) {
                    player.command(["seek", "0", "absolute"]);
                }
            }
        }
    }

    Connections {
        target: background
        ignoreUnknownSignals: true
        function onRestartOnResumeChanged() {
            if (!background.ok && background.restartOnResume) {
                player.command(["seek", "0", "absolute"]);
            }
        }
    }

    function getMouseTarget() {
    }
}
"##;

pub const QTMULTIMEDIA_BACKEND_QML: &str = r##"// ANIMATED_LINUX_PATCH_V4
import QtQuick 2.15
import Qt5Compat.GraphicalEffects
import QtMultimedia
import ".."

Item {
    id: videoItem
    anchors.fill: parent
    property alias source: player.source
    property alias fadeRect: fadeRect
    property alias blurEffect: blurEffect
    property int displayMode: background.displayMode
    property bool primed: false

    property var volumeFade: Common.createVolumeFade(
        videoItem,
        Qt.binding(function() { return (background.mute || !background.ok) ? 0 : background.volume; }),
        (volume) => { audioOut.volume = volume / 100.0; }
    )

    onDisplayModeChanged: {
        if (displayMode == Common.DisplayMode.Scale)
            videoView.fillMode = VideoOutput.Stretch;
        else if (displayMode == Common.DisplayMode.Aspect)
            videoView.fillMode = VideoOutput.PreserveAspectFit;
        else if (displayMode == Common.DisplayMode.Crop)
            videoView.fillMode = VideoOutput.PreserveAspectCrop;
    }

    onSourceChanged: {
        if (source && source.toString().length > 0) {
            primed = false;
            pauseTimer.stop();
            player.play();
            primeSafetyTimer.restart();
        }
    }

    Timer {
        id: primeSafetyTimer
        interval: 1500
        repeat: false
        running: false
        onTriggered: {
            videoItem.primed = true;
            if (!background.ok) {
                player.pause();
                if (background.restartOnResume) {
                    try { player.position = 0; } catch(e) {}
                }
            }
        }
    }

    VideoOutput {
        id: videoView
        anchors.fill: parent
    }

    AudioOutput {
        id: audioOut
        volume: 0.0
        muted: background.mute || !background.ok
    }

    MediaPlayer {
        id: player
        loops: MediaPlayer.Infinite
        playbackRate: background.speed
        videoOutput: videoView
        audioOutput: audioOut

        onPositionChanged: {
            if (!primed && player.position > 0) {
                primed = true;
                primeSafetyTimer.stop();
                background.sig_backendFirstFrame("QtMultimedia");
                if (!background.ok) {
                    player.pause();
                    if (background.restartOnResume) {
                        try { player.position = 0; } catch(e) {}
                    }
                }
            }
        }
    }

    FastBlur {
        id: blurEffect
        anchors.fill: videoView
        source: videoView
        radius: (background.inactiveBlur && !background.ok) ? background.blurRadius : 0
        visible: background.inactiveBlur && (!background.ok || radius > 0.001)
        z: 998
        Behavior on radius {
            enabled: background.inactiveBlur
            NumberAnimation { duration: 350; easing.type: Easing.InOutQuad }
        }
    }

    Rectangle {
        id: fadeRect
        anchors.fill: parent
        color: "#000000"
        opacity: (background.inactiveBlack && !background.ok) ? 1.0 : 0.0
        visible: background.inactiveBlack && (!background.ok || opacity > 0.001)
        z: 999
        Behavior on opacity {
            enabled: background.inactiveBlack
            NumberAnimation { duration: 350; easing.type: Easing.InOutQuad }
        }
    }

    Component.onCompleted: {
        background.nowBackend = "QtMultimedia";
        videoItem.displayModeChanged();
        if (source && source.toString().length > 0) {
            primed = false;
            player.play();
            primeSafetyTimer.restart();
        }
    }

    function play() {
        pauseTimer.stop();
        if (background.restartOnResume) {
            try { player.position = 0; } catch(e) {}
        }
        player.play();
        volumeFade.start();
    }

    function pause() {
        volumeFade.stop();
        if (!primed && primeSafetyTimer.running) {
            return;
        }
        pauseTimer.restart();
    }

    Timer {
        id: pauseTimer
        running: false
        repeat: false
        interval: (background.inactiveBlack || background.inactiveBlur) ? 360 : 50
        onTriggered: {
            if (!background.ok) {
                player.pause();
                if (background.restartOnResume) {
                    try { player.position = 0; } catch(e) {}
                }
            }
        }
    }

    Connections {
        target: background
        ignoreUnknownSignals: true
        function onRestartOnResumeChanged() {
            if (!background.ok && background.restartOnResume) {
                try { player.position = 0; } catch(e) {}
            }
        }
    }

    function getMouseTarget() {
    }
}
"##;

pub struct KdePlasmaMpvBackend;

impl KdePlasmaMpvBackend {
    pub fn new() -> Self {
        Self::ensure_local_patch();
        Self
    }

    pub fn ensure_local_patch() {
        let local_dir = match dirs::data_local_dir() {
            Some(d) => d.join("plasma/wallpapers").join(CATSOUT_PLUGIN_ID),
            None => return,
        };
        let sys_dir = Path::new("/usr/share/plasma/wallpapers").join(CATSOUT_PLUGIN_ID);

        if !sys_dir.exists() && !local_dir.exists() {
            return;
        }

        if !local_dir.exists() && sys_dir.exists() {
            if let Err(e) = Self::copy_dir_recursive(&sys_dir, &local_dir) {
                eprintln!("[AnimatedLinux] Failed to mirror Catsout MPV plugin: {}", e);
                return;
            }
        }

        let main_xml = local_dir.join("contents/config/main.xml");
        let main_qml = local_dir.join("contents/ui/main.qml");
        let mpv_qml = local_dir.join("contents/ui/backend/Mpv.qml");
        let qt_qml = local_dir.join("contents/ui/backend/QtMultimedia.qml");

        // Self-heal corrupted or outdated main.qml by syncing from the upstream system copy.
        if sys_dir.exists() {
            let needs_reset = std::fs::read_to_string(&main_qml)
                .map(|c| {
                    !c.contains(PATCH_MARKER)
                        || c.matches("property int    blurMode:").count() > 1
                        || c.matches("property bool   restartOnResume:").count() > 1
                        || c.matches("property bool   userPaused:").count() > 1
                })
                .unwrap_or(true);
            if needs_reset {
                for rel in ["contents/config/main.xml", "contents/ui/main.qml"] {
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

        if main_qml.exists() {
            if let Ok(qml) = std::fs::read_to_string(&main_qml) {
                let patched = Self::patch_main_qml(&qml);
                if patched != qml {
                    let _ = std::fs::write(&main_qml, patched);
                    changed = true;
                }
            }
        }

        if mpv_qml.exists() {
            let cur = std::fs::read_to_string(&mpv_qml).unwrap_or_default();
            if cur != MPV_BACKEND_QML {
                let _ = std::fs::write(&mpv_qml, MPV_BACKEND_QML);
                changed = true;
            }
        }

        if qt_qml.exists() {
            let cur = std::fs::read_to_string(&qt_qml).unwrap_or_default();
            if cur != QTMULTIMEDIA_BACKEND_QML {
                let _ = std::fs::write(&qt_qml, QTMULTIMEDIA_BACKEND_QML);
                changed = true;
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
                "BlurMode",
                "    <entry name=\"BlurMode\" type=\"Int\">\n      <label>Blur mode (3: paused, 5: never)</label>\n      <default>5</default>\n    </entry>\n",
            ),
            (
                "BlurRadius",
                "    <entry name=\"BlurRadius\" type=\"Int\">\n      <label>Blur strength radius</label>\n      <default>32</default>\n    </entry>\n",
            ),
            (
                "RestartOnResume",
                "    <entry name=\"RestartOnResume\" type=\"Bool\">\n      <label>Restart animation from beginning on resume</label>\n      <default>false</default>\n    </entry>\n",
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

    pub(crate) fn patch_main_qml(qml: &str) -> String {
        let has_duplicates = qml.matches("property int    blurMode:").count() > 1
            || qml.matches("property bool   inactiveBlack:").count() > 1
            || qml.matches("property bool   inactiveBlur:").count() > 1
            || qml.matches("property int    blurRadius:").count() > 1
            || qml.matches("property bool   restartOnResume:").count() > 1
            || qml.matches("property bool   userPaused:").count() > 1;
        if qml.contains(PATCH_MARKER) && !has_duplicates {
            return qml.to_string();
        }
        let mut out = qml.to_string();

        // Remove any legacy duplicate property lines left by older patchers.
        for dup in [
            "    property bool   inactiveBlackScreen: wallpaper.configuration.InactiveBlackScreen\n",
            "    property bool   restartOnResume: wallpaper.configuration.RestartOnResume\n",
            "    property bool   userPaused: wallpaper.configuration.UserPaused\n",
        ] {
            out = out.replace(dup, "");
        }

        let props_anchor = "    property int    pauseBatPercent: wallpaper.configuration.PauseBatPercent";
        let props_block = concat!(
            "    property int    pauseBatPercent: wallpaper.configuration.PauseBatPercent\n",
            "    // ANIMATED_LINUX_PATCH_V5\n",
            "    property int    blurMode: 5\n",
            "    property bool   inactiveBlack: false\n",
            "    property bool   inactiveBlur: false\n",
            "    property int    blurRadius: 32\n",
            "    property int    targetFps: 0\n",
            "    property bool   restartOnResume: false\n",
            "    property bool   userPaused: false\n",
            "    property int    configRevision: wallpaper.configuration.ConfigRevision || 0\n\n",
            "    function readBoolCfg(val) {\n",
            "        return val === true || val === \"true\" || val === 1 || val === \"1\";\n",
            "    }\n\n",
            "    function syncAnimatedLinuxConfig() {\n",
            "        const rawBlack = readBoolCfg(wallpaper.configuration.InactiveBlackScreen);\n",
            "        const rawBlurFlag = readBoolCfg(wallpaper.configuration.InactiveBlurScreen);\n",
            "        const bm = wallpaper.configuration.BlurMode !== undefined ? parseInt(wallpaper.configuration.BlurMode) : 5;\n",
            "        background.blurMode = isNaN(bm) ? 5 : bm;\n",
            "        background.inactiveBlack = rawBlack;\n",
            "        background.inactiveBlur = rawBlurFlag || background.blurMode === 3;\n",
            "        const parsedRadius = parseInt(wallpaper.configuration.BlurRadius);\n",
            "        background.blurRadius = (!isNaN(parsedRadius) && parsedRadius > 0) ? Math.min(64, Math.max(1, parsedRadius)) : 32;\n",
            "        const parsedFps = parseInt(wallpaper.configuration.Fps);\n",
            "        background.targetFps = (!isNaN(parsedFps) && parsedFps > 0) ? parsedFps : 0;\n",
            "        background.restartOnResume = readBoolCfg(wallpaper.configuration.RestartOnResume);\n",
            "        background.userPaused = readBoolCfg(wallpaper.configuration.UserPaused);\n",
            "    }\n\n",
            "    onConfigRevisionChanged: syncAnimatedLinuxConfig()\n\n",
            "    Connections {\n",
            "        target: wallpaper.configuration\n",
            "        ignoreUnknownSignals: true\n",
            "        function onValueChanged() {\n",
            "            background.syncAnimatedLinuxConfig();\n",
            "        }\n",
            "    }\n\n",
            "    Connections {\n",
            "        target: wallpaper\n",
            "        ignoreUnknownSignals: true\n",
            "        function onConfigurationChanged() {\n",
            "            background.syncAnimatedLinuxConfig();\n",
            "        }\n",
            "    }"
        );

        // Replace the entire slice between pauseBatPercent and curOpt so prior patch versions never stack.
        let cur_opt_anchor = "    property var curOpt:";
        if let Some(start) = out.find(props_anchor) {
            if let Some(rel_end) = out[start..].find(cur_opt_anchor) {
                let end = start + rel_end;
                out.replace_range(start..end, &format!("{}\n\n", props_block));
            } else {
                out = out.replacen(props_anchor, props_block, 1);
            }
        }

        // Normalize onPerOptChangedChanged so legacy V3 assignments are not duplicated alongside syncAnimatedLinuxConfig().
        let per_opt_start = "    onPerOptChangedChanged: {";
        let per_opt_read = "        pyext.read_wallpaper_config(workshopid)";
        if let Some(start) = out.find(per_opt_start) {
            if let Some(rel_end) = out[start..].find(per_opt_read) {
                let end = start + rel_end;
                out.replace_range(
                    start..end,
                    "    onPerOptChangedChanged: {\n        background.syncAnimatedLinuxConfig();\n",
                );
            }
        }

        // Include !background.userPaused in the ok binding regardless of upstream version.
        if !out.contains("!background.userPaused") && !out.contains("!userPaused") {
            out = out.replacen(
                "property bool   ok: !windowModel.reqPause",
                "property bool   ok: !background.userPaused && !windowModel.reqPause",
                1,
            );
        }

        // Guard autoPause against null backendLoader.item and eliminate the 5s startup stall timer.
        if !out.contains("if (!backendLoader.item) return;") {
            out = out.replacen(
                "    function autoPause() {\n        background.ok",
                "    function autoPause() {\n        if (!backendLoader.item) return;\n        background.ok",
                1,
            );
        }
        out = out.replacen("lauchPauseTimer.start();", "background.autoPause();", 1);

        // Remove any misplaced sync call injected into hookTimer by V4 and place it in background.Component.onCompleted.
        out = out.replace(
            "        Component.onCompleted: {\n        background.syncAnimatedLinuxConfig();\n",
            "        Component.onCompleted: {\n",
        );
        let bg_completed = "    Component.onCompleted: {\n        // load first backend";
        let bg_completed_patched = "    Component.onCompleted: {\n        background.syncAnimatedLinuxConfig();\n        // load first backend";
        if out.contains(bg_completed) && !out.contains(bg_completed_patched) {
            out = out.replacen(bg_completed, bg_completed_patched, 1);
        }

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
        super::plasma_dbus::evaluate_script(script)
    }

    fn map_pause_policy(policy: u32) -> (i32, bool) {
        let pause_mode = match policy {
            0 => 0, // Never pause
            1 => 5, // Fullscreen
            2 => 2, // Maximized
            3 => 1, // Any window
            _ => 0,
        };
        (pause_mode, policy == 4)
    }

    fn map_display_mode(fill_mode: u32) -> i32 {
        match fill_mode {
            0 => 2, // Stretch
            1 => 0, // Aspect fit
            2 => 1, // Crop / zoom
            _ => 1,
        }
    }
}

impl WallpaperBackend for KdePlasmaMpvBackend {
    fn name(&self) -> &'static str {
        "KDE Plasma 6 Native Backend (MPV)"
    }

    fn is_available(&self) -> bool {
        if !super::plasma_dbus::is_plasma_available() {
            return false;
        }

        let local_path = dirs::data_local_dir()
            .map(|p| p.join("plasma/wallpapers").join(CATSOUT_PLUGIN_ID).exists())
            .unwrap_or(false);
        let system_path = Path::new("/usr/share/plasma/wallpapers").join(CATSOUT_PLUGIN_ID).exists();

        local_path || system_path
    }

    fn apply(&self, wallpaper: &WallpaperItem, screen: Option<i32>, settings: &PlaybackSettings) -> Result<(), String> {
        let video_path = if wallpaper.file_path.starts_with("file://") {
            wallpaper.file_path.clone()
        } else {
            format!("file://{}", wallpaper.file_path)
        };
        let video_source = format!("{}+video", video_path);
        let video_source_json = serde_json::to_string(&video_source)
            .unwrap_or_else(|_| format!("\"{}\"", video_source));

        let target_screen = screen.unwrap_or(-1);
        let display_mode = Self::map_display_mode(settings.fill_mode);
        let (pause_mode, pause_on_bat) = Self::map_pause_policy(settings.pause_policy);
        let pause_detection_mode = &settings.pause_detection_mode;
        let main_screen = settings.main_display_id;
        let is_muted = settings.is_muted;
        let volume = settings.volume;
        let speed = settings.speed;
        let inactive_black = settings.inactive_black_screen;
        let inactive_blur = settings.inactive_blur;
        let blur_mode = if inactive_blur { 3 } else { 5 };
        let blur_radius = settings.blur_strength.clamp(1, 64);
        let restart_on_resume = settings.restart_on_resume;
        let is_paused = settings.is_paused;
        let hwdec = if settings.hardware_accel { "auto-safe" } else { "no" };
        let target_fps = settings.target_fps;

        let script = format!(
            r#"
var allDesktops = desktops();
var target = {target_screen};
var mainScreen = {main_screen};
var detectionMode = "{pause_detection_mode}";
var videoSource = {video_source_json};

for (var i = 0; i < allDesktops.length; i++) {{
    var d = allDesktops[i];
    if (target === -1 || d.screen === target) {{
        d.wallpaperPlugin = "{plugin_id}";
        d.currentConfigGroup = Array("Wallpaper", "{plugin_id}", "General");
        d.writeConfig("VideoBackend", 1);
        d.writeConfig("WallpaperSource", videoSource);
        d.writeConfig("DisplayMode", {display_mode});
        d.writeConfig("PauseMode", {pause_mode});
        var filterByScreen = (detectionMode === "individual");
        if (detectionMode === "main") {{
            filterByScreen = (d.screen === mainScreen);
        }}
        d.writeConfig("PauseFilterByScreen", filterByScreen);
        d.writeConfig("PauseDetectionMode", detectionMode);
        d.writeConfig("MainDisplayId", mainScreen);
        d.writeConfig("PauseOnBatPower", {pause_on_bat});
        d.writeConfig("Fps", {target_fps});
        d.writeConfig("MuteAudio", {is_muted});
        d.writeConfig("Volume", {volume});
        d.writeConfig("Speed", {speed});
        d.writeConfig("InactiveBlackScreen", {inactive_black});
        d.writeConfig("InactiveBlurScreen", {inactive_blur});
        d.writeConfig("BlurMode", {blur_mode});
        d.writeConfig("BlurRadius", {blur_radius});
        d.writeConfig("MpvHwdec", "{hwdec}");
        d.writeConfig("RestartOnResume", {restart_on_resume});
        d.writeConfig("UserPaused", {is_paused});
        d.writeConfig("ConfigRevision", (parseInt(d.readConfig("ConfigRevision")) || 0) + 1);
        d.reloadConfig();
    }}
}}
"#,
            target_screen = target_screen,
            main_screen = main_screen,
            pause_detection_mode = pause_detection_mode,
            video_source_json = video_source_json,
            plugin_id = CATSOUT_PLUGIN_ID,
            display_mode = display_mode,
            pause_mode = pause_mode,
            pause_on_bat = pause_on_bat,
            target_fps = target_fps,
            is_muted = is_muted,
            volume = volume,
            speed = speed,
            inactive_black = inactive_black,
            inactive_blur = inactive_blur,
            blur_mode = blur_mode,
            blur_radius = blur_radius,
            hwdec = hwdec,
            restart_on_resume = restart_on_resume,
            is_paused = is_paused,
        );

        Self::run_plasma_script(&script)?;
        Ok(())
    }

    fn update_settings(&self, settings: &PlaybackSettings) -> Result<(), String> {
        let display_mode = Self::map_display_mode(settings.fill_mode);
        let (pause_mode, pause_on_bat) = Self::map_pause_policy(settings.pause_policy);
        let pause_detection_mode = &settings.pause_detection_mode;
        let main_screen = settings.main_display_id;
        let inactive_black = settings.inactive_black_screen;
        let inactive_blur = settings.inactive_blur;
        let blur_mode = if inactive_blur { 3 } else { 5 };
        let blur_radius = settings.blur_strength.clamp(1, 64);
        let restart_on_resume = settings.restart_on_resume;
        let is_paused = settings.is_paused;
        let hwdec = if settings.hardware_accel { "auto-safe" } else { "no" };
        let target_fps = settings.target_fps;

        let script = format!(
            r#"
var allDesktops = desktops();
var mainScreen = {main_screen};
var detectionMode = "{pause_detection_mode}";

for (var i = 0; i < allDesktops.length; i++) {{
    var d = allDesktops[i];
    if (d.wallpaperPlugin !== "{plugin_id}") continue;
    d.currentConfigGroup = Array("Wallpaper", "{plugin_id}", "General");
    d.writeConfig("DisplayMode", {display_mode});
    d.writeConfig("PauseMode", {pause_mode});
    var filterByScreen = (detectionMode === "individual");
    if (detectionMode === "main") {{
        filterByScreen = (d.screen === mainScreen);
    }}
    d.writeConfig("PauseFilterByScreen", filterByScreen);
    d.writeConfig("PauseDetectionMode", detectionMode);
    d.writeConfig("MainDisplayId", mainScreen);
    d.writeConfig("PauseOnBatPower", {pause_on_bat});
    d.writeConfig("Fps", {target_fps});
    d.writeConfig("InactiveBlackScreen", {inactive_black});
    d.writeConfig("InactiveBlurScreen", {inactive_blur});
    d.writeConfig("BlurMode", {blur_mode});
    d.writeConfig("BlurRadius", {blur_radius});
    d.writeConfig("MpvHwdec", "{hwdec}");
    d.writeConfig("RestartOnResume", {restart_on_resume});
    d.writeConfig("UserPaused", {is_paused});
    d.writeConfig("ConfigRevision", (parseInt(d.readConfig("ConfigRevision")) || 0) + 1);
    d.reloadConfig();
}}
"#,
            main_screen = main_screen,
            pause_detection_mode = pause_detection_mode,
            plugin_id = CATSOUT_PLUGIN_ID,
            display_mode = display_mode,
            pause_mode = pause_mode,
            pause_on_bat = pause_on_bat,
            target_fps = target_fps,
            inactive_black = inactive_black,
            inactive_blur = inactive_blur,
            blur_mode = blur_mode,
            blur_radius = blur_radius,
            hwdec = hwdec,
            restart_on_resume = restart_on_resume,
            is_paused = is_paused
        );
        Self::run_plasma_script(&script)?;
        Ok(())
    }

    fn pause(&self, screen: Option<i32>, settings: &PlaybackSettings) -> Result<(), String> {
        let target_screen = screen.unwrap_or(-1);
        let inactive_black = settings.inactive_black_screen;
        let inactive_blur = settings.inactive_blur;
        let blur_mode = if inactive_blur { 3 } else { 5 };
        let blur_radius = settings.blur_strength.clamp(1, 64);
        let restart_on_resume = settings.restart_on_resume;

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
        d.writeConfig("BlurMode", {blur_mode});
        d.writeConfig("BlurRadius", {blur_radius});
        d.writeConfig("RestartOnResume", {restart_on_resume});
        d.writeConfig("UserPaused", true);
        d.writeConfig("ConfigRevision", (parseInt(d.readConfig("ConfigRevision")) || 0) + 1);
        d.reloadConfig();
    }}
}}
"#,
            target_screen = target_screen,
            plugin_id = CATSOUT_PLUGIN_ID,
            inactive_black = inactive_black,
            inactive_blur = inactive_blur,
            blur_mode = blur_mode,
            blur_radius = blur_radius,
            restart_on_resume = restart_on_resume
        );
        Self::run_plasma_script(&script)?;
        Ok(())
    }

    fn resume(&self, screen: Option<i32>, settings: &PlaybackSettings, wallpaper: Option<&WallpaperItem>) -> Result<(), String> {
        let target_screen = screen.unwrap_or(-1);
        let (pause_mode, pause_on_bat) = Self::map_pause_policy(settings.pause_policy);
        let pause_detection_mode = &settings.pause_detection_mode;
        let main_screen = settings.main_display_id;
        let inactive_black = settings.inactive_black_screen;
        let inactive_blur = settings.inactive_blur;
        let blur_mode = if inactive_blur { 3 } else { 5 };
        let blur_radius = settings.blur_strength.clamp(1, 64);
        let restart_on_resume = settings.restart_on_resume;
        let speed = settings.speed;

        let video_source_js = if let Some(wp) = wallpaper {
            let video_path = if wp.file_path.starts_with("file://") {
                wp.file_path.clone()
            } else {
                format!("file://{}", wp.file_path)
            };
            let source = format!("{}+video", video_path);
            serde_json::to_string(&source).unwrap_or_else(|_| format!("\"{}\"", source))
        } else {
            "\"\"".to_string()
        };

        let script = format!(
            r#"
var allDesktops = desktops();
var target = {target_screen};
var mainScreen = {main_screen};
var detectionMode = "{pause_detection_mode}";
var videoSource = {video_source_js};

for (var i = 0; i < allDesktops.length; i++) {{
    var d = allDesktops[i];
    if (target === -1 || d.screen === target) {{
        if (d.wallpaperPlugin !== "{plugin_id}") {{
            d.wallpaperPlugin = "{plugin_id}";
        }}
        d.currentConfigGroup = Array("Wallpaper", "{plugin_id}", "General");
        if (videoSource.length > 0) {{
            d.writeConfig("WallpaperSource", videoSource);
        }}
        d.writeConfig("InactiveBlackScreen", {inactive_black});
        d.writeConfig("InactiveBlurScreen", {inactive_blur});
        d.writeConfig("BlurMode", {blur_mode});
        d.writeConfig("BlurRadius", {blur_radius});
        d.writeConfig("RestartOnResume", {restart_on_resume});
        d.writeConfig("PauseMode", {pause_mode});
        var filterByScreen = (detectionMode === "individual");
        if (detectionMode === "main") {{
            filterByScreen = (d.screen === mainScreen);
        }}
        d.writeConfig("PauseFilterByScreen", filterByScreen);
        d.writeConfig("PauseDetectionMode", detectionMode);
        d.writeConfig("MainDisplayId", mainScreen);
        d.writeConfig("PauseOnBatPower", {pause_on_bat});
        d.writeConfig("Speed", {speed});
        d.writeConfig("UserPaused", false);
        d.writeConfig("ConfigRevision", (parseInt(d.readConfig("ConfigRevision")) || 0) + 1);
        d.reloadConfig();
    }}
}}
"#,
            target_screen = target_screen,
            main_screen = main_screen,
            pause_detection_mode = pause_detection_mode,
            video_source_js = video_source_js,
            plugin_id = CATSOUT_PLUGIN_ID,
            pause_mode = pause_mode,
            pause_on_bat = pause_on_bat,
            speed = speed,
            inactive_black = inactive_black,
            inactive_blur = inactive_blur,
            blur_mode = blur_mode,
            blur_radius = blur_radius,
            restart_on_resume = restart_on_resume,
        );
        Self::run_plasma_script(&script)?;
        Ok(())
    }

    fn set_volume(&self, volume: u32, muted: bool) -> Result<(), String> {
        let script = format!(
            r#"
var allDesktops = desktops();
for (var i = 0; i < allDesktops.length; i++) {{
    var d = allDesktops[i];
    if (d.wallpaperPlugin !== "{plugin_id}") continue;
    d.currentConfigGroup = Array("Wallpaper", "{plugin_id}", "General");
    d.writeConfig("Volume", {volume});
    d.writeConfig("MuteAudio", {muted});
    d.writeConfig("ConfigRevision", (parseInt(d.readConfig("ConfigRevision")) || 0) + 1);
    d.reloadConfig();
}}
"#,
            plugin_id = CATSOUT_PLUGIN_ID,
            volume = volume,
            muted = muted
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
    d.writeConfig("Speed", {speed});
    d.writeConfig("ConfigRevision", (parseInt(d.readConfig("ConfigRevision")) || 0) + 1);
    d.reloadConfig();
}}
"#,
            plugin_id = CATSOUT_PLUGIN_ID,
            speed = speed
        );
        Self::run_plasma_script(&script)?;
        Ok(())
    }

    fn set_geometry(&self, fill_mode: u32, _pan_x: f32, _pan_y: f32) -> Result<(), String> {
        let display_mode = Self::map_display_mode(fill_mode);
        let script = format!(
            r#"
var allDesktops = desktops();
for (var i = 0; i < allDesktops.length; i++) {{
    var d = allDesktops[i];
    if (d.wallpaperPlugin !== "{plugin_id}") continue;
    d.currentConfigGroup = Array("Wallpaper", "{plugin_id}", "General");
    d.writeConfig("DisplayMode", {display_mode});
    d.writeConfig("ConfigRevision", (parseInt(d.readConfig("ConfigRevision")) || 0) + 1);
    d.reloadConfig();
}}
"#,
            plugin_id = CATSOUT_PLUGIN_ID,
            display_mode = display_mode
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
