import { escape } from "./dom.js";

const KEYWORDS = new Set(
  "export import from as default function return const let var if else for while do switch case break continue new class extends implements interface type enum async await yield try catch finally throw typeof instanceof in of void delete this super null undefined true false fn pub mod use struct impl trait match mut ref self Self crate where def lambda pass with elif None True False package func go defer chan select range public private protected static final abstract readonly declare namespace module require".split(" "),
);
const TYPES = new Set("string number boolean any unknown never object bigint symbol void Date Promise Array Map Set Record Partial String Vec Option Result usize u8 u16 u32 u64 i32 i64 f32 f64 bool str int float dict list".split(" "));

const TOKEN = /(\/\/[^\n]*|#(?![\[!])[^\n]*|\/\*[\s\S]*?\*\/)|("(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'|`(?:\\.|[^`\\])*`)|(\b\d[\d_.]*\b)|([A-Za-z_$][\w$]*)|([()[\]{}])|(\s+)|([^\sA-Za-z_$\d()[\]{}"'`]+|["'`])/g;

export function highlight(code, language = "ts", depth = { value: 0 }) {
  const hashComments = ["py", "rb", "sh", "bash", "yml", "yaml", "toml", "make"].includes(language);
  let html = "";
  let match;
  TOKEN.lastIndex = 0;
  const source = String(code);
  let previous = "";
  while ((match = TOKEN.exec(source))) {
    const [all, comment, text, number, word, bracket, space, other] = match;
    if (comment !== undefined) {
      if (comment.startsWith("#") && !hashComments) {
        html += escape(comment[0]);
        TOKEN.lastIndex = match.index + 1;
        continue;
      }
      html += `<span class="tk-c">${escape(comment)}</span>`;
    } else if (text !== undefined) {
      html += `<span class="tk-s">${escape(text)}</span>`;
    } else if (number !== undefined) {
      html += `<span class="tk-n">${escape(number)}</span>`;
    } else if (word !== undefined) {
      const rest = source.slice(TOKEN.lastIndex);
      let kind = "";
      if (KEYWORDS.has(word)) kind = "k";
      else if (TYPES.has(word) || /^[A-Z][a-z0-9]/.test(word)) kind = "t";
      else if (/^\s*\(/.test(rest) || /^\s*=\s*(async\s*)?\(/.test(rest)) kind = "f";
      else if (/^\??\s*:(?!:)/.test(rest) || previous === ".") kind = previous === "." && !/^\s*\(/.test(rest) ? "" : "p";
      html += kind ? `<span class="tk-${kind}">${escape(word)}</span>` : escape(word);
    } else if (bracket !== undefined) {
      const opening = "([{".includes(bracket);
      if (!opening) depth.value = Math.max(0, depth.value - 1);
      html += `<span class="tk-b${(depth.value % 3) + 1}">${escape(bracket)}</span>`;
      if (opening) depth.value += 1;
    } else {
      html += escape(space ?? other ?? all);
    }
    if (!space) previous = all.trim().slice(-1);
  }
  return html;
}

export function languageOf(path) {
  const extension = String(path).split(".").pop().toLowerCase();
  return { tsx: "ts", jsx: "js", mjs: "js", cjs: "js", rs: "rs", py: "py", go: "go", java: "java", kt: "kt", rb: "rb", sh: "sh", yml: "yml", yaml: "yml", toml: "toml" }[extension] || extension;
}

function inline(text) {
  const codes = [];
  let html = escape(text).replace(/`([^`]+)`/g, (_, code) => {
    codes.push(code);
    return `\u0000${codes.length - 1}\u0000`;
  });
  html = html
    .replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>")
    .replace(/~~([^~]+)~~/g, "<s>$1</s>")
    .replace(/(^|[^*\w])\*([^*\n]+)\*(?!\w)/g, "$1<em>$2</em>")
    .replace(/\[([^\]]+)\]\((https?:\/\/[^)\s]+)\)|(^|[\s(])(https?:\/\/[^\s<)]+)/g, (_, label, address, before, bare) =>
      address === undefined ? `${before}<a href="${bare}" target="_blank" rel="noreferrer">${bare}</a>` : `<a href="${address}" target="_blank" rel="noreferrer">${label}</a>`,
    );
  return html.replace(/\u0000(\d+)\u0000/g, (_, index) => `<code>${codes[Number(index)]}</code>`);
}

function table(rows) {
  const cells = (row) => row.replace(/^\||\|$/g, "").split("|").map((cell) => cell.trim());
  const head = cells(rows[0]);
  const body = rows.slice(2).map(cells);
  return `<table><thead><tr>${head.map((cell) => `<th>${inline(cell)}</th>`).join("")}</tr></thead><tbody>${body
    .map((row) => `<tr>${row.map((cell) => `<td>${inline(cell)}</td>`).join("")}</tr>`)
    .join("")}</tbody></table>`;
}

export function markdown(source) {
  const lines = String(source ?? "").replace(/\r/g, "").split("\n");
  let html = "";
  let index = 0;
  while (index < lines.length) {
    const line = lines[index];
    const fence = line.match(/^\s*```(\w*)/);
    if (fence) {
      const code = [];
      index += 1;
      while (index < lines.length && !/^\s*```/.test(lines[index])) code.push(lines[index++]);
      index += 1;
      html += `<pre><code>${highlight(code.join("\n"), fence[1] || "ts")}</code></pre>`;
      continue;
    }
    const heading = line.match(/^(#{1,6})\s+(.*)$/);
    if (heading) {
      const level = Math.min(heading[1].length, 3);
      html += `<h${level}>${inline(heading[2])}</h${level}>`;
      index += 1;
      continue;
    }
    if (/^\s*([-*_])(\s*\1){2,}\s*$/.test(line)) {
      html += "<hr>";
      index += 1;
      continue;
    }
    if (/^\s*\|.*\|\s*$/.test(line) && /^\s*\|?\s*:?-+/.test(lines[index + 1] || "")) {
      const rows = [];
      while (index < lines.length && /^\s*\|/.test(lines[index])) rows.push(lines[index++].trim());
      html += table(rows);
      continue;
    }
    const item = line.match(/^(\s*)([-*+]|\d+[.)])\s+(.*)$/);
    if (item) {
      const ordered = /\d/.test(item[2]);
      const tag = ordered ? "ol" : "ul";
      const start = ordered ? parseInt(item[2], 10) : 1;
      html += `<${tag}${ordered && start !== 1 ? ` start="${start}"` : ""}>`;
      while (index < lines.length) {
        const current = lines[index].match(/^(\s*)([-*+]|\d+[.)])\s+(.*)$/);
        if (!current) {
          if (/^\s{2,}\S/.test(lines[index]) && html.endsWith("</li>")) {
            html = html.slice(0, -5) + ` ${inline(lines[index].trim())}</li>`;
            index += 1;
            continue;
          }
          break;
        }
        const nested = current[1].length >= 2;
        html += nested ? `<li style="margin-left:18px;list-style:circle">${inline(current[3])}</li>` : `<li>${inline(current[3])}</li>`;
        index += 1;
      }
      html += `</${tag}>`;
      continue;
    }
    if (/^>\s?/.test(line)) {
      const quoted = [];
      while (index < lines.length && /^>\s?/.test(lines[index])) quoted.push(lines[index++].replace(/^>\s?/, ""));
      html += `<blockquote>${inline(quoted.join(" "))}</blockquote>`;
      continue;
    }
    if (!line.trim()) {
      index += 1;
      continue;
    }
    const paragraph = [];
    while (index < lines.length && lines[index].trim() && !/^(#{1,6}\s|\s*```|\s*([-*+]|\d+[.)])\s|>)/.test(lines[index])) {
      paragraph.push(lines[index++]);
    }
    if (!paragraph.length) paragraph.push(lines[index++]);
    html += `<p>${paragraph.map(inline).join("<br>")}</p>`;
  }
  return html;
}
