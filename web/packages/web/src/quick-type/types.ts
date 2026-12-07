/** What a finished keyword does. */
export type QuickTypeAction = "navigate" | "open-launcher"

/** One keyword in the config, keyed by its word (A to Z, matched without case). */
export interface QuickTypeKeyword {
  action: QuickTypeAction
  /** Route to go to. Required when `action` is "navigate". */
  target?: string
  /** Shown under the hint. Defaults to the word, or the target. */
  label?: string
}

/** Where Quick Type finds words beyond its own keywords. */
export interface QuickTypeDiscover {
  /** Turn the page's same-site links into words when a word starts. */
  auto?: boolean
  /** URL of a discovery JSON file (`{ items: DiscoveryItem[] }`), fetched once. */
  json?: string
}

/** One item in a discovery JSON file, in the JSON Config shape. */
export interface DiscoveryItem {
  label: string
  url: string
  category?: string
  keywords?: string[]
  /** The word to type for it. Defaults to the label's letters. */
  quickType?: string
}

export interface QuickTypeConfig {
  /** Off by default. */
  enabled?: boolean
  keywords?: Record<string, QuickTypeKeyword>
  /** Milliseconds without a key before an unfinished word clears. Defaults to 2000. */
  resetDelay?: number
  discover?: QuickTypeDiscover
}

/** A word Quick Type can match, from any source. */
export interface QuickTypeWord {
  /** Uppercase A to Z. */
  word: string
  label: string
  action: QuickTypeAction
  target?: string
}

/** typing a word, going (the page loading), done (it's in) as it leaves. */
export type QuickTypePhase = "typing" | "going" | "done"

export interface QuickTypeState {
  open: boolean
  phase: QuickTypePhase
  word: QuickTypeWord | null
  /** How many of the word's letters are typed. */
  typed: number
  /** Finished with Tab. */
  tab: boolean
}
