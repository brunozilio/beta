.PHONY: run check hooks compile linux linux-x86_64 linux-aarch64 deliver

BINDIR ?= $(HOME)/.local/bin
NAME := $(shell sed -n 's/^name = "\(.*\)"$$/\1/p' brand.toml)
TARGET_DIR = $(if $(CARGO_TARGET_DIR),$(CARGO_TARGET_DIR),target)

run:
	cargo run --release -p cli --bin program --features bundled

compile:
	cargo build --release -p cli --bin program --features bundled
	mkdir -p "$(BINDIR)"
	cp target/release/program "$(BINDIR)/.$(NAME).new"
	mv -f "$(BINDIR)/.$(NAME).new" "$(BINDIR)/$(NAME)"
	@echo "$(NAME) -> $(BINDIR)/$(NAME)"

linux: linux-x86_64 linux-aarch64

linux-x86_64 linux-aarch64: linux-%:
	cargo build --release --target $*-unknown-linux-musl --config 'target.$*-unknown-linux-musl.linker="rust-lld"' -p cli --bin program --features bundled
	mkdir -p dist/linux
	cp "$(TARGET_DIR)/$*-unknown-linux-musl/release/program" "dist/linux/.$(NAME)-$*.new"
	mv -f "dist/linux/.$(NAME)-$*.new" "dist/linux/$(NAME)-$*"
	@echo "$(NAME) -> dist/linux/$(NAME)-$*"

check:
	cargo fmt --check
	cargo clippy --all-targets -- -D warnings
	cargo test

hooks:
	git config core.hooksPath .githooks

deliver:
	sh scripts/deliver.sh
