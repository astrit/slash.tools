# slash-socket-server

The Slash Socket runtime: give it a manifest, and it serves those fields over
a WebSocket. The Slash Socket app embeds it to serve from your Mac; this crate's
binary runs it anywhere else.

```bash
docker build -f socket/server/Dockerfile -t slash-socket-server .   # from the repo root
docker run -p 8080:8080 -e SOCKET_ADMIN_KEY=$(openssl rand -hex 24) \
  -v socket-data:/data ghcr.io/astrit/slash-socket-server:latest
```

- `src/manifest.rs`, `src/shape.rs`: the manifest and shape rules. slash-site
  mirrors them in `settings/socket/manifest.ts`, so keep the two in step.
- `src/hub.rs`: field state, writes and broadcasts.
- `src/conn.rs`: the `/live` WebSocket protocol.
- `src/lib.rs`: the routes, the admin API and persistence.
- `../client`: the browser client. The server embeds it and serves
  it at `/client.js`, and it's also published to npm as `@slash.tools/socket`.
- Slash Socket (the private slash repo) depends on this crate through git, from
  this repo's `main`. A checkout of this repo next to it can stand in for it
  with a `[patch]` (see its `src-tauri/Cargo.toml`).
- `templates/starter.json`: the manifest a new server starts with.

The docs live at https://slash.tools/socket/docs: the manifest, field types,
client, admin API and deploy recipes. The LLM skill is at
https://slash.tools/socket/skill.md.
