/*
-------------------------------------------------------------------------------
Name:     src-tauri/src/config.rs
Purpose:  Modelo de datos de KLIK (páginas, botones y acciones) y su
          persistencia en disco como JSON dentro de la carpeta de la app.
Version:  v0.2.1
Author:   David Alvarez Medina aka 0xDA_bit
Created:  30/11/2026
-------------------------------------------------------------------------------
*/

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Acción que ejecuta un botón al pulsarlo en el iPad.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    /// Combinación de teclas, p. ej. "cmd+shift+4".
    Shortcut { keys: String },
    /// Escribe un texto tal cual.
    Text { text: String },
    /// Control multimedia: play_pause, next, previous, volume_up, volume_down, mute.
    Media { command: String },
    /// Función de macOS con el atajo que tenga configurado el sistema:
    /// spotlight, screenshot_area, screenshot_area_clipboard, screenshot_full,
    /// screenshot_tool o mission_control.
    System { command: String },
    /// Abre una aplicación por nombre, p. ej. "Safari". Si no está instalada,
    /// prueba las alternativas en orden y, si no hay ninguna, abre la web.
    App {
        name: String,
        /// Otras apps que valen igual, p. ej. "Codex" para "ChatGPT".
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        alternatives: Vec<String>,
        /// Web que se abre si no está ninguna de las apps.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        fallback_url: String,
    },
    /// Abre una URL con el navegador predeterminado.
    Url { url: String },
    /// Ejecuta un comando de shell con /bin/sh -c.
    Script { command: String },
    /// Ejecuta un atajo de la app Atajos por su nombre (p. ej. para HomeKit).
    RunShortcut { name: String },
    /// Cambia de página en el iPad (no se ejecuta en el Mac).
    Page { page_id: String },
    /// Widget que muestra información en lugar de un icono: clock (fecha y
    /// hora), weather (clima), now_playing (ahora suena), system (CPU,
    /// memoria y batería del Mac), timer (temporizador de «minutes» minutos)
    /// o pomodoro (las vueltas de «rounds», cada una con su enfoque y su descanso).
    Widget {
        widget: String,
        #[serde(default, skip_serializing_if = "is_zero")]
        minutes: u32,
        /// Vueltas del pomodoro. Vacío en el resto de widgets; en un pomodoro
        /// antiguo se usan cuatro vueltas de «minutes» minutos de enfoque.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        rounds: Vec<Round>,
    },
}

/// Vuelta del pomodoro: minutos de enfoque y minutos del descanso que le sigue.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Round {
    pub focus: u32,
    pub rest: u32,
}

/**
 * @brief  Vueltas de serie del pomodoro: tres de 25 + 5 y una de 25 + 15.
 *
 * @return Vec<Round> con las cuatro vueltas.
 */
pub fn default_rounds() -> Vec<Round> {
    let round = |focus, rest| Round { focus, rest };
    vec![round(25, 5), round(25, 5), round(25, 5), round(25, 15)]
}

/// Widgets disponibles.
pub const WIDGETS: [&str; 6] = ["clock", "weather", "now_playing", "system", "timer", "pomodoro"];

/**
 * @brief  Indica si un número es cero, para no guardar los valores por defecto.
 *
 * @param[in]  n  Número.
 * @return true si es cero.
 */
fn is_zero(n: &u32) -> bool {
    *n == 0
}

/**
 * @brief  Indica si un tamaño es el normal (una casilla), para no guardarlo.
 *
 * @param[in]  n  Casillas que ocupa el botón en una dirección.
 * @return true si es 1.
 */
fn is_one(n: &u32) -> bool {
    *n == 1
}

/**
 * @brief  Tamaño por defecto de un botón: una casilla.
 *
 * @return 1.
 */
fn one() -> u32 {
    1
}

/// Icono de un botón.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Icon {
    /// Símbolo de Lucide por su nombre (p. ej. "play").
    Symbol { name: String },
    /// Icono real de la aplicación que abre el botón.
    App,
    /// Imagen propia guardada en la carpeta images/ de KLIK.
    Image { file: String },
    /// Logo de 0xDA bit, incluido en la app.
    Brand,
}

impl Default for Icon {
    /**
     * @brief  Icono por defecto de un botón nuevo.
     *
     * @return Icon con el símbolo de estrella.
     */
    fn default() -> Self {
        Icon::Symbol { name: "star".into() }
    }
}

/// Icono tal como puede venir en config.json: el formato actual o un emoji
/// de la primera versión, que se traduce al símbolo equivalente.
#[derive(Deserialize)]
#[serde(untagged)]
enum IconCompat {
    Current(Icon),
    Legacy(String),
}

/**
 * @brief  Traduce un emoji de la primera versión al símbolo más parecido.
 *
 * @param[in]  emoji  Emoji guardado en una configuración antigua.
 * @return String con el nombre del símbolo de Lucide.
 */
fn symbol_for_emoji(emoji: &str) -> String {
    match emoji.trim_end_matches('\u{fe0f}') {
        "⏮" => "skip-back",
        "⏯" => "play",
        "⏭" => "skip-forward",
        "🔉" => "volume-1",
        "🔊" => "volume-2",
        "🔇" => "volume-x",
        "📋" => "copy",
        "📥" => "clipboard-paste",
        "📸" => "scan-line",
        "🔍" => "search",
        "🌐" => "globe",
        "📁" => "folder",
        "↩" => "arrow-left",
        "🎵" => "music",
        "⌨" => "terminal",
        _ => "star",
    }
    .into()
}

/// Botón tal como se lee de disco, antes de normalizar el icono.
#[derive(Deserialize)]
struct RawButton {
    id: String,
    slot: u32,
    label: String,
    #[serde(default)]
    icon: Option<IconCompat>,
    #[serde(default = "default_color")]
    color: String,
    action: Action,
    #[serde(default = "one")]
    w: u32,
    #[serde(default = "one")]
    h: u32,
}

impl From<RawButton> for Button {
    /**
     * @brief  Normaliza un botón leído de disco, migrando los emojis antiguos.
     *
     * Los botones de «Abrir aplicación» con emoji o sin icono pasan a usar
     * el icono real de la app; el resto, el símbolo equivalente al emoji.
     *
     * @param[in]  raw  Botón tal como estaba en config.json.
     * @return Button con el icono en el formato actual.
     */
    fn from(raw: RawButton) -> Self {
        let is_app = matches!(raw.action, Action::App { .. });
        let icon = match raw.icon {
            Some(IconCompat::Current(icon)) => icon,
            Some(IconCompat::Legacy(_)) | None if is_app => Icon::App,
            Some(IconCompat::Legacy(emoji)) => Icon::Symbol { name: symbol_for_emoji(&emoji) },
            None => Icon::default(),
        };
        Button {
            id: raw.id,
            slot: raw.slot,
            label: raw.label,
            icon,
            color: raw.color,
            action: raw.action,
            w: raw.w,
            h: raw.h,
        }
    }
}

/// Botón de la cuadrícula.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(from = "RawButton")]
pub struct Button {
    pub id: String,
    /// Posición en la cuadrícula, de izquierda a derecha y de arriba abajo.
    pub slot: u32,
    pub label: String,
    pub icon: Icon,
    /// Color de la paleta de marca (teal, mint, coral, amber, graphite, blue)
    /// o uno libre en formato `#rrggbb`.
    #[serde(default = "default_color")]
    pub color: String,
    pub action: Action,
    /// Casillas que ocupa a lo ancho (1 si es un botón normal).
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub w: u32,
    /// Casillas que ocupa a lo alto (1 si es un botón normal).
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub h: u32,
}

impl Button {
    /**
     * @brief  Casillas que ocupa el botón en una cuadrícula concreta.
     *
     * El tamaño se recorta para que no se salga por la derecha ni por abajo
     * (p. ej. si se reduce la cuadrícula después de agrandar un botón).
     *
     * @param[in]  columns  Columnas de la cuadrícula.
     * @param[in]  rows     Filas de la cuadrícula.
     * @return Vec<u32> con los números de casilla, empezando por la suya.
     */
    pub fn cells(&self, columns: u32, rows: u32) -> Vec<u32> {
        let (col, row) = (self.slot % columns, self.slot / columns);
        let w = self.w.clamp(1, columns - col);
        let h = self.h.clamp(1, rows.saturating_sub(row).max(1));
        (row..row + h).flat_map(|r| (col..col + w).map(move |c| r * columns + c)).collect()
    }
}

/// Página de botones.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Page {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub buttons: Vec<Button>,
}

/// Configuración completa que se comparte con el iPad.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Config {
    pub version: u32,
    /// Tema de la botonera del iPad: cianotipo, placa, filamento o cuaderno.
    #[serde(default = "default_theme", deserialize_with = "theme_or_default")]
    pub theme: String,
    pub columns: u32,
    pub rows: u32,
    pub pages: Vec<Page>,
}

/**
 * @brief  Comprueba que un color sea de la paleta o un hexadecimal `#rrggbb`.
 *
 * El color llega al iPad como clase CSS o como variable de estilo, así que
 * no se acepta ningún otro texto.
 *
 * @param[in]  color  Color guardado en el botón.
 * @return bool true si el color es válido.
 */
pub fn is_color(color: &str) -> bool {
    const PALETTE: [&str; 6] = ["teal", "mint", "coral", "amber", "graphite", "blue"];
    if PALETTE.contains(&color) {
        return true;
    }
    color.len() == 7
        && color.starts_with('#')
        && color[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/**
 * @brief  Color por defecto de un botón.
 *
 * @return String con el nombre del color de marca principal ("teal").
 */
fn default_color() -> String {
    "teal".into()
}

/// Temas de la botonera del iPad.
pub const THEMES: [&str; 4] = ["cianotipo", "placa", "filamento", "cuaderno"];

/**
 * @brief  Tema por defecto de la botonera.
 *
 * @return String con el tema «filamento».
 */
fn default_theme() -> String {
    "filamento".into()
}

/**
 * @brief  Lee el tema de la configuración y cambia los antiguos por el de serie.
 *
 * Hasta la v0.0.6 el tema era «dark», «light» o «auto»; esas configuraciones
 * pasan a usar el tema por defecto en lugar de dar error al cargar.
 *
 * @param[in]  deserializer  Lector de serde.
 * @return Result con el nombre del tema, o el error de lectura.
 */
fn theme_or_default<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let theme = String::deserialize(deserializer)?;
    Ok(if THEMES.contains(&theme.as_str()) { theme } else { default_theme() })
}

/**
 * @brief  Crea un botón con los datos indicados.
 *
 * @param[in]  id      Identificador único del botón.
 * @param[in]  slot    Posición en la cuadrícula.
 * @param[in]  label   Texto del botón.
 * @param[in]  symbol  Símbolo de Lucide, o "" para usar el icono real de la app.
 * @param[in]  color   Color de la paleta de marca.
 * @param[in]  action  Acción que ejecuta.
 * @return Button ya construido.
 */
fn button(id: &str, slot: u32, label: &str, symbol: &str, color: &str, action: Action) -> Button {
    Button {
        id: id.into(),
        slot,
        label: label.into(),
        icon: if symbol.is_empty() { Icon::App } else { Icon::Symbol { name: symbol.into() } },
        color: color.into(),
        action,
        w: 1,
        h: 1,
    }
}

impl Default for Config {
    /**
     * @brief  Configuración del perfil público, la que trae KLIK de serie.
     *
     * Cuadrícula de 5 × 4 con dos páginas: Home (multimedia, copiar y pegar,
     * volumen, la hora en grande, un pomodoro, VS Code, Claude y ChatGPT) y
     * Apps (Terminal, Safari, Finder y Música).
     * En el iPad se pasa de una a otra deslizando el dedo. Los perfiles
     * personales se cargan aparte, desde una carpeta elegida en el menú de
     * la barra de menús.
     *
     * @return Config del perfil público.
     */
    fn default() -> Self {
        let media = |c: &str| Action::Media { command: c.into() };
        let keys = |k: &str| Action::Shortcut { keys: k.into() };
        let app = |n: &str| Action::App { name: n.into(), alternatives: vec![], fallback_url: String::new() };
        let widget = |w: &str, rounds: Vec<Round>| Action::Widget { widget: w.into(), minutes: 0, rounds };
        Config {
            version: 1,
            theme: default_theme(),
            columns: 5,
            rows: 4,
            pages: vec![
                Page {
                    id: "inicio".into(),
                    name: "Home".into(),
                    buttons: vec![
                        button("b-prev", 0, "Anterior", "skip-back", "graphite", media("previous")),
                        button("b-play", 1, "Play / Pausa", "play", "teal", media("play_pause")),
                        button("b-next", 2, "Siguiente", "skip-forward", "graphite", media("next")),
                        button("b-copy", 4, "Copiar", "copy", "coral", keys("cmd+c")),
                        button("b-volup", 5, "Subir vol.", "volume-2", "mint", media("volume_up")),
                        button("b-mute", 6, "Silencio", "volume-x", "#006d8f", media("mute")),
                        button("b-voldown", 7, "Bajar vol.", "volume-1", "mint", media("volume_down")),
                        button("b-paste", 9, "Pegar", "clipboard-paste", "amber", keys("cmd+v")),
                        Button { w: 2, ..button("w-clock", 10, "Hora", "clock", "teal", widget("clock", vec![])) },
                        button("w-pomodoro", 12, "Pomodoro", "hourglass", "coral", widget("pomodoro", default_rounds())),
                        button("b-vscode", 15, "VS Code", "", "teal", app("Visual Studio Code")),
                        button("b-claude", 16, "Claude", "", "coral", app("Claude")),
                        button(
                            "b-chatgpt",
                            17,
                            "ChatGPT",
                            "",
                            "teal",
                            Action::App {
                                name: "ChatGPT".into(),
                                alternatives: vec!["Codex".into()],
                                fallback_url: "https://chatgpt.com".into(),
                            },
                        ),
                    ],
                },
                Page {
                    id: "apps".into(),
                    name: "Apps".into(),
                    buttons: vec![
                        button("b-term", 0, "Terminal", "", "graphite", app("Terminal")),
                        button("b-safari", 1, "Safari", "", "teal", app("Safari")),
                        button("b-finder", 2, "Finder", "", "mint", app("Finder")),
                        button("b-music", 3, "Música", "", "coral", app("Music")),
                    ],
                },
            ],
        }
    }
}

impl Config {
    /**
     * @brief  Busca un botón por página e identificador.
     *
     * @param[in]  page_id    Identificador de la página.
     * @param[in]  button_id  Identificador del botón.
     * @return Option<&Button> con el botón, o None si no existe.
     */
    pub fn find_button(&self, page_id: &str, button_id: &str) -> Option<&Button> {
        self.pages
            .iter()
            .find(|p| p.id == page_id)?
            .buttons
            .iter()
            .find(|b| b.id == button_id)
    }

    /**
     * @brief  Comprueba que la configuración es coherente antes de guardarla.
     *
     * @return Result vacío si es válida, o un mensaje de error en castellano.
     */
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=8).contains(&self.columns) || !(1..=6).contains(&self.rows) {
            return Err("La cuadrícula debe tener entre 1 y 8 columnas y entre 1 y 6 filas".into());
        }
        if !THEMES.contains(&self.theme.as_str()) {
            return Err("El tema debe ser Cianotipo, Placa, Filamento o Cuaderno".into());
        }
        if self.pages.is_empty() {
            return Err("Tiene que haber al menos una página".into());
        }
        let slots = self.columns * self.rows;
        for page in &self.pages {
            if page.id.trim().is_empty() || page.name.trim().is_empty() {
                return Err("Todas las páginas necesitan identificador y nombre".into());
            }
            let mut taken = std::collections::HashSet::new();
            for b in &page.buttons {
                if b.slot >= slots {
                    return Err(format!("El botón «{}» queda fuera de la cuadrícula", b.label));
                }
                if !(1..=8).contains(&b.w) || !(1..=6).contains(&b.h) {
                    return Err(format!("El tamaño del botón «{}» no es válido", b.label));
                }
                if b.cells(self.columns, self.rows).into_iter().any(|cell| !taken.insert(cell)) {
                    return Err(format!("El botón «{}» se monta sobre otro", b.label));
                }
                if let Action::Widget { widget, minutes, rounds } = &b.action {
                    if !WIDGETS.contains(&widget.as_str()) {
                        return Err(format!("El widget del botón «{}» no existe", b.label));
                    }
                    if widget == "timer" && !(1..=600).contains(minutes) {
                        return Err("El temporizador debe durar entre 1 y 600 minutos".into());
                    }
                    if widget == "pomodoro" {
                        // Un pomodoro antiguo, sin vueltas, solo trae los minutos de enfoque.
                        if rounds.is_empty() && !(1..=120).contains(minutes) {
                            return Err("El enfoque del pomodoro debe durar entre 1 y 120 minutos".into());
                        }
                        if rounds.len() > 8 {
                            return Err("El pomodoro admite hasta 8 vueltas".into());
                        }
                        if rounds.iter().any(|r| !(1..=120).contains(&r.focus) || !(1..=60).contains(&r.rest)) {
                            return Err("Cada vuelta del pomodoro necesita de 1 a 120 minutos de enfoque y de 1 a 60 de descanso".into());
                        }
                    }
                }
                if !is_color(&b.color) {
                    return Err(format!("El color del botón «{}» no es válido", b.label));
                }
                if let Icon::Image { file } = &b.icon
                    && !is_image_name(file) {
                        return Err(format!("La imagen del botón «{}» no es válida", b.label));
                    }
            }
        }
        Ok(())
    }

    /**
     * @brief  Nombres de las imágenes propias que usa algún botón.
     *
     * @return Vec<String> con los nombres de archivo.
     */
    pub fn image_files(&self) -> Vec<String> {
        self.pages
            .iter()
            .flat_map(|p| &p.buttons)
            .filter_map(|b| match &b.icon {
                Icon::Image { file } => Some(file.clone()),
                _ => None,
            })
            .collect()
    }
}

/**
 * @brief  Comprueba que un nombre de imagen es seguro.
 *
 * Acepta los nombres que genera KLIK (32 caracteres hexadecimales) y los
 * nombres legibles puestos a mano, como «proxmox.png»: de 1 a 64 letras
 * ASCII, números, «-» o «_», seguidos de «.png». Sin barras ni puntos, para
 * que nadie pueda pedir otros archivos del disco a través del servidor.
 *
 * @param[in]  file  Nombre del archivo.
 * @return bool true si el nombre es válido.
 */
pub fn is_image_name(file: &str) -> bool {
    file.strip_suffix(".png").is_some_and(|stem| {
        (1..=64).contains(&stem.len())
            && stem.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    })
}

/**
 * @brief  Comprueba que un nombre de imagen es de los que genera KLIK.
 *
 * Son la huella del contenido (32 caracteres hexadecimales) más «.png»: su
 * contenido no cambia nunca y KLIK puede borrarlas cuando ya no se usan.
 *
 * @param[in]  file  Nombre del archivo.
 * @return bool true si el nombre lo generó KLIK.
 */
pub fn is_generated_image_name(file: &str) -> bool {
    file.strip_suffix(".png")
        .is_some_and(|stem| stem.len() == 32 && stem.chars().all(|c| c.is_ascii_hexdigit()))
}

/**
 * @brief  Carga la configuración desde disco o crea la de por defecto.
 *
 * @param[in]  path  Ruta del archivo config.json.
 * @return Config leída, o la configuración por defecto si no existe o es inválida.
 */
pub fn load(path: &Path) -> Config {
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str::<Config>(&text)
            .ok()
            .filter(|c| c.validate().is_ok())
            .unwrap_or_else(|| {
                eprintln!("[klik] config.json no es válido; se usa la configuración por defecto");
                Config::default()
            }),
        Err(_) => {
            let config = Config::default();
            let _ = save(path, &config);
            config
        }
    }
}

/**
 * @brief  Guarda la configuración en disco de forma atómica.
 *
 * @param[in]  path    Ruta del archivo config.json.
 * @param[in]  config  Configuración que se guarda.
 * @return Result vacío, o el error de E/S como texto.
 */
pub fn save(path: &Path, config: &Config) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp: PathBuf = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(config).map_err(|e| e.to_string())?;
    fs::write(&tmp, text).map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/**
 * @brief  Lee el token de emparejamiento o genera uno nuevo.
 *
 * @param[in]  path  Ruta del archivo token.
 * @return String con el token hexadecimal de 32 caracteres.
 */
pub fn load_or_create_token(path: &Path) -> String {
    if let Ok(t) = fs::read_to_string(path) {
        let t = t.trim().to_string();
        if t.len() >= 16 {
            return t;
        }
    }
    let token = new_token();
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(path, &token);
    token
}

/**
 * @brief  Genera un token aleatorio leyendo /dev/urandom.
 *
 * @return String hexadecimal de 32 caracteres (128 bits).
 */
pub fn new_token() -> String {
    let mut bytes = [0u8; 16];
    fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .expect("no se pudo leer /dev/urandom");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migra_emojis_antiguos() {
        let json = r#"{"version":1,"columns":5,"rows":3,"pages":[{"id":"p","name":"P","buttons":[
            {"id":"a","slot":0,"label":"Play","icon":"⏯","color":"teal","action":{"type":"media","command":"play_pause"}},
            {"id":"b","slot":1,"label":"Safari","icon":"🧭","color":"teal","action":{"type":"app","name":"Safari"}},
            {"id":"c","slot":2,"label":"Raro","icon":"🦄","color":"teal","action":{"type":"url","url":"x"}},
            {"id":"d","slot":3,"label":"Img","icon":{"kind":"image","file":"0123456789abcdef0123456789abcdef.png"},"action":{"type":"url","url":"x"}}
        ]}]}"#;
        let c: Config = serde_json::from_str(json).unwrap();
        let icons: Vec<&Icon> = c.pages[0].buttons.iter().map(|b| &b.icon).collect();
        assert_eq!(icons[0], &Icon::Symbol { name: "play".into() });
        assert_eq!(icons[1], &Icon::App);
        assert_eq!(icons[2], &Icon::Symbol { name: "star".into() });
        assert!(c.validate().is_ok());
        assert_eq!(c.image_files().len(), 1);
    }

    #[test]
    fn nombres_de_imagen() {
        assert!(is_image_name("0123456789abcdef0123456789abcdef.png"));
        assert!(!is_image_name("../config.json"));
        assert!(!is_image_name("0123456789abcdef0123456789abcdef.jpg"));
        assert!(is_image_name("proxmox.png"));
        assert!(is_image_name("mi_icono-2.png"));
        assert!(!is_image_name(".png"));
        assert!(!is_image_name("a/b.png"));
        assert!(!is_image_name("a.b.png"));
        assert!(!is_image_name(&format!("{}.png", "a".repeat(65))));
        assert!(is_generated_image_name("0123456789abcdef0123456789abcdef.png"));
        assert!(!is_generated_image_name("proxmox.png"));
    }

    #[test]
    fn temas_antiguos_pasan_a_filamento() {
        let json = r#"{"version":2,"theme":"light","columns":5,"rows":4,"pages":[{"id":"home","name":"Home","buttons":[]}]}"#;
        let config: Config = serde_json::from_str(json).unwrap();
        assert_eq!(config.theme, "filamento");
        let json = json.replace("\"light\"", "\"placa\"");
        let config: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(config.theme, "placa");
    }

    #[test]
    fn botones_de_varios_tamanos() {
        let json = r#"{"version":2,"columns":5,"rows":4,"pages":[{"id":"p","name":"P","buttons":[
            {"id":"a","slot":3,"label":"Hora","icon":{"kind":"symbol","name":"clock"},"color":"teal","action":{"type":"widget","widget":"clock"},"w":2,"h":2},
            {"id":"b","slot":0,"label":"Play","icon":{"kind":"symbol","name":"play"},"color":"teal","action":{"type":"media","command":"play_pause"}}
        ]}]}"#;
        let mut config: Config = serde_json::from_str(json).unwrap();
        assert!(config.validate().is_ok());
        assert_eq!(config.pages[0].buttons[0].cells(5, 4), vec![3, 4, 8, 9]);
        // Un botón de 1×1 no guarda su tamaño: los archivos antiguos no cambian.
        let saved = serde_json::to_string(&config.pages[0].buttons[1]).unwrap();
        assert!(!saved.contains("\"w\"") && !saved.contains("\"h\""));
        // Si la cuadrícula encoge, el tamaño se recorta en lugar de salirse.
        assert_eq!(config.pages[0].buttons[0].cells(4, 4), vec![3, 7]);
        // Montarse sobre otro botón no se admite.
        config.pages[0].buttons[1].slot = 9;
        assert!(config.validate().unwrap_err().contains("se monta sobre otro"));
        config.pages[0].buttons[1].slot = 2;
        config.pages[0].buttons[1].w = 9;
        assert!(config.validate().is_err());
    }

    #[test]
    fn widgets_validos() {
        let widget = |w: &str, minutes: u32| Action::Widget { widget: w.into(), minutes, rounds: vec![] };
        let mut config = Config::default();
        config.pages[0].buttons = vec![button("t", 0, "T", "timer", "teal", widget("timer", 25))];
        assert!(config.validate().is_ok());
        config.pages[0].buttons[0].action = widget("timer", 0);
        assert!(config.validate().is_err());
        config.pages[0].buttons[0].action = widget("radar", 0);
        assert!(config.validate().is_err());
        // Un pomodoro antiguo, sin vueltas, necesita minutos de enfoque, hasta 2 horas.
        config.pages[0].buttons[0].action = widget("pomodoro", 25);
        assert!(config.validate().is_ok());
        config.pages[0].buttons[0].action = widget("pomodoro", 121);
        assert!(config.validate().is_err());
        // Con vueltas: de 1 a 8, cada una con su enfoque y su descanso.
        let pomodoro = |rounds: Vec<Round>| Action::Widget { widget: "pomodoro".into(), minutes: 0, rounds };
        config.pages[0].buttons[0].action = pomodoro(vec![Round { focus: 50, rest: 10 }]);
        assert!(config.validate().is_ok());
        config.pages[0].buttons[0].action = pomodoro(vec![Round { focus: 50, rest: 0 }]);
        assert!(config.validate().is_err());
        config.pages[0].buttons[0].action = pomodoro(vec![Round { focus: 25, rest: 5 }; 9]);
        assert!(config.validate().is_err());
        let json = serde_json::to_string(&pomodoro(vec![Round { focus: 50, rest: 10 }])).unwrap();
        assert_eq!(json, r#"{"type":"widget","widget":"pomodoro","rounds":[{"focus":50,"rest":10}]}"#);
        // Sin minutos, el JSON del widget queda limpio.
        let json = serde_json::to_string(&widget("clock", 0)).unwrap();
        assert_eq!(json, r#"{"type":"widget","widget":"clock"}"#);
    }

    #[test]
    fn botonera_de_serie_con_hora_y_pomodoro() {
        // La hora ocupa dos casillas de la fila central y el pomodoro va a su derecha.
        let config = Config::default();
        assert!(config.validate().is_ok());
        let clock = config.find_button("inicio", "w-clock").unwrap();
        assert_eq!(clock.cells(config.columns, config.rows), vec![10, 11]);
        let pomodoro = config.find_button("inicio", "w-pomodoro").unwrap();
        assert_eq!(pomodoro.slot, 12);
        assert_eq!(pomodoro.action, Action::Widget { widget: "pomodoro".into(), minutes: 0, rounds: default_rounds() });
    }

    #[test]
    fn apps_con_alternativas() {
        // Las acciones antiguas, sin alternativas ni web, siguen leyéndose y se guardan igual.
        let old = r#"{"type":"app","name":"Safari"}"#;
        let action: Action = serde_json::from_str(old).unwrap();
        assert_eq!(serde_json::to_string(&action).unwrap(), old);
        // El perfil público trae ChatGPT al lado de Claude, con Codex y la web de respaldo.
        let config = Config::default();
        let chatgpt = config.find_button("inicio", "b-chatgpt").unwrap();
        assert_eq!(chatgpt.slot, 17);
        match &chatgpt.action {
            Action::App { name, alternatives, fallback_url } => {
                assert_eq!(name, "ChatGPT");
                assert_eq!(alternatives, &vec!["Codex".to_string()]);
                assert_eq!(fallback_url, "https://chatgpt.com");
            }
            other => panic!("acción inesperada: {other:?}"),
        }
        assert!(config.validate().is_ok());
    }

    #[test]
    fn colores() {
        assert!(is_color("teal"));
        assert!(is_color("blue"));
        assert!(is_color("#1c3F6e"));
        assert!(!is_color("#1c3f6"));
        assert!(!is_color("#1c3f6g"));
        assert!(!is_color("red"));
        assert!(!is_color("teal\" onclick=\"x"));
    }

    #[test]
    fn config_por_defecto_valida() {
        assert!(Config::default().validate().is_ok());
    }
}
