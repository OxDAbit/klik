/*
-------------------------------------------------------------------------------
Name:     src-tauri/src/state.rs
Purpose:  Estado compartido entre la ventana del Mac y el servidor del iPad:
          configuración, perfil activo, token de emparejamiento, puerto y
          avisos de cambios. El perfil público vive en la carpeta de KLIK;
          un perfil personal, en una carpeta elegida por el usuario (por
          ejemplo, dentro de un repositorio privado).
Version:  v0.2.1
Author:   David Alvarez Medina aka 0xDA_bit
Created:  30/11/2026
-------------------------------------------------------------------------------
*/

use crate::config::{self, Config};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use tauri::{AppHandle, Emitter};
use crate::status::Status;
use tokio::sync::{broadcast, watch, Notify};

/// Aviso que el estado envía a cada iPad conectado.
#[derive(Debug, Clone)]
pub enum Notice {
    /// La configuración ha cambiado y hay que volver a pintarla.
    ConfigChanged,
    /// El token ha cambiado: los iPad emparejados deben desconectarse.
    TokenChanged,
    /// Se ha conectado el dispositivo con este identificador; cualquier otro
    /// debe desconectarse, porque solo se admite uno a la vez.
    NewClient(u64),
}

/// Estado global de KLIK.
pub struct AppState {
    pub app: AppHandle,
    pub port: u16,
    /// Identificador de este arranque de KLIK: el iPad lo usa para recargarse
    /// cuando KLIK se reinicia y así tener siempre la última versión de la web.
    pub boot_id: String,
    /// Carpeta de caché de los iconos de aplicaciones.
    pub icons_dir: PathBuf,
    /// Perfil activo: carpeta de config.json e images/.
    profile: RwLock<Profile>,
    /// Carpeta de datos de KLIK (perfil público, token, cachés y ajustes).
    base_dir: PathBuf,
    config: RwLock<Config>,
    token: RwLock<String>,
    /// Identificador del último dispositivo asignado.
    next_client: AtomicU64,
    /// Dispositivo conectado ahora mismo (0 si no hay ninguno).
    active_client: AtomicU64,
    notices: broadcast::Sender<Notice>,
    token_path: PathBuf,
    /// Apps abiertas y reproducción: lo último que se ha leído del Mac.
    pub status: watch::Sender<Status>,
    /// Pide revisar el estado ya, tras pulsar un botón.
    pub status_kick: Notify,
    /// true si KLIK arranca por primera vez (sin perfil personal ni config.json
    /// público): el editor se abre solo con el asistente de la vista Apps.
    pub first_run: AtomicBool,
}

/// Perfil en uso: de dónde se leen y dónde se guardan páginas e imágenes.
#[derive(Debug, Clone)]
struct Profile {
    /// Carpeta del perfil personal, o None para el perfil público.
    dir: Option<PathBuf>,
    config_path: PathBuf,
    images_dir: PathBuf,
}

/// Ajustes locales de KLIK, guardados en settings.json de su carpeta.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Settings {
    /// Carpeta del perfil personal elegido, si lo hay.
    #[serde(default)]
    profile_dir: Option<PathBuf>,
}

/// Estado del perfil para mostrarlo en el menú de la barra de menús.
pub struct ProfileInfo {
    /// Texto para el menú: «Perfil público», «Perfil: <carpeta>» o el aviso
    /// de que no se encuentra la carpeta elegida.
    pub label: String,
}

/**
 * @brief  Calcula las rutas de un perfil.
 *
 * @param[in]  base  Carpeta de datos de KLIK (perfil público).
 * @param[in]  dir   Carpeta del perfil personal, o None.
 * @return Profile con las rutas de config.json e images/.
 */
fn profile_at(base: &Path, dir: Option<PathBuf>) -> Profile {
    let root = dir.clone().unwrap_or_else(|| base.to_path_buf());
    Profile { config_path: root.join("config.json"), images_dir: root.join("images"), dir }
}

/**
 * @brief  Lee y valida el config.json de un perfil personal.
 *
 * @param[in]  path  Ruta del config.json.
 * @return Result con la configuración, o el motivo por el que no vale.
 */
fn load_strict(path: &Path) -> Result<Config, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("No se pudo leer {}: {e}", path.display()))?;
    let config: Config = serde_json::from_str(&text).map_err(|e| format!("config.json no es válido: {e}"))?;
    config.validate()?;
    Ok(config)
}

pub type Shared = Arc<AppState>;

impl AppState {
    /**
     * @brief  Crea el estado leyendo configuración y token de la carpeta de la app.
     *
     * @param[in]  app   Manejador de la app de Tauri.
     * @param[in]  dir   Carpeta de datos de KLIK.
     * @param[in]  port  Puerto en el que escucha el servidor del iPad.
     * @return Shared con el estado listo para compartir.
     */
    pub fn new(app: AppHandle, dir: PathBuf, port: u16) -> Shared {
        let token_path = dir.join("token");
        let icons_dir = dir.join("icons");
        let (notices, _) = broadcast::channel(16);

        // Perfil personal guardado en los ajustes; si no se puede usar, el público.
        let settings: Settings = std::fs::read_to_string(dir.join("settings.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let chosen = settings.profile_dir.filter(|d| d.is_dir());
        let first_run = chosen.is_none() && !profile_at(&dir, None).config_path.exists();
        let (profile, config) = match chosen.clone().map(|d| (profile_at(&dir, Some(d.clone())), d)) {
            Some((p, _)) => match load_strict(&p.config_path) {
                Ok(c) => (p, c),
                Err(e) => {
                    eprintln!("[klik] no se pudo cargar el perfil personal: {e}");
                    let p = profile_at(&dir, None);
                    let c = config::load(&p.config_path);
                    (p, c)
                }
            },
            None => {
                let p = profile_at(&dir, None);
                let c = config::load(&p.config_path);
                (p, c)
            }
        };

        Arc::new(AppState {
            app,
            port,
            boot_id: config::new_token(),
            icons_dir,
            profile: RwLock::new(profile),
            base_dir: dir,
            config: RwLock::new(config),
            token: RwLock::new(config::load_or_create_token(&token_path)),
            next_client: AtomicU64::new(0),
            active_client: AtomicU64::new(0),
            notices,
            token_path,
            status: watch::Sender::new(Status::default()),
            status_kick: Notify::new(),
            first_run: AtomicBool::new(first_run),
        })
    }

    /**
     * @brief  Carpeta de las imágenes propias del perfil activo.
     *
     * @return PathBuf con la carpeta images/ del perfil.
     */
    fn images_dir(&self) -> PathBuf {
        self.profile.read().unwrap().images_dir.clone()
    }

    /**
     * @brief  Describe el perfil activo para el menú de la barra de menús.
     *
     * @return ProfileInfo con el texto para el menú.
     */
    pub fn profile_info(&self) -> ProfileInfo {
        let saved = self.saved_settings().profile_dir;
        let active = self.profile.read().unwrap().dir.clone();
        match active {
            Some(dir) => ProfileInfo {
                label: format!(
                    "Perfil: {}",
                    dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
                ),
            },
            None => ProfileInfo {
                label: if saved.is_some() { "Perfil público (no se encuentra el tuyo)".into() } else { "Perfil público".into() },
            },
        }
    }

    /**
     * @brief  Lee los ajustes locales de KLIK.
     *
     * @return Settings guardados, o los de por defecto.
     */
    fn saved_settings(&self) -> Settings {
        std::fs::read_to_string(self.base_dir.join("settings.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    /**
     * @brief  Cambia de perfil y lo difunde al editor y al iPad.
     *
     * Con una carpeta: si aún no tiene config.json, se crea con la
     * configuración actual y sus imágenes, para empezar desde lo que ya hay.
     * Con None, vuelve al perfil público sin borrar nada.
     *
     * @param[in]  dir  Carpeta del perfil personal, o None para el público.
     * @return Result vacío, o el motivo por el que no se pudo cambiar.
     */
    pub fn set_profile(&self, dir: Option<PathBuf>) -> Result<(), String> {
        let next = profile_at(&self.base_dir, dir.clone());
        let config = match &dir {
            Some(d) => {
                if !d.is_dir() {
                    return Err(format!("No existe la carpeta {}", d.display()));
                }
                if !next.config_path.exists() {
                    let current = self.config();
                    config::save(&next.config_path, &current)?;
                    let from = self.images_dir();
                    std::fs::create_dir_all(&next.images_dir).map_err(|e| e.to_string())?;
                    for file in current.image_files() {
                        let _ = std::fs::copy(from.join(&file), next.images_dir.join(&file));
                    }
                }
                load_strict(&next.config_path)?
            }
            None => config::load(&next.config_path),
        };

        let settings = Settings { profile_dir: dir };
        let text = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
        std::fs::write(self.base_dir.join("settings.json"), text).map_err(|e| e.to_string())?;

        *self.profile.write().unwrap() = next;
        *self.config.write().unwrap() = config;
        let _ = self.notices.send(Notice::ConfigChanged);
        let _ = self.app.emit("klik://config-reloaded", ());
        Ok(())
    }

    /**
     * @brief  Copia de la configuración actual.
     *
     * @return Config vigente.
     */
    pub fn config(&self) -> Config {
        self.config.read().unwrap().clone()
    }

    /**
     * @brief  Valida, guarda y difunde una configuración nueva.
     *
     * @param[in]  new_config  Configuración enviada por el editor.
     * @return Result vacío, o el motivo por el que no se guardó.
     */
    pub fn set_config(&self, new_config: Config) -> Result<(), String> {
        new_config.validate()?;
        let path = self.profile.read().unwrap().config_path.clone();
        config::save(&path, &new_config)?;
        let in_use = new_config.image_files();
        *self.config.write().unwrap() = new_config;
        let _ = self.notices.send(Notice::ConfigChanged);
        self.remove_unused_images(&in_use);
        Ok(())
    }

    /**
     * @brief  Guarda una imagen PNG propia y devuelve su nombre de archivo.
     *
     * @param[in]  png  Bytes de la imagen, ya convertida a PNG por el editor.
     * @return Result con el nombre del archivo, o el motivo del rechazo.
     */
    pub fn save_image(&self, png: &[u8]) -> Result<String, String> {
        const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";
        if !png.starts_with(PNG_MAGIC) {
            return Err("La imagen debe ser PNG".into());
        }
        if png.len() > 2 * 1024 * 1024 {
            return Err("La imagen es demasiado grande (máximo 2 MB)".into());
        }
        let images_dir = self.images_dir();
        std::fs::create_dir_all(&images_dir).map_err(|e| e.to_string())?;
        let file = format!("{}.png", config::new_token());
        std::fs::write(images_dir.join(&file), png).map_err(|e| e.to_string())?;
        Ok(file)
    }

    /**
     * @brief  Lee una imagen propia por su nombre.
     *
     * @param[in]  file  Nombre del archivo (validado con is_image_name).
     * @return Option<Vec<u8>> con el PNG, o None si no existe o el nombre no es válido.
     */
    pub fn read_image(&self, file: &str) -> Option<Vec<u8>> {
        if !config::is_image_name(file) {
            return None;
        }
        std::fs::read(self.images_dir().join(file)).ok()
    }

    /**
     * @brief  Borra las imágenes que ya no usa ningún botón.
     *
     * Solo borra las que generó KLIK; las de nombre legible puestas a mano
     * se respetan. Conserva las de menos de una hora, por si el editor acaba de subir una
     * y aún no ha guardado la configuración que la usa.
     *
     * @param[in]  in_use  Nombres de las imágenes que siguen en uso.
     */
    fn remove_unused_images(&self, in_use: &[String]) {
        let Ok(entries) = std::fs::read_dir(self.images_dir()) else { return };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let recent = entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|age| age.as_secs() < 3600);
            if config::is_generated_image_name(&name) && !recent && !in_use.contains(&name) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }

    /**
     * @brief  Token de emparejamiento actual.
     *
     * @return String con el token.
     */
    pub fn token(&self) -> String {
        self.token.read().unwrap().clone()
    }

    /**
     * @brief  Comprueba un token sin cortar al primer carácter distinto.
     *
     * @param[in]  candidate  Token recibido del iPad.
     * @return bool true si coincide con el token actual.
     */
    pub fn token_matches(&self, candidate: &str) -> bool {
        let token = self.token.read().unwrap();
        let (a, b) = (token.as_bytes(), candidate.as_bytes());
        a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
    }

    /**
     * @brief  Genera un token nuevo y desconecta los iPad emparejados.
     *
     * @return Result vacío, o el error al guardar el token.
     */
    pub fn regenerate_token(&self) -> Result<(), String> {
        let token = config::new_token();
        std::fs::write(&self.token_path, &token).map_err(|e| e.to_string())?;
        *self.token.write().unwrap() = token;
        let _ = self.notices.send(Notice::TokenChanged);
        Ok(())
    }

    /**
     * @brief  Se suscribe a los avisos de cambios.
     *
     * @return broadcast::Receiver<Notice> para escuchar los avisos.
     */
    pub fn subscribe(&self) -> broadcast::Receiver<Notice> {
        self.notices.subscribe()
    }

    /**
     * @brief  Número de iPad conectados ahora mismo (0 o 1).
     *
     * @return usize con el número de conexiones activas.
     */
    pub fn clients(&self) -> usize {
        usize::from(self.active_client.load(Ordering::SeqCst) != 0)
    }

    /**
     * @brief  Registra un dispositivo nuevo y expulsa al anterior.
     *
     * Solo se admite un dispositivo a la vez: el último en conectarse se
     * queda y el resto recibe el aviso para desconectarse.
     *
     * @return u64 con el identificador asignado al dispositivo.
     */
    pub fn claim_client(&self) -> u64 {
        let id = self.next_client.fetch_add(1, Ordering::SeqCst) + 1;
        self.active_client.store(id, Ordering::SeqCst);
        let _ = self.notices.send(Notice::NewClient(id));
        let _ = self.app.emit("klik://clients", self.clients());
        crate::tray::set_status(&self.app, true);
        id
    }

    /**
     * @brief  Indica si un dispositivo sigue siendo el conectado.
     *
     * @param[in]  id  Identificador del dispositivo.
     * @return bool true si es el dispositivo activo.
     */
    pub fn is_active(&self, id: u64) -> bool {
        self.active_client.load(Ordering::SeqCst) == id
    }

    /**
     * @brief  Da de baja un dispositivo al desconectarse.
     *
     * Si ya lo había sustituido otro, no cambia nada.
     *
     * @param[in]  id  Identificador del dispositivo que se va.
     */
    pub fn release_client(&self, id: u64) {
        if self
            .active_client
            .compare_exchange(id, 0, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
        {
            let _ = self.app.emit("klik://clients", self.clients());
            crate::tray::set_status(&self.app, false);
        }
    }
}
