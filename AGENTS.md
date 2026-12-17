# SDK development

Keep shared values, validation, deterministic planning and state in Rust. Keep native resources and language scheduling in their adapters. Hosts own product policy, permission prompts, persistence and UI.

Use Git on main. Preserve published commits and pinned dependencies; keep unfinished edits in the working tree and publish coherent main units without PRs.

Use Git commit revisions for SDK development. Create version tags and releases
only when explicitly requested for distribution.

Prepare the ignored native framework with `mise run prepare-native` before consuming the C SDK. The SDK Tooling receipt binds production source, compiler inputs and runtime notices. Keep C ownership explicit and copy foreign views before invoking host callbacks. Test OS effects only in owned isolated fixtures and report actual runtime coverage separately from compilation.

Automatic macOS checks run Rust source tests and the C ABI fixture against the locally built framework. Changed native or permission-dependent behavior still requires separate owned runtime acceptance.

Use English documentation/comments. Keep public GitHub-hosted CI independent of private dependency credentials. Pin SDK Tooling and describe distribution checks in sdk-tooling.toml. Human QA/data and existing VM/security/sharing settings are protected. Read README.md and its linked native guide before changing a public contract.
