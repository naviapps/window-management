SDK_TOOLING ?= mise run sdk-tooling --
SWIFT_FLAGS := -Xswiftc -warnings-as-errors
MANAGED_TEST_DIR := bindings/dotnet/tests/NaviApps.WindowManagement.Tests
MANAGED_BUILD_DIRS := fixtures/acceptance/windows/host \
  bindings/dotnet/src/NaviApps.WindowManagement $(MANAGED_TEST_DIR)

.DEFAULT_GOAL := check

.PHONY: check check-source test-managed check-distribution build build-release clean format lint test test-consumer test-installed-consumers native native-verify check-header generate-header test-rust test-dotnet test-c test-distribution-tools

check: check-source test test-consumer

check-source: lint check-header test-rust test-managed

check-distribution: native-verify build-release test-distribution-tools test-installed-consumers test-dotnet

# Native verification checks and prepares the declarations used by both clients.
ifneq ($(filter check-distribution native-verify,$(MAKECMDGOALS)),)
check-header: native-verify
test-c: | native-verify
else
check-header:
	$(SDK_TOOLING) c-headers check
endif

build:
	swift build $(SWIFT_FLAGS)

build-release:
	swift build -c release $(SWIFT_FLAGS)

clean:
	$(SDK_TOOLING) clean .build target .native-build fixtures/consumers/swift/.build \
	  $(foreach dir,$(MANAGED_BUILD_DIRS),$(dir)/bin $(dir)/obj)

format:
	$(SDK_TOOLING) quality format --dotnet

lint:
	$(SDK_TOOLING) quality check --dotnet

test:
	swift test $(SWIFT_FLAGS)

test-consumer:
	$(SDK_TOOLING) swift-consumer

# Keep header preparation ordered when other checks share this invocation.
test-installed-consumers: | $(if $(filter-out test-installed-consumers,$(MAKECMDGOALS)),check-header)
	$(SDK_TOOLING) rust-c-consumers

native:
	$(SDK_TOOLING) xcframework

native-verify:
	$(SDK_TOOLING) xcframework --verify

generate-header:
	$(SDK_TOOLING) c-headers generate

test-rust:
	cargo clippy --workspace --all-targets --locked --offline -- -D warnings
	cargo test --workspace --locked --offline

test-dotnet:
	$(SDK_TOOLING) check-binding dotnet

test-c:
	$(SDK_TOOLING) check-binding c

test-distribution-tools:
	$(SDK_TOOLING) python -m unittest discover -s distribution/tests -v

ifneq ($(filter check-distribution test-dotnet,$(MAKECMDGOALS)),)
# The binding fixture builds and runs the same managed test project.
test-managed: test-dotnet
else
# A persistent .NET server can keep Make's jobserver pipe open after the build.
test-managed:
	"$${DOTNET_BIN:-dotnet}" build --disable-build-servers --configuration Release $(MANAGED_TEST_DIR)/NaviApps.WindowManagement.Tests.csproj
endif
