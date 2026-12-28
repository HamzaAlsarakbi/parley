use crate::types::{AutonomyMode, DEFAULT_MAX_TURNS, ParleyPhase, Side};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KanbanColumn {
    Inbox,
    Working,
    NeedsApproval,
    NeedsFollowUp,
    WaitingOnPeer,
    Resolved,
}

impl KanbanColumn {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Inbox => "inbox",
            Self::Working => "working",
            Self::NeedsApproval => "needs_approval",
            Self::NeedsFollowUp => "needs_follow_up",
            Self::WaitingOnPeer => "waiting_on_peer",
            Self::Resolved => "resolved",
        }
    }
}

pub fn project_received_column(
    phase: ParleyPhase,
    turn_owner: Side,
    has_target_draft: bool,
) -> Option<KanbanColumn> {
    if phase == ParleyPhase::DraftOpening {
        return None;
    }
    if phase == ParleyPhase::Resolved {
        return Some(KanbanColumn::Resolved);
    }
    if has_target_draft {
        return Some(KanbanColumn::NeedsApproval);
    }
    if turn_owner == Side::Target {
        if phase == ParleyPhase::Working {
            return Some(KanbanColumn::Working);
        }
        return Some(KanbanColumn::Inbox);
    }
    Some(KanbanColumn::WaitingOnPeer)
}

pub fn sanitize_phase_for_viewer(phase: ParleyPhase, turn_owner: Side) -> ParleyPhase {
    if phase == ParleyPhase::Working && turn_owner != Side::Target {
        ParleyPhase::Open
    } else {
        phase
    }
}

pub fn project_sent_column(
    phase: ParleyPhase,
    turn_owner: Side,
    has_requester_draft: bool,
) -> KanbanColumn {
    if phase == ParleyPhase::Resolved {
        return KanbanColumn::Resolved;
    }
    if has_requester_draft {
        return KanbanColumn::NeedsApproval;
    }
    if turn_owner == Side::Requester {
        return KanbanColumn::NeedsFollowUp;
    }
    KanbanColumn::WaitingOnPeer
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectiveAutonomy {
    pub mode: AutonomyMode,
    pub max_turns: i64,
}

/// Resolution order from SPEC.md:
/// 1. (target_thread, peer) override
/// 2. (target_owner, peer) override
/// 3. target_thread defaults
/// 4. system default: approve, 6 turns
pub fn resolve_autonomy(
    thread_peer_override: Option<(AutonomyMode, i64)>,
    owner_peer_override: Option<(AutonomyMode, i64)>,
    thread_default: Option<(AutonomyMode, i64)>,
) -> EffectiveAutonomy {
    let (mode, max_turns) = thread_peer_override
        .or(owner_peer_override)
        .or(thread_default)
        .unwrap_or((AutonomyMode::Approve, DEFAULT_MAX_TURNS));
    EffectiveAutonomy {
        mode,
        max_turns: max_turns.clamp(0, 20),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_sided_drafts_do_not_collide_or_leak() {
        // Target holds a draft while turn_owner is still Target:
        // Target sees NeedsApproval, Requester sees WaitingOnPeer (no draft leak).
        assert_eq!(
            project_received_column(ParleyPhase::Open, Side::Target, true),
            Some(KanbanColumn::NeedsApproval)
        );
        assert_eq!(
            project_sent_column(ParleyPhase::Open, Side::Target, false),
            KanbanColumn::WaitingOnPeer
        );

        // Unsubmitted opening draft is invisible to target, NeedsApproval for requester.
        assert_eq!(
            project_received_column(ParleyPhase::DraftOpening, Side::Requester, false),
            None
        );
        assert_eq!(
            project_sent_column(ParleyPhase::DraftOpening, Side::Requester, true),
            KanbanColumn::NeedsApproval
        );
    }

    #[test]
    fn autonomy_resolution_precedence() {
        let r = resolve_autonomy(
            Some((AutonomyMode::Approve, 3)),
            Some((AutonomyMode::Auto, 10)),
            Some((AutonomyMode::Auto, 8)),
        );
        assert_eq!(r.mode, AutonomyMode::Approve);
        assert_eq!(r.max_turns, 3);

        let r2 = resolve_autonomy(
            None,
            Some((AutonomyMode::Auto, 10)),
            Some((AutonomyMode::Approve, 6)),
        );
        assert_eq!(r2.mode, AutonomyMode::Auto);
        assert_eq!(r2.max_turns, 10);

        let r3 = resolve_autonomy(None, None, None);
        assert_eq!(r3.mode, AutonomyMode::Approve);
        assert_eq!(r3.max_turns, 6);
    }

    #[test]
    fn sanitize_phase_for_viewer_handles_all_phases() {
        assert_eq!(
            sanitize_phase_for_viewer(ParleyPhase::DraftOpening, Side::Requester),
            ParleyPhase::DraftOpening
        );
        assert_eq!(
            sanitize_phase_for_viewer(ParleyPhase::Open, Side::Target),
            ParleyPhase::Open
        );
        assert_eq!(
            sanitize_phase_for_viewer(ParleyPhase::Open, Side::Requester),
            ParleyPhase::Open
        );
        assert_eq!(
            sanitize_phase_for_viewer(ParleyPhase::Working, Side::Target),
            ParleyPhase::Working
        );
        assert_eq!(
            sanitize_phase_for_viewer(ParleyPhase::Working, Side::Requester),
            ParleyPhase::Open
        );
        assert_eq!(
            sanitize_phase_for_viewer(ParleyPhase::Resolved, Side::Target),
            ParleyPhase::Resolved
        );
        assert_eq!(
            sanitize_phase_for_viewer(ParleyPhase::Resolved, Side::Requester),
            ParleyPhase::Resolved
        );
    }

    #[test]
    fn project_sent_column_keeps_open_and_working_in_waiting_on_peer() {
        assert_eq!(
            project_sent_column(ParleyPhase::Open, Side::Target, false),
            KanbanColumn::WaitingOnPeer
        );
        assert_eq!(
            project_sent_column(ParleyPhase::Working, Side::Target, false),
            KanbanColumn::WaitingOnPeer
        );
        assert_eq!(
            project_sent_column(ParleyPhase::Working, Side::Target, true),
            KanbanColumn::NeedsApproval
        );
        assert_eq!(
            project_sent_column(ParleyPhase::Working, Side::Requester, false),
            KanbanColumn::NeedsFollowUp
        );
        assert_eq!(
            project_sent_column(ParleyPhase::Resolved, Side::Target, false),
            KanbanColumn::Resolved
        );
    }
}
