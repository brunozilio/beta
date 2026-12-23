import { drawn, logo, markOf } from "./logos.js";
import { modelLabel } from "./models.js";
import { t } from "./words.js";

const GEMINI = "M11.04 19.32Q12 21.51 12 24q0-2.49.93-4.68.96-2.19 2.58-3.81t3.81-2.55Q21.51 12 24 12q-2.49 0-4.68-.93a12.3 12.3 0 0 1-3.81-2.58 12.3 12.3 0 0 1-2.58-3.81Q12 2.49 12 0q0 2.49-.96 4.68-.93 2.19-2.55 3.81a12.3 12.3 0 0 1-3.81 2.58Q2.49 12 0 12q2.49 0 4.68.96 2.19.93 3.81 2.55t2.55 3.81";

const MAKERS = [
  { id: "anthropic", name: "Anthropic", like: /^claude|^(opus|sonnet|haiku|fable)\b/, brand: "claude" },
  { id: "openai", name: "OpenAI", like: /^(gpt|chatgpt|codex|o\d)/, brand: "openai" },
  { id: "google", name: "Google", like: /^(gemini|gemma)/, mark: GEMINI },
  { id: "xai", name: "xAI", like: /^grok/, brand: "grok" },
  { id: "amazon", name: "Amazon", like: /^(nova|amazon)/ },
  { id: "meta", name: "Meta", like: /^(llama|meta)/ },
  { id: "mistral", name: "Mistral", like: /^(mistral|codestral|devstral|magistral|ministral)/ },
  { id: "deepseek", name: "DeepSeek", like: /^deepseek/ },
  { id: "qwen", name: "Qwen", like: /^(qwen|qwq)/ },
  { id: "moonshot", name: "Moonshot AI", like: /^(kimi|moonshot)/ },
  { id: "zai", name: "Z.ai", like: /^glm/ },
  { id: "minimax", name: "MiniMax", like: /^minimax/ },
];
const OTHER = "other";

export function makerOf(model) {
  const id = String(model || "").toLowerCase();
  return MAKERS.find((each) => each.like.test(id)) || { id: OTHER, name: "" };
}

export const makerName = (maker) => maker.name || t("Other");

export function makerMark(maker) {
  if (maker.id === OTHER) return null;
  if (maker.brand) return logo(maker.brand);
  return maker.mark ? drawn(maker.mark) : markOf({ label: makerName(maker) });
}

export function byMaker(rows) {
  const order = [...MAKERS.map((each) => each.id), OTHER];
  const groups = new Map();
  for (const row of rows) {
    const maker = makerOf(row.name);
    if (!groups.has(maker.id)) groups.set(maker.id, { maker, rows: [] });
    groups.get(maker.id).rows.push(row);
  }
  return [...groups.values()].sort((one, other) => order.indexOf(one.maker.id) - order.indexOf(other.maker.id));
}

export function modelTitle(row, rows) {
  const label = modelLabel(row.name);
  return rows.filter((each) => modelLabel(each.name) === label).length > 1 ? row.name : label;
}
