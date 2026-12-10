.PHONY: run check hooks compile deliver

BINDIR ?= $(HOME)/.local/bin

run:
	cargo run --release -p cli --bin beta --features bundled

compile:
	cargo build --release -p cli --bin beta --features bundled
	mkdir -p "$(BINDIR)"
	cp target/release/beta "$(BINDIR)/.beta.new"
	mv -f "$(BINDIR)/.beta.new" "$(BINDIR)/beta"
	@echo "beta -> $(BINDIR)/beta"

check:
	cargo fmt --check
	cargo clippy --all-targets -- -D warnings
	cargo test

hooks:
	git config core.hooksPath .githooks

deliver:
	sh scripts/deliver.sh
