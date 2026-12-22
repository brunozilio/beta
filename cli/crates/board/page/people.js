import { t } from "./words.js";

export const ROLES = ["admin", "operator", "approver", "viewer"];

export function roleName(role) {
  return { owner: t("Owner"), admin: t("Administrator"), operator: t("Operator"), approver: t("Approver"), viewer: t("Viewer") }[role] || t("From company groups");
}

export function roleNote(role) {
  return { admin: t("Everything, people and settings included"), operator: t("Creates and runs tasks"), approver: t("Answers approvals and reviews plans"), viewer: t("Only sees") }[role];
}

export function roleItems(now, pick) {
  return ROLES.map((role) => ({ label: roleName(role), note: roleNote(role), on: role === now, run: () => role !== now && pick(role) }));
}
