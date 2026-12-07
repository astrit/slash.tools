---
name: slash
description: Use Slash, the person's Mac app, through its look_up, ask, list_actions, run_steps and undo tools. Use whenever the person mentions Slash or asks about their tasks, reminders, notes, boards, calendar, timer, clips, bookmarks, open tabs or screenshots on their Mac, or wants something done there.
---

# Slash

Slash is the Mac app this person uses for notes, tasks, boards, reminders, timers, a browser, a terminal, screenshots, windows and more. Its tools reach the copy of Slash running on their Mac. Every request shows in Slash's Ask under Claude's name.

## Pick the tool

- To see what's there, call `look_up` with a lookup id, such as `tasks.list`, `reminders.list` (range `today`, `week`, `overdue` or `all`), `notes.read` (note: its title), `board.read` (board: its name) or `calendar.events`. `slash.find` searches everything Slash holds for some words.
- For one plain request in the person's words ("start a 10 minute timer"), call `ask`.
- For exact steps, call `list_actions` once to learn the action ids and their slots, then `run_steps` with up to 4 steps. Write slots as words: "10 minutes", "tomorrow at 9", a note's title.
- To take a run back, pass its undo token to `undo`.

## Name things by id

Lookups and runs return ids. Use the id in later steps rather than a title, so the step reaches the item you looked at. A board task can also be named by its reference, such as "SLASH-12".

## Wait for the person's yes

Anything that changes or removes what's already there, adds to their calendar, captures the screen, the camera or sound, sends something off the Mac, or runs a script with arguments waits for the person to say yes in Slash. So does the first look at their things in each extension. The call waits for that answer. If they cancel or don't answer within a minute, nothing runs and the reply says so. Tell the person that plainly and don't retry on your own.

## Stay out of the way

Pass `quiet: true` to `ask`, `run_steps` or `undo` when the work is background (moving a dozen tasks, tidying a board). It still lands in Ask's conversation, and anything that needs a yes still asks.

## When Slash isn't there

If the only tool is `install_slash`, Slash isn't installed on this Mac. Call it and pass on the steps. If a call says Slash can't be reached, Slash isn't running or Let AI Apps Use Slash is off in Slash's Settings, AI. Say so and stop.
