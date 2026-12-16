import { existsSync, mkdirSync, readdirSync, rmdirSync, rmSync } from "node:fs";
import { join, relative } from "node:path";
import * as git from "./git";
import type { Repository } from "./projects";
import type { Card, Tree } from "./types";

export function treesOf(card: Card): Tree[] {
  if (card.trees) return card.trees;
  if (!card.worktree) return [];
  return [{ name: "", repo: card.repo, path: card.worktree, branch: card.branch, base: card.base, pull: card.pull }];
}

function prefixOf(card: Card, tree: Tree): string {
  return relative(card.worktree, tree.path);
}

function joined(prefix: string, path: string): string {
  return prefix ? `${prefix}/${path}` : path;
}

export async function open(card: Card, repos: Repository[], data: string): Promise<void> {
  const key = card.key || `task-${card.id.slice(0, 6)}`;
  const folder = join(data, "tasks", git.branchFor(key, "").folder);
  mkdirSync(folder, { recursive: true, mode: 0o700 });
  const trees: Tree[] = [];
  for (const repo of repos) {
    const made = await git.worktree(repo.path, key, card.title, join(folder, repo.name));
    trees.push({ name: repo.name, repo: repo.path, path: made.path, branch: made.branch, base: made.base, pull: null });
  }
  card.worktree = folder;
  card.trees = trees;
  card.repo = trees[0]?.repo ?? "";
  card.branch = trees[0]?.branch ?? "";
  card.base = trees[0]?.base ?? "";
}

export async function changes(card: Card): Promise<string> {
  const each = await Promise.all(treesOf(card).map((tree) => git.changes(tree.path, tree.base, prefixOf(card, tree))));
  return each.filter(Boolean).join("");
}

export async function files(card: Card, fallback: string): Promise<string[]> {
  const trees = treesOf(card);
  if (!trees.length) return fallback ? git.files(fallback) : [];
  const each = await Promise.all(trees.map(async (tree) => (await git.files(tree.path)).map((path) => joined(prefixOf(card, tree), path))));
  return each.flat();
}

export async function snapshot(card: Card): Promise<string> {
  const taken: Record<string, string> = {};
  for (const tree of treesOf(card)) taken[tree.path] = await git.snapshot(tree.path);
  return JSON.stringify(taken);
}

function checkpoints(card: Card, checkpoint: string): { tree: Tree; at: string }[] {
  const trees = treesOf(card);
  if (!checkpoint.startsWith("{")) return trees.length ? [{ tree: trees[0], at: checkpoint }] : [];
  const taken: Record<string, string> = JSON.parse(checkpoint);
  return trees.filter((tree) => taken[tree.path]).map((tree) => ({ tree, at: taken[tree.path] }));
}

export async function since(card: Card, checkpoint: string): Promise<git.Rewound[]> {
  const each = await Promise.all(
    checkpoints(card, checkpoint).map(async ({ tree, at }) => (await git.since(tree.path, at)).map((file) => ({ ...file, path: joined(prefixOf(card, tree), file.path) }))),
  );
  return each.flat();
}

export async function rewind(card: Card, checkpoint: string): Promise<void> {
  for (const { tree, at } of checkpoints(card, checkpoint)) await git.rewind(tree.path, at);
}

export async function drop(card: Card): Promise<void> {
  for (const tree of treesOf(card)) await git.drop(tree.repo, tree.path);
  if (!card.trees || !existsSync(card.worktree)) return;
  if (!card.trees.length && card.worktree.includes("/tasks/")) rmSync(card.worktree, { recursive: true, force: true });
  else if (!readdirSync(card.worktree).length) rmdirSync(card.worktree);
}
