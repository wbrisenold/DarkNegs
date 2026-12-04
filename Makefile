# Host-native command surface for Negs.
# Docker is intentionally absent: the target is Intel macOS with a warm tree.

.PHONY: help test lint format ci docs-gate agent-start agent-cycle agent-headless agent-stop agent-logs clean

help:  ## Show this help
	@awk 'BEGIN {FS = ":.*?## "} /^[a-zA-Z_-]+:.*?## / {printf "  \033[36m%-14s\033[0m %s\n", $$1, $$2}' $(MAKEFILE_LIST)

test:  ## Rust tests for the crates a change touches (override with CRATE=name)
	@if [ -n "$(CRATE)" ]; then \
		cargo test -p $(CRATE) --target x86_64-apple-darwin --target-dir target/macos-app; \
	else \
		cargo test --workspace --exclude spektrafilm-wasm --target x86_64-apple-darwin --target-dir target/macos-app; \
	fi

lint:  ## clippy with -D warnings on the workspace
	cargo clippy --workspace --exclude spektrafilm-wasm --target x86_64-apple-darwin --target-dir target/macos-app -- -D warnings

format:  ## cargo fmt --check
	cargo fmt --check

ci: format lint docs-gate test  ## Local merge gate

docs-gate:  ## Each changed crate needs its docs/codebase/<crate>.md updated
	@bash -c 'source scripts/docs-gate-env.sh; bash scripts/docs-gate.sh'

agent-start:  ## Launch the unattended loop
	@bash scripts/launch-agent.sh

agent-cycle:  ## One supervised cycle: writes the prompt, opens the Freebuff TUI
	@bash scripts/freebuff-tui-cycle.sh

agent-headless:  ## One unattended cycle through the PTY driver
	@bash -c 'source agent.config; source agents/freebuff.sh; run_agent_cycle'

agent-stop:  ## Stop the loop, the headless cycle and the walk-away host
	@pkill -f 'scripts/launch-agent.sh' 2>/dev/null || true
	@pkill -f freebuff_headless 2>/dev/null || true
	@if launchctl print "gui/$$(id -u)/com.negs.walk-away" >/dev/null 2>&1; then \
		launchctl bootout "gui/$$(id -u)/com.negs.walk-away" \
			&& echo "walk-away agent stopped."; \
	fi
	@rm -f .claude/unattended .claude/cycle-prompt.md
	@echo "Agent stopped."

agent-logs:  ## Tail today's log
	@tail -f logs/daily/$$(date +%Y-%m-%d).md 2>/dev/null || echo "No log yet."

clean:  ## Remove scratch, never build trees
	rm -rf plans/*.log plans/*.exit
