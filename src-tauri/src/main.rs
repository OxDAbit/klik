/*
-------------------------------------------------------------------------------
Name:     src-tauri/src/main.rs
Purpose:  Punto de entrada de KLIK. Arranca la ventana del editor en el Mac
          y el servidor de red local que usa el iPad como botonera.
Version:  v0.0.1
Author:   David Alvarez Medina aka 0xDA_bit
Created:  30/11/2026
-------------------------------------------------------------------------------
*/

mod actions;
mod appicons;
mod commands;
mod config;
mod server;
mod state;

use state::AppState;
use tauri::{Manager, RunEvent, WindowEvent};

/**
 * @brief  Arranca la aplicación.
 *
 * Al cerrar la ventana solo se oculta, para que el iPad siga funcionando;
 * se vuelve a abrir desde el Dock y se sale con Cmd+Q.
 */
fn main() {
    let app = tauri::Builder::default()
        .setup(|app| {
            let dir = app.path().app_config_dir()?;
            let (listener, port) = server::bind()?;
            let state = AppState::new(app.handle().clone(), dir, port);
            app.manage(state.clone());
            tauri::async_runtime::spawn(server::serve(listener, state));
            println!("[klik] servidor del iPad en el puerto {port}");
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_config,
            commands::save_config,
            commands::connection_info,
            commands::test_button,
            commands::regenerate_token,
            commands::app_icon,
            commands::list_shortcuts,
            commands::save_image,
            commands::image_data,
        ])
        .build(tauri::generate_context!())
        .expect("no se pudo iniciar KLIK");

    app.run(|handle, event| {
        if let RunEvent::Reopen { .. } = event {
            if let Some(window) = handle.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }
    });
}
