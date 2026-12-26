import {
  decodeCreationOptions,
  decodeRequestOptions,
  ensureWebAuthn,
  formatWebAuthnError,
  serializeAssertion,
  serializeRegistration,
  type RawChallengeOpts
} from "./webauthn";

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

// ==================== WEBAUTHN FLOWS ====================

export async function webauthnLogin(): Promise<{ user: { username: string; operator: boolean } }> {
  ensureWebAuthn("get");
  const begin = await apiFetch<RawChallengeOpts>("/api/auth/login/begin", { method: "POST" });
  let cred: PublicKeyCredential | null;
  try {
    cred = (await navigator.credentials.get(
      decodeRequestOptions(begin)
    )) as PublicKeyCredential | null;
  } catch (err) {
    throw formatWebAuthnError(err, "get");
  }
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
  ensureWebAuthn("create");
  const begin = await apiFetch<RawChallengeOpts>(`/api/invites/${encodeURIComponent(code)}/begin`, {
    method: "POST",
    body: JSON.stringify({ username })
  });
  let cred: PublicKeyCredential | null;
  try {
    cred = (await navigator.credentials.create(
      decodeCreationOptions(begin)
    )) as PublicKeyCredential | null;
  } catch (err) {
    throw formatWebAuthnError(err, "create");
  }
  if (!cred) throw new Error("Passkey registration was cancelled.");
  return apiFetch(`/api/invites/${encodeURIComponent(code)}/finish`, {
    method: "POST",
    body: JSON.stringify(serializeRegistration(cred))
  });
}

export async function webauthnResetPasskey(
  code: string
): Promise<{ user: { username: string; operator: boolean } }> {
  ensureWebAuthn("create");
  const begin = await apiFetch<RawChallengeOpts>(`/api/resets/${encodeURIComponent(code)}/begin`, {
    method: "POST"
  });
  let cred: PublicKeyCredential | null;
  try {
    cred = (await navigator.credentials.create(
      decodeCreationOptions(begin)
    )) as PublicKeyCredential | null;
  } catch (err) {
    throw formatWebAuthnError(err, "create");
  }
  if (!cred) throw new Error("Passkey registration was cancelled.");
  return apiFetch(`/api/resets/${encodeURIComponent(code)}/finish`, {
    method: "POST",
    body: JSON.stringify(serializeRegistration(cred))
  });
}

export async function webauthnAddPasskey(name: string): Promise<{ ok: boolean }> {
  ensureWebAuthn("create");
  const begin = await apiFetch<RawChallengeOpts>("/api/me/passkeys/begin", {
    method: "POST",
    body: JSON.stringify({ name })
  });
  let cred: PublicKeyCredential | null;
  try {
    cred = (await navigator.credentials.create(
      decodeCreationOptions(begin)
    )) as PublicKeyCredential | null;
  } catch (err) {
    throw formatWebAuthnError(err, "create");
  }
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
  groups?: Array<{
    id: string;
    name: string;
    description: string;
    mode: string;
    member_count: number;
  }>;
}

export interface ApiGroupSummary {
  id: string;
  name: string;
  description: string;
  link: string;
  admin: string;
  mode: "manual" | "mentions" | "all";
}

export interface ApiGroupPost {
  id: number;
  author: string;
  root: number | null;
  body: string;
  created: string;
  in_page?: boolean;
}

export interface ApiGroupsResponse {
  groups: ApiGroupSummary[];
  home: string | null;
  choices: Array<{ id: string; address: string }>;
  members?: string[];
  eligible?: string[];
  posts?: ApiGroupPost[];
  before?: number;
}

export interface ApiOperatorNudgesResponse {
  allowlist: Array<{ host: string; source: "env" | "operator" }>;
  users: Array<{
    id: string;
    username: string;
    allowed_channels: string[];
    destinations: Record<string, { target: string; has_token?: boolean }>;
  }>;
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
  peer_ping_channels?: string[];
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
