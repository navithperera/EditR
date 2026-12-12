# Everyday tasks. Run `make` to list them.
SHELL := /bin/bash
export PATH := /opt/homebrew/bin:$(HOME)/.cargo/bin:$(PATH)
export CARGO_HOME ?= $(CURDIR)/rust/.cargo-cache
export DEVELOPER_DIR ?= /Applications/Xcode.app/Contents/Developer
CARGO := cd rust && cargo
ENGINE := rust/target/aarch64-apple-darwin/release/editr-engine
ANDROID_SDK ?= $(HOME)/Library/Android/sdk
ANDROID_JAVA ?= $(shell /usr/libexec/java_home -F -v 17+ 2>/dev/null || echo /opt/homebrew/opt/openjdk@21)

.DEFAULT_GOAL := help
.PHONY: help fetch test lint fmt engine smoke app verify eval install open clean android android-install

help: ## List tasks
	@grep -E '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | awk -F ':.*## ' '{printf "  make %-8s %s\n", $$1, $$2}'

fetch: ## Download Rust dependencies (first run, needs network)
	$(CARGO) fetch --locked

test: ## Rust unit and integration tests, plus the SQL resource tests
	$(CARGO) test --workspace --locked
	/usr/bin/python3 rust/crates/editr-core/tests/sql_resources.py

lint: ## rustfmt check and clippy with warnings as errors
	$(CARGO) fmt --all -- --check
	$(CARGO) clippy --workspace --all-targets --locked -- -D warnings

fmt: ## Format Rust code
	$(CARGO) fmt --all

engine: ## Build the Apple Silicon helper exactly as Xcode does
	scripts/build-rust.sh

smoke: engine ## MCP and Memory Atlas smoke tests against the built helper
	/usr/bin/python3 scripts/mcp-smoke.py $(ENGINE)
	/usr/bin/python3 scripts/atlas-smoke.py $(ENGINE)

app: ## Build the Release app into build/Xcode
	scripts/build-macos.sh

verify: ## Everything: tests, smoke tests, Release build, helper identity, signature
	scripts/verify-all.sh

eval: ## Score the Apple Intelligence organizer on fixture exports (needs Apple Intelligence)
	scripts/organizer-eval.sh $(RUNS)

install: ## Install the verified Release build to /Applications
	scripts/install.sh

open: ## Open the installed app
	open /Applications/EditR.app

android: ## Android unit tests and debug APK (needs JDK 17+ and the Android SDK)
	test -f android/local.properties || echo "sdk.dir=$(ANDROID_SDK)" > android/local.properties
	cd android && JAVA_HOME="$(ANDROID_JAVA)" ./gradlew $(GRADLE_FLAGS) --console=plain :app:testDebugUnitTest :app:assembleDebug

android-install: android ## Install the debug APK on a phone connected by USB, with USB debugging on
	"$(ANDROID_SDK)/platform-tools/adb" install -r android/app/build/outputs/apk/debug/app-debug.apk

clean: ## Remove build outputs (keeps the Cargo download cache and app backups)
	rm -rf build/Xcode build/Helpers rust/target
