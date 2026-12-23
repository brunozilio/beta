import { OFF } from "./modelgrid.js";
import { brandOf } from "./logos.js";

export function offered(model, { models, listing }) {
  return Boolean(model) && (model === OFF || Boolean(listing) || models.includes(model));
}

export function lastPicked(picked, known) {
  const { model = "", tiers = {}, ...rest } = picked;
  const kept = Object.entries(tiers).filter(([, each]) => !each.model || offered(each.model, known));
  return { ...rest, model: offered(model, known) ? model : "", tiers: Object.fromEntries(kept) };
}

export function lacking(card, { models, listing }) {
  if (card?.state !== "failed" || !card.needs) return null;
  if (card.needs === "model") return { kind: "model", provider: "" };
  const provider = card.needs.replace(/^account:/, "");
  const back = !listing && models.some((each) => brandOf(each) === provider);
  return back ? null : { kind: "account", provider };
}

export function runsOn(card, provider, who) {
  if (card.column === "done") return false;
  const other = who === "own" ? "server" : "own";
  if (card.served?.provider === provider && card.served.from === other) return false;
  const { execute, plan_small: planSmall, build_small: buildSmall } = card.tiers || {};
  const planned = ["backlog", "planning"].includes(card.column);
  const used = [execute?.model || card.model, buildSmall?.model, ...(planned ? [card.model, planSmall?.model] : [])];
  return used.some((model) => model && brandOf(model) === provider);
}
