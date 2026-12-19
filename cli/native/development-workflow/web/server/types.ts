export type Column = "backlog" | "planning" | "working" | "review" | "done";
export type Mode = "default" | "accept_edits" | "plan" | "bypass";
export type State = "idle" | "running" | "waiting" | "failed";

export type Item =
  | { id: string; kind: "user"; text: string; refs?: string[]; checkpoint?: string; at: number }
  | { id: string; kind: "text"; text: string; at: number }
  | { id: string; kind: "tool"; name: string; input: any; ok?: boolean; output?: string; status: "running" | "done" | "failed"; place?: { start: number; before: string[]; after: string[] }; at: number }
  | { id: string; kind: "agent"; agent: string; label: string; ok?: boolean; output?: string; status: "running" | "done" | "failed"; at: number }
  | { id: string; kind: "note"; text: string; at: number }
  | { id: string; kind: "verdict"; approved: boolean; said: string; comments: { quote: string; text: string }[]; at: number }
  | { id: string; kind: "plan"; plan: string; at: number }
  | { id: string; kind: "result"; text: string; cost: number; duration: number; at: number }
  | { id: string; kind: "error"; text: string; at: number }
  | { id: string; kind: "console"; text: string; tone: "notice" | "print" | "brief"; at: number }
  | { id: string; kind: "dialog"; asked: number; dialog: any; status: "pending" | "answered" | "closed"; answer?: string; at: number }
  | {
      id: string;
      kind: "ask";
      ask: "permission" | "question" | "review";
      asked: number;
      status: "pending" | "answered" | "expired";
      tool?: string;
      input?: any;
      preview?: string | null;
      reason?: string | null;
      questions?: { header: string; text: string; choices: { label: string; description: string }[]; multi: boolean }[];
      pages?: { name: string; text: string }[];
      answer?: string;
      at: number;
    };

export type Pull = { url: string; number: number; state: string; additions: number; deletions: number; checks?: string };

export type Tree = { name: string; repo: string; path: string; branch: string; base: string; pull: Pull | null };

export type Card = {
  id: string;
  owner?: { id: string; name: string };
  project: string;
  trees?: Tree[];
  key: string;
  title: string;
  description: string;
  source: "jira" | "local";
  link: string;
  issueType: string;
  jiraStatus: string;
  repo: string;
  column: Column;
  state: State;
  mode: Mode;
  effort: string;
  model?: string;
  branch: string;
  worktree: string;
  base: string;
  plan: string;
  planState: "none" | "pending" | "accepted";
  pull: Pull | null;
  items: Item[];
  added: number;
  removed: number;
  session: string;
  allowEdits: boolean;
  startedAt?: number;
  createdAt: number;
  updatedAt: number;
};
