use crate::db::DbUser;
use crate::AppState;
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/yggdrasil", get(metadata))
        .route("/api/yggdrasil/", get(metadata))
        .route("/api/yggdrasil/authserver/authenticate", post(authenticate))
        .route("/api/yggdrasil/authserver/refresh", post(refresh))
        .route("/api/yggdrasil/authserver/validate", post(validate))
        .route("/api/yggdrasil/authserver/invalidate", post(invalidate))
        .route("/api/yggdrasil/authserver/signout", post(signout))
        .route(
            "/api/yggdrasil/sessionserver/session/minecraft/join",
            post(session_join),
        )
        .route(
            "/api/yggdrasil/sessionserver/session/minecraft/hasJoined",
            get(session_has_joined),
        )
        .route(
            "/api/yggdrasil/sessionserver/session/minecraft/profile/{uuid}",
            get(profile_by_uuid),
        )
        .route(
            "/api/yggdrasil/api/profiles/minecraft",
            post(profiles_by_names),
        )
}

fn ygg_error(status: StatusCode, error: &str, message: &str) -> (StatusCode, Json<serde_json::Value>) {
    (
        status,
        Json(json!({
            "error": error,
            "errorMessage": message
        })),
    )
}

pub fn build_profile_json(state: &AppState, user: &DbUser, signed: bool) -> serde_json::Value {
    let mut textures = serde_json::Map::new();
    let base = state.public_url.trim_end_matches('/');

    if let Some(ref skin_hash) = user.skin_hash {
        let mut skin_obj = serde_json::Map::new();
        skin_obj.insert("url".into(), json!(format!("{base}/textures/{skin_hash}.png")));
        if user.skin_model == "slim" {
            skin_obj.insert("metadata".into(), json!({ "model": "slim" }));
        }
        textures.insert("SKIN".into(), serde_json::Value::Object(skin_obj));
    }

    if let Some(ref cape_hash) = user.cape_hash {
        textures.insert(
            "CAPE".into(),
            json!({ "url": format!("{base}/textures/{cape_hash}.png") }),
        );
    }

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);

    let tex_payload = json!({
        "timestamp": ts,
        "profileId": user.uuid,
        "profileName": user.username,
        "textures": textures
    });
    let encoded = B64.encode(tex_payload.to_string().as_bytes());

    let mut prop = serde_json::Map::new();
    prop.insert("name".into(), json!("textures"));
    prop.insert("value".into(), json!(encoded));
    if signed {
        prop.insert("signature".into(), json!(state.keys.sign_yggdrasil(&encoded)));
    }

    json!({
        "id": user.uuid,
        "name": user.username,
        "properties": [serde_json::Value::Object(prop)]
    })
}

async fn metadata(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let domain = state
        .public_url
        .split("://")
        .nth(1)
        .unwrap_or("localhost")
        .split('/')
        .next()
        .unwrap_or("localhost")
        .split(':')
        .next()
        .unwrap_or("localhost");

    Json(json!({
        "meta": {
            "serverName": state.server_name,
            "implementationName": "AmoraSkins",
            "implementationVersion": env!("CARGO_PKG_VERSION"),
            "links": {
                "homepage": state.public_url,
                "register": state.public_url
            },
            "feature.non_email_login": true
        },
        "skinDomains": [domain, "localhost", "127.0.0.1"],
        "signaturePublickey": state.keys.public_pem
    }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AuthReq {
    username: String,
    password: String,
    client_token: Option<String>,
    #[serde(default)]
    request_user: bool,
}

async fn authenticate(
    State(state): State<Arc<AppState>>,
    Json(req): Json<AuthReq>,
) -> impl IntoResponse {
    let Some(user) = state.db.find_user_by_username(&req.username) else {
        return ygg_error(
            StatusCode::FORBIDDEN,
            "ForbiddenOperationException",
            "Invalid credentials.",
        )
        .into_response();
    };
    if !crate::crypto::verify_password(&req.password, &user.password_hash) {
        return ygg_error(
            StatusCode::FORBIDDEN,
            "ForbiddenOperationException",
            "Invalid credentials.",
        )
        .into_response();
    }

    let (access_token, client_token) = state.db.create_token(&user.uuid, req.client_token);
    let profile = json!({ "id": user.uuid, "name": user.username });
    let mut body = json!({
        "accessToken": access_token,
        "clientToken": client_token,
        "availableProfiles": [profile],
        "selectedProfile": profile
    });
    if req.request_user {
        body["user"] = json!({ "id": user.uuid, "properties": [] });
    }
    (StatusCode::OK, Json(body)).into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TokenReq {
    access_token: String,
    client_token: Option<String>,
    #[serde(default)]
    request_user: bool,
}

async fn refresh(
    State(state): State<Arc<AppState>>,
    Json(req): Json<TokenReq>,
) -> impl IntoResponse {
    let Some((user, stored_client)) = state.db.find_user_by_token(&req.access_token) else {
        return ygg_error(
            StatusCode::FORBIDDEN,
            "ForbiddenOperationException",
            "Invalid token.",
        )
        .into_response();
    };
    if let Some(ref ct) = req.client_token {
        if ct != &stored_client {
            return ygg_error(
                StatusCode::FORBIDDEN,
                "ForbiddenOperationException",
                "Invalid client token.",
            )
            .into_response();
        }
    }
    state.db.delete_token(&req.access_token);
    let (new_access, new_client) = state.db.create_token(&user.uuid, Some(stored_client));
    let mut body = json!({
        "accessToken": new_access,
        "clientToken": new_client,
        "selectedProfile": { "id": user.uuid, "name": user.username }
    });
    if req.request_user {
        body["user"] = json!({ "id": user.uuid, "properties": [] });
    }
    (StatusCode::OK, Json(body)).into_response()
}

async fn validate(
    State(state): State<Arc<AppState>>,
    Json(req): Json<TokenReq>,
) -> impl IntoResponse {
    if let Some((_, stored_client)) = state.db.find_user_by_token(&req.access_token) {
        if req.client_token.as_deref().map_or(true, |c| c == stored_client) {
            return StatusCode::NO_CONTENT.into_response();
        }
    }
    ygg_error(
        StatusCode::FORBIDDEN,
        "ForbiddenOperationException",
        "Invalid token.",
    )
    .into_response()
}

async fn invalidate(
    State(state): State<Arc<AppState>>,
    Json(req): Json<TokenReq>,
) -> impl IntoResponse {
    state.db.delete_token(&req.access_token);
    StatusCode::NO_CONTENT
}

#[derive(Deserialize)]
struct SignoutReq {
    username: String,
    password: String,
}

async fn signout(
    State(state): State<Arc<AppState>>,
    Json(req): Json<SignoutReq>,
) -> impl IntoResponse {
    if let Some(user) = state.db.find_user_by_username(&req.username) {
        if crate::crypto::verify_password(&req.password, &user.password_hash) {
            state.db.delete_all_user_tokens(&user.uuid);
            return StatusCode::NO_CONTENT.into_response();
        }
    }
    ygg_error(
        StatusCode::FORBIDDEN,
        "ForbiddenOperationException",
        "Invalid credentials.",
    )
    .into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct JoinReq {
    access_token: String,
    selected_profile: String,
    server_id: String,
}

async fn session_join(
    State(state): State<Arc<AppState>>,
    Json(req): Json<JoinReq>,
) -> impl IntoResponse {
    if let Some((user, _)) = state.db.find_user_by_token(&req.access_token) {
        if user.uuid == req.selected_profile.replace('-', "") {
            state.db.record_server_join(&user.uuid, &req.server_id);
            return StatusCode::NO_CONTENT.into_response();
        }
    }
    ygg_error(
        StatusCode::FORBIDDEN,
        "ForbiddenOperationException",
        "Invalid session.",
    )
    .into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HasJoinedQuery {
    username: String,
    server_id: String,
}

async fn session_has_joined(
    State(state): State<Arc<AppState>>,
    Query(q): Query<HasJoinedQuery>,
) -> impl IntoResponse {
    if let Some(user) = state.db.verify_server_join(&q.username, &q.server_id) {
        return (StatusCode::OK, Json(build_profile_json(&state, &user, true))).into_response();
    }
    StatusCode::NO_CONTENT.into_response()
}

async fn profile_by_uuid(
    State(state): State<Arc<AppState>>,
    Path(uuid): Path<String>,
    Query(params): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    let signed = params
        .get("unsigned")
        .map(|v| v == "false")
        .unwrap_or(false);
    if let Some(user) = state.db.find_user_by_uuid(&uuid) {
        return (StatusCode::OK, Json(build_profile_json(&state, &user, signed))).into_response();
    }
    StatusCode::NO_CONTENT.into_response()
}

#[derive(Serialize)]
struct MiniProfile {
    id: String,
    name: String,
}

async fn profiles_by_names(
    State(state): State<Arc<AppState>>,
    Json(names): Json<Vec<String>>,
) -> impl IntoResponse {
    let out: Vec<MiniProfile> = names
        .into_iter()
        .take(100)
        .filter_map(|name| state.db.find_user_by_username(&name))
        .map(|u| MiniProfile {
            id: u.uuid,
            name: u.username,
        })
        .collect();
    Json(out)
}
