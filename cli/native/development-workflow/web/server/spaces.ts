import type { Config, Jira, Zephyr } from "./config";

export type Space = { key: string; name: string };
export type Spaces = { jira: Space[] | null; confluence: Space[] | null; zephyr: Space[] | null; problems: string[] };

const LIFE = 5 * 60 * 1000;
let cached: { at: number; spaces: Spaces } | null = null;

function basic(jira: Jira): string {
  return `Basic ${Buffer.from(`${jira.user}:${jira.token}`).toString("base64")}`;
}

async function fetched(url: string, authorization: string): Promise<any> {
  const response = await fetch(url, { headers: { Authorization: authorization, Accept: "application/json" }, signal: AbortSignal.timeout(10000) });
  if (!response.ok) throw new Error(`${new URL(url).host} answered ${response.status}`);
  return response.json();
}

function sorted(spaces: Space[]): Space[] {
  const seen = new Set<string>();
  return spaces.filter((space) => space.key && !seen.has(space.key) && seen.add(space.key)).sort((a, b) => a.name.localeCompare(b.name));
}

export async function jiraProjects(jira: Jira): Promise<Space[]> {
  const found: Space[] = [];
  for (let start = 0; start < 1000; start += 100) {
    const page = await fetched(`${jira.url}/rest/api/3/project/search?maxResults=100&startAt=${start}&orderBy=name`, basic(jira));
    found.push(...(page.values || []).map((each: any) => ({ key: String(each.key), name: String(each.name || each.key) })));
    if (page.isLast !== false || !(page.values || []).length) break;
  }
  return sorted(found);
}

export function confluenceBase(jira: Jira): string {
  if (jira.wiki) return jira.wiki;
  const gateway = jira.url.match(/^(https:\/\/api\.atlassian\.com)\/ex\/jira\/([^/]+)/);
  if (gateway) return `${gateway[1]}/ex/confluence/${gateway[2]}`;
  return new URL(jira.url).origin;
}

export async function confluenceSpaces(jira: Jira): Promise<Space[]> {
  const found: Space[] = [];
  let next: string | null = `${confluenceBase(jira)}/wiki/api/v2/spaces?limit=250&type=global`;
  for (let round = 0; next && round < 8; round += 1) {
    const page: any = await fetched(next, basic(jira));
    found.push(...(page.results || []).map((each: any) => ({ key: String(each.key), name: String(each.name || each.key) })));
    const link = page._links?.next;
    next = link ? `${confluenceBase(jira)}${link.startsWith("/wiki") ? "" : "/wiki"}${link}` : null;
  }
  return sorted(found);
}

export async function zephyrProjects(zephyr: Zephyr, named: Space[]): Promise<Space[]> {
  const page = await fetched(`${zephyr.url}/projects?maxResults=1000`, `Bearer ${zephyr.token}`);
  const names = new Map(named.map((space) => [space.key, space.name]));
  return sorted(
    (page.values || [])
      .filter((each: any) => each.enabled !== false)
      .map((each: any) => ({ key: String(each.key), name: names.get(String(each.key)) || String(each.key) })),
  );
}

export async function spaces(config: Config, fresh = false): Promise<Spaces> {
  if (!fresh && cached && Date.now() - cached.at < LIFE) return cached.spaces;
  const problems: string[] = [];
  const attempt = async (what: string, work: () => Promise<Space[]>): Promise<Space[] | null> => {
    try {
      return await work();
    } catch (error) {
      problems.push(`${what}: ${(error as Error).message}`);
      return null;
    }
  };
  const jira = config.jira;
  const [projects, wiki] = await Promise.all([
    jira ? attempt("Jira", () => jiraProjects(jira)) : null,
    jira ? attempt("Confluence", () => confluenceSpaces(jira)) : null,
  ]);
  const zephyr = config.zephyr;
  const tests = zephyr ? await attempt("Zephyr", () => zephyrProjects(zephyr, projects ?? [])) : null;
  const found = { jira: projects, confluence: wiki, zephyr: tests, problems };
  cached = { at: Date.now(), spaces: found };
  return found;
}
