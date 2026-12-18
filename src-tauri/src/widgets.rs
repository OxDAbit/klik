/*
-------------------------------------------------------------------------------
Name:     src-tauri/src/widgets.rs
Purpose:  Datos del Mac para los widgets del iPad: lo que suena en Música o
          Spotify (con su carátula), el uso de CPU, memoria y batería, y el
          clima del sitio donde está el Mac (ubicación de macOS + Open-Meteo).
          La fecha y hora y el temporizador los calcula el propio iPad.
Version:  v0.1.0
Author:   David Alvarez Medina aka 0xDA_bit
Created:  18/12/2026
-------------------------------------------------------------------------------
*/

use crate::state::Shared;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::Duration;

/// Cada cuánto se actualiza el clima.
const WEATHER_EVERY: Duration = Duration::from_secs(15 * 60);
/// Espera entre intentos mientras no hay ubicación (permiso pendiente, Wi-Fi…).
const WEATHER_RETRY: Duration = Duration::from_secs(20);

/// Datos de los widgets que se mandan al iPad y al editor.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct WidgetData {
    /// Canción actual, si hay un widget «Ahora suena».
    #[serde(skip_serializing_if = "Option::is_none")]
    pub now_playing: Option<NowPlaying>,
    /// Uso del Mac, si hay un widget «Sistema».
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system: Option<SystemInfo>,
    /// Clima, si hay un widget «Clima».
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weather: Option<Weather>,
}

/// Canción que suena (o está en pausa) en Música o Spotify.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct NowPlaying {
    /// "Music" o "Spotify".
    pub app: String,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    /// Segundo de la canción y duración total, en segundos.
    pub position: u32,
    pub duration: u32,
    /// Huella de la carátula para pedirla al Mac («/nowart?k=…»), o una URL
    /// de Spotify; vacía si la canción no tiene carátula.
    pub art: String,
}

/// Uso del Mac.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct SystemInfo {
    /// Uso de CPU y de memoria, en tanto por ciento.
    pub cpu: u8,
    pub memory: u8,
    /// Carga de la batería (None en Macs sin batería) y si está enchufado.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub battery: Option<u8>,
    pub charging: bool,
}

/// Clima actual.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Weather {
    /// Temperaturas en grados centígrados.
    pub temp: i32,
    pub min: i32,
    pub max: i32,
    /// Código WMO del estado del cielo (0 despejado, 61 lluvia…).
    pub code: u32,
    /// true de día, false de noche (para el icono de sol o luna).
    pub day: bool,
    /// Motivo si no hay datos (p. ej. sin permiso de ubicación); vacío si los hay.
    pub error: String,
}

/// Último clima leído; lo rellena el bucle del clima y lo lee el de estado.
static WEATHER: Mutex<Option<Weather>> = Mutex::new(None);

/**
 * @brief  Último clima leído, si lo hay.
 *
 * @return Option<Weather> con el clima o el motivo de que no lo haya.
 */
pub fn weather() -> Option<Weather> {
    WEATHER.lock().ok().and_then(|w| w.clone())
}

/**
 * @brief  Guarda el último clima leído.
 *
 * @param[in]  weather  Clima, o un Weather con el motivo en «error».
 */
fn set_weather(weather: Weather) {
    if let Ok(mut slot) = WEATHER.lock() {
        *slot = Some(weather);
    }
}

/**
 * @brief  Widgets que usa la configuración.
 *
 * @param[in]  state  Estado compartido de KLIK.
 * @return Vec<String> con los nombres (clock, weather…), sin repetir.
 */
pub fn used(state: &Shared) -> Vec<String> {
    let mut kinds: Vec<String> = state
        .config()
        .pages
        .iter()
        .flat_map(|p| &p.buttons)
        .filter_map(|b| match &b.action {
            crate::config::Action::Widget { widget, .. } => Some(widget.clone()),
            _ => None,
        })
        .collect();
    kinds.sort();
    kinds.dedup();
    kinds
}

/* --------------------------------------------------------------------------
   Ahora suena
   -------------------------------------------------------------------------- */

/// Script de AppleScript que devuelve el estado de un reproductor en una línea:
/// estado, título, artista, posición y duración separados por tabuladores.
fn player_script(app: &str) -> String {
    let duration = if app == "Spotify" { "(duration of t) / 1000" } else { "duration of t" };
    format!(
        "tell application \"{app}\"\n\
           if player state is stopped then return \"stopped\"\n\
           set t to current track\n\
           return (player state as string) & tab & (name of t) & tab & (artist of t) & tab & \
                  ((player position as integer) as string) & tab & (({duration}) as integer as string)\n\
         end tell"
    )
}

/**
 * @brief  Lee la canción de los reproductores abiertos.
 *
 * Si los dos están abiertos, gana el que esté sonando (Música si ninguno).
 *
 * @param[in]  running   Reproductores abiertos ("Music", "Spotify").
 * @param[in]  art_dir   Carpeta donde se guarda la carátula de Música.
 * @param[in,out] last_art  Canción de la última carátula guardada, para no repetir.
 * @return Option<NowPlaying> con la canción, o None si no hay ninguna.
 */
pub fn now_playing(running: &[&str], art_dir: &Path, last_art: &mut String) -> Option<NowPlaying> {
    let mut found: Vec<NowPlaying> = running
        .iter()
        .filter_map(|app| {
            let out = osascript(&player_script(app))?;
            let parts: Vec<&str> = out.trim_end().split('\t').collect();
            if parts.len() < 5 {
                return None;
            }
            Some(NowPlaying {
                app: app.to_string(),
                playing: parts[0] == "playing",
                title: parts[1].to_string(),
                artist: parts[2].to_string(),
                position: parts[3].parse().unwrap_or(0),
                duration: parts[4].parse().unwrap_or(0),
                art: String::new(),
            })
        })
        .collect();
    found.sort_by_key(|n| !n.playing);
    let mut song = found.into_iter().next()?;
    song.art = artwork(&song, art_dir, last_art);
    Some(song)
}

/**
 * @brief  Carátula de la canción: URL de Spotify o huella de la guardada de Música.
 *
 * @param[in]      song      Canción.
 * @param[in]      art_dir   Carpeta donde se guarda la carátula de Música.
 * @param[in,out]  last_art  Canción de la última carátula guardada.
 * @return String con la URL o la huella, vacía si no hay carátula.
 */
fn artwork(song: &NowPlaying, art_dir: &Path, last_art: &mut String) -> String {
    if song.app == "Spotify" {
        return osascript("tell application \"Spotify\" to artwork url of current track")
            .map(|s| s.trim().to_string())
            .filter(|s| s.starts_with("https://"))
            .unwrap_or_default();
    }
    let key = art_key(&song.title, &song.artist);
    let file = art_path(art_dir);
    if *last_art != key {
        let _ = std::fs::create_dir_all(art_dir);
        let script = format!(
            "tell application \"Music\"\n\
               set t to current track\n\
               if (count of artworks of t) = 0 then return \"\"\n\
               set d to raw data of artwork 1 of t\n\
             end tell\n\
             set f to open for access (POSIX file \"{}\") with write permission\n\
             set eof f to 0\n\
             write d to f\n\
             close access f\n\
             return \"ok\"",
            file.display()
        );
        let saved = osascript(&script).is_some_and(|s| s.trim() == "ok");
        if !saved {
            let _ = std::fs::remove_file(&file);
        }
        *last_art = key.clone();
    }
    if file.exists() { key } else { String::new() }
}

/**
 * @brief  Huella corta de una canción, para que el iPad sepa cuándo cambia la carátula.
 *
 * @param[in]  title   Título.
 * @param[in]  artist  Artista.
 * @return String con la huella en hexadecimal.
 */
fn art_key(title: &str, artist: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (title, artist).hash(&mut h);
    format!("{:x}", h.finish())
}

/**
 * @brief  Archivo donde se guarda la carátula de Música.
 *
 * @param[in]  art_dir  Carpeta de cachés de KLIK.
 * @return PathBuf del archivo.
 */
pub fn art_path(art_dir: &Path) -> PathBuf {
    art_dir.join("now-playing-art")
}

/* --------------------------------------------------------------------------
   Sistema
   -------------------------------------------------------------------------- */

/// Lector de CPU y memoria (necesita dos lecturas seguidas para la CPU).
pub struct SystemReader {
    /// None si macOS no deja leer el sistema; entonces CPU y memoria salen a 0.
    sys: Option<sysinfo::System>,
    battery: (Option<u8>, bool),
    round: u32,
}

impl SystemReader {
    /**
     * @brief  Crea el lector.
     *
     * @return SystemReader listo para leer.
     */
    pub fn new() -> Self {
        let mut sys = sysinfo::System::new().ok();
        if let Some(sys) = sys.as_mut() {
            sys.refresh_cpu_usage();
        }
        SystemReader { sys, battery: (None, false), round: 0 }
    }

    /**
     * @brief  Lee el uso del Mac.
     *
     * La batería se consulta una de cada diez veces: cambia despacio.
     *
     * @return SystemInfo con los porcentajes.
     */
    pub fn read(&mut self) -> SystemInfo {
        if self.round.is_multiple_of(10) {
            self.battery = battery();
        }
        self.round += 1;
        let (cpu, memory) = match self.sys.as_mut() {
            Some(sys) => {
                sys.refresh_cpu_usage();
                sys.refresh_memory();
                let total = sys.total_memory().max(1) as f64;
                (
                    sys.global_cpu_usage().round().clamp(0.0, 100.0) as u8,
                    (sys.used_memory() as f64 * 100.0 / total).round().clamp(0.0, 100.0) as u8,
                )
            }
            None => (0, 0),
        };
        SystemInfo {
            cpu,
            memory,
            battery: self.battery.0,
            charging: self.battery.1,
        }
    }
}

/**
 * @brief  Carga de la batería con «pmset -g batt».
 *
 * @return (Option<u8>, bool) con el porcentaje (None sin batería) y si está enchufado.
 */
fn battery() -> (Option<u8>, bool) {
    let Ok(out) = Command::new("pmset").args(["-g", "batt"]).output() else { return (None, false) };
    let text = String::from_utf8_lossy(&out.stdout);
    let plugged = text.contains("AC Power");
    let percent = text
        .split(['\t', ';'])
        .find_map(|part| part.trim().strip_suffix('%')?.parse::<u8>().ok());
    (percent, plugged)
}

/* --------------------------------------------------------------------------
   Clima
   -------------------------------------------------------------------------- */

/**
 * @brief  Bucle que actualiza el clima mientras haya un widget de clima.
 *
 * Pide la ubicación a macOS (la primera vez sale el permiso de Localización)
 * y consulta Open-Meteo, que es gratis y no necesita cuenta. Las coordenadas
 * se redondean a dos decimales (~1 km) antes de enviarlas.
 *
 * @param[in]  state  Estado compartido de KLIK.
 */
pub async fn weather_loop(state: Shared) {
    loop {
        if !used(&state).iter().any(|w| w == "weather") {
            tokio::time::sleep(WEATHER_RETRY).await;
            continue;
        }
        let wait = match location(&state).await {
            Ok((lat, lon)) => match tokio::task::spawn_blocking(move || fetch_weather(lat, lon)).await {
                Ok(Ok(weather)) => {
                    set_weather(weather);
                    state.status_kick.notify_one();
                    WEATHER_EVERY
                }
                Ok(Err(error)) => {
                    keep_or_fail(error);
                    WEATHER_RETRY * 3
                }
                Err(_) => WEATHER_RETRY,
            },
            Err(error) => {
                keep_or_fail(error);
                WEATHER_RETRY
            }
        };
        tokio::time::sleep(wait).await;
    }
}

/**
 * @brief  Anota un fallo del clima sin borrar unos datos buenos anteriores.
 *
 * @param[in]  error  Motivo del fallo, en castellano.
 */
fn keep_or_fail(error: String) {
    let has_data = weather().is_some_and(|w| w.error.is_empty());
    if !has_data {
        set_weather(Weather { error, ..Weather::default() });
    }
}

/**
 * @brief  Consulta el clima actual en Open-Meteo con curl.
 *
 * @param[in]  lat  Latitud.
 * @param[in]  lon  Longitud.
 * @return Result con el clima o el motivo del fallo.
 */
fn fetch_weather(lat: f64, lon: f64) -> Result<Weather, String> {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat:.2}&longitude={lon:.2}\
         &current=temperature_2m,weather_code,is_day\
         &daily=temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=1"
    );
    let out = Command::new("curl")
        .args(["-sS", "--max-time", "15", &url])
        .output()
        .map_err(|e| format!("No se pudo consultar el clima ({e})"))?;
    if !out.status.success() {
        return Err("Sin conexión con el servicio del clima".into());
    }
    let json: serde_json::Value =
        serde_json::from_slice(&out.stdout).map_err(|_| "Respuesta del clima no válida".to_string())?;
    let num = |v: &serde_json::Value| v.as_f64().map(|n| n.round() as i32);
    let current = &json["current"];
    Ok(Weather {
        temp: num(&current["temperature_2m"]).ok_or("Respuesta del clima incompleta")?,
        code: current["weather_code"].as_u64().unwrap_or(0) as u32,
        day: current["is_day"].as_u64().unwrap_or(1) == 1,
        min: num(&json["daily"]["temperature_2m_min"][0]).unwrap_or(0),
        max: num(&json["daily"]["temperature_2m_max"][0]).unwrap_or(0),
        error: String::new(),
    })
}

#[cfg(target_os = "macos")]
mod mac_location {
    use objc2::rc::Retained;
    use objc2_core_location::{CLAuthorizationStatus, CLLocationManager};
    use std::cell::RefCell;

    thread_local! {
        /// Gestor de ubicación; vive en el hilo principal mientras KLIK esté abierta.
        static MANAGER: RefCell<Option<Retained<CLLocationManager>>> = const { RefCell::new(None) };
    }

    /**
     * @brief  Lee la ubicación del Mac (en el hilo principal).
     *
     * La primera vez crea el gestor y pide permiso; las siguientes devuelve
     * la última posición conocida.
     *
     * @return Result con (latitud, longitud) o el motivo en castellano.
     */
    pub fn read() -> Result<(f64, f64), String> {
        MANAGER.with(|cell| {
            let mut slot = cell.borrow_mut();
            let manager = slot.get_or_insert_with(|| unsafe {
                let m = CLLocationManager::new();
                // Basta con saber la ciudad: precisión de kilómetros.
                m.setDesiredAccuracy(1000.0);
                m.requestWhenInUseAuthorization();
                m.startUpdatingLocation();
                m
            });
            let status = unsafe { manager.authorizationStatus() };
            if status == CLAuthorizationStatus::Denied || status == CLAuthorizationStatus::Restricted {
                return Err("Da permiso de Localización a KLIK".into());
            }
            match unsafe { manager.location() } {
                Some(loc) => {
                    let c = unsafe { loc.coordinate() };
                    Ok((c.latitude, c.longitude))
                }
                None => {
                    unsafe { manager.startUpdatingLocation() };
                    Err("Buscando la ubicación…".into())
                }
            }
        })
    }
}

/**
 * @brief  Ubicación del Mac, leída en el hilo principal.
 *
 * @param[in]  state  Estado compartido de KLIK.
 * @return Result con (latitud, longitud) o el motivo en castellano.
 */
async fn location(state: &Shared) -> Result<(f64, f64), String> {
    #[cfg(target_os = "macos")]
    {
        let (tx, rx) = tokio::sync::oneshot::channel();
        state
            .app
            .run_on_main_thread(move || {
                let _ = tx.send(mac_location::read());
            })
            .map_err(|e| e.to_string())?;
        rx.await.map_err(|_| "No se pudo leer la ubicación".to_string())?
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = state;
        Err("La ubicación solo funciona en macOS".into())
    }
}

/* --------------------------------------------------------------------------
   Utilidades
   -------------------------------------------------------------------------- */

/**
 * @brief  Ejecuta un AppleScript y devuelve su salida.
 *
 * @param[in]  script  Código del script.
 * @return Option<String> con la salida, o None si falla.
 */
fn osascript(script: &str) -> Option<String> {
    let out = Command::new("osascript").args(["-e", script]).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widgets_js_igual_en_ipad_y_editor() {
        // El editor usa una copia de pad/widgets.js: si se cambia uno, hay que copiarlo al otro.
        assert_eq!(include_str!("../../pad/widgets.js"), include_str!("../../ui/widgets.js"));
    }

    #[test]
    fn huella_de_caratula_estable() {
        assert_eq!(art_key("Song", "Artist"), art_key("Song", "Artist"));
        assert_ne!(art_key("Song", "Artist"), art_key("Song", "Other"));
    }
}
