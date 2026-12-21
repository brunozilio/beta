import { parse } from "./patch.js";
import { viewedNow } from "./reviewfiles.js";
import { clustersOf, reviewed } from "./reviewmap.js";

export function viewedOf(id, storage = globalThis.localStorage) {
  try {
    return JSON.parse(storage?.getItem(`board.review.viewed.${id}`) || "null") || {};
  } catch {
    return {};
  }
}

export function progressOf(diff, map, viewed) {
  const files = diff ? parse(diff) : [];
  if (!files.length) return null;
  const kept = viewedNow(viewed, files);
  const seen = (path) => Boolean(kept[path]);
  const clusters = clustersOf(map, files);
  if (clusters.length) return { done: clusters.filter((cluster) => reviewed(cluster, seen)).length, all: clusters.length, clusters: true };
  return { done: files.filter((file) => seen(file.path)).length, all: files.length, clusters: false };
}
