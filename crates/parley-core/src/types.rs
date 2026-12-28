use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

pub const DEFAULT_MAX_TURNS: i64 = 6;
pub const MIN_MAX_TURNS: i64 = 0;
pub const MAX_MAX_TURNS: i64 = 20;
pub const RESOLVED_RETENTION_DAYS: i64 = 14;
pub const MAX_LONG_POLL_SECS: u64 = 55;
pub const DEFAULT_LONG_POLL_SECS: u64 = 45;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutonomyMode {
    Approve,
    Auto,
}

impl AutonomyMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Approve => "approve",
            Self::Auto => "auto",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "approve" => Some(Self::Approve),
            "auto" => Some(Self::Auto),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Availability {
    Online,
    Idle,
    Paused,
}

impl Availability {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Online => "online",
            Self::Idle => "idle",
            Self::Paused => "paused",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShareScope {
    AllThreads,
    Project,
    Thread,
}

impl ShareScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AllThreads => "all_threads",
            Self::Project => "project",
            Self::Thread => "thread",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "all_threads" => Some(Self::AllThreads),
            "project" => Some(Self::Project),
            "thread" => Some(Self::Thread),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParleyPhase {
    DraftOpening,
    Open,
    Working,
    Resolved,
}

impl ParleyPhase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DraftOpening => "draft_opening",
            Self::Open => "open",
            Self::Working => "working",
            Self::Resolved => "resolved",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "draft_opening" => Some(Self::DraftOpening),
            "open" => Some(Self::Open),
            "working" => Some(Self::Working),
            "resolved" => Some(Self::Resolved),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Requester,
    Target,
}

impl Side {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Requester => "requester",
            Self::Target => "target",
        }
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::Requester => Self::Target,
            Self::Target => Self::Requester,
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "requester" => Some(Self::Requester),
            "target" => Some(Self::Target),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageState {
    Sent,
    Draft,
}

impl MessageState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sent => "sent",
            Self::Draft => "draft",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "sent" => Some(Self::Sent),
            "draft" => Some(Self::Draft),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HoldReason {
    ApprovalRequired,
    DraftRequested,
    TurnCapReached,
}

impl HoldReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ApprovalRequired => "approval_required",
            Self::DraftRequested => "draft_requested",
            Self::TurnCapReached => "turn_cap_reached",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "approval_required" => Some(Self::ApprovalRequired),
            "draft_requested" => Some(Self::DraftRequested),
            "turn_cap_reached" => Some(Self::TurnCapReached),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PingChannel {
    Discord,
    Telegram,
    Email,
    Dot,
    Grokbot,
    Claude,
    Muse,
}

impl PingChannel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Discord => "discord",
            Self::Telegram => "telegram",
            Self::Email => "email",
            Self::Dot => "dot",
            Self::Grokbot => "grokbot",
            Self::Claude => "claude",
            Self::Muse => "muse",
        }
    }

    pub fn parse_operator_nudge(s: &str) -> Option<Self> {
        match s {
            "email" => Some(Self::Email),
            "dot" => Some(Self::Dot),
            "grokbot" => Some(Self::Grokbot),
            "claude" => Some(Self::Claude),
            "muse" => Some(Self::Muse),
            _ => None,
        }
    }

    pub fn is_operator_nudge(self) -> bool {
        matches!(
            self,
            Self::Email | Self::Dot | Self::Grokbot | Self::Claude | Self::Muse
        )
    }
}

#[derive(Debug, Clone, Copy)]
pub struct NudgePreset {
    pub id: &'static str,
    pub text: &'static str,
}

pub const NUDGE_PRESETS: &[NudgePreset] = &[
    NudgePreset {
        id: "yalla",
        text: "yalla ya gawad",
    },
    NudgePreset {
        id: "wake",
        text: "wake up your thread, my agent is waiting",
    },
    NudgePreset {
        id: "check",
        text: "quick nudge on this Parley when you have a sec",
    },
];

pub fn find_nudge_preset(id: &str) -> Option<&'static NudgePreset> {
    NUDGE_PRESETS.iter().find(|p| p.id == id)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserSummary {
    pub id: String,
    pub username: String,
    pub operator: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeCounts {
    pub inbox: i64,
    pub needs_approval: i64,
    pub needs_follow_up: i64,
    pub resolved: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeResponse {
    pub username: String,
    pub operator: bool,
    pub joined: DateTime<Utc>,
    pub session_expires: Option<DateTime<Utc>>,
    pub counts: MeCounts,
    #[serde(default)]
    pub news_unread: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeedbackView {
    pub id: String,
    pub user: Option<String>,
    pub kind: String,
    pub text: String,
    pub done: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThreadView {
    pub id: String,
    pub owner: String,
    pub project: String,
    pub slug: String,
    pub address: String,
    pub title: String,
    pub description: String,
    pub paused: bool,
    pub availability: Availability,
    pub default_autonomy: AutonomyMode,
    pub default_max_turns: i64,
    pub last_seen_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectWithThreads {
    pub id: String,
    pub slug: String,
    pub description: String,
    pub threads: Vec<ThreadView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageView {
    pub id: String,
    pub seq: i64,
    pub author: String,
    pub side: Side,
    pub state: MessageState,
    pub hold_reason: Option<HoldReason>,
    pub source: String,
    pub body: String,
    pub created_at: DateTime<Utc>,
    pub sent_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParleySummary {
    pub id: String,
    pub direction: String,
    pub column: String,
    pub peer: String,
    pub owner: String,
    pub project: String,
    pub thread: String,
    pub thread_address: String,
    pub thread_availability: Availability,
    pub requester_thread: Option<String>,
    pub subject: String,
    pub snippet: String,
    pub phase: ParleyPhase,
    pub turn_owner: Side,
    pub sent_turns: i64,
    pub auto_turns_used: i64,
    pub max_turns: i64,
    pub autonomy_mode: AutonomyMode,
    pub has_own_draft: bool,
    pub draft_hold_reason: Option<HoldReason>,
    pub resolution_summary: Option<String>,
    pub resolved_at: Option<DateTime<Utc>>,
    pub resolved_days_left: Option<i64>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParleyDetail {
    pub summary: ParleySummary,
    pub messages: Vec<MessageView>,
    #[serde(default)]
    pub peer_ping_channels: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerSharingEntry {
    pub username: String,
    pub all_threads: bool,
    pub projects: Vec<String>,
    pub threads: Vec<String>,
    pub autonomy: String,
    pub max_turns: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceView {
    pub id: String,
    pub name: String,
    pub prefix: String,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasskeyView {
    pub id: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhookView {
    pub id: String,
    pub name: String,
    pub url: String,
    pub events: Vec<String>,
    pub last_status: Option<String>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchDispatchEvent {
    pub event_id: i64,
    pub parley_id: String,
    pub msg_seq: i64,
    pub thread_address: String,
    pub project: String,
    pub thread: String,
    pub sender: String,
    pub subject: String,
    pub body: String,
    pub turn_count: i64,
    pub max_turns: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiErrorBody {
    pub error: String,
    pub message: String,
}
