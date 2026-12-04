.PHONY: setup data-starter process dev test lint format build docker-up

setup:
	cargo check --workspace
	pnpm install --frozen-lockfile

# Smallest published TWAP partition (about 112 MB compressed); no market tape included.
data-starter:
	cargo run -p execution-cli -- ingest --profile starter
	cargo run -p execution-cli -- normalize --dataset twap-fills
	cargo run -p execution-cli -- reconstruct

process:
	cargo run -p execution-cli -- reconstruct

dev:
	@echo "Run 'CARGO_HOME=/tmp/cargo-home cargo run -p execution-api' in one terminal and 'pnpm dev' in another."

test:
	cargo test --workspace
	pnpm test
	pnpm test:e2e

lint:
	cargo clippy --workspace --all-targets -- -D warnings
	pnpm lint

format:
	cargo fmt --all
	cargo fmt --all -- --check

build:
	cargo build --workspace --release
	pnpm build

docker-up:
	docker compose up --build
