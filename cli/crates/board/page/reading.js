import { parse } from "./patch.js";
import { viewedOf } from "./inboxreview.js";
import { fingerprint, viewedNow } from "./reviewfiles.js";
import { awaitedOf, clustersOf, left, reviewed, startOf, stepped } from "./reviewmap.js";

export function createReading(id, doc, storage = globalThis.localStorage) {
  let viewed = viewedOf(id, storage);
  let read = { diff: undefined, map: "", waiting: false };

  const reading = {
    files: [],
    clusters: [],
    waiting: false,
    picked: -1,
    current: "",
    version: 0,
    cluster: () => reading.clusters[reading.picked] || null,
    viewed: (path) => Boolean(viewed[path]),
    refresh,
    mark,
    pick: (index) => (reading.picked = stepped(reading.clusters.length, index, 0)),
    counted,
  };

  function keep() {
    try {
      storage.setItem(`board.review.viewed.${id}`, JSON.stringify(viewed));
    } catch {
      return;
    }
  }

  function refresh(card) {
    const diff = card?.worktree ? doc.diff || "" : "";
    const waiting = Boolean(card?.worktree && doc.diff === null && !doc.diffError && doc.early);
    const known = waiting ? doc.early : doc.map;
    const map = JSON.stringify(known ?? null);
    if (diff === read.diff && map === read.map && waiting === read.waiting) return;
    read = { diff, map, waiting };
    const named = reading.cluster()?.name;
    reading.files = parse(diff);
    reading.waiting = waiting;
    reading.clusters = waiting ? awaitedOf(known) : clustersOf(known, reading.files);
    reading.version += 1;
    if (reading.files.length) {
      viewed = viewedNow(viewed, reading.files);
      keep();
    }
    const kept = reading.clusters.findIndex((each) => each.name === named);
    reading.picked = kept < 0 && reading.clusters.length ? startOf(known, reading.clusters) : kept;
  }

  function mark(paths, on) {
    for (const path of paths) {
      const file = reading.files.find((each) => each.path === path);
      if (on && file) viewed[path] = fingerprint(file.text);
      else delete viewed[path];
    }
    keep();
  }

  function counted() {
    const { files, clusters, waiting } = reading;
    if (waiting) return { done: 0, all: 0, clustered: false, here: false };
    const now = reading.cluster();
    if (clusters.length) return { done: clusters.length - left(clusters, reading.viewed), all: clusters.length, clustered: true, here: Boolean(now && reviewed(now, reading.viewed)) };
    return { done: files.filter((file) => reading.viewed(file.path)).length, all: files.length, clustered: false, here: false };
  }

  return reading;
}
