import { StrictMode } from "react"
import { createRoot } from "react-dom/client"
import { Slash } from "@slash.tools/react"

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Slash />
  </StrictMode>
)
