.DEFAULT_GOAL := help
.PHONY: help build run test lint check sfx

help: ## Show this help
	@grep -E '^[a-zA-Z_-]+:.*?## .*$$' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  %-10s %s\n", $$1, $$2}'

build: ## Build a release binary
	cargo build --release

run: ## Run the game
	cargo run --release

test: ## Run the test suite
	cargo test --workspace

lint: ## Check formatting and run clippy
	cargo fmt --all --check
	cargo clippy --workspace --all-targets -- -D warnings

check: lint test ## Run all quality gates

sfx: ## Write every sound effect to target/sfx as WAV
	cargo run --release -- --dump-sfx target/sfx
