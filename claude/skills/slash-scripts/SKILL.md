---
name: slash-scripts
description: Write scripts for Slash's Shell extension on the Mac and use the `slash` command (exec, run, toast, open, list). Use when someone wants a script that shows its output on a row in Slash, runs from Slash's launcher, asks for arguments, refreshes on a timer, or becomes a tool AI apps can call, or wants a terminal job, git hook or launchd task to show a toast or open a Slash panel.
---

# Slash scripts and the `slash` command

Slash for Mac keeps scripts as plain files. Its Shell extension lists them with their output, and typing a script's alias in Slash's launcher shows its output, while Return runs it. The `slash` command reaches the same scripts, and Slash itself, from any terminal.

## Where scripts live

A script is an executable file in the `Scripts` folder of Slash's data folder, or in any folder added in Shell. `slash list --path` prints every folder Shell reads. Save the file there and make it executable (`chmod +x`), and Slash picks it up.

## The header

Comments at the top describe the script. Any language with a shebang works.

```bash
#!/bin/zsh

# @slash.title Weather
# @slash.alias weather
# @slash.mode inline
# @slash.icon cloud.sun
# @slash.refresh 10m
# @slash.description Today's temperature

curl -s "wttr.in/?format=%t"
```

| Key | Values |
| --- | --- |
| `title` | The name Slash shows. Defaults to the file name. |
| `alias` | What's typed in the launcher and after `slash run`. Defaults to the file name. |
| `mode` | `compact` (the default) runs in the background and shows the last line in a toast. `inline` shows the first line of output on the script's row and keeps it fresh. `full` runs in Slash's Terminal. `silent` shows a toast only when it fails. |
| `icon` | An SF Symbol name, an emoji, or an image file next to the script. |
| `refresh` | For `inline` scripts: how often to run again while Slash shows it, like `30s`, `10m` or `1h`. Ten seconds at the least. |
| `description` | Shown when the pointer is over the script's row. |
| `package` | Groups scripts under a heading in Shell. |
| `argument1` to `argument3` | Fields Shell asks for before it runs, as JSON: `{ "type": "text", "placeholder": "City", "optional": true }`. `"type": "password"` hides what's typed. |
| `needsConfirmation` | `true` asks before each run. |
| `agent` | `true` makes it a tool AI apps can call through `slash mcp`, named `script_<alias>`, with `argument1` to `argument3`. |
| `currentDirectoryPath` | The folder it runs in. Defaults to the script's own folder. |

Raycast script commands work as they are: every `@raycast.` key is read too, including `fullOutput`, `refreshTime` and `packageName`. When both are present, `@slash.` wins.

## How a script runs

- With the person's shell environment, read once from an interactive login shell, so `brew`, `node` and anything else on their `PATH` in Terminal are found.
- Words typed after the alias, in the launcher or after `slash run`, arrive as `$1`, `$2` and `$3`, as do the argument fields.
- A background run stops after 60 seconds and an inline one after 30, so keep inline scripts fast and print the line to show first.
- An inline script's first line of output is what the row shows. Print one short line.

## Writing one well

- Pick the mode for what the person wants to see: a value always in view is `inline` with a `refresh`, a one-off action is `compact`, something interactive or long is `full`.
- Give every argument a `placeholder`, and mark the ones that can be left empty `optional`.
- Use `needsConfirmation` for anything that deletes, sends or spends.
- Mark a script `agent` only when an AI app should be able to run it. Scripts without it stay out of AI apps' tools. With `needsConfirmation`, the person says yes in Slash first.
- Exit with a non-zero code on failure, so `silent` and `compact` scripts can say it failed.

## The `slash` command

Slash installs it from Settings, Extensions, Shell, Install next to Command Line Tool, at `/usr/local/bin/slash`.

| Command | What it does |
| --- | --- |
| `slash exec "<command>"` | Runs the command in the login shell, prints its output, and shows the last line in a toast (or the exit code if it failed). Exits with the command's exit code. |
| `slash exec -s "<command>"` | The same, with no output and no toast. |
| `slash exec -c "<command>"` | Copies the output to the clipboard when it finishes. |
| `slash exec --no-toast "<command>"` | Prints the output, no toast. |
| `slash run <alias> [args...]` | Slash runs the saved script the way its mode says. Put `--` before arguments that start with a dash. |
| `slash run <alias> --here` | Runs the script in this terminal and prints its output. |
| `slash toast "<message>" --style positive` | Shows a toast. Styles are `positive`, `negative` and `info` (the default). |
| `slash open <extension>` | Opens a panel, like `slash open notes`. `slash open --help` lists them. |
| `slash list` | Lists the scripts. `--json` prints JSON, `--path` prints the folders Shell reads. |
| `slash mcp` | An MCP server over stdio, so AI apps can use Slash. Slash adds it to Claude Code, Claude Desktop, Cursor and Codex by itself. |

Some ways to use it:

```bash
# tell me when a long build is done
pnpm build && slash toast "Build done" --style positive || slash toast "Build failed" --style negative

# a git hook that runs the tests and says how it went
slash exec "pnpm test"

# run a saved script with an argument
slash run deploy staging
```

Everything except `exec` and `run --here` goes through Slash's `slash://` links, which also start Slash if it isn't running. A link only runs scripts the person saved, and a web page can't choose a script's arguments.

Docs: https://slash.tools/manual.
