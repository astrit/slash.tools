import { QuickTypeController } from "./quick-type/controller"
import { QuickTypeOverlay } from "./quick-type/overlay"
import type { QuickTypeConfig } from "./quick-type/types"

/** On the server (SSR) there's no HTMLElement; importing must still not throw. */
const ElementBase = (typeof HTMLElement === "undefined" ? class {} : HTMLElement) as typeof HTMLElement

/**
 * `<slash-launcher>`. The launcher panel itself isn't built yet; today the
 * element carries Quick Type. Set `quickType` (and `navigate`, for client-side
 * routing) as properties, not attributes.
 *
 * The `theme` attribute ("light", "dark", or left out for the system's) styles the hint.
 * Events: `slash-open` when an "open-launcher" keyword finishes.
 */
export class SlashLauncher extends ElementBase {
  private root: ShadowRoot
  private controller: QuickTypeController | null = null
  private overlay: QuickTypeOverlay | null = null
  private config: QuickTypeConfig = {}
  private router: ((target: string) => void) | undefined

  constructor() {
    super()
    this.root = this.attachShadow({ mode: "open" })
  }

  get quickType() {
    return this.config
  }

  set quickType(config: QuickTypeConfig | undefined) {
    this.config = config ?? {}
    this.sync()
  }

  get navigate() {
    return this.router
  }

  /** Goes to a route; pass the app router's push so Quick Type doesn't reload the page. */
  set navigate(navigate: ((target: string) => void) | undefined) {
    this.router = navigate
    this.controller?.update({ navigate })
  }

  /** Tells Quick Type the route changed, so it finishes without waiting for its own check. */
  routeChanged(pathname?: string) {
    this.controller?.arrived(pathname)
  }

  connectedCallback() {
    this.sync()
  }

  disconnectedCallback() {
    this.controller?.stop()
    this.controller = null
    this.overlay?.destroy()
    this.overlay = null
  }

  private sync() {
    if (!this.isConnected) return
    if (!this.config.enabled) {
      this.controller?.update({ config: this.config })
      return
    }
    this.overlay ??= new QuickTypeOverlay(this.root)
    const overlay = this.overlay
    const options = {
      config: this.config,
      navigate: this.router,
      onChange: overlay.render.bind(overlay),
      openLauncher: () => this.dispatchEvent(new CustomEvent("slash-open", { bubbles: true, composed: true })),
    }
    if (this.controller) this.controller.update(options)
    else this.controller = new QuickTypeController(options)
  }
}

if (typeof customElements !== "undefined" && !customElements.get("slash-launcher")) {
  customElements.define("slash-launcher", SlashLauncher)
}

declare global {
  interface HTMLElementTagNameMap {
    "slash-launcher": SlashLauncher
  }
}
