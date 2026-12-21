import { h, icon, replace } from "./dom.js";
import { dialogCard } from "./dialogs.js";
import { t } from "./words.js";

export const WAYS = ["none", "token", "variable", "oauth"];
const VARIABLE = /^[A-Z0-9_]+$/;

export function serverName(address) {
  const text = String(address || "").trim();
  const at = text.indexOf("://");
  const rest = at < 0 ? text : text.slice(at + 3);
  const labels = rest.split(/[/:?]/)[0].split(".").filter(Boolean);
  const numbered = labels.every((label) => /^\d+$/.test(label));
  const label = labels.length === 0 || numbered ? "mcp" : labels.length === 1 ? labels[0] : labels[labels.length - 2];
  return [...label].map((letter) => (/^[a-z0-9]$/.test(letter.toLowerCase()) ? letter.toLowerCase() : "_")).join("");
}

export function toolsLine({ address, way, variable = "", token = "" }) {
  const url = String(address || "").trim();
  if (!url || /\s/.test(url)) return null;
  const full = url.includes("://") ? url : `https://${url}`;
  const line = `/tools add ${serverName(url)} ${full}`;
  if (way === "oauth") return `${line} oauth`;
  if (way === "token") return token.trim() ? `${line} token` : null;
  if (way !== "variable") return line;
  const named = variable.trim();
  return VARIABLE.test(named) ? `${line} ${named}` : null;
}

export function tokenAnswer(now, token) {
  const asks = now?.phase === "dialog" && now.item?.dialog?.kind === "secret";
  return asks && token.trim() ? { value: token.trim() } : null;
}

export function actionOf(account, mine) {
  if (account.connected && (account.from === "own" || !mine)) return "disconnect";
  return account.connected ? "use" : "connect";
}

export function ownParts({ own, providers, tools, sandboxed }) {
  if (!own) return [{ note: t("Your AI providers and connectors are the server's; you find them under Server.") }];
  if (!providers && !tools && !sandboxed) return [{ note: t("Connecting your own accounts needs the sandbox on this server. Ask an administrator.") }];
  if (!providers && !tools) return [{ note: t("Connecting your own AI providers and connectors is off on this server. Ask an administrator.") }];
  return [
    providers ? { part: "providers" } : { note: t("Connecting your own AI providers is off on this server. Ask an administrator.") },
    tools ? { part: "connectors" } : { note: t("Connecting your own connectors is off on this server. Ask an administrator.") },
  ];
}

let repainting = 0;

export function repainted(paint) {
  repainting += 1;
  try {
    paint();
  } finally {
    repainting -= 1;
  }
}

export function walkedAway() {
  return repainting === 0;
}

export function sectionHead(title, count, ...actions) {
  return h("div.set-head", {}, h("h2", {}, title), count ? h("span.set-count", {}, count) : null, h("span.grow"), actions);
}

export function stateOf(on, text = "") {
  return h(`span.set-state${on ? ".on" : ""}`, {}, h("i"), text || (on ? t("Connected") : t("Not connected")));
}

export function hubAction(now) {
  if (now.pending && !now.pending.problem) return "cancel";
  if (now.connected && now.from === "own") return "disconnect";
  if (!now.own) return "none";
  return now.connected ? "use" : "connect";
}

export function busy(card) {
  return card?.state === "running" || card?.state === "waiting";
}

function sent(card, text) {
  return (card?.items || []).flatMap((item, at) => (item.kind === "user" && item.text === text ? [at] : []));
}

export function asked(card, text) {
  return sent(card, text).length;
}

export function since(card, text, before) {
  const all = sent(card, text);
  return all.length > before ? card.items.slice(all[all.length - 1] + 1) : [];
}

export function ended(items, card, seen) {
  if (busy(card)) return false;
  return seen || items.some((item) => item.kind === "error" || item.kind === "console");
}
function safe(url) {
  return /^https?:\/\//.test(String(url || "")) ? url : "";
}

export function stage(items, { opened = 0, over = false, command = "" } = {}) {
  const pending = [...items].reverse().find((item) => item.kind === "dialog" && item.status === "pending");
  if (pending && command && pending.dialog?.title === command) return { phase: "failed", text: (pending.dialog.body || []).join("\n"), item: pending };
  if (pending?.dialog?.kind === "signing") {
    const { url, code, problem } = pending.dialog;
    const steps = code ? 3 : 2;
    const step = !safe(url) ? 0 : Math.min(opened, steps - 1);
    return { phase: "signing", item: pending, step, steps, url: safe(url), code: code || "", problem: problem || "" };
  }
  if (pending) return { phase: "dialog", item: pending };
  if (!over) return { phase: "working" };
  const said = [...items].reverse().find((item) => item.kind === "error" || item.kind === "console");
  if (said?.kind === "error") return { phase: "failed", text: said.text };
  return { phase: "done", text: said?.text || "" };
}

export function stepNames(steps, done) {
  const names = steps === 3 ? [t("Open the sign-in page"), t("Enter this code"), t("Waiting for approval")] : [t("Open the sign-in page"), t("Waiting for approval")];
  if (done) names[names.length - 1] = t("Connected");
  return names;
}

export function stepState(index, step, done) {
  if (done || index < step) return "done";
  return index === step ? "now" : "next";
}

function code(text) {
  return h(
    "span.cn-code",
    { "aria-label": t("Code {}", text) },
    [...text].map((letter) => (letter === "-" ? h("i") : h("kbd", {}, letter))),
  );
}

export function pasted(answer, kept) {
  const deliver = () => kept.text.trim() && answer({ value: kept.text.trim() });
  const field = h("input.input", {
    value: kept.text,
    autocomplete: "off",
    spellcheck: "false",
    "aria-label": t("Address the page ended on"),
    oninput: (event) => (kept.text = event.target.value),
    onkeydown: (event) => event.key === "Enter" && deliver(),
  });
  return h(
    "details.cn-paste",
    { open: kept.open || null, ontoggle: (event) => (kept.open = event.target.open) },
    h("summary", {}, t("The page did not load at the end?")),
    h("p", {}, t("Copy its address and paste it here.")),
    h("div.cn-in", {}, field, h("button.btn", { onclick: deliver }, t("Send"))),
  );
}

function within(index, now, act) {
  if (index !== now.step) return null;
  if (index === 0 && !now.url) return h("div.cn-in", {}, h("span.cn-wait", {}, h("span.working-mark", {}, h("i"), h("i"), h("i")), t("Getting the link…")));
  if (index === 0)
    return h(
      "div.cn-in",
      {},
      h("a.btn.primary", { href: now.url, target: "_blank", rel: "noreferrer", "data-first": "", onclick: () => act.next(1) }, t("Open the sign-in page"), icon("external")),
    );
  if (index === 1 && now.steps === 3)
    return h(
      "div.cn-in",
      {},
      code(now.code),
      h("button.btn.primary.cn-go", { "data-first": "", onclick: () => act.next(2) }, t("Continue|step"), h("kbd", {}, "↵")),
    );
  return h(
    "div.cn-in.cn-col",
    {},
    h("span.cn-wait", {}, h("span.working-mark", {}, h("i"), h("i"), h("i")), t("Waiting for approval")),
    now.code ? null : pasted(act.answer, act.kept),
  );
}

export function signingSteps(now, act) {
  const done = now.phase === "done";
  const step = done ? now.steps : now.step;
  return h(
    "ol.cn-steps",
    {},
    stepNames(now.steps, done).map((name, index) => {
      const state = stepState(index, step, done);
      return h(
        `li.cn-step.${state}`,
        { "aria-current": state === "now" ? "step" : null },
        h("span.cn-n", {}, state === "done" ? icon("check") : String(index + 1)),
        h("div.cn-body", {}, h("p.cn-name", {}, name), done ? null : within(index, now, act)),
      );
    }),
  );
}

function middle(now, act) {
  if (now.phase === "signing") return [signingSteps(now, act), now.problem ? h("p.cn-note.bad", { role: "alert" }, now.problem) : null];
  if (now.phase === "dialog") return h("div.cn-dialog", {}, dialogCard(now.item, act.answer));
  if (now.phase === "done" && act.steps) return [signingSteps({ ...now, steps: act.steps }, act), now.text ? h("p.cn-note", {}, now.text) : null];
  if (now.phase === "done") return h("p.cn-note", {}, now.text || t("Done|button"));
  if (now.phase === "failed") return h("p.cn-note.bad", { role: "alert" }, now.text);
  return h("div.cn-in.cn-pad", {}, h("span.cn-wait", {}, h("span.working-mark", {}, h("i"), h("i"), h("i")), t("Working…")));
}

export function connectBox(title, mark, act) {
  const box = h("div.dlg", { role: "dialog", "aria-modal": "true", "aria-label": title });
  const back = h("div.dlg-back", { onpointerdown: (event) => event.target === back && act.close() }, box);
  const before = document.activeElement;
  let shown = "";
  let drawn = "";

  function trap(event) {
    if (event.key !== "Tab") return;
    const stops = [...box.querySelectorAll("a[href], button:not(:disabled), input, textarea, summary")];
    if (!stops.length) return;
    const [first, last] = [stops[0], stops[stops.length - 1]];
    if (event.shiftKey && document.activeElement === first) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    }
  }
  box.addEventListener("keydown", trap);

  function paint(now) {
    const whole = JSON.stringify([now.phase, now.step, now.steps, now.url, now.code, now.problem, now.text, now.item?.id, now.item?.dialog?.problem]);
    if (whole === drawn) return;
    drawn = whole;
    const over = now.phase === "done" || now.phase === "failed";
    replace(
      box,
      h("header.dlg-head", {}, h("span.set-tile", {}, mark), h("h2", {}, title), h("button.icon-btn", { "aria-label": t("Close"), "data-tip": t("Close"), "data-keys": t("Esc"), onclick: act.close }, icon("x"))),
      middle(now, act),
      h(
        "footer.dlg-foot",
        {},
        over
          ? h("button.btn.primary", { "data-first": "", onclick: act.close }, t("Done|button"), h("kbd", {}, "↵"))
          : now.phase === "dialog"
            ? null
            : h("button.btn.ghost", { onclick: act.close }, t("Cancel"), h("kbd", {}, t("Esc"))),
      ),
    );
    const key = `${now.phase}:${now.step ?? ""}:${now.item?.id ?? ""}`;
    if (key === shown) return;
    shown = key;
    requestAnimationFrame(() => (box.querySelector("[data-first]") || box.querySelector("input, button.btn.primary, .choice") || box).focus?.({ preventScroll: true }));
  }

  return {
    element: back,
    paint,
    close: () => {
      back.remove();
      if (before?.isConnected) before.focus({ preventScroll: true });
    },
  };
}
