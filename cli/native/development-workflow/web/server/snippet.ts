import { readFileSync } from "node:fs";
import { isAbsolute, join } from "node:path";
import type { Item } from "./types";

export type Place = { start: number; before: string[]; after: string[] };

const BEFORE = 2;
const AFTER = 3;

export function placeOf(content: string, written: string): Place | null {
  if (!written) return null;
  const index = content.indexOf(written);
  if (index < 0) return null;
  const all = content.split("\n");
  const start = content.slice(0, index).split("\n").length;
  const end = start + written.split("\n").length - 1;
  return { start, before: all.slice(Math.max(0, start - 1 - BEFORE), start - 1), after: all.slice(end, end + AFTER) };
}

export function place(item: Item, root: string) {
  if (item.kind !== "tool" || item.status !== "done") return;
  if (item.name !== "Edit" && item.name !== "Write") return;
  const path = String(item.input?.file_path ?? "");
  if (!path) return;
  try {
    const content = readFileSync(isAbsolute(path) ? path : join(root, path), "utf8");
    const written = item.name === "Edit" ? String(item.input?.new_string ?? "") : String(item.input?.content ?? "");
    const found = item.name === "Write" ? { start: 1, before: [], after: [] } : placeOf(content, written);
    if (found) item.place = found;
  } catch {
    return;
  }
}
