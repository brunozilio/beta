import { h, icon, split } from "./dom.js";
import { highlight, languageOf } from "./md.js";
import { t } from "./words.js";

export function parse(text) {
  const files = [];
  let file = null;
  let hunk = null;
  let oldLine = 0;
  let newLine = 0;
  for (const line of String(text).split("\n")) {
    if (line.startsWith("diff --git ")) {
      const found = line.match(/ b\/(.+)$/);
      file = { path: found ? found[1] : line.slice(11), hunks: [], added: 0, removed: 0, binary: false, status: "" };
      files.push(file);
      hunk = null;
      continue;
    }
    if (!file) continue;
    if (line.startsWith("new file")) file.status = "added";
    else if (line.startsWith("deleted file")) file.status = "deleted";
    else if (line.startsWith("Binary files")) file.binary = true;
    else if (line.startsWith("@@")) {
      const found = line.match(/^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@(.*)$/);
      oldLine = Number(found?.[1] ?? 0);
      newLine = Number(found?.[2] ?? 0);
      hunk = { header: line, context: found?.[3]?.trim() ?? "", lines: [] };
      file.hunks.push(hunk);
    } else if (hunk && !line.startsWith("\\")) {
      const sign = line[0];
      if (sign === "+") {
        hunk.lines.push({ kind: "add", old: "", new: newLine++, text: line.slice(1) });
        file.added += 1;
      } else if (sign === "-") {
        hunk.lines.push({ kind: "del", old: oldLine++, new: "", text: line.slice(1) });
        file.removed += 1;
      } else if (sign === " " || line === "") {
        if (line === "" && hunk.lines.length && hunk === file.hunks[file.hunks.length - 1]) {
          hunk.lines.push({ kind: "ctx", old: oldLine++, new: newLine++, text: "" });
        } else hunk.lines.push({ kind: "ctx", old: oldLine++, new: newLine++, text: line.slice(1) });
      }
    }
  }
  for (const each of files) {
    for (const part of each.hunks) {
      while (part.lines.length && part.lines[part.lines.length - 1].kind === "ctx" && part.lines[part.lines.length - 1].text === "") part.lines.pop();
    }
  }
  return files;
}

export function diffView(text, folded, onToggle) {
  const files = parse(text);
  if (!files.length) return null;
  return h(
    "div.diff-view",
    {},
    files.map((file) => {
      const closed = folded.has(file.path);
      const { base, dir } = split(file.path);
      const language = languageOf(file.path);
      const depth = { value: 0 };
      return h(
        "div.diff-file",
        { id: `file-${file.path}` },
        h(
          "div.diff-file-head",
          { onclick: () => onToggle(file.path) },
          icon(closed ? "right" : "down"),
          icon("file"),
          h("span.path", {}, dir ? `${dir}/` : "", h("b", {}, base)),
          file.status ? h("span.status-pill", {}, file.status === "added" ? t("added") : t("deleted")) : null,
          h("span.grow"),
          h("span.diffstat.bare", {}, h("span.plus", {}, `+${file.added}`), h("span.minus", {}, `-${file.removed}`)),
        ),
        closed
          ? null
          : h(
              "div.diff-scroll",
              {},
              file.binary ? h("div.diff-hunk-head", {}, t("Binary file")) : null,
              file.hunks.map((hunk) => [
                h("div.diff-hunk-head", {}, hunk.context ? `⋯ ${hunk.context}` : "⋯"),
                hunk.lines.map((line) =>
                  h(
                    `div.diff-line.${line.kind}`,
                    {},
                    h("span.ln", {}, line.old),
                    h("span.ln", {}, line.new),
                    h("span.mk", {}, line.kind === "add" ? "+" : line.kind === "del" ? "−" : ""),
                    h("span.src", { html: highlight(line.text, language, depth) || " " }),
                  ),
                ),
              ]),
            ),
      );
    }),
  );
}
