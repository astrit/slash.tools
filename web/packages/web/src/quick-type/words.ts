import type { QuickTypeKeyword, QuickTypeWord } from "./types"

/** Discovered words shorter than this would fire on a stray pair of keys. */
export const MIN_WORD = 3
export const MAX_WORD = 20

/** A label's letters, uppercase ("Web docs" is WEBDOCS). */
export function letters(text: string) {
  return text.normalize("NFD").replace(/[^A-Za-z]/g, "").toUpperCase()
}

/** A discovered label as a word, or null when it's too short or too long. */
export function toWord(text: string) {
  const word = letters(text)
  return word.length >= MIN_WORD && word.length <= MAX_WORD ? word : null
}

/** The config's keywords, as given: any length, letters only. */
export function fromKeywords(keywords: Record<string, QuickTypeKeyword> = {}): QuickTypeWord[] {
  return Object.entries(keywords).flatMap(([key, keyword]) => {
    const word = letters(key)
    if (!word || (keyword.action === "navigate" && !keyword.target)) return []
    return [{ word, label: keyword.label ?? keyword.target ?? key, action: keyword.action, target: keyword.target }]
  })
}

/** The config's own words as they are, then each source's words that bring a new word and a new target. */
export function merge(own: QuickTypeWord[], ...sources: QuickTypeWord[][]) {
  const words = new Set(own.map((w) => w.word))
  const targets = new Set(own.flatMap((w) => (w.target ? [w.target] : [])))
  const merged = [...own]
  for (const word of sources.flat()) {
    if (words.has(word.word) || (word.target && targets.has(word.target))) continue
    words.add(word.word)
    if (word.target) targets.add(word.target)
    merged.push(word)
  }
  return merged
}

/** An exact word wins over a longer one it starts, then the first in the list. */
export function find(words: QuickTypeWord[], typed: string) {
  return words.find((w) => w.word === typed) ?? words.find((w) => w.word.startsWith(typed)) ?? null
}
