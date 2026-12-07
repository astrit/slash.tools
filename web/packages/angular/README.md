# @slash.tools/angular

Quick Type for Angular sites. A visitor types a word anywhere on the page, outside a text field, and the site goes to that page. A hint in the middle of the screen spells the word out as they type. Finishing the word, or pressing Tab, opens its page.

`<slash-root>` (`SlashComponent`, standalone) wraps the `<slash-launcher>` element from [`@slash.tools/web`](https://www.npmjs.com/package/@slash.tools/web) and only passes inputs through to it. The options and the discovery file are described there.

```bash
npm install @slash.tools/angular
```

## Use

Put it once in the root component, next to the router outlet.

```ts
import { Component, inject } from "@angular/core"
import { toSignal } from "@angular/core/rxjs-interop"
import { NavigationEnd, Router, RouterOutlet } from "@angular/router"
import { SlashComponent, type QuickTypeConfig } from "@slash.tools/angular"
import { filter, map } from "rxjs"

@Component({
  selector: "app-root",
  standalone: true,
  imports: [RouterOutlet, SlashComponent],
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

## Inputs and outputs

| Name | Type | |
| --- | --- | --- |
| `quickType` | `QuickTypeConfig` | Words and where they go. Off unless `enabled: true`. |
| `navigate` | `(target: string) => void` | The router's `navigateByUrl`, so a word changes page without a full load. |
| `pathname` | `string` | The current URL, so Quick Type finishes the moment the route changes. |
| `theme` | `"light" \| "dark" \| "system"` | The hint's look. Follows the system when left out. |
| `(open)` | `EventEmitter<void>` | A keyword with `"action": "open-launcher"` was typed. |

## License

The Slash License (PolyForm Noncommercial 1.0.0, plus commercial and trademark terms), in [LICENSE.md](./LICENSE.md). Source: [github.com/astrit/slash.tools](https://github.com/astrit/slash.tools/tree/main/web).
