import "@slash.tools/web"
import { useEffect, useRef } from "react"
import type { QuickTypeConfig, SlashLauncher } from "@slash.tools/web"

export type { DiscoveryItem, QuickTypeConfig, QuickTypeKeyword } from "@slash.tools/web"

declare module "react" {
  namespace JSX {
    interface IntrinsicElements {
      "slash-launcher": React.DetailedHTMLProps<React.HTMLAttributes<HTMLElement>, HTMLElement> & {
        "api-key"?: string
        theme?: string
      }
    }
  }
}

export interface SlashProps {
  apiKey?: string
  theme?: "light" | "dark" | "system"
  onSelect?: (item: unknown) => void
  /** Quick Type: type a keyword anywhere on the page to go there. Off unless `enabled`. */
  quickType?: QuickTypeConfig
  /** Your router's push (Next's `router.push`, React Router's `navigate`), so Quick Type doesn't reload the page. */
  navigate?: (target: string) => void
  /** The current path (`usePathname()`, `useLocation().pathname`), so Quick Type finishes the moment the route changes. */
  pathname?: string
  /** An "open-launcher" keyword finished. */
  onOpen?: () => void
}

export function Slash({ apiKey, theme, quickType, navigate, pathname, onOpen }: SlashProps) {
  const ref = useRef<SlashLauncher>(null)

  // Objects and functions are properties on the element, not attributes.
  useEffect(() => {
    if (ref.current) ref.current.quickType = quickType
  }, [quickType])

  useEffect(() => {
    if (ref.current) ref.current.navigate = navigate
  }, [navigate])

  useEffect(() => {
    if (pathname !== undefined) ref.current?.routeChanged(pathname)
  }, [pathname])

  useEffect(() => {
    const el = ref.current
    if (!el || !onOpen) return
    el.addEventListener("slash-open", onOpen)
    return () => el.removeEventListener("slash-open", onOpen)
  }, [onOpen])

  return (
    <slash-launcher
      ref={ref as React.Ref<HTMLElement>}
      api-key={apiKey}
      theme={theme === "system" ? undefined : theme}
    />
  )
}
