import { h, icon } from "./dom.js";
import { actionOf, sectionHead, stateOf } from "./connect.js";
import { markOf, plug } from "./logos.js";
import { ordered } from "./mcp.js";
import { t } from "./words.js";

export function catalogueOf(found, hub = false) {
  const tools = found.tools || [];
  const known = (found.catalog || []).map((entry) => {
    const tool = tools.find((each) => each.name === entry.name);
    return { ...entry, connected: Boolean(tool), from: tool?.from || "" };
  }).filter((entry) => !hub || entry.name !== "github" || entry.connected);
  const others = tools.filter((tool) => !known.some((entry) => entry.name === tool.name));
  return { known, own: others.filter((tool) => tool.from === "own"), shared: others.filter((tool) => tool.from !== "own") };
}

function serviceRow(entry, rows) {
  const connect = (label) => rows.action(label, () => rows.begin(`/tools add ${entry.name}`, { title: t("Connect {}", entry.label), mark: () => markOf(entry) }));
  const button = {
    connect: () => connect(t("Connect")),
    use: () => connect(t("Use mine")),
    disconnect: () => rows.disconnect(`tool:${entry.name}`, `/tools remove ${entry.name}`),
  }[actionOf(entry, rows.mine)]();
  return h(
    `li.set-item${entry.connected ? "" : ".off"}`,
    { "aria-label": entry.label },
    h(
      "div.set-line",
      {},
      h("span.set-tile", {}, markOf(entry)),
      h("span.set-two", {}, h("span.set-name", {}, entry.label, entry.connected ? rows.badge(entry.from) : null)),
      stateOf(entry.connected),
      button,
    ),
  );
}

function toolRow(tool, rows) {
  const own = tool.from === "own" || !rows.mine;
  return h(
    "li.set-item",
    { "aria-label": tool.name },
    h(
      "div.set-line",
      {},
      h("span.set-tile", {}, tool.kind === "mcp" ? plug() : icon("code")),
      h("span.set-two", {}, h("span.set-name", {}, tool.name, rows.badge(tool.from)), tool.address ? h("span.set-sub.mono", {}, tool.address) : null),
      stateOf(true),
      own ? rows.disconnect(`tool:${tool.name}`, `/tools remove ${tool.name}`) : null,
    ),
  );
}

export function connectorsSection(found, rows, github) {
  const { known, own, shared } = catalogueOf(found, Boolean(github));
  const total = known.length + own.length + shared.length + (github ? 1 : 0);
  const on = known.filter((each) => each.connected).length + own.length + shared.length + (github?.connected() ? 1 : 0);
  const add = h("button.btn.set-add", { type: "button", disabled: Boolean(rows.adding), onclick: rows.startAdding }, icon("plus"), t("Add MCP server"));
  return h(
    "section.set-section",
    {},
    sectionHead(t("Connectors"), `${on}/${total}`, add),
    total || rows.adding
      ? h(
      "ul.set-list",
      {},
      rows.adding?.element,
      ordered(own, rows.fresh).map((tool) => toolRow(tool, rows)),
      github?.element,
      known.map((entry) => serviceRow(entry, rows)),
      shared.map((tool) => toolRow(tool, rows)),
    )
      : h("div.set-empty", {}, t("None connected")),
  );
}
