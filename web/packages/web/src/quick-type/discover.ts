import type { DiscoveryItem, QuickTypeWord } from "./types"
import { toWord } from "./words"

/** A discovery JSON file's items as words. */
export function fromItems(items: DiscoveryItem[]): QuickTypeWord[] {
  return items.flatMap((item) => {
    const word = toWord(item.quickType ?? item.label)
    return word && item.url ? [{ word, label: item.label, action: "navigate" as const, target: item.url }] : []
  })
}

/** Fetches a discovery JSON file. A missing or malformed file gives no words. */
export async function loadDiscovery(url: string, signal?: AbortSignal): Promise<QuickTypeWord[]> {
  try {
    const response = await fetch(url, { signal })
    if (!response.ok) return []
    const data = (await response.json()) as { items?: unknown }
    return Array.isArray(data.items) ? fromItems(data.items as DiscoveryItem[]) : []
  } catch {
    return []
  }
}

/**
 * Auto-Discovery: the same-site links on the page right now. The label is
 * `data-slash-label`, then `aria-label`, then the link's text; the word is
 * `data-slash-quicktype` or the label's letters. `data-slash-ignore` skips a link
 * and everything inside it.
 */
export function fromPage(root: ParentNode = document): QuickTypeWord[] {
  const found: QuickTypeWord[] = []
  for (const link of root.querySelectorAll<HTMLAnchorElement>("a[href]")) {
    if (link.closest("[data-slash-ignore]")) continue
    const url = new URL(link.href, location.href)
    if (url.origin !== location.origin) continue
    if (url.pathname === location.pathname && url.hash) continue
    const label = (link.dataset.slashLabel ?? link.getAttribute("aria-label") ?? link.textContent ?? "")
      .trim()
      .replace(/\s+/g, " ")
    const word = label && toWord(link.dataset.slashQuicktype ?? label)
    if (word) found.push({ word, label, action: "navigate", target: url.pathname + url.search + url.hash })
  }
  return found
}
