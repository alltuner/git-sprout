# git-sprout — common dev tasks. `just <target>` or `just` for the menu.

kit := "https://brand.alltuner.com/docs-kit/alltuner-docs-0.5.5.tgz"

default:
    @just --list

# Build the release binaries.
build:
    cargo build --release -p git-sprout

# Run the binary after a fresh build.
run *args: build
    ./target/release/git-sprout {{args}}

# Run all rust tests, parallel via nextest if available.
test:
    @cargo nextest run --workspace 2>/dev/null || cargo test --workspace

# Format + clippy, across the tool and the differential harness.
check:
    cargo fmt --all -- --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo fmt --manifest-path tests/differential/Cargo.toml --all -- --check
    cargo clippy --manifest-path tests/differential/Cargo.toml --all-targets -- -D warnings

# Run the differential suite (with no SPROUT_BIN it compares real git against real git).
differential *args:
    cargo test --release --manifest-path tests/differential/Cargo.toml -- --nocapture {{args}}

# Run the differential suite against the built binary.
differential-tool *args: build
    SPROUT_BIN="$PWD/target/release/git-sprout" \
        cargo test --release --manifest-path tests/differential/Cargo.toml -- --nocapture {{args}}

# Run the Linux kernel parity fixture (needs `just fixtures` first).
kernel *args:
    cargo test --release --manifest-path tests/differential/Cargo.toml --test kernel -- --ignored --nocapture {{args}}

# Fetch the fixture repositories the differential suite needs (kernel shallow clone).
fixtures:
    ./tests/fixtures/fetch.sh

# Run the benchmark harness; writes bench/results/bench.json.
bench *args:
    ./bench/run.sh {{args}}

# Clean build outputs.
clean:
    cargo clean

# Rewrite the site's figures from bench/results.json.
site-numbers:
    python3 bench/render-site-numbers.py

# Build the site into site/ with the All Tuner docs kit (the Workers Builds command).
site: site-numbers
    if [ "$(git rev-parse --is-shallow-repository)" = true ]; then git fetch --unshallow; fi
    bunx --package {{kit}} alltuner-docs build docs

# Serve the site with live reload.
serve:
    bunx --package {{kit}} alltuner-docs dev docs
