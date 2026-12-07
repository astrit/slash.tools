import { fromPage, loadDiscovery } from "./discover"
import type { QuickTypeConfig, QuickTypeState, QuickTypeWord } from "./types"
import { find, fromKeywords, merge } from "./words"

/** How long the finished word holds once the new page is in, before it leaves. */
const DONE_MS = 420
/** A page that never arrives (an error, a stalled load) lets the hint go after this. */
const GIVE_UP_MS = 10000
/** How often the path is checked while a page loads. */
const ARRIVAL_POLL_MS = 80
const RESET_MS = 2000

/** Where typing belongs to something else: fields and focused widgets. */
const OWN_KEYS = 'input, textarea, select, [contenteditable]:not([contenteditable="false"]), [role="application"]'
/** Nothing runs while a modal is up (one kept mounted while closed is inert) or on a page that opts out. */
const PAUSED = 'dialog[open], [aria-modal="true"]:not([inert], [data-open="false"]), [data-quick-type="off"]'

export const CLOSED: QuickTypeState = { open: false, phase: "typing", word: null, typed: 0, tab: false }

export interface QuickTypeOptions {
  config: QuickTypeConfig
  /** Called with the state on every change; draw the hint from it. */
  onChange: (state: QuickTypeState) => void
  /** Goes to a route. Pass the router's push for client-side navigation. Defaults to a full page load. */
  navigate?: (target: string) => void
  /** Called for an "open-launcher" keyword. */
  openLauncher?: () => void
}

/**
 * Quick Type, without any UI: type a keyword anywhere outside a field and it
 * reports the match as you go; finish it (or press Tab) and it navigates,
 * then reports "going" until the page's path is the target, then "done".
 * Esc, Backspace, a letter that fits no word, or a pause clears it.
 * Words come from the config's keywords, then the discovery JSON, then the page's links.
 */
export class QuickTypeController {
  private options: QuickTypeOptions
  private state: QuickTypeState = CLOSED
  private own: QuickTypeWord[] = []
  private listed: QuickTypeWord[] = []
  private words: QuickTypeWord[] = []
  private typed = ""
  /** The path being gone to, until it's the page's path. */
  private going: string | null = null
  private timer: ReturnType<typeof setTimeout> | undefined
  private poll: ReturnType<typeof setInterval> | undefined
  private fetching: AbortController | null = null
  private listening = false
  private jsonUrl: string | undefined

  constructor(options: QuickTypeOptions) {
    this.options = options
    this.update(options)
  }

  /** Takes a new config or callbacks; starts or stops with `config.enabled`. */
  update(options: Partial<QuickTypeOptions>) {
    this.options = { ...this.options, ...options }
    const { config } = this.options
    this.own = fromKeywords(config.keywords)

    const json = config.enabled ? config.discover?.json : undefined
    if (json !== this.jsonUrl) {
      this.jsonUrl = json
      this.fetching?.abort()
      this.listed = []
      if (json) {
        const fetching = new AbortController()
        this.fetching = fetching
        void loadDiscovery(json, fetching.signal).then((words) => {
          if (!fetching.signal.aborted) this.listed = words
        })
      }
    }

    if (config.enabled && !this.listening) {
      window.addEventListener("keydown", this.onKey)
      this.listening = true
    } else if (!config.enabled && this.listening) {
      this.stop()
    }
  }

  /** Removes the key listener and drops any word in progress. */
  stop() {
    window.removeEventListener("keydown", this.onKey)
    this.listening = false
    this.fetching?.abort()
    this.fetching = null
    this.jsonUrl = undefined
    this.reset()
    this.set(CLOSED)
  }

  /**
   * Tells it the route changed. The path is checked on its own while a page
   * loads, so this is only needed to finish sooner or to drop a word typed
   * before a navigation that came from somewhere else.
   */
  arrived(pathname = location.pathname) {
    if (this.going) {
      if (this.going === pathname) this.finish()
      return
    }
    if (this.typed) {
      this.typed = ""
      this.clearTimers()
      this.set({ ...this.state, open: false })
    }
  }

  private set(state: QuickTypeState) {
    this.state = state
    this.options.onChange(state)
  }

  private clearTimers() {
    clearTimeout(this.timer)
    clearInterval(this.poll)
  }

  private reset() {
    this.clearTimers()
    this.typed = ""
    this.going = null
  }

  private clear = () => {
    this.clearTimers()
    this.typed = ""
    if (this.state.phase === "typing") this.set({ ...this.state, open: false })
  }

  private finish() {
    this.reset()
    this.set({ ...this.state, phase: "done" })
    this.timer = setTimeout(() => this.set({ ...this.state, open: false }), DONE_MS)
  }

  private go(word: QuickTypeWord, tab: boolean) {
    this.reset()
    this.set({ open: true, phase: "going", word, typed: word.word.length, tab })

    if (word.action === "open-launcher" || !word.target) {
      this.options.openLauncher?.()
      this.finish()
      return
    }

    const path = new URL(word.target, location.href).pathname
    const navigate = this.options.navigate ?? ((target: string) => location.assign(target))
    // Already here: nothing to wait for, so it finishes on the spot.
    if (path === location.pathname) {
      navigate(word.target)
      this.finish()
      return
    }

    this.going = path
    navigate(word.target)
    this.poll = setInterval(() => this.arrived(), ARRIVAL_POLL_MS)
    this.timer = setTimeout(() => {
      this.reset()
      this.set({ ...this.state, open: false })
    }, GIVE_UP_MS)
  }

  private onKey = (event: KeyboardEvent) => {
    if (event.defaultPrevented || event.isComposing || this.going) return
    if (event.metaKey || event.ctrlKey || event.altKey || event.shiftKey) return
    const target = event.target instanceof Element ? event.target : null
    if (target?.closest(OWN_KEYS) || document.querySelector(PAUSED)) return

    const current = this.typed
    if (current) {
      if (event.key === "Escape" || event.key === "Backspace") {
        event.preventDefault()
        this.clear()
        return
      }
      if (event.key === "Tab") {
        const word = find(this.words, current)
        if (!word) return
        event.preventDefault()
        this.go(word, true)
        return
      }
    }

    if (event.repeat || !/^[a-z]$/i.test(event.key)) return
    const letter = event.key.toUpperCase()
    if (!current) {
      const { discover } = this.options.config
      this.words = merge(this.own, this.listed, discover?.auto ? fromPage() : [])
    }

    // A letter that fits no word starts over from itself, if a word starts with it.
    let next = current + letter
    let word = find(this.words, next)
    if (!word && current) {
      next = letter
      word = find(this.words, next)
    }
    if (!word) {
      if (current) this.clear()
      return
    }

    event.preventDefault()
    if (word.word === next) {
      this.go(word, false)
      return
    }
    this.typed = next
    this.set({ open: true, phase: "typing", word, typed: next.length, tab: false })
    clearTimeout(this.timer)
    this.timer = setTimeout(this.clear, this.options.config.resetDelay ?? RESET_MS)
  }
}
