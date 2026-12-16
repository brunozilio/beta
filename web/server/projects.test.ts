import { expect, test } from "bun:test";
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { run } from "./git";
import { checked, kept, remembered, repositoriesOf } from "./projects";
import { changes, drop, files, open, since, snapshot, treesOf } from "./tasks";
import { blank } from "./flow";

async function repository(path: string) {
  mkdirSync(path, { recursive: true });
  await run(["git", "init", "--quiet", "-b", "main"], path);
  writeFileSync(join(path, "a.ts"), "one\n");
  await run(["git", "add", "a.ts"], path);
  await run(["git", "-c", "user.name=t", "-c", "user.email=t@t", "commit", "--quiet", "-m", "start"], path);
}

test("a project needs a name and folders that exist, and keys are kept upper case", () => {
  const folder = mkdtempSync(join(tmpdir(), "board-project-"));
  try {
    expect(() => checked({ name: "", folders: [folder] })).toThrow("name the project");
    expect(() => checked({ name: "Shop", folders: ["relative/path"] })).toThrow("absolute path");
    expect(() => checked({ name: "Shop", folders: [join(folder, "missing")] })).toThrow("not a folder");
    expect(() => checked({ name: "Shop", folders: [folder], jira: "bad key!" })).toThrow("Jira space");
    const project = checked({ name: "Shop", folders: [folder, `${folder}/`], jira: "shop", zephyr: "qa" });
    expect(project.folders).toEqual([folder]);
    expect(project.jira).toBe("SHOP");
    expect(project.zephyr).toBe("QA");
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

test("a folder is a repository itself or holds repositories one level down", async () => {
  const root = mkdtempSync(join(tmpdir(), "board-project-"));
  try {
    await repository(join(root, "api"));
    await repository(join(root, "group", "web"));
    await repository(join(root, "group", "mobile"));
    const project = checked({ name: "Shop", folders: [join(root, "api"), join(root, "group")] });
    expect(repositoriesOf(project).map((repo) => repo.name)).toEqual(["api", "mobile", "web"]);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("the agent's remember lines are added to the project context once", () => {
  const facts = remembered("Done.\n\nremember: Staging runs in AWS account 1234 (profile shop-stg)\n- remember: Deploys go through ArgoCD\nnot a remember: line");
  expect(facts).toEqual(["Staging runs in AWS account 1234 (profile shop-stg)", "Deploys go through ArgoCD"]);
  const first = kept("Prod is in eu-west-1", facts);
  expect(first.context).toBe("Prod is in eu-west-1\n- Staging runs in AWS account 1234 (profile shop-stg)\n- Deploys go through ArgoCD");
  expect(kept(first.context, facts).added).toEqual([]);
});

test("a task holds one worktree per repository and reads their changes with the repository in each path", async () => {
  const root = mkdtempSync(join(tmpdir(), "board-task-"));
  try {
    await repository(join(root, "repos", "api"));
    await repository(join(root, "repos", "web"));
    const project = checked({ name: "Shop", folders: [join(root, "repos")] });
    const card = blank({ title: "Free shipping", project: project.id });
    await open(card, repositoriesOf(project), join(root, "data"));
    expect(card.trees?.map((tree) => tree.name)).toEqual(["api", "web"]);
    const before = await snapshot(card);
    writeFileSync(join(card.worktree, "web", "a.ts"), "two\n");
    writeFileSync(join(card.worktree, "api", "b.ts"), "new\n");
    const diff = await changes(card);
    expect(diff).toContain("+++ b/web/a.ts");
    expect(diff).toContain("+++ b/api/b.ts");
    expect((await files(card, "")).sort()).toEqual(["api/a.ts", "api/b.ts", "web/a.ts"]);
    expect((await since(card, before)).map((file) => file.path).sort()).toEqual(["api/b.ts", "web/a.ts"]);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("a task without a project works in a folder of its own that is removed with it", async () => {
  const data = mkdtempSync(join(tmpdir(), "board-loose-"));
  try {
    const card = blank({ title: "Compare the AWS bills" });
    await open(card, [], data);
    expect(treesOf(card)).toEqual([]);
    expect(card.worktree.startsWith(join(data, "tasks"))).toBe(true);
    writeFileSync(join(card.worktree, "notes.md"), "draft");
    expect(await changes(card)).toBe("");
    await drop(card);
    expect(existsSync(card.worktree)).toBe(false);
  } finally {
    rmSync(data, { recursive: true, force: true });
  }
});
