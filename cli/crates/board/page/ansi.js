const ESCAPES = /\u001b\[([0-9;:]*)([@-~])|\u001b\][^\u0007\u001b]*(?:\u0007|\u001b\\)|\u001b[@-Z\\^_=>78()][0-9A-B]?|[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f]/g;
const NAMES = ["black", "red", "green", "yellow", "blue", "magenta", "cyan", "white"];

export const PLAIN = Object.freeze({ color: "", bold: false, dim: false, italic: false, under: false });

function colored(codes, at) {
  if (codes[at + 1] === 5) return { color: codes[at + 2] < 16 ? NAMES[codes[at + 2] % 8] : "", skip: 2 };
  return { color: "", skip: codes[at + 1] === 2 ? 4 : 0 };
}

export function turned(look, given) {
  const codes = given ? given.split(/[;:]/).map(Number) : [0];
  let now = { ...look };
  for (let at = 0; at < codes.length; at += 1) {
    const code = codes[at];
    if (code === 0) now = { ...PLAIN };
    else if (code === 1) now.bold = true;
    else if (code === 2) now.dim = true;
    else if (code === 3) now.italic = true;
    else if (code === 4) now.under = true;
    else if (code === 22) now.bold = now.dim = false;
    else if (code === 23) now.italic = false;
    else if (code === 24) now.under = false;
    else if (code === 39) now.color = "";
    else if (code >= 30 && code <= 37) now.color = NAMES[code - 30];
    else if (code >= 90 && code <= 97) now.color = NAMES[code - 90];
    else if (code === 38 || code === 48) {
      const { color, skip } = colored(codes, at);
      if (code === 38) now.color = color;
      at += skip;
    }
  }
  return now;
}

const kept = (raw) => raw.replace(/\r+$/, "").split("\r").at(-1);

export function painted(raw, look = PLAIN) {
  const parts = [];
  let now = look;
  let last = 0;
  const line = kept(raw);
  const push = (text) => text && parts.push({ text, look: now });
  for (const found of line.matchAll(ESCAPES)) {
    push(line.slice(last, found.index));
    last = found.index + found[0].length;
    if (found[2] === "m") now = turned(now, found[1]);
  }
  push(line.slice(last));
  return { parts, look: now };
}

export function lookClass({ color, bold, dim, italic, under }) {
  return [color && `ansi-${color}`, bold && "ansi-bold", dim && "ansi-dim", italic && "ansi-italic", under && "ansi-under"].filter(Boolean).join(" ");
}
