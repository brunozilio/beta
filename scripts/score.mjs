import { execFile } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { cpus } from "node:os";
import { join } from "node:path";
import { promisify } from "node:util";

const run = promisify(execFile);
const days = Number(process.argv[2] ?? 7);
const HOUR = 3600;
const WINDOW = 24 * HOUR;
const LEAST = 20;
const CODE = ["*.rs", "*.js", "*.mjs", "*.ts", "*.css", "*.sh"];
const MADE = /^[0-9a-f]+\|(chore\(release\)|chore: merge |Merge )/;
const TESTS = /(^|\/)(tests?|testing)(\.rs|\/)|_tests\.rs|\.test\./;

if (!(days > 1)) {
  console.error("say how many days to look at, more than 1: node scripts/score.mjs 7");
  process.exit(2);
}

const git = async (...args) => {
  const { stdout } = await run("git", ["-c", "diff.noprefix=false", "-c", "diff.mnemonicPrefix=false", ...args], { maxBuffer: 1 << 28 });
  return stdout.split("\n").filter(Boolean);
};

const each = async (all, work) => {
  const left = all.entries();
  const done = new Array(all.length);
  const one = async () => {
    for (const [at, item] of left) done[at] = await work(item);
  };
  await Promise.all(Array.from({ length: Math.min(8, cpus().length) }, one));
  return done;
};

const [folder] = await git("rev-parse", "--path-format=absolute", "--git-common-dir");
const now = Math.floor(Date.now() / 1000);
const since = now - days * 24 * HOUR;
const log = join(folder, "reviews.tsv");
const lines = existsSync(log) ? readFileSync(log, "utf8").trim().split("\n") : [];
const read = new Set(
  lines
    .map((line) => line.split("\t"))
    .filter((parts) => parts[3] === "clean" || parts[3] === "serious")
    .map((parts) => parts[2]),
);

const listed = await git("log", "--first-parent", "--merges", `--since=${since}`, "--format=%H|%ct|%s", "origin/main");
const merges = listed.map((line) => {
  const [id, at, ...said] = line.split("|");
  const branch = said.join("|").match(/ from [^/ ]+\/(\S+)/)?.[1] ?? "";
  return { id, at: Number(at), branch, lines: 0, commits: [], fixes: new Set() };
});

const from = new Map();
await each(merges, async (merge) => {
  merge.commits = await git("log", "--no-merges", "--format=%H|%s", `${merge.id}^1..${merge.id}`);
  const brought = await git("log", "--format=%H|%s", `${merge.id}^1..${merge.id}^2`);
  const last = brought.find((line) => read.has(line.split("|")[0]) || !MADE.test(line));
  merge.read = last !== undefined && read.has(last.split("|")[0]);
  const counted = await git("diff", "--numstat", `${merge.id}^1`, merge.id, "--", ...CODE);
  for (const line of counted) {
    const [added, , file] = line.split("\t");
    if (!TESTS.test(file)) merge.lines += Number(added) || 0;
  }
});
for (const merge of merges) for (const commit of merge.commits) from.set(commit.split("|")[0], merge);

const fixes = merges.flatMap((merge) =>
  merge.commits.filter((commit) => /^[0-9a-f]+\|fix\b/.test(commit)).map((commit) => ({ id: commit.split("|")[0], merge })),
);
await each(fixes, async (fix) => {
  const spans = new Map();
  let file = "";
  for (const line of await git("diff", "-U0", `${fix.id}^`, fix.id, "--", ...CODE)) {
    if (line.startsWith("--- ")) file = line.startsWith("--- a/") ? line.slice(6).replace(/\t$/, "") : "";
    const hunk = line.match(/^@@ -(\d+)(?:,(\d+))? /);
    const size = Number(hunk?.[2] ?? 1);
    if (!hunk || !file || !size || TESTS.test(file)) continue;
    const start = Number(hunk[1]);
    spans.set(file, [...(spans.get(file) ?? []), "-L", `${start},${start + size - 1}`]);
  }
  for (const [path, ranges] of spans) {
    for (const line of await git("blame", "-l", "-s", ...ranges, `${fix.id}^`, "--", path)) {
      const made = from.get(line.split(" ")[0]);
      const later = made ? fix.merge.at - made.at : 0;
      if (made && made !== fix.merge && later > 0 && later <= WINDOW) made.fixes.add(fix.id);
    }
  }
});

const lane = (merge) => {
  if (merge.branch.startsWith("task/")) return "board task";
  return merge.read ? "direct, read" : "direct, unread";
};
const old = merges.filter((merge) => merge.lines >= LEAST && now - merge.at >= WINDOW);
console.log(`merges of the last ${days} days that are a day old, with ${LEAST} lines of code or more`);
for (const name of ["board task", "direct, read", "direct, unread"]) {
  const own = old.filter((merge) => lane(merge) === name);
  const again = own.filter((merge) => merge.fixes.size > 0).length;
  const share = own.length ? `${Math.round((100 * again) / own.length)}%` : "-";
  console.log(`${name.padEnd(15)} ${String(own.length).padStart(4)} merges, ${share.padStart(4)} fixed again within 24 hours`);
}
