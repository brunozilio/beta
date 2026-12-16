import { existsSync, mkdirSync, readFileSync, renameSync, statSync, writeFileSync } from "node:fs";
import { isAbsolute, join, normalize } from "node:path";
import { repositories } from "./git";

export type Project = {
  id: string;
  name: string;
  folders: string[];
  jira: string;
  confluence: string;
  zephyr: string;
  context: string;
  createdAt: number;
  updatedAt: number;
};

export type Repository = { name: string; path: string };

const KEY = /^[A-Za-z][A-Za-z0-9_~-]{0,49}$/;

function key(value: unknown, what: string): string {
  const text = String(value ?? "").trim();
  if (text && !KEY.test(text)) throw new Error(`${what} must be a key like SHOP`);
  return what === "the Jira space" || what === "the Zephyr project" ? text.toUpperCase() : text;
}

function folder(value: unknown): string {
  const text = String(value ?? "").trim().replace(/^~(?=\/|$)/, process.env.HOME ?? "~");
  if (!isAbsolute(text)) throw new Error(`${text || "a folder"} is not an absolute path`);
  const path = normalize(text).replace(/\/$/, "") || "/";
  if (!existsSync(path) || !statSync(path).isDirectory()) throw new Error(`${path} is not a folder on this computer`);
  return path;
}

export function checked(body: any, before?: Project): Project {
  const name = String(body.name ?? before?.name ?? "").trim().slice(0, 80);
  if (!name) throw new Error("name the project");
  const given = Array.isArray(body.folders) ? body.folders : before?.folders ?? [];
  const folders = [...new Set(given.filter((each: unknown) => String(each ?? "").trim()).map(folder))] as string[];
  if (!folders.length) throw new Error("add a folder");
  if (folders.length > 30) throw new Error("a project holds at most 30 folders");
  const context = String(body.context ?? before?.context ?? "");
  if (context.length > 20000) throw new Error("keep the project context under 20,000 characters");
  const now = Date.now();
  return {
    id: before?.id ?? crypto.randomUUID(),
    name,
    folders,
    jira: key(body.jira ?? before?.jira, "the Jira space"),
    confluence: key(body.confluence ?? before?.confluence, "the Confluence space"),
    zephyr: key(body.zephyr ?? before?.zephyr, "the Zephyr project"),
    context,
    createdAt: before?.createdAt ?? now,
    updatedAt: now,
  };
}

export function repositoriesOf(project: Project): Repository[] {
  const found: Repository[] = [];
  for (const path of project.folders) {
    if (!existsSync(path)) continue;
    const here = existsSync(join(path, ".git")) ? [{ name: path.split("/").pop() || path, path }] : repositories(path);
    for (const repo of here) if (!found.some((each) => each.path === repo.path)) found.push(repo);
  }
  const names = new Map<string, number>();
  return found.map((repo) => {
    const seen = names.get(repo.name) ?? 0;
    names.set(repo.name, seen + 1);
    return seen ? { ...repo, name: `${repo.name}-${seen + 1}` } : repo;
  });
}

export function remembered(text: string): string[] {
  return [...text.matchAll(/^\s*(?:[-*]\s*)?remember:\s*(.+?)\s*$/gim)].map((found) => found[1].slice(0, 500)).filter(Boolean);
}

export function kept(context: string, facts: string[]): { context: string; added: string[] } {
  const known = context.toLowerCase();
  const added = [...new Set(facts)].filter((fact) => !known.includes(fact.toLowerCase()));
  if (!added.length) return { context, added };
  const lines = added.map((fact) => `- ${fact}`).join("\n");
  return { context: context.trim() ? `${context.trimEnd()}\n${lines}` : lines, added };
}

export class Projects {
  private file: string;
  private list: Project[] = [];

  constructor(folder: string) {
    mkdirSync(folder, { recursive: true, mode: 0o700 });
    this.file = join(folder, "projects.json");
    if (existsSync(this.file)) this.list = JSON.parse(readFileSync(this.file, "utf8"));
  }

  all(): Project[] {
    return [...this.list].sort((a, b) => a.name.localeCompare(b.name));
  }

  get(id: string): Project | undefined {
    return this.list.find((project) => project.id === id);
  }

  put(project: Project): Project {
    const index = this.list.findIndex((each) => each.id === project.id);
    if (index >= 0) this.list[index] = project;
    else this.list.push(project);
    this.save();
    return project;
  }

  remove(id: string) {
    this.list = this.list.filter((project) => project.id !== id);
    this.save();
  }

  private save() {
    const temporary = `${this.file}.new`;
    writeFileSync(temporary, JSON.stringify(this.list, null, 2), { mode: 0o600 });
    renameSync(temporary, this.file);
  }
}

const PICKERS: Record<string, string[]> = {
  darwin: ["osascript", "-e", 'POSIX path of (choose folder with prompt "Choose a folder for the project")'],
  linux: ["zenity", "--file-selection", "--directory", "--title=Choose a folder for the project"],
};

export function canPick(): boolean {
  const command = PICKERS[process.platform];
  return Boolean(command && Bun.which(command[0]));
}

export async function pickFolder(): Promise<string | null> {
  const command = PICKERS[process.platform];
  if (!command || !Bun.which(command[0])) throw new Error("no folder picker here; type the path");
  const child = Bun.spawn(command, { stdout: "pipe", stderr: "ignore" });
  const [text, code] = await Promise.all([new Response(child.stdout).text(), child.exited]);
  const path = text.trim().replace(/(.)\/$/, "$1");
  return code === 0 && path ? path : null;
}

export type Folder = { path: string; exists: boolean; git: boolean; host: string; repos: number };

function hostOf(path: string): string {
  const asked = Bun.spawnSync(["git", "-C", path, "remote", "get-url", "origin"], { stdout: "pipe", stderr: "ignore" });
  const url = asked.stdout.toString().trim();
  const found = url.match(/^(?:[a-z+]+:\/\/)?(?:[^@/]+@)?([^/:]+)/i);
  return found ? found[1].toLowerCase() : "";
}

export function looked(raw: unknown): Folder {
  const path = String(raw ?? "").trim().replace(/^~(?=\/|$)/, process.env.HOME ?? "~");
  if (!isAbsolute(path) || !existsSync(path) || !statSync(path).isDirectory()) return { path, exists: false, git: false, host: "", repos: 0 };
  if (existsSync(join(path, ".git"))) return { path, exists: true, git: true, host: hostOf(path), repos: 1 };
  return { path, exists: true, git: false, host: "", repos: repositories(path).length };
}
