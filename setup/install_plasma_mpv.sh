#!/usr/bin/env bash
# GPL-3.0-or-later - Animated Linux KDE Plasma Plugin Installer
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"

LOCAL_WP_DIR="${HOME}/.local/share/plasma/wallpapers/com.github.catsout.wallpaperEngineKde"
LOCAL_QML_DIR="${HOME}/.local/lib/qt6/qml/com/github/catsout/wallpaperEngineKde"
ARCHIVE_PATH="${ROOT_DIR}/bin/plasma6-wallpaper-engine.tar.zst"

mkdir -p "${HOME}/.local/share/plasma/wallpapers"
mkdir -p "${HOME}/.local/lib/qt6/qml"
mkdir -p "${HOME}/.config/plasma-workspace/env"

if [[ ! -d "${LOCAL_WP_DIR}" || ! -f "${LOCAL_QML_DIR}/libWallpaperEngineKde.so" ]]; then
    if [[ -f "${ARCHIVE_PATH}" ]]; then
        echo "[Installer] Extracting bundled KDE Plasma MPV plugin..."
        TMP_EXTRACT="$(mktemp -d)"
        tar -xf "${ARCHIVE_PATH}" -C "${TMP_EXTRACT}"

        cp -r "${TMP_EXTRACT}/usr/share/plasma/wallpapers/com.github.catsout.wallpaperEngineKde" "${HOME}/.local/share/plasma/wallpapers/"
        mkdir -p "${LOCAL_QML_DIR}"
        cp -r "${TMP_EXTRACT}/usr/lib/qt6/qml/com/github/catsout/wallpaperEngineKde/"* "${LOCAL_QML_DIR}/"
        rm -rf "${TMP_EXTRACT}"
    else
        echo "[Installer] Warning: Bundled archive not found at ${ARCHIVE_PATH}."
    fi
fi

ENV_SCRIPT="${HOME}/.config/plasma-workspace/env/set_qml_path.sh"
if [[ ! -f "${ENV_SCRIPT}" ]] || ! grep -q "QML2_IMPORT_PATH" "${ENV_SCRIPT}"; then
    echo 'export QML2_IMPORT_PATH="$HOME/.local/lib/qt6/qml:${QML2_IMPORT_PATH:-}"' > "${ENV_SCRIPT}"
    chmod +x "${ENV_SCRIPT}"
fi

if command -v systemctl >/dev/null 2>&1; then
    systemctl --user set-environment QML2_IMPORT_PATH="${HOME}/.local/lib/qt6/qml:${QML2_IMPORT_PATH:-}" || true
fi

if command -v python3 >/dev/null 2>&1; then
    python3 - << 'PYEOF'
import os
import shutil

PATCH_MARKER = "// ANIMATED_LINUX_PATCH_V5"

def inject_xml_entries(xml_path, entries):
    if not os.path.isfile(xml_path):
        return False
    with open(xml_path, "r", encoding="utf-8") as f:
        content = f.read()
    orig = content
    for name, block in entries:
        if f'name="{name}"' not in content:
            content = content.replace("  </group>", f"{block}  </group>", 1)
    if content != orig:
        with open(xml_path, "w", encoding="utf-8") as f:
            f.write(content)
        return True
    return False

# Catsout MPV plugin (self-healing from system copy when outdated or corrupted)
catsout_sys = "/usr/share/plasma/wallpapers/com.github.catsout.wallpaperEngineKde"
catsout_user = os.path.expanduser("~/.local/share/plasma/wallpapers/com.github.catsout.wallpaperEngineKde")
if os.path.isdir(catsout_sys) and not os.path.isdir(catsout_user):
    shutil.copytree(catsout_sys, catsout_user)

if os.path.isdir(catsout_user):
    main_xml = os.path.join(catsout_user, "contents/config/main.xml")
    main_qml = os.path.join(catsout_user, "contents/ui/main.qml")
    mpv_qml = os.path.join(catsout_user, "contents/ui/backend/Mpv.qml")
    qt_qml = os.path.join(catsout_user, "contents/ui/backend/QtMultimedia.qml")

    if os.path.isdir(catsout_sys):
        needs_reset = True
        if os.path.isfile(main_qml):
            with open(main_qml, "r", encoding="utf-8") as f:
                c = f.read()
            needs_reset = (
                PATCH_MARKER not in c
                or c.count("property int    blurMode:") > 1
                or c.count("property bool   restartOnResume:") > 1
                or c.count("property bool   userPaused:") > 1
            )
        if needs_reset:
            for rel in ("contents/config/main.xml", "contents/ui/main.qml"):
                src = os.path.join(catsout_sys, rel)
                dst = os.path.join(catsout_user, rel)
                if os.path.isfile(src):
                    shutil.copy2(src, dst)

    inject_xml_entries(main_xml, [
        ("InactiveBlackScreen", '    <entry name="InactiveBlackScreen" type="Bool">\n      <label>Fade to black when inactive or paused</label>\n      <default>false</default>\n    </entry>\n'),
        ("InactiveBlurScreen", '    <entry name="InactiveBlurScreen" type="Bool">\n      <label>Fade to blur when inactive or paused</label>\n      <default>false</default>\n    </entry>\n'),
        ("BlurMode", '    <entry name="BlurMode" type="Int">\n      <label>Blur mode (3: paused, 5: never)</label>\n      <default>5</default>\n    </entry>\n'),
        ("BlurRadius", '    <entry name="BlurRadius" type="Int">\n      <label>Blur strength radius</label>\n      <default>32</default>\n    </entry>\n'),
        ("RestartOnResume", '    <entry name="RestartOnResume" type="Bool">\n      <label>Restart animation from beginning on resume</label>\n      <default>false</default>\n    </entry>\n'),
        ("UserPaused", '    <entry name="UserPaused" type="Bool">\n      <label>Manual user pause state</label>\n      <default>false</default>\n    </entry>\n'),
        ("ConfigRevision", '    <entry name="ConfigRevision" type="Int">\n      <label>Monotonic config sync revision</label>\n      <default>0</default>\n    </entry>\n'),
    ])

    if os.path.isfile(main_qml):
        with open(main_qml, "r", encoding="utf-8") as f:
            content = f.read()
        has_duplicates = any(
            content.count(prop) > 1
            for prop in (
                "property int    blurMode:",
                "property bool   inactiveBlack:",
                "property bool   inactiveBlur:",
                "property int    blurRadius:",
                "property bool   restartOnResume:",
                "property bool   userPaused:",
            )
        )
        if PATCH_MARKER not in content or has_duplicates:
            for dup in (
                "    property bool   inactiveBlackScreen: wallpaper.configuration.InactiveBlackScreen\n",
                "    property bool   restartOnResume: wallpaper.configuration.RestartOnResume\n",
                "    property bool   userPaused: wallpaper.configuration.UserPaused\n",
            ):
                content = content.replace(dup, "")

            props_anchor = "    property int    pauseBatPercent: wallpaper.configuration.PauseBatPercent"
            props_block = """    property int    pauseBatPercent: wallpaper.configuration.PauseBatPercent
    // ANIMATED_LINUX_PATCH_V5
    property int    blurMode: 5
    property bool   inactiveBlack: false
    property bool   inactiveBlur: false
    property int    blurRadius: 32
    property int    targetFps: 0
    property bool   restartOnResume: false
    property bool   userPaused: false
    property int    configRevision: wallpaper.configuration.ConfigRevision || 0

    function readBoolCfg(val) {
        return val === true || val === "true" || val === 1 || val === "1";
    }

    function syncAnimatedLinuxConfig() {
        const rawBlack = readBoolCfg(wallpaper.configuration.InactiveBlackScreen);
        const rawBlurFlag = readBoolCfg(wallpaper.configuration.InactiveBlurScreen);
        const bm = wallpaper.configuration.BlurMode !== undefined ? parseInt(wallpaper.configuration.BlurMode) : 5;
        background.blurMode = isNaN(bm) ? 5 : bm;
        background.inactiveBlack = rawBlack;
        background.inactiveBlur = rawBlurFlag || background.blurMode === 3;
        const parsedRadius = parseInt(wallpaper.configuration.BlurRadius);
        background.blurRadius = (!isNaN(parsedRadius) && parsedRadius > 0) ? Math.min(64, Math.max(1, parsedRadius)) : 32;
        const parsedFps = parseInt(wallpaper.configuration.Fps);
        background.targetFps = (!isNaN(parsedFps) && parsedFps > 0) ? parsedFps : 0;
        background.restartOnResume = readBoolCfg(wallpaper.configuration.RestartOnResume);
        background.userPaused = readBoolCfg(wallpaper.configuration.UserPaused);
    }

    onConfigRevisionChanged: syncAnimatedLinuxConfig()

    Connections {
        target: wallpaper.configuration
        ignoreUnknownSignals: true
        function onValueChanged() {
            background.syncAnimatedLinuxConfig();
        }
    }

    Connections {
        target: wallpaper
        ignoreUnknownSignals: true
        function onConfigurationChanged() {
            background.syncAnimatedLinuxConfig();
        }
    }"""
            cur_opt_anchor = "    property var curOpt:"
            start = content.find(props_anchor)
            if start != -1:
                rel_end = content.find(cur_opt_anchor, start)
                if rel_end != -1:
                    content = content[:start] + props_block + "\n\n" + content[rel_end:]
                else:
                    content = content.replace(props_anchor, props_block, 1)

            per_opt_start = "    onPerOptChangedChanged: {"
            per_opt_read = "        pyext.read_wallpaper_config(workshopid)"
            p_start = content.find(per_opt_start)
            if p_start != -1:
                p_end = content.find(per_opt_read, p_start)
                if p_end != -1:
                    content = (
                        content[:p_start]
                        + "    onPerOptChangedChanged: {\n        background.syncAnimatedLinuxConfig();\n"
                        + content[p_end:]
                    )

            if "!background.userPaused" not in content and "!userPaused" not in content:
                content = content.replace(
                    "property bool   ok: !windowModel.reqPause",
                    "property bool   ok: !background.userPaused && !windowModel.reqPause",
                    1,
                )
            if "if (!backendLoader.item) return;" not in content:
                content = content.replace(
                    "    function autoPause() {\n        background.ok",
                    "    function autoPause() {\n        if (!backendLoader.item) return;\n        background.ok",
                    1,
                )
            content = content.replace("lauchPauseTimer.start();", "background.autoPause();", 1)
            content = content.replace(
                "        Component.onCompleted: {\n        background.syncAnimatedLinuxConfig();\n",
                "        Component.onCompleted: {\n",
            )
            bg_completed = "    Component.onCompleted: {\n        // load first backend"
            bg_completed_patched = "    Component.onCompleted: {\n        background.syncAnimatedLinuxConfig();\n        // load first backend"
            if bg_completed in content and bg_completed_patched not in content:
                content = content.replace(bg_completed, bg_completed_patched, 1)
            with open(main_qml, "w", encoding="utf-8") as f:
                f.write(content)
            print("[Installer] Patched Catsout main.qml (V5)")

    if os.path.isfile(mpv_qml):
        with open(mpv_qml, "w", encoding="utf-8") as f:
            f.write("""// ANIMATED_LINUX_PATCH_V4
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
""")
        print("[Installer] Updated Mpv.qml (V3)")

    if os.path.isfile(qt_qml):
        with open(qt_qml, "w", encoding="utf-8") as f:
            f.write("""// ANIMATED_LINUX_PATCH_V4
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
""")
        print("[Installer] Updated QtMultimedia.qml (V3)")

# Smart Video Wallpaper Reborn plugin (self-healing from system copy, V5)
REBORN_PATCH_MARKER = "// ANIMATED_LINUX_PATCH_V5"
reborn_sys = "/usr/share/plasma/wallpapers/luisbocanegra.smart.video.wallpaper.reborn"
reborn_user = os.path.expanduser("~/.local/share/plasma/wallpapers/luisbocanegra.smart.video.wallpaper.reborn")
if os.path.isdir(reborn_sys) and not os.path.isdir(reborn_user):
    shutil.copytree(reborn_sys, reborn_user)

if os.path.isdir(reborn_user):
    reborn_xml = os.path.join(reborn_user, "contents/config/main.xml")
    reborn_qml = os.path.join(reborn_user, "contents/ui/main.qml")
    reborn_tasks = os.path.join(reborn_user, "contents/ui/TasksModel.qml")
    reborn_vp = os.path.join(reborn_user, "contents/ui/VideoPlayer.qml")
    reborn_fp = os.path.join(reborn_user, "contents/ui/FadePlayer.qml")

    if os.path.isdir(reborn_sys):
        needs_reset = True
        if os.path.isfile(reborn_qml):
            with open(reborn_qml, "r", encoding="utf-8") as f:
                c = f.read()
            needs_reset = (REBORN_PATCH_MARKER not in c or r"\n    property" in c)
        if needs_reset:
            for rel in (
                "contents/config/main.xml",
                "contents/ui/main.qml",
                "contents/ui/TasksModel.qml",
                "contents/ui/VideoPlayer.qml",
                "contents/ui/FadePlayer.qml",
            ):
                src = os.path.join(reborn_sys, rel)
                dst = os.path.join(reborn_user, rel)
                if os.path.isfile(src):
                    shutil.copy2(src, dst)

    inject_xml_entries(reborn_xml, [
        ("InactiveBlackScreen", '    <entry name="InactiveBlackScreen" type="Bool">\n      <label>Fade to black when inactive or paused</label>\n      <default>false</default>\n    </entry>\n'),
        ("InactiveBlurScreen", '    <entry name="InactiveBlurScreen" type="Bool">\n      <label>Fade to blur when inactive or paused</label>\n      <default>false</default>\n    </entry>\n'),
        ("RestartOnResume", '    <entry name="RestartOnResume" type="Bool">\n      <label>Restart video from beginning on resume</label>\n      <default>false</default>\n    </entry>\n'),
        ("UserPaused", '    <entry name="UserPaused" type="Bool">\n      <label>Manual user pause state</label>\n      <default>false</default>\n    </entry>\n'),
        ("ConfigRevision", '    <entry name="ConfigRevision" type="Int">\n      <label>Monotonic config sync revision</label>\n      <default>0</default>\n    </entry>\n'),
        ("PanX", '    <entry name="PanX" type="Double">\n      <label>Horizontal video pan offset</label>\n      <default>0.0</default>\n    </entry>\n'),
        ("PanY", '    <entry name="PanY" type="Double">\n      <label>Vertical video pan offset</label>\n      <default>0.0</default>\n    </entry>\n'),
        ("PauseDetectionMode", '    <entry name="PauseDetectionMode" type="String">\n      <label>Window pause detection scope (individual, main, all)</label>\n      <default>individual</default>\n    </entry>\n'),
        ("MainDisplayId", '    <entry name="MainDisplayId" type="Int">\n      <label>Main display index for window tracking</label>\n      <default>0</default>\n    </entry>\n'),
        ("MainScreenGeometry", '    <entry name="MainScreenGeometry" type="String">\n      <label>Main display screen geometry x,y,w,h</label>\n      <default></default>\n    </entry>\n'),
    ])

    if os.path.isfile(reborn_tasks):
        with open(reborn_tasks, "r", encoding="utf-8") as f:
            tc = f.read()
        if REBORN_PATCH_MARKER not in tc:
            tc = tc.replace(
                "    property bool maximizedExists: false",
                """    // ANIMATED_LINUX_PATCH_V5
    property bool maximizedExists: false
    property bool fullScreenExists: false
    property string pauseDetectionMode: main.pauseDetectionMode
    property string mainScreenGeometry: main.mainScreenGeometry
    property var parsedMainRect: {
        if (!mainScreenGeometry || mainScreenGeometry.length === 0) return null;
        const parts = mainScreenGeometry.split(",");
        if (parts.length !== 4) return null;
        const x = parseFloat(parts[0]);
        const y = parseFloat(parts[1]);
        const w = parseFloat(parts[2]);
        const h = parseFloat(parts[3]);
        if (isNaN(x) || isNaN(y) || isNaN(w) || isNaN(h) || w <= 0 || h <= 0) return null;
        return Qt.rect(x, y, w, h);
    }
    onPauseDetectionModeChanged: Qt.callLater(() => root.updateWindowsinfo())
    onMainScreenGeometryChanged: Qt.callLater(() => root.updateWindowsinfo())""",
                1,
            )
            tc = tc.replace(
                "        screenGeometry: root.screenGeometry\n        filterByVirtualDesktop: true\n        filterByScreen: activeScreenOnly",
                '        screenGeometry: (root.pauseDetectionMode === "main" && root.parsedMainRect !== null) ? root.parsedMainRect : root.screenGeometry\n        filterByVirtualDesktop: true\n        filterByScreen: root.pauseDetectionMode === "individual" || (root.pauseDetectionMode === "main" && root.parsedMainRect !== null)',
                1,
            )
            tc = tc.replace(
                "let maximizedCount = 0;",
                "let maximizedCount = 0;\n        let fullScreenCount = 0;",
                1,
            )
            tc = tc.replace(
                "if (model.data(currentTask, isMaximized) || model.data(currentTask, isFullScreen))\n                    maximizedCount += 1;",
                "if (model.data(currentTask, isMaximized) || model.data(currentTask, isFullScreen))\n                    maximizedCount += 1;\n                if (model.data(currentTask, isFullScreen))\n                    fullScreenCount += 1;",
                1,
            )
            tc = tc.replace(
                "maximizedExists = maximizedCount > 0;",
                "maximizedExists = maximizedCount > 0;\n        fullScreenExists = fullScreenCount > 0;",
                1,
            )
            with open(reborn_tasks, "w", encoding="utf-8") as f:
                f.write(tc)
            print("[Installer] Patched Reborn TasksModel.qml (V5)")

    if os.path.isfile(reborn_vp):
        with open(reborn_vp, "r", encoding="utf-8") as f:
            vc = f.read()
        if REBORN_PATCH_MARKER not in vc:
            vc = vc.replace(
                "    property real playbackRate",
                "    // ANIMATED_LINUX_PATCH_V5\n    property real playbackRate\n    property real panX: 0.0\n    property real panY: 0.0",
                1,
            )
            vc = vc.replace(
                "    VideoOutput {\n        id: videoOutput\n        fillMode: VideoOutput.PreserveAspectCrop\n        anchors.fill: parent\n    }",
                """    VideoOutput {
        id: videoOutput
        fillMode: VideoOutput.PreserveAspectCrop
        anchors.fill: parent
        transform: Translate {
            x: root.width * root.panX
            y: root.height * root.panY
        }
    }""",
                1,
            )
            vc = vc.replace(
                """    ShaderEffectSource {
        id: videoBlur
        width: parent.width * root.fitScale + (root.fillBlurRadius * 2)
        height: parent.height * root.fitScale + (root.fillBlurRadius * 2)
        sourceItem: root.showFillBlur ? videoOutput : null
        live: true
        anchors.centerIn: parent
        clip: true
        visible: false
    }

    FastBlur {
        id: fillBlur
        source: videoBlur
        radius: root.fillBlurRadius
        visible: root.showFillBlur && videoBlur.sourceItem
        anchors.fill: videoBlur
        anchors.centerIn: parent
        z: -1
    }""",
                """    Loader {
        id: fillBlurLoader
        active: root.showFillBlur
        anchors.centerIn: parent
        z: -1
        sourceComponent: Item {
            width: root.width * root.fitScale + (root.fillBlurRadius * 2)
            height: root.height * root.fitScale + (root.fillBlurRadius * 2)
            ShaderEffectSource {
                id: videoBlur
                anchors.fill: parent
                sourceItem: videoOutput
                live: true
                clip: true
                visible: false
            }
            FastBlur {
                source: videoBlur
                radius: root.fillBlurRadius
                anchors.fill: parent
            }
        }
    }""",
                1,
            )
            with open(reborn_vp, "w", encoding="utf-8") as f:
                f.write(vc)
            print("[Installer] Patched Reborn VideoPlayer.qml (V5)")

    if os.path.isfile(reborn_fp):
        with open(reborn_fp, "r", encoding="utf-8") as f:
            fc = f.read()
        if REBORN_PATCH_MARKER not in fc:
            fc = fc.replace(
                "    property real playbackRate: 1",
                "    // ANIMATED_LINUX_PATCH_V5\n    property real playbackRate: 1\n    property real panX: 0.0\n    property real panY: 0.0",
                1,
            )
            fc = fc.replace(
                """        if (primaryPlayer) {
            videoPlayer2.playerSource = root.currentSource;
            videoPlayer2.play();
            root.primaryPlayer = false;
            videoPlayer1.opacity = 0;
        } else {
            videoPlayer1.playerSource = root.currentSource;
            videoPlayer1.play();
            root.primaryPlayer = true;
            videoPlayer1.opacity = 1;
        }""",
                """        if (primaryPlayer) {
            videoPlayer2.playerSource = root.currentSource;
            videoPlayer2.play();
            root.primaryPlayer = false;
            videoPlayer1.opacity = 0;
            if (root.crossfadeDuration === 0) {
                videoPlayer1.stop();
                videoPlayer1.playerSource = Utils.createVideo("");
            }
        } else {
            videoPlayer1.playerSource = root.currentSource;
            videoPlayer1.play();
            root.primaryPlayer = true;
            videoPlayer1.opacity = 1;
            if (root.crossfadeDuration === 0) {
                videoPlayer2.stop();
                videoPlayer2.playerSource = Utils.createVideo("");
            }
        }""",
                1,
            )
            fc = fc.replace(
                "        fillMode: root.fillMode\n",
                "        fillMode: root.fillMode\n        panX: root.panX\n        panY: root.panY\n",
            )
            fc = fc.replace(
                """        onPositionChanged: {
            if (!root.primaryPlayer) {
                return;
            }
            if (!root.restoreLastPosition) {
                root.lastVideoPosition = position;
            }""",
                """        onPositionChanged: {
            if (!root.primaryPlayer || (!root.resumeLastVideo && !root.crossfadeEnabled)) {
                return;
            }
            if (root.resumeLastVideo && !root.restoreLastPosition) {
                root.lastVideoPosition = position;
            }""",
                1,
            )
            fc = fc.replace(
                """        onPositionChanged: {
            if (root.primaryPlayer) {
                return;
            }
            root.lastVideoPosition = position;""",
                """        onPositionChanged: {
            if (root.primaryPlayer || (!root.resumeLastVideo && !root.crossfadeEnabled)) {
                return;
            }
            if (root.resumeLastVideo) {
                root.lastVideoPosition = position;
            }""",
                1,
            )
            with open(reborn_fp, "w", encoding="utf-8") as f:
                f.write(fc)
            print("[Installer] Patched Reborn FadePlayer.qml (V5)")

    if os.path.isfile(reborn_qml):
        with open(reborn_qml, "r", encoding="utf-8") as f:
            qc = f.read()
        if REBORN_PATCH_MARKER not in qc:
            if "import QtQuick.Effects" not in qc:
                qc = qc.replace("import Qt5Compat.GraphicalEffects", "import QtQuick.Effects", 1)
            qc = qc.replace(
                "        let play = false;\n        switch (main.configuration.PauseMode) {\n        case Enum.PauseMode.MaximizedOrFullScreen:\n            play = !windowModel.maximizedExists;\n            break;\n        case Enum.PauseMode.ActiveWindowPresent:\n            play = !windowModel.activeExists;\n            break;\n        case Enum.PauseMode.WindowVisible:\n            play = !windowModel.visibleExists;\n            break;\n        case Enum.PauseMode.Never:\n            play = true;\n        }\n        return play;",
                "        if (main.userPaused) {\n            return false;\n        }\n        let play = false;\n        switch (main.configuration.PauseMode) {\n        case Enum.PauseMode.MaximizedOrFullScreen:\n            play = !windowModel.maximizedExists;\n            break;\n        case Enum.PauseMode.ActiveWindowPresent:\n            play = !windowModel.activeExists;\n            break;\n        case Enum.PauseMode.WindowVisible:\n            play = !windowModel.visibleExists;\n            break;\n        case Enum.PauseMode.Never:\n            play = true;\n            break;\n        case 4:\n            play = !windowModel.fullScreenExists;\n            break;\n        }\n        return play;",
                1,
            )
            qc = qc.replace(
                "        if (videosConfig.length == 0) {\n            return false;\n        }",
                "        if (videosConfig.length == 0 || !main.inactiveBlurScreen) {\n            return false;\n        }",
                1,
            )
            qc = qc.replace(
                "    property bool debugEnabled: main.configuration.DebugEnabled",
                """    // ANIMATED_LINUX_PATCH_V5
    property bool debugEnabled: false
    property bool inactiveBlackScreen: false
    property bool inactiveBlurScreen: false
    property int blurRadiusVal: 32
    property bool restartOnResume: false
    property bool userPaused: false
    property real panX: 0.0
    property real panY: 0.0
    property string pauseDetectionMode: "individual"
    property string mainScreenGeometry: ""
    property int configRevision: main.configuration.ConfigRevision || 0

    function readBoolCfg(val) {
        return val === true || val === "true" || val === 1 || val === "1";
    }

    function syncAnimatedLinuxConfig() {
        main.debugEnabled = readBoolCfg(main.configuration.DebugEnabled);
        const rawBlack = readBoolCfg(main.configuration.InactiveBlackScreen);
        const rawBlurFlag = readBoolCfg(main.configuration.InactiveBlurScreen);
        const bm = main.configuration.BlurMode !== undefined ? parseInt(main.configuration.BlurMode) : 5;
        const rawBlur = rawBlurFlag || bm === Enum.BlurMode.VideoPaused;
        main.inactiveBlackScreen = rawBlack;
        main.inactiveBlurScreen = rawBlur;
        const parsedRadius = parseInt(main.configuration.BlurRadius);
        main.blurRadiusVal = (!isNaN(parsedRadius) && parsedRadius > 0) ? Math.min(64, Math.max(1, parsedRadius)) : 32;
        main.restartOnResume = readBoolCfg(main.configuration.RestartOnResume);
        main.userPaused = readBoolCfg(main.configuration.UserPaused);
        const px = parseFloat(main.configuration.PanX);
        const py = parseFloat(main.configuration.PanY);
        main.panX = isNaN(px) ? 0.0 : Math.max(-1.0, Math.min(1.0, px));
        main.panY = isNaN(py) ? 0.0 : Math.max(-1.0, Math.min(1.0, py));
        const detMode = main.configuration.PauseDetectionMode;
        if (detMode === "individual" || detMode === "main" || detMode === "all") {
            main.pauseDetectionMode = detMode;
        } else {
            main.pauseDetectionMode = readBoolCfg(main.configuration.CheckWindowsActiveScreen) ? "individual" : "all";
        }
        main.mainScreenGeometry = main.configuration.MainScreenGeometry ? String(main.configuration.MainScreenGeometry) : "";
    }

    onConfigRevisionChanged: syncAnimatedLinuxConfig()

    Connections {
        target: main.configuration
        ignoreUnknownSignals: true
        function onValueChanged() {
            main.syncAnimatedLinuxConfig();
        }
    }

    Connections {
        target: main
        ignoreUnknownSignals: true
        function onConfigurationChanged() {
            main.syncAnimatedLinuxConfig();
        }
    }""",
                1,
            )
            qc = qc.replace(
                "            fillMode: main.configuration.FillMode",
                "            fillMode: main.configuration.FillMode\n            panX: main.panX\n            panY: main.panY",
                1,
            )
            qc = qc.replace(
                "    FastBlur {\n        id: mainBlur\n        source: background\n        radius: main.showBlur ? main.configuration.BlurRadius : 0\n        visible: radius !== 0\n        anchors.fill: background\n        Behavior on radius {\n            NumberAnimation {\n                duration: main.blurAnimationDuration\n            }\n        }\n    }",
                """    MultiEffect {
        id: mainBlur
        source: background
        anchors.fill: background
        autoPaddingEnabled: false
        blurEnabled: true
        blurMax: 64
        blur: (main.inactiveBlurScreen && main.showBlur) ? (main.blurRadiusVal / 64.0) : 0.0
        visible: main.inactiveBlurScreen && (main.showBlur || blur > 0.001)
        z: 998
        Behavior on blur {
            enabled: main.inactiveBlurScreen
            NumberAnimation {
                duration: main.blurAnimationDuration
                easing.type: Easing.InOutQuad
            }
        }
    }

    Rectangle {
        id: blackOverlay
        anchors.fill: parent
        color: "#000000"
        opacity: (main.inactiveBlackScreen && !main.playing && main.videosConfig.length > 0) ? 1.0 : 0.0
        visible: main.inactiveBlackScreen && (!main.playing || opacity > 0.001)
        z: 999
        Behavior on opacity {
            enabled: main.inactiveBlackScreen
            NumberAnimation {
                duration: 350
                easing.type: Easing.InOutQuad
            }
        }
    }

    Connections {
        target: main
        ignoreUnknownSignals: true
        function onRestartOnResumeChanged() {
            if (!main.playing && main.restartOnResume) {
                try { player.player.position = 0; } catch(e) {}
            }
        }
        function onScreenIsOffChanged() {
            if (!main.screenIsOff && main.playing) {
                wakeRecoveryTimer.restart();
            }
        }
        function onScreenLockedChanged() {
            if (!main.screenLocked && main.playing) {
                wakeRecoveryTimer.restart();
            }
        }
    }""",
                1,
            )
            qc = qc.replace(
                "    Timer {\n        id: pauseTimer\n        interval: showBlur ? blurAnimationDuration : 10\n        onTriggered: {\n            player.pause();\n        }\n    }",
                """    Timer {
        id: pauseTimer
        interval: (main.inactiveBlackScreen || main.showBlur) ? Math.max(main.blurAnimationDuration, 360) : 50
        onTriggered: {
            player.pause();
            if (main.restartOnResume) {
                try { player.player.position = 0; } catch(e) {}
            }
        }
    }""",
                1,
            )
            qc = qc.replace(
                "    Timer {\n        id: playTimer\n        interval: 10\n        onTriggered: {\n            player.play();\n        }\n    }",
                """    Timer {
        id: playTimer
        interval: 10
        onTriggered: {
            if (main.restartOnResume) {
                try { player.player.position = 0; } catch(e) {}
            }
            player.play();
        }
    }""",
                1,
            )
            qc = qc.replace(
                "    Component.onCompleted: {\n        startTimer.start();",
                "    Component.onCompleted: {\n        syncAnimatedLinuxConfig();\n        startTimer.start();",
                1,
            )
            qc = qc.replace(
                "        } else if (videosConfig.length == 1) {\n            player.next(true, true);\n            if (!wasPlaying) {\n                main.pause();\n            }\n        }",
                "        } else if (videosConfig.length == 1) {\n            player.next(true, true);\n            if (!main.playing) {\n                primePauseTimer.restart();\n            }\n        }",
                1,
            )
            qc = qc.replace(
                "    Timer {\n        id: startTimer",
                """    Timer {
        id: primePauseTimer
        interval: 450
        repeat: false
        onTriggered: {
            if (!main.playing) {
                player.pause();
                if (main.restartOnResume) {
                    try { player.player.position = 0; } catch(e) {}
                }
            }
        }
    }

    Timer {
        id: wakeRecoveryTimer
        interval: 350
        repeat: false
        onTriggered: {
            if (main.playing && main.videosConfig.length > 0 && !player.player.playing) {
                player.stop();
                player.play();
            }
        }
    }

    Timer {
        id: startTimer""",
                1,
            )
            qc = qc.replace(
                "    function save() {\n        // Save last video and position to resume from it on next login/lock",
                "    function save() {\n        if (!main.resumeLastVideo) return;\n        // Save last video and position to resume from it on next login/lock",
                1,
            )
            with open(reborn_qml, "w", encoding="utf-8") as f:
                f.write(qc)
            print("[Installer] Patched Reborn main.qml (V5)")
PYEOF
fi

if command -v kbuildsycoca6 >/dev/null 2>&1; then
    kbuildsycoca6 --noincremental >/dev/null 2>&1 || true
fi

if command -v systemctl >/dev/null 2>&1 && pgrep -x plasmashell >/dev/null 2>&1; then
    PLASMA_PID="$(pgrep -x plasmashell | head -n1)"
    if ! grep -q "QML2_IMPORT_PATH" "/proc/${PLASMA_PID}/environ" 2>/dev/null; then
        echo "[Installer] Reloading plasma-plasmashell to register updated QML plugin paths..."
        systemctl --user restart plasma-plasmashell.service || true
    fi
fi

echo "[Installer] KDE Plasma plugin setup is complete."
