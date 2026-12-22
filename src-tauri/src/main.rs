/*
-------------------------------------------------------------------------------
Name:     src-tauri/src/main.rs
Purpose:  Punto de entrada de KLIK. Arranca la ventana del editor en el Mac
          y el servidor de red local que usa el iPad como botonera.
Version:  v0.2.0
Author:   David Alvarez Medina aka 0xDA_bit
Created:  30/11/2026
-------------------------------------------------------------------------------
*/

mod actions;
mod appmenu;
mod appicons;
mod commands;
mod config;
mod server;
mod state;
mod status;
mod widgets;
mod tray;

use state::AppState;
use tauri::{Manager, RunEvent, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

/**
 * @brief  Arranca la aplicación.
 *
 * KLIK arranca sin ventana, como icono en la barra de menús: hace de
 * servidor del iPad y el editor solo se abre desde ese menú. Al cerrar la
 * ventana se oculta y el servidor sigue funcionando. En las compilaciones
 * de distribución se registra para abrirse al iniciar sesión la primera vez.
 * El menú de la app sale en el idioma del Mac.
 */
fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .plugin(tauri_plugin_dialog::init())
        .menu(appmenu::build)
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let dir = app.path().app_config_dir()?;
            let (listener, port) = server::bind()?;
            let state = AppState::new(app.handle().clone(), dir, port);
            let first_run = state.first_run.load(std::sync::atomic::Ordering::SeqCst);
            app.manage(state.clone());
            tauri::async_runtime::spawn(server::serve(listener, state.clone()));
            tauri::async_runtime::spawn(widgets::weather_loop(state.clone()));
            tauri::async_runtime::spawn(status::watch(state));
            tray::build(app.handle())?;
            tray::set_dev_icon();
            // La primera vez, el editor se abre solo para elegir las apps.
            if first_run {
                tray::show_window(app.handle());
            }
            enable_autostart_once(app.handle(), &app.path().app_config_dir()?);
            println!("[klik] servidor del iPad en el puerto {port}");
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                if let Some(webview) = window.app_handle().get_webview_window(window.label()) {
                    tray::hide_window(&webview);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_config,
            commands::save_config,
            commands::connection_info,
            commands::app_status,
            commands::test_button,
            commands::regenerate_token,
            commands::app_icon,
            commands::list_shortcuts,
            commands::save_image,
            commands::image_data,
            commands::take_first_run,
            commands::installed_apps,
        ])
        .build(tauri::generate_context!())
        .expect("no se pudo iniciar KLIK");

    app.run(|handle, event| {
        if let RunEvent::Reopen { .. } = event {
            tray::show_window(handle);
        }
    });
}

/**
 * @brief  Activa el arranque al iniciar sesión la primera vez que se abre KLIK.
 *
 * Solo en compilaciones de distribución, para no registrar el binario de
 * desarrollo. Deja una marca para no volver a activarlo si el usuario lo
 * desactiva después desde el menú.
 *
 * @param[in]  app  Manejador de la app de Tauri.
 * @param[in]  dir  Carpeta de datos de KLIK, donde se guarda la marca.
 */
fn enable_autostart_once(app: &tauri::AppHandle, dir: &std::path::Path) {
    if cfg!(debug_assertions) {
        return;
    }
    let mark = dir.join("autostart-configured");
    if mark.exists() {
        return;
    }
    if app.autolaunch().enable().is_ok() {
        let _ = std::fs::write(mark, "1");
    }
}
