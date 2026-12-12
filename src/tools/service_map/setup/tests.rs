use crate::tools::service_map::ServiceMap;
use sdk::Tool;
use testkit::{Rig, args};

fn product() -> Rig {
    Rig::new()
        .with_file("/work/orders/.git/HEAD", "ref: refs/heads/feature/x\n")
        .with_file(
            "/work/orders/.git/config",
            "[core]\n\tbare = false\n\thooksPath = .githooks\n[remote \"origin\"]\n\turl = git@github.com:acme/orders.git\n",
        )
        .with_file(
            "/work/orders/.git/refs/remotes/origin/HEAD",
            "ref: refs/remotes/origin/develop\n",
        )
        .with_file("/work/orders/mvnw", "#!/bin/sh\n")
        .with_file(
            "/work/orders/pom.xml",
            "<project><dependencies><dependency><artifactId>spring-boot-starter-test</artifactId></dependency></dependencies><build><plugins><plugin><artifactId>spotless-maven-plugin</artifactId></plugin><plugin><groupId>org.pitest</groupId></plugin></plugins></build></project>",
        )
        .with_file("/work/orders/src/main/java/Order.java", "class Order {}\n")
        .with_file(
            "/work/orders/src/test/java/OrderTest.java",
            "class OrderTest {}\n",
        )
        .with_file("/work/orders/.githooks/pre-commit", "#!/bin/sh\n")
        .with_file("/work/orders/.github/workflows/ci.yml", "on: push\n")
        .with_file("/work/orders/AGENTS.md", "# Orders\n\nRun ./mvnw test.\n")
        .with_file("/work/web/.git", "gitdir: /work/.gitdirs/web\n")
        .with_file("/work/.gitdirs/web/HEAD", "ref: refs/heads/main\n")
        .with_file("/work/.gitdirs/web/config", "[core]\n")
        .with_file("/work/web/pnpm-lock.yaml", "lockfileVersion: 9\n")
        .with_file(
            "/work/web/package.json",
            r#"{"scripts":{"build":"tsc","test":"vitest run","lint":"eslint ."},"devDependencies":{"vitest":"2","eslint":"9"}}"#,
        )
        .with_file("/work/web/src/app.ts", "export const app = 1;\n")
        .with_file("/work/pay/.git/HEAD", "ref: refs/heads/main\n")
        .with_file("/work/pay/go.mod", "module pay\n")
        .with_file("/work/pay/main.go", "package main\n")
        .with_file("/work/pay/Makefile", "BIN := pay\n.PHONY: test\ntest:\n\tgo test ./...\nrun: build\n")
}

fn mapped(input: &str) -> String {
    ServiceMap.run(&product().ctx(), &args(input)).unwrap()
}

#[test]
fn every_repository_says_its_branch_rules_build_and_what_it_lacks() {
    let out = mapped("{}");
    assert!(
        out.contains("  setup: branch feature/x, integrates into origin/develop | AGENTS.md 3 lines | build: Maven (wrapper) | format: Spotless | lint: none | tests: JUnit, 1 test file | mutation: PIT | hooks: .githooks, core.hooksPath .githooks | CI: GitHub Actions"),
        "{out}"
    );
    assert!(
        out.contains("  setup: branch main, no origin remote | no AGENTS.md | build: pnpm | format: none | lint: ESLint | tests: Vitest, 0 test files | mutation: none | hooks: none | CI: none"),
        "{out}"
    );
    assert!(
        out.contains("build: Go, make | format: gofmt (toolchain) | lint: go vet (toolchain) | tests: go test (toolchain), 0 test files"),
        "{out}"
    );
}

#[test]
fn one_repository_lists_the_commands_its_build_files_imply() {
    let orders = mapped(r#"{"repository":"orders"}"#);
    assert!(orders.contains("none was run"), "{orders}");
    assert!(
        orders.contains("- Maven (wrapper) at the root: build `./mvnw -q -DskipTests package` · test `./mvnw test` · verify `./mvnw verify` · format `./mvnw spotless:check` · mutation `./mvnw org.pitest:pitest-maven:mutationCoverage`"),
        "{orders}"
    );
    let web = mapped(r#"{"repository":"web"}"#);
    assert!(
        web.contains(
            "- pnpm at the root: build `pnpm build` · test `pnpm test` · lint `pnpm lint`"
        ),
        "{web}"
    );
    let pay = mapped(r#"{"repository":"pay"}"#);
    assert!(
        pay.contains("- make at the root: test `make test` · run `make run`"),
        "{pay}"
    );
    assert!(pay.contains("format `test -z \"$(gofmt -l .)\"`"), "{pay}");
}
