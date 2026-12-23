import test from "node:test";
import assert from "node:assert/strict";
import {
  checkWebAuthnSupport,
  decodeCreationOptions,
  decodeRequestOptions,
  ensureWebAuthn,
  formatWebAuthnError,
  serializeAssertion,
  serializeRegistration
} from "../src/lib/webauthn.ts";

test("checkWebAuthnSupport succeeds with minimum standard WebAuthn primitives", () => {
  const minimalPkc = function PublicKeyCredential() {};
  const env = {
    isSecureContext: true,
    PublicKeyCredential: minimalPkc,
    credentials: {
      get: async () => null,
      create: async () => null
    }
  };

  assert.deepEqual(checkWebAuthnSupport("get", env), { supported: true });
  assert.deepEqual(checkWebAuthnSupport("create", env), { supported: true });
  assert.doesNotThrow(() => ensureWebAuthn("get", env));
  assert.doesNotThrow(() => ensureWebAuthn("create", env));
});

test("checkWebAuthnSupport reports insecure_context when isSecureContext is false", () => {
  const env = {
    isSecureContext: false,
    PublicKeyCredential: undefined,
    credentials: undefined
  };

  const getRes = checkWebAuthnSupport("get", env);
  assert.equal(getRes.supported, false);
  assert.equal(getRes.reason, "insecure_context");
  assert.match(getRes.message, /HTTPS/i);
  assert.match(getRes.message, /localhost/i);

  const createRes = checkWebAuthnSupport("create", env);
  assert.equal(createRes.supported, false);
  assert.equal(createRes.reason, "insecure_context");
  assert.throws(() => ensureWebAuthn("get", env), /HTTPS or localhost/);
});

test("checkWebAuthnSupport reports unsupported_browser on HTTPS without PublicKeyCredential", () => {
  const env = {
    isSecureContext: true,
    PublicKeyCredential: undefined,
    credentials: {
      get: async () => null,
      create: async () => null
    }
  };

  const getRes = checkWebAuthnSupport("get", env);
  assert.equal(getRes.supported, false);
  assert.equal(getRes.reason, "unsupported_browser");
  assert.doesNotMatch(getRes.message, /HTTPS/i);
  assert.match(getRes.message, /Chrome, Safari, Edge, or Firefox/);
  assert.match(getRes.message, /sign in/i);

  const createRes = checkWebAuthnSupport("create", env);
  assert.equal(createRes.supported, false);
  assert.equal(createRes.reason, "unsupported_browser");
  assert.doesNotMatch(createRes.message, /HTTPS/i);
  assert.match(createRes.message, /Chrome, Safari, Edge, or Firefox/);
  assert.match(createRes.message, /create a passkey/i);
  assert.notEqual(getRes.message, createRes.message);
});

test("checkWebAuthnSupport checks the specific credentials method for get vs create", () => {
  const pkc = function PublicKeyCredential() {};

  const missingGet = checkWebAuthnSupport("get", {
    isSecureContext: true,
    PublicKeyCredential: pkc,
    credentials: { create: async () => null }
  });
  assert.equal(missingGet.supported, false);
  assert.equal(missingGet.reason, "unsupported_browser");
  assert.doesNotMatch(missingGet.message, /HTTPS/i);

  const missingCreate = checkWebAuthnSupport("create", {
    isSecureContext: true,
    PublicKeyCredential: pkc,
    credentials: { get: async () => null }
  });
  assert.equal(missingCreate.supported, false);
  assert.equal(missingCreate.reason, "unsupported_browser");
  assert.doesNotMatch(missingCreate.message, /HTTPS/i);

  const noCreds = checkWebAuthnSupport("get", {
    isSecureContext: true,
    PublicKeyCredential: pkc,
    credentials: null
  });
  assert.equal(noCreds.supported, false);
  assert.equal(noCreds.reason, "unsupported_browser");
});

test("checkWebAuthnSupport handles missing window/navigator in Node cleanly", () => {
  const res = checkWebAuthnSupport("get");
  assert.equal(res.supported, false);
  assert.equal(res.reason, "unsupported_browser");
});

test("formatWebAuthnError maps WebAuthn DOMException names and preserves other Errors", () => {
  const notSupported = formatWebAuthnError(
    new DOMException("Unsupported", "NotSupportedError"),
    "get"
  );
  assert.doesNotMatch(notSupported.message, /HTTPS/i);
  assert.match(notSupported.message, /Chrome, Safari, Edge, or Firefox/);

  const security = formatWebAuthnError(
    new DOMException("Blocked", "SecurityError"),
    "get"
  );
  assert.match(security.message, /blocked in this browser context/i);

  const notAllowedGet = formatWebAuthnError(
    new DOMException("Denied", "NotAllowedError"),
    "get"
  );
  assert.match(notAllowedGet.message, /sign-in/i);

  const notAllowedCreate = formatWebAuthnError(
    new DOMException("Denied", "NotAllowedError"),
    "create"
  );
  assert.match(notAllowedCreate.message, /creation/i);

  const invalidState = formatWebAuthnError(
    new DOMException("Already registered", "InvalidStateError"),
    "create"
  );
  assert.match(invalidState.message, /already registered/i);

  const abortGet = formatWebAuthnError(new DOMException("Aborted", "AbortError"), "get");
  assert.match(abortGet.message, /sign-in was cancelled/i);

  const abortCreate = formatWebAuthnError(
    new DOMException("Aborted", "AbortError"),
    "create"
  );
  assert.match(abortCreate.message, /registration was cancelled/i);

  class FakeApiError extends Error {
    status = 409;
    code = "username_taken";
  }
  const serverErr = new FakeApiError("Username 'alice' is already taken");
  assert.equal(formatWebAuthnError(serverErr, "create"), serverErr);
});

test("decodeRequestOptions and decodeCreationOptions decode base64url and preserve omitted descriptor lists", () => {
  const reqWithoutAllow = decodeRequestOptions({
    publicKey: {
      challenge: "AQID",
      rpId: "parley.hamzaalsarakbi.com"
    }
  });
  assert.deepEqual(
    [...new Uint8Array(reqWithoutAllow.publicKey.challenge)],
    [1, 2, 3]
  );
  assert.equal("allowCredentials" in reqWithoutAllow.publicKey, false);

  const reqWithAllow = decodeRequestOptions({
    publicKey: {
      challenge: "AQID",
      allowCredentials: [{ type: "public-key", id: "BAUG" }]
    }
  });
  assert.equal(reqWithAllow.publicKey.allowCredentials.length, 1);
  assert.deepEqual(
    [...new Uint8Array(reqWithAllow.publicKey.allowCredentials[0].id)],
    [4, 5, 6]
  );

  const createWithoutExclude = decodeCreationOptions({
    publicKey: {
      challenge: "AQID",
      user: { id: "BwgJ", name: "alice", displayName: "alice" }
    }
  });
  assert.deepEqual(
    [...new Uint8Array(createWithoutExclude.publicKey.challenge)],
    [1, 2, 3]
  );
  assert.deepEqual(
    [...new Uint8Array(createWithoutExclude.publicKey.user.id)],
    [7, 8, 9]
  );
  assert.equal("excludeCredentials" in createWithoutExclude.publicKey, false);

  const createWithExclude = decodeCreationOptions({
    publicKey: {
      challenge: "AQID",
      user: { id: "BwgJ", name: "alice", displayName: "alice" },
      excludeCredentials: [{ type: "public-key", id: "CgsM" }]
    }
  });
  assert.equal(createWithExclude.publicKey.excludeCredentials.length, 1);
  assert.deepEqual(
    [...new Uint8Array(createWithExclude.publicKey.excludeCredentials[0].id)],
    [10, 11, 12]
  );
});

test("serializeAssertion and serializeRegistration handle empty userHandle and missing extensions", () => {
  const buf = (...bytes) => new Uint8Array(bytes).buffer;

  const assertionEmptyHandle = serializeAssertion({
    id: "cred-1",
    rawId: buf(1, 2, 3),
    type: "public-key",
    response: {
      clientDataJSON: buf(4, 5),
      authenticatorData: buf(6, 7),
      signature: buf(8, 9),
      userHandle: new ArrayBuffer(0)
    }
  });
  assert.equal(assertionEmptyHandle.rawId, "AQID");
  assert.equal(assertionEmptyHandle.response.userHandle, null);
  assert.deepEqual(assertionEmptyHandle.extensions, {});

  const assertionWithHandle = serializeAssertion({
    id: "cred-2",
    rawId: buf(1, 2, 3),
    type: "public-key",
    response: {
      clientDataJSON: buf(4, 5),
      authenticatorData: buf(6, 7),
      signature: buf(8, 9),
      userHandle: buf(10, 11, 12)
    },
    getClientExtensionResults: () => ({ credProps: { rk: true } })
  });
  assert.equal(assertionWithHandle.response.userHandle, "CgsM");
  assert.deepEqual(assertionWithHandle.extensions, { credProps: { rk: true } });

  const reg = serializeRegistration({
    id: "cred-3",
    rawId: buf(1, 2, 3),
    type: "public-key",
    response: {
      clientDataJSON: buf(4, 5),
      attestationObject: buf(6, 7, 8)
    }
  });
  assert.equal(reg.rawId, "AQID");
  assert.equal(reg.response.attestationObject, "BgcI");
  assert.deepEqual(reg.extensions, {});
});
