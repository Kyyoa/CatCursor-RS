# CatCursor Linux Design Direction (`DESIGN.md`)

- **Product:** Native Linux Wayland desktop cat companion and settings workbench for Hyprland (`wlr-layer-shell`).
- **Character:** Calm, tactile, playful, zero-bloat.
- **World:** Warm paper sketchbook on a quiet graphite desk. Chrome stays matte and flat so the rendered cat coat and golden yarn ball carry all the visual warmth.
- **Moments:**
  1. Live `CatRig` vector preview stage (real software-rasterized cat rendered directly by `catcursor --preview`).
  2. Coat selector swatches showing actual `Calico`, `Orange`, `Black`, and `Jianzhou` cat renders alongside the golden `YarnBall` preview.
- **Signature:** Crisp `2px` yarn-gold (`#E9B53A`, matched to `src/yarn.h`) active border and running status dot.

## Palette & Tokens

| Token | Dark (Default) | Light | Role |
|---|---|---|---|
| Canvas | `#17181B` | `#F4F1EA` | Window background |
| Surface | `#202226` | `#FFFFFF` | Cards and preview stage |
| Border | `#2C3037` | `#DED8CC` | `1px` structural hairlines |
| Ink | `#F2EFE9` | `#1C1B19` | Primary text |
| Muted | `#9699A1` | `#625F58` | Secondary labels & hints |
| Accent | `#E9B53A` | `#C78E18` | Golden yarn ball (active state, sliders, focus) |
| Live | `#3FB978` | `#1E8A52` | Running daemon indicator |

## Dials & Constraints

- **ENERGY:** 2 / 3 (friendly companion utility, not noisy)
- **RHYTHM:** 2 / 3 (featured preview stage on the left, structured settings groups on the right)
- **MOTION:** 1 / 3 (instant live preview swaps + real desktop cat reacts immediately via `SIGHUP` / `catcursor-ev`)
- **Spacing:** `4px` base grid (`8`, `12`, `16`, `20`, `24`).
- **Radii:** `10px` cards, `6px` buttons & inputs, full round only on switches and the status dot.
- **No slop:** Zero purple-blue gradients, zero glow, zero glassmorphism sprawl, zero emoji labels in chrome.
