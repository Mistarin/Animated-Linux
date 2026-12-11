// Copyright (C) 2026 Animated Linux Contributors
// GPL-3.0-or-later

use crate::new_host_command;
use dbus::blocking::Connection;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

const PLASMA_DEST: &str = "org.kde.plasmashell";
const PLASMA_PATH: &str = "/PlasmaShell";
const PLASMA_IFACE: &str = "org.kde.PlasmaShell";
const DBUS_TIMEOUT: Duration = Duration::from_millis(2500);

static SESSION_CONN: OnceLock<Mutex<Option<Connection>>> = OnceLock::new();

fn conn_cell() -> &'static Mutex<Option<Connection>> {
    SESSION_CONN.get_or_init(|| Mutex::new(None))
}

fn call_evaluate_script_native(script: &str) -> Result<String, dbus::Error> {
    let mut guard = conn_cell().lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        *guard = Some(Connection::new_session()?);
    }

    let first_try = {
        let conn = guard.as_ref().expect("initialized above");
        let proxy = conn.with_proxy(PLASMA_DEST, PLASMA_PATH, DBUS_TIMEOUT);
        proxy.method_call::<(String,), _, _, _>(PLASMA_IFACE, "evaluateScript", (script,))
    };

    match first_try {
        Ok((out,)) => Ok(out.trim().to_string()),
        Err(_) => {
            // Reconnect once in case plasmashell or the session bus restarted.
            *guard = Some(Connection::new_session()?);
            let conn = guard.as_ref().expect("reinitialized above");
            let proxy = conn.with_proxy(PLASMA_DEST, PLASMA_PATH, DBUS_TIMEOUT);
            let (out,) = proxy.method_call::<(String,), _, _, _>(
                PLASMA_IFACE,
                "evaluateScript",
                (script,),
            )?;
            Ok(out.trim().to_string())
        }
    }
}

fn call_evaluate_script_qdbus(script: &str) -> Result<String, String> {
    let output = new_host_command("qdbus")
        .arg(PLASMA_DEST)
        .arg(PLASMA_PATH)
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

pub fn evaluate_script(script: &str) -> Result<String, String> {
    if std::path::Path::new("/.flatpak-info").exists() {
        return call_evaluate_script_qdbus(script);
    }

    match call_evaluate_script_native(script) {
        Ok(out) => Ok(out),
        Err(native_err) => {
            call_evaluate_script_qdbus(script)
                .map_err(|fallback_err| format!("{} (native D-Bus: {})", fallback_err, native_err))
        }
    }
}

pub fn is_plasma_available() -> bool {
    if !std::path::Path::new("/.flatpak-info").exists() {
        let mut guard = conn_cell().lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            if let Ok(c) = Connection::new_session() {
                *guard = Some(c);
            }
        }
        if let Some(conn) = guard.as_ref() {
            let proxy = conn.with_proxy("org.freedesktop.DBus", "/org/freedesktop/DBus", DBUS_TIMEOUT);
            if let Ok((has_owner,)) = proxy.method_call::<(bool,), _, _, _>(
                "org.freedesktop.DBus",
                "NameHasOwner",
                (PLASMA_DEST,),
            ) {
                return has_owner;
            }
        }
    }

    new_host_command("qdbus")
        .arg(PLASMA_DEST)
        .arg(PLASMA_PATH)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn test_native_plasma_dbus_roundtrip_if_available() {
        if !is_plasma_available() {
            return;
        }
        // Warm persistent connection once, then time 5 read-only evaluateScript calls.
        let _ = evaluate_script("print(desktops().length)").unwrap();
        let mut times_ms = Vec::new();
        for _ in 0..5 {
            let t0 = Instant::now();
            let out = evaluate_script("print(desktops().length)").unwrap();
            let dt = t0.elapsed().as_secs_f64() * 1000.0;
            assert!(!out.is_empty());
            times_ms.push(dt);
        }
        times_ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
        eprintln!(
            "[Benchmark] native persistent D-Bus evaluateScript ms: {:?} (median: {:.2} ms)",
            times_ms.iter().map(|v| (v * 100.0).round() / 100.0).collect::<Vec<_>>(),
            times_ms[2]
        );
    }
}
