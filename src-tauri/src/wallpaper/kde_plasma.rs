// Copyright (C) 2026 Animated Linux Contributors
// GPL-3.0-or-later

use super::backend::{PlaybackSettings, WallpaperBackend, WallpaperItem};
use super::plasma_dbus;
use crate::new_host_command;
use std::path::Path;

const REBORN_PLUGIN_ID: &str = "luisbocanegra.smart.video.wallpaper.reborn";
const PATCH_MARKER: &str = "// ANIMATED_LINUX_PATCH_V5";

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
        let video_player_qml = local_dir.join("contents/ui/VideoPlayer.qml");
        let fade_player_qml = local_dir.join("contents/ui/FadePlayer.qml");

        // Self-heal from upstream system files if the local copy is unpatched, outdated, or corrupted.
        if sys_dir.exists() {
            let needs_reset = std::fs::read_to_string(&main_qml)
                .map(|c| !c.contains(PATCH_MARKER) || c.contains(r#"\n    property"#))
                .unwrap_or(true);
            if needs_reset {
                for rel in [
                    "contents/config/main.xml",
                    "contents/ui/main.qml",
                    "contents/ui/TasksModel.qml",
                    "contents/ui/VideoPlayer.qml",
                    "contents/ui/FadePlayer.qml",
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

        if video_player_qml.exists() {
            if let Ok(qml) = std::fs::read_to_string(&video_player_qml) {
                let patched = Self::patch_video_player_qml(&qml);
                if patched != qml {
                    let _ = std::fs::write(&video_player_qml, patched);
                    changed = true;
                }
            }
        }

        if fade_player_qml.exists() {
            if let Ok(qml) = std::fs::read_to_string(&fade_player_qml) {
                let patched = Self::patch_fade_player_qml(&qml);
                if patched != qml {
                    let _ = std::fs::write(&fade_player_qml, patched);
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
            (
                "PanX",
                "    <entry name=\"PanX\" type=\"Double\">\n      <label>Horizontal video pan offset</label>\n      <default>0.0</default>\n    </entry>\n",
            ),
            (
                "PanY",
                "    <entry name=\"PanY\" type=\"Double\">\n      <label>Vertical video pan offset</label>\n      <default>0.0</default>\n    </entry>\n",
            ),
            (
                "PauseDetectionMode",
                "    <entry name=\"PauseDetectionMode\" type=\"String\">\n      <label>Window pause detection scope (individual, main, all)</label>\n      <default>individual</default>\n    </entry>\n",
            ),
            (
                "MainDisplayId",
                "    <entry name=\"MainDisplayId\" type=\"Int\">\n      <label>Main display index for window tracking</label>\n      <default>0</default>\n    </entry>\n",
            ),
            (
                "MainScreenGeometry",
                "    <entry name=\"MainScreenGeometry\" type=\"String\">\n      <label>Main display screen geometry x,y,w,h</label>\n      <default></default>\n    </entry>\n",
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
        if qml.contains(PATCH_MARKER) {
            return qml.to_string();
        }
        let mut out = qml.to_string();

        out = out.replacen(
            "    property bool maximizedExists: false",
            concat!(
                "    // ANIMATED_LINUX_PATCH_V5\n",
                "    property bool maximizedExists: false\n",
                "    property bool fullScreenExists: false\n",
                "    property string pauseDetectionMode: main.pauseDetectionMode\n",
                "    property string mainScreenGeometry: main.mainScreenGeometry\n",
                "    property var parsedMainRect: {\n",
                "        if (!mainScreenGeometry || mainScreenGeometry.length === 0) return null;\n",
                "        const parts = mainScreenGeometry.split(\",\");\n",
                "        if (parts.length !== 4) return null;\n",
                "        const x = parseFloat(parts[0]);\n",
                "        const y = parseFloat(parts[1]);\n",
                "        const w = parseFloat(parts[2]);\n",
                "        const h = parseFloat(parts[3]);\n",
                "        if (isNaN(x) || isNaN(y) || isNaN(w) || isNaN(h) || w <= 0 || h <= 0) return null;\n",
                "        return Qt.rect(x, y, w, h);\n",
                "    }\n",
                "    onPauseDetectionModeChanged: Qt.callLater(() => root.updateWindowsinfo())\n",
                "    onMainScreenGeometryChanged: Qt.callLater(() => root.updateWindowsinfo())"
            ),
            1,
        );

        out = out.replacen(
            "        screenGeometry: root.screenGeometry\n        filterByVirtualDesktop: true\n        filterByScreen: activeScreenOnly",
            concat!(
                "        screenGeometry: (root.pauseDetectionMode === \"main\" && root.parsedMainRect !== null) ? root.parsedMainRect : root.screenGeometry\n",
                "        filterByVirtualDesktop: true\n",
                "        filterByScreen: root.pauseDetectionMode === \"individual\" || (root.pauseDetectionMode === \"main\" && root.parsedMainRect !== null)"
            ),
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

    pub(crate) fn patch_video_player_qml(qml: &str) -> String {
        if qml.contains(PATCH_MARKER) {
            return qml.to_string();
        }
        let mut out = qml.to_string();

        out = out.replacen(
            "    property real playbackRate",
            "    // ANIMATED_LINUX_PATCH_V5\n    property real playbackRate\n    property real panX: 0.0\n    property real panY: 0.0",
            1,
        );

        out = out.replacen(
            "    VideoOutput {\n        id: videoOutput\n        fillMode: VideoOutput.PreserveAspectCrop\n        anchors.fill: parent\n    }",
            concat!(
                "    VideoOutput {\n",
                "        id: videoOutput\n",
                "        fillMode: VideoOutput.PreserveAspectCrop\n",
                "        anchors.fill: parent\n",
                "        transform: Translate {\n",
                "            x: root.width * root.panX\n",
                "            y: root.height * root.panY\n",
                "        }\n",
                "    }"
            ),
            1,
        );

        // Defer offscreen fill-blur ShaderEffectSource/FastBlur allocation until FillBlur is actually enabled.
        let fill_blur_target = concat!(
            "    ShaderEffectSource {\n",
            "        id: videoBlur\n",
            "        width: parent.width * root.fitScale + (root.fillBlurRadius * 2)\n",
            "        height: parent.height * root.fitScale + (root.fillBlurRadius * 2)\n",
            "        sourceItem: root.showFillBlur ? videoOutput : null\n",
            "        live: true\n",
            "        anchors.centerIn: parent\n",
            "        clip: true\n",
            "        visible: false\n",
            "    }\n\n",
            "    FastBlur {\n",
            "        id: fillBlur\n",
            "        source: videoBlur\n",
            "        radius: root.fillBlurRadius\n",
            "        visible: root.showFillBlur && videoBlur.sourceItem\n",
            "        anchors.fill: videoBlur\n",
            "        anchors.centerIn: parent\n",
            "        z: -1\n",
            "    }"
        );
        let fill_blur_replacement = concat!(
            "    Loader {\n",
            "        id: fillBlurLoader\n",
            "        active: root.showFillBlur\n",
            "        anchors.centerIn: parent\n",
            "        z: -1\n",
            "        sourceComponent: Item {\n",
            "            width: root.width * root.fitScale + (root.fillBlurRadius * 2)\n",
            "            height: root.height * root.fitScale + (root.fillBlurRadius * 2)\n",
            "            ShaderEffectSource {\n",
            "                id: videoBlur\n",
            "                anchors.fill: parent\n",
            "                sourceItem: videoOutput\n",
            "                live: true\n",
            "                clip: true\n",
            "                visible: false\n",
            "            }\n",
            "            FastBlur {\n",
            "                source: videoBlur\n",
            "                radius: root.fillBlurRadius\n",
            "                anchors.fill: parent\n",
            "            }\n",
            "        }\n",
            "    }"
        );
        out = out.replacen(fill_blur_target, fill_blur_replacement, 1);

        out
    }

    pub(crate) fn patch_fade_player_qml(qml: &str) -> String {
        if qml.contains(PATCH_MARKER) {
            return qml.to_string();
        }
        let mut out = qml.to_string();

        out = out.replacen(
            "    property real playbackRate: 1",
            "    // ANIMATED_LINUX_PATCH_V5\n    property real playbackRate: 1\n    property real panX: 0.0\n    property real panY: 0.0",
            1,
        );

        // Immediately release previous FFmpeg decoder when crossfadeDuration === 0 so switching never leaks FDs/VRAM.
        let next_target = concat!(
            "        if (primaryPlayer) {\n",
            "            videoPlayer2.playerSource = root.currentSource;\n",
            "            videoPlayer2.play();\n",
            "            root.primaryPlayer = false;\n",
            "            videoPlayer1.opacity = 0;\n",
            "        } else {\n",
            "            videoPlayer1.playerSource = root.currentSource;\n",
            "            videoPlayer1.play();\n",
            "            root.primaryPlayer = true;\n",
            "            videoPlayer1.opacity = 1;\n",
            "        }"
        );
        let next_replacement = concat!(
            "        if (primaryPlayer) {\n",
            "            videoPlayer2.playerSource = root.currentSource;\n",
            "            videoPlayer2.play();\n",
            "            root.primaryPlayer = false;\n",
            "            videoPlayer1.opacity = 0;\n",
            "            if (root.crossfadeDuration === 0) {\n",
            "                videoPlayer1.stop();\n",
            "                videoPlayer1.playerSource = Utils.createVideo(\"\");\n",
            "            }\n",
            "        } else {\n",
            "            videoPlayer1.playerSource = root.currentSource;\n",
            "            videoPlayer1.play();\n",
            "            root.primaryPlayer = true;\n",
            "            videoPlayer1.opacity = 1;\n",
            "            if (root.crossfadeDuration === 0) {\n",
            "                videoPlayer2.stop();\n",
            "                videoPlayer2.playerSource = Utils.createVideo(\"\");\n",
            "            }\n",
            "        }"
        );
        out = out.replacen(next_target, next_replacement, 1);

        // Wire panX/panY to both players.
        out = out.replace(
            "        fillMode: root.fillMode\n",
            "        fillMode: root.fillMode\n        panX: root.panX\n        panY: root.panY\n",
        );

        // Skip per-frame lastVideoPosition binding churn when neither resumeLastVideo nor crossfade is active.
        out = out.replacen(
            "        onPositionChanged: {\n            if (!root.primaryPlayer) {\n                return;\n            }\n            if (!root.restoreLastPosition) {\n                root.lastVideoPosition = position;\n            }",
            "        onPositionChanged: {\n            if (!root.primaryPlayer || (!root.resumeLastVideo && !root.crossfadeEnabled)) {\n                return;\n            }\n            if (root.resumeLastVideo && !root.restoreLastPosition) {\n                root.lastVideoPosition = position;\n            }",
            1,
        );
        out = out.replacen(
            "        onPositionChanged: {\n            if (root.primaryPlayer) {\n                return;\n            }\n            root.lastVideoPosition = position;",
            "        onPositionChanged: {\n            if (root.primaryPlayer || (!root.resumeLastVideo && !root.crossfadeEnabled)) {\n                return;\n            }\n            if (root.resumeLastVideo) {\n                root.lastVideoPosition = position;\n            }",
            1,
        );

        out
    }

    pub(crate) fn patch_main_qml(qml: &str) -> String {
        if qml.contains(PATCH_MARKER) {
            return qml.to_string();
        }
        let mut out = qml.to_string();

        // Add native Qt6 QtQuick.Effects import for MultiEffect.
        if !out.contains("import QtQuick.Effects") {
            out = out.replacen(
                "import Qt5Compat.GraphicalEffects",
                "import QtQuick.Effects",
                1,
            );
        }

        let should_play_target = "        let play = false;\n        switch (main.configuration.PauseMode) {\n        case Enum.PauseMode.MaximizedOrFullScreen:\n            play = !windowModel.maximizedExists;\n            break;\n        case Enum.PauseMode.ActiveWindowPresent:\n            play = !windowModel.activeExists;\n            break;\n        case Enum.PauseMode.WindowVisible:\n            play = !windowModel.visibleExists;\n            break;\n        case Enum.PauseMode.Never:\n            play = true;\n        }\n        return play;";
        let should_play_replacement = "        if (main.userPaused) {\n            return false;\n        }\n        let play = false;\n        switch (main.configuration.PauseMode) {\n        case Enum.PauseMode.MaximizedOrFullScreen:\n            play = !windowModel.maximizedExists;\n            break;\n        case Enum.PauseMode.ActiveWindowPresent:\n            play = !windowModel.activeExists;\n            break;\n        case Enum.PauseMode.WindowVisible:\n            play = !windowModel.visibleExists;\n            break;\n        case Enum.PauseMode.Never:\n            play = true;\n            break;\n        case 4:\n            play = !windowModel.fullScreenExists;\n            break;\n        }\n        return play;";
        out = out.replacen(should_play_target, should_play_replacement, 1);

        let should_blur_target = "        if (videosConfig.length == 0) {\n            return false;\n        }";
        let should_blur_replacement = "        if (videosConfig.length == 0 || !main.inactiveBlurScreen) {\n            return false;\n        }";
        out = out.replacen(should_blur_target, should_blur_replacement, 1);

        let props_target = "    property bool debugEnabled: main.configuration.DebugEnabled";
        let props_replacement = concat!(
            "    // ANIMATED_LINUX_PATCH_V5\n",
            "    property bool debugEnabled: false\n",
            "    property bool inactiveBlackScreen: false\n",
            "    property bool inactiveBlurScreen: false\n",
            "    property int blurRadiusVal: 32\n",
            "    property bool restartOnResume: false\n",
            "    property bool userPaused: false\n",
            "    property real panX: 0.0\n",
            "    property real panY: 0.0\n",
            "    property string pauseDetectionMode: \"individual\"\n",
            "    property string mainScreenGeometry: \"\"\n",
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
            "        const px = parseFloat(main.configuration.PanX);\n",
            "        const py = parseFloat(main.configuration.PanY);\n",
            "        main.panX = isNaN(px) ? 0.0 : Math.max(-1.0, Math.min(1.0, px));\n",
            "        main.panY = isNaN(py) ? 0.0 : Math.max(-1.0, Math.min(1.0, py));\n",
            "        const detMode = main.configuration.PauseDetectionMode;\n",
            "        if (detMode === \"individual\" || detMode === \"main\" || detMode === \"all\") {\n",
            "            main.pauseDetectionMode = detMode;\n",
            "        } else {\n",
            "            main.pauseDetectionMode = readBoolCfg(main.configuration.CheckWindowsActiveScreen) ? \"individual\" : \"all\";\n",
            "        }\n",
            "        main.mainScreenGeometry = main.configuration.MainScreenGeometry ? String(main.configuration.MainScreenGeometry) : \"\";\n",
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

        // Pass panX / panY into FadePlayer.
        out = out.replacen(
            "            fillMode: main.configuration.FillMode",
            "            fillMode: main.configuration.FillMode\n            panX: main.panX\n            panY: main.panY",
            1,
        );

        // Replace Qt5 FastBlur with native Qt6 MultiEffect (hardware mipmap downsampling) + sibling blackOverlay.
        let blur_target = "    FastBlur {\n        id: mainBlur\n        source: background\n        radius: main.showBlur ? main.configuration.BlurRadius : 0\n        visible: radius !== 0\n        anchors.fill: background\n        Behavior on radius {\n            NumberAnimation {\n                duration: main.blurAnimationDuration\n            }\n        }\n    }";
        let blur_replacement = concat!(
            "    MultiEffect {\n",
            "        id: mainBlur\n",
            "        source: background\n",
            "        anchors.fill: background\n",
            "        autoPaddingEnabled: false\n",
            "        blurEnabled: true\n",
            "        blurMax: 64\n",
            "        blur: (main.inactiveBlurScreen && main.showBlur) ? (main.blurRadiusVal / 64.0) : 0.0\n",
            "        visible: main.inactiveBlurScreen && (main.showBlur || blur > 0.001)\n",
            "        z: 998\n",
            "        Behavior on blur {\n",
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
            "        function onScreenIsOffChanged() {\n",
            "            if (!main.screenIsOff && main.playing) {\n",
            "                wakeRecoveryTimer.restart();\n",
            "            }\n",
            "        }\n",
            "        function onScreenLockedChanged() {\n",
            "            if (!main.screenLocked && main.playing) {\n",
            "                wakeRecoveryTimer.restart();\n",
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
        let prime_timer_inject = concat!(
            "    Timer {\n",
            "        id: primePauseTimer\n",
            "        interval: 450\n",
            "        repeat: false\n",
            "        onTriggered: {\n",
            "            if (!main.playing) {\n",
            "                player.pause();\n",
            "                if (main.restartOnResume) {\n",
            "                    try { player.player.position = 0; } catch(e) {}\n",
            "                }\n",
            "            }\n",
            "        }\n",
            "    }\n\n",
            "    // Recover QtMultimedia decode pipeline if DPMS or sleep drops the GPU context.\n",
            "    Timer {\n",
            "        id: wakeRecoveryTimer\n",
            "        interval: 350\n",
            "        repeat: false\n",
            "        onTriggered: {\n",
            "            if (main.playing && main.videosConfig.length > 0 && !player.player.playing) {\n",
            "                player.stop();\n",
            "                player.play();\n",
            "            }\n",
            "        }\n",
            "    }\n\n",
            "    Timer {\n        id: startTimer"
        );
        out = out.replacen(start_timer_anchor, prime_timer_inject, 1);

        // Skip redundant config writes on plasmashell shutdown when resumeLastVideo is disabled.
        out = out.replacen(
            "    function save() {\n        // Save last video and position to resume from it on next login/lock",
            "    function save() {\n        if (!main.resumeLastVideo) return;\n        // Save last video and position to resume from it on next login/lock",
            1,
        );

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
        plasma_dbus::evaluate_script(script)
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
        if !plasma_dbus::is_plasma_available() {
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
        let pan_x = settings.pan_x.clamp(-1.0, 1.0);
        let pan_y = settings.pan_y.clamp(-1.0, 1.0);
        let (pause_mode, battery_pauses, battery_level) = Self::map_pause_policy(settings.pause_policy);
        let pause_detection_mode = &settings.pause_detection_mode;
        let check_active_screen = pause_detection_mode == "individual";
        let main_screen = settings.main_display_id.max(0);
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

        // Omit per-video playbackRate so global PlaybackRate updates apply live without reloading VideoUrls.
        let video_config_json = serde_json::json!([{
            "filename": video_url,
            "enabled": true,
            "duration": 0,
            "customDuration": 0,
            "loop": true
        }])
        .to_string();

        let video_url_json = serde_json::to_string(&video_url)
            .unwrap_or_else(|_| format!("\"{}\"", video_url));

        let script = format!(
            r#"
var allDesktops = desktops();
var target = {target_screen};
var mainScreen = {main_screen};
var mainGeom = screenGeometry(mainScreen);
var mainGeomStr = mainGeom ? (mainGeom.x + "," + mainGeom.y + "," + mainGeom.width + "," + mainGeom.height) : "";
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
        d.writeConfig("CrossfadeEnabled", false);
        d.writeConfig("FillBlur", false);
        d.writeConfig("PlaybackRate", {speed_val});
        d.writeConfig("FillMode", {fill_mode});
        d.writeConfig("PanX", {pan_x});
        d.writeConfig("PanY", {pan_y});
        d.writeConfig("CheckWindowsActiveScreen", {check_active_screen});
        d.writeConfig("PauseDetectionMode", "{pause_detection_mode}");
        d.writeConfig("MainDisplayId", mainScreen);
        d.writeConfig("MainScreenGeometry", mainGeomStr);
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
            main_screen = main_screen,
            plugin_id = REBORN_PLUGIN_ID,
            video_url_json = video_url_json,
            video_config_json = video_config_json,
            speed_val = speed_val,
            fill_mode = fill_mode,
            pan_x = pan_x,
            pan_y = pan_y,
            check_active_screen = check_active_screen,
            pause_detection_mode = pause_detection_mode,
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
        let pause_detection_mode = &settings.pause_detection_mode;
        let check_active_screen = pause_detection_mode == "individual";
        let main_screen = settings.main_display_id.max(0);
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
var mainScreen = {main_screen};
var mainGeom = screenGeometry(mainScreen);
var mainGeomStr = mainGeom ? (mainGeom.x + "," + mainGeom.y + "," + mainGeom.width + "," + mainGeom.height) : "";
for (var i = 0; i < allDesktops.length; i++) {{
    var d = allDesktops[i];
    if (d.wallpaperPlugin !== "{plugin_id}") continue;
    d.currentConfigGroup = Array("Wallpaper", "{plugin_id}", "General");
    d.writeConfig("CrossfadeEnabled", false);
    d.writeConfig("FillBlur", false);
    d.writeConfig("CheckWindowsActiveScreen", {check_active_screen});
    d.writeConfig("PauseDetectionMode", "{pause_detection_mode}");
    d.writeConfig("MainDisplayId", mainScreen);
    d.writeConfig("MainScreenGeometry", mainGeomStr);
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
            main_screen = main_screen,
            plugin_id = REBORN_PLUGIN_ID,
            check_active_screen = check_active_screen,
            pause_detection_mode = pause_detection_mode,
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
        let pause_detection_mode = &settings.pause_detection_mode;
        let check_active_screen = pause_detection_mode == "individual";
        let main_screen = settings.main_display_id.max(0);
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

        let script = format!(
            r#"
var allDesktops = desktops();
var target = {target_screen};
var mainScreen = {main_screen};
var mainGeom = screenGeometry(mainScreen);
var mainGeomStr = mainGeom ? (mainGeom.x + "," + mainGeom.y + "," + mainGeom.width + "," + mainGeom.height) : "";
for (var i = 0; i < allDesktops.length; i++) {{
    var d = allDesktops[i];
    if (target === -1 || d.screen === target) {{
        d.currentConfigGroup = Array("Wallpaper", "{plugin_id}", "General");
{restart_script}        d.writeConfig("CheckWindowsActiveScreen", {check_active_screen});
        d.writeConfig("PauseDetectionMode", "{pause_detection_mode}");
        d.writeConfig("MainDisplayId", mainScreen);
        d.writeConfig("MainScreenGeometry", mainGeomStr);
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
            main_screen = main_screen,
            plugin_id = REBORN_PLUGIN_ID,
            restart_script = restart_script,
            check_active_screen = check_active_screen,
            pause_detection_mode = pause_detection_mode,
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
        // Update only PlaybackRate without touching VideoUrls so playback adjusts smoothly without restarting.
        let script = format!(
            r#"
var allDesktops = desktops();
for (var i = 0; i < allDesktops.length; i++) {{
    var d = allDesktops[i];
    if (d.wallpaperPlugin !== "{plugin_id}") continue;
    d.currentConfigGroup = Array("Wallpaper", "{plugin_id}", "General");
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

    fn set_geometry(&self, fill_mode: u32, pan_x: f32, pan_y: f32) -> Result<(), String> {
        let px = pan_x.clamp(-1.0, 1.0);
        let py = pan_y.clamp(-1.0, 1.0);
        let script = format!(
            r#"
var allDesktops = desktops();
for (var i = 0; i < allDesktops.length; i++) {{
    var d = allDesktops[i];
    if (d.wallpaperPlugin !== "{plugin_id}") continue;
    d.currentConfigGroup = Array("Wallpaper", "{plugin_id}", "General");
    d.writeConfig("FillMode", {fill_mode});
    d.writeConfig("PanX", {px});
    d.writeConfig("PanY", {py});
    d.writeConfig("ConfigRevision", (parseInt(d.readConfig("ConfigRevision")) || 0) + 1);
    d.reloadConfig();
}}
"#,
            plugin_id = REBORN_PLUGIN_ID,
            fill_mode = fill_mode,
            px = px,
            py = py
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
