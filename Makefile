.PHONY: run check hooks compile

BINDIR ?= $(HOME)/.local/bin

run:
	cargo run --release --bin beta

compile:
	cargo build --release --bin beta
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
