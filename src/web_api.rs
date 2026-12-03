use crate::crypto::{hash_password, sha256_hex, validate_png_texture, verify_password};
use crate::db::DbUser;
use crate::AppState;
use axum::{
    extract::{Multipart, Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode, Uri},
    response::IntoResponse,
    routing::{delete, get, post},
    Json, Router,
};
use rust_embed::Embed;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Arc;

#[derive(Embed)]
#[folder = "web/dist"]
struct WebAssets;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/web/info", get(server_info))
        .route("/api/web/register", post(register))
        .route("/api/web/login", post(login))
        .route("/api/web/me", get(me))
        .route("/api/web/upload/{kind}", post(upload_texture))
        .route("/api/web/cape", delete(remove_cape))
        .route("/api/web/model", post(change_model))
        .route("/api/web/gallery", get(gallery))
        .route("/api/web/adopt", post(adopt_skin))
        .route("/textures/{filename}", get(serve_texture))
        .fallback(serve_spa)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WebProfile {
    uuid: String,
    username: String,
    skin_url: Option<String>,
    skin_model: String,
    cape_url: Option<String>,
}

fn to_web_profile(user: &DbUser) -> WebProfile {
    WebProfile {
        uuid: user.uuid.clone(),
        username: user.username.clone(),
        skin_url: user.skin_hash.as_ref().map(|h| format!("/textures/{h}.png")),
        skin_model: user.skin_model.clone(),
        cape_url: user.cape_hash.as_ref().map(|h| format!("/textures/{h}.png")),
    }
}

fn err_json(status: StatusCode, msg: &str) -> (StatusCode, Json<serde_json::Value>) {
    (status, Json(json!({ "error": msg })))
}

fn bearer_user(state: &AppState, headers: &HeaderMap) -> Option<DbUser> {
    let auth = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let token = auth.strip_prefix("Bearer ")?.trim();
    state.db.find_user_by_token(token).map(|(u, _)| u)
}

async fn server_info(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let (total_users, total_textures) = state.db.counts();
    let base = state.public_url.trim_end_matches('/');
    Json(json!({
        "serverName": state.server_name,
        "yggdrasilUrl": format!("{base}/api/yggdrasil"),
        "totalUsers": total_users,
        "totalTextures": total_textures
    }))
}

#[derive(Deserialize)]
struct AuthInput {
    username: String,
    password: String,
}

async fn register(
    State(state): State<Arc<AppState>>,
    Json(input): Json<AuthInput>,
) -> impl IntoResponse {
    let uname = input.username.trim();
    if uname.len() < 3 || uname.len() > 16 || !uname.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return err_json(
            StatusCode::BAD_REQUEST,
            "El nombre debe tener entre 3 y 16 caracteres (letras, números o _).",
        )
        .into_response();
    }
    if input.password.len() < 6 {
        return err_json(
            StatusCode::BAD_REQUEST,
            "La contraseña debe tener al menos 6 caracteres.",
        )
        .into_response();
    }
    let hash = match hash_password(&input.password) {
        Ok(h) => h,
        Err(e) => return err_json(StatusCode::INTERNAL_SERVER_ERROR, &e).into_response(),
    };
    let user = match state.db.create_user(uname, &hash) {
        Ok(u) => u,
        Err(e) => return err_json(StatusCode::CONFLICT, &e).into_response(),
    };
    let (token, _) = state.db.create_token(&user.uuid, None);
    (
        StatusCode::CREATED,
        Json(json!({ "token": token, "user": to_web_profile(&user) })),
    )
        .into_response()
}

async fn login(
    State(state): State<Arc<AppState>>,
    Json(input): Json<AuthInput>,
) -> impl IntoResponse {
    let Some(user) = state.db.find_user_by_username(input.username.trim()) else {
        return err_json(StatusCode::UNAUTHORIZED, "Usuario o contraseña incorrectos.").into_response();
    };
    if !verify_password(&input.password, &user.password_hash) {
        return err_json(StatusCode::UNAUTHORIZED, "Usuario o contraseña incorrectos.").into_response();
    }
    let (token, _) = state.db.create_token(&user.uuid, None);
    (
        StatusCode::OK,
        Json(json!({ "token": token, "user": to_web_profile(&user) })),
    )
        .into_response()
}

async fn me(State(state): State<Arc<AppState>>, headers: HeaderMap) -> impl IntoResponse {
    match bearer_user(&state, &headers) {
        Some(user) => (StatusCode::OK, Json(to_web_profile(&user))).into_response(),
        None => err_json(StatusCode::UNAUTHORIZED, "Sesión no válida.").into_response(),
    }
}

async fn upload_texture(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(kind): Path<String>,
    mut multipart: Multipart,
) -> impl IntoResponse {
    let Some(user) = bearer_user(&state, &headers) else {
        return err_json(StatusCode::UNAUTHORIZED, "Inicia sesión para subir texturas.").into_response();
    };
    if kind != "skin" && kind != "cape" {
        return err_json(StatusCode::BAD_REQUEST, "Tipo de textura inválido.").into_response();
    }

    let mut file_bytes: Option<Vec<u8>> = None;
    let mut model = user.skin_model.clone();

    while let Ok(Some(field)) = multipart.next_field().await {
        match field.name() {
            Some("file") => {
                if let Ok(bytes) = field.bytes().await {
                    file_bytes = Some(bytes.to_vec());
                }
            }
            Some("model") => {
                if let Ok(txt) = field.text().await {
                    if txt == "slim" || txt == "classic" {
                        model = txt;
                    }
                }
            }
            _ => {}
        }
    }

    let Some(bytes) = file_bytes else {
        return err_json(StatusCode::BAD_REQUEST, "No se recibió ningún archivo PNG.").into_response();
    };

    if let Err(e) = validate_png_texture(&bytes, &kind) {
        return err_json(StatusCode::BAD_REQUEST, &e).into_response();
    }

    let hash = sha256_hex(&bytes);
    let tex_path = state.textures_dir.join(format!("{hash}.png"));
    if !tex_path.exists() {
        if let Err(e) = std::fs::write(&tex_path, &bytes) {
            return err_json(
                StatusCode::INTERNAL_SERVER_ERROR,
                &format!("No se pudo guardar la textura: {e}"),
            )
            .into_response();
        }
    }

    if kind == "skin" {
        state.db.set_user_skin(&user.uuid, &hash, &model, &user.username);
    } else {
        state.db.set_user_cape(&user.uuid, Some(&hash));
    }

    let updated = state.db.find_user_by_uuid(&user.uuid).unwrap_or(user);
    (StatusCode::OK, Json(to_web_profile(&updated))).into_response()
}

async fn remove_cape(State(state): State<Arc<AppState>>, headers: HeaderMap) -> impl IntoResponse {
    let Some(user) = bearer_user(&state, &headers) else {
        return err_json(StatusCode::UNAUTHORIZED, "Sesión no válida.").into_response();
    };
    state.db.set_user_cape(&user.uuid, None);
    let updated = state.db.find_user_by_uuid(&user.uuid).unwrap_or(user);
    (StatusCode::OK, Json(to_web_profile(&updated))).into_response()
}

#[derive(Deserialize)]
struct ModelInput {
    model: String,
}

async fn change_model(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(input): Json<ModelInput>,
) -> impl IntoResponse {
    let Some(user) = bearer_user(&state, &headers) else {
        return err_json(StatusCode::UNAUTHORIZED, "Sesión no válida.").into_response();
    };
    let m = if input.model == "slim" { "slim" } else { "classic" };
    state.db.set_user_model(&user.uuid, m);
    let updated = state.db.find_user_by_uuid(&user.uuid).unwrap_or(user);
    (StatusCode::OK, Json(to_web_profile(&updated))).into_response()
}

async fn gallery(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let items: Vec<serde_json::Value> = state
        .db
        .list_gallery()
        .into_iter()
        .map(|g| {
            json!({
                "hash": g.hash,
                "ownerUsername": g.owner_username,
                "model": g.model,
                "url": format!("/textures/{}.png", g.hash),
                "createdAt": g.created_at
            })
        })
        .collect();
    Json(items)
}

#[derive(Deserialize)]
struct AdoptInput {
    hash: String,
    model: String,
}

async fn adopt_skin(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(input): Json<AdoptInput>,
) -> impl IntoResponse {
    let Some(user) = bearer_user(&state, &headers) else {
        return err_json(StatusCode::UNAUTHORIZED, "Sesión no válida.").into_response();
    };
    let clean_hash = input.hash.trim();
    if !clean_hash.chars().all(|c| c.is_ascii_hexdigit()) || clean_hash.len() != 64 {
        return err_json(StatusCode::BAD_REQUEST, "Hash de textura inválido.").into_response();
    }
    if !state.textures_dir.join(format!("{clean_hash}.png")).exists() {
        return err_json(StatusCode::NOT_FOUND, "La textura no existe.").into_response();
    }
    let m = if input.model == "slim" { "slim" } else { "classic" };
    state.db.set_user_skin(&user.uuid, clean_hash, m, &user.username);
    let updated = state.db.find_user_by_uuid(&user.uuid).unwrap_or(user);
    (StatusCode::OK, Json(to_web_profile(&updated))).into_response()
}

async fn serve_texture(
    State(state): State<Arc<AppState>>,
    Path(filename): Path<String>,
) -> impl IntoResponse {
    let Some(stem) = filename.strip_suffix(".png") else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if stem.len() != 64 || !stem.chars().all(|c| c.is_ascii_hexdigit()) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let path = state.textures_dir.join(&filename);
    match std::fs::read(path) {
        Ok(bytes) => (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, HeaderValue::from_static("image/png")),
                (
                    header::CACHE_CONTROL,
                    HeaderValue::from_static("public, max-age=31536000, immutable"),
                ),
            ],
            bytes,
        )
            .into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn serve_spa(uri: Uri) -> impl IntoResponse {
    let path = uri.path().trim_start_matches('/');
    let asset = if path.is_empty() {
        WebAssets::get("index.html")
    } else {
        WebAssets::get(path).or_else(|| WebAssets::get("index.html"))
    };

    match asset {
        Some(content) => {
            let mime = mime_guess::from_path(if path.is_empty() { "index.html" } else { path })
                .first_or_octet_stream();
            (
                StatusCode::OK,
                [
                    (
                        header::CONTENT_TYPE,
                        HeaderValue::from_str(mime.as_ref())
                            .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")),
                    ),
                    (
                        header::HeaderName::from_static("x-authlib-injector-api-location"),
                        HeaderValue::from_static("/api/yggdrasil"),
                    ),
                ],
                content.data,
            )
                .into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
