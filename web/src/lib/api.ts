export interface UserProfile {
  uuid: string;
  username: string;
  skinUrl: string | null;
  skinModel: "classic" | "slim";
  capeUrl: string | null;
}

export interface AuthResponse {
  token: string;
  user: UserProfile;
}

export interface GallerySkin {
  hash: string;
  ownerUsername: string;
  model: "classic" | "slim";
  url: string;
  createdAt: number;
}

export interface ServerInfo {
  serverName: string;
  yggdrasilUrl: string;
  totalUsers: number;
  totalTextures: number;
}

const TOKEN_KEY = "amora_skins_token";

export function getStoredToken(): string | null {
  return localStorage.getItem(TOKEN_KEY);
}

export function setStoredToken(token: string | null) {
  if (token) localStorage.setItem(TOKEN_KEY, token);
  else localStorage.removeItem(TOKEN_KEY);
}

async function req<T>(path: string, init: RequestInit = {}): Promise<T> {
  const token = getStoredToken();
  const headers = new Headers(init.headers);
  if (token) headers.set("Authorization", `Bearer ${token}`);
  const res = await fetch(path, { ...init, headers });
  if (!res.ok) {
    const text = await res.text();
    let msg = text;
    try {
      const parsed = JSON.parse(text) as { error?: string; errorMessage?: string };
      msg = parsed.error ?? parsed.errorMessage ?? text;
    } catch {
      // keep raw text
    }
    throw new Error(msg || `HTTP ${res.status}`);
  }
  return (await res.json()) as T;
}

export function fetchServerInfo(): Promise<ServerInfo> {
  return req<ServerInfo>("/api/web/info");
}

export function registerAccount(username: string, password: string): Promise<AuthResponse> {
  return req<AuthResponse>("/api/web/register", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ username, password }),
  });
}

export function loginAccount(username: string, password: string): Promise<AuthResponse> {
  return req<AuthResponse>("/api/web/login", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ username, password }),
  });
}

export function fetchMe(): Promise<UserProfile> {
  return req<UserProfile>("/api/web/me");
}

export function uploadTexture(
  kind: "skin" | "cape",
  file: File,
  model: "classic" | "slim" = "classic",
): Promise<UserProfile> {
  const form = new FormData();
  form.append("file", file);
  form.append("model", model);
  return req<UserProfile>(`/api/web/upload/${kind}`, {
    method: "POST",
    body: form,
  });
}

export function clearCape(): Promise<UserProfile> {
  return req<UserProfile>("/api/web/cape", { method: "DELETE" });
}

export function updateSkinModel(model: "classic" | "slim"): Promise<UserProfile> {
  return req<UserProfile>("/api/web/model", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ model }),
  });
}

export function fetchGallery(): Promise<GallerySkin[]> {
  return req<GallerySkin[]>("/api/web/gallery");
}

export function adoptGallerySkin(hash: string, model: "classic" | "slim"): Promise<UserProfile> {
  return req<UserProfile>("/api/web/adopt", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ hash, model }),
  });
}
