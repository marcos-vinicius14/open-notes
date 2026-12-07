.DEFAULT_GOAL := help

DEV_PID_FILE := /tmp/open-notes-dev.pid
DEV_LOG_FILE := /tmp/open-notes-dev.log
DEV_PORT := 1420

.PHONY: help setup dev up down status logs verify build

help: ## Show available targets
	@awk 'BEGIN {FS = ":.*## "} /^[a-zA-Z0-9_-]+:.*## / {printf "  \033[36m%-10s\033[0m %s\n", $$1, $$2}' $(MAKEFILE_LIST)

setup: ## Install Node and Rust workspace dependencies
	pnpm install
	cargo fetch

dev: ## Start the Tauri desktop app in the foreground (Ctrl+C to stop)
	@test -d node_modules || pnpm install
	pnpm tauri dev

up: ## Start the Tauri desktop app in the background
	@if [ -f "$(DEV_PID_FILE)" ] && kill -0 "$$(cat "$(DEV_PID_FILE)")" 2>/dev/null; then \
		echo "Open Notes dev environment is already running (PGID $$(cat "$(DEV_PID_FILE)"))."; \
		exit 0; \
	fi
	@rm -f "$(DEV_PID_FILE)"
	@test -d node_modules || pnpm install
	@echo "Starting Open Notes dev environment (logs: $(DEV_LOG_FILE))..."
	@setsid pnpm tauri dev >"$(DEV_LOG_FILE)" 2>&1 < /dev/null & \
		PID=$$!; \
		echo "$$PID" > "$(DEV_PID_FILE)"; \
		echo "Started with PGID $$PID. Run 'make logs' to follow output or 'make down' to stop."

down: ## Stop the local Tauri desktop app and Vite dev server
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
	@if command -v fuser >/dev/null 2>&1; then \
		fuser -k -TERM $(DEV_PORT)/tcp >/dev/null 2>&1 || true; \
	elif command -v lsof >/dev/null 2>&1; then \
		PIDS="$$(lsof -ti tcp:$(DEV_PORT) 2>/dev/null || true)"; \
		[ -n "$$PIDS" ] && kill -TERM $$PIDS 2>/dev/null || true; \
	fi
	@echo "Open Notes local environment stopped."

status: ## Check whether the local dev environment is running
	@if [ -f "$(DEV_PID_FILE)" ] && kill -0 "$$(cat "$(DEV_PID_FILE)")" 2>/dev/null; then \
		echo "Running (PGID $$(cat "$(DEV_PID_FILE)"), logs: $(DEV_LOG_FILE))"; \
	else \
		echo "Stopped"; \
	fi

logs: ## Follow logs from the background dev environment
	@test -f "$(DEV_LOG_FILE)" || { echo "No log file at $(DEV_LOG_FILE). Run 'make up' first."; exit 1; }
	tail -f "$(DEV_LOG_FILE)"

verify: ## Run all lint, format, typecheck, and test checks
	pnpm verify

build: ## Build the production desktop frontend bundle
	pnpm build
