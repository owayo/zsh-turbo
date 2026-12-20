# Development

[README](../README.md)

## Setup and checks

<!-- standard:dev:start -->
Requires [mise](https://mise.jdx.dev/). Tool versions are pinned in `mise.toml`.

```bash
make setup   # Install the toolchain (mise) and dependencies
make ci      # Run the same checks as CI (no changes)
```

| Command | Description |
|---|---|
| `make setup` | Install the toolchain (mise) and dependencies |
| `make build` | Build a debug binary |
| `make release` | Build a release binary |
| `make run` | Run the debug binary (arguments via ARGS="...") |
| `make test` | Run the tests |
| `make lint` | Run clippy with warnings as errors |
| `make fmt` | Format the code (rewrites files) |
| `make fmt-check` | Check the formatting (no changes) |
| `make check` | Run fmt-check and lint (no changes) |
| `make ci` | Run the same checks as CI (no changes) |
| `make install` | Install the release binary to INSTALL_PATH (default /usr/local/bin) |
| `make uninstall` | Remove the binary from INSTALL_PATH |
| `make clean` | Remove build artifacts |

Run `make` to list every target. Releases are published from GitHub Actions (**Actions → Release → Run workflow**).
<!-- standard:dev:end -->

## Distribution and licenses

`make dist` writes a native build archive to `target/dist/` containing the binary, `LICENSE`, `THIRD_PARTY_NOTICES.md`, and `licenses/`. Distribute these together. After changing dependencies, run `make licenses` and review the generated notices; `make licenses-check` checks that they match the current lockfile. These license tasks require Python 3.7 or newer and Cargo, and may download crates into Cargo's cache. The notices cover default-feature normal/build dependencies across all targets, excluding development-only and inactive optional dependencies.

## History search benchmark

Build each revision with `make release` and save its binary under a distinct name. Run the comparison with Python 3.7 or newer:

```bash
mise exec -- python3 scripts/bench_history.py /tmp/zsh-turbo-before target/release/zsh-turbo > /tmp/history-bench.json
```

The script creates synthetic zsh histories in a temporary directory and isolates config, cache, and state from your shell. It measures CLI startup, decoding, and ranking together. Each case runs three warmups and 15 measured iterations per binary, alternating binaries. JSON output includes every sample, median, standard deviation, input size, and output hash. Different outputs stop the comparison. Covering 1,000 and 100,000 entries, the cases include prefix, substring, fuzzy, unsuccessful searches, and Japanese text. The larger fixtures exercise an explicit `--history-file`; directory history is capped at 1,000 entries. Compare builds with the same toolchain and dependency lockfile.

`large-prefix` returns 20 candidates. `large-prefix-all` returns all 10,000 distinct candidates from the same 100,000 entries. Compare these cases to measure the cost of returning a long list.

## Benchmark reports (Japanese)

- [History search](benchmarks/history-2026-10-28.md)
- [Completion limits and the Git prompt](benchmarks/maintenance-2026-11-12.md)
- [Terraform marker search](benchmarks/terraform-markers-2026-12-01.md)
