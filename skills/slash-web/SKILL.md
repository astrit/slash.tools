---
name: slash-web
description: Add Slash for Web to a site. Quick Type lets a visitor type a word anywhere on the page (outside a field) to go to that page. Use when someone wants keyboard navigation by typed words, wants to add `<slash-launcher>`, the React `<Slash>` component or the Angular `<slash-root>` component, or asks about `@slash.tools/web`, `@slash.tools/react`, `@slash.tools/angular` or a `slash.discovery.json` file.
---

# Slash for Web

Slash for Web puts Slash's Quick Type on any site. A visitor types a word anywhere on the page, outside a text field, and the site goes there. A hint in the middle of the screen spells out the word as they type. Finishing the word, or pressing Tab, goes to its page. Esc, Backspace or a two second pause clears it.

It ships as a web component, `<slash-launcher>`, with thin wrappers for React and Angular. The wrappers only pass props through to the element.

| Site | Package | Use |
| --- | --- | --- |
| React, Next.js, Remix | `@slash.tools/react` | `<Slash />` |
| Angular | `@slash.tools/angular` | `<slash-root>` (`SlashComponent`) |
| Anything else | `@slash.tools/web` | `<slash-launcher>` |

## Steps

1. Install the package for the site's framework with the project's package manager.
2. Mount it once, in the root layout, so it's on every page.
3. Turn it on with `quickType.enabled: true`. It's off without it.
4. Give it words: a few `keywords`, the page's own links with `discover.auto`, or a discovery file with `discover.json`.
5. Pass the router's push as `navigate`, and the current path as `pathname`, so it moves without a full page load and finishes the moment the route changes. Without `navigate` it does a full page load, which still works.

## React and Next.js

The component touches the DOM, so in the Next.js App Router it goes in a client component:

```tsx
"use client"

import { Slash } from "@slash.tools/react"
import { usePathname, useRouter } from "next/navigation"

export function QuickType() {
  const router = useRouter()
  const pathname = usePathname()

  return (
    <Slash
      quickType={{
        enabled: true,
        keywords: {
          PRICING: { action: "navigate", target: "/pricing" },
          DOCS: { action: "navigate", target: "/docs", label: "Documentation" },
        },
        discover: { auto: true, json: "/slash.discovery.json" },
      }}
      navigate={router.push}
      pathname={pathname}
    />
  )
}
```

Render `<QuickType />` once in `app/layout.tsx`. With React Router, pass `useNavigate()` as `navigate` and `useLocation().pathname` as `pathname`.

Keep the `quickType` object stable (a constant outside the component, or `useMemo`), because the element reads it again whenever it changes.

## Angular

```ts
import { Component, inject } from "@angular/core"
import { NavigationEnd, Router } from "@angular/router"
import { SlashComponent, type QuickTypeConfig } from "@slash.tools/angular"
import { filter, map } from "rxjs"
import { toSignal } from "@angular/core/rxjs-interop"

@Component({
  selector: "app-root",
  standalone: true,
  imports: [SlashComponent],
  template: `
    <slash-root [quickType]="quickType" [navigate]="navigate" [pathname]="path()"></slash-root>
    <router-outlet />
  `,
})
export class AppComponent {
  private router = inject(Router)
  quickType: QuickTypeConfig = {
    enabled: true,
    keywords: { PRICING: { action: "navigate", target: "/pricing" } },
    discover: { auto: true },
  }
  navigate = (target: string) => this.router.navigateByUrl(target)
  path = toSignal(
    this.router.events.pipe(
      filter((event) => event instanceof NavigationEnd),
      map(() => this.router.url),
    ),
    { initialValue: this.router.url },
  )
}
```

## Any other site

```ts
import "@slash.tools/web"

const slash = document.createElement("slash-launcher")
slash.quickType = {
  enabled: true,
  keywords: { HOME: { action: "navigate", target: "/" } },
  discover: { auto: true },
}
document.body.append(slash)
```

`quickType` and `navigate` are properties on the element, not attributes, because they hold objects and functions. A keyword with `"action": "open-launcher"` fires a `slash-open` event on the element instead of navigating (`onOpen` in React, `(open)` in Angular).

## Configuration

```ts
interface QuickTypeConfig {
  enabled?: boolean // off unless true
  keywords?: Record<string, {
    action: "navigate" | "open-launcher"
    target?: string // required for "navigate"
    label?: string // shown under the hint, defaults to the word or the target
  }>
  resetDelay?: number // ms without a key before an unfinished word clears, default 2000
  discover?: {
    auto?: boolean // turn the page's same-site links into words
    json?: string // URL of a discovery file, fetched once
  }
}
```

- A keyword is the word itself, letters A to Z, matched without case. Write it in capitals so it reads as a word to type.
- Words are merged in this order, and the first word and the first page win: `keywords`, then the discovery file, then the page's links.

## The discovery file

A JSON file the site serves, listing its pages:

```json
{
  "items": [
    { "label": "Pricing", "url": "/pricing" },
    { "label": "Changelog", "url": "/changelog", "quickType": "NEW" }
  ]
}
```

Each item needs `label` and `url`. `quickType` sets the word to type, and defaults to the label's letters. `category` and `keywords` are optional.

## Marking links

With `discover.auto`, Quick Type reads the page's same-site links. These attributes steer it:

| Attribute | Effect |
| --- | --- |
| `data-slash-label="Pricing"` | The name shown in the hint. Otherwise `aria-label`, then the link's text. |
| `data-slash-quicktype="PLANS"` | The word to type. Otherwise the label's letters. |
| `data-slash-ignore` | Skips the link, and every link inside an element that has it. |

## Check it

Load a page, click somewhere that isn't a field, and type one of the words. The hint should spell it out, and finishing it should open the page without a full reload when `navigate` is passed.

Docs: https://slash.tools. Source: https://github.com/astrit/slash.tools/tree/main/web.
