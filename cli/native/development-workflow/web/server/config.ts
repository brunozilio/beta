import { homedir } from "node:os";
import { join, resolve } from "node:path";
import { existsSync, readFileSync, writeFileSync } from "node:fs";

export type Jira = { url: string; user: string; token: string; wiki?: string };

export type Zephyr = { url: string; token: string };

export type Config = {
  name: string;
  home: string;
  port: number;
  host: string;
  program: string;
  workspace: string;
  data: string;
  model: string;
  models: string[];
  effort: string;
  jira: Jira | null;
  zephyr: Zephyr | null;
  jql: string;
  skills: string;
};

function json(path: string): any {
  if (!existsSync(path)) return {};
  try {
    return JSON.parse(readFileSync(path, "utf8"));
  } catch {
    return {};
  }
}

export function brand(env: Record<string, string | undefined> = process.env, file = resolve(import.meta.dir, "../../../../../brand.toml")): string {
  if (env.PAGE_NAME) return env.PAGE_NAME;
  const found = existsSync(file) ? readFileSync(file, "utf8").match(/^name = "(.+)"$/m) : null;
  if (!found) throw new Error("the program's name is unknown: start the board from the program with /web, or set PAGE_NAME");
  return found[1];
}

function secret(kept: Record<string, string>, name: string | undefined): string {
  if (!name) return "";
  return process.env[name] || kept[name] || "";
}

export function jiraFrom(settings: any, grants: any, env: Record<string, string | undefined>): Jira | null {
  if (env.JIRA_URL && env.JIRA_USER && env.JIRA_TOKEN) {
    return { url: env.JIRA_URL.replace(/\/$/, ""), user: env.JIRA_USER, token: env.JIRA_TOKEN };
  }
  const connectors = settings.connectors || [];
  const entry = connectors.find((each: any) => each.name === "atlassian" && each.url) || connectors.find((each: any) => each.name === "jira" && each.url);
  if (!entry) return null;
  const kept = entry.auth === "kept" ? grants[entry.name] || {} : {};
  const user = secret(kept, entry.user);
  const token = secret(kept, entry.token);
  if (!user || !token) return null;
  const wiki = typeof entry.routes?.["/wiki"] === "string" ? String(entry.routes["/wiki"]).replace(/\/$/, "") : undefined;
  return { url: String(entry.url).replace(/\/$/, ""), user, token, ...(wiki ? { wiki } : {}) };
}

export function zephyrFrom(settings: any, grants: any, env: Record<string, string | undefined>): Zephyr | null {
  if (env.ZEPHYR_URL && env.ZEPHYR_TOKEN) return { url: env.ZEPHYR_URL.replace(/\/$/, ""), token: env.ZEPHYR_TOKEN };
  const entry = (settings.connectors || []).find((each: any) => each.name === "zephyr");
  if (!entry?.url) return null;
  const kept = entry.auth === "kept" ? grants[entry.name] || {} : {};
  const token = secret(kept, entry.token);
  return token ? { url: String(entry.url).replace(/\/$/, ""), token } : null;
}

function around(): string {
  if (!existsSync(import.meta.dir)) return process.cwd();
  const asked = Bun.spawnSync(["git", "rev-parse", "--path-format=absolute", "--git-common-dir"], { cwd: import.meta.dir });
  const common = asked.stdout.toString().trim();
  return common ? resolve(common, "../..") : resolve(import.meta.dir, "../../..");
}

export const JQL = "statusCategory != Done AND (assignee = currentUser() OR assignee is EMPTY) ORDER BY updated DESC";

function saved(path: string): { jql?: string } {
  return json(path);
}

export function keep(config: Config, jql: string) {
  config.jql = jql.trim() || JQL;
  writeFileSync(join(config.data, "settings.json"), JSON.stringify({ jql: config.jql }), { mode: 0o600 });
}

export function load(): Config {
  const name = brand();
  const home = process.env.PAGE_HOME || process.env[`${name.toUpperCase().replace(/-/g, "_")}_HOME`] || join(homedir(), `.${name}`);
  const settings = json(join(home, "config.json"));
  const grants = json(join(home, "grants.json"));
  return {
    name,
    home,
    port: Number(process.env.BOARD_PORT || 4747),
    host: process.env.BOARD_HOST || "127.0.0.1",
    program: process.env.PAGE_PROGRAM || process.env.BOARD_PROGRAM || name,
    workspace: resolve(process.env.PAGE_WORKSPACE || process.env.BOARD_WORKSPACE || around()),
    data: process.env.BOARD_DATA || join(home, "board"),
    model: settings.model || "",
    models: [...new Set([settings.model, settings.large_model, settings.execute_model, settings.review_model, settings.small_model].filter((id) => typeof id === "string" && id))],
    effort: settings.effort || "medium",
    jira: jiraFrom(settings, grants, process.env),
    zephyr: zephyrFrom(settings, grants, process.env),
    jql: process.env.BOARD_JQL || saved(join(process.env.BOARD_DATA || join(home, "board"), "settings.json")).jql || JQL,
    skills: resolve(import.meta.dir, "../../skills"),
  };
}
