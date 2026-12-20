.DEFAULT_GOAL := help

DEV_PID_FILE := /tmp/open-notes-dev.pid
DEV_LOG_FILE := /tmp/open-notes-dev.log

.PHONY: help setup dev up down status logs format verify test-e2e build

help: ## Show available targets
	@awk 'BEGIN {FS = ":.*## "} /^[a-zA-Z0-9_-]+:.*## / {printf "  \033[36m%-10s\033[0m %s\n", $$1, $$2}' $(MAKEFILE_LIST)

setup: ## Configure Git hooks and fetch Rust workspace dependencies
	git config core.hooksPath .githooks
	cargo fetch

dev: ## Start the Open Notes Rune desktop app in the foreground (Ctrl+C to stop)
	cargo run -p open-notes-desktop

up: ## Start the Open Notes Rune desktop app in the background
	@if [ -f "$(DEV_PID_FILE)" ] && kill -0 "$$(cat "$(DEV_PID_FILE)")" 2>/dev/null; then \
		echo "Open Notes dev environment is already running (PGID $$(cat "$(DEV_PID_FILE)"))."; \
		exit 0; \
	fi
	@rm -f "$(DEV_PID_FILE)"
	@echo "Starting Open Notes dev environment (logs: $(DEV_LOG_FILE))..."
	@setsid cargo run -p open-notes-desktop >"$(DEV_LOG_FILE)" 2>&1 < /dev/null & \
		PID=$$!; \
		echo "$$PID" > "$(DEV_PID_FILE)"; \
		echo "Started with PGID $$PID. Run 'make logs' to follow output or 'make down' to stop."

down: ## Stop the background Open Notes desktop app
	@if [ -f "$(DEV_PID_FILE)" ]; then \
		PGID="$$(cat "$(DEV_PID_FILE)")"; \
		if kill -0 "$$PGID" 2>/dev/null; then \
			echo "Stopping Open Notes dev process group (PGID $$PGID)..."; \
			kill -TERM -- "-$$PGID" 2>/dev/null || kill -TERM "$$PGID" 2>/dev/null || true; \
			for _ in 1 2 3 4 5; do \
				kill -0 "$$PGID" 2>/dev/null || break; \
				sleep 1; \
			done; \
			if kill -0 "$$PGID" 2>/dev/null; then \
				kill -KILL -- "-$$PGID" 2>/dev/null || kill -KILL "$$PGID" 2>/dev/null || true; \
			fi; \
		fi; \
		rm -f "$(DEV_PID_FILE)"; \
	fi
	@echo "Open Notes local environment stopped."

status: ## Check whether the background dev app is running
	@if [ -f "$(DEV_PID_FILE)" ] && kill -0 "$$(cat "$(DEV_PID_FILE)")" 2>/dev/null; then \
		echo "Running (PGID $$(cat "$(DEV_PID_FILE)"), logs: $(DEV_LOG_FILE))"; \
	else \
		echo "Stopped"; \
	fi

logs: ## Follow logs from the background dev app
	@test -f "$(DEV_LOG_FILE)" || { echo "No log file at $(DEV_LOG_FILE). Run 'make up' first."; exit 1; }
	tail -f "$(DEV_LOG_FILE)"

format: ## Format all Rust crates with rustfmt
	cargo fmt --all

verify: ## Run fmt, clippy (with and without tooling), and unit/integration tests
	cargo fmt --all -- --check
	cargo clippy --workspace --all-targets -- -D warnings
	cargo clippy -p open-notes-desktop --features tooling --all-targets -- -D warnings
	cargo test --workspace

test-e2e: ## Run native Rune headless E2E suites under software llvmpipe
	LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe cargo test -p open-notes-desktop --features tooling --tests

build: ## Build the optimized production desktop binary (without tooling)
	cargo build --release -p open-notes-desktop
