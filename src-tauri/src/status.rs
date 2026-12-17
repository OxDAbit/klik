/*
-------------------------------------------------------------------------------
Name:     src-tauri/src/status.rs
Purpose:  Vigila qué aplicaciones de los botones están abiertas y si Música
          o Spotify están sonando, y avisa al iPad y al editor cuando cambia.
          Con eso el iPad enciende el punto de actividad de cada botón y
          cambia el icono de Play / Pausa.
Version:  v0.0.7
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

/**
 * @brief  Nombres de las apps que abren los botones de la configuración.
 *
 * @param[in]  state  Estado compartido de KLIK.
 * @return BTreeSet<String> con los nombres, sin repetir.
 */
fn app_names(state: &Shared) -> BTreeSet<String> {
    state
        .config()
        .pages
        .iter()
        .flat_map(|p| &p.buttons)
        .filter_map(|b| match &b.action {
            Action::App { name } if !name.trim().is_empty() => Some(name.clone()),
            _ => None,
        })
        .collect()
}

/**
 * @brief  Lee qué apps están abiertas y si hay algo sonando.
 *
 * @param[in]      names    Apps de los botones.
 * @param[in,out]  bundles  Caché nombre → ruta real del .app (None si no existe).
 * @return Status con el estado actual.
 */
fn read(names: &BTreeSet<String>, bundles: &mut HashMap<String, Option<String>>) -> Status {
    let processes = running_executables();
    let mut open = BTreeSet::new();
    for name in names {
        let bundle = bundles.entry(name.clone()).or_insert_with(|| {
            appicons::find_app(name)
                .and_then(|p| std::fs::canonicalize(p).ok())
                .map(|p| format!("{}/Contents/MacOS/", p.to_string_lossy()))
        });
        // Solo cuenta el ejecutable principal: los ayudantes en segundo plano no.
        if let Some(prefix) = bundle {
            if processes.iter().any(|p| p.starts_with(prefix.as_str())) {
                open.insert(name.clone());
            }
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
