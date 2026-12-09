.PHONY: run check hooks

run:
	cargo run --release

check:
	cargo fmt --check
	cargo clippy --all-targets -- -D warnings
	cargo test

hooks:
	git config core.hooksPath .githooks
