# cmshandler

**Claude Multi-Session Handler** — switch between multiple Claude accounts instantly, without logging out.

---

## The Problem

Claude Code users with multiple accounts (personal, work, etc.) must log out and log back in every time they switch. `cmshandler` eliminates that friction by managing named profiles and swapping credentials in one command.

---

## Installation

**Requirements:** Rust toolchain, [Claude Code CLI](https://claude.ai/code)

```bash
git clone https://github.com/your-username/claude-multi-session-handler
cd claude-multi-session-handler
cargo install --path .
```

---

## Quick Start

```bash
# 1. Add your accounts (each opens Claude for login — close it after authenticating)
cmshandler add --alias personal
cmshandler add --alias work

# 2. Switch and launch
cmshandler --alias personal
cmshandler --alias work

# 3. Or pick interactively
cmshandler
```

---

## Commands

| Command                               | Description                                                |
| ------------------------------------- | ---------------------------------------------------------- |
| `cmshandler add --alias <name>`       | Authenticate a new account and save it as a profile        |
| `cmshandler --alias <name> [args...]` | Switch to a profile and launch Claude (args are forwarded) |
| `cmshandler`                          | Interactive profile picker, then launch Claude             |
| `cmshandler list`                     | List all profiles                                          |
| `cmshandler remove --alias <name>`    | Delete a profile                                           |

### Forwarding arguments to Claude

Any arguments after the alias are passed through to Claude directly:

```bash
cmshandler --alias work --resume
cmshandler --alias personal --print "summarize this file" README.md
```

---

## How It Works

Claude Code stores credentials in two places. On every switch, `cmshandler` swaps both atomically:

| Storage                                    | What's swapped                                             |
| ------------------------------------------ | ---------------------------------------------------------- |
| macOS Keychain (`Claude Code-credentials`) | OAuth access + refresh tokens                              |
| `~/.claude.json`                           | Account metadata (`oauthAccount`, `userID`, `anonymousId`) |
| `~/.claude/settings.json` _(optional)_     | Per-profile Claude settings, plugins, env vars             |

After swapping credentials, `cmshandler` replaces itself with the `claude` process via `exec` — there is no wrapper or overhead at runtime.

**Linux:** uses `~/.claude/.credentials.json` instead of the Keychain.

### Profile storage

Profiles are saved to `~/.cmshandler/`:

```
~/.cmshandler/
  config.json
  profiles/
    personal/
      credentials.json   # OAuth tokens
      account.json       # Account metadata
      settings.json      # Claude settings (if present)
    work/
      ...
```

---

## Adding a Profile

When you run `cmshandler add --alias <name>`, it:

1. Temporarily clears the active credentials
2. Opens Claude Code so you can log in as the new account
3. Captures and saves the new credentials once you exit Claude
4. Restores your original session automatically

Your existing session is never permanently lost during this flow.

---

## License

MIT

---

## Contributing

Issues and pull requests are welcome.
