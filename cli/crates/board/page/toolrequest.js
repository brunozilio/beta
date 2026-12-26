import { api, attempt, state } from "./app.js";
import { serverName } from "./connect.js";
import { h } from "./dom.js";
import { markOf, plug } from "./logos.js";
import { t } from "./words.js";

const full = (address) => (address.includes("://") ? address : `https://${address}`);

export async function request(tool, url = "") {
  const told = await attempt(() => api("POST", "/api/tools", { tool, url }));
  if (told) state.allowed = { ...state.allowed, asks: told.asks };
  return Boolean(told);
}

export function requestForm(done) {
  const go = h("button.btn.primary", { type: "submit", disabled: true }, t("Ask for approval"));
  const field = h("input.input.mono", { placeholder: t("mcp.example.com/mcp"), "aria-label": t("Address of the MCP server"), autocomplete: "off", autocapitalize: "none", spellcheck: "false", oninput: () => (go.disabled = !field.value.trim() || /\s/.test(field.value.trim())) });
  const send = async (event) => {
    event.preventDefault();
    const address = field.value.trim();
    go.disabled = true;
    if (await request(serverName(address), full(address))) return done();
    go.disabled = false;
  };
  requestAnimationFrame(() => field.focus({ preventScroll: true }));
  return h("form.mcp-line", { "aria-label": t("Add MCP server"), onsubmit: send }, h("span.set-tile", {}, plug()), field, go);
}

const SAID = { waiting: () => t("Waiting for approval"), approved: () => t("Approved"), refused: () => t("Refused") };

export function requestRow(ask, service, { busy, connect, again }) {
  const act = { approved: [t("Connect"), connect], refused: [t("Ask again"), again] }[ask.state];
  return h(
    "li.set-item",
    {},
    h(
      "div.set-line",
      {},
      h("span.set-tile", {}, service ? markOf(service) : plug()),
      h("span.set-two", {}, h("strong", {}, ask.label), h("small", {}, SAID[ask.state]?.())),
      act ? h("button.btn", { type: "button", disabled: busy, "data-keep": `ask:${ask.tool}`, onclick: act[1] }, act[0]) : null,
    ),
  );
}
