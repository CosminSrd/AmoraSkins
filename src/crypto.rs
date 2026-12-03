use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use rand::rngs::OsRng;
use rsa::{
    pkcs1v15::SigningKey,
    pkcs8::{DecodePrivateKey, EncodePrivateKey, EncodePublicKey, LineEnding},
    signature::{SignatureEncoding, Signer},
    RsaPrivateKey,
};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use std::path::Path;

pub struct KeyPair {
    private_key: RsaPrivateKey,
    pub public_pem: String,
}

impl KeyPair {
    pub fn load_or_generate(pem_path: &Path) -> Result<Self, String> {
        let private_key = if pem_path.exists() {
            let pem = std::fs::read_to_string(pem_path)
                .map_err(|e| format!("No se pudo leer la clave RSA: {e}"))?;
            RsaPrivateKey::from_pkcs8_pem(&pem)
                .map_err(|e| format!("Clave RSA inválida: {e}"))?
        } else {
            if let Some(parent) = pem_path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("No se pudo crear carpeta de datos: {e}"))?;
            }
            let key = RsaPrivateKey::new(&mut OsRng, 2048)
                .map_err(|e| format!("Error generando clave RSA: {e}"))?;
            let pem = key
                .to_pkcs8_pem(LineEnding::LF)
                .map_err(|e| format!("Error serializando clave RSA: {e}"))?;
            std::fs::write(pem_path, pem.as_bytes())
                .map_err(|e| format!("No se pudo guardar la clave RSA: {e}"))?;
            key
        };

        let public_pem = private_key
            .to_public_key()
            .to_public_key_pem(LineEnding::LF)
            .map_err(|e| format!("Error exportando clave pública: {e}"))?;

        Ok(Self {
            private_key,
            public_pem,
        })
    }

    /// Yggdrasil profile texture property signature (SHA1withRSA, Base64).
    pub fn sign_yggdrasil(&self, payload: &str) -> String {
        let signing_key = SigningKey::<Sha1>::new(self.private_key.clone());
        let sig = signing_key.sign(payload.as_bytes());
        B64.encode(sig.to_bytes())
    }
}

pub fn hash_password(password: &str) -> Result<String, String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| format!("Error hasheando contraseña: {e}"))
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

pub fn validate_png_texture(bytes: &[u8], kind: &str) -> Result<(u32, u32), String> {
    if bytes.is_empty() || bytes.len() > 256 * 1024 {
        return Err("La imagen PNG debe pesar como máximo 256 KB.".into());
    }
    let decoder = png::Decoder::new(bytes);
    let reader = decoder
        .read_info()
        .map_err(|_| "El archivo no es un PNG válido.".to_string())?;
    let info = reader.info();
    let (w, h) = (info.width, info.height);

    let valid = match kind {
        "skin" => (w == 64 && (h == 64 || h == 32)) || (w == 128 && h == 128),
        "cape" => (w == 64 && h == 32) || (w == 128 && h == 64) || (w == 22 && h == 17),
        _ => false,
    };

    if !valid {
        return Err(format!(
            "Dimensiones inválidas ({w}x{h}). Skins: 64x64 / 64x32 / 128x128; Capas: 64x32 / 128x64."
        ));
    }
    Ok((w, h))
}
