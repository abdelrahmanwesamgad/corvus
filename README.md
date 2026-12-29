<p align="center"><img src="docs/icon.png" width="150" alt="The Corvus logo: a raven in front of the moon with a glowing stone in its beak"></p>
<h1 align="center">Corvus</h1>
<p align="center"><b>One memory for all your AI agents.</b><br>
Tell Claude something once. Codex and Antigravity can look it up.<br>
The notes are plain files on your Mac. You read and edit them in a small app.</p>

<p align="center"><picture>
<source media="(prefers-color-scheme: dark)" srcset="docs/window-dark.png">
<img src="docs/window-light.png" width="820" alt="The Corvus window: a list of notes with a search field on the left, the open note on the right">
</picture></p>

## How you use it

> **You, in Claude Code:** Save to Corvus how we deploy the shop.
>
> **You, in Codex, a week later:** Deploy the shop. How we do it is in Corvus.

Claude writes the note and Codex finds it. You can correct the same note in the app, and the next agent reads your version.

## What it does

- **One place for every agent.** Each one can search, read, save and delete notes.
- **Plain Markdown files** in `~/.corvus/notes`. Open them with anything, back them up like any folder.
- **Old versions stay.** Every change and every delete keeps the text before it in `~/.corvus/history`.
- **Reads what you already have.** Other folders, such as Claude's own memory or the `HANDOFF.md` of every project, can be searched too. Corvus never writes there.
- **You decide who sees what.** An agent connected with `--public` sees only the notes you ticked as public. No agent can make a private note public, and every agent is told which notes are.
- **Refuses passwords and keys** that it recognises. This is a safety net, not a guarantee.
- **No server, no account, no network.** Each agent starts Corvus itself. What an agent reads goes to that agent's company, like everything else you show it.

## Install

**The ready-made app:** download [Corvus.zip](https://github.com/abdelrahmanwesamgad/corvus/releases/latest/download/Corvus.zip), unzip it and move Corvus.app into Applications. Open it. The first time macOS says that it cannot check the app: go to System Settings, Privacy & Security, and click "Open Anyway". The app must be opened once before an agent can start it.

**Or build it yourself.** You need a Mac, [Rust](https://rustup.rs) 1.92 or later, and Apple's command line tools (`xcode-select --install`).

```bash
git clone https://github.com/abdelrahmanwesamgad/corvus.git
cd corvus
./build.sh
```

This tests and builds the app, then puts it into Applications and the command `corvus` into `~/.local/bin`.

## Connect your agents

Claude Code:
```bash
claude mcp add -s user corvus -- /Applications/Corvus.app/Contents/MacOS/corvus mcp claude
```
Codex:
```bash
codex mcp add corvus -- /Applications/Corvus.app/Contents/MacOS/corvus mcp codex
```
Antigravity, here with public notes only:
```bash
agy mcp add corvus /Applications/Corvus.app/Contents/MacOS/corvus mcp antigravity --public
```
Any other agent that speaks MCP:
```json
{"mcpServers": {"corvus": {"command": "/Applications/Corvus.app/Contents/MacOS/corvus", "args": ["mcp", "my-agent"]}}}
```
The word after `mcp` is the name on the notes this agent writes. Restart an agent that was already running.

## Search other folders too

One line for each in `~/.corvus/sources.txt`, with the full path:
```
claude=/Users/me/.claude/projects/my-project/memory
handoff=/Users/me/projects/*/HANDOFF.md
```
The second form takes that one file from every folder in `projects`.

## In the terminal

`./build.sh` puts the command `corvus` into `~/.local/bin`. If you took the ready-made app, make that link yourself:

```bash
mkdir -p ~/.local/bin && ln -sf /Applications/Corvus.app/Contents/MacOS/corvus ~/.local/bin/corvus
```

`~/.local/bin` must be in your `PATH`. On a new Mac it is not: add `export PATH="$HOME/.local/bin:$PATH"` to `~/.zshrc`.

```bash
corvus search deploy shop
corvus read how-the-shop-is-deployed
corvus save "How the shop is deployed" shop < notes.md
```

## Licence

Use it, change it and share it for free. Selling it is not allowed: MIT with the [Commons Clause](LICENSE).

## Author

Abdelrahman Wesam Gad, also known as Abdelrahman Gad or Abdelrahman Wesam, builds robots and software and does security research. He is the founder of Leonis. More: [abdelrahmangad.com/about](https://abdelrahmangad.com/about). AI agents, mainly Claude Code, write most of the code.
