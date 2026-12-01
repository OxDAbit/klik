/*
-------------------------------------------------------------------------------
Name:     src-tauri/src/tray.rs
Purpose:  Icono y menú de KLIK en la barra de menús de macOS. KLIK vive ahí
          como servidor del iPad; la ventana del editor solo se abre desde
          este menú, y mientras está cerrada la app no aparece en el Dock.
Version:  v0.0.5
Author:   David Alvarez Medina aka 0xDA_bit
Created:  01/12/2026
-------------------------------------------------------------------------------
*/

use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow, Wry};
use tauri_plugin_autostart::ManagerExt;

/// Elemento del menú que muestra si hay un iPad conectado.
pub struct TrayStatus(MenuItem<Wry>);

/**
 * @brief  Crea el icono de la barra de menús con su menú.
 *
 * @param[in]  app  Manejador de la app de Tauri.
 * @return tauri::Result vacío, o el error al crear el icono o el menú.
 */
pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let status = MenuItem::with_id(app, "status", "Ningún iPad conectado", false, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", "Abrir KLIK", true, None::<&str>)?;
    let connect = MenuItem::with_id(app, "connect", "Conectar iPad…", true, None::<&str>)?;
    let login_on = app.autolaunch().is_enabled().unwrap_or(false);
    let login = CheckMenuItem::with_id(app, "login", "Abrir al iniciar sesión", true, login_on, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Salir de KLIK", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &status,
            &PredefinedMenuItem::separator(app)?,
            &open,
            &connect,
            &PredefinedMenuItem::separator(app)?,
            &login,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;

    let login_item = login.clone();
    TrayIconBuilder::with_id("klik")
        // Plantilla monocroma: macOS la tiñe según el modo claro u oscuro.
        .icon_templated(Image::from_bytes(include_bytes!("../icons/tray.png"))?)
        .tooltip("KLIK")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "open" => show_window(app),
            "connect" => {
                show_window(app);
                let _ = app.emit("klik://open-connect", ());
            }
            "login" => {
                let launcher = app.autolaunch();
                let enabled = launcher.is_enabled().unwrap_or(false);
                let _ = if enabled { launcher.disable() } else { launcher.enable() };
                let _ = login_item.set_checked(launcher.is_enabled().unwrap_or(!enabled));
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;

    app.manage(TrayStatus(status));
    Ok(())
}

/**
 * @brief  Muestra la ventana del editor y la trae al frente.
 *
 * Mientras la ventana está abierta, KLIK aparece en el Dock y en Cmd+Tab
 * como una app normal.
 *
 * @param[in]  app  Manejador de la app de Tauri.
 */
pub fn show_window(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/**
 * @brief  Oculta la ventana del editor; KLIK sigue como servidor en la barra de menús.
 *
 * @param[in]  window  Ventana del editor.
 */
pub fn hide_window(window: &WebviewWindow) {
    let _ = window.hide();
    #[cfg(target_os = "macos")]
    let _ = window.app_handle().set_activation_policy(tauri::ActivationPolicy::Accessory);
}

/**
 * @brief  Actualiza en el menú el estado de conexión del iPad.
 *
 * @param[in]  app        Manejador de la app de Tauri.
 * @param[in]  connected  true si hay un iPad conectado.
 */
pub fn set_status(app: &AppHandle, connected: bool) {
    if let Some(status) = app.try_state::<TrayStatus>() {
        let _ = status.0.set_text(if connected { "iPad conectado" } else { "Ningún iPad conectado" });
    }
}
