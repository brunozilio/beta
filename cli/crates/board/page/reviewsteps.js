import { split } from "./dom.js";
import { reviewed } from "./reviewmap.js";

export const LISTED = 12;

const partsOf = (path) => split(path).dir.split("/").filter(Boolean);

function grouped(files, depth) {
  const groups = new Map();
  for (const file of files) {
    const dir = partsOf(file.path).slice(0, depth).join("/");
    groups.set(dir, [...(groups.get(dir) || []), file]);
  }
  return groups;
}

function tailOf(dir, dirs) {
  const parts = dir.split("/");
  const tail = (each, count) => each.split("/").slice(-count).join("/");
  let count = 2;
  while (count < parts.length && dirs.some((each) => each !== dir && tail(each, count) === tail(dir, count))) count += 1;
  return tail(dir, count) || "/";
}

export function foldersOf(files) {
  const deepest = Math.max(0, ...files.map((file) => partsOf(file.path).length));
  let groups = new Map();
  for (let depth = deepest; depth > 0; depth -= 1) {
    groups = grouped(files, depth);
    if (groups.size <= LISTED) break;
  }
  const dirs = [...groups.keys()];
  return [...groups].map(([dir, held]) => ({ dir, name: tailOf(dir, dirs), files: held }));
}

function nameOf(file, files) {
  const { base, dir } = split(file.path);
  const alone = files.filter((each) => split(each.path).base === base).length === 1;
  return alone || !dir ? base : `${dir.split("/").pop()}/${base}`;
}

export function reviewSteps({ files, clusters, picked, current, viewed }) {
  const row = (rest) => ({ ...rest, state: reviewed(rest, viewed) ? "done" : "todo", reading: true });
  const place = (path) => ({ path });
  if (clusters.length) return clusters.map((each, index) => row({ key: `cluster:${index}`, name: each.name, title: each.name, files: each.files, at: { cluster: index }, on: index === picked }));
  const folders = files.length > LISTED ? foldersOf(files) : [];
  if (folders.length > 1) return folders.map(({ dir, name, files: held }) => row({ key: `dir:${dir}`, name, title: dir || "/", files: held, side: `${held.filter((file) => viewed(file.path)).length}/${held.length}`, at: place((held.find((file) => !viewed(file.path)) || held[0]).path), on: held.some((file) => file.path === current) }));
  return files.map((file) => row({ key: `file:${file.path}`, name: nameOf(file, files), title: file.path, files: [file], at: place(file.path), on: file.path === current }));
}
