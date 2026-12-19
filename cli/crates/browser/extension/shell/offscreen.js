import { BUILD, HOME, LOGIC_KEY, SOCKET, VERSION } from "../config.js";

const RETRY_MS = 3000;
const SANDBOX_KINDS = new Set(["chrome", "ask", "cancel", "identity"]);
const link = { state: "disconnected", socket: null, retry: null, sandbox: null, code: null, expected: null, welcomed: false };

export async function worker(type, extra = {}) {
  const answer = await chrome.runtime.sendMessage({ type, ...extra });
  if (answer?.error) throw new Error(answer.error);
  return answer?.value;
}

function setState(state) {
  link.state = state;
  worker("badge", { state }).catch(() => {});
}

function later() {
  if (link.retry) return;
  link.retry = setTimeout(() => {
    link.retry = null;
    open();
  }, RETRY_MS);
}

function bytesOf(text) {
  return Uint8Array.from(atob(text), (letter) => letter.charCodeAt(0));
}

function textOf(bytes) {
  return btoa(String.fromCharCode(...bytes));
}

async function mac(key, parts) {
  const imported = await crypto.subtle.importKey("raw", key, { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  const message = new Uint8Array(await new Blob(parts).arrayBuffer());
  return new Uint8Array(await crypto.subtle.sign("HMAC", imported, message));
}

export async function verified(key, signature, code) {
  if (!key || !signature) return false;
  try {
    const imported = await crypto.subtle.importKey("raw", bytesOf(key), { name: "HMAC", hash: "SHA-256" }, false, ["verify"]);
    return await crypto.subtle.verify("HMAC", imported, bytesOf(signature), new TextEncoder().encode(code));
  } catch {
    return false;
  }
}

async function loadLogic() {
  const response = await fetch(`${HOME}/api/browser/logic.js`, { cache: "no-store" });
  if (!response.ok) throw new Error(`logic ${response.status}`);
  const code = await response.text();
  if (!(await verified(LOGIC_KEY, response.headers.get("x-logic-signature"), code))) throw new Error("the served logic is not signed by the key of this install");
  if (link.sandbox && link.code === code) return;
  link.code = code;
  link.sandbox?.remove();
  const frame = document.createElement("iframe");
  frame.src = "sandbox.html";
  const ready = new Promise((resolve) => frame.addEventListener("load", resolve, { once: true }));
  document.body.append(frame);
  link.sandbox = frame;
  await ready;
  frame.contentWindow.postMessage({ type: "init", code, homes: [HOME] }, "*");
}

function toSandbox(message) {
  link.sandbox?.contentWindow?.postMessage(message, "*");
}

function send(message) {
  if (link.socket?.readyState === WebSocket.OPEN) link.socket.send(JSON.stringify(message));
}

async function greet(socket, challenge) {
  try {
    await loadLogic();
    const me = await worker("identity");
    const text = new TextEncoder();
    const theirs = bytesOf(challenge);
    if (theirs.length !== 32) throw new Error("the challenge is not 32 bytes");
    const key = await mac(bytesOf(LOGIC_KEY), [text.encode("browser socket")]);
    const nonce = crypto.getRandomValues(new Uint8Array(32));
    link.expected = textOf(await mac(key, [text.encode("hub"), nonce, theirs]));
    const proof = textOf(await mac(key, [text.encode("extension"), theirs, text.encode(me.deviceId)]));
    socket.send(JSON.stringify({ type: "hello", ...me, version: VERSION, build: BUILD, nonce: textOf(nonce), proof }));
  } catch {
    socket.close();
  }
}

function welcome(proof) {
  if (!link.expected || proof !== link.expected) {
    link.socket?.close();
    return;
  }
  link.expected = null;
  link.welcomed = true;
  setState("connected");
}

function receive(socket, raw) {
  let message;
  try {
    message = JSON.parse(raw);
  } catch {
    return;
  }
  if (socket !== link.socket) return;
  if (message.type === "reload") worker("reload", { build: message.build }).catch(() => {});
  else if (message.type === "challenge" && !link.welcomed) greet(socket, String(message.nonce || ""));
  else if (message.type === "welcome" && !link.welcomed) welcome(message.proof);
  else if (!link.welcomed) return;
  else if (message.type === "ping") send({ type: "pong" });
  else toSandbox({ type: "server", message });
}

function open() {
  const current = link.socket;
  if (current && (current.readyState === WebSocket.CONNECTING || current.readyState === WebSocket.OPEN)) return;
  let opened;
  try {
    opened = new WebSocket(SOCKET);
  } catch {
    later();
    return;
  }
  link.socket = opened;
  link.expected = null;
  link.welcomed = false;
  setState("connecting");
  opened.onmessage = (event) => receive(opened, event.data);
  opened.onclose = () => {
    if (link.socket !== opened) return;
    link.socket = null;
    link.welcomed = false;
    setState("disconnected");
    later();
  };
  opened.onerror = () => {};
}

window.addEventListener("message", async (event) => {
  const message = event.data;
  if (!link.sandbox || event.source !== link.sandbox.contentWindow || !message) return;
  if (message.type === "send" && link.welcomed) send(message.message);
  if (message.type !== "call" || !SANDBOX_KINDS.has(message.kind)) return;
  try {
    const value = await worker(message.kind, message.payload);
    toSandbox({ type: "answer", id: message.id, value });
  } catch (error) {
    toSandbox({ type: "answer", id: message.id, error: String(error?.message || error) });
  }
});

chrome.runtime.onMessage.addListener((message) => {
  if (message?.type === "shell-event") toSandbox({ type: "event", name: message.name, args: message.args });
  return false;
});

open();
