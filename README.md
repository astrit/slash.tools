<p align="center">
  <a href="https://slash.tools">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset=".github/assets/banner-dark.svg">
      <img alt="slash.tools: packages, servers and plugins from Slash, for your own projects" src=".github/assets/banner-light.svg" width="100%">
    </picture>
  </a>
</p>

<p align="center">
  <a href="https://www.npmjs.com/package/@slash.tools/web"><img alt="@slash.tools/web on npm" src="https://img.shields.io/npm/v/@slash.tools/web?style=flat-square&label=%40slash.tools%2Fweb&labelColor=111113&color=0a84ff"></a>
  <a href="https://www.npmjs.com/package/@slash.tools/socket"><img alt="@slash.tools/socket on npm" src="https://img.shields.io/npm/v/@slash.tools/socket?style=flat-square&label=%40slash.tools%2Fsocket&labelColor=111113&color=a52bf0"></a>
  <a href="#slash-for-claude"><img alt="Claude plugin" src="https://img.shields.io/badge/Claude-plugin-ff5f57?style=flat-square&labelColor=111113"></a>
  <a href="#skills"><img alt="Agent skills" src="https://img.shields.io/badge/skills.sh-4%20skills-30d158?style=flat-square&labelColor=111113"></a>
  <a href="LICENSE.md"><img alt="Slash License" src="https://img.shields.io/badge/license-Slash%20License-7c5cff?style=flat-square&labelColor=111113"></a>
</p>

<p align="center">
  <a href="https://slash.tools"><b>slash.tools</b></a>
  &nbsp;·&nbsp;
  <a href="https://slash.tools/download">Download Slash</a>
  &nbsp;·&nbsp;
  <a href="https://slash.tools/manual">Manual</a>
  &nbsp;·&nbsp;
  <a href="https://slash.tools/socket/docs">Socket docs</a>
  &nbsp;·&nbsp;
  <a href="https://slash.tools/changelog">Changelog</a>
</p>

<br>

[Slash](https://slash.tools) is a Mac app for notes, tasks, boards, reminders, timers, a browser, a terminal, screenshots and more, with Ask, a bot you talk to. This repo holds the parts of Slash you can put in your own site, server or AI tools.

<table>
  <tr>
    <td width="25%" valign="top">
      <a href="#slash-for-web"><img src=".github/assets/web.svg" width="44" height="44" alt=""></a>
      <h3>Slash for Web</h3>
      <p>Type a word anywhere on your site and go there. A web component with React and Angular wrappers.</p>
      <a href="#slash-for-web"><code>web/</code></a>
    </td>
    <td width="25%" valign="top">
      <a href="#slash-socket"><img src=".github/assets/socket.svg" width="44" height="44" alt=""></a>
      <h3>Slash Socket</h3>
      <p>Live presence, cursors, chat and counters from one JSON manifest, on your own server.</p>
      <a href="#slash-socket"><code>socket/</code></a>
    </td>
    <td width="25%" valign="top">
      <a href="#slash-for-claude"><img src=".github/assets/claude.svg" width="44" height="44" alt=""></a>
      <h3>Slash for Claude</h3>
      <p>Let Claude see and change what's in Slash on your Mac, with your yes in Slash first.</p>
      <a href="#slash-for-claude"><code>claude/</code></a>
    </td>
    <td width="25%" valign="top">
      <a href="#skills"><img src=".github/assets/skills.svg" width="44" height="44" alt=""></a>
      <h3>Skills</h3>
      <p>Teach any coding agent to build with Slash: the app, scripts, Socket and Quick Type.</p>
      <a href="#skills"><code>skills/</code></a>
    </td>
  </tr>
</table>

<br>

## <img src=".github/assets/web.svg" width="30" height="30" align="top" alt=""> Slash for Web

Quick Type for any site. A visitor types a word anywhere on the page, outside a text field, and the site goes there. A hint in the middle of the screen spells out the word as they type. Tab finishes it, and Esc or a pause clears it.

```bash
npm install @slash.tools/react
```

```tsx
import { Slash } from "@slash.tools/react"

<Slash
  quickType={{
    enabled: true,
    keywords: { PRICING: { action: "navigate", target: "/pricing" } },
    discover: { auto: true },
  }}
  navigate={router.push}
  pathname={pathname}
/>
```

With `discover.auto`, the page's own links become words, so most sites need no list at all.

| Package | For | npm |
| --- | --- | --- |
| [`@slash.tools/web`](web/packages/web) | Any page, as `<slash-launcher>` | [![npm](https://img.shields.io/npm/v/@slash.tools/web?style=flat-square&label=&color=0a84ff)](https://www.npmjs.com/package/@slash.tools/web) |
| [`@slash.tools/react`](web/packages/react) | React, Next.js, Remix | [![npm](https://img.shields.io/npm/v/@slash.tools/react?style=flat-square&label=&color=0a84ff)](https://www.npmjs.com/package/@slash.tools/react) |
| [`@slash.tools/angular`](web/packages/angular) | Angular | [![npm](https://img.shields.io/npm/v/@slash.tools/angular?style=flat-square&label=&color=0a84ff)](https://www.npmjs.com/package/@slash.tools/angular) |

A small Vite app for each one is in [`web/examples`](web/examples).

<br>

## <img src=".github/assets/socket.svg" width="30" height="30" align="top" alt=""> Slash Socket

Live fields for your pages: presence, cursors, chat, counters, polls and reactions. You declare them in one JSON manifest, and the runtime serves exactly those fields over a WebSocket, checking every write against the manifest. Run it from the Slash Socket app on your Mac, or anywhere else with Docker.

```bash
npm install @slash.tools/socket
```

```js
import { connect } from "@slash.tools/socket"

const socket = connect("wss://live.example.com", { name: "Ada" })
socket.field("chat").subscribe((items) => render(items))
await socket.field("chat").push({ text: "hi" })
```

```bash
docker run -p 8080:8080 -e SOCKET_ADMIN_KEY=$(openssl rand -hex 24) \
  -v socket-data:/data ghcr.io/astrit/slash-socket-server:latest
```

| Folder | What it is |
| --- | --- |
| [`socket/client`](socket/client) | `@slash.tools/socket`, the browser client. No dependencies, runs in browsers and Node 22+. |
| [`socket/server`](socket/server) | `slash-socket-server`, the Rust runtime, published as `ghcr.io/astrit/slash-socket-server`. |

The manifest, field types, access rules and a deploy recipe for each host are in the [Socket docs](https://slash.tools/socket/docs).

<br>

## <img src=".github/assets/claude.svg" width="30" height="30" align="top" alt=""> Slash for Claude

Claude can look at your tasks, notes, boards, reminders and calendar in Slash, and do things there. Every request shows in Slash's Ask under Claude's name. Anything that changes or removes what's already there waits for your yes in Slash, and so does Claude's first look at your things in each extension. You need [Slash for Mac](https://slash.tools/download) running.

**Claude Desktop.** Open Customize, then Plugins, then Add marketplace, and enter `astrit/slash.tools`. Install Slash from the list.

**Claude Code.**

```bash
claude plugin install slash --marketplace astrit/slash.tools
```

**Only the extension.** Download [`slash.mcpb`](https://github.com/astrit/slash.tools/raw/main/claude/slash.mcpb) and open it. Claude Desktop asks to install it.

The plugin holds the extension, which connects Claude to the `slash` command inside Slash.app, and the [`slash`](skills/slash) and [`slash-scripts`](skills/slash-scripts) skills. The extension has no tools of its own, so Claude always sees the tools of the Slash you have.

<br>

## <img src=".github/assets/skills.svg" width="30" height="30" align="top" alt=""> Skills

Agent skills for Claude Code, Cursor, Codex and other coding agents, listed on [skills.sh](https://skills.sh). Add them all and pick the ones you want:

```bash
npx skills add astrit/slash.tools
```

| Skill | Teaches your agent to |
| --- | --- |
| [`slash`](skills/slash) | Use Slash on your Mac through its MCP tools: look things up first, name items by id, wait for your yes. |
| [`slash-scripts`](skills/slash-scripts) | Write scripts for Slash's Shell extension and use the `slash` command for toasts, panels and saved scripts. |
| [`slash-socket`](skills/slash-socket) | Build live features with Slash Socket: the manifest, the page code, tokens and the deploy recipe. |
| [`slash-web`](skills/slash-web) | Add Quick Type to a React, Angular or plain site, with keywords, a discovery file and marked links. |

<br>

## Working here

```
slash.tools
├── web/            Slash for Web: packages/ and examples/
├── socket/         Slash Socket: client/ and server/
├── claude/         Slash for Claude: the plugin and slash.mcpb
├── skills/         Agent skills, one folder each
└── .claude-plugin/ This repo as a Claude marketplace
```

It's a pnpm workspace. Turbo runs the builds and Changesets publishes to npm.

```bash
pnpm install
pnpm build
```

Record a change with `pnpm changeset`. `pnpm version-packages` bumps versions and changelogs, and `pnpm release` builds and publishes.

`web/packages/*/src`, `claude/` and `skills/` are copied here from Slash's private repo, so a fix to them is carried back there. Issues and pull requests are welcome.

## License

The [Slash License](LICENSE.md): PolyForm Noncommercial 1.0.0, with terms for commercial use and the Slash name. Free for personal projects, side projects, coursework and open source. For a product or service that makes money, write to legal@slash.tools. Each package carries a copy.

<br>

<p align="center">
  <a href="https://slash.tools"><img src=".github/assets/slash.svg" width="40" height="40" alt="Slash"></a>
  <br>
  <sub><a href="https://slash.tools">slash.tools</a></sub>
</p>
