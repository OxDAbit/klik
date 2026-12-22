/*
-------------------------------------------------------------------------------
Name:     src-tauri/src/commands.rs
Purpose:  Comandos que la ventana del Mac (el editor) invoca en el backend:
          leer y guardar la configuración, datos de conexión con QR, probar
          un botón y regenerar el token de emparejamiento.
Version:  v0.2.0
Author:   David Alvarez Medina aka 0xDA_bit
Created:  30/11/2026
-------------------------------------------------------------------------------
*/

use crate::actions;
use crate::appicons;
use base64::Engine;
use crate::config::Config;
use crate::state::Shared;
use qrcode::QrCode;
use qrcode::render::svg;
use serde::Serialize;
use tauri::State;

/// Datos para conectar el iPad.
#[derive(Serialize)]
pub struct ConnectionInfo {
    /// URL completa, con token, que se abre en el iPad.
    url: String,
    /// IP local del Mac en la red.
    ip: String,
    port: u16,
    /// Código QR de la URL en SVG.
    qr_svg: String,
    clients: usize,
}

/**
 * @brief  Devuelve la configuración actual al editor.
 *
 * @param[in]  state  Estado compartido de KLIK.
 * @return Config vigente.
 */
#[tauri::command]
pub fn get_config(state: State<'_, Shared>) -> Config {
    state.config()
}

/**
 * @brief  Guarda la configuración editada y la envía a los iPad.
 *
 * @param[in]  state   Estado compartido de KLIK.
 * @param[in]  config  Configuración nueva.
 * @return Result vacío, o el motivo por el que no se guardó.
 */
#[tauri::command]
pub fn save_config(state: State<'_, Shared>, config: Config) -> Result<(), String> {
    state.set_config(config)
}

/**
 * @brief  Calcula la URL de conexión del iPad y su código QR.
 *
 * @param[in]  state  Estado compartido de KLIK.
 * @return Result con ConnectionInfo, o el error al generar el QR.
 */
#[tauri::command]
pub fn connection_info(state: State<'_, Shared>) -> Result<ConnectionInfo, String> {
    let ip = local_ip_address::local_ip()
        .map(|ip| ip.to_string())
        .unwrap_or_else(|_| "127.0.0.1".into());
    let url = format!("http://{ip}:{}/?t={}", state.port, state.token());
    let qr_svg = QrCode::new(url.as_bytes())
        .map_err(|e| e.to_string())?
        .render::<svg::Color>()
        .min_dimensions(220, 220)
        .quiet_zone(true)
        .dark_color(svg::Color("#2C2C2A"))
        .light_color(svg::Color("#FFFFFF"))
        .build();
    Ok(ConnectionInfo {
        url,
        ip,
        port: state.port,
        qr_svg,
        clients: state.clients(),
    })
}

/**
 * @brief  Ejecuta un botón desde el editor para probarlo sin el iPad.
 *
 * @param[in]  state   Estado compartido de KLIK.
 * @param[in]  page    Identificador de la página.
 * @param[in]  button  Identificador del botón.
 * @return Result vacío, o el error de la acción.
 */
#[tauri::command]
pub async fn test_button(state: State<'_, Shared>, page: String, button: String) -> Result<(), String> {
    let action = state
        .config()
        .find_button(&page, &button)
        .map(|b| b.action.clone())
        .ok_or("Guarda el botón antes de probarlo")?;
    let result = actions::run(&state.app, &action).await;
    state.status_kick.notify_one();
    result
}

/**
 * @brief  Devuelve qué apps de los botones están abiertas y si hay música sonando.
 *
 * @param[in]  state  Estado compartido de KLIK.
 * @return crate::status::Status con el último estado leído.
 */
#[tauri::command]
pub fn app_status(state: State<'_, Shared>) -> crate::status::Status {
    state.status.borrow().clone()
}

/**
 * @brief  Cambia el token: los iPad tendrán que volver a escanear el QR.
 *
 * @param[in]  state  Estado compartido de KLIK.
 * @return Result vacío, o el error al guardar el token.
 */
#[tauri::command]
pub fn regenerate_token(state: State<'_, Shared>) -> Result<(), String> {
    state.regenerate_token()
}

/**
 * @brief  Icono real de una aplicación para la vista previa del editor.
 *
 * @param[in]  state  Estado compartido de KLIK.
 * @param[in]  name   Nombre de la aplicación.
 * @param[in]  alt    Apps alternativas, en orden, por si no está la primera.
 * @return Option<String> con el icono como data URL PNG, o None si no se encuentra.
 */
#[tauri::command]
pub async fn app_icon(
    state: State<'_, Shared>,
    name: String,
    alt: Option<Vec<String>>,
) -> Result<Option<String>, String> {
    let names: Vec<String> = std::iter::once(name).chain(alt.unwrap_or_default()).take(6).collect();
    let png = appicons::png_first(&state.app, &state.icons_dir, &names).await;
    Ok(png.map(|bytes| {
        format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
    }))
}

/**
 * @brief  Dice si es el primer arranque de KLIK, y lo olvida.
 *
 * El editor lo pregunta al abrirse para mostrar el asistente de la vista
 * Apps una sola vez.
 *
 * @param[in]  state  Estado compartido de KLIK.
 * @return bool true solo la primera vez que se pregunta en un primer arranque.
 */
#[tauri::command]
pub fn take_first_run(state: State<'_, Shared>) -> bool {
    state.first_run.swap(false, std::sync::atomic::Ordering::SeqCst)
}

/**
 * @brief  Apps instaladas en el Mac, para el asistente de la vista Apps.
 *
 * @return Result con las apps ordenadas por nombre visible.
 */
#[tauri::command]
pub async fn installed_apps() -> Result<Vec<appicons::InstalledApp>, String> {
    tauri::async_runtime::spawn_blocking(appicons::installed_apps).await.map_err(|e| e.to_string())
}

/**
 * @brief  Lista los atajos de la app Atajos para el desplegable del editor.
 *
 * @return Result con los nombres de los atajos, o el error al consultarlos.
 */
#[tauri::command]
pub async fn list_shortcuts() -> Result<Vec<String>, String> {
    actions::list_apple_shortcuts().await
}

/**
 * @brief  Guarda una imagen propia elegida en el editor.
 *
 * @param[in]  state     Estado compartido de KLIK.
 * @param[in]  data_url  Imagen como data URL PNG (el editor ya la ha redimensionado).
 * @return Result con el nombre del archivo guardado, o el motivo del rechazo.
 */
#[tauri::command]
pub fn save_image(state: State<'_, Shared>, data_url: String) -> Result<String, String> {
    let b64 = data_url
        .strip_prefix("data:image/png;base64,")
        .ok_or("La imagen debe llegar como PNG")?;
    let png = base64::engine::general_purpose::STANDARD
        .decode(b64)
        .map_err(|_| "La imagen está dañada".to_string())?;
    state.save_image(&png)
}

/**
 * @brief  Devuelve una imagen propia para la vista previa del editor.
 *
 * @param[in]  state  Estado compartido de KLIK.
 * @param[in]  file   Nombre del archivo.
 * @return Option<String> con la imagen como data URL, o None si no existe.
 */
#[tauri::command]
pub fn image_data(state: State<'_, Shared>, file: String) -> Option<String> {
    state.read_image(&file).map(|bytes| {
        format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
    })
}
