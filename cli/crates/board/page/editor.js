import { h, icon, replace } from "./dom.js";
import { markdown } from "./md.js";
import { t } from "./words.js";

const STYLES = [
  { tag: "p", label: () => t("Normal text") },
  { tag: "h1", label: () => t("Heading 1") },
  { tag: "h2", label: () => t("Heading 2") },
  { tag: "h3", label: () => t("Heading 3") },
];

function text(node) {
  return node.textContent.replace(/ /g, " ");
}

function inline(node) {
  if (node.nodeType === Node.TEXT_NODE) return text(node).replace(/\n/g, " ");
  if (node.nodeType !== Node.ELEMENT_NODE) return "";
  const tag = node.tagName.toLowerCase();
  const inner = () => [...node.childNodes].map(inline).join("");
  const wrap = (mark) => {
    const said = inner();
    const core = said.trim();
    if (!core) return said;
    const lead = said.slice(0, said.indexOf(core));
    return `${lead}${mark}${core}${mark}${said.slice(lead.length + core.length)}`;
  };
  if (tag === "br") return "\n";
  if (tag === "strong" || tag === "b") return wrap("**");
  if (tag === "em" || tag === "i") return wrap("*");
  if (tag === "s" || tag === "strike" || tag === "del") return wrap("~~");
  if (tag === "code") return `\`${text(node)}\``;
  if (tag === "a") return `[${inner()}](${node.getAttribute("href") || ""})`;
  if (tag === "span" && node.style.fontWeight >= 600) return wrap("**");
  return inner();
}

function list(node, depth) {
  const ordered = node.tagName.toLowerCase() === "ol";
  let count = Number(node.getAttribute("start") || 1);
  const lines = [];
  for (const item of node.children) {
    if (item.tagName.toLowerCase() !== "li") continue;
    const nested = [...item.children].filter((child) => /^(ul|ol)$/i.test(child.tagName));
    const own = [...item.childNodes].filter((child) => !nested.includes(child)).map(inline).join("").trim();
    lines.push(`${"  ".repeat(depth)}${ordered ? `${count++}.` : "-"} ${own}`);
    for (const inner of nested) lines.push(list(inner, depth + 1));
  }
  return lines.join("\n");
}

function block(node) {
  if (node.nodeType === Node.TEXT_NODE) return text(node).trim() ? text(node) : "";
  if (node.nodeType !== Node.ELEMENT_NODE) return "";
  const tag = node.tagName.toLowerCase();
  if (/^h[1-6]$/.test(tag)) return `${"#".repeat(Math.min(3, Number(tag[1])))} ${inline(node).trim()}`;
  if (tag === "ul" || tag === "ol") return list(node, 0);
  if (tag === "pre") return `\`\`\`\n${text(node).replace(/\n$/, "")}\n\`\`\``;
  if (tag === "blockquote") return inline(node).trim().split("\n").map((line) => `> ${line}`).join("\n");
  if (tag === "hr") return "---";
  if ((tag === "div" || tag === "p") && [...node.children].some((child) => /^(p|div|ul|ol|pre|h\d|blockquote|hr)$/i.test(child.tagName))) return [...node.childNodes].map(block).filter(Boolean).join("\n\n");
  return inline(node).replace(/\s+$/, "");
}

export function toMarkdown(root) {
  return [...root.childNodes]
    .map(block)
    .filter((each) => each.trim())
    .join("\n\n")
    .replace(/\n{3,}/g, "\n\n")
    .trim();
}

export function createEditor({ value, placeholder, label, onChange }) {
  const area = h("div.rich-area", { contenteditable: "true", role: "textbox", "aria-multiline": "true", "aria-label": label, "data-placeholder": placeholder, spellcheck: false });
  area.innerHTML = value.trim() ? markdown(value) : "<p><br></p>";
  const bar = h("div.rich-bar", { role: "toolbar", "aria-label": t("{} formatting", label) });
  const pop = h("div.rich-pop-host");
  const element = h("div.rich", {}, bar, pop, area);
  let open = "";
  let saved = null;

  const changed = () => {
    for (const wrapper of area.querySelectorAll(":scope > p")) {
      if (![...wrapper.children].some((child) => /^(UL|OL|PRE|H\d|BLOCKQUOTE|HR)$/.test(child.tagName))) continue;
      wrapper.replaceWith(...wrapper.childNodes);
    }
    area.classList.toggle("empty", !area.textContent.trim() && !area.querySelector("hr, li, pre"));
    onChange(toMarkdown(area));
    paintBar();
  };

  const keep = () => {
    const selection = getSelection();
    if (selection.rangeCount && area.contains(selection.anchorNode)) saved = selection.getRangeAt(0).cloneRange();
  };

  const back = () => {
    area.focus();
    if (!saved) return;
    const selection = getSelection();
    selection.removeAllRanges();
    selection.addRange(saved);
  };

  const run = (command, argument) => {
    back();
    document.execCommand(command, false, argument);
    changed();
  };

  const blockOf = () => {
    const selection = getSelection();
    let node = selection.anchorNode;
    while (node && node !== area) {
      if (node.nodeType === Node.ELEMENT_NODE && /^(H1|H2|H3|P|PRE|BLOCKQUOTE|DIV)$/.test(node.tagName)) return node.tagName.toLowerCase();
      node = node.parentNode;
    }
    return "p";
  };

  const code = () => {
    back();
    const selection = getSelection();
    if (!selection.rangeCount || selection.isCollapsed) return;
    const range = selection.getRangeAt(0);
    const inside = range.commonAncestorContainer.parentElement?.closest("code");
    if (inside && area.contains(inside)) {
      inside.replaceWith(document.createTextNode(inside.textContent));
    } else {
      const wrap = document.createElement("code");
      wrap.textContent = range.toString();
      range.deleteContents();
      range.insertNode(wrap);
      selection.removeAllRanges();
      const after = document.createRange();
      after.setStartAfter(wrap);
      selection.addRange(after);
    }
    changed();
  };

  const link = () => {
    back();
    const address = window.prompt(t("Link address"), "https://");
    if (!address || !/^https?:\/\//.test(address)) return;
    const selection = getSelection();
    if (selection.isCollapsed) document.execCommand("insertHTML", false, `<a href="${address.replace(/"/g, "%22")}">${address.replace(/</g, "&lt;")}</a>`);
    else document.execCommand("createLink", false, address);
    changed();
  };

  const MENUS = {
    style: () => STYLES.map((style) => ({ label: h(`span.rich-sample.${style.tag}`, {}, style.label()), on: blockOf() === style.tag || (style.tag === "p" && blockOf() === "div"), run: () => run("formatBlock", style.tag) })),
    more: () => [
      { label: t("Strikethrough"), keys: "⌘⇧S", on: document.queryCommandState("strikeThrough"), run: () => run("strikeThrough") },
      { label: t("Code"), keys: "⌘E", run: code },
      { label: t("Clear formatting"), run: () => (run("removeFormat"), run("formatBlock", "p")) },
    ],
    list: () => [
      { label: t("Bullet list"), keys: t("- space"), on: document.queryCommandState("insertUnorderedList"), run: () => run("insertUnorderedList") },
      { label: t("Numbered list"), keys: t("1. space"), on: document.queryCommandState("insertOrderedList"), run: () => run("insertOrderedList") },
    ],
    insert: () => [
      { label: t("Code block"), keys: "```", run: () => run("formatBlock", "pre") },
      { label: t("Quote"), keys: t("> space"), run: () => run("formatBlock", "blockquote") },
      { label: t("Divider"), keys: "---", run: () => run("insertHorizontalRule") },
      { label: t("Link"), keys: "⌘K", run: link },
    ],
  };

  function toggle(name) {
    keep();
    open = open === name ? "" : name;
    paintPop();
    paintBar();
  }

  function paintPop() {
    if (!open) return replace(pop);
    const rows = MENUS[open]();
    replace(
      pop,
      h(
        `div.rich-pop.at-${open}`,
        { role: "menu" },
        rows.map((row) =>
          h(
            "button.rich-item",
            { type: "button", role: "menuitem", onmousedown: (event) => event.preventDefault(), onclick: () => ((open = ""), paintPop(), row.run()) },
            h("span.rich-item-label", {}, row.label),
            row.keys ? h("span.rich-keys", {}, row.keys) : null,
            row.on ? icon("check", "tick") : null,
          ),
        ),
      ),
    );
  }

  function button(name, title, content, active, onclick) {
    return h(
      `button.rich-btn${active ? ".on" : ""}${open === name ? ".open" : ""}`,
      { type: "button", title, "aria-label": title, "aria-pressed": active ? "true" : "false", onmousedown: (event) => event.preventDefault(), onclick },
      content,
    );
  }

  function paintBar() {
    const focused = document.activeElement === area;
    const state = (command) => focused && document.queryCommandState(command);
    replace(
      bar,
      button("style", t("Text style"), [h("span.rich-aa", {}, "Aa"), icon("down", "caret")], false, () => toggle("style")),
      h("span.rich-sep"),
      button("", t("Bold (⌘B)"), h("b.rich-glyph", {}, "B"), state("bold"), () => run("bold")),
      button("", t("Italic (⌘I)"), h("i.rich-glyph.serif", {}, "I"), state("italic"), () => run("italic")),
      button("more", t("More formatting"), icon("more"), false, () => toggle("more")),
      h("span.rich-sep"),
      button("list", t("Lists"), [icon("lines"), icon("down", "caret")], state("insertUnorderedList") || state("insertOrderedList"), () => toggle("list")),
      h("span.rich-sep"),
      button("insert", t("Insert"), [icon("plus"), icon("down", "caret")], false, () => toggle("insert")),
    );
  }

  function shortcut(event) {
    const node = getSelection().anchorNode;
    const line = node?.nodeType === Node.TEXT_NODE ? node.textContent.slice(0, getSelection().anchorOffset) : "";
    const block = node?.parentElement?.closest("p, div");
    if (event.key !== " " || !block || !area.contains(block) || block.textContent !== line) return false;
    const marks = { "-": "insertUnorderedList", "*": "insertUnorderedList", "1.": "insertOrderedList", "#": "h1", "##": "h2", "###": "h3", ">": "blockquote" };
    const chosen = marks[line];
    if (!chosen) return false;
    event.preventDefault();
    node.textContent = "";
    if (chosen.startsWith("insert")) document.execCommand(chosen);
    else document.execCommand("formatBlock", false, chosen);
    changed();
    return true;
  }

  area.addEventListener("input", changed);
  area.addEventListener("keyup", paintBar);
  area.addEventListener("mouseup", paintBar);
  area.addEventListener("focus", paintBar);
  area.addEventListener("blur", () => setTimeout(paintBar, 0));
  area.addEventListener("paste", (event) => {
    event.preventDefault();
    document.execCommand("insertText", false, event.clipboardData.getData("text/plain"));
  });
  area.addEventListener("keydown", (event) => {
    if (shortcut(event)) return;
    const mod = event.metaKey || event.ctrlKey;
    if (!mod) {
      if (event.key === "Escape" && open) toggle(open);
      return;
    }
    const key = event.key.toLowerCase();
    if (key === "e") return event.preventDefault(), keep(), code();
    if (key === "k") return event.preventDefault(), keep(), link();
    if (key === "s" && event.shiftKey) return event.preventDefault(), run("strikeThrough");
    if (key === "b" || key === "i") setTimeout(changed, 0);
  });
  document.addEventListener("mousedown", (event) => {
    if (open && !pop.contains(event.target) && !bar.contains(event.target)) {
      open = "";
      paintPop();
      paintBar();
    }
  });

  document.execCommand("defaultParagraphSeparator", false, "p");
  area.classList.toggle("empty", !value.trim());
  paintBar();
  return element;
}
