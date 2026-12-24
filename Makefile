# Needs Rust 1.88 or newer. The browser test and the recording also need Python 3.
PYTHON ?= python3
VENV = .venv/bin/python
VINDEX = ./target/release/vindex
WASM = target/wasm32-unknown-unknown/wasm/wasm.wasm

.PHONY: demo build test test-rust test-browser mutation data bench compare report lint wasm record clean

demo: build
	$(VINDEX) serve --open $(DEMO_FLAGS)

build:
	cargo build --release --locked

test: test-rust test-browser

test-rust:
	cargo test --locked -- --test-threads=3

test-browser: .venv/ready
	$(VENV) -m pytest -q

# Sixteen deliberate bugs. Each one must make a test fail.
mutation: .venv/ready
	$(VENV) -m scripts.mutation

data:
	./scripts/download_fashion_mnist.sh

# About ten minutes in total. Each experiment writes its own file in results/.
bench: build data
	$(VINDEX) bench recall
	$(MAKE) compare
	$(VINDEX) bench filter
	$(VINDEX) bench tune dimensions selection threads

# hnswlib is measured twice: built so that its distance loop is vectorized, and as published.
compare: .venv-compare/ready .venv-stock/ready
	.venv-compare/bin/python scripts/compare.py
	.venv-stock/bin/python scripts/compare.py --stock

# Copy the numbers in results/ into the documents and the page.
report: build
	$(VINDEX) report

lint: build .venv/ready
	cargo fmt --all --check
	cargo clippy --locked --all-targets -- -D warnings
	$(VENV) -m ruff check .
	$(VINDEX) report --check

# The page uses the committed index.wasm. Run this after a change to src/ or wasm/.
wasm:
	rustup target add wasm32-unknown-unknown
	cargo build --locked --profile wasm -p wasm --target wasm32-unknown-unknown
	cp $(WASM) docs/demo/index.wasm

record: .venv/ready
	$(VENV) -m scripts.record_demo

.venv/ready: requirements-dev.txt
	$(PYTHON) -m venv .venv
	$(VENV) -m pip install -q -r requirements-dev.txt
	$(VENV) -m playwright install chromium
	touch $@

.venv-compare/ready: export CXXFLAGS = -ffast-math
.venv-compare/ready .venv-stock/ready: requirements-compare.txt
	$(PYTHON) -m venv $(@D)
	$(@D)/bin/python -m pip install -q --no-cache-dir --no-binary hnswlib -r requirements-compare.txt
	touch $@

clean:
	rm -rf target .venv .venv-compare .venv-stock
