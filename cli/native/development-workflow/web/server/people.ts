import type { Card } from "./types";

export type Role = "viewer" | "approver" | "operator" | "admin" | "owner";
export type Person = { id: string; name: string; role: Role; sees: "own" | "all" };

const ROLES: Role[] = ["viewer", "approver", "operator", "admin", "owner"];
const ALONE: Person = { id: "", name: "", role: "owner", sees: "all" };

const ADMIN = [
  "GET /api/spaces",
  "PUT /api/jira/query",
  "POST /api/folders/look",
  "POST /api/folders/pick",
  "POST /api/projects",
  "PUT /api/projects/:id",
  "DELETE /api/projects/:id",
  "POST /api/console",
  "POST /api/console/dialog",
  "POST /api/console/stop",
  "DELETE /api/console",
];
const APPROVER = ["POST /api/cards/:id/plan", "POST /api/cards/:id/answer"];

function needed(route: string): Role {
  if (ADMIN.includes(route)) return "admin";
  if (APPROVER.includes(route)) return "approver";
  return route.startsWith("GET ") ? "viewer" : "operator";
}

function decoded(value: string): string {
  try {
    return decodeURIComponent(value);
  } catch {
    return value;
  }
}

export function personOf(headers: Headers): Person {
  const id = headers.get("x-person-id");
  if (id === null) return ALONE;
  const role = headers.get("x-person-role") as Role;
  return {
    id: decoded(id),
    name: decoded(headers.get("x-person-name") ?? ""),
    role: ROLES.includes(role) ? role : "viewer",
    sees: headers.get("x-person-sees") === "all" ? "all" : "own",
  };
}

export function atLeast(person: Person, role: Role): boolean {
  return ROLES.indexOf(person.role) >= ROLES.indexOf(role);
}

export function may(person: Person, route: string): boolean {
  return atLeast(person, needed(route));
}

export function sees(person: Person, card: Card): boolean {
  return person.sees === "all" || !card.owner || card.owner.id === person.id;
}

export function owned(person: Person, card: Card): Card {
  if (person.id && !card.owner) card.owner = { id: person.id, name: person.name };
  return card;
}

export function eventFor(person: Person, event: any): any {
  if (event.console) return atLeast(person, "admin") ? event : null;
  if (event.gone || !event.items) return event;
  return sees(person, event) ? event : { id: event.id, gone: true };
}
