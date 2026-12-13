SDK_TOOLING ?= mise run sdk-tooling --
SWIFT_FLAGS := -Xswiftc -warnings-as-errors
.DEFAULT_GOAL := check

.PHONY: check check-source check-bindings check-distribution build build-release clean format lint test test-consumer test-installed-consumers native prepare-native native-verify check-header generate-header test-rust test-c test-distribution-tools

check: check-source check-bindings test test-consumer

check-source: test-rust

check-bindings: lint check-header

check-distribution: build-release test-distribution-tools test-installed-consumers

build build-release test: export SDK_TOOLING_LOCAL_FRAMEWORKS := 1
build build-release test test-consumer test-c test-installed-consumers: prepare-native

check-header: prepare-native
	$(SDK_TOOLING) c-headers check

build:
	swift build $(SWIFT_FLAGS)

build-release:
	swift build -c release $(SWIFT_FLAGS)

clean:
	$(SDK_TOOLING) clean .build target .native-build Artifacts fixtures/consumers/swift/.build

format:
	$(SDK_TOOLING) quality format

lint:
	$(SDK_TOOLING) quality check

test:
	swift test $(SWIFT_FLAGS)

test-consumer:
	$(SDK_TOOLING) swift-consumer

test-installed-consumers:
	$(SDK_TOOLING) rust-c-consumers

native: prepare-native

prepare-native:
	$(SDK_TOOLING) xcframework --ensure

native-verify:
	$(SDK_TOOLING) xcframework --verify

generate-header:
	$(SDK_TOOLING) c-headers generate

test-rust:
	cargo fmt --all -- --check
	cargo clippy --workspace --all-targets --locked --offline -- -D warnings
	cargo test --workspace --locked --offline

test-c:
	$(SDK_TOOLING) check-binding c

test-distribution-tools:
	$(SDK_TOOLING) python -m unittest discover -s distribution/tests -v
