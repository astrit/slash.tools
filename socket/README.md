# Slash Socket

Real-time fields (presence, streams, lists, counters, maps) served from one manifest. The Slash Socket app serves them from your Mac. The server here runs them anywhere else.

| Folder | What it is |
| --- | --- |
| [`client`](client) | `@slash.tools/socket` on npm. It connects a page to a server's fields and has no dependencies. |
| [`server`](server) | `slash-socket-server`, the Rust runtime. It embeds the client and serves it at `/client.js`. It's also published as `ghcr.io/astrit/slash-socket-server`. |

The docs are at [slash.tools/socket/docs](https://slash.tools/socket/docs).
