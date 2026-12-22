/*
-------------------------------------------------------------------------------
Name:     src-tauri/src/appmenu.rs
Purpose:  Menú de la app de KLIK en la barra de macOS (KLIK, Edición,
          Visualización, Ventana y Ayuda), en el idioma del Mac:
          español si el sistema está en español e inglés en cualquier otro.
Version:  v0.2.0
Author:   David Alvarez Medina aka 0xDA_bit
Created:  22/12/2026
-------------------------------------------------------------------------------
*/

use tauri::menu::{
    AboutMetadata, Menu, PredefinedMenuItem, Submenu, HELP_SUBMENU_ID, WINDOW_SUBMENU_ID,
};
use tauri::{AppHandle, Runtime};

/// Textos del menú de la app en un idioma.
struct Texts {
    about: &'static str,
    services: &'static str,
    hide: &'static str,
    hide_others: &'static str,
    show_all: &'static str,
    quit: &'static str,
    close_window: &'static str,
    edit: &'static str,
    undo: &'static str,
    redo: &'static str,
    cut: &'static str,
    copy: &'static str,
    paste: &'static str,
    select_all: &'static str,
    view: &'static str,
    fullscreen: &'static str,
    window: &'static str,
    minimize: &'static str,
    zoom: &'static str,
    help: &'static str,
}

/// Menú en español, con los nombres que usa macOS.
const ES: Texts = Texts {
    about: "Acerca de KLIK",
    services: "Servicios",
    hide: "Ocultar KLIK",
    hide_others: "Ocultar otros",
    show_all: "Mostrar todo",
    quit: "Salir de KLIK",
    close_window: "Cerrar ventana",
    edit: "Edición",
    undo: "Deshacer",
    redo: "Rehacer",
    cut: "Cortar",
    copy: "Copiar",
    paste: "Pegar",
    select_all: "Seleccionar todo",
    view: "Visualización",
    fullscreen: "Pantalla completa",
    window: "Ventana",
    minimize: "Minimizar",
    zoom: "Zoom",
    help: "Ayuda",
};

/// Menú en inglés, para cualquier idioma que no sea el español.
const EN: Texts = Texts {
    about: "About KLIK",
    services: "Services",
    hide: "Hide KLIK",
    hide_others: "Hide Others",
    show_all: "Show All",
    quit: "Quit KLIK",
    close_window: "Close Window",
    edit: "Edit",
    undo: "Undo",
    redo: "Redo",
    cut: "Cut",
    copy: "Copy",
    paste: "Paste",
    select_all: "Select All",
    view: "View",
    fullscreen: "Enter Full Screen",
    window: "Window",
    minimize: "Minimize",
    zoom: "Zoom",
    help: "Help",
};

/**
 * @brief  Elige los textos del menú según un idioma.
 *
 * @param[in]  locale  Idioma preferido del sistema (p. ej. «es-ES», «en-GB»),
 *                     o None si no se pudo leer.
 * @return Los textos en español si el idioma empieza por «es»; en inglés
 *         en cualquier otro caso.
 */
fn texts_for(locale: Option<&str>) -> &'static Texts {
    match locale {
        Some(l) if l.to_ascii_lowercase().starts_with("es") => &ES,
        _ => &EN,
    }
}

/**
 * @brief  Crea el menú de la app en el idioma preferido del Mac.
 *
 * Sustituye al menú por defecto de Tauri, cuyos textos están fijos en
 * inglés. Mantiene sus mismos elementos y atajos (Cmd+Q, Cmd+C, Cmd+V…),
 * que el editor necesita para copiar y pegar en sus campos.
 *
 * @param[in]  app  Manejador de la app de Tauri.
 * @return El menú listo para la app, o el error al crearlo.
 */
pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let t = texts_for(sys_locale::get_locale().as_deref());
    let info = app.package_info();
    let about = AboutMetadata {
        name: Some(info.name.clone()),
        version: Some(info.version.to_string()),
        copyright: app.config().bundle.copyright.clone(),
        authors: app.config().bundle.publisher.clone().map(|p| vec![p]),
        ..Default::default()
    };

    let app_menu = Submenu::with_items(
        app,
        info.name.clone(),
        true,
        &[
            &PredefinedMenuItem::about(app, Some(t.about), Some(about))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::services(app, Some(t.services))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::hide(app, Some(t.hide))?,
            &PredefinedMenuItem::hide_others(app, Some(t.hide_others))?,
            &PredefinedMenuItem::show_all(app, Some(t.show_all))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::quit(app, Some(t.quit))?,
        ],
    )?;
    let edit_menu = Submenu::with_items(
        app,
        t.edit,
        true,
        &[
            &PredefinedMenuItem::undo(app, Some(t.undo))?,
            &PredefinedMenuItem::redo(app, Some(t.redo))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, Some(t.cut))?,
            &PredefinedMenuItem::copy(app, Some(t.copy))?,
            &PredefinedMenuItem::paste(app, Some(t.paste))?,
            &PredefinedMenuItem::select_all(app, Some(t.select_all))?,
        ],
    )?;
    let view_menu = Submenu::with_items(
        app,
        t.view,
        true,
        &[&PredefinedMenuItem::fullscreen(app, Some(t.fullscreen))?],
    )?;
    let window_menu = Submenu::with_id_and_items(
        app,
        WINDOW_SUBMENU_ID,
        t.window,
        true,
        &[
            &PredefinedMenuItem::minimize(app, Some(t.minimize))?,
            &PredefinedMenuItem::maximize(app, Some(t.zoom))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::close_window(app, Some(t.close_window))?,
        ],
    )?;
    let help_menu = Submenu::with_id_and_items(app, HELP_SUBMENU_ID, t.help, true, &[])?;

    Menu::with_items(
        app,
        &[&app_menu, &edit_menu, &view_menu, &window_menu, &help_menu],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /**
     * @brief  Comprueba que el menú sale en español solo con el Mac en español.
     */
    #[test]
    fn idioma_del_menu() {
        assert_eq!(texts_for(Some("es-ES")).edit, "Edición");
        assert_eq!(texts_for(Some("es-419")).quit, "Salir de KLIK");
        assert_eq!(texts_for(Some("en-GB")).edit, "Edit");
        assert_eq!(texts_for(Some("fr-FR")).edit, "Edit");
        assert_eq!(texts_for(None).edit, "Edit");
    }
}
