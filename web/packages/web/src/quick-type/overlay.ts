import type { QuickTypeState, QuickTypeWord } from "./types"

/**
 * Quick Type's hint, in the middle of the screen: a bar with Tab, the word's
 * letters (the typed ones lit) and Esc, and where it goes in small type under
 * it. While the page loads a wave runs along the letters; once it's in they
 * settle lit and the hint leaves upward. Dropped mid-word, it sinks.
 *
 * Restyle it from outside with custom properties on the host:
 * --slash-quicktype-tile-size, --slash-quicktype-tile-radius, --slash-quicktype-accent.
 */
export const OVERLAY_CSS = `
.slash-qt {
  --qt-bg: rgba(255, 255, 255, 0.72);
  --qt-text-1: #111114;
  --qt-text-2: #4a4a52;
  --qt-text-3: #8a8a94;
  --qt-line: rgba(0, 0, 0, 0.16);
  --qt-accent: var(--slash-quicktype-accent, var(--qt-text-1));
  --qt-cell: min(var(--slash-quicktype-tile-size, 44px), calc((100vw - 64px) / (var(--n, 9) + 2) - 6px));
  --qt-radius: var(--slash-quicktype-tile-radius, 12px);
  --qt-in: cubic-bezier(0.22, 0.61, 0.36, 1);
  --qt-out: cubic-bezier(0.64, 0, 0.78, 0);

  position: fixed;
  top: 50%;
  left: 50%;
  z-index: 2147483000;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 10px;
  font-family: inherit;
  pointer-events: none;
  visibility: hidden;
  opacity: 0;
  transform: translate(-50%, calc(-50% + 14px)) scale(0.97);
  transition: opacity 0.18s var(--qt-out), transform 0.18s var(--qt-out), visibility 0s 0.18s;
}

@media (prefers-color-scheme: dark) {
  :host(:not([theme="light"])) .slash-qt {
    --qt-bg: rgba(18, 18, 22, 0.72);
    --qt-text-1: #f4f4f6;
    --qt-text-2: #b4b4bc;
    --qt-text-3: #6e6e78;
    --qt-line: rgba(255, 255, 255, 0.2);
  }
}

:host([theme="dark"]) .slash-qt {
  --qt-bg: rgba(18, 18, 22, 0.72);
  --qt-text-1: #f4f4f6;
  --qt-text-2: #b4b4bc;
  --qt-text-3: #6e6e78;
  --qt-line: rgba(255, 255, 255, 0.2);
}

.slash-qt[data-open] {
  visibility: visible;
  opacity: 1;
  transform: translate(-50%, -50%);
  transition: opacity 0.24s var(--qt-in), transform 0.24s var(--qt-in), visibility 0s;
}

.slash-qt[data-phase="done"]:not([data-open]) {
  transform: translate(-50%, calc(-50% - 18px)) scale(1.02);
  transition: opacity 0.26s var(--qt-out), transform 0.26s var(--qt-out), visibility 0s 0.26s;
}

.slash-qt-bar {
  position: relative;
  isolation: isolate;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 10px;
  background: var(--qt-bg);
  -webkit-backdrop-filter: blur(16px) saturate(1.2);
  backdrop-filter: blur(16px) saturate(1.2);
  border-radius: calc(var(--qt-radius) + 10px);
  corner-shape: superellipse(2);
  box-shadow: 0 24px 64px -20px rgba(0, 0, 0, 0.35);
}

.slash-qt-bar::before,
.slash-qt-letter::before,
.slash-qt-key::before {
  content: "";
  position: absolute;
  inset: 0;
  z-index: -1;
  border: 1px solid var(--qt-line);
  border-radius: inherit;
  corner-shape: inherit;
  -webkit-mask-image: linear-gradient(144deg, #000, transparent 70%);
  mask-image: linear-gradient(144deg, #000, transparent 70%);
  opacity: 0.7;
  pointer-events: none;
}

.slash-qt-letter,
.slash-qt-key {
  position: relative;
  isolation: isolate;
  display: grid;
  place-items: center;
  flex-shrink: 0;
  height: var(--qt-cell);
  border-radius: var(--qt-radius);
  corner-shape: superellipse(2);
}

.slash-qt-letter {
  width: var(--qt-cell);
  font-size: 17px;
  font-weight: 600;
  color: var(--qt-text-3);
  background: color-mix(in srgb, var(--qt-text-3) 6%, transparent);
  transition: color 0.2s ease, transform 0.2s var(--qt-in);
}

.slash-qt-letter::before { opacity: 0.4; transition: opacity 0.2s ease; }
.slash-qt-letter[data-typed] { color: var(--qt-accent); transform: translateY(-2px); }
.slash-qt-letter[data-typed]::before { opacity: 1; }

.slash-qt-key {
  min-width: var(--qt-cell);
  padding: 0 8px;
  box-sizing: border-box;
  font: inherit;
  font-size: 11px;
  font-weight: 500;
  color: var(--qt-text-3);
  transition: color 0.2s ease, opacity 0.2s ease, transform 0.2s var(--qt-in);
}

.slash-qt-key::before { opacity: 0.35; transition: opacity 0.2s ease; }
.slash-qt-key[data-active] { color: var(--qt-text-1); transform: scale(0.96); }
.slash-qt-key[data-active]::before { opacity: 1; }

.slash-qt-label {
  font-size: 11.5px;
  font-weight: 500;
  color: var(--qt-text-3);
  white-space: nowrap;
  transition: color 0.2s ease;
}

.slash-qt[data-phase="going"] .slash-qt-letter {
  animation: slash-qt-run 0.9s ease-in-out infinite;
  animation-delay: calc(var(--i, 0) * 70ms);
}

.slash-qt[data-phase="going"] .slash-qt-key:not([data-active]),
.slash-qt[data-phase="done"] .slash-qt-key:not([data-active]) { opacity: 0.4; }
.slash-qt[data-phase="done"] .slash-qt-letter { transform: translateY(-3px); }
.slash-qt[data-phase="done"] .slash-qt-label { color: var(--qt-text-2); }

@keyframes slash-qt-run {
  0%, 100% { transform: translateY(-2px); color: var(--qt-accent); }
  50% { transform: translateY(-6px); color: var(--qt-text-3); }
}

@media (prefers-reduced-motion: reduce) {
  .slash-qt,
  .slash-qt[data-open],
  .slash-qt[data-phase="done"]:not([data-open]) { transform: translate(-50%, -50%); transition: none; }
  .slash-qt-letter,
  .slash-qt-letter[data-typed],
  .slash-qt-key,
  .slash-qt[data-phase="done"] .slash-qt-letter { transform: none; transition: none; }
  .slash-qt[data-phase="going"] .slash-qt-letter { animation: none; }
}
`

export interface OverlayLabels {
  complete: string
  cancel: string
}

/** Draws a `QuickTypeState` into a root (a shadow root, ideally). */
export class QuickTypeOverlay {
  private style: HTMLStyleElement
  private el: HTMLDivElement
  private bar: HTMLSpanElement
  private label: HTMLSpanElement
  private tab: HTMLElement
  private letters: HTMLSpanElement[] = []
  private word: QuickTypeWord | null = null

  constructor(root: ShadowRoot | HTMLElement, labels: OverlayLabels = { complete: "Tab", cancel: "Esc" }) {
    this.style = document.createElement("style")
    this.style.textContent = OVERLAY_CSS
    this.el = document.createElement("div")
    this.el.className = "slash-qt"
    this.el.setAttribute("role", "status")
    this.bar = document.createElement("span")
    this.bar.className = "slash-qt-bar"
    this.bar.setAttribute("aria-hidden", "true")
    this.tab = key(labels.complete)
    this.label = document.createElement("span")
    this.label.className = "slash-qt-label"
    this.bar.append(this.tab, key(labels.cancel))
    this.el.append(this.bar, this.label)
    root.append(this.style, this.el)
  }

  render(state: QuickTypeState) {
    if (state.word !== this.word) {
      this.word = state.word
      this.letters.forEach((letter) => letter.remove())
      this.letters = Array.from(state.word?.word ?? "").map((ch, i) => {
        const letter = document.createElement("span")
        letter.className = "slash-qt-letter"
        letter.style.setProperty("--i", String(i))
        letter.textContent = ch
        return letter
      })
      this.tab.after(...this.letters)
      this.label.textContent = state.word?.label ?? ""
      this.el.style.setProperty("--n", String(this.letters.length || 1))
    }
    toggle(this.el, "data-open", state.open)
    this.el.dataset.phase = state.phase
    toggle(this.tab, "data-active", state.tab)
    this.letters.forEach((letter, i) => toggle(letter, "data-typed", i < state.typed))
  }

  destroy() {
    this.style.remove()
    this.el.remove()
  }
}

function key(text: string) {
  const kbd = document.createElement("kbd")
  kbd.className = "slash-qt-key"
  kbd.textContent = text
  return kbd
}

function toggle(el: Element, name: string, on: boolean) {
  if (on) el.setAttribute(name, "")
  else el.removeAttribute(name)
}
