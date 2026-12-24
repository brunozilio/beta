import { brand } from "./brand.js";
import { t } from "./words.js";

const SECRETS = /\b(?:bearer|basic)\s+[\w.~+/=-]{8,}|\b(?:sk|pk|rk|gh[a-z]|github_pat|glpat|xox[a-z]|AKIA|AIza|eyJ)[\w.-]{12,}|((?:api[_-]?key|token|secret|password|authorization)["']?\s*[:=]\s*["']?)[^\s"',}]+/gi;
const TITLE = 80;
const LONGEST = 4000;

export function failingOf(card) {
  const error = card.items.findLast((item) => item.kind === "error") || null;
  return { error, times: error ? Math.max(1, Number(card.repeats) || 0) : 0 };
}

export const bared = (text) => String(text ?? "").replace(SECRETS, (_, name = "") => `${name}[hidden]`).slice(0, LONGEST);

export function reportOf(card, { model, version }) {
  const { error, times } = failingOf(card);
  const text = bared(error?.text).trim();
  const line = (name, value) => (value ? `- ${name}: ${value}` : "");
  const facts = [line(t("Task"), `${card.title} (${card.id})`), line(t("Model"), model), line(t("Version"), `${brand.title} ${version}`), line(t("Attempts"), String(times))];
  const first = text.split("\n")[0];
  return { title: t("Investigate: {}", first.length > TITLE ? `${first.slice(0, TITLE - 1)}…` : first), description: [text, facts.filter(Boolean).join("\n")].join("\n\n") };
}
