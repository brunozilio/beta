import { BUILD, HOME, LOGIC_KEY, SOCKET, VERSION } from "../config.js";

const RETRY_MS = 3000;
const SANDBOX_KINDS = new Set(["chrome", "ask", "cancel", "identity"]);
const link = { state: "disconnected", socket: null, retry: null, sandbox: null, code: null };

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

function receive(raw) {
  let message;
  try {
    message = JSON.parse(raw);
  } catch {
    return;
  }
  if (message.type === "ping") send({ type: "pong" });
  else if (message.type === "reload") worker("reload", { build: message.build }).catch(() => {});
  else toSandbox({ type: "server", message });
}

async function hello() {
  const me = await worker("identity");
  return { type: "hello", ...me, version: VERSION, build: BUILD };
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
  setState("connecting");
  opened.onopen = async () => {
    try {
      await loadLogic();
      opened.send(JSON.stringify(await hello()));
      setState("connected");
    } catch {
      opened.close();
    }
  };
  opened.onmessage = (event) => receive(event.data);
  opened.onclose = () => {
    if (link.socket !== opened) return;
    link.socket = null;
    setState("disconnected");
    later();
  };
  opened.onerror = () => {};
}

window.addEventListener("message", async (event) => {
  const message = event.data;
  if (!link.sandbox || event.source !== link.sandbox.contentWindow || !message) return;
  if (message.type === "send") send(message.message);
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
