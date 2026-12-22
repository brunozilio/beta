const HUNK = /^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@(.*)$/;

function begin(line) {
  const found = line.match(/ b\/(.+)$/);
  return { path: found ? found[1] : line.slice(11), from: "", hunks: [], added: 0, removed: 0, binary: false, conflict: false, status: "", text: [line] };
}

function header(file, line) {
  if (line === "unmerged") file.conflict = true;
  else if (line.startsWith("new file")) file.status = "added";
  else if (line.startsWith("deleted file")) file.status = "deleted";
  else if (line.startsWith("rename from ")) {
    file.from = line.slice(12);
    file.status = "renamed";
  } else if (line.startsWith("Binary files") || line.startsWith("GIT binary patch")) file.binary = true;
}

function hunkOf(line) {
  const found = line.match(HUNK);
  const count = (value) => (value === undefined ? 1 : Number(value));
  return {
    header: line,
    context: found?.[5]?.trim() ?? "",
    oldStart: Number(found?.[1] ?? 0),
    oldCount: count(found?.[2]),
    newStart: Number(found?.[3] ?? 0),
    newCount: count(found?.[4]),
    lines: [],
  };
}

function settled(lines) {
  const out = [];
  let removed = [];
  let added = [];
  const flush = () => {
    out.push(...removed, ...added);
    removed = [];
    added = [];
  };
  for (const line of lines) {
    if (line.kind === "del") removed.push(line);
    else if (line.kind === "add") added.push(line);
    else {
      flush();
      out.push(line);
    }
  }
  flush();
  while (out.length && out[out.length - 1].kind === "ctx" && out[out.length - 1].text === "") out.pop();
  return out;
}

export function parse(text) {
  const files = [];
  let file = null;
  let hunk = null;
  let oldLine = 0;
  let newLine = 0;
  for (const line of String(text).split("\n")) {
    if (line.startsWith("diff --git ")) {
      file = begin(line);
      files.push(file);
      hunk = null;
      continue;
    }
    if (!file) continue;
    file.text.push(line);
    if (line.startsWith("@@")) {
      hunk = hunkOf(line);
      oldLine = hunk.oldStart;
      newLine = hunk.newStart;
      file.hunks.push(hunk);
    } else if (!hunk) header(file, line);
    else if (line.startsWith("+")) {
      hunk.lines.push({ kind: "add", old: "", new: newLine++, text: line.slice(1) });
      file.added += 1;
    } else if (line.startsWith("-")) {
      hunk.lines.push({ kind: "del", old: oldLine++, new: "", text: line.slice(1) });
      file.removed += 1;
    } else if (line.startsWith(" ") || line === "") hunk.lines.push({ kind: "ctx", old: oldLine++, new: newLine++, text: line.slice(1) });
  }
  for (const each of files) {
    for (const part of each.hunks) part.lines = settled(part.lines);
    if (!each.status) each.status = "modified";
    each.text = each.text.join("\n").replace(/\n+$/, "\n");
  }
  return files;
}

export function gapsOf(file) {
  let next = 1;
  let delta = 0;
  const gaps = file.hunks.map((hunk) => {
    const start = hunk.oldCount === 0 ? hunk.oldStart + 1 : hunk.oldStart;
    const gap = { from: next + delta, to: start - 1 + delta };
    delta += hunk.newCount - hunk.oldCount;
    next = start + hunk.oldCount;
    return gap;
  });
  return [...gaps, { from: next + delta, to: null }];
}
