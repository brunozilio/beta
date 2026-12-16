import { run } from "./git";
import type { Pull } from "./types";

export async function account(): Promise<string> {
  const ran = await run(["gh", "api", "user", "--jq", ".login"], process.cwd());
  return ran.ok ? ran.out.trim() : "";
}

export async function create(path: string, base: string, title: string, body: string): Promise<Pull> {
  const target = base.replace(/^origin\//, "");
  const made = await run(["gh", "pr", "create", "--base", target, "--title", title, "--body-file", "-"], path, body);
  if (!made.ok && !/already exists/.test(made.err)) {
    throw new Error(`gh pr create failed: ${made.err.trim() || made.out.trim()}; check gh auth status`);
  }
  const pull = await view(path);
  if (!pull) throw new Error("the pull request was created but gh pr view cannot find it; open it with gh pr view --web");
  return pull;
}

export function checksOf(rollup: any[]): string {
  if (!rollup?.length) return "";
  const states = rollup.map((each) => String(each.conclusion || each.state || each.status || "").toUpperCase());
  if (states.some((state) => ["FAILURE", "ERROR", "CANCELLED", "TIMED_OUT"].includes(state))) return "failing";
  if (states.some((state) => ["PENDING", "IN_PROGRESS", "QUEUED", "EXPECTED", ""].includes(state))) return "pending";
  return "passing";
}

export async function view(path: string, ref = ""): Promise<Pull | null> {
  const args = ["gh", "pr", "view", ...(ref ? [ref] : []), "--json", "url,number,state,additions,deletions,statusCheckRollup"];
  const ran = await run(args, path);
  if (!ran.ok) return null;
  const found = JSON.parse(ran.out);
  return {
    url: found.url,
    number: found.number,
    state: found.state,
    additions: found.additions,
    deletions: found.deletions,
    checks: checksOf(found.statusCheckRollup),
  };
}
