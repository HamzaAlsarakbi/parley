export type WebAuthnOperation = "get" | "create";

export interface WebAuthnEnv {
  isSecureContext?: boolean;
  PublicKeyCredential?: unknown;
  credentials?: {
    get?: unknown;
    create?: unknown;
  } | null;
}

export type WebAuthnSupportResult =
  | { supported: true }
  | {
      supported: false;
      reason: "insecure_context" | "unsupported_browser";
      message: string;
    };

export interface RawChallengeOpts {
  publicKey: Record<string, unknown>;
}

function defaultEnv(): WebAuthnEnv {
  if (typeof window === "undefined" || typeof navigator === "undefined") {
    return {};
  }
  return {
    isSecureContext: window.isSecureContext,
    PublicKeyCredential: window.PublicKeyCredential,
    credentials: navigator.credentials
  };
}

export function checkWebAuthnSupport(
  op: WebAuthnOperation,
  env?: WebAuthnEnv
): WebAuthnSupportResult {
  const current = env ?? defaultEnv();

  if (current.isSecureContext === false) {
    return {
      supported: false,
      reason: "insecure_context",
      message: "Passkeys require HTTPS or localhost."
    };
  }

  const pkc = current.PublicKeyCredential;
  const hasPkc =
    typeof pkc === "function" || (typeof pkc === "object" && pkc !== null);
  const hasMethod = typeof current.credentials?.[op] === "function";

  if (!hasPkc || !hasMethod) {
    return {
      supported: false,
      reason: "unsupported_browser",
      message:
        op === "get"
          ? "This browser does not support passkeys. Open Parley in Chrome, Safari, Edge, or Firefox to sign in."
          : "This browser does not support passkeys. Open this link in Chrome, Safari, Edge, or Firefox to create a passkey."
    };
  }

  return { supported: true };
}

export function ensureWebAuthn(op: WebAuthnOperation, env?: WebAuthnEnv): void {
  const res = checkWebAuthnSupport(op, env);
  if (!res.supported) {
    throw new Error(res.message);
  }
}

export function formatWebAuthnError(err: unknown, op: WebAuthnOperation): Error {
  const name =
    err && typeof err === "object" && "name" in err && typeof err.name === "string"
      ? err.name
      : null;

  switch (name) {
    case "NotSupportedError":
      return new Error(
        "This browser or device does not support passkeys. Try Chrome, Safari, Edge, or Firefox."
      );
    case "SecurityError":
      return new Error(
        "Passkeys are blocked in this browser context. Open Parley directly over HTTPS in Chrome, Safari, Edge, or Firefox."
      );
    case "NotAllowedError":
      return new Error(
        op === "get"
          ? "Passkey sign-in was cancelled, timed out, or blocked by your browser."
          : "Passkey creation was cancelled, timed out, or blocked by your browser."
      );
    case "InvalidStateError":
      return new Error("A passkey for this device is already registered.");
    case "AbortError":
      return new Error(
        op === "get" ? "Passkey sign-in was cancelled." : "Passkey registration was cancelled."
      );
    default:
      if (err instanceof Error) return err;
      return new Error(
        op === "get" ? "Passkey sign-in failed." : "Passkey registration failed."
      );
  }
}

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

function decodeDescriptors(
  list: Array<Record<string, unknown>>
): PublicKeyCredentialDescriptor[] {
  return list.map((c) => ({
    ...(c as unknown as PublicKeyCredentialDescriptor),
    id: b64uToBuf(String(c.id))
  }));
}

export function decodeCreationOptions(raw: RawChallengeOpts): CredentialCreationOptions {
  const pk = raw.publicKey;
  const user = pk.user as Record<string, unknown>;
  const publicKey: PublicKeyCredentialCreationOptions = {
    ...(pk as unknown as PublicKeyCredentialCreationOptions),
    challenge: b64uToBuf(String(pk.challenge)),
    user: {
      ...(user as unknown as PublicKeyCredentialUserEntity),
      id: b64uToBuf(String(user.id))
    }
  };
  if (Array.isArray(pk.excludeCredentials)) {
    publicKey.excludeCredentials = decodeDescriptors(
      pk.excludeCredentials as Array<Record<string, unknown>>
    );
  }
  return { publicKey };
}

export function decodeRequestOptions(raw: RawChallengeOpts): CredentialRequestOptions {
  const pk = raw.publicKey;
  const publicKey: PublicKeyCredentialRequestOptions = {
    ...(pk as unknown as PublicKeyCredentialRequestOptions),
    challenge: b64uToBuf(String(pk.challenge))
  };
  if (Array.isArray(pk.allowCredentials)) {
    publicKey.allowCredentials = decodeDescriptors(
      pk.allowCredentials as Array<Record<string, unknown>>
    );
  }
  return { publicKey };
}

export function serializeRegistration(cred: PublicKeyCredential): Record<string, unknown> {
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

export function serializeAssertion(cred: PublicKeyCredential): Record<string, unknown> {
  const resp = cred.response as AuthenticatorAssertionResponse;
  return {
    id: cred.id,
    rawId: bufToB64u(cred.rawId),
    type: cred.type,
    response: {
      clientDataJSON: bufToB64u(resp.clientDataJSON),
      authenticatorData: bufToB64u(resp.authenticatorData),
      signature: bufToB64u(resp.signature),
      userHandle:
        resp.userHandle && resp.userHandle.byteLength > 0
          ? bufToB64u(resp.userHandle)
          : null
    },
    extensions: cred.getClientExtensionResults?.() ?? {}
  };
}
