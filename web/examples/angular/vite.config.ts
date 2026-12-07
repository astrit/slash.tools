import { defineConfig } from "vite"
import angular from "@analogjs/vite-plugin-angular"

export default defineConfig({
  resolve: {
    mainFields: ["module"],
    dedupe: ["@angular/core", "@angular/common", "@angular/compiler", "@angular/platform-browser", "rxjs"],
  },
  plugins: [angular()],
})
