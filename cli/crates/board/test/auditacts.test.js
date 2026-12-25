import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { aboutOf, actName, folded, groupText, knownAct, wayName, whoName } from "../page/auditacts.js";
import { summaryOf } from "../page/auditview.js";

const CLI = new URL("../../../", import.meta.url);
const PLACES = ["src/", "crates/", "native/"];
const CALLS = [
  /\bact\(\s*"([^"]+)"/g,
  /=>\s*\(\s*"([^"]+)",\s*(?:vec!\[|Vec::new\(\)|"")/g,
  /\bdid\(\s*[^,()]+(?:\(\))?,\s*"([^"]+)"/g,
  /\bby_hand\(\s*(?:Path::new\([^)]*\)|[^,()]+),\s*"([^"]+)"/g,
  /\.note\(\s*(?:Path::new\([^)]*\),\s*)?"([^"]+)"/g,
  /\baudit::note\(\s*[^,]+,\s*\([^)]*\),\s*"([^"]+)"/g,
  /\(self\.noted\)\([^;]*?"([^"]+)"/g,
  /\.(?:noted|told)\(\s*"([^"]+)"/g,
  /noted::came\([^;]*?"([^"]+)"/g,
  /const (?:READ|UNREAD): &str = "([^"]+)"/g,
  /\("(?:GET|POST|PUT|PATCH|DELETE) \/api\/[^"]*", "([^"]+)"\)/g,
  /=> Some\("(browser [^"]+)"\)/g,
];
const OTHERS = /^(?:[A-Z]|\{)/;
const LISTS = ["SIGN_INS", "PEOPLE", "ENTITIES"];

function sources(folder) {
  return readdirSync(folder, { withFileTypes: true, recursive: true })
    .filter((each) => each.isFile() && each.name.endsWith(".rs") && !/tests?/.test(`${each.parentPath}/${each.name}`.slice(folder.pathname.length)) && each.name !== "testing.rs" && !each.parentPath.includes("/target/"))
    .map((each) => readFileSync(`${each.parentPath}/${each.name}`, "utf8"));
}

const bare = (did) => did.replace(/ (?:refused|failed)$/, "");

function kinds() {
  const found = new Set();
  for (const text of PLACES.flatMap((place) => sources(new URL(place, CLI)))) {
    if (!/audit|noted|trail|Trail|note\(|Act\b|\.did\(/.test(text)) continue;
    for (const [chosen] of text.matchAll(/let did = (?:match|if) [\s\S]*?;\n/g)) for (const [, did] of chosen.matchAll(/(?:=>|\{) "([^"]+)"/g)) found.add(bare(did));
    for (const call of CALLS) for (const [, did] of text.matchAll(call)) if (!OTHERS.test(did)) found.add(bare(did));
  }
  const listed = readFileSync(new URL("crates/remote/src/audit/kinds.rs", CLI), "utf8");
  for (const name of LISTS) for (const [, did] of listed.match(new RegExp(`const ${name}:[^=]*= \\[([\\s\\S]*?)\\];`))[1].matchAll(/"([^"]+)"/g)) found.add(did);
  return found;
}

test("every kind of act the audit keeps has a phrase of its own", () => {
  const found = kinds();
  assert.deepEqual([...found].filter((did) => !knownAct(did)), []);
  assert.ok(found.size > 100, String(found.size));
  for (const known of ["session start", "server start", "thread reopen", "second opinion", "plan accept", "browser install", "watch pause", "tool", "session end"]) assert.ok(found.has(known), known);
  assert.deepEqual([...found].filter((did) => !knownAct(did)), []);
});

test("an act with changing parts is known by its first word, and one a plugin brings keeps its name", () => {
  assert.equal(knownAct("directory PATCH /Users/9 200"), "called the company directory");
  assert.equal(knownAct("daemon web on"), "called the background service");
  assert.equal(knownAct("sparkle add"), "");
  assert.equal(knownAct("constructor"), "");
  assert.equal(actName("session start"), "Started a session");
  assert.equal(actName("sparkle add"), "Sparkle add");
  assert.equal(wayName("terminal"), "Terminal");
  assert.equal(wayName("pager"), "pager");
});

test("an act an older version kept and this one no longer does is still told by its own name", () => {
  const older = ["enter with a passkey", "passkey added", "passkey removed", "leave device", "leave others"].map((did, at) => ({ own: false, who: "ana", did, at: at + 1, outcome: "done", class: "Authentication", fields: [] }));
  assert.deepEqual(older.map((entry) => actName(entry.did)), ["Enter with a passkey", "Passkey added", "Passkey removed", "Leave device", "Leave others"]);
  for (const entry of older) assert.deepEqual(aboutOf(entry, summaryOf(entry)), []);
  const taken = { class: "API Activity", did: "access passkey remove", fields: [["unmapped.person", "ana"]], links: {} };
  assert.equal(actName(taken.did), "Access passkey remove");
  assert.deepEqual(aboutOf(taken, summaryOf(taken)), ["ana"]);
  assert.equal(groupText(older.slice(0, 2)), "enter with a passkey · passkey added");
});

test("the program, the owner and nobody known are named for a person to read", () => {
  assert.equal(whoName("server", "server"), "Server");
  assert.equal(whoName("owner", "owner"), "Owner");
  assert.equal(whoName("owner", "Ana"), "Ana");
  assert.equal(whoName("ana", "Ana"), "Ana");
  assert.equal(whoName("", ""), "Someone unknown");
});

test("an act says what it was about by its values alone", () => {
  const about = (entry) => aboutOf(entry, summaryOf(entry));
  assert.deepEqual(about({ class: "API Activity", did: "task move", fields: [["unmapped.column", "review"]], links: {} }), ["Review"]);
  assert.deepEqual(about({ class: "User Management", did: "access role", fields: [["user.name", "Ana"], ["user.name", "bia"], ["iam_roles.0.name", "operator"]], links: {} }), ["bia", "Operator"]);
  assert.deepEqual(about({ class: "", did: "tool", record: { did: "tool", tool: "Bash", session: "s", workspace: "/w/pay" } }), ["Bash"]);
  assert.deepEqual(about({ class: "", did: "trust", record: { did: "trust", workspace: "/w/pay" } }), ["pay"]);
});

const at = (minutes) => new Date(2026, 11, 21, 12).getTime() - minutes * 60000;
const own = (did, minutes, more = {}) => ({ own: true, who: "server", did, at: at(minutes), outcome: "done", fields: [], ...more });

test("the program's own records fold when alike or in one burst, never across people, days or a failure", () => {
  const ana = { own: false, who: "ana", did: "task create", at: at(30), outcome: "done" };
  const lines = [own("session start", 0), own("server start", 1), own("run", 2, { who: "owner" }), own("run", 20, { who: "owner" }), ana, own("session end", 40), own("run", 41, { outcome: "failed" }), own("session end", 42), own("session end", 60 * 24)];
  assert.deepEqual(folded(lines).map((group) => group.entries.length), [4, 1, 1, 1, 1, 1]);
  assert.deepEqual(folded([ana, ana]).map((group) => group.entries.length), [1, 1]);
});

test("a burst cut by the end of a page goes on in the next one", () => {
  const last = folded([own("session start", 0), own("session start", 1)]).at(-1);
  const next = folded([own("session start", 2), { ...own("task create", 3), own: false }], last);
  assert.equal(last.entries.length, 3);
  assert.equal(next.length, 1);
});

test("a folded row names what happened, each once and the newest first", () => {
  assert.equal(groupText([own("session start", 0), own("session start", 1), own("server start", 2)]), "started a session · started the server");
  assert.equal(groupText([own("session start", 0), own("server start", 1), own("run", 2)]), "started a session · started the server …");
});
