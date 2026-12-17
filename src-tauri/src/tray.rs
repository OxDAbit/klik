/*
-------------------------------------------------------------------------------
Name:     src-tauri/src/tray.rs
Purpose:  Icono y menú de KLIK en la barra de menús de macOS. KLIK vive ahí
          como servidor del iPad; la ventana del editor solo se abre desde
          este menú, y mientras está cerrada la app no aparece en el Dock.
Version:  v0.0.7
Author:   David Alvarez Medina aka 0xDA_bit
Created:  01/12/2026
-------------------------------------------------------------------------------
*/

use tauri::image::Image;
use crate::state::Shared;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow, Wry};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

/// Elementos del menú que cambian de texto: estado del iPad y perfil activo.
pub struct TrayStatus {
    ipad: MenuItem<Wry>,
    profile: MenuItem<Wry>,
}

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
    let profile_label = app
        .try_state::<Shared>()
        .map(|s| s.profile_info().label)
        .unwrap_or_else(|| "Perfil público".into());
    let profile_info = MenuItem::with_id(app, "profile-info", profile_label, false, None::<&str>)?;
    let profile_menu = Submenu::with_items(
        app,
        "Perfil",
        true,
        &[
            &profile_info,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "profile-pick", "Elegir carpeta del perfil…", true, None::<&str>)?,
            &MenuItem::with_id(app, "profile-public", "Usar perfil público", true, None::<&str>)?,
        ],
    )?;
    let menu = Menu::with_items(
        app,
        &[
            &status,
            &PredefinedMenuItem::separator(app)?,
            &open,
            &connect,
            &PredefinedMenuItem::separator(app)?,
            &profile_menu,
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
            "profile-pick" => pick_profile(app),
            "profile-public" => apply_profile(app, None),
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;

    app.manage(TrayStatus { ipad: status, profile: profile_info });
    Ok(())
}

/**
 * @brief  Pide al usuario la carpeta de su perfil personal y la activa.
 *
 * @param[in]  app  Manejador de la app de Tauri.
 */
fn pick_profile(app: &AppHandle) {
    show_window(app);
    let handle = app.clone();
    let mut dialog = app.dialog().file().set_title("Carpeta del perfil de KLIK");
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    dialog.pick_folder(move |folder| {
        if let Some(path) = folder.and_then(|f| f.into_path().ok()) {
            apply_profile(&handle, Some(path));
        }
    });
}

/**
 * @brief  Activa un perfil y actualiza el menú; si falla, lo explica.
 *
 * @param[in]  app  Manejador de la app de Tauri.
 * @param[in]  dir  Carpeta del perfil personal, o None para el público.
 */
fn apply_profile(app: &AppHandle, dir: Option<std::path::PathBuf>) {
    let Some(state) = app.try_state::<Shared>() else { return };
    match state.set_profile(dir) {
        Ok(()) => refresh_profile(app),
        Err(e) => {
            app.dialog()
                .message(e)
                .title("No se pudo cambiar de perfil")
                .kind(MessageDialogKind::Error)
                .show(|_| {});
        }
    }
}

/**
 * @brief  Actualiza en el menú el nombre del perfil activo.
 *
 * @param[in]  app  Manejador de la app de Tauri.
 */
pub fn refresh_profile(app: &AppHandle) {
    if let (Some(status), Some(state)) = (app.try_state::<TrayStatus>(), app.try_state::<Shared>()) {
        let _ = status.profile.set_text(state.profile_info().label);
    }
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
    set_dev_icon();
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/**
 * @brief  Pone el icono de KLIK en el Dock y en Cmd+Tab cuando se ejecuta en desarrollo.
 *
 * Con «npm run dev» macOS lanza el binario suelto, sin el paquete .app, y
 * muestra el icono genérico de ejecutable. La app de la release no lo
 * necesita: su icono va en el paquete (icon.icns).
 */
#[cfg(all(target_os = "macos", debug_assertions))]
pub fn set_dev_icon() {
    use objc2::{AllocAnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;

    let Some(mtm) = MainThreadMarker::new() else { return };
    let data = NSData::with_bytes(include_bytes!("../icons/128x128@2x.png"));
    if let Some(image) = NSImage::initWithData(NSImage::alloc(), &data) {
        unsafe { NSApplication::sharedApplication(mtm).setApplicationIconImage(Some(&image)) };
    }
}

/**
 * @brief  En la release (y fuera de macOS) el icono ya lo pone el sistema.
 */
#[cfg(not(all(target_os = "macos", debug_assertions)))]
pub fn set_dev_icon() {}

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
        let _ = status.ipad.set_text(if connected { "iPad conectado" } else { "Ningún iPad conectado" });
    }
}
