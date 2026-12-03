mod crypto;
mod db;
mod web_api;
mod yggdrasil;

use axum::Router;
use crypto::KeyPair;
use db::Database;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tower_http::cors::CorsLayer;

pub struct AppState {
    pub db: Database,
    pub keys: KeyPair,
    pub textures_dir: PathBuf,
    pub public_url: String,
    pub server_name: String,
}

#[tokio::main]
async fn main() {
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8090);

    let data_dir = PathBuf::from(std::env::var("DATA_DIR").unwrap_or_else(|_| "data".into()));
    let textures_dir = data_dir.join("textures");
    std::fs::create_dir_all(&textures_dir).expect("No se pudo crear data/textures");

    let public_url =
        std::env::var("PUBLIC_URL").unwrap_or_else(|_| format!("http://127.0.0.1:{port}"));
    let server_name =
        std::env::var("SERVER_NAME").unwrap_or_else(|_| "AmoraSkins".to_string());

    let db = Database::open(&data_dir.join("amora-skins.db")).expect("SQLite init error");
    let keys =
        KeyPair::load_or_generate(&data_dir.join("yggdrasil_key.pem")).expect("RSA key init error");

    let state = Arc::new(AppState {
        db,
        keys,
        textures_dir,
        public_url: public_url.clone(),
        server_name,
    });

    let app = Router::new()
        .merge(yggdrasil::router())
        .merge(web_api::router())
        .layer(CorsLayer::permissive())
        .with_state(state);

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    println!("AmoraSkins escuchando en http://0.0.0.0:{port}");
    println!("  Estudio 3D:     {public_url}");
    println!("  API Yggdrasil:  {}/api/yggdrasil", public_url.trim_end_matches('/'));

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("No se pudo enlazar el puerto");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("Error ejecutando servidor HTTP");
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    println!("\nApagando AmoraSkins limpiamente...");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_png_dimensions_and_rejects_invalid() {
        assert!(crypto::validate_png_texture(b"not a png", "skin").is_err());

        // Create a valid 64x64 RGBA PNG in memory
        let mut buf = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut buf, 64, 64);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&vec![0u8; 64 * 64 * 4]).unwrap();
        }
        assert_eq!(crypto::validate_png_texture(&buf, "skin"), Ok((64, 64)));
        assert!(crypto::validate_png_texture(&buf, "cape").is_err());
    }

    #[test]
    fn creates_user_and_signs_yggdrasil_profile() {
        let tmp = std::env::temp_dir().join(format!("amora-skins-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();
        let db = Database::open(&tmp.join("test.db")).unwrap();
        let keys = KeyPair::load_or_generate(&tmp.join("key.pem")).unwrap();

        let hash = crypto::hash_password("secret123").unwrap();
        assert!(crypto::verify_password("secret123", &hash));
        assert!(!crypto::verify_password("wrong", &hash));

        let user = db.create_user("SteveTest", &hash).unwrap();
        db.set_user_skin(&user.uuid, "a".repeat(64).as_str(), "slim", "SteveTest");
        let refreshed = db.find_user_by_uuid(&user.uuid).unwrap();

        let state = AppState {
            db,
            keys,
            textures_dir: tmp.clone(),
            public_url: "http://127.0.0.1:8090".into(),
            server_name: "AmoraSkins".into(),
        };

        let profile = yggdrasil::build_profile_json(&state, &refreshed, true);
        assert_eq!(profile["name"], "SteveTest");
        assert!(profile["properties"][0]["signature"].as_str().unwrap().len() > 20);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
