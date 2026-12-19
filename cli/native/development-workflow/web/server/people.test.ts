import { expect, test } from "bun:test";
import { blank } from "./flow";
import { eventFor, may, owned, personOf, sees } from "./people";

const person = (role: string, seen = "all", id = "ana") =>
  personOf(new Headers({ "X-Person-Id": id, "X-Person-Name": "Ana%20Z%C3%A9", "X-Person-Role": role, "X-Person-Sees": seen }));

test("with no one named the board belongs to whoever runs it", () => {
  const alone = personOf(new Headers());
  expect(may(alone, "POST /api/projects")).toBe(true);
  expect(owned(alone, blank({ title: "a" })).owner).toBeUndefined();
});

test("each role does what it may and a role nobody knows only looks", () => {
  const can = (role: string, route: string) => may(person(role), route);
  expect(person("admin").name).toBe("Ana Zé");
  for (const role of ["viewer", "root", ""]) {
    expect(can(role, "GET /api/state")).toBe(true);
    expect(can(role, "POST /api/cards/:id/answer")).toBe(false);
    expect(can(role, "POST /api/cards")).toBe(false);
  }
  expect(can("approver", "POST /api/cards/:id/plan")).toBe(true);
  expect(can("approver", "POST /api/cards/:id/message")).toBe(false);
  expect(can("operator", "POST /api/cards/:id/message")).toBe(true);
  expect(can("operator", "POST /api/console")).toBe(false);
  expect(can("operator", "PUT /api/projects/:id")).toBe(false);
  expect(can("operator", "GET /api/spaces")).toBe(false);
  expect(can("admin", "POST /api/console")).toBe(true);
});

test("whoever sees only their own tasks takes one nobody has and never sees another person's", () => {
  const [ana, bia] = [person("operator", "own"), person("operator", "own", "bia")];
  const card = blank({ title: "a" });
  expect(sees(ana, card) && sees(bia, card)).toBe(true);
  owned(ana, card);
  owned(bia, card);
  expect(card.owner?.id).toBe("ana");
  expect(sees(bia, card)).toBe(false);
  expect(sees(person("admin", "all", "cris"), card)).toBe(true);
  expect(eventFor(bia, card)).toEqual({ id: card.id, gone: true });
  expect(eventFor(ana, card)).toBe(card);
  expect(eventFor(ana, { console: {} })).toBe(null);
  expect(eventFor(ana, { menu: {} })).toEqual({ menu: {} });
});
