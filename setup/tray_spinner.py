#!/usr/bin/env python3
"""Lightweight KDE/Qt6 system tray loading wheel shown while launch.sh builds updates."""

import math
import os
import signal
import sys


def main() -> int:
    try:
        from PyQt6.QtCore import QRectF, QTimer, Qt
        from PyQt6.QtGui import QAction, QColor, QIcon, QPainter, QPen, QPixmap
        from PyQt6.QtWidgets import QApplication, QMenu, QSystemTrayIcon
    except Exception:
        return 0

    if not (os.environ.get("DISPLAY") or os.environ.get("WAYLAND_DISPLAY")):
        return 0

    message = sys.argv[1] if len(sys.argv) > 1 else "Loading Animated Linux..."
    app = QApplication(sys.argv[:1])
    app.setQuitOnLastWindowClosed(False)

    if not QSystemTrayIcon.isSystemTrayAvailable():
        return 0

    frames = []
    size = 32
    margin = 4.5
    rect = QRectF(margin, margin, size - margin * 2, size - margin * 2)
    track_color = QColor(244, 244, 245, 58)
    arc_color = QColor(96, 165, 250, 255)

    for step in range(12):
        pixmap = QPixmap(size, size)
        pixmap.fill(Qt.GlobalColor.transparent)
        painter = QPainter(pixmap)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing, True)

        track_pen = QPen(track_color, 3.2)
        track_pen.setCapStyle(Qt.PenCapStyle.RoundCap)
        painter.setPen(track_pen)
        painter.drawEllipse(rect)

        arc_pen = QPen(arc_color, 3.4)
        arc_pen.setCapStyle(Qt.PenCapStyle.RoundCap)
        painter.setPen(arc_pen)
        start_angle = int((-step * 30) * 16)
        span_angle = int(-105 * 16)
        painter.drawArc(rect, start_angle, span_angle)
        painter.end()
        frames.append(QIcon(pixmap))

    tray = QSystemTrayIcon(frames[0], app)
    tray.setToolTip(f"Animated Linux: {message}")

    menu = QMenu()
    status_action = QAction(message, menu)
    status_action.setEnabled(False)
    menu.addAction(status_action)
    tray.setContextMenu(menu)
    tray.show()

    idx = [0]

    def tick() -> None:
        idx[0] = (idx[0] + 1) % len(frames)
        tray.setIcon(frames[idx[0]])

    timer = QTimer()
    timer.timeout.connect(tick)
    timer.start(95)

    def handle_signal(_signum, _frame) -> None:
        timer.stop()
        tray.hide()
        app.quit()

    signal.signal(signal.SIGTERM, handle_signal)
    signal.signal(signal.SIGINT, handle_signal)

    # Periodic no-op timer allows Python signal handlers to fire promptly in Qt's event loop.
    sig_timer = QTimer()
    sig_timer.timeout.connect(lambda: None)
    sig_timer.start(200)

    return app.exec()


if __name__ == "__main__":
    sys.exit(main())
