import { brand } from "./brand.js";
import { roleName } from "./people.js";
import { t } from "./words.js";

const ACTS = {
  "enter": () => t("signed in"),
  "enter with a passkey": () => t("signed in with a passkey"),
  "leave": () => t("signed out"),
  "leave device": () => t("signed out of a device"),
  "password change": () => t("changed their password"),
  "leave others": () => t("signed out of their other devices"),
  "password": () => t("confirmed the password"),
  "passkey": () => t("used a passkey"),
  "directory": () => t("called the company directory"),
  "connect": () => t("connected|act"),
  "worker disconnect": () => t("disconnected a worker"),
  "api key create": () => t("created an API key"),
  "api key delete": () => t("deleted an API key"),
  "mcp connect": () => t("connected an app"),
  "mcp disconnect": () => t("disconnected an app"),
  "disconnect": () => t("disconnected|act"),
  "reconnect": () => t("changed the connection of"),
  "terminal": () => t("opened a terminal"),
  "change": () => t("sent a change"),
  "access add": () => t("gave access to"),
  "access on": () => t("restored the access of"),
  "access off": () => t("removed the access of"),
  "access role": () => t("changed the role of"),
  "access password": () => t("made a new password for"),
  "access passkey remove": () => t("removed the passkeys of"),
  "access remove": () => t("removed the person"),
  "permissions change": () => t("changed what everyone may do"),
  "build clear": () => t("cleared the build files of"),
  "lanes pause": () => t("paused the queue"),
  "lanes resume": () => t("resumed the queue"),
  "task front": () => t("moved to the front of the queue"),
  "engineer pause": () => t("paused the engineer"),
  "engineer resume": () => t("resumed the engineer"),
  "engineer start": () => t("put a case of the engineer first"),
  "engineer dismiss": () => t("dismissed a case of the engineer"),
  "limit change": () => t("changed how many tasks run at once"),
  "update change": () => t("changed when the server updates"),
  "update start": () => t("started an update"),
  "update hurry": () => t("did not wait for the tasks"),
  "update cancel": () => t("cancelled the update"),
  "resume change": () => t("changed what happens after a restart"),
  "passkey added": () => t("added a passkey"),
  "passkey removed": () => t("removed a passkey"),
  "profile name": () => t("changed their name"),
  "profile email": () => t("changed their email"),
  "profile photo": () => t("changed their photo"),
  "profile photo remove": () => t("removed their photo"),
  "project create": () => t("created a squad"),
  "project change": () => t("changed a squad"),
  "project remove": () => t("removed a squad"),
  "project members": () => t("changed the people of a squad"),
  "project memory": () => t("added to a squad's memory"),
  "squad switch": () => t("switched squad"),
  "rule add": () => t("always accepts from now on"),
  "rule remove": () => t("removed an accept rule"),
  "github connect": () => t("connected GitHub"),
  "github disconnect": () => t("disconnected GitHub"),
  "github author": () => t("changed the author of their commits"),
  "github clone": () => t("cloned a repository"),
  "jira query": () => t("changed which issues come in"),
  "jira sync": () => t("synced the issues"),
  "issue move": () => t("moved an issue"),
  "sign in": () => t("signed in to"),
  "sign-in change": () => t("changed the company sign-in"),
  "sign-in test": () => t("tested the company sign-in"),
  "sign-in export": () => t("exported a sign-in"),
  "directory token": () => t("made a new directory token"),
  "setting": () => t("changed the setting"),
  "trust": () => t("trusted the folder"),
  "folder add": () => t("added the folder"),
  "folder look": () => t("looked for repositories in a folder"),
  "folder pick": () => t("chose a folder"),
  "watch create": () => t("created the watch"),
  "watch address": () => t("made the address of the watch"),
  "watch remove": () => t("removed the watch"),
  "watch run": () => t("asked to run the watch"),
  "watch pause": () => t("paused the watch"),
  "watch resume": () => t("resumed the watch"),
  "watch start": () => t("started its run"),
  "webhook": () => t("received a call"),
  "workflow start": () => t("started the workflow"),
  "plugin install": () => t("installed the plugin"),
  "plugin update": () => t("updated the plugin"),
  "plugin remove": () => t("removed the plugin"),
  "server start": () => t("started the server"),
  "server url": () => t("changed the server's address"),
  "web open": () => t("opened the board on the web"),
  "web stop": () => t("took the board off the web"),
  "run": () => t("ran the program with"),
  "command": () => t("ran the command"),
  "shell": () => t("ran a shell command"),
  "shell ask": () => t("asked for a shell command"),
  "prompt": () => t("sent a message"),
  "say": () => t("sent a message from the phone"),
  "mode": () => t("changed the mode to"),
  "rewind": () => t("rewound a conversation"),
  "sessions": () => t("opened the list of sessions"),
  "unqueue": () => t("took a queued message back"),
  "cancel": () => t("stopped the work"),
  "dialog": () => t("used a dialog"),
  "approve": () => t("allowed"),
  "deny": () => t("did not allow"),
  "always allow": () => t("always allows"),
  "answer": () => t("answered a question"),
  "dismiss": () => t("dismissed a question"),
  "reply": () => t("replied to a request"),
  "drawing pick": () => t("picked in a drawing"),
  "plan": () => t("answered the plan"),
  "plan accept": () => t("approved the plan"),
  "plan change": () => t("asked for changes to the plan"),
  "plan dismiss": () => t("dismissed the plan"),
  "plan return": () => t("went back to the delivery"),
  "queue send": () => t("sent a queued message now"),
  "queue remove": () => t("removed a queued message"),
  "inbox read": () => t("read the inbox"),
  "inbox snooze": () => t("snoozed something in the inbox"),
  "task create": () => t("created a task"),
  "task propose": () => t("proposed a task"),
  "task change": () => t("changed the task"),
  "task move": () => t("moved the task"),
  "task start": () => t("started the task"),
  "task deliver": () => t("asked for a pull request"),
  "task merge": () => t("merged the task"),
  "task remove": () => t("removed the task"),
  "task rewind": () => t("rewound the task"),
  "task brief": () => t("edited the brief"),
  "task check": () => t("checked the task's folder"),
  "agent message": () => t("wrote to an agent"),
  "agent stop": () => t("stopped an agent"),
  "job stop": () => t("stopped a background command"),
  "task take over": () => t("took over the task"),
  "task fix": () => t("asked to fix the pull request"),
  "task title": () => t("named the task"),
  "task priority": () => t("suggested the task's priority"),
  "task type": () => t("suggested the task's type"),
  "deployment": () => t("saw a deployment"),
  "pull request open": () => t("opened a pull request"),
  "pull request push": () => t("updated the pull request"),
  "pull request merged": () => t("saw the pull request merged"),
  "review finish": () => t("finished a review"),
  "review reopen": () => t("reopened a review"),
  "second opinion": () => t("gave a second opinion"),
  "second opinion request": () => t("asked for a second opinion"),
  "second opinion cancel": () => t("cancelled the second opinion"),
  "review skip": () => t("opened a pull request without a review"),
  "finding send": () => t("sent a finding to be fixed"),
  "finding send all": () => t("sent every finding to be fixed"),
  "finding reply": () => t("answered a finding"),
  "finding reopen": () => t("reopened a finding"),
  "finding dismiss": () => t("dismissed a finding"),
  "finding change": () => t("changed a finding"),
  "thread open": () => t("commented on the review"),
  "thread reply": () => t("replied in the review"),
  "thread resolve": () => t("resolved a review thread"),
  "thread reopen": () => t("reopened a review thread"),
  "comment edit": () => t("edited a comment"),
  "comment remove": () => t("removed a comment"),
  "comment react": () => t("reacted to a comment"),
  "review request changes": () => t("requested changes in the review"),
  "review notes send": () => t("sent the review notes"),
  "review map": () => t("mapped the review"),
  "task result": () => t("delivered a result"),
  "session start": () => t("started a session"),
  "session resume": () => t("resumed a session"),
  "session end": () => t("ended a session"),
  "open": () => t("opened a session"),
  "close": () => t("closed a session"),
  "start": () => t("started a session from the phone"),
  "end": () => t("ended a session from the phone"),
  "forget": () => t("removed an ended session"),
  "tool": () => t("used"),
  "agent start": () => t("started the agent"),
  "agent stop": () => t("stopped an agent"),
  "agent tell": () => t("sent a message to an agent"),
  "job stop": () => t("stopped a background command"),
  "conversation compact": () => t("compacted a conversation"),
  "conversation rewrite": () => t("rewrote a conversation"),
  "console clear": () => t("cleared the console"),
  "look": () => t("opened a page"),
  "browser install": () => t("downloaded the Chrome extension"),
  "browser disconnect": () => t("disconnected Chrome"),
  "browser reconnect": () => t("reconnected Chrome"),
  "daemon": () => t("called the background service"),
};
const FAMILIES = ["directory", "daemon"];
const SAID = ["tool", "command", "connector", "provider", "plugin", "watch", "agent", "workflow", "workspace", "folder", "setting", "value", "mode", "title", "column", "issue", "branch", "environment"];
const COLUMNS = { backlog: () => t("Brief"), planning: () => t("Plan|stage"), working: () => t("Build"), review: () => t("Review|column"), done: () => t("Shipped") };
const WAYS = { terminal: () => t("Terminal"), web: () => t("Web"), phone: () => t("Phone"), print: () => t("Script"), app: () => t("App"), watch: () => t("Watch"), agent: () => t("Agent"), daemon: () => t("Background") };

function upper(text) {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

export function knownAct(did) {
  const name = Object.hasOwn(ACTS, did) ? did : FAMILIES.find((family) => did?.startsWith(`${family} `));
  return name ? ACTS[name]() : "";
}

export function actName(did) {
  return upper(knownAct(did) || did || "—");
}

export function wayName(via) {
  return Object.hasOwn(WAYS, via) ? WAYS[via]() : via || "";
}

export function whoName(id, name = "") {
  if (!id) return t("Someone unknown");
  if (id === "agent") return brand.title;
  if (id === "server" || id === "daemon") return t("Server");
  if (id === "owner" && (!name || name === id)) return t("Owner");
  return id === "webhook" ? "Webhook" : name || id;
}

function partOf(key, value) {
  if (key === "column" && Object.hasOwn(COLUMNS, value)) return COLUMNS[value]();
  return key === "workspace" || key === "folder" ? value.split("/").filter(Boolean).pop() || value : value;
}

export function aboutOf(entry, summary) {
  const fields = Object.fromEntries(entry.fields || []);
  const about = entry.class === "User Management" ? fields["user.name"] : summary.person;
  const target = entry.did?.startsWith("access ") ? [about, roleOf(fields["iam_roles.0.name"] || summary.as)] : [];
  const kept = SAID.filter((key) => summary[key] && (key !== "workspace" || entry.did === "trust"));
  return [...target, ...kept.map((key) => partOf(key, String(summary[key])))].filter(Boolean);
}

function roleOf(role) {
  return role ? roleName(role) : "";
}

const CLOSE = 120000;

function follows(newer, older) {
  if (!newer.own || !older.own || newer.outcome !== "done" || older.outcome !== "done" || !newer.at || !older.at) return false;
  if (new Date(newer.at).toDateString() !== new Date(older.at).toDateString()) return false;
  const same = newer.who === older.who && newer.did === older.did && knownCommand(newer) === knownCommand(older);
  return same || newer.at - older.at <= CLOSE;
}

function knownCommand(entry) {
  return (entry.fields || []).find(([key]) => key === "unmapped.command" || key === "command")?.[1] || "";
}

export function folded(lines, last = null) {
  const groups = [];
  let group = last;
  for (const entry of lines) {
    if (group && follows(group.entries.at(-1), entry)) group.entries.push(entry);
    else groups.push((group = { entries: [entry] }));
  }
  return groups;
}

export function groupText(entries) {
  const names = [...new Set(entries.map((entry) => knownAct(entry.did) || entry.did))];
  return names.slice(0, 2).join(" · ") + (names.length > 2 ? " …" : "");
}

const FOLDER = /\/tasks\/task-([0-9a-f]{6})(?:\/|$)/;

export function workedCard(cards, session, folder) {
  const own = session && cards.find((card) => card.session === session);
  const start = folder.match(FOLDER)?.[1];
  return own || (start && cards.find((card) => card.id.startsWith(start))) || undefined;
}
