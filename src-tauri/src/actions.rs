/*
-------------------------------------------------------------------------------
Name:     src-tauri/src/actions.rs
Purpose:  Ejecuta en el Mac las acciones de los botones: atajos de teclado,
          texto, multimedia y volumen, abrir apps y URLs y lanzar scripts.
          La inyección de teclas va siempre por el hilo principal, que es
          lo que exige macOS para consultar la distribución del teclado.
Version:  v0.1.0
Author:   David Alvarez Medina aka 0xDA_bit
Created:  30/11/2026
-------------------------------------------------------------------------------
*/

use crate::appicons;
use crate::config::Action;
use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;
use tauri::AppHandle;
use tokio::sync::oneshot;

/**
 * @brief  Ejecuta una acción y espera su resultado.
 *
 * @param[in]  app     Manejador de la app de Tauri, para usar el hilo principal.
 * @param[in]  action  Acción que se ejecuta.
 * @return Result vacío, o un mensaje de error en castellano.
 */
pub async fn run(app: &AppHandle, action: &Action) -> Result<(), String> {
    match action {
        Action::Shortcut { keys } => {
            let combo = parse_shortcut(keys)?;
            on_main_thread(app, move |enigo| press_combo(enigo, &combo)).await
        }
        Action::Text { text } => {
            let text = text.clone();
            on_main_thread(app, move |enigo| enigo.text(&text).map_err(|e| e.to_string())).await
        }
        Action::System { command } => {
            let combo = system_hotkey(command)?;
            on_main_thread(app, move |enigo| press_combo(enigo, &combo)).await
        }
        Action::Media { command } => {
            let key = media_key(command)?;
            on_main_thread(app, move |enigo| {
                enigo.key(key, Direction::Click).map_err(|e| e.to_string())
            })
            .await
        }
        Action::App { name, alternatives, fallback_url } => {
            let names = std::iter::once(name).chain(alternatives).map(String::as_str);
            match appicons::first_installed(names) {
                Some((_, path)) => spawn("open", &["-a", &path]),
                None if !fallback_url.trim().is_empty() => spawn("open", &[fallback_url.trim()]),
                None => spawn("open", &["-a", name]),
            }
        }
        Action::Url { url } => spawn("open", &[url]),
        Action::Script { command } => spawn("/bin/sh", &["-c", command]),
        Action::RunShortcut { name } => run_apple_shortcut(name).await,
        Action::Page { .. } => Ok(()),
        // Tocar «Ahora suena» pausa o reanuda; el resto de widgets solo muestran
        // información (el temporizador se maneja en el propio iPad).
        Action::Widget { widget, .. } if widget == "now_playing" => {
            on_main_thread(app, |enigo| {
                enigo.key(Key::MediaPlayPause, Direction::Click).map_err(|e| e.to_string())
            })
            .await
        }
        Action::Widget { .. } => Ok(()),
    }
}

/**
 * @brief  Ejecuta una función con Enigo en el hilo principal de la app.
 *
 * @param[in]  app  Manejador de la app de Tauri.
 * @param[in]  job  Función que recibe el Enigo y devuelve el resultado.
 * @return Result vacío, o el error de la función o del cambio de hilo.
 */
async fn on_main_thread<F>(app: &AppHandle, job: F) -> Result<(), String>
where
    F: FnOnce(&mut Enigo) -> Result<(), String> + Send + 'static,
{
    let (tx, rx) = oneshot::channel();
    app.run_on_main_thread(move || {
        let result = Enigo::new(&Settings::default())
            .map_err(|e| {
                format!("No se pudo controlar el teclado ({e}). Da permiso de Accesibilidad a KLIK")
            })
            .and_then(|mut enigo| job(&mut enigo));
        let _ = tx.send(result);
    })
    .map_err(|e| e.to_string())?;
    rx.await.map_err(|_| "La acción se canceló".to_string())?
}

/**
 * @brief  Traduce una orden multimedia a su tecla.
 *
 * @param[in]  command  Orden: play_pause, next, previous, volume_up, volume_down o mute.
 * @return Key de Enigo, o error si la orden no existe.
 */
fn media_key(command: &str) -> Result<Key, String> {
    Ok(match command {
        "play_pause" => Key::MediaPlayPause,
        "next" => Key::MediaNextTrack,
        "previous" => Key::MediaPrevTrack,
        "volume_up" => Key::VolumeUp,
        "volume_down" => Key::VolumeDown,
        "mute" => Key::VolumeMute,
        other => return Err(format!("Orden multimedia desconocida: {other}")),
    })
}

/// Combinación ya interpretada: modificadores y tecla final.
#[derive(Debug, PartialEq)]
pub struct Combo {
    pub modifiers: Vec<Key>,
    pub key: Key,
}

/**
 * @brief  Interpreta un atajo escrito como texto, p. ej. "cmd+shift+4".
 *
 * Acepta los modificadores cmd, shift, ctrl y alt (y sus alias ⌘, ⇧, ⌃, ⌥,
 * command, control, option, opt) y una tecla final: un carácter, una
 * tecla con nombre (space, enter, tab, esc, delete, flechas, home, end,
 * pageup, pagedown) o una de función (f1 a f20).
 *
 * @param[in]  text  Atajo en texto.
 * @return Combo interpretado, o un mensaje de error.
 */
pub fn parse_shortcut(text: &str) -> Result<Combo, String> {
    let parts: Vec<String> = text
        .split('+')
        .map(|p| p.trim().to_lowercase())
        .filter(|p| !p.is_empty())
        .collect();
    let (last, mods) = parts
        .split_last()
        .ok_or_else(|| "El atajo está vacío".to_string())?;

    let mut modifiers = Vec::new();
    for m in mods {
        modifiers.push(match m.as_str() {
            "cmd" | "command" | "⌘" | "meta" => Key::Meta,
            "shift" | "⇧" => Key::Shift,
            "ctrl" | "control" | "⌃" => Key::Control,
            "alt" | "option" | "opt" | "⌥" => Key::Alt,
            other => return Err(format!("Modificador desconocido: «{other}»")),
        });
    }

    let key = match last.as_str() {
        "space" | "espacio" => Key::Space,
        "enter" | "return" | "intro" => Key::Return,
        "tab" => Key::Tab,
        "esc" | "escape" => Key::Escape,
        "delete" | "backspace" | "borrar" => Key::Backspace,
        "up" | "arriba" => Key::UpArrow,
        "down" | "abajo" => Key::DownArrow,
        "left" | "izquierda" => Key::LeftArrow,
        "right" | "derecha" => Key::RightArrow,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        f if f.len() > 1 && f.starts_with('f') && f[1..].parse::<u8>().is_ok() => {
            function_key(f[1..].parse().unwrap())?
        }
        digit if digit.len() == 1 && digit.as_bytes()[0].is_ascii_digit() => digit_key(digit.as_bytes()[0]),
        single if single.chars().count() == 1 => Key::Unicode(single.chars().next().unwrap()),
        other => return Err(format!("Tecla desconocida: «{other}»")),
    };
    Ok(Combo { modifiers, key })
}

/**
 * @brief  Tecla física de un dígito de la fila superior del teclado.
 *
 * Enigo traduce los caracteres buscando la última tecla que los escribe, y
 * para los dígitos esa es la del teclado numérico; macOS no reconoce sus
 * atajos (p. ej. ⌘⇧4) con ella. Por eso los dígitos van por código físico.
 *
 * @param[in]  digit  Dígito en ASCII ('0' a '9').
 * @return Key con el código de la tecla de la fila superior.
 */
fn digit_key(digit: u8) -> Key {
    // Códigos virtuales de macOS de las teclas 0 a 9 de la fila superior.
    const CODES: [u32; 10] = [29, 18, 19, 20, 21, 23, 22, 26, 28, 25];
    Key::Other(CODES[(digit - b'0') as usize])
}

/**
 * @brief  Lee de las preferencias de macOS el atajo de una función del sistema.
 *
 * Usa el atajo que el usuario tenga configurado en Ajustes del Sistema →
 * Teclado → Funciones rápidas, o el de fábrica si nunca se cambió.
 *
 * @param[in]  command  Función: spotlight, screenshot_area, screenshot_area_clipboard,
 *                      screenshot_full, screenshot_tool o mission_control.
 * @return Result con la combinación que hay que pulsar, o el motivo del error.
 */
fn system_hotkey(command: &str) -> Result<Combo, String> {
    // Identificador en com.apple.symbolichotkeys, tecla y modificadores de fábrica.
    let (id, default_key, default_mods): (u32, u32, u64) = match command {
        "spotlight" => (64, 49, 0x10_0000),
        "screenshot_full" => (28, 20, 0x12_0000),
        "screenshot_area" => (30, 21, 0x12_0000),
        "screenshot_area_clipboard" => (31, 21, 0x16_0000),
        "screenshot_tool" => (184, 23, 0x12_0000),
        "mission_control" => (32, 126, 0x04_0000),
        other => return Err(format!("Función del sistema desconocida: {other}")),
    };
    let plist = format!(
        "{}/Library/Preferences/com.apple.symbolichotkeys.plist",
        std::env::var("HOME").unwrap_or_default()
    );
    let read = |path: &str, fmt: &str| {
        Command::new("plutil")
            .args(["-extract", path, fmt, "-o", "-", &plist])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    };

    let base = format!("AppleSymbolicHotKeys.{id}");
    if read(&format!("{base}.enabled"), "raw").as_deref() == Some("false") {
        return Err("Ese atajo está desactivado en Ajustes del Sistema → Teclado → Funciones rápidas".into());
    }
    let (key, mods) = read(&format!("{base}.value.parameters"), "json")
        .and_then(|json| serde_json::from_str::<Vec<u64>>(&json).ok())
        .filter(|p| p.len() == 3)
        .map(|p| (p[1] as u32, p[2]))
        .unwrap_or((default_key, default_mods));

    let mut modifiers = Vec::new();
    if mods & 0x04_0000 != 0 { modifiers.push(Key::Control); }
    if mods & 0x08_0000 != 0 { modifiers.push(Key::Alt); }
    if mods & 0x02_0000 != 0 { modifiers.push(Key::Shift); }
    if mods & 0x10_0000 != 0 { modifiers.push(Key::Meta); }
    Ok(Combo { modifiers, key: Key::Other(key) })
}

/**
 * @brief  Devuelve la tecla de función F1–F20.
 *
 * @param[in]  n  Número de la tecla de función.
 * @return Key correspondiente, o error si está fuera de rango.
 */
fn function_key(n: u8) -> Result<Key, String> {
    const KEYS: [Key; 20] = [
        Key::F1, Key::F2, Key::F3, Key::F4, Key::F5, Key::F6, Key::F7, Key::F8, Key::F9, Key::F10,
        Key::F11, Key::F12, Key::F13, Key::F14, Key::F15, Key::F16, Key::F17, Key::F18, Key::F19,
        Key::F20,
    ];
    KEYS.get((n as usize).wrapping_sub(1))
        .copied()
        .ok_or_else(|| format!("Tecla de función fuera de rango: F{n}"))
}

/// Pausa entre eventos de teclado. Los atajos globales de macOS (Spotlight,
/// capturas de pantalla) ignoran las combinaciones enviadas sin pausas.
const KEY_GAP: Duration = Duration::from_millis(30);

/**
 * @brief  Pulsa una combinación: baja modificadores, pulsa la tecla y los suelta.
 *
 * Deja una pausa corta entre cada evento y mantiene la tecla pulsada un
 * instante, como haría una persona, para que macOS reconozca los atajos
 * globales del sistema.
 *
 * @param[in,out]  enigo  Controlador de teclado.
 * @param[in]      combo  Combinación que se pulsa.
 * @return Result vacío, o el error de Enigo.
 */
fn press_combo(enigo: &mut Enigo, combo: &Combo) -> Result<(), String> {
    let mut result = Ok(());
    let mut pressed = Vec::new();
    for m in &combo.modifiers {
        if let Err(e) = enigo.key(*m, Direction::Press) {
            result = Err(e.to_string());
            break;
        }
        pressed.push(*m);
        thread::sleep(KEY_GAP);
    }
    if result.is_ok() {
        result = enigo
            .key(combo.key, Direction::Press)
            .and_then(|_| {
                thread::sleep(KEY_GAP);
                enigo.key(combo.key, Direction::Release)
            })
            .map_err(|e| e.to_string());
        thread::sleep(KEY_GAP);
    }
    // Suelta siempre lo que se haya pulsado, aunque algo falle por el camino.
    for m in pressed.iter().rev() {
        let _ = enigo.key(*m, Direction::Release);
        thread::sleep(KEY_GAP);
    }
    result
}

/**
 * @brief  Ejecuta un atajo de la app Atajos y espera a que termine.
 *
 * Así se controlan los accesorios de HomeKit: cada botón lanza un atajo
 * creado en Atajos con la acción «Controlar Casa».
 *
 * @param[in]  name  Nombre exacto del atajo.
 * @return Result vacío, o el mensaje de error de Atajos.
 */
async fn run_apple_shortcut(name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("Indica el nombre del atajo".into());
    }
    let out = tokio::process::Command::new("shortcuts")
        .args(["run", name])
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(|e| format!("No se pudo ejecutar Atajos: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() { format!("El atajo «{name}» ha fallado") } else { err })
    }
}

/**
 * @brief  Lista los atajos disponibles en la app Atajos.
 *
 * @return Result con los nombres de los atajos, o el error al consultarlos.
 */
pub async fn list_apple_shortcuts() -> Result<Vec<String>, String> {
    let out = tokio::process::Command::new("shortcuts")
        .arg("list")
        .output()
        .await
        .map_err(|e| format!("No se pudo consultar Atajos: {e}"))?;
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect())
}

/**
 * @brief  Lanza un proceso sin esperar a que termine.
 *
 * @param[in]  program  Programa que se ejecuta.
 * @param[in]  args     Argumentos del programa.
 * @return Result vacío, o el error al lanzarlo.
 */
fn spawn(program: &str, args: &[&str]) -> Result<(), String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("No se pudo ejecutar {program}: {e}"))?;
    // Recoge el proceso al terminar para que no quede como zombi.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpreta_atajos() {
        let c = parse_shortcut("cmd+shift+4").unwrap();
        assert_eq!(c.modifiers, vec![Key::Meta, Key::Shift]);
        assert_eq!(c.key, Key::Other(21));
        assert_eq!(parse_shortcut("⌘ + Space").unwrap().key, Key::Space);
        assert_eq!(parse_shortcut("f5").unwrap().key, Key::F5);
        assert_eq!(parse_shortcut("f").unwrap().key, Key::Unicode('f'));
        assert!(parse_shortcut("hyper+a").is_err());
        assert!(parse_shortcut("").is_err());
        assert!(parse_shortcut("f21").is_err());
    }

    #[test]
    fn atajos_de_sistema() {
        let spot = system_hotkey("spotlight").unwrap();
        assert!(matches!(spot.key, Key::Other(_)));
        assert!(!spot.modifiers.is_empty());
        assert!(system_hotkey("teletransporte").is_err());
    }

    #[test]
    fn ordenes_multimedia() {
        assert_eq!(media_key("mute").unwrap(), Key::VolumeMute);
        assert!(media_key("rebobinar").is_err());
    }
}
