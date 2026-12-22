import { h } from "./dom.js";
import { glyph } from "./glyphs.js";
import { t } from "./words.js";

const QUIET = { nothing: () => t("Nothing found"), differs: () => t("Differs") };

export const quietSaid = (item) => QUIET[item.quiet]?.() || "";

export const exited = (item) => item.exit !== undefined && item.exit !== null;

export function bared(item, text) {
  if (!exited(item) || item.name !== "Bash") return text;
  const at = text.indexOf("\n");
  return at < 0 ? "" : text.slice(at + 1);
}

export function failure(item) {
  const first = exited(item) ? "" : String(item.told || (item.output ?? "")).split("\n").find((line) => line.trim());
  const why = item.why || first?.trim() || "";
  return { text: exited(item) ? t("Exit {}", item.exit) : why ? "" : t("Failed|state"), tone: "bad", why, within: exited(item) };
}

export function verdict(item) {
  if (quietSaid(item)) return h("p.t-exit", {}, quietSaid(item));
  if (item.quiet || !exited(item)) return null;
  return h("div.t-exit.bad", {}, item.why ? h("p.t-why", {}, glyph("fail", 14), h("span", {}, item.why)) : null, h("p", {}, t("Ended with error {}", item.exit)));
}
