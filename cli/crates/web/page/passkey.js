import { post } from "./dom.js";

const UNKNOWN = "unknown passkey";

function bytes(text) {
  const plain = atob(text.replace(/-/g, "+").replace(/_/g, "/"));
  return Uint8Array.from(plain, (each) => each.charCodeAt(0));
}

function told(buffer) {
  const plain = String.fromCharCode(...new Uint8Array(buffer ?? []));
  return btoa(plain).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

export function missing({ passkey, words }) {
  if (!passkey || !window.isSecureContext) return words.passkeyplace;
  return window.PublicKeyCredential ? null : words.passkeybrowser;
}

function refused(error, words) {
  if (error.name === "InvalidStateError") return words.passkeytaken;
  if (error.name === "SecurityError") return words.passkeyplace;
  if (error.name === "NotSupportedError") return words.passkeybrowser;
  return error.name === "NotAllowedError" || error.name === "AbortError" ? words.passkeycancelled : words.passkeyfailed;
}

async function answered(answer, words, wrong) {
  if (answer.ok) return null;
  if (answer.status === 429) return words.busy;
  const { error } = await answer.json().catch(() => ({}));
  return error === UNKNOWN ? words.passkeyunknown : (wrong?.[answer.status] ?? words.passkeyfailed);
}

export async function recognized(me) {
  const { words } = me;
  const why = missing(me);
  if (why) return why;
  try {
    const asked = await post("/api/passkey/ask");
    if (!asked.ok) return await answered(asked, words);
    const { challenge, rp } = await asked.json();
    const given = await navigator.credentials.get({ publicKey: { challenge: bytes(challenge), rpId: rp, userVerification: "required", timeout: 240000 } });
    const { clientDataJSON, authenticatorData, signature, userHandle } = given.response;
    const sent = { id: told(given.rawId), client: told(clientDataJSON), data: told(authenticatorData), signature: told(signature), user: told(userHandle) };
    return await answered(await post("/api/passkey/enter", sent), words);
  } catch (error) {
    return error instanceof TypeError ? words.lost : refused(error, words);
  }
}

export async function added(me, password, name) {
  const { words } = me;
  try {
    const asked = await post("/api/passkey/new", { password });
    if (!asked.ok) return await answered(asked, words, { 403: words.passkeypassword });
    const { challenge, rp, brand, handle, name: person, algorithm, taken } = await asked.json();
    const made = await navigator.credentials.create({
      publicKey: {
        challenge: bytes(challenge),
        rp: { id: rp, name: brand },
        user: { id: bytes(handle), name: person, displayName: person },
        pubKeyCredParams: [{ type: "public-key", alg: algorithm }],
        authenticatorSelection: { residentKey: "required", requireResidentKey: true, userVerification: "required" },
        excludeCredentials: taken.map((id) => ({ type: "public-key", id: bytes(id) })),
        attestation: "none",
        timeout: 240000,
      },
    });
    const { clientDataJSON, attestationObject } = made.response;
    const sent = { client: told(clientDataJSON), attestation: told(attestationObject), name };
    return await answered(await post("/api/passkey/add", sent), words, { 409: words.passkeytaken });
  } catch (error) {
    return error instanceof TypeError ? words.lost : refused(error, words);
  }
}

export async function removed({ words }, password, id) {
  const answer = await post("/api/passkey/remove", { password, id }).catch(() => null);
  if (answer?.status === 404) return null;
  return answer === null ? words.lost : answered(answer, words, { 403: words.passkeypassword });
}

export function device() {
  const says = (pattern) => pattern.test(navigator.userAgent);
  if (says(/iPhone/)) return "iPhone";
  if (says(/iPad/)) return "iPad";
  if (says(/Android/)) return "Android";
  if (says(/Macintosh/)) return "Mac";
  return says(/Windows/) ? "Windows" : "Passkey";
}
