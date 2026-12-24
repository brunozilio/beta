const KEPT = "language";

let spoken = { language: "en", words: {} };

export const language = () => spoken.language;

function kept() {
  return localStorage.getItem(KEPT) || navigator.language || "";
}

export async function learn() {
  const answer = await fetch(`/api/words?language=${encodeURIComponent(kept())}`).catch(() => null);
  if (answer?.ok) spoken = await answer.json();
  document.documentElement.lang = spoken.language;
  return answer?.ok ? spoken : null;
}

function said(text) {
  return spoken.words[text] ?? text.split("|")[0];
}

function pieces(text, values) {
  let next = 0;
  return said(text)
    .split(/(\{\d*\})/)
    .map((piece) => (/^\{\d*\}$/.test(piece) ? (values[piece === "{}" ? next++ : Number(piece.slice(1, -1))] ?? "") : piece))
    .filter((piece) => piece !== "");
}

export function t(text, ...values) {
  return pieces(text, values).join("");
}

export function around(text, ...nodes) {
  return pieces(text, nodes);
}

export function many(one, several, count, ...values) {
  const form = new Intl.PluralRules(spoken.language).select(count) === "one" ? one : several;
  return t(form, count, ...values);
}

export function spoke(path) {
  return `${path}${path.includes("?") ? "&" : "?"}language=${spoken.language}`;
}

export function money(amount) {
  return new Intl.NumberFormat(spoken.language, { style: "currency", currency: "USD" }).format(amount);
}

export function currency() {
  const parts = new Intl.NumberFormat(spoken.language, { style: "currency", currency: "USD" }).formatToParts(0);
  return parts.find((each) => each.type === "currency")?.value || "$";
}

export function speak(language, words) {
  spoken = { language, words };
}
