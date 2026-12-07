# slash.tools

The public parts of [Slash](https://slash.tools). Slash's apps are built in a private repo. What people install into their own projects and tools lives here, one folder per product.

| Folder | What it is | Where it goes |
| --- | --- | --- |
| [`web/`](web) | Slash for Web: the `<slash-launcher>` element and its React and Angular packages, with an example for each | npm: `@slash.tools/web`, `@slash.tools/react`, `@slash.tools/angular` |
| [`socket/`](socket) | Slash Socket: the browser client and the server runtime | npm: `@slash.tools/socket`. Docker: `ghcr.io/astrit/slash-socket-server` |
| [`claude/`](claude) | Slash for Claude: the plugin that lets Claude use Slash on your Mac | This repo's Claude marketplace |

## Slash for Claude

In Claude Desktop, open Customize, Plugins, Add marketplace, and enter `astrit/slash.tools`. Then install Slash. In Claude Code:

```bash
claude plugin install slash --marketplace astrit/slash.tools
```

To add only the extension to Claude Desktop, download [`claude/slash.mcpb`](claude/slash.mcpb) and open it. You need [Slash for Mac](https://slash.tools/download) running.

## Working here

The repo is a pnpm workspace. Turbo runs the builds and Changesets publishes to npm.

```bash
pnpm install
pnpm build
```

Record a change with `pnpm changeset`. `pnpm version-packages` bumps versions and changelogs, and `pnpm release` builds and publishes.

`web/packages/*/src` and `claude/` are copied here from Slash's private repo, so a fix to them belongs there too. Pull requests are welcome all the same, and they get carried over.

## License

[Slash License](LICENSE.md): PolyForm Noncommercial 1.0.0, with terms for commercial use and the Slash name. Each package carries a copy.
