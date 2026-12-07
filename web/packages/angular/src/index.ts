import "@slash.tools/web"
import {
  Component,
  CUSTOM_ELEMENTS_SCHEMA,
  ElementRef,
  EventEmitter,
  Input,
  OnChanges,
  OnDestroy,
  Output,
  SimpleChanges,
  ViewChild,
  AfterViewInit,
} from "@angular/core"
import type { QuickTypeConfig, SlashLauncher } from "@slash.tools/web"

export type { DiscoveryItem, QuickTypeConfig, QuickTypeKeyword } from "@slash.tools/web"

@Component({
  selector: "slash-root",
  standalone: true,
  schemas: [CUSTOM_ELEMENTS_SCHEMA],
  template: `<slash-launcher #launcher [attr.api-key]="apiKey" [attr.theme]="theme === 'system' ? null : theme"></slash-launcher>`,
})
export class SlashComponent implements AfterViewInit, OnChanges, OnDestroy {
  @Input("apiKey") apiKey?: string
  @Input() theme?: "light" | "dark" | "system"
  /** Quick Type: type a keyword anywhere on the page to go there. Off unless `enabled`. */
  @Input() quickType?: QuickTypeConfig
  /** Pass `(target) => router.navigateByUrl(target)` so Quick Type doesn't reload the page. */
  @Input() navigate?: (target: string) => void
  /** The current path (from `Router` events), so Quick Type finishes the moment the route changes. */
  @Input() pathname?: string
  /** An "open-launcher" keyword finished. */
  @Output() open = new EventEmitter<void>()

  @ViewChild("launcher") private launcher?: ElementRef<SlashLauncher>
  private onOpen = () => this.open.emit()

  ngAfterViewInit() {
    const el = this.launcher?.nativeElement
    if (!el) return
    el.navigate = this.navigate
    el.quickType = this.quickType
    el.addEventListener("slash-open", this.onOpen)
  }

  ngOnChanges(changes: SimpleChanges) {
    const el = this.launcher?.nativeElement
    if (!el) return
    if (changes["navigate"]) el.navigate = this.navigate
    if (changes["quickType"]) el.quickType = this.quickType
    if (changes["pathname"] && this.pathname !== undefined) el.routeChanged(this.pathname)
  }

  ngOnDestroy() {
    this.launcher?.nativeElement.removeEventListener("slash-open", this.onOpen)
  }
}
