import type { Jira } from "./config";

export type Issue = { key: string; title: string; description: string; link: string; type: string; status: string; updated: number };

async function call(jira: Jira, path: string, init: RequestInit = {}): Promise<any> {
  const response = await fetch(`${jira.url}${path}`, {
    ...init,
    headers: {
      Authorization: `Basic ${Buffer.from(`${jira.user}:${jira.token}`).toString("base64")}`,
      Accept: "application/json",
      "Content-Type": "application/json",
      ...(init.headers || {}),
    },
  });
  if (!response.ok) {
    const said = (await response.text()).slice(0, 300);
    throw new Error(`Jira answered ${response.status} on ${path}: ${said}; check the jira connector in /tools`);
  }
  return response.status === 204 ? null : response.json();
}

export function plain(adf: any): string {
  if (adf == null) return "";
  if (typeof adf === "string") return adf;
  const walk = (node: any): string => {
    if (!node) return "";
    if (node.type === "text") return node.text ?? "";
    if (node.type === "hardBreak") return "\n";
    const inner = (node.content || []).map(walk).join("");
    switch (node.type) {
      case "paragraph":
        return `${inner}\n\n`;
      case "heading":
        return `${"#".repeat(node.attrs?.level ?? 2)} ${inner}\n\n`;
      case "listItem":
        return `- ${inner.trim()}\n`;
      case "bulletList":
      case "orderedList":
        return `${inner}\n`;
      case "codeBlock":
        return `\`\`\`\n${inner}\n\`\`\`\n\n`;
      default:
        return inner;
    }
  };
  return walk(adf).trim();
}

let known = process.env.JIRA_SITE?.replace(/\/$/, "") ?? "";

export async function learn(jira: Jira): Promise<void> {
  if (known) return;
  const info = await call(jira, "/rest/api/2/serverInfo").catch(() => null);
  if (info?.baseUrl) known = String(info.baseUrl).replace(/\/$/, "");
}

export function browse(jira: Jira, key: string, self?: string): string {
  const origin = self ? new URL(self).origin : "";
  if (origin && !origin.includes("api.atlassian.com")) return `${origin}/browse/${key}`;
  return known ? `${known}/browse/${key}` : "";
}

export function issue(jira: Jira, raw: any): Issue {
  return {
    key: raw.key,
    title: raw.fields?.summary ?? raw.key,
    description: plain(raw.fields?.description),
    link: browse(jira, raw.key, raw.self),
    type: raw.fields?.issuetype?.name ?? "",
    status: raw.fields?.status?.name ?? "",
    updated: Date.parse(raw.fields?.updated ?? "") || Date.now(),
  };
}

export async function search(jira: Jira, jql: string): Promise<Issue[]> {
  await learn(jira);
  const fields = "summary,description,issuetype,status,updated";
  const query = `jql=${encodeURIComponent(jql)}&maxResults=50&fields=${fields}`;
  const found = await call(jira, `/rest/api/3/search/jql?${query}`).catch(() => call(jira, `/rest/api/2/search?${query}`));
  return (found.issues || []).map((raw: any) => issue(jira, raw));
}

export async function comment(jira: Jira, key: string, body: string): Promise<void> {
  await call(jira, `/rest/api/2/issue/${encodeURIComponent(key)}/comment`, { method: "POST", body: JSON.stringify({ body }) });
}

export async function transition(jira: Jira, key: string, wanted: string[]): Promise<string | null> {
  const listed = await call(jira, `/rest/api/2/issue/${encodeURIComponent(key)}/transitions`);
  const names = wanted.map((name) => name.toLowerCase());
  const move = (listed.transitions || []).find(
    (each: any) => names.includes(String(each.name).toLowerCase()) || names.includes(String(each.to?.name).toLowerCase()),
  );
  if (!move) return null;
  await call(jira, `/rest/api/2/issue/${encodeURIComponent(key)}/transitions`, {
    method: "POST",
    body: JSON.stringify({ transition: { id: move.id } }),
  });
  return move.to?.name ?? move.name;
}

export async function me(jira: Jira): Promise<string> {
  const found = await call(jira, "/rest/api/2/myself");
  return found.displayName ?? found.emailAddress ?? "connected";
}
