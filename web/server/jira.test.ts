import { describe, expect, test } from "bun:test";
import { jiraFrom } from "./config";
import { plain } from "./jira";
import { checksOf } from "./github";
import { counted, slug } from "./git";

describe("Jira", () => {
  test("a document in Atlassian's format reads as plain text with lists", () => {
    const adf = {
      type: "doc",
      content: [
        { type: "paragraph", content: [{ type: "text", text: "Ship it." }] },
        { type: "bulletList", content: [{ type: "listItem", content: [{ type: "paragraph", content: [{ type: "text", text: "one" }] }] }] },
      ],
    };
    expect(plain(adf)).toBe("Ship it.\n\n- one");
  });

  test("the connector kept by the program gives the credentials", () => {
    const settings = { connectors: [{ name: "jira", url: "https://jira.test/", user: "JIRA_USER", token: "JIRA_TOKEN", auth: "kept" }] };
    const grants = { jira: { JIRA_USER: "me@test", JIRA_TOKEN: "secret" } };
    expect(jiraFrom(settings, grants, {})).toEqual({ url: "https://jira.test", user: "me@test", token: "secret" });
  });

  test("without a token there is no Jira", () => {
    const settings = { connectors: [{ name: "jira", url: "https://jira.test", user: "JIRA_USER", token: "JIRA_TOKEN" }] };
    expect(jiraFrom(settings, {}, {})).toBeNull();
  });
});

describe("GitHub and git", () => {
  test("one failing check makes the pull request fail", () => {
    expect(checksOf([{ conclusion: "SUCCESS" }, { conclusion: "FAILURE" }])).toBe("failing");
    expect(checksOf([{ conclusion: "SUCCESS" }, { status: "IN_PROGRESS" }])).toBe("pending");
    expect(checksOf([{ conclusion: "SUCCESS" }])).toBe("passing");
  });

  test("a diff counts added and removed lines, not its headers", () => {
    expect(counted("--- a/x\n+++ b/x\n@@ -1 +1,2 @@\n-a\n+b\n+c\n")).toEqual({ added: 2, removed: 1 });
  });

  test("a branch name drops accents and symbols", () => {
    expect(slug("Frete grátis a partir de $50!")).toBe("frete-gratis-a-partir-de-50");
  });
});
