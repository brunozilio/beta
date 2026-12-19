.PHONY: check checks compile deliver

BINDIR ?= $(HOME)/.local/bin
NAME := $(shell sed -n 's/^name = "\(.*\)"$$/\1/p' brand.toml)
VARIABLE := $(shell echo "$(NAME)" | tr a-z- A-Z_)
TARGET_DIR = $(if $(CARGO_TARGET_DIR),$(CARGO_TARGET_DIR),target)
PLUGINS ?= $(HOME)/.$(NAME)/plugins
CHOSEN ?= $(notdir $(wildcard cli/plugins/*))
BUN := $(shell command -v bun 2>/dev/null)
NPM := $(shell command -v npm 2>/dev/null)
BOARD := cli/native/development-workflow/web
SDK := sdk/typescript
PACKAGES := { [ node_modules/.package-lock.json -nt package-lock.json ] || npm ci; }

define INSTALL_PLUGIN
mkdir -p "$(PLUGINS)/$$plugin" && \
cp "cli/plugins/$$plugin/plugin.toml" "$(PLUGINS)/$$plugin/plugin.toml" && \
cp "$(TARGET_DIR)/release/$$plugin" "$(PLUGINS)/$$plugin/.$$plugin.new" && \
mv -f "$(PLUGINS)/$$plugin/.$$plugin.new" "$(PLUGINS)/$$plugin/$$plugin" && \
rm -f "$(PLUGINS)/$$plugin/source" && \
echo "$$plugin -> $(PLUGINS)/$$plugin (restart $(NAME) to use it)"
endef

check checks:
	cargo fmt --check
	cargo clippy --all-targets -- -D warnings
	cargo test
	$(if $(BUN),cd $(BOARD) && bun test,@echo "bun is not installed; the board's tests were skipped")
	$(if $(BUN),cd cli/crates/web/page && bun test,@echo "bun is not installed; the web page's tests were skipped")
	$(if $(NPM),cargo build -p stdio --bin engine,@echo "npm is not installed; the SDK's checks were skipped")
	$(if $(NPM),cd $(SDK) && $(PACKAGES) && npm run lint && $(VARIABLE)_BINARY="$(abspath $(TARGET_DIR))/debug/engine" npm test)

compile:
	cargo build --release -p stdio --bin engine
	cargo build --release -p cli --bin program --features bundled
	$(if $(strip $(CHOSEN)),cargo build --release $(addprefix -p ,$(CHOSEN)))
	mkdir -p "$(BINDIR)"
	cp "$(TARGET_DIR)/release/engine" "$(BINDIR)/.$(NAME)-engine.new"
	mv -f "$(BINDIR)/.$(NAME)-engine.new" "$(BINDIR)/$(NAME)-engine"
	@echo "$(NAME)-engine -> $(BINDIR)/$(NAME)-engine"
	cp "$(TARGET_DIR)/release/program" "$(BINDIR)/.$(NAME).new"
	mv -f "$(BINDIR)/.$(NAME).new" "$(BINDIR)/$(NAME)"
	@echo "$(NAME) -> $(BINDIR)/$(NAME)"
	set -e; for plugin in $(CHOSEN); do $(INSTALL_PLUGIN); done
	$(if $(BUN),bun build --compile $(BOARD)/server/main.ts --outfile "$(BINDIR)/.$(NAME)-board.new",@echo "bun is not installed; the board was not built")
	$(if $(BUN),mv -f "$(BINDIR)/.$(NAME)-board.new" "$(BINDIR)/$(NAME)-board")
	$(if $(NPM),cd $(SDK) && $(PACKAGES) && npm run build && cd dist/link && npm link,@echo "npm is not installed; the SDK was not built")
	$(if $(NPM),@echo "@$(NAME)/sdk -> $(abspath $(SDK)); in a channel run npm link @$(NAME)/sdk")

plugin-%:
	cargo build --release -p $*
	plugin="$*"; $(INSTALL_PLUGIN)

deliver:
	sh scripts/deliver.sh
