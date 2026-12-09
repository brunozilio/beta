.PHONY: run check

run:
	cargo run --release

check:
	cargo fmt --check
	cargo clippy --all-targets -- -D warnings
	cargo test
