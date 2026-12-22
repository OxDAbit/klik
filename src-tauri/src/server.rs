/*
-------------------------------------------------------------------------------
Name:     src-tauri/src/server.rs
Purpose:  Servidor HTTP y WebSocket de la red local. Sirve la web del iPad
          (incrustada en el binario) y recibe las pulsaciones de los botones.
          El iPad solo envía identificadores: la acción se busca siempre en
          la configuración del Mac y nunca se acepta desde la red.
Version:  v0.2.1
Author:   David Alvarez Medina aka 0xDA_bit
Created:  30/11/2026
-------------------------------------------------------------------------------
*/

use crate::actions;
use crate::appicons;
use crate::state::{Notice, Shared};
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use futures_util::{SinkExt, StreamExt};
use rust_embed::RustEmbed;
use serde::Deserialize;
use serde_json::json;
use tokio::sync::mpsc;

/// Archivos de la web del iPad, incrustados al compilar.
#[derive(RustEmbed)]
#[folder = "../pad/"]
struct PadFiles;

/// Primer puerto que se intenta abrir; si está ocupado se prueban los siguientes.
pub const BASE_PORT: u16 = 47800;

/// Parámetros de la conexión WebSocket.
#[derive(Deserialize)]
struct WsQuery {
    #[serde(default)]
    t: String,
}

/// Parámetros de la petición de icono de aplicación.
#[derive(Deserialize)]
struct IconQuery {
    #[serde(default)]
    t: String,
    #[serde(default)]
    name: String,
    /// Alternativas a la app, separadas por «|» (p. ej. Codex para ChatGPT).
    #[serde(default)]
    alt: String,
}

/// Parámetros de la petición de imagen propia.
#[derive(Deserialize)]
struct ImageQuery {
    #[serde(default)]
    t: String,
    #[serde(default)]
    file: String,
}

/// Mensaje que envía el iPad.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Incoming {
    Press { page: String, button: String },
    Ping,
}

/**
 * @brief  Abre el puerto del servidor, probando hasta diez puertos seguidos.
 *
 * @return Result con el listener y su puerto, o el error del último intento.
 */
pub fn bind() -> std::io::Result<(std::net::TcpListener, u16)> {
    let mut last_err = None;
    for port in BASE_PORT..BASE_PORT + 10 {
        match std::net::TcpListener::bind(("0.0.0.0", port)) {
            Ok(listener) => {
                listener.set_nonblocking(true)?;
                return Ok((listener, port));
            }
            Err(e) => last_err = Some(e),
        }
    }
    Err(last_err.unwrap())
}

/**
 * @brief  Arranca el servidor sobre un listener ya abierto.
 *
 * @param[in]  listener  Socket TCP abierto por bind().
 * @param[in]  state     Estado compartido de KLIK.
 */
pub async fn serve(listener: std::net::TcpListener, state: Shared) {
    let listener = match tokio::net::TcpListener::from_std(listener) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("[klik] no se pudo preparar el servidor: {e}");
            return;
        }
    };
    let router = Router::new()
        .route("/", get(index))
        .route("/ws", get(ws_upgrade))
        .route("/manifest.webmanifest", get(manifest))
        .route("/appicon", get(app_icon))
        .route("/image", get(image))
        .route("/nowart", get(now_art))
        .route("/{*path}", get(static_file))
        .with_state(state);
    if let Err(e) = axum::serve(listener, router).await {
        eprintln!("[klik] el servidor se ha detenido: {e}");
    }
}

/**
 * @brief  Devuelve la página principal de la web del iPad.
 *
 * @return Response con index.html.
 */
async fn index() -> Response {
    embedded("index.html")
}

/**
 * @brief  Devuelve un archivo estático de la web del iPad.
 *
 * @param[in]  path  Ruta pedida por el navegador.
 * @return Response con el archivo o un 404.
 */
async fn static_file(Path(path): Path<String>) -> Response {
    embedded(&path)
}

/**
 * @brief  Busca un archivo incrustado y lo envía con su tipo MIME.
 *
 * @param[in]  path  Ruta relativa dentro de pad/.
 * @return Response con el contenido o un 404.
 */
fn embedded(path: &str) -> Response {
    match PadFiles::get(path) {
        Some(file) => {
            let mime = mime_guess::from_path(path).first_or_octet_stream();
            (
                [
                    (header::CONTENT_TYPE, mime.as_ref().to_string()),
                    (header::CACHE_CONTROL, "no-cache".to_string()),
                ],
                file.data.into_owned(),
            )
                .into_response()
        }
        None => (StatusCode::NOT_FOUND, "No encontrado").into_response(),
    }
}

/**
 * @brief  Devuelve el manifiesto de la web con el token en start_url.
 *
 * Así la app que se añade a la pantalla de inicio del iPad arranca ya
 * emparejada, porque iOS no le pasa el almacenamiento de Safari. Si el
 * token no es válido, start_url queda sin él.
 *
 * @param[in]  query  Parámetros con el token.
 * @param[in]  state  Estado compartido de KLIK.
 * @return Response con el manifiesto en JSON.
 */
async fn manifest(Query(query): Query<WsQuery>, State(state): State<Shared>) -> Response {
    let start_url = if state.token_matches(&query.t) {
        format!("/?t={}", query.t)
    } else {
        "/".to_string()
    };
    let mut doc: serde_json::Value = PadFiles::get("manifest.webmanifest")
        .and_then(|f| serde_json::from_slice(&f.data).ok())
        .unwrap_or_else(|| json!({ "name": "KLIK" }));
    doc["start_url"] = json!(start_url);
    (
        [
            (header::CONTENT_TYPE, "application/manifest+json"),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        doc.to_string(),
    )
        .into_response()
}

/**
 * @brief  Devuelve el icono real de una aplicación como PNG.
 *
 * @param[in]  query  Token y nombre de la aplicación.
 * @param[in]  state  Estado compartido de KLIK.
 * El iPad guarda el icono y, en cada visita, solo pregunta si ha cambiado
 * (ETag): si no, recibe un 304 vacío en lugar de volver a descargarlo.
 *
 * @param[in]  query    Token y nombre de la aplicación.
 * @param[in]  headers  Cabeceras de la petición (If-None-Match).
 * @param[in]  state    Estado compartido de KLIK.
 * @return Response con el PNG, un 304 si no ha cambiado, un 401 sin token válido o un 404.
 */
async fn app_icon(
    Query(query): Query<IconQuery>,
    headers: HeaderMap,
    State(state): State<Shared>,
) -> Response {
    if !state.token_matches(&query.t) {
        return (StatusCode::UNAUTHORIZED, "Token incorrecto").into_response();
    }
    let names: Vec<String> = std::iter::once(query.name.as_str())
        .chain(query.alt.split('|'))
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
        .take(6)
        .collect();
    let Some(png) = appicons::png_first(&state.app, &state.icons_dir, &names).await else {
        return (StatusCode::NOT_FOUND, "No encontrado").into_response();
    };
    let etag = etag_of(&png);
    let cache = [
        (header::ETAG, etag.clone()),
        // Se guarda en el iPad, pero se revalida para ver los cambios de icono.
        (header::CACHE_CONTROL, "no-cache".to_string()),
    ];
    let unchanged = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.split(',').any(|tag| tag.trim() == etag));
    if unchanged {
        return (StatusCode::NOT_MODIFIED, cache).into_response();
    }
    (cache, [(header::CONTENT_TYPE, "image/png")], png).into_response()
}

/**
 * @brief  Sirve la carátula de la canción que suena en Música.
 *
 * El iPad la pide con la huella de la canción («k»), así que cada canción
 * tiene su propia URL y se puede guardar en caché.
 *
 * @param[in]  query  Token de emparejamiento.
 * @param[in]  state  Estado compartido de KLIK.
 * @return Response con la imagen, o 404 si no hay carátula.
 */
async fn now_art(Query(query): Query<IconQuery>, State(state): State<Shared>) -> Response {
    if !state.token_matches(&query.t) {
        return (StatusCode::UNAUTHORIZED, "Token incorrecto").into_response();
    }
    let path = crate::widgets::art_path(&state.icons_dir.with_file_name("now-playing"));
    let Ok(bytes) = tokio::fs::read(&path).await else {
        return (StatusCode::NOT_FOUND, "No encontrado").into_response();
    };
    let kind = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) { "image/png" } else { "image/jpeg" };
    ([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, "max-age=3600")], bytes).into_response()
}

/**
 * @brief  Calcula la huella (ETag) de un contenido.
 *
 * @param[in]  bytes  Contenido del que se calcula la huella.
 * @return String con la huella entre comillas, como exige la cabecera ETag.
 */
fn etag_of(bytes: &[u8]) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut hasher);
    format!("\"{:016x}\"", hasher.finish())
}

/**
 * @brief  Devuelve una imagen propia de un botón.
 *
 * @param[in]  query    Token y nombre del archivo.
 * @param[in]  headers  Cabeceras de la petición, para el ETag.
 * @param[in]  state  Estado compartido de KLIK.
 * @return Response con el PNG, un 401 sin token válido o un 404.
 */
async fn image(
    Query(query): Query<ImageQuery>,
    headers: HeaderMap,
    State(state): State<Shared>,
) -> Response {
    if !state.token_matches(&query.t) {
        return (StatusCode::UNAUTHORIZED, "Token incorrecto").into_response();
    }
    let Some(png) = state.read_image(&query.file) else {
        return (StatusCode::NOT_FOUND, "No encontrado").into_response();
    };
    // Las de KLIK llevan la huella en el nombre y no cambian nunca.
    if crate::config::is_generated_image_name(&query.file) {
        let cache = [
            (header::CONTENT_TYPE, "image/png"),
            (header::CACHE_CONTROL, "max-age=31536000, immutable"),
        ];
        return (cache, png).into_response();
    }
    // Las de nombre legible pueden cambiar de contenido: se revalidan.
    let etag = etag_of(&png);
    let cache = [
        (header::ETAG, etag.clone()),
        (header::CACHE_CONTROL, "no-cache".to_string()),
    ];
    let unchanged = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.split(',').any(|tag| tag.trim() == etag));
    if unchanged {
        return (StatusCode::NOT_MODIFIED, cache).into_response();
    }
    (cache, [(header::CONTENT_TYPE, "image/png")], png).into_response()
}

/**
 * @brief  Acepta la conexión WebSocket si el token es correcto.
 *
 * @param[in]  ws     Petición de actualización a WebSocket.
 * @param[in]  query  Parámetros con el token.
 * @param[in]  state  Estado compartido de KLIK.
 * @return Response que abre el WebSocket o un 401.
 */
async fn ws_upgrade(
    ws: WebSocketUpgrade,
    Query(query): Query<WsQuery>,
    State(state): State<Shared>,
) -> Response {
    if !state.token_matches(&query.t) {
        return (StatusCode::UNAUTHORIZED, "Token incorrecto").into_response();
    }
    ws.on_upgrade(move |socket| client(socket, state))
}

/**
 * @brief  Atiende a un iPad conectado hasta que se desconecta.
 *
 * Le envía la configuración al entrar y cada vez que cambia, ejecuta las
 * pulsaciones que recibe y le devuelve el resultado de cada una. Solo hay
 * un dispositivo a la vez: al conectarse otro, este recibe «bye» y se cierra.
 *
 * @param[in]  socket  Conexión WebSocket con el iPad.
 * @param[in]  state   Estado compartido de KLIK.
 */
async fn client(socket: WebSocket, state: Shared) {
    let (mut sink, mut stream) = socket.split();
    let mut notices = state.subscribe();
    let me = state.claim_client();
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<String>();

    let config_msg = |state: &Shared| {
        json!({ "type": "config", "config": state.config(), "boot": state.boot_id }).to_string()
    };
    let _ = out_tx.send(config_msg(&state));
    let mut status = state.status.subscribe();
    let status_msg = |status: &crate::status::Status| json!({ "type": "status", "status": status }).to_string();
    let _ = out_tx.send(status_msg(&status.borrow_and_update()));

    loop {
        tokio::select! {
            Some(text) = out_rx.recv() => {
                if sink.send(Message::Text(text.into())).await.is_err() { break; }
            }
            Ok(()) = status.changed() => {
                let _ = out_tx.send(status_msg(&status.borrow_and_update()));
            }
            notice = notices.recv() => match notice {
                Ok(Notice::ConfigChanged) => { let _ = out_tx.send(config_msg(&state)); }
                Ok(Notice::TokenChanged) => {
                    let bye = json!({ "type": "bye", "reason": "token" }).to_string();
                    let _ = sink.send(Message::Text(bye.into())).await;
                    break;
                }
                Ok(Notice::NewClient(id)) if id != me => {
                    let bye = json!({ "type": "bye", "reason": "replaced" }).to_string();
                    let _ = sink.send(Message::Text(bye.into())).await;
                    break;
                }
                Ok(Notice::NewClient(_)) => {}
                // Si se han perdido avisos, se comprueba a mano si sigue siendo el activo.
                Err(_) if !state.is_active(me) => break,
                Err(_) => { let _ = out_tx.send(config_msg(&state)); }
            },
            msg = stream.next() => match msg {
                Some(Ok(Message::Text(text))) => handle(&state, &text, &out_tx),
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                Some(Ok(_)) => {}
            },
        }
    }
    let _ = sink.close().await;
    state.release_client(me);
}

/**
 * @brief  Procesa un mensaje del iPad.
 *
 * @param[in]  state   Estado compartido de KLIK.
 * @param[in]  text    Mensaje JSON recibido.
 * @param[in]  out_tx  Canal para responder al iPad.
 */
fn handle(state: &Shared, text: &str, out_tx: &mpsc::UnboundedSender<String>) {
    match serde_json::from_str::<Incoming>(text) {
        Ok(Incoming::Ping) => {
            let _ = out_tx.send(json!({ "type": "pong" }).to_string());
        }
        Ok(Incoming::Press { page, button }) => {
            let state = state.clone();
            let out_tx = out_tx.clone();
            tokio::spawn(async move {
                let result = match state.config().find_button(&page, &button) {
                    Some(b) => actions::run(&state.app, &b.action).await,
                    None => Err("Ese botón ya no existe".into()),
                };
                if let Err(e) = &result {
                    eprintln!("[klik] fallo en {page}/{button}: {e}");
                }
                // La pulsación puede abrir una app o pausar la música: se revisa ya.
                state.status_kick.notify_one();
                let _ = out_tx.send(
                    json!({
                        "type": "result",
                        "button": button,
                        "ok": result.is_ok(),
                        "error": result.err(),
                    })
                    .to_string(),
                );
            });
        }
        Err(_) => {}
    }
}
