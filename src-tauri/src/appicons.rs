/*
-------------------------------------------------------------------------------
Name:     src-tauri/src/appicons.rs
Purpose:  Obtiene el icono real de una aplicación del Mac (el mismo que
          muestra el Finder) como PNG de 256 px y lo guarda en caché, para
          los botones de «Abrir aplicación» que no llevan emoji.
          También lista las apps instaladas para el asistente de Apps.
Version:  v0.2.0
Author:   David Alvarez Medina aka 0xDA_bit
Created:  01/12/2026
-------------------------------------------------------------------------------
*/

use serde::Serialize;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::AppHandle;
use tokio::sync::oneshot;

/**
 * @brief  Devuelve el PNG del icono de una aplicación, usando la caché si existe.
 *
 * @param[in]  app        Manejador de Tauri, para usar AppKit en el hilo principal.
 * @param[in]  cache_dir  Carpeta donde se guardan los iconos ya generados.
 * @param[in]  name       Nombre de la aplicación tal como se usa en «open -a».
 * @return Option<Vec<u8>> con el PNG, o None si no se encuentra la aplicación.
 */
pub async fn png(app: &AppHandle, cache_dir: &Path, name: &str) -> Option<Vec<u8>> {
    let safe: String = name
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
        .collect();
    if safe.trim().is_empty() || safe.len() > 80 {
        return None;
    }
    let cached = cache_dir.join(format!("{safe}.png"));
    if let Ok(bytes) = fs::read(&cached) {
        return Some(bytes);
    }

    // Algunas apps del sistema (Safari) están en /Applications como enlace
    // simbólico; con la ruta del enlace macOS añade al icono la flecha de alias.
    let path = std::fs::canonicalize(find_app(name)?)
        .ok()?
        .to_string_lossy()
        .into_owned();
    let (tx, rx) = oneshot::channel();
    app.run_on_main_thread(move || {
        let _ = tx.send(render_icon(&path));
    })
    .ok()?;
    let raw = rx.await.ok()??;

    fs::create_dir_all(cache_dir).ok()?;
    fs::write(&cached, raw).ok()?;
    // Normaliza el tamaño a 256 px como máximo para no mandar iconos de 1024 al iPad.
    let _ = Command::new("sips")
        .args(["-Z", "256"])
        .arg(&cached)
        .output();
    fs::read(&cached).ok()
}

/**
 * @brief  Localiza el bundle .app de una aplicación por su nombre.
 *
 * Prueba las carpetas habituales y, si no aparece, busca con Spotlight
 * por nombre visible (así funciona también «Casa» para Home.app).
 *
 * @param[in]  name  Nombre de la aplicación.
 * @return Option<String> con la ruta del .app, o None si no existe.
 */
pub fn find_app(name: &str) -> Option<String> {
    let home = std::env::var("HOME").unwrap_or_default();
    let dirs = [
        "/Applications".to_string(),
        "/System/Applications".to_string(),
        "/System/Applications/Utilities".to_string(),
        "/Applications/Utilities".to_string(),
        format!("{home}/Applications"),
    ];
    for dir in &dirs {
        let candidate = PathBuf::from(dir).join(format!("{name}.app"));
        if candidate.exists() {
            return Some(candidate.to_string_lossy().into_owned());
        }
    }
    let query = format!(
        "kMDItemContentType == 'com.apple.application-bundle' && (kMDItemDisplayName == '{0}' || kMDItemDisplayName == '{0}.app'c)",
        name.replace('\'', "")
    );
    let out = Command::new("mdfind").arg(query).output().ok()?;
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()
        .map(str::to_string)
        .filter(|p| !p.is_empty())
}

/// App instalada, tal como la ofrece el asistente de la vista Apps.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct InstalledApp {
    /// Nombre del bundle sin «.app»: el que se guarda en el botón y usa «open -a».
    pub name: String,
    /// Nombre visible en el idioma del Mac (p. ej. «Música» para Music.app),
    /// con los acentos tal como los da Spotlight (descompuestos).
    pub label: String,
}

/**
 * @brief  Apps instaladas en las carpetas de aplicaciones del Mac.
 *
 * Recorre las mismas carpetas que find_app y un nivel de subcarpetas (las
 * apps que se instalan dentro de una carpeta propia). Cada nombre aparece
 * una vez, con el de la primera carpeta en que se encuentra. KLIK no se
 * incluye.
 *
 * @return Vec<InstalledApp> ordenado por nombre visible.
 */
pub fn installed_apps() -> Vec<InstalledApp> {
    let home = std::env::var("HOME").unwrap_or_default();
    let dirs = [
        "/Applications".to_string(),
        "/System/Applications".to_string(),
        "/System/Applications/Utilities".to_string(),
        "/Applications/Utilities".to_string(),
        format!("{home}/Applications"),
    ];
    let mut seen = BTreeSet::new();
    let mut paths: Vec<(String, PathBuf)> = Vec::new();
    // El Finder no está en las carpetas de aplicaciones, pero es de las más usadas.
    let finder = PathBuf::from("/System/Library/CoreServices/Finder.app");
    let mut add = |path: PathBuf, paths: &mut Vec<(String, PathBuf)>| {
        let Some(stem) = path.file_stem().map(|s| s.to_string_lossy().into_owned()) else { return };
        // Fuera KLIK y los desinstaladores, que no tiene sentido abrir desde el iPad.
        let lower = stem.to_lowercase();
        let uninstaller = ["uninstall", "desinstal", "eliminar "].iter().any(|w| lower.contains(w));
        if stem.starts_with('.') || stem == "KLIK" || uninstaller || !seen.insert(stem.clone()) {
            return;
        }
        paths.push((stem, path));
    };
    if finder.exists() {
        add(finder, &mut paths);
    }
    for dir in &dirs {
        let Ok(entries) = fs::read_dir(dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "app") {
                add(path, &mut paths);
            } else if path.is_dir() && !path.ends_with("Utilities") {
                for inner in fs::read_dir(&path).into_iter().flatten().flatten() {
                    if inner.path().extension().is_some_and(|e| e == "app") {
                        add(inner.path(), &mut paths);
                    }
                }
            }
        }
    }
    let labels = display_names(paths.iter().map(|(_, p)| p.as_path()));
    let mut apps: Vec<InstalledApp> = paths
        .into_iter()
        .enumerate()
        .map(|(i, (name, _))| {
            let label = labels.get(i).filter(|l| !l.is_empty()).cloned().unwrap_or_else(|| name.clone());
            InstalledApp { name, label }
        })
        .collect();
    apps.sort_by_key(|a| a.label.to_lowercase());
    apps
}

/**
 * @brief  Nombres visibles de varias apps con una sola llamada a mdls.
 *
 * @param[in]  paths  Rutas de los .app.
 * @return Vec<String> con un nombre por ruta, sin «.app»; vacío si Spotlight no lo sabe.
 */
fn display_names<'a>(paths: impl Iterator<Item = &'a Path>) -> Vec<String> {
    let paths: Vec<&Path> = paths.collect();
    if paths.is_empty() {
        return Vec::new();
    }
    let output = Command::new("mdls").args(["-name", "kMDItemDisplayName", "-raw"]).args(&paths).output();
    let Ok(output) = output else { return vec![String::new(); paths.len()] };
    let names: Vec<String> = String::from_utf8_lossy(&output.stdout)
        .split('\0')
        .map(|n| {
            let n = n.trim();
            if n == "(null)" { String::new() } else { n.strip_suffix(".app").unwrap_or(n).to_string() }
        })
        .collect();
    if names.len() < paths.len() {
        return vec![String::new(); paths.len()];
    }
    names
}

/**
 * @brief  Icono PNG de la primera app con icono de una lista.
 *
 * Para los botones con alternativas (ChatGPT o, si no está, Codex).
 *
 * @param[in]  app        Manejador de la app de Tauri.
 * @param[in]  cache_dir  Carpeta donde se guardan los iconos ya dibujados.
 * @param[in]  names      Nombres de las apps, en orden de preferencia.
 * @return Option<Vec<u8>> con el PNG, o None si no está ninguna.
 */
pub async fn png_first(app: &AppHandle, cache_dir: &Path, names: &[String]) -> Option<Vec<u8>> {
    for name in names {
        if let Some(bytes) = png(app, cache_dir, name).await {
            return Some(bytes);
        }
    }
    None
}

/**
 * @brief  Primera app instalada de una lista de nombres.
 *
 * @param[in]  names  Nombres de las apps, en orden de preferencia.
 * @return Option<(String, String)> con el nombre y la ruta del .app, o None si no hay ninguna.
 */
pub fn first_installed<'a>(names: impl IntoIterator<Item = &'a str>) -> Option<(String, String)> {
    names
        .into_iter()
        .filter(|n| !n.trim().is_empty())
        .find_map(|n| find_app(n.trim()).map(|path| (n.trim().to_string(), path)))
}

/**
 * @brief  Dibuja el icono de un archivo con AppKit y lo convierte a PNG.
 *
 * @param[in]  path  Ruta del .app.
 * @return Option<Vec<u8>> con el PNG, o None si AppKit no lo pudo generar.
 */
#[cfg(target_os = "macos")]
fn render_icon(path: &str) -> Option<Vec<u8>> {
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSWorkspace};
    use objc2_foundation::{NSDictionary, NSSize, NSString};

    let image = NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(path));
    image.setSize(NSSize::new(256.0, 256.0));
    let tiff = image.TIFFRepresentation()?;
    let rep = NSBitmapImageRep::imageRepWithData(&tiff)?;
    let png = unsafe {
        rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }?;
    Some(png.to_vec())
}

/**
 * @brief  En otros sistemas no hay iconos de aplicación.
 *
 * @param[in]  _path  Ruta de la aplicación (sin uso).
 * @return None siempre.
 */
#[cfg(not(target_os = "macos"))]
fn render_icon(_path: &str) -> Option<Vec<u8>> {
    None
}

#[cfg(test)]
mod tests {
    use super::installed_apps;

    /// Depende de las apps del Mac en el que se ejecuta: `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn apps_instaladas_del_mac() {
        let apps = installed_apps();
        println!("{} apps", apps.len());
        for a in apps.iter().take(400) {
            println!("{} | {}", a.name, a.label);
        }
        assert!(apps.iter().any(|a| a.name == "Safari"));
        // Spotlight da los acentos descompuestos (NFD); el editor los normaliza.
        assert!(apps.iter().any(|a| a.name == "Music" && a.label.starts_with("Mu")));
        assert!(apps.iter().any(|a| a.name == "Finder"));
        assert!(!apps.iter().any(|a| a.name == "KLIK"));
    }
}
