import { existsSync, readdirSync, statSync } from "node:fs";
import { basename, join } from "node:path";

export type Ran = { ok: boolean; out: string; err: string };

export async function run(command: string[], cwd: string, input?: string): Promise<Ran> {
  const child = Bun.spawn(command, {
    cwd,
    stdin: input === undefined ? "ignore" : new TextEncoder().encode(input),
    stdout: "pipe",
    stderr: "pipe",
    env: { ...process.env, GIT_TERMINAL_PROMPT: "0" },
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

export async function worktree(repo: string, key: string, title: string): Promise<{ path: string; branch: string; base: string }> {
  const folder = key.replace(/[^A-Za-z0-9._-]/g, "-");
  const path = join(repo, ".agents", "worktrees", folder);
  const branch = `beta/${folder.toLowerCase()}${title ? `-${slug(title)}` : ""}`.slice(0, 80);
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

export async function changes(path: string, base: string): Promise<string> {
  if (!existsSync(path)) return "";
  const tracked = await run([...QUIET, "diff", "--no-color", "--no-ext-diff", "-U3", base, "--", ".", ":(exclude).agents"], path);
  const listed = await run([...QUIET, "ls-files", "--others", "--exclude-standard", "--", ".", ":(exclude).agents"], path);
  const fresh = listed.ok ? listed.out.split("\n").filter(Boolean).slice(0, 200) : [];
  const added = await Promise.all(fresh.map((file) => run([...QUIET, "diff", "--no-color", "--no-ext-diff", "--no-index", "--", "/dev/null", file], path)));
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
