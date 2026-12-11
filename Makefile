.PHONY: run check hooks compile deliver

BINDIR ?= $(HOME)/.local/bin
NAME := $(shell sed -n 's/^name = "\(.*\)"$$/\1/p' brand.toml)

run:
	cargo run --release -p cli --bin program --features bundled

compile:
	cargo build --release -p cli --bin program --features bundled
	mkdir -p "$(BINDIR)"
	cp target/release/program "$(BINDIR)/.$(NAME).new"
	mv -f "$(BINDIR)/.$(NAME).new" "$(BINDIR)/$(NAME)"
	@echo "$(NAME) -> $(BINDIR)/$(NAME)"

check:
	cargo fmt --check
	cargo clippy --all-targets -- -D warnings
	cargo test

hooks:
	git config core.hooksPath .githooks

deliver:
	sh scripts/deliver.sh
