# AmoraSkins

Servidor ultraligero de **skins y capas para Minecraft** en un **único ejecutable Rust** (Axum + SQLite + RSA + Svelte 5 + visor 3D `skinview3d`) con **API Yggdrasil (`authlib-injector`)** completa.

Parte del ecosistema **Amora** junto a [AmoraLauncher](https://github.com/CosminSrd/AmoraLauncher), [AmoraServer](https://github.com/CosminSrd/AmoraServer) y [AmoraDoctor](https://github.com/CosminSrd/AmoraDoctor).

## Características

- **Un solo binario (~4–6 MB) y < 10 MB de RAM**: frontend Svelte 5 embebido con `rust-embed` y base de datos SQLite local sin dependencias externas.
- **Estudio 3D interactivo**: rota tu personaje, activa/pausa animación de caminado, cambia entre modelo **Steve (clásico)** y **Alex (slim)**, sube skins (`.png` 64×64 / 64×32 / 128×128) y capas (`.png` 64×32).
- **Galería pública de skins**: explora y equipa skins de la comunidad en 1 clic.
- **API Yggdrasil (`authlib-injector`) completa**: `authenticate`, `refresh`, `validate`, `invalidate`, `signout`, `session/minecraft/join`, `hasJoined`, `profile/{uuid}` con firma `SHA1withRSA` y cabecera `X-Authlib-Injector-API-Location`.

## Uso rápido

```bash
# Ejecutar el binario (abre http://127.0.0.1:8090)
./AmoraSkins-Windows-x64.exe

# Variables opcionales
PORT=8090 PUBLIC_URL=https://skins.tudominio.com SERVER_NAME="Mi Servidor" ./AmoraSkins-Linux-x64
```

O con Docker:

```bash
docker build -t amora-skins .
docker run -p 8090:8090 -v $(pwd)/data:/data -e PUBLIC_URL=http://localhost:8090 amora-skins
```
