export { SlashLauncher } from "./launcher"
export { QuickTypeController, type QuickTypeOptions } from "./quick-type/controller"
export { QuickTypeOverlay, OVERLAY_CSS, type OverlayLabels } from "./quick-type/overlay"
export { fromItems, fromPage, loadDiscovery } from "./quick-type/discover"
export { find, fromKeywords, letters, merge, toWord, MAX_WORD, MIN_WORD } from "./quick-type/words"
export type {
  DiscoveryItem,
  QuickTypeAction,
  QuickTypeConfig,
  QuickTypeDiscover,
  QuickTypeKeyword,
  QuickTypePhase,
  QuickTypeState,
  QuickTypeWord,
} from "./quick-type/types"
