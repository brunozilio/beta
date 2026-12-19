import { existsSync, readdirSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";

export type Ran = { ok: boolean; out: string; err: string };

export async function run(command: string[], cwd: string, input?: string, extra: Record<string, string> = {}): Promise<Ran> {
  if (!Bun.which(command[0])) return { ok: false, out: "", err: `${command[0]} is not installed on this machine` };
  const child = Bun.spawn(command, {
    cwd,
    stdin: input === undefined ? "ignore" : new TextEncoder().encode(input),
    stdout: "pipe",
    stderr: "pipe",
    env: { ...process.env, GIT_TERMINAL_PROMPT: "0", ...extra },
  });
  const [out, err, code] = await Promise.all([
    new Response(child.stdout).text(),
    new Response(child.stderr).text(),
    child.exited,
  ]);
  return { ok: code === 0, out, err };
}

async function git(cwd: string, ...args: string[]): Promise<string> {
  const ran = await run(["git", ...args], cwd);
  if (!ran.ok) throw new Error(`git ${args[0]} failed in ${cwd}: ${ran.err.trim() || ran.out.trim()}`);
  return ran.out.trim();
}

export function repositories(workspace: string): { name: string; path: string }[] {
  const found: { name: string; path: string }[] = [];
  if (existsSync(join(workspace, ".git"))) found.push({ name: basename(workspace), path: workspace });
  for (const entry of readdirSync(workspace)) {
    if (entry.startsWith(".")) continue;
    const path = join(workspace, entry);
    try {
      if (statSync(path).isDirectory() && existsSync(join(path, ".git"))) found.push({ name: entry, path });
    } catch {}
  }
  return found.sort((a, b) => a.name.localeCompare(b.name));
}

export async function integration(repo: string): Promise<string> {
  const head = await run(["git", "symbolic-ref", "--short", "refs/remotes/origin/HEAD"], repo);
  if (head.ok && head.out.trim()) return head.out.trim();
  for (const name of ["main", "master", "develop"]) {
    const found = await run(["git", "rev-parse", "--verify", "--quiet", `origin/${name}`], repo);
    if (found.ok) return `origin/${name}`;
  }
  return "HEAD";
}

export function slug(text: string): string {
  return text
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "")
    .slice(0, 40)
    .replace(/-$/, "");
}

export function branchFor(key: string, title: string): { folder: string; branch: string } {
  const folder = key.replace(/[^A-Za-z0-9._-]/g, "-");
  return { folder, branch: `task/${folder.toLowerCase()}${title ? `-${slug(title)}` : ""}`.slice(0, 80) };
}

export async function worktree(repo: string, key: string, title: string, at?: string): Promise<{ path: string; branch: string; base: string }> {
  const named = branchFor(key, title);
  const path = at ?? join(repo, ".agents", "worktrees", named.folder);
  const branch = named.branch;
  await run(["git", "fetch", "--quiet", "origin"], repo);
  const base = await integration(repo);
  if (existsSync(path)) {
    const current = await git(path, "rev-parse", "--abbrev-ref", "HEAD");
    return { path, branch: current, base };
  }
  const exists = await run(["git", "rev-parse", "--verify", "--quiet", `refs/heads/${branch}`], repo);
  if (exists.ok) await git(repo, "worktree", "add", path, branch);
  else await git(repo, "worktree", "add", "-b", branch, path, base);
  return { path, branch, base };
}

const QUIET = ["git", "--no-optional-locks"];

export async function changes(path: string, base: string, prefix = ""): Promise<string> {
  if (!existsSync(path)) return "";
  const lead = prefix ? `${prefix}/` : "";
  const named = [`--src-prefix=a/${lead}`, `--dst-prefix=b/${lead}`];
  const tracked = await run([...QUIET, "diff", "--no-color", "--no-ext-diff", ...named, "-U3", base, "--", ".", ":(exclude).agents"], path);
  const listed = await run([...QUIET, "ls-files", "--others", "--exclude-standard", "--", ".", ":(exclude).agents"], path);
  const fresh = listed.ok ? listed.out.split("\n").filter(Boolean).slice(0, 200) : [];
  const added = await Promise.all(fresh.map((file) => run([...QUIET, "diff", "--no-color", "--no-ext-diff", ...named, "--no-index", "--", "/dev/null", file], path)));
  return [tracked.ok ? tracked.out : "", ...added.map((ran) => ran.out)].filter(Boolean).join("");
}

export function counted(diff: string): { added: number; removed: number } {
  let added = 0;
  let removed = 0;
  for (const line of diff.split("\n")) {
    if (line.startsWith("+") && !line.startsWith("+++")) added += 1;
    else if (line.startsWith("-") && !line.startsWith("---")) removed += 1;
  }
  return { added, removed };
}

export async function files(path: string): Promise<string[]> {
  if (!existsSync(path)) return [];
  const ran = await run(["git", "ls-files", "--cached", "--others", "--exclude-standard"], path);
  return ran.ok ? ran.out.split("\n").filter(Boolean) : [];
}

export async function dirty(path: string): Promise<boolean> {
  const ran = await run([...QUIET, "status", "--porcelain", "--", ".", ":(exclude).agents"], path);
  return ran.ok && ran.out.trim().length > 0;
}

export async function ahead(path: string, base: string): Promise<number> {
  const ran = await run(["git", "rev-list", "--count", `${base}..HEAD`], path);
  return ran.ok ? Number(ran.out.trim()) || 0 : 0;
}

export async function commitAll(path: string, message: string): Promise<void> {
  await git(path, "add", "--all", "--", ".", ":(exclude).agents");
  await git(path, "commit", "--quiet", "-m", message);
}

export async function push(path: string, branch: string): Promise<void> {
  await git(path, "push", "--quiet", "--set-upstream", "origin", branch);
}

export async function drop(repo: string, path: string): Promise<void> {
  if (existsSync(path)) await run(["git", "worktree", "remove", "--force", path], repo);
}

export async function snapshot(path: string): Promise<string> {
  const index = join(tmpdir(), `board-snapshot-${crypto.randomUUID()}`);
  const env = { GIT_INDEX_FILE: index };
  try {
    const head = await run([...QUIET, "read-tree", "HEAD"], path, undefined, env);
    if (!head.ok) await run([...QUIET, "read-tree", "--empty"], path, undefined, env);
    const added = await run([...QUIET, "add", "--all", "--", ".", ":(exclude).agents"], path, undefined, env);
    if (!added.ok) throw new Error(`git add failed in ${path}: ${added.err.trim()}`);
    const tree = await run([...QUIET, "write-tree"], path, undefined, env);
    if (!tree.ok) throw new Error(`git write-tree failed in ${path}: ${tree.err.trim()}`);
    return tree.out.trim();
  } finally {
    rmSync(index, { force: true });
  }
}

export type Rewound = { path: string; status: string; added: number; removed: number };

export async function since(path: string, tree: string): Promise<Rewound[]> {
  const now = await snapshot(path);
  const statuses = await git(path, "diff-tree", "-r", "--no-renames", "--name-status", tree, now);
  const counts = await git(path, "diff-tree", "-r", "--no-renames", "--numstat", tree, now);
  const counted = new Map<string, [number, number]>();
  for (const line of counts.split("\n").filter(Boolean)) {
    const [added, removed, file] = line.split("\t");
    counted.set(file, [Number(added) || 0, Number(removed) || 0]);
  }
  return statuses
    .split("\n")
    .filter(Boolean)
    .map((line) => {
      const [status, file] = line.split("\t");
      const [added, removed] = counted.get(file) ?? [0, 0];
      return { path: file, status, added, removed };
    });
}

export async function rewind(path: string, tree: string): Promise<Rewound[]> {
  const changed = await since(path, tree);
  const fresh = changed.filter((file) => file.status === "A").map((file) => file.path);
  const restored = changed.filter((file) => file.status !== "A").map((file) => file.path);
  for (const file of fresh) rmSync(join(path, file), { force: true });
  if (restored.length) await git(path, "restore", `--source=${tree}`, "--worktree", "--", ...restored.map((file) => `:(literal)${file}`));
  return changed;
}
