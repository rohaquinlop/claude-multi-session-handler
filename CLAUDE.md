# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Commands

```bash
cargo build                   # dev build
cargo build --release         # release build → target/release/cmshandler
cargo check                   # fast type-check without linking
cargo clippy                  # lints
cargo test                    # run all tests
cargo test <test_name>        # run a single test
cargo install --path .        # install cmshandler to $PATH
```

## Architecture

The binary is a thin CLI wrapper that swaps Claude Code credentials between saved profiles, then `exec`s into `claude`.

**Credential storage (what gets swapped on every profile switch):**

- macOS Keychain — service `"Claude Code-credentials"`, account `$USER` — holds the OAuth tokens JSON
- `~/.claude.json` — holds account metadata (`oauthAccount`, `userID`, `anonymousId`); all other keys in this file (projects, feature flags, etc.) must be preserved
- `~/.claude/settings.json` — optionally swapped if the profile has its own copy
- Linux fallback: `~/.claude/.credentials.json` instead of the Keychain

**Profile storage:** `~/.cmshandler/config.json` + `~/.cmshandler/profiles/<alias>/{credentials.json, account.json, settings.json}`

**Module responsibilities:**

| Module           | Role                                                                                                                     |
| ---------------- | ------------------------------------------------------------------------------------------------------------------------ |
| `main.rs`        | clap CLI, dispatch to `profile::cmd_*`                                                                                   |
| `config.rs`      | `Config` / `ProfileEntry` structs, load/save `~/.cmshandler/config.json`                                                 |
| `credentials.rs` | `Credentials` struct, platform-branched read/write/delete (macOS keychain via `security` CLI, Linux via file)            |
| `account.rs`     | `AccountMeta` struct, atomic patch of `~/.claude.json` via write-to-temp + `rename(2)`                                   |
| `claude.rs`      | `run_claude_and_wait` (for `add`), `exec_claude` (for `switch`/interactive — replaces process), `warn_if_claude_running` |
| `profile.rs`     | Orchestrates all four commands: `cmd_add`, `cmd_remove`, `cmd_list`, `cmd_switch`, `cmd_interactive`                     |

**`add` flow:** clear active credentials → `run_claude_and_wait` (user authenticates) → capture new credentials → save to profile → restore original credentials.

**`switch` flow:** save current refreshed tokens back to active profile → load target profile → `write_active` + `write_to_claude_json` → optionally swap `settings.json` → `exec_claude` (process is replaced, never returns).

**Atomic writes:** all JSON files are written to a `.tmp` sibling then `fs::rename`d. This includes `~/.claude.json`, `~/.cmshandler/config.json`, and all profile files. The temp file must be on the same filesystem as the destination (guaranteed since both are under `~`).

**Platform branching** in `credentials.rs` uses `#[cfg(target_os = "macos")]` / `#[cfg(not(target_os = "macos"))]` — do not add runtime OS detection.
