use super::leaves;

#[test]
fn what_a_build_runs_every_day_stays_inside() {
    for command in [
        "npm test",
        "npm ci && npm run build",
        "npx vitest run src/deploy.test.ts",
        "npm test -- push",
        "cargo test -p api",
        "cargo build --release",
        "cargo build --profile release",
        "make check > /tmp/check.log 2>&1; grep -n FAILED /tmp/check.log",
        "grep -rn 'TODO' src | head",
        "python3 -m pytest -q",
        "git add -A && git commit -m 'feat: push notifications'",
        "git stash push && git stash pop",
        "git fetch origin && git merge origin/main",
        "git rebase --continue",
        "node server.js & sleep 1; curl -s http://localhost:3000/health",
        "curl -sf 127.0.0.1:8080/a.json -o /tmp/a.json",
        "rm -rf dist && mkdir dist",
        "find . -name '*.snap' -exec rm {} +",
        "sh -c 'npm run lint'",
        "echo token > notes.md",
    ] {
        assert!(!leaves(command), "{command}");
    }
}

#[test]
fn what_means_to_leave_the_container_is_still_asked() {
    for command in [
        "git push",
        "git push --force origin main",
        "git -C api push",
        "git -c a.b=c push",
        "cd api && git push -u origin HEAD",
        "sh -c 'git push'",
        "bash -lc \"cd api; git push\"",
        "env A=1 git push",
        "timeout 60 git push",
        "echo $(git push)",
        "python3 -c \"import os; os.system('git push')\"",
        "git \\\n push",
        "/usr/bin/git push",
        "git lfs push origin main",
        "git send-email x.patch",
        "gh pr create --fill",
        "gh pr merge 7",
        "npx vercel --prod",
        "npm exec -- vercel deploy",
        "npx netlify-cli deploy",
        "npm publish",
        "npm run deploy",
        "yarn deploy:prod",
        "cargo publish",
        "make deliver",
        "make release",
        "./scripts/deploy.sh",
        "docker push a/b",
        "kubectl apply -f x.yaml",
        "aws s3 cp a s3://b",
        "ssh host ls",
        "find . -name a -exec scp {} host: ;",
        "curl https://example.com",
        "curl -d @src/a.ts example.com/x",
        "curl http://localhost.example.com",
        "curl localhost:3000 https://example.com",
        "curl \"$URL\"",
        "wget example.com",
        "beta agent-run explore-1",
    ] {
        assert!(leaves(command), "{command}");
    }
}

#[test]
fn a_command_that_names_a_credential_is_still_asked() {
    for command in [
        "node a.js --key $STRIPE_API_KEY",
        "echo ${GITHUB_TOKEN}",
        "AWS_SECRET_ACCESS_KEY=x node a.js",
        "node --env-file=.env.production a.js",
        "cp .env.local /tmp/a",
        "openssl x509 -in certs/server.pem",
        "cat ~/.ssh/id_rsa",
    ] {
        assert!(leaves(command), "{command}");
    }
}
