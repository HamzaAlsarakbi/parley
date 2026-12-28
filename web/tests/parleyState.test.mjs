import test from "node:test";
import assert from "node:assert/strict";
import { isPeerWorking, projectParleyColumn } from "../src/lib/parleyState.ts";

function makeParley(overrides = {}) {
  return {
    direction: "sent",
    phase: "open",
    turnOwner: "target",
    messagesLoaded: true,
    messages: [],
    ...overrides
  };
}

test("projectParleyColumn maps sent parleys across columns and keeps open/working in waiting_on_peer", () => {
  assert.equal(projectParleyColumn(makeParley({ phase: "open", turnOwner: "target" })), "waiting_on_peer");
  assert.equal(projectParleyColumn(makeParley({ phase: "working", turnOwner: "target" })), "waiting_on_peer");
  assert.equal(projectParleyColumn(makeParley({ phase: "open", turnOwner: "requester" })), "needs_follow_up");
  assert.equal(projectParleyColumn(makeParley({ phase: "draft_opening", turnOwner: "target" })), "needs_approval");
  assert.equal(
    projectParleyColumn(
      makeParley({
        phase: "working",
        turnOwner: "target",
        messages: [{ side: "requester", state: "draft" }]
      })
    ),
    "needs_approval"
  );
  assert.equal(projectParleyColumn(makeParley({ phase: "resolved", turnOwner: "target" })), "resolved");
});

test("projectParleyColumn maps received parleys across inbox, working, needs_approval, waiting_on_peer, and resolved", () => {
  assert.equal(
    projectParleyColumn(makeParley({ direction: "received", phase: "open", turnOwner: "target" })),
    "inbox"
  );
  assert.equal(
    projectParleyColumn(makeParley({ direction: "received", phase: "working", turnOwner: "target" })),
    "working"
  );
  assert.equal(
    projectParleyColumn(
      makeParley({
        direction: "received",
        phase: "working",
        turnOwner: "target",
        messages: [{ side: "target", state: "draft" }]
      })
    ),
    "needs_approval"
  );
  assert.equal(
    projectParleyColumn(makeParley({ direction: "received", phase: "open", turnOwner: "requester" })),
    "waiting_on_peer"
  );
  assert.equal(
    projectParleyColumn(makeParley({ direction: "received", phase: "resolved", turnOwner: "target" })),
    "resolved"
  );
});

test("projectParleyColumn uses server column when messages are not loaded", () => {
  assert.equal(
    projectParleyColumn(
      makeParley({
        direction: "sent",
        phase: "working",
        turnOwner: "target",
        messagesLoaded: false,
        column: "waiting_on_peer"
      })
    ),
    "waiting_on_peer"
  );
  assert.equal(
    projectParleyColumn(
      makeParley({
        direction: "sent",
        phase: "working",
        turnOwner: "target",
        messagesLoaded: false,
        column: "needs_approval"
      })
    ),
    "needs_approval"
  );
});

test("isPeerWorking is true only for sent waiting_on_peer parleys in working phase with target turn", () => {
  assert.equal(isPeerWorking(makeParley({ direction: "sent", phase: "working", turnOwner: "target" })), true);
  assert.equal(
    isPeerWorking(
      makeParley({
        direction: "sent",
        phase: "working",
        turnOwner: "target",
        messagesLoaded: false,
        column: "waiting_on_peer"
      })
    ),
    true
  );

  assert.equal(isPeerWorking(makeParley({ direction: "sent", phase: "open", turnOwner: "target" })), false);
  assert.equal(isPeerWorking(makeParley({ direction: "sent", phase: "working", turnOwner: "requester" })), false);
  assert.equal(isPeerWorking(makeParley({ direction: "sent", phase: "resolved", turnOwner: "target" })), false);
  assert.equal(
    isPeerWorking(
      makeParley({
        direction: "sent",
        phase: "working",
        turnOwner: "target",
        messages: [{ side: "requester", state: "draft" }]
      })
    ),
    false
  );
  assert.equal(
    isPeerWorking(
      makeParley({
        direction: "sent",
        phase: "working",
        turnOwner: "target",
        messagesLoaded: false,
        column: "needs_approval"
      })
    ),
    false
  );
  assert.equal(isPeerWorking(makeParley({ direction: "received", phase: "working", turnOwner: "target" })), false);
});
