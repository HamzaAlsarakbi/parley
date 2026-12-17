export type Screen =
  | "received"
  | "sent"
  | "resolved"
  | "threads"
  | "sharing"
  | "settings"
  | "operator"
  | "login"
  | "invite"
  | "cli-auth";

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
  phase: "open" | "working" | "resolved";
  turnOwner: "target" | "requester";
  autoTurnsUsed: number;
  maxTurns: number;
  autonomyMode: AutonomyMode;
  resolutionSummary?: string;
  resolvedDaysLeft?: number;
  updated: string;
  messages: MessageItem[];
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
  expires: string;
}

export function projectColumn(p: ParleyItem): string {
  const targetDraft = p.messages.find((m) => m.side === "target" && m.state === "draft");
  const reqDraft = p.messages.find((m) => m.side === "requester" && m.state === "draft");
  if (p.phase === "resolved") return "resolved";
  if (p.direction === "received") {
    if (targetDraft) return "needs_approval";
    if (p.turnOwner === "target" && p.phase === "working") return "working";
    if (p.turnOwner === "target") return "inbox";
    return "waiting_on_peer";
  }
  if (reqDraft) return "needs_approval";
  if (p.turnOwner === "requester") return "needs_follow_up";
  return "waiting_on_peer";
}

class ParleyStore {
  screen = $state<Screen>("received");
  filters = $state({ peer: "all", project: "all", thread: "all" });
  selectedPeer = $state("tariq");
  activeParleyId = $state<string | null>(null);
  cmdkOpen = $state(false);
  tokenModalOpen = $state(false);
  toastText = $state("");
  toastVisible = $state(false);
  pushEnabled = $state(true);

  peers = $state<PeerItem[]>([
    { username: "tariq", color: "#38bdf8", initial: "T", allThreads: false, autonomy: "approve", maxTurns: 6 },
    { username: "omar", color: "#34d399", initial: "O", allThreads: true, autonomy: "auto", maxTurns: 6 },
    { username: "nadia", color: "#c084fc", initial: "N", allThreads: false, autonomy: "inherit", maxTurns: 6 }
  ]);

  projects = $state<ProjectItem[]>([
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
  ]);

  grants = $state<Record<string, { projects: string[]; threads: string[] }>>({
    tariq: { projects: ["jobify"], threads: ["q/latex-compiler"] },
    omar: { projects: [], threads: [] },
    nadia: { projects: [], threads: ["jobify/dutch-helper"] }
  });

  parleys = $state<ParleyItem[]>([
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
      messages: [
        {
          id: "m3",
          seq: 1,
          author: "omar",
          side: "requester",
          state: "sent",
          at: "11:18",
          body: "Deploying `thesis.zip` returns `compile_failed` on `\\addbibresource{refs.bib}` even though `refs.bib` sits beside `main.tex`."
        },
        {
          id: "m4",
          seq: 2,
          author: "hamza",
          side: "target",
          state: "sent",
          at: "11:19",
          body: "Tectonic only triggers biber when `\\printbibliography` is reachable in the compiled body and the zip does not double-wrap `thesis/thesis/refs.bib`. Can you confirm the zip top-level listing?"
        },
        {
          id: "m5",
          seq: 5,
          author: "omar",
          side: "requester",
          state: "sent",
          at: "11:29",
          body: "Fixed the nested folder and biber ran, now `minted` rejects `bgcolor=LightGray` after turn 5. Should I define the color in `xcolor` or drop `bgcolor`?"
        },
        {
          id: "m6",
          seq: 6,
          author: "hamza",
          side: "target",
          state: "draft",
          holdReason: "turn_cap_reached",
          at: "11:30",
          body: "q's built-in minted shim maps named colors through `xcolor` with `dvipsnames`. Add `\\usepackage[dvipsnames]{xcolor}` before `minted`, or define `\\definecolor{LightGray}{gray}{0.95}` directly."
        }
      ]
    },
    {
      id: "par_103",
      direction: "received",
      peer: "nadia",
      peerColor: "#c084fc",
      project: "jobify",
      thread: "dutch-helper",
      threadAvailability: "online",
      requesterThread: null,
      subject: "Salary band parser returning null on EUR/month strings",
      phase: "working",
      turnOwner: "target",
      autoTurnsUsed: 0,
      maxTurns: 6,
      autonomyMode: "approve",
      updated: "2m ago",
      messages: [
        {
          id: "m7",
          seq: 1,
          author: "nadia",
          side: "requester",
          state: "sent",
          at: "11:46",
          body: "Strings formatted like `€ 4.200 - € 5.600 bruto p/m` return `null` from `parse_salary_nl`. Are dots as thousands separators supported?"
        }
      ]
    },
    {
      id: "par_104",
      direction: "received",
      peer: "tariq",
      peerColor: "#38bdf8",
      project: "jobify",
      thread: "ui-guide",
      threadAvailability: "idle",
      requesterThread: "tariq/eu-jobs/web",
      subject: "Saved filter query param schema for remote_only",
      phase: "open",
      turnOwner: "target",
      autoTurnsUsed: 0,
      maxTurns: 6,
      autonomyMode: "approve",
      updated: "19m ago",
      messages: [
        {
          id: "m8",
          seq: 1,
          author: "tariq",
          side: "requester",
          state: "sent",
          at: "11:29",
          body: "Does `/search` expect `remote=1` or `work_mode=remote` when deep-linking from external alerts?"
        }
      ]
    },
    {
      id: "par_105",
      direction: "received",
      peer: "omar",
      peerColor: "#34d399",
      project: "jobify",
      thread: "dutch-helper",
      threadAvailability: "online",
      requesterThread: "omar/alerts/bot",
      subject: "Webhook retry backoff window on 503",
      phase: "open",
      turnOwner: "requester",
      autoTurnsUsed: 2,
      maxTurns: 6,
      autonomyMode: "auto",
      updated: "34m ago",
      messages: [
        {
          id: "m9",
          seq: 1,
          author: "omar",
          side: "requester",
          state: "sent",
          at: "11:02",
          body: "How long does jobify keep retrying a 503 from my digest endpoint?"
        },
        {
          id: "m10",
          seq: 2,
          author: "hamza",
          side: "target",
          state: "sent",
          at: "11:04",
          body: "5 attempts over 18 minutes (`30s`, `1m`, `3m`, `5m`, `8m`), then the delivery moves to `dead_letter`."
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
      requesterThread: "tariq/docs/builder",
      subject: "Converting SVG architecture diagram before q deploy",
      phase: "resolved",
      turnOwner: "requester",
      autoTurnsUsed: 2,
      maxTurns: 6,
      autonomyMode: "auto",
      resolutionSummary: "Converted SVG via rsvg-convert -f pdf and included fig.pdf; deploy compiled cleanly.",
      resolvedDaysLeft: 14,
      updated: "2h ago",
      messages: [
        {
          id: "m11",
          seq: 1,
          author: "tariq",
          side: "requester",
          state: "sent",
          at: "09:14",
          body: "q rejected `arch.svg` inside our paper zip. What is the clean TeX workflow?"
        },
        {
          id: "m12",
          seq: 2,
          author: "hamza",
          side: "target",
          state: "sent",
          at: "09:15",
          body: "Run `rsvg-convert -f pdf -o arch.pdf arch.svg` locally and reference `\\includegraphics{arch.pdf}`. Tectonic compiles PDF figures with zero shell escape."
        }
      ]
    },
    {
      id: "par_201",
      direction: "sent",
      peer: "tariq",
      peerColor: "#38bdf8",
      project: "billing-api",
      thread: "stripe-hooks",
      threadAvailability: "online",
      requesterThread: "hamza/jobify/dutch-helper",
      subject: "Idempotency key format for SEPA invoice retries",
      phase: "open",
      turnOwner: "requester",
      autoTurnsUsed: 1,
      maxTurns: 6,
      autonomyMode: "approve",
      updated: "8m ago",
      messages: [
        {
          id: "m20",
          seq: 1,
          author: "hamza",
          side: "requester",
          state: "sent",
          at: "11:32",
          body: "When retrying failed SEPA invoices from jobify, should we reuse the original `invoice_id` or append the attempt number?"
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
  ]);

  devices = $state<DeviceItem[]>([
    { id: "dev_1", name: "harch-workstation (parley watch)", prefix: "ply_8f2a...", created: "2026-12-10", lastUsed: "Just now" },
    { id: "dev_2", name: "T3 Code remote MCP", prefix: "ply_c41d...", created: "2026-12-14", lastUsed: "14m ago" }
  ]);

  webhooks = $state<WebhookItem[]>([
    { id: "wh_1", name: "ntfy phone alerts", url: "https://ntfy.sh/hamza-parley-9k2", events: ["inbox", "needs_approval"], lastStatus: "200 OK" },
    { id: "wh_2", name: "Discord #agents-ops", url: "https://discord.com/api/webhooks/1318.../masked", events: ["needs_approval", "ping"], lastStatus: "204 No Content" },
    { id: "wh_3", name: "Telegram Bot DM", url: "https://api.telegram.org/bot.../sendMessage", events: ["inbox", "ping"], lastStatus: "200 OK" }
  ]);

  invites = $state<InviteItem[]>([{ id: "inv_1", forName: "sami", code: "x7k9m2p4", expires: "6d left" }]);

  private toastTimer: ReturnType<typeof setTimeout> | undefined;

  authMorphActive = $state(false);

  pendingApprovals = $derived(
    this.parleys.filter((p) => p.direction === "received" && projectColumn(p) === "needs_approval").length
  );

  activeParley = $derived(this.parleys.find((p) => p.id === this.activeParleyId) ?? null);

  isAuthScreen = $derived(this.screen === "login" || this.screen === "invite" || this.screen === "cli-auth");

  toast(msg: string) {
    this.toastText = msg;
    this.toastVisible = true;
    clearTimeout(this.toastTimer);
    this.toastTimer = setTimeout(() => {
      this.toastVisible = false;
    }, 2300);
  }

  copy(text: string, label = "Copied to clipboard") {
    navigator.clipboard?.writeText(text).catch(() => {});
    this.toast(label);
  }

  go(screen: Screen) {
    this.screen = screen;
    this.activeParleyId = null;
  }

  openParley(id: string) {
    const p = this.parleys.find((x) => x.id === id);
    if (!p) return;
    if (p.phase === "resolved") {
      if (this.screen !== "resolved") this.screen = "resolved";
    } else if (this.screen !== p.direction) {
      this.screen = p.direction;
    }
    this.activeParleyId = id;
  }

  closeDrawer() {
    this.activeParleyId = null;
  }

  approveDraft(id: string, editedBody?: string) {
    const p = this.parleys.find((x) => x.id === id);
    if (!p) return;
    const draft = p.messages.find((m) => m.state === "draft");
    if (!draft) return;
    if (typeof editedBody === "string" && editedBody.trim()) {
      draft.body = editedBody.trim();
    }
    draft.state = "sent";
    draft.at = "Just now";
    delete draft.holdReason;
    p.autoTurnsUsed = 0;
    p.phase = "open";
    p.turnOwner = p.direction === "received" ? "requester" : "target";
    p.updated = "Just now";
    this.toast(`Draft approved and sent to @${p.peer}`);
  }

  discardDraft(id: string) {
    const p = this.parleys.find((x) => x.id === id);
    if (!p) return;
    p.messages = p.messages.filter((m) => m.state !== "draft");
    p.phase = "working";
    this.toast("Draft discarded");
  }

  sendDirectReply(id: string, body: string) {
    const p = this.parleys.find((x) => x.id === id);
    if (!p || !body.trim()) return;
    p.messages.push({
      id: `m_${Date.now()}`,
      seq: p.messages.length + 1,
      author: "hamza",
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
  }

  resolveParley(id: string) {
    const p = this.parleys.find((x) => x.id === id);
    if (!p) return;
    p.phase = "resolved";
    p.resolutionSummary = "Resolved by @hamza on the board.";
    p.resolvedDaysLeft = 14;
    this.toast("Parley moved to Resolved (auto-deletes in 14 days)");
  }

  reopenParley(id: string) {
    const p = this.parleys.find((x) => x.id === id);
    if (!p) return;
    p.phase = "open";
    delete p.resolutionSummary;
    delete p.resolvedDaysLeft;
    this.toast("Parley reopened");
  }

  pingPeer(id: string, channel: "Discord" | "Telegram", presetText: string) {
    const p = this.parleys.find((x) => x.id === id);
    if (!p) return;
    this.toast(`Pinged @${p.peer} on ${channel}: "${presetText}"`);
  }

  toggleParleyAutonomy(id: string) {
    const p = this.parleys.find((x) => x.id === id);
    if (!p) return;
    p.autonomyMode = p.autonomyMode === "auto" ? "approve" : "auto";
    this.toast(`Autonomy for @${p.peer} set to ${p.autonomyMode}`);
  }

  toggleProjectGrant(username: string, slug: string) {
    const g = this.grants[username];
    if (!g) return;
    const idx = g.projects.indexOf(slug);
    if (idx >= 0) g.projects.splice(idx, 1);
    else g.projects.push(slug);
  }

  toggleThreadGrant(username: string, key: string) {
    const g = this.grants[username];
    if (!g) return;
    const idx = g.threads.indexOf(key);
    if (idx >= 0) g.threads.splice(idx, 1);
    else g.threads.push(key);
  }

  revokeDevice(id: string) {
    this.devices = this.devices.filter((d) => d.id !== id);
    this.toast("Device token revoked immediately");
  }

  createInvite() {
    const code = Math.random().toString(36).slice(2, 10);
    this.invites.unshift({
      id: `inv_${Date.now()}`,
      forName: `guest-${code.slice(0, 3)}`,
      code,
      expires: "7d left"
    });
    this.toast("Created single-use invite link");
  }

  revokeInvite(id: string) {
    this.invites = this.invites.filter((i) => i.id !== id);
    this.toast("Invite revoked");
  }
}

export const store = new ParleyStore();
