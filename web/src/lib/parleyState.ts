export interface ParleyStateView {
  direction: "received" | "sent";
  phase: "draft_opening" | "open" | "working" | "resolved";
  turnOwner: "target" | "requester";
  column?: string;
  messagesLoaded?: boolean;
  messages: ReadonlyArray<{ side: "requester" | "target"; state: "sent" | "draft" }>;
}

export function projectParleyColumn(p: ParleyStateView): string {
  if (!p.messagesLoaded && p.column) return p.column;
  const targetDraft = p.messages.find((m) => m.side === "target" && m.state === "draft");
  const reqDraft = p.messages.find((m) => m.side === "requester" && m.state === "draft");
  if (p.phase === "resolved") return "resolved";
  if (p.direction === "received") {
    if (targetDraft) return "needs_approval";
    if (p.turnOwner === "target" && p.phase === "working") return "working";
    if (p.turnOwner === "target") return "inbox";
    return "waiting_on_peer";
  }
  if (reqDraft || p.phase === "draft_opening") return "needs_approval";
  if (p.turnOwner === "requester") return "needs_follow_up";
  return "waiting_on_peer";
}

export function isPeerWorking(p: ParleyStateView): boolean {
  return (
    p.direction === "sent" &&
    projectParleyColumn(p) === "waiting_on_peer" &&
    p.phase === "working" &&
    p.turnOwner === "target"
  );
}
