/*
-------------------------------------------------------------------------------
Name:     src-tauri/src/status.rs
Purpose:  Vigila qué aplicaciones de los botones están abiertas y si Música
          o Spotify están sonando, y avisa al iPad y al editor cuando cambia.
          Con eso el iPad enciende el punto de actividad de cada botón y
          cambia el icono de Play / Pausa.
Version:  v0.0.8
Author:   David Alvarez Medina aka 0xDA_bit
Created:  17/12/2026
-------------------------------------------------------------------------------
*/

use crate::appicons;
use crate::config::Action;
use crate::state::Shared;
use serde::Serialize;
use std::collections::{BTreeSet, HashMap};
use std::process::Command;
use std::time::Duration;
use tauri::Emitter;

/// Cada cuánto se revisa el estado si no hay pulsaciones.
const POLL: Duration = Duration::from_millis(1500);
/// Espera tras pulsar un botón, para que la app haya reaccionado al leerla.
const AFTER_PRESS: Duration = Duration::from_millis(350);
/// Cada cuántas vueltas se olvidan las rutas de las apps (por si se instalan o mueven).
const FORGET_EVERY: u32 = 40;

/// Estado que se manda al iPad y al editor.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Status {
    /// Nombres de las apps de los botones (tal como están en la configuración) que están abiertas.
    /// Un botón con web de respaldo cuenta como abierto si no está instalada ninguna de sus apps.
    pub open: BTreeSet<String>,
    /// true si Música o Spotify están reproduciendo.
    pub playing: bool,
}

/// Reproductores que se consultan: nombre para AppleScript y ruta de su ejecutable.
const PLAYERS: [(&str, &str); 2] = [
    ("Music", "/Music.app/Contents/MacOS/Music"),
    ("Spotify", "/Spotify.app/Contents/MacOS/Spotify"),
];

/**
 * @brief  Bucle que revisa el estado y lo publica cuando cambia.
 *
 * @param[in]  state  Estado compartido de KLIK.
 */
pub async fn watch(state: Shared) {
    let mut bundles: HashMap<String, Option<String>> = HashMap::new();
    let mut round = 0u32;
    loop {
        round += 1;
        if round % FORGET_EVERY == 0 {
            bundles.clear();
        }
        let names = app_names(&state);
        let current = {
            let names = names.clone();
            let mut cache = std::mem::take(&mut bundles);
            let (status, cache) = tokio::task::spawn_blocking(move || {
                let status = read(&names, &mut cache);
                (status, cache)
            })
            .await
            .unwrap_or_default();
            bundles = cache;
            status
        };
        if state.status.send_if_modified(|old| {
            if *old == current {
                return false;
            }
            *old = current.clone();
            true
        }) {
            let _ = state.app.emit("klik://status", &current);
        }

        tokio::select! {
            _ = tokio::time::sleep(POLL) => {}
            _ = state.status_kick.notified() => tokio::time::sleep(AFTER_PRESS).await,
        }
    }
}

/// App de un botón: el nombre con el que se publica, las apps que lo abren y si tiene web de respaldo.
#[derive(Debug, Clone)]
struct AppButton {
    name: String,
    apps: Vec<String>,
    web: bool,
}

/**
 * @brief  Apps que abren los botones de la configuración.
 *
 * @param[in]  state  Estado compartido de KLIK.
 * @return Vec<AppButton> con una entrada por nombre, sin repetir.
 */
fn app_names(state: &Shared) -> Vec<AppButton> {
    let mut seen = BTreeSet::new();
    state
        .config()
        .pages
        .iter()
        .flat_map(|p| &p.buttons)
        .filter_map(|b| match &b.action {
            Action::App { name, alternatives, fallback_url }
                if !name.trim().is_empty() && seen.insert(name.clone()) =>
            {
                let apps = std::iter::once(name)
                    .chain(alternatives)
                    .map(|n| n.trim().to_string())
                    .filter(|n| !n.is_empty())
                    .collect();
                Some(AppButton { name: name.clone(), apps, web: !fallback_url.trim().is_empty() })
            }
            _ => None,
        })
        .collect()
}

/**
 * @brief  Lee qué apps están abiertas y si hay algo sonando.
 *
 * @param[in]      names    Apps de los botones, con sus alternativas.
 * @param[in,out]  bundles  Caché nombre → ruta real del .app (None si no existe).
 * @return Status con el estado actual.
 */
fn read(names: &[AppButton], bundles: &mut HashMap<String, Option<String>>) -> Status {
    let processes = running_executables();
    let mut open = BTreeSet::new();
    for button in names {
        let mut installed = false;
        let mut running = false;
        for app in &button.apps {
            let bundle = bundles.entry(app.clone()).or_insert_with(|| {
                appicons::find_app(app)
                    .and_then(|p| std::fs::canonicalize(p).ok())
                    .map(|p| format!("{}/Contents/MacOS/", p.to_string_lossy()))
            });
            // Solo cuenta el ejecutable principal: los ayudantes en segundo plano no.
            if let Some(prefix) = bundle {
                installed = true;
                running |= processes.iter().any(|p| p.starts_with(prefix.as_str()));
            }
        }
        // Sin ninguna app instalada, el botón abre la web: siempre activo, como los de URL.
        if running || (!installed && button.web) {
            open.insert(button.name.clone());
        }
    }
    let playing = PLAYERS.iter().any(|(player, exe)| {
        processes.iter().any(|p| p.ends_with(exe)) && is_playing(player)
    });
    Status { open, playing }
}

/**
 * @brief  Rutas de los ejecutables de todos los procesos del usuario.
 *
 * @return Vec<String> con una ruta por proceso.
 */
fn running_executables() -> Vec<String> {
    Command::new("ps")
        .args(["-axo", "comm="])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).lines().map(|l| l.trim().to_string()).collect())
        .unwrap_or_default()
}

/**
 * @brief  Pregunta a un reproductor abierto si está sonando.
 *
 * Solo se llama con la app ya abierta, para no lanzarla. La primera vez
 * macOS pide permiso de Automatización para controlarla.
 *
 * @param[in]  player  Nombre de la app para AppleScript («Music» o «Spotify»).
 * @return bool true si está reproduciendo.
 */
fn is_playing(player: &str) -> bool {
    let script = format!("tell application \"{player}\" to (player state as string)");
    Command::new("osascript")
        .args(["-e", &script])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "playing")
        .unwrap_or(false)
}
