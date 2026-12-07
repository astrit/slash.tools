# @slash.tools/react

Quick Type for React sites. A visitor types a word anywhere on the page, outside a text field, and the site goes to that page. A hint in the middle of the screen spells the word out as they type. Finishing the word, or pressing Tab, opens its page.

`<Slash />` wraps the `<slash-launcher>` element from [`@slash.tools/web`](https://www.npmjs.com/package/@slash.tools/web) and only passes props through to it. The options and the discovery file are described there.

```bash
npm install @slash.tools/react
```

## Next.js

The component touches the DOM, so in the App Router it goes in a client component. Render it once, in `app/layout.tsx`.

```tsx
"use client"

import { Slash, type QuickTypeConfig } from "@slash.tools/react"
import { usePathname, useRouter } from "next/navigation"

const quickType: QuickTypeConfig = {
  enabled: true,
  keywords: {
    PRICING: { action: "navigate", target: "/pricing" },
    DOCS: { action: "navigate", target: "/docs", label: "Documentation" },
  },
  discover: { auto: true, json: "/slash.discovery.json" },
}

export function QuickType() {
  const router = useRouter()
  const pathname = usePathname()
  return <Slash quickType={quickType} navigate={router.push} pathname={pathname} />
}
```

With React Router, pass `useNavigate()` as `navigate` and `useLocation().pathname` as `pathname`.

Keep `quickType` stable, a constant outside the component or a `useMemo`, because the element reads it again whenever it changes.

## Props

| Prop | Type | |
| --- | --- | --- |
| `quickType` | `QuickTypeConfig` | Words and where they go. Off unless `enabled: true`. |
| `navigate` | `(target: string) => void` | Your router's push, so a word changes page without a full load. |
| `pathname` | `string` | The current path, so Quick Type finishes the moment the route changes. |
| `theme` | `"light" \| "dark" \| "system"` | The hint's look. Follows the system when left out. |
| `onOpen` | `() => void` | A keyword with `"action": "open-launcher"` was typed. |

## License

The Slash License (PolyForm Noncommercial 1.0.0, plus commercial and trademark terms), in [LICENSE.md](./LICENSE.md). Source: [github.com/astrit/slash.tools](https://github.com/astrit/slash.tools/tree/main/web).
