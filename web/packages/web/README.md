# @slash.tools/web

Quick Type for any site. A visitor types a word anywhere on the page, outside a text field, and the site goes to that page. A hint in the middle of the screen spells the word out as they type. Finishing the word, or pressing Tab, opens its page. Esc, Backspace or a two second pause clears it.

It's a web component, `<slash-launcher>`, with no dependencies. For React use [`@slash.tools/react`](https://www.npmjs.com/package/@slash.tools/react), for Angular [`@slash.tools/angular`](https://www.npmjs.com/package/@slash.tools/angular).

```bash
npm install @slash.tools/web
```

## Use

```ts
import "@slash.tools/web"

const slash = document.createElement("slash-launcher")
slash.quickType = {
  enabled: true,
  keywords: {
    PRICING: { action: "navigate", target: "/pricing" },
    DOCS: { action: "navigate", target: "/docs", label: "Documentation" },
  },
  discover: { auto: true },
}
document.body.append(slash)
```

Mount it once, on every page. Quick Type is off unless `enabled` is `true`.

`quickType` and `navigate` are properties, not attributes, because they hold an object and a function. Pass your router's push as `navigate` so a word changes page without a full load, and call `slash.routeChanged(path)` when the route changes. Without `navigate` it does a full page load, which still works.

The `theme` attribute (`light` or `dark`, left out for the system's) styles the hint. A keyword with `"action": "open-launcher"` fires a `slash-open` event on the element instead of changing page.

## Options

```ts
interface QuickTypeConfig {
  enabled?: boolean // off unless true
  keywords?: Record<string, {
    action: "navigate" | "open-launcher"
    target?: string // the page, for "navigate"
    label?: string // shown under the hint, defaults to the word or the target
  }>
  resetDelay?: number // ms without a key before an unfinished word clears, default 2000
  discover?: {
    auto?: boolean // turn the page's own links into words
    json?: string // the URL of a discovery file, fetched once
  }
}
```

A keyword is the word itself, letters A to Z, matched without case. Words merge in this order, and the first word and the first page win: `keywords`, the discovery file, then the page's links.

## Discovery file

A JSON file your site serves, listing its pages. Each item needs `label` and `url`. `quickType` sets the word to type and defaults to the label's letters.

```json
{
  "items": [
    { "label": "Pricing", "url": "/pricing" },
    { "label": "Changelog", "url": "/changelog", "quickType": "NEW" }
  ]
}
```

## Marking links

With `discover.auto`, Quick Type reads the page's links to the same site. These attributes steer it:

| Attribute | Effect |
| --- | --- |
| `data-slash-label="Pricing"` | The name in the hint. Otherwise `aria-label`, then the link's text. |
| `data-slash-quicktype="PLANS"` | The word to type. Otherwise the label's letters. |
| `data-slash-ignore` | Skips the link, and every link inside the element that has it. |

## License

The Slash License (PolyForm Noncommercial 1.0.0, plus commercial and trademark terms), in [LICENSE.md](./LICENSE.md). Source: [github.com/astrit/slash.tools](https://github.com/astrit/slash.tools/tree/main/web).
