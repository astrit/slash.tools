# Slash for Web

The `<slash-launcher>` element and Quick Type, for any page, with wrappers for React and Angular.

| Package | npm |
| --- | --- |
| [`packages/web`](packages/web) | `@slash.tools/web`, the element, with no framework |
| [`packages/react`](packages/react) | `@slash.tools/react` |
| [`packages/angular`](packages/angular) | `@slash.tools/angular` |

The React and Angular packages only pass props through to the element. Each folder in [`examples/`](examples) is a small Vite app that uses one package from this workspace. Run one with `pnpm --filter example-react dev`.
