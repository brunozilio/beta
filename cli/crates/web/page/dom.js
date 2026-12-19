export function el(tag, given = {}, ...children) {
  const node = document.createElement(tag);
  for (const [name, value] of Object.entries(given)) {
    if (value === undefined || value === null || value === false) continue;
    if (name.startsWith("on")) node.addEventListener(name.slice(2), value);
    else if (name === "value" || name === "disabled" || name === "checked" || name === "open") node[name] = value;
    else node.setAttribute(name, value === true ? "" : String(value));
  }
  node.append(...children.flat().filter((each) => each !== null && each !== undefined));
  return node;
}

function inline(text) {
  const parts = text.split(/(`[^`\n]+`|\*\*[^*\n]+\*\*)/);
  return parts.map((part) => {
    if (part.length > 2 && part.startsWith("`") && part.endsWith("`")) return el("code", {}, part.slice(1, -1));
    if (part.length > 4 && part.startsWith("**") && part.endsWith("**")) return el("strong", {}, part.slice(2, -2));
    return part;
  });
}

export function blocks(text) {
  const found = [];
  let fence = null;
  let lines = [];
  const flush = () => {
    if (lines.length) found.push({ kind: "text", text: lines.join("\n") });
    lines = [];
  };
  for (const line of text.split("\n")) {
    if (fence !== null) {
      if (/^\s*```\s*$/.test(line)) {
        found.push({ kind: "code", text: fence.join("\n") });
        fence = null;
      } else fence.push(line);
      continue;
    }
    const heading = line.match(/^#{1,4}\s+(.*)/);
    const item = line.match(/^\s*(?:[-*]|\d+[.)])\s+(.*)/);
    if (/^\s*```/.test(line)) {
      flush();
      fence = [];
    } else if (heading) {
      flush();
      found.push({ kind: "heading", text: heading[1] });
    } else if (item) {
      flush();
      const last = found[found.length - 1];
      if (last?.kind === "list") last.items.push(item[1]);
      else found.push({ kind: "list", items: [item[1]] });
    } else if (line.trim() === "") flush();
    else lines.push(line);
  }
  flush();
  if (fence !== null) found.push({ kind: "code", text: fence.join("\n") });
  return found;
}

export function prose(text) {
  return blocks(text).map((block) => {
    if (block.kind === "code") return el("pre", { tabindex: "0" }, el("code", {}, block.text));
    if (block.kind === "heading") return el("h3", {}, inline(block.text));
    if (block.kind === "list") return el("ul", {}, block.items.map((item) => el("li", {}, inline(item))));
    return el("p", {}, inline(block.text));
  });
}
