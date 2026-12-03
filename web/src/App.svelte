<script lang="ts">
  import { onMount } from "svelte";
  import SkinViewer3D from "./lib/SkinViewer3D.svelte";
  import {
    adoptGallerySkin,
    clearCape,
    fetchGallery,
    fetchMe,
    fetchServerInfo,
    getStoredToken,
    loginAccount,
    registerAccount,
    setStoredToken,
    updateSkinModel,
    uploadTexture,
    type GallerySkin,
    type ServerInfo,
    type UserProfile,
  } from "./lib/api";

  let info = $state<ServerInfo | null>(null);
  let user = $state<UserProfile | null>(null);
  let gallery = $state<GallerySkin[]>([]);
  let tab = $state<"studio" | "gallery" | "connect">("studio");

  let authMode = $state<"login" | "register">("login");
  let username = $state("");
  let password = $state("");
  let statusMsg = $state("");
  let errorMsg = $state("");
  let busy = $state(false);
  let copiedArg = $state(false);

  const apiLocation = $derived(
    info?.yggdrasilUrl || `${window.location.origin}/api/yggdrasil`,
  );

  onMount(async () => {
    try {
      info = await fetchServerInfo();
      gallery = await fetchGallery();
      if (getStoredToken()) {
        user = await fetchMe();
      }
    } catch {
      setStoredToken(null);
    }
  });

  function showToast(msg: string) {
    statusMsg = msg;
    errorMsg = "";
    setTimeout(() => (statusMsg = ""), 3200);
  }

  async function handleAuth(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    errorMsg = "";
    try {
      const res =
        authMode === "register"
          ? await registerAccount(username.trim(), password)
          : await loginAccount(username.trim(), password);
      setStoredToken(res.token);
      user = res.user;
      password = "";
      showToast(authMode === "register" ? "Cuenta creada y sesión iniciada." : "Sesión iniciada.");
      info = await fetchServerInfo();
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }

  function logout() {
    setStoredToken(null);
    user = null;
    showToast("Sesión cerrada.");
  }

  async function handleUpload(kind: "skin" | "cape", files: FileList | null) {
    const file = files?.[0];
    if (!file || !user) return;
    busy = true;
    errorMsg = "";
    try {
      user = await uploadTexture(kind, file, user.skinModel);
      gallery = await fetchGallery();
      info = await fetchServerInfo();
      showToast(kind === "skin" ? "Skin actualizada en tu perfil." : "Capa actualizada en tu perfil.");
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }

  async function handleModelChange(model: "classic" | "slim") {
    if (!user) return;
    busy = true;
    try {
      user = await updateSkinModel(model);
      showToast(`Modelo cambiado a ${model === "slim" ? "Alex (Slim)" : "Steve (Clásico)"}.`);
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }

  async function handleRemoveCape() {
    if (!user) return;
    busy = true;
    try {
      user = await clearCape();
      showToast("Capa eliminada.");
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }

  async function handleAdopt(item: GallerySkin) {
    if (!user) {
      errorMsg = "Inicia sesión primero para equipar una skin de la galería.";
      tab = "studio";
      return;
    }
    busy = true;
    try {
      user = await adoptGallerySkin(item.hash, item.model);
      tab = "studio";
      showToast(`Skin de ${item.ownerUsername} equipada en tu cuenta.`);
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }

  async function copyJvmArg() {
    await navigator.clipboard.writeText(`-javaagent:authlib-injector.jar=${apiLocation}`);
    copiedArg = true;
    setTimeout(() => (copiedArg = false), 2200);
  }
</script>

<div class="shell">
  <header class="topbar">
    <div class="brand">
      <div class="mark">AS</div>
      <div>
        <h1>{info?.serverName ?? "AmoraSkins"}</h1>
        <p class="sub">Servidor propio de Skins, Capas 3D y API Yggdrasil (authlib-injector)</p>
      </div>
    </div>

    <div class="top-right">
      {#if info}
        <span class="badge badge-violet">{info.totalUsers} cuentas · {info.totalTextures} texturas</span>
      {/if}
      {#if user}
        <span class="badge badge-emerald mono">{user.username}</span>
        <button class="btn" onclick={logout}>Salir</button>
      {/if}
    </div>
  </header>

  <nav class="tabs">
    <button class="tab-btn" class:active={tab === "studio"} onclick={() => (tab = "studio")}>
      Estudio 3D y Mi Cuenta
    </button>
    <button class="tab-btn" class:active={tab === "gallery"} onclick={() => (tab = "gallery")}>
      Galería de Skins ({gallery.length})
    </button>
    <button class="tab-btn" class:active={tab === "connect"} onclick={() => (tab = "connect")}>
      Conectar con Launcher / Servidor
    </button>
  </nav>

  {#if statusMsg}
    <div class="toast ok">{statusMsg}</div>
  {/if}
  {#if errorMsg}
    <div class="toast err">{errorMsg}</div>
  {/if}

  {#if tab === "studio"}
    {#if !user}
      <section class="auth-wrap card">
        <div class="auth-tabs">
          <button class="pill" class:active={authMode === "login"} onclick={() => (authMode = "login")}>
            Iniciar sesión
          </button>
          <button class="pill" class:active={authMode === "register"} onclick={() => (authMode = "register")}>
            Crear cuenta
          </button>
        </div>

        <form class="auth-form" onsubmit={handleAuth}>
          <label>
            <span>Nombre de jugador (Minecraft)</span>
            <input
              class="input mono"
              required
              minlength="3"
              maxlength="16"
              placeholder="Ej: SteveAmora"
              bind:value={username}
            />
          </label>
          <label>
            <span>Contraseña</span>
            <input
              class="input"
              type="password"
              required
              minlength="6"
              placeholder="Mínimo 6 caracteres"
              bind:value={password}
            />
          </label>
          <button class="btn btn-primary" type="submit" disabled={busy}>
            {authMode === "register" ? "Registrar cuenta Yggdrasil" : "Entrar al Estudio 3D"}
          </button>
        </form>
      </section>
    {:else}
      <section class="studio-grid">
        <SkinViewer3D
          skinUrl={user.skinUrl}
          capeUrl={user.capeUrl}
          model={user.skinModel}
        />

        <div class="card panel">
          <h2>Perfil de <span class="mono">{user.username}</span></h2>
          <p class="uuid mono">UUID: {user.uuid}</p>

          <div class="group">
            <h3>Skin personalizada (.png 64×64 o 64×32)</h3>
            <div class="row">
              <label class="btn btn-primary">
                Subir Skin PNG
                <input
                  type="file"
                  accept="image/png"
                  hidden
                  onchange={(e) => handleUpload("skin", (e.currentTarget as HTMLInputElement).files)}
                />
              </label>

              <button
                class="btn"
                class:selected={user.skinModel === "classic"}
                onclick={() => handleModelChange("classic")}
              >
                Steve (Clásico)
              </button>
              <button
                class="btn"
                class:selected={user.skinModel === "slim"}
                onclick={() => handleModelChange("slim")}
              >
                Alex (Slim)
              </button>
            </div>
          </div>

          <div class="group">
            <h3>Capa personalizada (.png 64×32)</h3>
            <div class="row">
              <label class="btn">
                Subir Capa PNG
                <input
                  type="file"
                  accept="image/png"
                  hidden
                  onchange={(e) => handleUpload("cape", (e.currentTarget as HTMLInputElement).files)}
                />
              </label>
              {#if user.capeUrl}
                <button class="btn" onclick={handleRemoveCape}>Quitar capa</button>
              {/if}
            </div>
          </div>
        </div>
      </section>
    {/if}
  {:else if tab === "gallery"}
    <section class="gallery-grid">
      {#if gallery.length === 0}
        <div class="card empty">
          Aún no hay skins subidas. Sube la primera en el Estudio 3D y aparecerá aquí.
        </div>
      {:else}
        {#each gallery as item (item.hash)}
          <article class="card skin-card">
            <img src={item.url} alt={`Skin de ${item.ownerUsername}`} class="pixelated" />
            <div class="skin-meta">
              <strong class="mono">{item.ownerUsername}</strong>
              <span class="badge badge-violet">{item.model}</span>
            </div>
            <button class="btn btn-primary" onclick={() => handleAdopt(item)}>
              Equipar esta skin
            </button>
          </article>
        {/each}
      {/if}
    </section>
  {:else}
    <section class="card connect-card">
      <h2>Conectar con Minecraft (Yggdrasil / authlib-injector)</h2>
      <p class="sub">
        AmoraSkins expone una API Yggdrasil completa con firma RSA para que todos los jugadores vean sus skins y capas personalizadas dentro del juego.
      </p>

      <div class="endpoint-box">
        <span class="k">URL API Yggdrasil (ALI):</span>
        <code class="mono">{apiLocation}</code>
      </div>

      <div class="endpoint-box">
        <span class="k">Argumento JVM para AmoraLauncher / AmoraServer:</span>
        <div class="copy-row">
          <code class="mono">-javaagent:authlib-injector.jar={apiLocation}</code>
          <button class="btn btn-primary" onclick={copyJvmArg}>
            {copiedArg ? "Copiado" : "Copiar"}
          </button>
        </div>
      </div>

      <ol class="steps">
        <li>Descarga <code>authlib-injector.jar</code> oficial y colócalo junto a tu cliente o servidor.</li>
        <li>Añade el argumento JVM de arriba en los ajustes del launcher o del servidor Paper/Fabric.</li>
        <li>Inicia sesión con tu usuario y contraseña de AmoraSkins: el juego cargará tu skin y capa automáticamente.</li>
      </ol>
    </section>
  {/if}
</div>

<style>
  .shell {
    max-width: 1040px;
    margin: 0 auto;
    padding: 24px 20px 44px;
    display: flex;
    flex-direction: column;
    gap: 18px;
  }

  .topbar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 14px;
    flex-wrap: wrap;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .mark {
    width: 42px;
    height: 42px;
    border-radius: 11px;
    background: linear-gradient(135deg, #8b5cf6, #10b981);
    color: #071017;
    font-weight: 900;
    display: grid;
    place-items: center;
  }

  h1 {
    font-size: 1.32rem;
    font-weight: 800;
  }

  .sub {
    font-size: 0.83rem;
    color: var(--text-secondary);
  }

  .top-right {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }

  .tabs {
    display: flex;
    gap: 8px;
    padding: 6px;
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    border-radius: 12px;
    flex-wrap: wrap;
  }

  .tab-btn {
    flex: 1 1 180px;
    padding: 10px 14px;
    border: none;
    border-radius: 8px;
    background: transparent;
    color: var(--text-secondary);
    font-weight: 600;
    cursor: pointer;
  }

  .tab-btn.active {
    background: var(--accent-violet-soft);
    color: #c4b5fd;
  }

  .toast {
    padding: 11px 14px;
    border-radius: 10px;
    font-size: 0.85rem;
    font-weight: 600;
  }

  .toast.ok {
    background: var(--accent-emerald-soft);
    color: #34d399;
  }

  .toast.err {
    background: rgba(239, 68, 68, 0.16);
    color: #fca5a5;
  }

  .auth-wrap {
    max-width: 440px;
    width: 100%;
    margin: 10px auto;
    padding: 22px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .auth-tabs {
    display: flex;
    gap: 8px;
  }

  .pill {
    flex: 1;
    padding: 8px;
    border-radius: 8px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-base);
    color: var(--text-secondary);
    font-weight: 600;
    cursor: pointer;
  }

  .pill.active {
    background: var(--accent-violet-soft);
    color: #c4b5fd;
    border-color: rgba(139, 92, 246, 0.4);
  }

  .auth-form {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .auth-form label {
    display: flex;
    flex-direction: column;
    gap: 5px;
    font-size: 0.82rem;
    color: var(--text-secondary);
  }

  .studio-grid {
    display: grid;
    grid-template-columns: 330px 1fr;
    gap: 18px;
    align-items: start;
  }

  @media (max-width: 780px) {
    .studio-grid {
      grid-template-columns: 1fr;
    }
  }

  .panel {
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 18px;
  }

  .uuid {
    font-size: 0.78rem;
    color: var(--text-muted);
    margin-top: -12px;
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding-top: 12px;
    border-top: 1px solid var(--border-subtle);
  }

  .group h3 {
    font-size: 0.9rem;
    color: var(--text-secondary);
  }

  .row {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
  }

  .btn.selected {
    border-color: var(--accent-emerald);
    background: var(--accent-emerald-soft);
    color: #34d399;
  }

  .gallery-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(210px, 1fr));
    gap: 14px;
  }

  .empty {
    grid-column: 1 / -1;
    padding: 28px;
    text-align: center;
    color: var(--text-secondary);
  }

  .skin-card {
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .pixelated {
    width: 100%;
    height: 128px;
    object-fit: contain;
    image-rendering: pixelated;
    background: var(--bg-base);
    border-radius: 8px;
    padding: 8px;
  }

  .skin-meta {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .connect-card {
    padding: 22px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .endpoint-box {
    background: var(--bg-base);
    border: 1px solid var(--border-subtle);
    border-radius: 10px;
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .k {
    font-size: 0.76rem;
    color: var(--text-muted);
    text-transform: uppercase;
  }

  .copy-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
  }

  code {
    color: #6ee7b7;
    font-size: 0.84rem;
    word-break: break-all;
  }

  .steps {
    padding-left: 20px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 0.88rem;
    color: var(--text-secondary);
  }
</style>
