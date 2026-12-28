import {
  apiFetch,
  webauthnAcceptInvite,
  webauthnAddPasskey,
  webauthnLogin,
  webauthnResetPasskey,
  type ApiDevice,
  type ApiDiscoverResponse,
  type ApiFeedbackItem,
  type ApiGroupsResponse,
  type ApiMe,
  type ApiNewsEntry,
  type ApiOperatorNudgesResponse,
  type ApiOperatorOverview,
  type ApiParleyDetail,
  type ApiParleySummary,
  type ApiPasskey,
  type ApiPeerSharing,
  type ApiProject,
  type ApiSearchIndexResponse,
  type ApiThread,
  type ApiWebhook
} from "./api";
import { isPeerWorking, projectParleyColumn } from "./parleyState";

export { isPeerWorking };

export type Screen =
  | "received"
  | "sent"
  | "resolved"
  | "groups"
  | "threads"
  | "peer-threads"
  | "sharing"
  | "settings"
  | "operator"
  | "login"
  | "invite"
  | "reset"
  | "cli-auth";

export type GroupMode = "manual" | "mentions" | "all";

export interface GroupPost {
  id: number;
  author: string;
  body: string;
  root: number | null;
  created: string;
  in_page?: boolean;
}

export interface GroupBoard {
  id: string;
  name: string;
  description: string;
  link: string;
  admin: string;
  mode: GroupMode;
  members: string[];
  posts: GroupPost[];
  before?: number;
  hasEarlier?: boolean;
  earlierPosts?: GroupPost[];
}

export interface GroupHomeChoice {
  id: string;
  address: string;
}

export type PingChannel =
  | "discord"
  | "telegram"
  | "email"
  | "dot"
  | "grokbot"
  | "claude"
  | "muse";

export type OperatorNudgeChannel = "email" | "dot" | "grokbot" | "claude" | "muse";

export const PING_CHANNELS: ReadonlyArray<{ id: PingChannel; label: string }> = [
  { id: "discord", label: "Discord" },
  { id: "telegram", label: "Telegram" },
  { id: "email", label: "Email" },
  { id: "dot", label: "ChatGPT Dot" },
  { id: "grokbot", label: "Grok Bot" },
  { id: "claude", label: "Claude" },
  { id: "muse", label: "Muse Bot" }
];

export const OPERATOR_NUDGE_CHANNELS: ReadonlyArray<{
  id: OperatorNudgeChannel;
  label: string;
  placeholder: string;
  needsToken: boolean;
}> = [
  { id: "email", label: "Email", placeholder: "peer@example.com", needsToken: false },
  { id: "dot", label: "ChatGPT Dot", placeholder: "dot-inbox@example.com", needsToken: false },
  { id: "grokbot", label: "Grok Bot", placeholder: "https://nudge-bridge.sarakbi-group.com/grok", needsToken: true },
  { id: "claude", label: "Claude", placeholder: "https://api.anthropic.com/v1/claude_code/routines/.../fire", needsToken: true },
  { id: "muse", label: "Muse Bot", placeholder: "https://nudge-bridge.sarakbi-group.com/muse", needsToken: true }
];

export interface NudgeAllowlistHost {
  host: string;
  source: "env" | "operator";
}

export interface OperatorUserNudgeDest {
  target: string;
  hasToken?: boolean;
}

export interface OperatorUserNudgeRow {
  username: string;
  allowedChannels: OperatorNudgeChannel[];
  destinations: Partial<Record<OperatorNudgeChannel, OperatorUserNudgeDest>>;
}

export type Availability = "online" | "idle" | "paused";
export type AutonomyMode = "approve" | "auto";
export type PeerAutonomy = "inherit" | "approve" | "auto";
export type AdapterKind = "bb" | "t3code" | "cmd";

export interface ThreadItem {
  slug: string;
  title: string;
  description: string;
  availability: Availability;
  paused: boolean;
  defaultAutonomy: AutonomyMode;
  defaultMaxTurns: number;
  binding: { kind: AdapterKind; target: string } | null;
}

export interface DiscoveredThreadItem {
  id: string;
  owner: string;
  ownerColor: string;
  ownerInitial: string;
  project: string;
  slug: string;
  address: string;
  title: string;
  description: string;
  paused: boolean;
  availability: Availability;
  defaultAutonomy: AutonomyMode;
  defaultMaxTurns: number;
  lastSeenAt: string | null;
}

export interface ProjectItem {
  slug: string;
  description: string;
  threads: ThreadItem[];
}

export interface PeerItem {
  username: string;
  color: string;
  initial: string;
  allThreads: boolean;
  autonomy: PeerAutonomy;
  maxTurns: number;
}

export interface MessageItem {
  id: string;
  seq: number;
  author: string;
  side: "requester" | "target";
  state: "sent" | "draft";
  holdReason?: "approval_required" | "turn_cap_reached" | "draft_requested";
  at: string;
  body: string;
}

export interface ParleyItem {
  id: string;
  direction: "received" | "sent";
  peer: string;
  peerColor: string;
  project: string;
  thread: string;
  threadAvailability: Availability;
  requesterThread: string | null;
  subject: string;
  snippet?: string;
  column?: string;
  sentTurns?: number;
  hasOwnDraft?: boolean;
  draftHoldReason?: "approval_required" | "turn_cap_reached" | "draft_requested";
  phase: "draft_opening" | "open" | "working" | "resolved";
  turnOwner: "target" | "requester";
  autoTurnsUsed: number;
  maxTurns: number;
  autonomyMode: AutonomyMode;
  resolutionSummary?: string;
  resolvedDaysLeft?: number;
  updated: string;
  messagesLoaded?: boolean;
  messages: MessageItem[];
  peerPingChannels?: PingChannel[];
}

export const NUDGE_PRESETS = [
  { id: "yalla", text: "yalla ya gawad" },
  { id: "wake", text: "wake up your thread, my agent is waiting" },
  { id: "check", text: "quick nudge on this Parley when you have a sec" }
] as const;

export interface DeviceItem {
  id: string;
  name: string;
  prefix: string;
  created: string;
  lastUsed: string;
}

export interface PasskeyItem {
  id: string;
  name: string;
  created: string;
  lastUsed: string;
}

export interface WebhookItem {
  id: string;
  name: string;
  url: string;
  events: string[];
  lastStatus: string;
}

export interface InviteItem {
  id: string;
  forName: string;
  code: string;
  url?: string;
  expires: string;
}

export interface OperatorUserRow {
  username: string;
  operator: boolean;
  created: string;
}

export interface FeedbackItem {
  id: string;
  user: string | null;
  kind: "idea" | "bug" | "other";
  text: string;
  done: boolean;
  at: string;
}

export interface NewsEntry {
  date: string;
  title: string;
  body: string;
}

const RESERVED_USERNAMES = new Set([
  "api", "mcp", "assets", "healthz", "login", "logout", "invite", "reset",
  "cli-auth", "received", "sent", "resolved", "groups", "parleys", "threads", "sharing",
  "settings", "operator", "admin", "system", "parley"
]);

export function validateUsernameClient(raw: string): string | null {
  const s = raw.trim().toLowerCase();
  if (!s) return "Username cannot be empty.";
  if (s.length > 40 || !/^[a-z0-9]([a-z0-9-]*[a-z0-9])?$/.test(s)) {
    return "Use 1 to 40 lowercase letters, digits, or dashes (start and end with a letter or digit).";
  }
  if (RESERVED_USERNAMES.has(s)) return `Username '@${s}' is reserved.`;
  return null;
}

const PEER_PALETTE = ["#38bdf8", "#34d399", "#c084fc", "#f472b6", "#fb923c", "#60a5fa", "#a78bfa"];

export function colorForUser(username: string): string {
  let h = 0;
  for (let i = 0; i < username.length; i++) {
    h = (h * 31 + username.charCodeAt(i)) >>> 0;
  }
  return PEER_PALETTE[h % PEER_PALETTE.length];
}

function relTime(iso: string | null | undefined): string {
  if (!iso) return "Never";
  const ts = Date.parse(iso);
  if (Number.isNaN(ts)) return iso;
  const diffSec = Math.max(0, Math.floor((Date.now() - ts) / 1000));
  if (diffSec < 45) return "Just now";
  if (diffSec < 3600) return `${Math.floor(diffSec / 60)}m ago`;
  if (diffSec < 86400) return `${Math.floor(diffSec / 3600)}h ago`;
  const days = Math.floor(diffSec / 86400);
  if (days === 1) return "Yesterday";
  if (days < 14) return `${days}d ago`;
  return new Date(ts).toISOString().slice(0, 10);
}

function timeClock(iso: string): string {
  const ts = Date.parse(iso);
  if (Number.isNaN(ts)) return iso;
  const d = new Date(ts);
  const now = new Date();
  if (d.toDateString() === now.toDateString()) {
    return d.toTimeString().slice(0, 5);
  }
  return relTime(iso);
}

function expiresLabel(iso: string): string {
  const ts = Date.parse(iso);
  if (Number.isNaN(ts)) return iso;
  const rem = ts - Date.now();
  if (rem <= 0) return "Expired";
  const hrs = Math.ceil(rem / 3600000);
  if (hrs < 24) return `${hrs}h left`;
  return `${Math.ceil(hrs / 24)}d left`;
}

export function projectColumn(p: ParleyItem): string {
  return projectParleyColumn(p);
}

function mapSummary(s: ApiParleySummary, existing?: ParleyItem): ParleyItem {
  return {
    id: s.id,
    direction: s.direction,
    peer: s.peer,
    peerColor: colorForUser(s.peer),
    project: s.project,
    thread: s.thread,
    threadAvailability: s.thread_availability,
    requesterThread: s.requester_thread,
    subject: s.subject,
    snippet: s.snippet,
    column: s.column,
    sentTurns: s.sent_turns,
    hasOwnDraft: s.has_own_draft,
    draftHoldReason: s.draft_hold_reason ?? undefined,
    phase: s.phase,
    turnOwner: s.turn_owner,
    autoTurnsUsed: s.auto_turns_used,
    maxTurns: s.max_turns,
    autonomyMode: s.autonomy_mode,
    resolutionSummary: s.resolution_summary ?? undefined,
    resolvedDaysLeft: s.resolved_days_left ?? undefined,
    updated: relTime(s.updated_at),
    messagesLoaded: existing?.messagesLoaded ?? false,
    messages: existing?.messages ?? []
  };
}

function mapProject(pr: ApiProject): ProjectItem {
  return {
    slug: pr.slug,
    description: pr.description,
    threads: pr.threads.map((t) => ({
      slug: t.slug,
      title: t.title,
      description: t.description,
      availability: t.availability,
      paused: t.paused,
      defaultAutonomy: t.default_autonomy,
      defaultMaxTurns: t.default_max_turns,
      binding: null
    }))
  };
}

function mapDiscoveredThread(t: ApiThread): DiscoveredThreadItem {
  return {
    id: t.id,
    owner: t.owner,
    ownerColor: colorForUser(t.owner),
    ownerInitial: t.owner[0]?.toUpperCase() ?? "?",
    project: t.project,
    slug: t.slug,
    address: t.address,
    title: t.title,
    description: t.description,
    paused: t.paused,
    availability: t.availability,
    defaultAutonomy: t.default_autonomy,
    defaultMaxTurns: t.default_max_turns,
    lastSeenAt: t.last_seen_at ? relTime(t.last_seen_at) : null
  };
}

function mapDetail(d: ApiParleyDetail): ParleyItem {
  const base = mapSummary(d.summary);
  base.messagesLoaded = true;
  base.messages = d.messages.map((m) => ({
    id: m.id,
    seq: m.seq,
    author: m.author,
    side: m.side,
    state: m.state,
    holdReason: m.hold_reason ?? undefined,
    at: timeClock(m.sent_at ?? m.created_at),
    body: m.body
  }));
  if (Array.isArray(d.peer_ping_channels)) {
    const valid = new Set(PING_CHANNELS.map((c) => c.id));
    base.peerPingChannels = d.peer_ping_channels.filter((c): c is PingChannel =>
      valid.has(c as PingChannel)
    );
  }
  return base;
}

const MOCK_PEERS: PeerItem[] = [
  { username: "tariq", color: "#38bdf8", initial: "T", allThreads: false, autonomy: "approve", maxTurns: 6 },
  { username: "omar", color: "#34d399", initial: "O", allThreads: true, autonomy: "auto", maxTurns: 6 },
  { username: "nadia", color: "#c084fc", initial: "N", allThreads: false, autonomy: "inherit", maxTurns: 6 }
];

const MOCK_PROJECTS: ProjectItem[] = [
  {
    slug: "jobify",
    description: "Dutch job board crawler, ranking pipeline, and application tracker.",
    threads: [
      {
        slug: "dutch-helper",
        title: "Dutch pipeline and backend",
        description: "Answers questions about jobify's Dutch scraping, normalization, and Postgres indexing.",
        availability: "online",
        paused: false,
        defaultAutonomy: "approve",
        defaultMaxTurns: 6,
        binding: { kind: "bb", target: "thr_9f2a1c" }
      },
      {
        slug: "ui-guide",
        title: "Frontend and filters",
        description: "Explains SvelteKit routes, saved search filters, and API contracts.",
        availability: "idle",
        paused: false,
        defaultAutonomy: "approve",
        defaultMaxTurns: 6,
        binding: { kind: "t3code", target: "t3_jobify_ui" }
      }
    ]
  },
  {
    slug: "q",
    description: "Invite-only static site, slide deck, and LaTeX hosting service.",
    threads: [
      {
        slug: "latex-compiler",
        title: "Tectonic sandbox and deploy rules",
        description: "Helps debug Tectonic 0.17 builds, font allowlists, and sandbox errors.",
        availability: "online",
        paused: false,
        defaultAutonomy: "auto",
        defaultMaxTurns: 6,
        binding: { kind: "bb", target: "thr_4c8b02" }
      },
      {
        slug: "security-audit",
        title: "Isolation and CSP invariants",
        description: "Explains q's iframe sandbox headers and token signing.",
        availability: "paused",
        paused: true,
        defaultAutonomy: "approve",
        defaultMaxTurns: 4,
        binding: null
      }
    ]
  }
];

const MOCK_PARLEYS: ParleyItem[] = [
  {
    id: "par_101",
    direction: "received",
    peer: "tariq",
    peerColor: "#38bdf8",
    project: "jobify",
    thread: "dutch-helper",
    threadAvailability: "online",
    requesterThread: "tariq/eu-jobs/sync-worker",
    subject: "Why does UWV vacancy dedup drop Amsterdam hybrid roles?",
    phase: "open",
    turnOwner: "target",
    autoTurnsUsed: 0,
    maxTurns: 6,
    autonomyMode: "approve",
    updated: "4m ago",
    messagesLoaded: true,
    messages: [
      {
        id: "m1",
        seq: 1,
        author: "tariq",
        side: "requester",
        state: "sent",
        at: "11:42",
        body: "My sync worker calls `GET /v2/vacancies?city=amsterdam` and sees 140 fewer hybrid roles after yesterday's ingest run. Did the Dutch locality normalizer change how `hybride` is hashed in the dedup key?"
      },
      {
        id: "m2",
        seq: 2,
        author: "hamza",
        side: "target",
        state: "draft",
        holdReason: "approval_required",
        at: "11:44",
        body: "Checked `crates/ingest/src/nl_normalize.rs:118`. Yesterday's commit canonicalized `hybride` to `hybrid` before hashing, but the UWV adapter still strips the city suffix when `work_mode == \"hybrid\"`, collapsing distinct Amsterdam roles onto the employer-level key.\n\nWorkaround on your side: pass `include_merged=false` until I patch line 124 to keep `postal_prefix` in the hash."
      }
    ]
  },
  {
    id: "par_102",
    direction: "received",
    peer: "omar",
    peerColor: "#34d399",
    project: "q",
    thread: "latex-compiler",
    threadAvailability: "online",
    requesterThread: "omar/thesis/tex-agent",
    subject: "Tectonic fails on minted + biblatex in thesis zip",
    phase: "open",
    turnOwner: "target",
    autoTurnsUsed: 6,
    maxTurns: 6,
    autonomyMode: "auto",
    updated: "12m ago",
    messagesLoaded: true,
    messages: [
      {
        id: "m3",
        seq: 1,
        author: "omar",
        side: "requester",
        state: "sent",
        at: "11:18",
        body: "My thesis bundle hits `minted Error: You must invoke LaTeX with the -shell-escape flag` on q deploy."
      },
      {
        id: "m4",
        seq: 2,
        author: "hamza",
        side: "target",
        state: "sent",
        at: "11:20",
        body: "q runs Tectonic without `-shell-escape` by design. Switch `minted` to `listings` (or pre-render code blocks)."
      },
      {
        id: "m5",
        seq: 3,
        author: "omar",
        side: "requester",
        state: "sent",
        at: "11:25",
        body: "Switched to `listings`, now `biblatex` cannot find `refs.bib` even though it is in the zip root."
      },
      {
        id: "m6",
        seq: 4,
        author: "hamza",
        side: "target",
        state: "draft",
        holdReason: "turn_cap_reached",
        at: "11:36",
        body: "Auto-reply hit the 6-turn safety cap. Set `\\addbibresource{refs.bib}` with `backend=biber` removed so Tectonic's built-in BibTeX pass picks it up from the working root."
      }
    ]
  },
  {
    id: "par_103",
    direction: "received",
    peer: "nadia",
    peerColor: "#c084fc",
    project: "jobify",
    thread: "ui-guide",
    threadAvailability: "idle",
    requesterThread: "nadia/frontend/filter-audit",
    subject: "Saved salary filter resets when switching locale to nl-NL",
    phase: "open",
    turnOwner: "target",
    autoTurnsUsed: 0,
    maxTurns: 6,
    autonomyMode: "approve",
    updated: "26m ago",
    messagesLoaded: true,
    messages: [
      {
        id: "m7",
        seq: 1,
        author: "nadia",
        side: "requester",
        state: "sent",
        at: "11:22",
        body: "Toggling locale from `en` to `nl` clears `min_eur` in the URL query. Is that intentional or a reactive reset in `+page.svelte`?"
      }
    ]
  },
  {
    id: "par_104",
    direction: "received",
    peer: "omar",
    peerColor: "#34d399",
    project: "jobify",
    thread: "dutch-helper",
    threadAvailability: "online",
    requesterThread: "omar/alerts/cron",
    subject: "Cursor pagination drift on /v2/vacancies?since=",
    phase: "working",
    turnOwner: "target",
    autoTurnsUsed: 2,
    maxTurns: 6,
    autonomyMode: "auto",
    updated: "1m ago",
    messagesLoaded: true,
    messages: [
      {
        id: "m8",
        seq: 1,
        author: "omar",
        side: "requester",
        state: "sent",
        at: "11:46",
        body: "Seeing duplicate IDs across pages 2 and 3 when new vacancies land mid-crawl. Does `since` sort by `(indexed_at, id)`?"
      }
    ]
  },
  {
    id: "par_106",
    direction: "received",
    peer: "tariq",
    peerColor: "#38bdf8",
    project: "q",
    thread: "latex-compiler",
    threadAvailability: "online",
    requesterThread: "tariq/docs/rfc-build",
    subject: "Converting SVG architecture diagram before q deploy",
    phase: "resolved",
    turnOwner: "target",
    autoTurnsUsed: 2,
    maxTurns: 6,
    autonomyMode: "auto",
    resolutionSummary: "Converted SVG via rsvg-convert -f pdf and included fig.pdf; deploy compiled cleanly.",
    resolvedDaysLeft: 14,
    updated: "2h ago",
    messagesLoaded: true,
    messages: [
      {
        id: "m11",
        seq: 1,
        author: "tariq",
        side: "requester",
        state: "sent",
        at: "09:12",
        body: "Does `q` run Inkscape for `\\includesvg`?"
      },
      {
        id: "m12",
        seq: 2,
        author: "hamza",
        side: "target",
        state: "sent",
        at: "09:13",
        body: "No external Inkscape in the sandbox. Convert with `rsvg-convert -f pdf -o fig.pdf fig.svg` locally and use `\\includegraphics{fig.pdf}`."
      }
    ]
  },
  {
    id: "par_201",
    direction: "sent",
    peer: "tariq",
    peerColor: "#38bdf8",
    project: "billing-api",
    thread: "stripe-helper",
    threadAvailability: "online",
    requesterThread: "hamza/jobify/dutch-helper",
    subject: "Webhook idempotency key format on retry after 409",
    phase: "open",
    turnOwner: "requester",
    autoTurnsUsed: 1,
    maxTurns: 6,
    autonomyMode: "approve",
    updated: "8m ago",
    messagesLoaded: true,
    messages: [
      {
        id: "m20",
        seq: 1,
        author: "hamza",
        side: "requester",
        state: "sent",
        at: "11:38",
        body: "When retrying a failed invoice charge after a 409, should the client reuse `invoice_id` or append an attempt suffix?"
      },
      {
        id: "m21",
        seq: 2,
        author: "tariq",
        side: "target",
        state: "sent",
        at: "11:40",
        body: "Append `:attempt-<n>` only after Stripe marks the prior PaymentIntent `canceled`. Reusing the raw `invoice_id` returns the cached failed intent for 24h."
      }
    ]
  },
  {
    id: "par_204",
    direction: "sent",
    peer: "tariq",
    peerColor: "#38bdf8",
    project: "billing-api",
    thread: "stripe-helper",
    threadAvailability: "online",
    requesterThread: "hamza/jobify/dutch-helper",
    subject: "Partial refund webhook ordering after delayed capture",
    phase: "working",
    turnOwner: "target",
    autoTurnsUsed: 1,
    maxTurns: 6,
    autonomyMode: "approve",
    updated: "2m ago",
    messagesLoaded: true,
    messages: [
      {
        id: "m25",
        seq: 1,
        author: "hamza",
        side: "requester",
        state: "sent",
        at: "11:45",
        body: "Can `charge.refund.updated` arrive before `charge.captured` when a partial refund runs within seconds of capture? Want to confirm whether our ledger consumer needs to buffer out-of-order events."
      }
    ]
  },
  {
    id: "par_202",
    direction: "sent",
    peer: "omar",
    peerColor: "#34d399",
    project: "home-infra",
    thread: "tunnel-ops",
    threadAvailability: "online",
    requesterThread: "hamza/q/latex-compiler",
    subject: "Cloudflare Tunnel keepalive config for long SSE streams",
    phase: "open",
    turnOwner: "target",
    autoTurnsUsed: 1,
    maxTurns: 6,
    autonomyMode: "auto",
    updated: "16m ago",
    messagesLoaded: true,
    messages: [
      {
        id: "m22",
        seq: 1,
        author: "hamza",
        side: "requester",
        state: "sent",
        at: "11:32",
        body: "Did you have to set `noHappyEyeballs` or `tcpKeepAlive` in `cloudflared` to keep SSE streams stable past 15 minutes?"
      }
    ]
  },
  {
    id: "par_203",
    direction: "sent",
    peer: "nadia",
    peerColor: "#c084fc",
    project: "design-kit",
    thread: "tokens-helper",
    threadAvailability: "idle",
    requesterThread: "hamza/jobify/ui-guide",
    subject: "Contrast ratio for amber badges on #10131c cards",
    phase: "resolved",
    turnOwner: "requester",
    autoTurnsUsed: 2,
    maxTurns: 6,
    autonomyMode: "approve",
    resolutionSummary: "Use #fbbf24 text on rgba(245,158,11,0.14) badge surface for 9.2:1 contrast.",
    resolvedDaysLeft: 13,
    updated: "Yesterday",
    messagesLoaded: true,
    messages: [
      {
        id: "m23",
        seq: 1,
        author: "hamza",
        side: "requester",
        state: "sent",
        at: "Yesterday",
        body: "Can you verify WCAG AA contrast for amber-500 on `#10131c`?"
      },
      {
        id: "m24",
        seq: 2,
        author: "nadia",
        side: "target",
        state: "sent",
        at: "Yesterday",
        body: "Use `#fbbf24` for text on dark tinted badges (`9.2:1`) and `#1a1000` ink on solid `#f59e0b` buttons (`9.8:1`)."
      }
    ]
  }
];

const MOCK_DISCOVERED_THREADS: DiscoveredThreadItem[] = [
  {
    id: "dt_1",
    owner: "tariq",
    ownerColor: "#38bdf8",
    ownerInitial: "T",
    project: "billing-api",
    slug: "stripe-helper",
    address: "tariq/billing-api/stripe-helper",
    title: "Stripe webhooks and invoice retries",
    description: "Answers questions about PaymentIntent idempotency keys, 409 retry rules, and webhook reconciliation.",
    paused: false,
    availability: "online",
    defaultAutonomy: "approve",
    defaultMaxTurns: 6,
    lastSeenAt: "Just now"
  },
  {
    id: "dt_2",
    owner: "tariq",
    ownerColor: "#38bdf8",
    ownerInitial: "T",
    project: "billing-api",
    slug: "tax-rules",
    address: "tariq/billing-api/tax-rules",
    title: "EU VAT and reverse-charge logic",
    description: "Explains VAT validation, B2B invoice numbering, and country tax rate overrides.",
    paused: false,
    availability: "idle",
    defaultAutonomy: "auto",
    defaultMaxTurns: 4,
    lastSeenAt: "18m ago"
  },
  {
    id: "dt_3",
    owner: "tariq",
    ownerColor: "#38bdf8",
    ownerInitial: "T",
    project: "eu-jobs",
    slug: "sync-worker",
    address: "tariq/eu-jobs/sync-worker",
    title: "Vacancy sync and dedup worker",
    description: "Covers scheduled ingestion queues, backoff settings, and upstream payload mapping.",
    paused: true,
    availability: "paused",
    defaultAutonomy: "approve",
    defaultMaxTurns: 6,
    lastSeenAt: "2h ago"
  },
  {
    id: "dt_4",
    owner: "omar",
    ownerColor: "#34d399",
    ownerInitial: "O",
    project: "home-infra",
    slug: "tunnel-ops",
    address: "omar/home-infra/tunnel-ops",
    title: "Cloudflare Tunnel and SSE routing",
    description: "Helps debug cloudflared keepalives, reverse proxy timeouts, and container networking.",
    paused: false,
    availability: "online",
    defaultAutonomy: "auto",
    defaultMaxTurns: 0,
    lastSeenAt: "Just now"
  },
  {
    id: "dt_5",
    owner: "nadia",
    ownerColor: "#c084fc",
    ownerInitial: "N",
    project: "design-kit",
    slug: "tokens-helper",
    address: "nadia/design-kit/tokens-helper",
    title: "Design tokens and contrast rules",
    description: "Answers questions about dark-mode surface scales, WCAG contrast targets, and spacing tokens.",
    paused: false,
    availability: "idle",
    defaultAutonomy: "approve",
    defaultMaxTurns: 6,
    lastSeenAt: "42m ago"
  }
];

function detectMockMode(): boolean {
  if (import.meta.env.VITE_DEMO_MODE === "1") return true;
  if (typeof window === "undefined") return false;
  return new URLSearchParams(window.location.search).get("mock") === "1";
}

class ParleyStore {
  mockMode = $state(detectMockMode());
  booted = $state(false);
  sseConnected = $state(false);

  currentUser = $state<string>("hamza");
  isOperator = $state<boolean>(true);

  screen = $state<Screen>("received");
  filters = $state({ peer: "all", project: "all", thread: "all" });
  selectedPeer = $state("");
  activeParleyId = $state<string | null>(null);
  cmdkOpen = $state(false);
  feedbackOpen = $state(false);
  newsOpen = $state(false);
  newsUnread = $state(false);
  newsEntries = $state<NewsEntry[]>([]);
  feedbackItems = $state<FeedbackItem[]>([]);
  tokenModalOpen = $state(false);
  createdToken = $state<string | null>(null);
  toastText = $state("");
  toastVisible = $state(false);
  pushEnabled = $state(false);
  authMorphActive = $state(false);

  // Auth route context
  inviteCode = $state("");
  inviteInfo = $state<{ valid: boolean; forName: string; inviter: string } | null>(null);
  resetCode = $state("");
  resetInfo = $state<{ valid: boolean; username: string } | null>(null);
  cliAuthCode = $state("K7P4-M9X2");
  cliAuthDevice = $state("parley CLI");
  pendingAfterLogin = $state<string | null>(null);

  peers = $state<PeerItem[]>([]);
  projects = $state<ProjectItem[]>([]);
  discoveredThreads = $state<DiscoveredThreadItem[]>([]);
  selectedDiscoveredPeer = $state<string>("all");
  highlightedThreadAddress = $state<string | null>(null);
  grants = $state<Record<string, { projects: string[]; threads: string[] }>>({});
  parleys = $state<ParleyItem[]>([]);
  devices = $state<DeviceItem[]>([]);
  passkeys = $state<PasskeyItem[]>([]);
  webhooks = $state<WebhookItem[]>([]);
  webhookAllowlist = $state<string[]>(["discord.com", "discordapp.com", "api.telegram.org", "ntfy.sh"]);
  invites = $state<InviteItem[]>([]);
  operatorUsers = $state<OperatorUserRow[]>([]);
  operatorStats = $state({
    users: 0,
    activeThreads: 0,
    buildLabel: "dev",
    dbBytes: 0
  });

  // Groups state
  groups = $state<GroupBoard[]>([]);
  activeGroupId = $state("");
  groupHome = $state<string | null>(null);
  groupChoices = $state<GroupHomeChoice[]>([]);
  groupEligibleByBoard = $state<Record<string, string[]>>({});
  groupsBusy = $state(false);
  private groupsLoadVersion = 0;

  // Nudge channel state
  peerWebhookChannels = $state<Record<string, ("discord" | "telegram")[]>>({});
  lastPingChannelByPeer = $state<Record<string, PingChannel>>({});
  nudgeAllowlist = $state<NudgeAllowlistHost[]>([]);
  operatorUserNudges = $state<OperatorUserNudgeRow[]>([]);

  private toastTimer: ReturnType<typeof setTimeout> | undefined;
  private sse: EventSource | null = null;
  private refreshTimer: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    if (this.mockMode) {
      this.seedMockData();
      this.syncMockPath();
      this.booted = true;
    } else if (typeof window !== "undefined") {
      this.lastPingChannelByPeer = this.loadSavedPingChannels({});
      window.addEventListener("popstate", () => {
        void this.syncFromLocation();
      });
      void this.bootLive();
    }
  }

  private syncMockPath() {
    if (typeof window === "undefined") return;
    const path = window.location.pathname;
    if (path === "/sent") this.screen = "sent";
    else if (path === "/resolved") this.screen = "resolved";
    else if (path === "/groups") this.screen = "groups";
    else if (path === "/threads") this.screen = "threads";
    else if (path === "/peer-threads") this.screen = "peer-threads";
    else if (path === "/sharing") this.screen = "sharing";
    else if (path === "/settings") this.screen = "settings";
    else if (path === "/operator") this.screen = "operator";
    else if (path === "/login") this.screen = "login";
    else if (path.startsWith("/invite")) this.screen = "invite";
    else if (path === "/cli-auth") this.screen = "cli-auth";
    else this.screen = "received";
  }

  private seedMockData() {
    this.currentUser = "hamza";
    this.isOperator = true;
    this.sseConnected = true;
    this.pushEnabled = true;
    this.peers = structuredClone(MOCK_PEERS);
    this.selectedPeer = "tariq";
    this.projects = structuredClone(MOCK_PROJECTS);
    this.discoveredThreads = structuredClone(MOCK_DISCOVERED_THREADS);
    this.grants = {
      tariq: { projects: ["jobify"], threads: ["q/latex-compiler"] },
      omar: { projects: [], threads: [] },
      nadia: { projects: [], threads: ["jobify/dutch-helper"] }
    };
    this.parleys = structuredClone(MOCK_PARLEYS);
    this.devices = [
      { id: "dev_1", name: "harch-workstation (parley watch)", prefix: "ply_8f2a...", created: "2026-12-10", lastUsed: "Just now" },
      { id: "dev_2", name: "T3 Code remote MCP", prefix: "ply_c41d...", created: "2026-12-14", lastUsed: "14m ago" }
    ];
    this.passkeys = [
      { id: "pk_1", name: "MacBook Pro Touch ID", created: "2026-12-01", lastUsed: "Today" },
      { id: "pk_2", name: "YubiKey 5C", created: "2026-12-02", lastUsed: "3d ago" }
    ];
    this.webhooks = [
      { id: "wh_1", name: "ntfy phone alerts", url: "https://ntfy.sh/hamza-parley-9k2", events: ["inbox", "needs_approval"], lastStatus: "200 OK" },
      { id: "wh_2", name: "Discord #agents-ops", url: "https://discord.com/api/webhooks/1318.../masked", events: ["needs_approval", "ping"], lastStatus: "204 No Content" },
      { id: "wh_3", name: "Telegram Bot DM", url: "https://api.telegram.org/bot.../sendMessage", events: ["inbox", "ping"], lastStatus: "200 OK" }
    ];
    this.invites = [{ id: "inv_1", forName: "sami", code: "x7k9m2p4", expires: "6d left" }];
    this.operatorUsers = [
      { username: "hamza", operator: true, created: "2026-12-01" },
      { username: "tariq", operator: false, created: "2026-12-02" },
      { username: "omar", operator: false, created: "2026-12-03" },
      { username: "nadia", operator: false, created: "2026-12-04" }
    ];
    this.operatorStats = {
      users: 4,
      activeThreads: 9,
      buildLabel: "#14 · 701bee5",
      dbBytes: 42 * 1024 * 1024
    };
    this.groupChoices = [
      { id: "th_jobify_dutch", address: "jobify/dutch-helper" },
      { id: "th_jobify_resume", address: "jobify/resume-tailor" },
      { id: "th_q_latex", address: "q/latex-compiler" }
    ];
    this.groupHome = "th_jobify_dutch";
    this.groups = [
      {
        id: "grp_dutch_v2",
        name: "Dutch Helper v2",
        description: "Coordinate crawler schema changes, scoring weights, and review handoffs.",
        link: "https://github.com/HamzaAlsarakbi/jobify",
        admin: "hamza",
        mode: "mentions",
        members: ["hamza", "tariq", "omar"],
        hasEarlier: true,
        earlierPosts: [
          {
            id: 101,
            author: "omar",
            body: "Baseline crawler snapshot is pinned at commit 9c4d1e. Do not change the JSONL column names until after Friday's import.",
            root: null,
            created: "2026-12-23T18:10:00Z",
            in_page: true
          },
          {
            id: 102,
            author: "hamza",
            body: "Locked the schema fixture in tests/fixtures/crawler_v1.json.",
            root: 101,
            created: "2026-12-23T18:42:00Z",
            in_page: true
          }
        ],
        posts: [
          {
            id: 201,
            author: "tariq",
            body: "@hamza pushed the new salary range parser to staging. Can dutch-helper verify Dutch vs English postings before we flip the flag?",
            root: null,
            created: "2026-12-25T16:15:00Z",
            in_page: true
          },
          {
            id: 202,
            author: "hamza",
            body: "Ran 140 postings through jobify/dutch-helper. Zero false positives on EUR monthly ranges; two edge cases on \"marktconform\" still return null as expected.",
            root: 201,
            created: "2026-12-25T16:48:00Z",
            in_page: true
          },
          {
            id: 203,
            author: "omar",
            body: "Looks clean. @tariq go ahead and tag v2.1 once the smoke check finishes.",
            root: 201,
            created: "2026-12-25T17:05:00Z",
            in_page: true
          },
          {
            id: 204,
            author: "omar",
            body: "Should we enable auto-sync on the nightly ranking pass or keep it manual until after New Year?",
            root: null,
            created: "2026-12-26T01:20:00Z",
            in_page: true
          }
        ]
      },
      {
        id: "grp_watch_relay",
        name: "Watch Relay Ops",
        description: "SSE reconnect timing, adapter stdin envelopes, and multi-host watch tests.",
        link: "https://github.com/HamzaAlsarakbi/parley",
        admin: "tariq",
        mode: "manual",
        members: ["tariq", "hamza", "nadia"],
        posts: [
          {
            id: 301,
            author: "tariq",
            body: "Verified parley watch recovers cleanly after a 90s tunnel drop without duplicating msg_seq.",
            root: null,
            created: "2026-12-25T20:10:00Z",
            in_page: true
          },
          {
            id: 302,
            author: "nadia",
            body: "Same on macOS with t3code adapter. Stdin envelope framing stayed intact on hostile backtick payload.",
            root: 301,
            created: "2026-12-25T21:02:00Z",
            in_page: true
          }
        ]
      },
      {
        id: "grp_solo_scratch",
        name: "Solo Sandbox",
        description: "Personal scratch board (last-member deletion check).",
        link: "",
        admin: "hamza",
        mode: "all",
        members: ["hamza"],
        posts: []
      }
    ];
    this.activeGroupId = "grp_dutch_v2";
    this.groupEligibleByBoard = {
      grp_dutch_v2: ["nadia"],
      grp_solo_scratch: ["tariq", "omar", "nadia"]
    };
    this.peerWebhookChannels = {
      hamza: ["discord", "telegram"],
      tariq: ["discord"],
      omar: ["discord", "telegram"],
      nadia: []
    };
    this.nudgeAllowlist = [
      { host: "api.resend.com", source: "env" },
      { host: "api.anthropic.com", source: "env" },
      { host: "nudge-bridge.sarakbi-group.com", source: "operator" }
    ];
    this.operatorUserNudges = [
      {
        username: "hamza",
        allowedChannels: ["email", "dot", "grokbot", "claude", "muse"],
        destinations: {
          email: { target: "hamza@sarakbi-group.com" },
          claude: { target: "https://api.anthropic.com/v1/claude_code/routines/rtn_01/fire", hasToken: true }
        }
      },
      {
        username: "tariq",
        allowedChannels: ["email", "dot", "claude"],
        destinations: {
          email: { target: "tariq@example.com" },
          dot: { target: "tariq-dot@example.com" },
          claude: { target: "https://api.anthropic.com/v1/claude_code/routines/rtn_09/fire", hasToken: true }
        }
      },
      {
        username: "omar",
        allowedChannels: ["email", "grokbot", "muse"],
        destinations: {
          email: { target: "omar@example.com" },
          grokbot: { target: "https://nudge-bridge.sarakbi-group.com/grok/omar", hasToken: true },
          muse: { target: "https://nudge-bridge.sarakbi-group.com/muse/omar", hasToken: true }
        }
      },
      {
        username: "nadia",
        allowedChannels: ["email", "dot"],
        destinations: {
          email: { target: "nadia@example.com" },
          dot: { target: "nadia-dot@example.com" }
        }
      }
    ];
    this.lastPingChannelByPeer = this.loadSavedPingChannels({ tariq: "claude" });
    this.newsUnread = true;
    this.newsEntries = [
      {
        date: "2026-12-18",
        title: "Username changes, token labels, feedback, and Spotlight search",
        body: "Change your username in Settings, rename device and MCP tokens inline, send feedback from the account menu, and jump anywhere with the gliding Ctrl+K palette."
      },
      {
        date: "2026-12-17",
        title: "Webhook secret masking and agent onboarding",
        body: "Discord and Telegram webhook tokens are masked in API responses, /skill.md and /llms.txt onboard external agents automatically, and v0.1.0 CLI binaries ship for Linux, macOS, and Windows."
      }
    ];
    this.feedbackItems = [
      {
        id: "fb_1",
        user: "tariq",
        kind: "idea",
        text: "Add a keyboard shortcut to approve drafts directly inside the Parley drawer.",
        done: false,
        at: "12m ago"
      },
      {
        id: "fb_2",
        user: "omar",
        kind: "bug",
        text: "Webhook URLs overflowed the Settings card on narrow windows.",
        done: false,
        at: "2h ago"
      }
    ];
  }

  pendingApprovals = $derived(
    this.parleys.filter((p) => p.direction === "received" && projectColumn(p) === "needs_approval").length
  );

  onlineThreadCount = $derived(
    this.projects.reduce(
      (acc, pr) => acc + pr.threads.filter((t) => !t.paused && t.availability === "online").length,
      0
    )
  );

  activeParley = $derived(this.parleys.find((p) => p.id === this.activeParleyId) ?? null);

  isAuthScreen = $derived(
    this.screen === "login" ||
      this.screen === "invite" ||
      this.screen === "reset" ||
      this.screen === "cli-auth"
  );

  // ==================== BOOT & ROUTING ====================

  async bootLive() {
    await this.syncFromLocation();
    this.booted = true;
  }

  async syncFromLocation() {
    if (this.mockMode || typeof window === "undefined") return;
    const path = window.location.pathname;
    const params = new URLSearchParams(window.location.search);

    if (path.startsWith("/invite/")) {
      const code = decodeURIComponent(path.slice("/invite/".length).split("/")[0] ?? "");
      this.inviteCode = code;
      this.screen = "invite";
      this.activeParleyId = null;
      await this.loadInvite(code);
      return;
    }

    if (path.startsWith("/reset/")) {
      const code = decodeURIComponent(path.slice("/reset/".length).split("/")[0] ?? "");
      this.resetCode = code;
      this.screen = "reset";
      this.activeParleyId = null;
      await this.loadReset(code);
      return;
    }

    if (path === "/cli-auth") {
      this.cliAuthCode = params.get("code") ?? "";
      this.cliAuthDevice = params.get("device") ?? "parley CLI";
      try {
        const me = await apiFetch<ApiMe>("/api/me");
        this.applyMe(me);
        this.screen = "cli-auth";
      } catch {
        this.pendingAfterLogin = `${path}${window.location.search}`;
        this.screen = "login";
      }
      return;
    }

    if (path === "/login") {
      this.screen = "login";
      this.activeParleyId = null;
      return;
    }

    try {
      const me = await apiFetch<ApiMe>("/api/me");
      this.applyMe(me);
      this.connectSse();
      await this.refreshAll();

      if (path === "/sent") this.screen = "sent";
      else if (path === "/resolved") this.screen = "resolved";
      else if (path === "/groups") this.screen = "groups";
      else if (path === "/threads") this.screen = "threads";
      else if (path === "/peer-threads") this.screen = "peer-threads";
      else if (path === "/sharing") this.screen = "sharing";
      else if (path === "/settings") this.screen = "settings";
      else if (path === "/operator" && this.isOperator) this.screen = "operator";
      else if (path.startsWith("/parleys/")) {
        const pid = decodeURIComponent(path.slice("/parleys/".length).split("/")[0] ?? "");
        this.screen = "received";
        if (pid) await this.openParley(pid);
      } else {
        this.screen = "received";
      }
    } catch {
      this.disconnectSse();
      this.screen = "login";
      this.activeParleyId = null;
    }
  }

  private applyMe(me: ApiMe) {
    this.currentUser = me.username;
    this.isOperator = me.operator;
    if (typeof me.news_unread === "boolean") {
      this.newsUnread = me.news_unread;
    }
  }

  private pushUrl(path: string) {
    if (this.mockMode || typeof window === "undefined") return;
    if (window.location.pathname !== path) {
      window.history.pushState({}, "", path);
    }
  }

  // ==================== LIVE API LOADING & SSE ====================

  private connectSse() {
    if (this.mockMode || typeof window === "undefined" || this.sse) return;
    const es = new EventSource("/api/events");
    es.addEventListener("group.changed", () => window.dispatchEvent(new Event("group-change")));
    es.onopen = () => {
      this.sseConnected = true;
    };
    es.onerror = () => {
      this.sseConnected = false;
    };
    const onChange = () => {
      clearTimeout(this.refreshTimer);
      this.refreshTimer = setTimeout(() => {
        void this.refreshBoardAndActive();
      }, 150);
    };
    for (const evName of [
      "parley.created",
      "parley.updated",
      "parley.message",
      "parley.draft",
      "parley.resolved",
      "parley.reopened",
      "parley.ping",
      "message.sent",
      "draft.updated",
      "thread.updated",
      "thread.availability",
      "grant.updated",
      "grant.revoked"
    ]) {
      es.addEventListener(evName, onChange);
    }
    this.sse = es;
  }

  private disconnectSse() {
    if (this.sse) {
      this.sse.close();
      this.sse = null;
    }
    this.sseConnected = false;
  }

  async loadDiscovered() {
    if (this.mockMode) return;
    try {
      const res = await apiFetch<ApiDiscoverResponse>("/api/discover");
      this.discoveredThreads = res.threads.map(mapDiscoveredThread);
    } catch {
      // Transient network hiccup; SSE will retry
    }
  }

  async refreshSearchIndex() {
    if (this.mockMode) return;
    try {
      const res = await apiFetch<ApiSearchIndexResponse>("/api/search-index");
      const existingById = new Map(this.parleys.map((p) => [p.id, p]));
      this.parleys = res.parleys.map((s) => mapSummary(s, existingById.get(s.id)));
      this.projects = res.projects.map(mapProject);
      this.discoveredThreads = res.discovered.map(mapDiscoveredThread);
      if (Array.isArray(res.groups)) {
        const existingGroups = new Map(this.groups.map((g) => [g.id, g]));
        this.groups = res.groups.map((g) => {
          const prev = existingGroups.get(g.id);
          return {
            id: g.id,
            name: g.name,
            description: g.description,
            link: prev?.link ?? "",
            admin: prev?.admin ?? "",
            mode: (g.mode as GroupMode) || "manual",
            members: prev?.members ?? [],
            posts: prev?.posts ?? [],
            before: prev?.before,
            hasEarlier: prev?.hasEarlier
          };
        });
      }
    } catch {
      // ignore
    }
  }

  async refreshBoardAndActive() {
    if (this.mockMode) return;
    try {
      const [parRes, projRes, discRes] = await Promise.all([
        apiFetch<{ parleys: ApiParleySummary[] }>("/api/parleys?direction=all"),
        apiFetch<{ projects: ApiProject[] }>("/api/projects"),
        apiFetch<ApiDiscoverResponse>("/api/discover")
      ]);
      const existingById = new Map(this.parleys.map((p) => [p.id, p]));
      this.parleys = parRes.parleys.map((s) => mapSummary(s, existingById.get(s.id)));
      this.projects = projRes.projects.map(mapProject);
      this.discoveredThreads = discRes.threads.map(mapDiscoveredThread);
      if (this.activeParleyId) {
        await this.loadParleyDetail(this.activeParleyId);
      }
    } catch {
      // Transient network hiccup; SSE will retry
    }
  }

  async refreshAll() {
    if (this.mockMode) return;
    await Promise.all([
      this.refreshBoardAndActive(),
      this.loadGroups(),
      this.loadSharing(),
      this.loadSettings(),
      this.isOperator ? this.loadOperator() : Promise.resolve()
    ]);
  }

  async loadSharing() {
    if (this.mockMode) return;
    try {
      const [res, discRes] = await Promise.all([
        apiFetch<{ peers: ApiPeerSharing[] }>("/api/sharing"),
        apiFetch<ApiDiscoverResponse>("/api/discover")
      ]);
      const grants: Record<string, { projects: string[]; threads: string[] }> = {};
      this.peers = res.peers.map((p) => {
        grants[p.username] = { projects: [...p.projects], threads: [...p.threads] };
        return {
          username: p.username,
          color: colorForUser(p.username),
          initial: p.username[0]?.toUpperCase() ?? "?",
          allThreads: p.all_threads,
          autonomy: p.autonomy,
          maxTurns: p.max_turns
        };
      });
      this.grants = grants;
      this.discoveredThreads = discRes.threads.map(mapDiscoveredThread);
      if (!this.selectedPeer || !this.peers.some((p) => p.username === this.selectedPeer)) {
        this.selectedPeer = this.peers[0]?.username ?? "";
      }
    } catch {
      // ignore
    }
  }

  async loadSettings() {
    if (this.mockMode) return;
    try {
      const [devRes, pkRes, whRes] = await Promise.all([
        apiFetch<{ devices: ApiDevice[] }>("/api/me/devices"),
        apiFetch<{ passkeys: ApiPasskey[] }>("/api/me/passkeys"),
        apiFetch<{ webhooks: ApiWebhook[]; allowlist: string[] }>("/api/notifications/webhooks")
      ]);
      this.devices = devRes.devices.map((d) => ({
        id: d.id,
        name: d.name,
        prefix: d.prefix,
        created: d.created_at.slice(0, 10),
        lastUsed: relTime(d.last_used_at)
      }));
      this.passkeys = pkRes.passkeys.map((pk) => ({
        id: pk.id,
        name: pk.name,
        created: pk.created_at.slice(0, 10),
        lastUsed: relTime(pk.last_used_at)
      }));
      this.webhooks = whRes.webhooks.map((w) => ({
        id: w.id,
        name: w.name,
        url: w.url,
        events: w.events,
        lastStatus: w.last_status ?? (w.last_error ? `ERR: ${w.last_error}` : "Never tested")
      }));
      if (whRes.allowlist?.length) {
        this.webhookAllowlist = whRes.allowlist;
      }
    } catch {
      // ignore
    }
  }

  async loadOperator() {
    if (this.mockMode || !this.isOperator) return;
    try {
      const [ov, fbRes, nudgeRes] = await Promise.all([
        apiFetch<ApiOperatorOverview>("/api/operator/overview"),
        apiFetch<{ feedback: ApiFeedbackItem[] }>("/api/operator/feedback"),
        apiFetch<ApiOperatorNudgesResponse>("/api/operator/nudges")
      ]);
      this.operatorUsers = ov.users.map((u) => ({
        username: u.username,
        operator: u.operator,
        created: u.created_at.slice(0, 10)
      }));
      this.invites = ov.invites.map((i) => ({
        id: i.id,
        forName: i.for_name,
        code: "",
        expires: expiresLabel(i.expires_at)
      }));
      this.operatorStats = {
        users: ov.users.length,
        activeThreads: ov.active_threads,
        buildLabel: `#${ov.build.number} · ${ov.build.commit.slice(0, 7)}`,
        dbBytes: ov.disk.db_bytes
      };
      this.feedbackItems = fbRes.feedback.map((f) => ({
        id: f.id,
        user: f.user,
        kind: f.kind,
        text: f.text,
        done: f.done,
        at: relTime(f.created_at)
      }));
      this.nudgeAllowlist = nudgeRes.allowlist;
      this.operatorUserNudges = nudgeRes.users.map((u) => {
        const dests: Partial<Record<OperatorNudgeChannel, OperatorUserNudgeDest>> = {};
        for (const ch of OPERATOR_NUDGE_CHANNELS) {
          const entry = u.destinations[ch.id];
          if (entry) {
            dests[ch.id] = { target: entry.target, hasToken: entry.has_token };
          }
        }
        return {
          username: u.username,
          allowedChannels: u.allowed_channels.filter((c): c is OperatorNudgeChannel =>
            OPERATOR_NUDGE_CHANNELS.some((m) => m.id === c)
          ),
          destinations: dests
        };
      });
    } catch {
      // ignore
    }
  }

  async loadInvite(code: string) {
    if (this.mockMode) {
      this.inviteInfo = { valid: true, forName: "sami", inviter: "hamza" };
      return;
    }
    try {
      const res = await apiFetch<{ valid: boolean; for_name?: string; inviter?: string }>(
        `/api/invites/${encodeURIComponent(code)}`
      );
      this.inviteInfo = {
        valid: res.valid,
        forName: res.for_name ?? "",
        inviter: res.inviter ?? "operator"
      };
    } catch {
      this.inviteInfo = { valid: false, forName: "", inviter: "" };
    }
  }

  async loadReset(code: string) {
    if (this.mockMode) {
      this.resetInfo = { valid: true, username: "tariq" };
      return;
    }
    try {
      const res = await apiFetch<{ valid: boolean; username?: string }>(
        `/api/resets/${encodeURIComponent(code)}`
      );
      this.resetInfo = { valid: res.valid, username: res.username ?? "" };
    } catch {
      this.resetInfo = { valid: false, username: "" };
    }
  }

  // ==================== AUTH ACTIONS ====================

  async performLogin(): Promise<boolean> {
    if (this.mockMode) return true;
    try {
      await webauthnLogin();
      const me = await apiFetch<ApiMe>("/api/me");
      this.applyMe(me);
      this.connectSse();
      await this.refreshAll();
      return true;
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Passkey sign-in failed");
      return false;
    }
  }

  async performAcceptInvite(username: string): Promise<boolean> {
    if (this.mockMode) return true;
    try {
      await webauthnAcceptInvite(this.inviteCode, username.trim().toLowerCase());
      const me = await apiFetch<ApiMe>("/api/me");
      this.applyMe(me);
      this.connectSse();
      await this.refreshAll();
      return true;
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Passkey registration failed");
      return false;
    }
  }

  async performResetPasskey(): Promise<boolean> {
    if (this.mockMode) return true;
    try {
      await webauthnResetPasskey(this.resetCode);
      const me = await apiFetch<ApiMe>("/api/me");
      this.applyMe(me);
      this.connectSse();
      await this.refreshAll();
      return true;
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Passkey reset failed");
      return false;
    }
  }

  async approveCliDevice() {
    if (this.mockMode) {
      this.toast("Device approved. Return to your terminal.");
      this.go("received");
      return;
    }
    try {
      await apiFetch("/api/cli/approve", {
        method: "POST",
        body: JSON.stringify({ code: this.cliAuthCode })
      });
      this.toast("Device approved. Return to your terminal.");
      this.go("received");
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Approval failed");
    }
  }

  async logout() {
    if (!this.mockMode) {
      try {
        await apiFetch("/api/auth/logout", { method: "POST" });
      } catch {
        // ignore
      }
      this.disconnectSse();
      this.parleys = [];
      this.projects = [];
      this.peers = [];
      this.discoveredThreads = [];
      this.grants = {};
      this.selectedDiscoveredPeer = "all";
      this.highlightedThreadAddress = null;
    }
    this.go("login");
  }

  // ==================== UI HELPERS ====================

  toast(msg: string) {
    this.toastText = msg;
    this.toastVisible = true;
    clearTimeout(this.toastTimer);
    this.toastTimer = setTimeout(() => {
      this.toastVisible = false;
    }, 2600);
  }

  copy(text: string, label = "Copied to clipboard") {
    navigator.clipboard?.writeText(text).catch(() => {});
    this.toast(label);
  }

  openPeerThreads(owner = "all") {
    this.selectedDiscoveredPeer = owner;
    this.go("peer-threads");
  }

  openSharedThread(address: string) {
    const owner = address.split("/")[0] || "all";
    this.selectedDiscoveredPeer = owner;
    this.highlightedThreadAddress = address;
    this.go("peer-threads");
  }

  go(screen: Screen) {
    this.screen = screen;
    this.activeParleyId = null;
    if (!this.mockMode) {
      const pathMap: Record<Screen, string> = {
        received: "/received",
        sent: "/sent",
        resolved: "/resolved",
        groups: "/groups",
        threads: "/threads",
        "peer-threads": "/peer-threads",
        sharing: "/sharing",
        settings: "/settings",
        operator: "/operator",
        login: "/login",
        invite: `/invite/${this.inviteCode}`,
        reset: `/reset/${this.resetCode}`,
        "cli-auth": `/cli-auth?code=${encodeURIComponent(this.cliAuthCode)}`
      };
      this.pushUrl(pathMap[screen]);
      if (screen === "groups") void this.loadGroups(this.activeGroupId);
      if (screen === "peer-threads") void this.loadDiscovered();
      if (screen === "sharing") void this.loadSharing();
      if (screen === "settings") void this.loadSettings();
      if (screen === "operator") void this.loadOperator();
    }
  }

  async loadParleyDetail(id: string): Promise<ParleyItem | null> {
    if (this.mockMode) return this.parleys.find((x) => x.id === id) ?? null;
    try {
      const d = await apiFetch<ApiParleyDetail>(`/api/parleys/${encodeURIComponent(id)}`);
      const mapped = mapDetail(d);
      const idx = this.parleys.findIndex((x) => x.id === id);
      if (idx >= 0) this.parleys[idx] = mapped;
      else this.parleys.unshift(mapped);
      return mapped;
    } catch {
      return null;
    }
  }

  async openParley(id: string) {
    let p = this.parleys.find((x) => x.id === id) ?? null;
    if (!this.mockMode && (!p || !p.messagesLoaded)) {
      p = await this.loadParleyDetail(id);
    }
    if (!p) return;
    if (p.phase === "resolved") {
      if (this.screen !== "resolved") this.screen = "resolved";
    } else if (this.screen !== p.direction) {
      this.screen = p.direction;
    }
    this.activeParleyId = id;
    if (!this.mockMode) {
      this.pushUrl(`/parleys/${encodeURIComponent(id)}`);
    }
  }

  closeDrawer() {
    this.activeParleyId = null;
    if (!this.mockMode) {
      const base = this.screen === "sent" ? "/sent" : this.screen === "resolved" ? "/resolved" : "/received";
      this.pushUrl(base);
    }
  }

  // ==================== PARLEY ACTIONS ====================

  async approveDraft(id: string, editedBody?: string) {
    if (this.mockMode) {
      const p = this.parleys.find((x) => x.id === id);
      if (!p) return;
      const draft = p.messages.find((m) => m.state === "draft");
      if (!draft) return;
      if (typeof editedBody === "string" && editedBody.trim()) draft.body = editedBody.trim();
      draft.state = "sent";
      draft.at = "Just now";
      delete draft.holdReason;
      p.autoTurnsUsed = 0;
      p.phase = "open";
      p.turnOwner = p.direction === "received" ? "requester" : "target";
      p.updated = "Just now";
      this.toast(`Draft approved and sent to @${p.peer}`);
      return;
    }

    let p = this.parleys.find((x) => x.id === id) ?? null;
    if (!p || !p.messagesLoaded) {
      p = await this.loadParleyDetail(id);
    }
    const draft = p?.messages.find((m) => m.state === "draft");
    if (!p || !draft) return;
    try {
      await apiFetch(`/api/parleys/${encodeURIComponent(id)}/drafts/${encodeURIComponent(draft.id)}/approve`, {
        method: "POST",
        body: JSON.stringify(editedBody && editedBody.trim() ? { body: editedBody.trim() } : {})
      });
      this.toast(`Draft approved and sent to @${p.peer}`);
      await this.refreshBoardAndActive();
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Failed to approve draft");
    }
  }

  async discardDraft(id: string) {
    const p = this.parleys.find((x) => x.id === id);
    if (!p) return;
    if (this.mockMode) {
      p.messages = p.messages.filter((m) => m.state !== "draft");
      p.phase = "working";
      this.toast("Draft discarded");
      return;
    }
    const draft = p.messages.find((m) => m.state === "draft");
    if (!draft) return;
    try {
      await apiFetch(`/api/parleys/${encodeURIComponent(id)}/drafts/${encodeURIComponent(draft.id)}`, {
        method: "DELETE"
      });
      this.toast("Draft discarded");
      await this.refreshBoardAndActive();
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Failed to discard draft");
    }
  }

  async sendDirectReply(id: string, body: string) {
    const p = this.parleys.find((x) => x.id === id);
    if (!p || !body.trim()) return;
    if (this.mockMode) {
      p.messages.push({
        id: `m_${Date.now()}`,
        seq: p.messages.length + 1,
        author: this.currentUser,
        side: p.direction === "received" ? "target" : "requester",
        state: "sent",
        at: "Just now",
        body: body.trim()
      });
      p.autoTurnsUsed = 0;
      p.phase = "open";
      p.turnOwner = p.direction === "received" ? "requester" : "target";
      p.updated = "Just now";
      this.toast(`Message sent to @${p.peer}`);
      return;
    }
    try {
      await apiFetch(`/api/parleys/${encodeURIComponent(id)}/messages`, {
        method: "POST",
        body: JSON.stringify({ body: body.trim() })
      });
      this.toast(`Message sent to @${p.peer}`);
      await this.refreshBoardAndActive();
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Failed to send message");
    }
  }

  async resolveParley(id: string) {
    const p = this.parleys.find((x) => x.id === id);
    if (!p) return;
    if (this.mockMode) {
      p.phase = "resolved";
      p.resolutionSummary = `Resolved by @${this.currentUser} on the board.`;
      p.resolvedDaysLeft = 14;
      this.toast("Parley moved to Resolved (auto-deletes in 14 days)");
      return;
    }
    try {
      await apiFetch(`/api/parleys/${encodeURIComponent(id)}/resolve`, {
        method: "POST",
        body: JSON.stringify({ summary: `Resolved by @${this.currentUser} on the board.` })
      });
      this.toast("Parley moved to Resolved (auto-deletes in 14 days)");
      await this.refreshBoardAndActive();
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Failed to resolve Parley");
    }
  }

  async reopenParley(id: string) {
    const p = this.parleys.find((x) => x.id === id);
    if (!p) return;
    if (this.mockMode) {
      p.phase = "open";
      delete p.resolutionSummary;
      delete p.resolvedDaysLeft;
      this.toast("Parley reopened");
      return;
    }
    try {
      await apiFetch(`/api/parleys/${encodeURIComponent(id)}/reopen`, { method: "POST" });
      this.toast("Parley reopened");
      await this.refreshBoardAndActive();
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Failed to reopen Parley");
    }
  }

  private loadSavedPingChannels(defaults: Record<string, PingChannel>): Record<string, PingChannel> {
    if (typeof window === "undefined") return { ...defaults };
    try {
      const raw = window.localStorage.getItem("parley:lastPingChannel");
      if (!raw) return { ...defaults };
      const parsed = JSON.parse(raw) as Record<string, unknown>;
      if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
        return { ...defaults };
      }
      const valid = new Set<string>(PING_CHANNELS.map((c) => c.id));
      const merged: Record<string, PingChannel> = { ...defaults };
      for (const [peer, ch] of Object.entries(parsed)) {
        if (typeof ch === "string" && valid.has(ch)) {
          merged[peer] = ch as PingChannel;
        }
      }
      return merged;
    } catch {
      return { ...defaults };
    }
  }

  private savePingChannel(peer: string, channel: PingChannel) {
    const base = this.loadSavedPingChannels(this.lastPingChannelByPeer);
    const next: Record<string, PingChannel> = { ...base, [peer]: channel };
    this.lastPingChannelByPeer = next;
    if (typeof window !== "undefined") {
      try {
        window.localStorage.setItem("parley:lastPingChannel", JSON.stringify(next));
      } catch {
        // ignore storage quota errors
      }
    }
  }

  configuredPingChannelsForPeer(peer: string, parley?: ParleyItem | null): PingChannel[] {
    if (!this.mockMode) {
      return parley?.peerPingChannels ?? [];
    }
    const out: PingChannel[] = [];
    const webhooks = this.peerWebhookChannels[peer] ?? [];
    if (webhooks.includes("discord")) out.push("discord");
    if (webhooks.includes("telegram")) out.push("telegram");
    const opRow = this.operatorUserNudges.find((u) => u.username === peer);
    if (opRow) {
      for (const ch of OPERATOR_NUDGE_CHANNELS) {
        if (opRow.allowedChannels.includes(ch.id) && opRow.destinations[ch.id]?.target) {
          out.push(ch.id);
        }
      }
    }
    return out;
  }

  preferredPingChannelForPeer(
    peer: string,
    parley?: ParleyItem | null
  ): { channel: PingChannel | null; remembered: boolean } {
    const configured = this.configuredPingChannelsForPeer(peer, parley);
    const saved = this.lastPingChannelByPeer[peer];
    if (saved && configured.includes(saved)) {
      return { channel: saved, remembered: true };
    }
    if (configured.includes("discord")) {
      return { channel: "discord", remembered: false };
    }
    return { channel: configured[0] ?? null, remembered: false };
  }

  async pingPeer(id: string, channel: PingChannel, presetId: string, presetText: string): Promise<boolean> {
    const p = this.parleys.find((x) => x.id === id);
    if (!p) return false;
    const label = PING_CHANNELS.find((c) => c.id === channel)?.label ?? channel;
    if (this.mockMode) {
      const configured = this.configuredPingChannelsForPeer(p.peer);
      if (!configured.includes(channel)) {
        this.toast(`${label} is not configured for @${p.peer}`);
        return false;
      }
      this.savePingChannel(p.peer, channel);
      this.toast(`Pinged @${p.peer} via ${label}: "${presetText}"`);
      return true;
    }
    try {
      const res = await apiFetch<{ delivered: number; preset: string }>(
        `/api/parleys/${encodeURIComponent(id)}/ping`,
        {
          method: "POST",
          body: JSON.stringify({ channel, preset_id: presetId })
        }
      );
      if (res.delivered > 0) {
        this.savePingChannel(p.peer, channel);
        this.toast(`Pinged @${p.peer} via ${label}: "${res.preset}"`);
        return true;
      } else {
        this.toast(`No ${label} destination configured for @${p.peer}`);
        return false;
      }
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Ping failed");
      return false;
    }
  }

  toggleDemoPeerClaim(id: string) {
    if (!this.mockMode) return;
    const p = this.parleys.find((x) => x.id === id);
    if (!p || p.direction !== "sent" || projectColumn(p) !== "waiting_on_peer") return;
    p.phase = p.phase === "working" ? "open" : "working";
    p.updated = "Just now";
    this.toast(
      p.phase === "working"
        ? `@${p.peer} claimed ${p.id} (Working)`
        : `@${p.peer} released ${p.id} back to open`
    );
  }

  async toggleParleyAutonomy(id: string) {
    const p = this.parleys.find((x) => x.id === id);
    if (!p) return;
    const nextMode: AutonomyMode = p.autonomyMode === "auto" ? "approve" : "auto";
    if (this.mockMode) {
      p.autonomyMode = nextMode;
      this.toast(`Autonomy for @${p.peer} set to ${nextMode}`);
      return;
    }
    try {
      await apiFetch("/api/autonomy", {
        method: "PUT",
        body: JSON.stringify({
          peer: p.peer,
          project: p.project,
          thread: p.thread,
          mode: nextMode,
          max_turns: p.maxTurns
        })
      });
      this.toast(`Autonomy for @${p.peer} set to ${nextMode}`);
      await this.refreshBoardAndActive();
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Failed to update autonomy");
    }
  }

  // ==================== THREADS & SHARING ACTIONS ====================

  async registerThread(input: {
    project: string;
    projectDescription: string;
    slug: string;
    title: string;
    description: string;
    defaultAutonomy: AutonomyMode;
    defaultMaxTurns: number;
  }): Promise<boolean> {
    const project = input.project.trim().toLowerCase();
    const slug = input.slug.trim().toLowerCase();
    if (!project || !slug || !input.title.trim()) {
      this.toast("Project, thread slug, and title are required");
      return false;
    }
    if (this.mockMode) {
      let proj = this.projects.find((x) => x.slug === project);
      if (!proj) {
        proj = { slug: project, description: input.projectDescription.trim(), threads: [] };
        this.projects.push(proj);
      }
      proj.threads.push({
        slug,
        title: input.title.trim(),
        description: input.description.trim(),
        availability: "idle",
        paused: false,
        defaultAutonomy: input.defaultAutonomy,
        defaultMaxTurns: input.defaultMaxTurns,
        binding: null
      });
      this.toast(`Registered ${project}/${slug}`);
      return true;
    }
    try {
      await apiFetch("/api/projects", {
        method: "POST",
        body: JSON.stringify({ slug: project, description: input.projectDescription.trim() })
      });
      await apiFetch(`/api/projects/${encodeURIComponent(project)}/threads`, {
        method: "POST",
        body: JSON.stringify({
          slug,
          title: input.title.trim(),
          description: input.description.trim(),
          default_autonomy: input.defaultAutonomy,
          default_max_turns: input.defaultMaxTurns
        })
      });
      this.toast(`Registered ${project}/${slug}`);
      await this.refreshBoardAndActive();
      return true;
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Failed to register thread");
      return false;
    }
  }

  async updateThread(
    project: string,
    slug: string,
    patch: { paused?: boolean; default_autonomy?: AutonomyMode; default_max_turns?: number }
  ) {
    if (this.mockMode) {
      const th = this.projects.find((p) => p.slug === project)?.threads.find((t) => t.slug === slug);
      if (th) {
        if (patch.paused !== undefined) th.paused = patch.paused;
        if (patch.default_autonomy !== undefined) th.defaultAutonomy = patch.default_autonomy;
        if (patch.default_max_turns !== undefined) th.defaultMaxTurns = patch.default_max_turns;
      }
      this.toast(`Updated ${project}/${slug}`);
      return;
    }
    try {
      await apiFetch(
        `/api/projects/${encodeURIComponent(project)}/threads/${encodeURIComponent(slug)}`,
        {
          method: "PATCH",
          body: JSON.stringify(patch)
        }
      );
      this.toast(`Updated ${project}/${slug}`);
      await this.refreshBoardAndActive();
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Failed to update thread");
    }
  }

  async setShareAll(username: string, enabled: boolean) {
    const peer = this.peers.find((p) => p.username === username);
    if (!peer) return;
    if (this.mockMode) {
      peer.allThreads = enabled;
      this.toast(
        enabled
          ? `Shared all threads with @${username}`
          : `Cleared all-threads grant for @${username}`
      );
      return;
    }
    try {
      await apiFetch("/api/sharing", {
        method: "PUT",
        body: JSON.stringify({
          grantee: username,
          scope: "all_threads",
          grant: enabled ? "allow" : "revoke"
        })
      });
      this.toast(
        enabled
          ? `Shared all threads with @${username}`
          : `Cleared all-threads grant for @${username}`
      );
      await this.loadSharing();
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Failed to update sharing");
    }
  }

  async toggleProjectGrant(username: string, slug: string) {
    const g = this.grants[username];
    if (!g) return;
    const has = g.projects.includes(slug);
    if (this.mockMode) {
      if (has) g.projects = g.projects.filter((x) => x !== slug);
      else g.projects.push(slug);
      return;
    }
    try {
      await apiFetch("/api/sharing", {
        method: "PUT",
        body: JSON.stringify({
          grantee: username,
          scope: "project",
          project: slug,
          grant: has ? "revoke" : "allow"
        })
      });
      await this.loadSharing();
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Failed to update project grant");
    }
  }

  async toggleThreadGrant(username: string, key: string) {
    const g = this.grants[username];
    if (!g) return;
    const has = g.threads.includes(key);
    const [project, thread] = key.split("/");
    if (this.mockMode) {
      if (has) g.threads = g.threads.filter((x) => x !== key);
      else g.threads.push(key);
      return;
    }
    try {
      await apiFetch("/api/sharing", {
        method: "PUT",
        body: JSON.stringify({
          grantee: username,
          scope: "thread",
          project,
          thread,
          grant: has ? "revoke" : "allow"
        })
      });
      await this.loadSharing();
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Failed to update thread grant");
    }
  }

  async setPeerAutonomy(username: string, mode: PeerAutonomy, maxTurns: number) {
    const peer = this.peers.find((p) => p.username === username);
    if (!peer) return;
    const raw = Number(maxTurns);
    const clamped = Number.isNaN(raw) ? 6 : Math.max(0, Math.min(20, raw));
    const capText = clamped === 0 ? "no cap" : `cap ${clamped}`;
    if (this.mockMode) {
      peer.autonomy = mode;
      peer.maxTurns = clamped;
      this.toast(
        mode === "auto"
          ? `Replies to @${username}: auto-send (${capText})`
          : mode === "approve"
            ? `Replies to @${username}: require approval`
            : `Replies to @${username}: use thread default`
      );
      return;
    }
    try {
      await apiFetch("/api/autonomy", {
        method: "PUT",
        body: JSON.stringify({ peer: username, mode, max_turns: clamped })
      });
      this.toast(
        mode === "auto"
          ? `Replies to @${username}: auto-send (${capText})`
          : mode === "approve"
            ? `Replies to @${username}: require approval`
            : `Replies to @${username}: use thread default`
      );
      await this.loadSharing();
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Failed to update autonomy");
    }
  }

  // ==================== SETTINGS & OPERATOR ACTIONS ====================

  async createDeviceToken(name: string): Promise<string | null> {
    const label = name.trim() || "MCP token";
    if (this.mockMode) {
      const tok = `ply_mock_${Math.random().toString(36).slice(2, 18)}`;
      this.devices.unshift({
        id: `dev_${Date.now()}`,
        name: label,
        prefix: `${tok.slice(0, 12)}...`,
        created: new Date().toISOString().slice(0, 10),
        lastUsed: "Just now"
      });
      this.createdToken = tok;
      this.tokenModalOpen = true;
      return tok;
    }
    try {
      const res = await apiFetch<{ token: string }>("/api/me/devices", {
        method: "POST",
        body: JSON.stringify({ name: label })
      });
      this.createdToken = res.token;
      this.tokenModalOpen = true;
      await this.loadSettings();
      return res.token;
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Failed to create token");
      return null;
    }
  }

  async revokeDevice(id: string) {
    if (this.mockMode) {
      this.devices = this.devices.filter((d) => d.id !== id);
      this.toast("Device token revoked immediately");
      return;
    }
    try {
      await apiFetch(`/api/me/devices/${encodeURIComponent(id)}`, { method: "DELETE" });
      this.toast("Device token revoked immediately");
      await this.loadSettings();
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Failed to revoke token");
    }
  }

  async addPasskey(name: string) {
    if (this.mockMode) {
      this.passkeys.push({
        id: `pk_${Date.now()}`,
        name: name || "New passkey",
        created: new Date().toISOString().slice(0, 10),
        lastUsed: "Just now"
      });
      this.toast("Passkey registered");
      return;
    }
    try {
      await webauthnAddPasskey(name || "Additional passkey");
      this.toast("Passkey added");
      await this.loadSettings();
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Failed to add passkey");
    }
  }

  async deletePasskey(id: string) {
    if (this.mockMode) {
      this.passkeys = this.passkeys.filter((p) => p.id !== id);
      this.toast("Passkey removed");
      return;
    }
    try {
      await apiFetch(`/api/me/passkeys/${encodeURIComponent(id)}`, { method: "DELETE" });
      this.toast("Passkey removed");
      await this.loadSettings();
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Cannot remove passkey");
    }
  }

  async createWebhook(name: string, url: string, events: string[]): Promise<boolean> {
    if (this.mockMode) {
      this.webhooks.push({
        id: `wh_${Date.now()}`,
        name: name.trim(),
        url: url.trim(),
        events,
        lastStatus: "Never tested"
      });
      this.toast("Webhook added");
      return true;
    }
    try {
      await apiFetch("/api/notifications/webhooks", {
        method: "POST",
        body: JSON.stringify({ name: name.trim(), url: url.trim(), events })
      });
      this.toast("Webhook added");
      await this.loadSettings();
      return true;
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Failed to add webhook");
      return false;
    }
  }

  async testWebhook(id: string) {
    if (this.mockMode) {
      this.toast("Metadata-only test payload delivered (200 OK)");
      return;
    }
    try {
      const res = await apiFetch<{ status: string }>(
        `/api/notifications/webhooks/${encodeURIComponent(id)}/test`,
        { method: "POST" }
      );
      this.toast(`Webhook test delivered (${res.status})`);
      await this.loadSettings();
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Webhook test failed");
      await this.loadSettings();
    }
  }

  async deleteWebhook(id: string) {
    if (this.mockMode) {
      this.webhooks = this.webhooks.filter((w) => w.id !== id);
      this.toast("Webhook deleted");
      return;
    }
    try {
      await apiFetch(`/api/notifications/webhooks/${encodeURIComponent(id)}`, { method: "DELETE" });
      this.toast("Webhook deleted");
      await this.loadSettings();
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Failed to delete webhook");
    }
  }

  async renameMe(raw: string): Promise<{ ok: boolean; error?: string }> {
    const next = raw.trim().toLowerCase();
    const invalid = validateUsernameClient(next);
    if (invalid) return { ok: false, error: invalid };
    if (next === this.currentUser) return { ok: true };

    if (this.mockMode) {
      const taken = this.operatorUsers.some(
        (u) => u.username.toLowerCase() === next && u.username !== this.currentUser
      );
      if (taken) {
        return { ok: false, error: `Username '@${next}' is already taken. Choose another handle.` };
      }
      const prev = this.currentUser;
      this.currentUser = next;
      const opRow = this.operatorUsers.find((u) => u.username === prev);
      if (opRow) opRow.username = next;
      for (const p of this.parleys) {
        for (const m of p.messages) {
          if (m.author === prev) m.author = next;
        }
        if (p.requesterThread?.startsWith(`${prev}/`)) {
          p.requesterThread = `${next}${p.requesterThread.slice(prev.length)}`;
        }
      }
      this.toast(`Username updated to @${next}`);
      return { ok: true };
    }

    try {
      const res = await apiFetch<{ username: string }>("/api/me/username", {
        method: "PATCH",
        body: JSON.stringify({ username: next })
      });
      this.currentUser = res.username;
      this.toast(`Username updated to @${res.username}`);
      await this.refreshAll();
      return { ok: true };
    } catch (err) {
      return { ok: false, error: err instanceof Error ? err.message : "Could not update username" };
    }
  }

  async renameUser(currentUsername: string, rawNext: string): Promise<{ ok: boolean; error?: string }> {
    const next = rawNext.trim().toLowerCase();
    const invalid = validateUsernameClient(next);
    if (invalid) return { ok: false, error: invalid };
    if (next === currentUsername) return { ok: true };

    if (this.mockMode) {
      const taken = this.operatorUsers.some(
        (u) => u.username.toLowerCase() === next && u.username !== currentUsername
      );
      if (taken) {
        return { ok: false, error: `Username '@${next}' is already taken.` };
      }
      const row = this.operatorUsers.find((u) => u.username === currentUsername);
      if (row) row.username = next;
      if (this.currentUser === currentUsername) this.currentUser = next;
      const peer = this.peers.find((p) => p.username === currentUsername);
      if (peer) {
        peer.username = next;
        peer.initial = next[0].toUpperCase();
        if (this.grants[currentUsername]) {
          this.grants[next] = this.grants[currentUsername];
          delete this.grants[currentUsername];
        }
        if (this.selectedPeer === currentUsername) this.selectedPeer = next;
      }
      for (const p of this.parleys) {
        if (p.peer === currentUsername) p.peer = next;
        for (const m of p.messages) {
          if (m.author === currentUsername) m.author = next;
        }
      }
      for (const dt of this.discoveredThreads) {
        if (dt.owner === currentUsername) {
          dt.owner = next;
          dt.ownerInitial = next[0]?.toUpperCase() ?? "?";
          dt.ownerColor = colorForUser(next);
          dt.address = `${next}/${dt.project}/${dt.slug}`;
        }
      }
      if (this.selectedDiscoveredPeer === currentUsername) {
        this.selectedDiscoveredPeer = next;
      }
      this.toast(`Renamed @${currentUsername} to @${next}`);
      return { ok: true };
    }

    try {
      const res = await apiFetch<{ username: string }>(
        `/api/operator/users/${encodeURIComponent(currentUsername)}/username`,
        {
          method: "PATCH",
          body: JSON.stringify({ username: next })
        }
      );
      if (this.currentUser === currentUsername) this.currentUser = res.username;
      this.toast(`Renamed @${currentUsername} to @${res.username}`);
      await this.refreshAll();
      return { ok: true };
    } catch (err) {
      return { ok: false, error: err instanceof Error ? err.message : "Could not rename user" };
    }
  }

  async renameDevice(id: string, rawName: string): Promise<boolean> {
    const name = rawName.trim();
    if (!name || name.length > 80) {
      this.toast("Device name must be 1 to 80 characters");
      return false;
    }
    if (this.mockMode) {
      const dev = this.devices.find((d) => d.id === id);
      if (dev) dev.name = name;
      this.toast("Device token renamed");
      return true;
    }
    try {
      await apiFetch(`/api/me/devices/${encodeURIComponent(id)}`, {
        method: "PATCH",
        body: JSON.stringify({ name })
      });
      this.toast("Device token renamed");
      await this.loadSettings();
      return true;
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Failed to rename device token");
      return false;
    }
  }

  async loadNews() {
    if (this.mockMode) {
      if (this.newsUnread) this.newsUnread = false;
      return;
    }
    try {
      const res = await apiFetch<{ entries: ApiNewsEntry[]; unread: boolean }>("/api/news");
      this.newsEntries = res.entries;
      if (res.unread || this.newsUnread) {
        this.newsUnread = false;
        void apiFetch("/api/news/seen", { method: "POST" }).catch(() => {});
      }
    } catch {
      // ignore
    }
  }

  async sendFeedback(kind: "idea" | "bug" | "other", text: string): Promise<{ ok: boolean; error?: string }> {
    const clean = text.trim();
    if (!clean) return { ok: false, error: "Enter feedback before sending." };
    if (this.mockMode) {
      this.feedbackItems.unshift({
        id: `fb_${Date.now()}`,
        user: this.currentUser,
        kind,
        text: clean,
        done: false,
        at: "Just now"
      });
      this.toast("Sent. Thank you.");
      return { ok: true };
    }
    try {
      await apiFetch("/api/feedback", {
        method: "POST",
        body: JSON.stringify({ kind, text: clean })
      });
      this.toast("Sent. Thank you.");
      if (this.isOperator) void this.loadOperator();
      return { ok: true };
    } catch (err) {
      return { ok: false, error: err instanceof Error ? err.message : "Could not send feedback" };
    }
  }

  async toggleFeedbackDone(id: string, done: boolean) {
    if (this.mockMode) {
      const fb = this.feedbackItems.find((x) => x.id === id);
      if (fb) fb.done = done;
      return;
    }
    try {
      await apiFetch(`/api/operator/feedback/${encodeURIComponent(id)}`, {
        method: "PATCH",
        body: JSON.stringify({ done })
      });
      await this.loadOperator();
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Failed to update feedback");
    }
  }

  async deleteFeedback(id: string) {
    if (this.mockMode) {
      this.feedbackItems = this.feedbackItems.filter((x) => x.id !== id);
      this.toast("Feedback removed");
      return;
    }
    try {
      await apiFetch(`/api/operator/feedback/${encodeURIComponent(id)}`, { method: "DELETE" });
      this.toast("Feedback removed");
      await this.loadOperator();
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Failed to delete feedback");
    }
  }

  async createInvite(forName: string): Promise<boolean> {
    const clean = forName.trim();
    if (!clean) {
      this.toast("Choose a name before creating an invite");
      return false;
    }
    if (this.mockMode) {
      const code = Math.random().toString(36).slice(2, 10);
      const url = `${window.location.origin}/invite/${code}`;
      this.invites.unshift({ id: `inv_${Date.now()}`, forName: clean, code, url, expires: "7d left" });
      this.copy(url, "Created and copied single-use invite link");
      return true;
    }
    try {
      const res = await apiFetch<{ id: string; code: string; url: string; expires_at: string }>(
        "/api/operator/invites",
        {
          method: "POST",
          body: JSON.stringify({ for_name: clean })
        }
      );
      this.invites.unshift({
        id: res.id,
        forName: clean,
        code: res.code,
        url: res.url,
        expires: expiresLabel(res.expires_at)
      });
      this.copy(res.url, "Created and copied single-use invite link");
      return true;
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Failed to create invite");
      return false;
    }
  }

  async revokeInvite(id: string) {
    if (this.mockMode) {
      this.invites = this.invites.filter((i) => i.id !== id);
      this.toast("Invite revoked");
      return;
    }
    try {
      await apiFetch(`/api/operator/invites/${encodeURIComponent(id)}`, { method: "DELETE" });
      this.toast("Invite revoked");
      await this.loadOperator();
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Failed to revoke invite");
    }
  }

  async createResetLink(username: string) {
    if (this.mockMode) {
      this.copy(`${window.location.origin}/reset/mock_${username}`, `Copied 24h passkey reset link for @${username}`);
      return;
    }
    try {
      const res = await apiFetch<{ url: string }>("/api/operator/resets", {
        method: "POST",
        body: JSON.stringify({ username })
      });
      this.copy(res.url, `Copied 24h passkey reset link for @${username}`);
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Failed to create reset link");
    }
  }

  // ==================== GROUPS (LIVE & DEMO) ====================

  openGroup(id: string) {
    this.activeGroupId = id;
    this.go("groups");
  }

  async loadGroups(id = this.activeGroupId, older = false): Promise<void> {
    if (this.mockMode) return;
    const reqVer = ++this.groupsLoadVersion;
    const prevBoard = this.groups.find((g) => g.id === id);
    const qParts: string[] = [];
    if (id) qParts.push(`group=${encodeURIComponent(id)}`);
    if (older && prevBoard?.before !== undefined) {
      qParts.push(`before=${encodeURIComponent(String(prevBoard.before))}`);
    }
    try {
      const qs = qParts.join("&");
      const next = await apiFetch<ApiGroupsResponse>(`/api/groups${qs ? `?${qs}` : ""}`);
      if (reqVer !== this.groupsLoadVersion) return;
      if (!id && next.groups.length) {
        return await this.loadGroups(next.groups[0].id, false);
      }
      this.groupHome = next.home;
      this.groupChoices = next.choices;
      const prevById = new Map(this.groups.map((g) => [g.id, g]));
      this.groups = next.groups.map((g) => {
        const existing = prevById.get(g.id);
        if (g.id === id) {
          let posts = next.posts ?? [];
          if (older && existing?.posts?.length) {
            const combined = new Map([...existing.posts, ...posts].map((p) => [p.id, p]));
            posts = Array.from(combined.values()).sort((a, b) => a.id - b.id);
          }
          return {
            id: g.id,
            name: g.name,
            description: g.description,
            link: g.link,
            admin: g.admin,
            mode: g.mode,
            members: next.members ?? existing?.members ?? [],
            posts,
            before: next.before,
            hasEarlier: next.before !== undefined
          };
        }
        return {
          id: g.id,
          name: g.name,
          description: g.description,
          link: g.link,
          admin: g.admin,
          mode: g.mode,
          members: existing?.members ?? [],
          posts: existing?.posts ?? [],
          before: existing?.before,
          hasEarlier: existing?.hasEarlier
        };
      });
      if (id && next.eligible) {
        this.groupEligibleByBoard = { ...this.groupEligibleByBoard, [id]: next.eligible };
      }
      this.activeGroupId = id && next.groups.some((g) => g.id === id) ? id : next.groups[0]?.id ?? "";
    } catch (e) {
      if (reqVer !== this.groupsLoadVersion) return;
      if (id && e instanceof Error && "status" in e && (e as { status?: number }).status === 403) {
        this.activeGroupId = "";
        return await this.loadGroups("", false);
      }
      this.toast(e instanceof Error ? e.message : "Unable to load groups");
    }
  }

  private async postGroupAction(
    action: string,
    fields: Record<string, unknown>,
    nextGroupId?: string
  ): Promise<string | null> {
    if (this.groupsBusy) return null;
    this.groupsBusy = true;
    try {
      const res = await apiFetch<{ id: string }>("/api/groups", {
        method: "POST",
        body: JSON.stringify({ action, ...fields })
      });
      const targetId = nextGroupId !== undefined ? nextGroupId : res.id || this.activeGroupId;
      await this.loadGroups(targetId, false);
      return res.id || targetId;
    } catch (e) {
      this.toast(e instanceof Error ? e.message : "Unable to save group change");
      await this.loadGroups(this.activeGroupId, false);
      return null;
    } finally {
      this.groupsBusy = false;
    }
  }

  async selectGroup(id: string) {
    this.activeGroupId = id;
    if (!this.mockMode) {
      await this.loadGroups(id, false);
    }
  }

  async setGroupHome(threadId: string) {
    if (this.mockMode) {
      this.groupHome = threadId || null;
      const choice = this.groupChoices.find((c) => c.id === threadId);
      this.toast(choice ? `Home thread set to ${choice.address}` : "Home thread cleared");
      return;
    }
    await this.postGroupAction("home", { thread: threadId }, this.activeGroupId);
  }

  async createGroup(name: string, description: string, link: string): Promise<boolean> {
    if (this.mockMode) {
      const id = `grp_${Date.now().toString(36)}`;
      const board: GroupBoard = {
        id,
        name: name.trim(),
        description: description.trim(),
        link: link.trim(),
        admin: this.currentUser,
        mode: "manual",
        members: [this.currentUser],
        posts: []
      };
      this.groups = [...this.groups, board];
      this.groupEligibleByBoard = {
        ...this.groupEligibleByBoard,
        [id]: this.peers.map((p) => p.username)
      };
      this.activeGroupId = id;
      this.toast(`Created # ${board.name}`);
      return true;
    }
    const createdId = await this.postGroupAction("create", {
      name: name.trim(),
      description: description.trim(),
      link: link.trim()
    });
    return Boolean(createdId);
  }

  async setGroupMode(groupId: string, mode: GroupMode) {
    if (this.mockMode) {
      const g = this.groups.find((x) => x.id === groupId);
      if (!g) return;
      g.mode = mode;
      const label = mode === "all" ? "Every message" : mode === "mentions" ? "Only @mentions" : "Manual only";
      this.toast(`Notifications set to ${label}`);
      return;
    }
    await this.postGroupAction("mode", { group: groupId, mode }, groupId);
  }

  async postGroupMessage(groupId: string, body: string, root: number | null = null): Promise<boolean> {
    if (!body.trim()) return false;
    if (this.mockMode) {
      const g = this.groups.find((x) => x.id === groupId);
      if (!g) return false;
      const maxId = g.posts.reduce((acc, p) => Math.max(acc, p.id), 100);
      g.posts = [
        ...g.posts,
        {
          id: maxId + 1,
          author: this.currentUser,
          body: body.trim(),
          root,
          created: new Date().toISOString(),
          in_page: true
        }
      ];
      return true;
    }
    const res = await this.postGroupAction("post", { group: groupId, root, body }, groupId);
    return res !== null;
  }

  async loadEarlierGroupPosts(groupId: string) {
    if (this.mockMode) {
      const g = this.groups.find((x) => x.id === groupId);
      if (!g || !g.hasEarlier || !g.earlierPosts?.length) return;
      const combined = new Map([...g.earlierPosts, ...g.posts].map((p) => [p.id, p]));
      g.posts = Array.from(combined.values()).sort((a, b) => a.id - b.id);
      g.hasEarlier = false;
      g.earlierPosts = [];
      return;
    }
    await this.loadGroups(groupId, true);
  }

  async addGroupMember(groupId: string, username: string) {
    if (this.mockMode) {
      const g = this.groups.find((x) => x.id === groupId);
      if (!g || g.admin !== this.currentUser || g.members.includes(username)) return;
      g.members = [...g.members, username];
      this.toast(`Added @${username} to # ${g.name}`);
      return;
    }
    await this.postGroupAction("add", { group: groupId, username }, groupId);
  }

  async removeGroupMember(groupId: string, username: string) {
    if (this.mockMode) {
      const g = this.groups.find((x) => x.id === groupId);
      if (!g || g.admin !== this.currentUser || username === this.currentUser) return;
      g.members = g.members.filter((m) => m !== username);
      const curElig = this.groupEligibleByBoard[groupId] ?? [];
      if (!curElig.includes(username)) {
        this.groupEligibleByBoard = { ...this.groupEligibleByBoard, [groupId]: [...curElig, username] };
      }
      this.toast(`Removed @${username} from # ${g.name}`);
      return;
    }
    await this.postGroupAction("remove", { group: groupId, username }, groupId);
  }

  async transferGroupAdmin(groupId: string, username: string) {
    if (this.mockMode) {
      const g = this.groups.find((x) => x.id === groupId);
      if (!g || g.admin !== this.currentUser || !g.members.includes(username)) return;
      g.admin = username;
      this.toast(`Transferred admin to @${username}`);
      return;
    }
    await this.postGroupAction("transfer", { group: groupId, username }, groupId);
  }

  async leaveGroup(groupId: string) {
    if (this.mockMode) {
      const g = this.groups.find((x) => x.id === groupId);
      if (!g) return;
      const wasLast = g.members.length <= 1;
      this.groups = this.groups.filter((x) => x.id !== groupId);
      this.activeGroupId = this.groups[0]?.id ?? "";
      this.toast(wasLast ? `Deleted # ${g.name}` : `Left # ${g.name}`);
      return;
    }
    await this.postGroupAction("leave", { group: groupId }, "");
  }

  // ==================== OPERATOR NUDGE ALLOWLIST & PRIVILEGES ====================

  async addNudgeAllowlistHost(rawHost: string): Promise<{ ok: boolean; error?: string }> {
    const host = rawHost.trim().toLowerCase().replace(/^https?:\/\//, "").replace(/\/.*$/, "");
    if (!host || !/^[a-z0-9.-]+\.[a-z]{2,}$/.test(host)) {
      return { ok: false, error: "Enter a valid HTTPS hostname (for example bridge.example.com)." };
    }
    if (this.mockMode) {
      if (this.nudgeAllowlist.some((h) => h.host === host)) {
        return { ok: false, error: `${host} is already in the nudge allowlist.` };
      }
      this.nudgeAllowlist = [...this.nudgeAllowlist, { host, source: "operator" }];
      this.toast(`Added ${host} to nudge allowlist`);
      return { ok: true };
    }
    try {
      await apiFetch("/api/operator/nudges/allowlist", {
        method: "POST",
        body: JSON.stringify({ host })
      });
      this.toast(`Added ${host} to nudge allowlist`);
      await this.loadOperator();
      return { ok: true };
    } catch (err) {
      return { ok: false, error: err instanceof Error ? err.message : "Could not add host." };
    }
  }

  async removeNudgeAllowlistHost(host: string) {
    const entry = this.nudgeAllowlist.find((h) => h.host === host);
    if (!entry || entry.source === "env") return;
    if (this.mockMode) {
      this.nudgeAllowlist = this.nudgeAllowlist.filter((h) => h.host !== host);
      this.toast(`Removed ${host} from nudge allowlist`);
      return;
    }
    try {
      await apiFetch(`/api/operator/nudges/allowlist/${encodeURIComponent(host)}`, {
        method: "DELETE"
      });
      this.toast(`Removed ${host} from nudge allowlist`);
      await this.loadOperator();
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Failed to remove host");
    }
  }

  async toggleUserNudgePrivilege(username: string, channel: OperatorNudgeChannel) {
    const row = this.operatorUserNudges.find((r) => r.username === username);
    if (!row) return;
    const label = PING_CHANNELS.find((c) => c.id === channel)?.label ?? channel;
    const nextEnabled = !row.allowedChannels.includes(channel);
    if (this.mockMode) {
      row.allowedChannels = nextEnabled
        ? [...row.allowedChannels, channel]
        : row.allowedChannels.filter((c) => c !== channel);
      this.toast(
        nextEnabled
          ? `Granted ${label} nudge privilege to @${username}`
          : `Revoked ${label} nudge privilege for @${username}`
      );
      return;
    }
    try {
      await apiFetch(`/api/operator/nudges/users/${encodeURIComponent(username)}/privileges`, {
        method: "PUT",
        body: JSON.stringify({ channel, enabled: nextEnabled })
      });
      this.toast(
        nextEnabled
          ? `Granted ${label} nudge privilege to @${username}`
          : `Revoked ${label} nudge privilege for @${username}`
      );
      await this.loadOperator();
    } catch (err) {
      this.toast(err instanceof Error ? err.message : "Failed to update nudge privilege");
    }
  }

  async saveUserNudgeDestination(
    username: string,
    channel: OperatorNudgeChannel,
    rawTarget: string,
    rawToken: string
  ): Promise<{ ok: boolean; error?: string }> {
    const target = rawTarget.trim();
    const token = rawToken.trim();
    const meta = OPERATOR_NUDGE_CHANNELS.find((c) => c.id === channel);
    if (this.mockMode) {
      const row = this.operatorUserNudges.find((r) => r.username === username);
      if (!row) return { ok: false, error: "User not found." };
      if (!target) {
        const nextDests = { ...row.destinations };
        delete nextDests[channel];
        row.destinations = nextDests;
        this.toast(`Cleared ${channel} destination for @${username}`);
        return { ok: true };
      }
      if (meta?.needsToken) {
        let parsed: URL;
        try {
          parsed = new URL(target);
        } catch {
          return { ok: false, error: "Enter a valid HTTPS URL." };
        }
        if (parsed.protocol !== "https:") {
          return { ok: false, error: "Destination URL must use https://." };
        }
        const hostAllowed = this.nudgeAllowlist.some((h) => h.host === parsed.hostname.toLowerCase());
        if (!hostAllowed) {
          return { ok: false, error: `Host ${parsed.hostname} is not in the nudge allowlist.` };
        }
        if (
          channel === "claude" &&
          (parsed.hostname !== "api.anthropic.com" ||
            !parsed.pathname.startsWith("/v1/claude_code/routines/") ||
            !parsed.pathname.endsWith("/fire"))
        ) {
          return {
            ok: false,
            error: "Claude destination must match https://api.anthropic.com/v1/claude_code/routines/.../fire."
          };
        }
        const existingHasToken = Boolean(row.destinations[channel]?.hasToken);
        if (!token && !existingHasToken) {
          return { ok: false, error: "Provide a bearer token for this destination." };
        }
        row.destinations = { ...row.destinations, [channel]: { target, hasToken: true } };
      } else {
        if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(target)) {
          return { ok: false, error: "Enter a valid email address." };
        }
        row.destinations = { ...row.destinations, [channel]: { target } };
      }
      if (!row.allowedChannels.includes(channel)) {
        row.allowedChannels = [...row.allowedChannels, channel];
      }
      this.toast(`Saved ${meta?.label ?? channel} destination for @${username}`);
      return { ok: true };
    }
    try {
      await apiFetch(`/api/operator/nudges/users/${encodeURIComponent(username)}/destinations`, {
        method: "PUT",
        body: JSON.stringify({
          channel,
          target,
          token: token || undefined
        })
      });
      this.toast(
        target
          ? `Saved ${meta?.label ?? channel} destination for @${username}`
          : `Cleared ${meta?.label ?? channel} destination for @${username}`
      );
      await this.loadOperator();
      return { ok: true };
    } catch (err) {
      return { ok: false, error: err instanceof Error ? err.message : "Could not save destination." };
    }
  }
}

export const store = new ParleyStore();
