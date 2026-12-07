# Slash for Claude

Slash is a Mac app for notes, tasks, boards, reminders, timers, a browser, a terminal, screenshots, windows and more. This plugin lets Claude look at what's in Slash and do things through it, in Claude Desktop, Cowork and Claude Code.

It needs Slash for Mac, from [slash.tools/download](https://slash.tools/download), running, with Let AI Apps Use Slash on in Settings, AI. Every request shows in Slash's Ask under Claude's name. Anything that changes or removes what's already there waits for your yes in Slash, and the first look at your things in each extension asks first.

What's inside:

- `slash.mcpb`, the extension that connects Claude to the `slash` command inside Slash.app. It has no tools of its own, so the tools always match the Slash you have.
- `skills/slash`, which tells Claude how to use those tools: look things up first, name items by id, and wait for your yes.
- `skills/slash-scripts`, which tells Claude how to write scripts for Slash's Shell extension and use the `slash` command.

Install it in Claude Desktop from Customize, Plugins, or in Claude Code:

```bash
claude plugin install slash --marketplace astrit/slash.tools
```
