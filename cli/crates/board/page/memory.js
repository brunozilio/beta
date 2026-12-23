import { memoryFile } from "./edits.js";
import { h } from "./dom.js";

const REMOVED = /^\s*rm\s+(?:-\w+\s+)*(["']?)[^\s"';&|$*]*\.agents\/memory\/[^\s"';&|$*]+\1\s*$/;

export const coded = (text) => String(text).split(/`([^`]+)`/).map((part, at) => (at % 2 ? h("code", {}, part) : part));

export const remembers = (item) => memoryFile(item) || (item.name === "Bash" && item.status === "done" && REMOVED.test(String(item.input?.command ?? "")));
