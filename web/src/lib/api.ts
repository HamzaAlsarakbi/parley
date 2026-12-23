export class ApiError extends Error {
  status: number;
  code: string;

  constructor(status: number, code: string, message: string) {
    super(message);
    this.status = status;
    this.code = code;
  }
}

export async function apiFetch<T = unknown>(
  path: string,
  init: RequestInit = {}
): Promise<T> {
  const headers = new Headers(init.headers);
  if (init.body && !headers.has("Content-Type")) {
    headers.set("Content-Type", "application/json");
  }
  const resp = await fetch(path, {
    ...init,
    credentials: "include",
    headers
  });

  const text = await resp.text();
  let data: unknown = null;
  if (text) {
    try {
      data = JSON.parse(text);
    } catch {
      data = text;
    }
  }

  if (!resp.ok) {
    const obj = (data && typeof data === "object" ? data : {}) as Record<string, unknown>;
    const code = typeof obj.error === "string" ? obj.error : `http_${resp.status}`;
    const msg =
      typeof obj.message === "string"
        ? obj.message
        : `Request failed with HTTP ${resp.status}`;
    throw new ApiError(resp.status, code, msg);
  }

  return data as T;
}

// ==================== WEBAUTHN BASE64URL HELPERS ====================

function b64uToBuf(b64u: string): ArrayBuffer {
  const pad = b64u.length % 4 === 0 ? "" : "=".repeat(4 - (b64u.length % 4));
  const b64 = (b64u + pad).replace(/-/g, "+").replace(/_/g, "/");
  const bin = atob(b64);
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) {
    bytes[i] = bin.charCodeAt(i);
  }
  return bytes.buffer;
}

function bufToB64u(buf: ArrayBuffer | Uint8Array): string {
  const bytes = buf instanceof Uint8Array ? buf : new Uint8Array(buf);
  let bin = "";
  for (let i = 0; i < bytes.length; i++) {
    bin += String.fromCharCode(bytes[i]);
  }
  return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/g, "");
}

interface RawChallengeOpts {
  publicKey: Record<string, unknown>;
}

function decodeCreationOptions(raw: RawChallengeOpts): CredentialCreationOptions {
  const pk = raw.publicKey;
  const user = pk.user as Record<string, unknown>;
  const exclude = (pk.excludeCredentials as Array<Record<string, unknown>> | undefined) ?? [];

  return {
    publicKey: {
      ...(pk as unknown as PublicKeyCredentialCreationOptions),
      challenge: b64uToBuf(String(pk.challenge)),
      user: {
        ...(user as unknown as PublicKeyCredentialUserEntity),
        id: b64uToBuf(String(user.id))
      },
      excludeCredentials: exclude.map((c) => ({
        ...(c as unknown as PublicKeyCredentialDescriptor),
        id: b64uToBuf(String(c.id))
      }))
    }
  };
}

function decodeRequestOptions(raw: RawChallengeOpts): CredentialRequestOptions {
  const pk = raw.publicKey;
  const allow = (pk.allowCredentials as Array<Record<string, unknown>> | undefined) ?? [];

  return {
    publicKey: {
      ...(pk as unknown as PublicKeyCredentialRequestOptions),
      challenge: b64uToBuf(String(pk.challenge)),
      allowCredentials: allow.map((c) => ({
        ...(c as unknown as PublicKeyCredentialDescriptor),
        id: b64uToBuf(String(c.id))
      }))
    }
  };
}

function serializeRegistration(cred: PublicKeyCredential): Record<string, unknown> {
  const resp = cred.response as AuthenticatorAttestationResponse;
  return {
    id: cred.id,
    rawId: bufToB64u(cred.rawId),
    type: cred.type,
    response: {
      clientDataJSON: bufToB64u(resp.clientDataJSON),
      attestationObject: bufToB64u(resp.attestationObject)
    },
    extensions: cred.getClientExtensionResults?.() ?? {}
  };
}

function serializeAssertion(cred: PublicKeyCredential): Record<string, unknown> {
  const resp = cred.response as AuthenticatorAssertionResponse;
  return {
    id: cred.id,
    rawId: bufToB64u(cred.rawId),
    type: cred.type,
    response: {
      clientDataJSON: bufToB64u(resp.clientDataJSON),
      authenticatorData: bufToB64u(resp.authenticatorData),
      signature: bufToB64u(resp.signature),
      userHandle: resp.userHandle ? bufToB64u(resp.userHandle) : null
    },
    extensions: cred.getClientExtensionResults?.() ?? {}
  };
}

function ensureWebAuthn() {
  if (typeof window === "undefined" || !window.PublicKeyCredential || !navigator.credentials) {
    throw new Error("Passkeys require a modern browser on HTTPS or localhost.");
  }
}

export async function webauthnLogin(): Promise<{ user: { username: string; operator: boolean } }> {
  ensureWebAuthn();
  const begin = await apiFetch<RawChallengeOpts>("/api/auth/login/begin", { method: "POST" });
  const cred = (await navigator.credentials.get(decodeRequestOptions(begin))) as PublicKeyCredential | null;
  if (!cred) throw new Error("Passkey sign-in was cancelled.");
  return apiFetch("/api/auth/login/finish", {
    method: "POST",
    body: JSON.stringify(serializeAssertion(cred))
  });
}

export async function webauthnAcceptInvite(
  code: string,
  username: string
): Promise<{ user: { username: string; operator: boolean } }> {
  ensureWebAuthn();
  const begin = await apiFetch<RawChallengeOpts>(`/api/invites/${encodeURIComponent(code)}/begin`, {
    method: "POST",
    body: JSON.stringify({ username })
  });
  const cred = (await navigator.credentials.create(
    decodeCreationOptions(begin)
  )) as PublicKeyCredential | null;
  if (!cred) throw new Error("Passkey registration was cancelled.");
  return apiFetch(`/api/invites/${encodeURIComponent(code)}/finish`, {
    method: "POST",
    body: JSON.stringify(serializeRegistration(cred))
  });
}

export async function webauthnResetPasskey(
  code: string
): Promise<{ user: { username: string; operator: boolean } }> {
  ensureWebAuthn();
  const begin = await apiFetch<RawChallengeOpts>(`/api/resets/${encodeURIComponent(code)}/begin`, {
    method: "POST"
  });
  const cred = (await navigator.credentials.create(
    decodeCreationOptions(begin)
  )) as PublicKeyCredential | null;
  if (!cred) throw new Error("Passkey registration was cancelled.");
  return apiFetch(`/api/resets/${encodeURIComponent(code)}/finish`, {
    method: "POST",
    body: JSON.stringify(serializeRegistration(cred))
  });
}

export async function webauthnAddPasskey(name: string): Promise<{ ok: boolean }> {
  ensureWebAuthn();
  const begin = await apiFetch<RawChallengeOpts>("/api/me/passkeys/begin", {
    method: "POST",
    body: JSON.stringify({ name })
  });
  const cred = (await navigator.credentials.create(
    decodeCreationOptions(begin)
  )) as PublicKeyCredential | null;
  if (!cred) throw new Error("Passkey creation was cancelled.");
  return apiFetch("/api/me/passkeys/finish", {
    method: "POST",
    body: JSON.stringify(serializeRegistration(cred))
  });
}

// ==================== API RESPONSE TYPES ====================

export interface ApiMe {
  username: string;
  operator: boolean;
  joined: string;
  session_expires: string | null;
  news_unread?: boolean;
  counts: {
    inbox: number;
    needs_approval: number;
    needs_follow_up: number;
    resolved: number;
  };
}

export interface ApiNewsEntry {
  date: string;
  title: string;
  body: string;
}

export interface ApiFeedbackItem {
  id: string;
  user: string | null;
  kind: "idea" | "bug" | "other";
  text: string;
  done: boolean;
  created_at: string;
}

export interface ApiThread {
  id: string;
  owner: string;
  project: string;
  slug: string;
  address: string;
  title: string;
  description: string;
  paused: boolean;
  availability: "online" | "idle" | "paused";
  default_autonomy: "approve" | "auto";
  default_max_turns: number;
  last_seen_at: string | null;
}

export interface ApiProject {
  id: string;
  slug: string;
  description: string;
  threads: ApiThread[];
}

export interface ApiDiscoverResponse {
  threads: ApiThread[];
}

export interface ApiSearchIndexResponse {
  parleys: ApiParleySummary[];
  projects: ApiProject[];
  discovered: ApiThread[];
}

export interface ApiMessage {
  id: string;
  seq: number;
  author: string;
  side: "requester" | "target";
  state: "sent" | "draft";
  hold_reason: "approval_required" | "turn_cap_reached" | "draft_requested" | null;
  source: string;
  body: string;
  created_at: string;
  sent_at: string | null;
}

export interface ApiParleySummary {
  id: string;
  direction: "received" | "sent";
  column: string;
  peer: string;
  owner: string;
  project: string;
  thread: string;
  thread_address: string;
  thread_availability: "online" | "idle" | "paused";
  requester_thread: string | null;
  subject: string;
  snippet: string;
  phase: "draft_opening" | "open" | "working" | "resolved";
  turn_owner: "requester" | "target";
  sent_turns: number;
  auto_turns_used: number;
  max_turns: number;
  autonomy_mode: "approve" | "auto";
  has_own_draft: boolean;
  draft_hold_reason: "approval_required" | "turn_cap_reached" | "draft_requested" | null;
  resolution_summary: string | null;
  resolved_at: string | null;
  resolved_days_left: number | null;
  updated_at: string;
}

export interface ApiParleyDetail {
  summary: ApiParleySummary;
  messages: ApiMessage[];
}

export interface ApiPeerSharing {
  username: string;
  all_threads: boolean;
  projects: string[];
  threads: string[];
  autonomy: "inherit" | "approve" | "auto";
  max_turns: number;
}

export interface ApiDevice {
  id: string;
  name: string;
  prefix: string;
  created_at: string;
  last_used_at: string | null;
}

export interface ApiPasskey {
  id: string;
  name: string;
  created_at: string;
  last_used_at: string | null;
}

export interface ApiWebhook {
  id: string;
  name: string;
  url: string;
  events: string[];
  last_status: string | null;
  last_error: string | null;
}

export interface ApiOperatorOverview {
  users: Array<{ id: string; username: string; operator: boolean; created_at: string }>;
  invites: Array<{ id: string; for_name: string; operator: boolean; expires_at: string }>;
  active_threads: number;
  build: { number: string; commit: string };
  disk: { db_bytes: number };
}
