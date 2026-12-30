-- CatCursor Linux: global non-consuming mouse interactions for Hyprland >= 0.55 (Lua config)
-- Paste into ~/.config/hypr/custom.lua (or let ./install.sh append it safely).
-- All binds use non_consuming = true so clicks, drags, and scroll pass straight through to apps.
local catEv = os.getenv("HOME") .. "/.local/bin/catcursor-ev"
hl.bind("mouse:272",  hl.dsp.exec_cmd(catEv .. " L"), { non_consuming = true, description = "CatCursor left click" })
hl.bind("mouse:272",  hl.dsp.exec_cmd(catEv .. " l"), { non_consuming = true, release = true, description = "CatCursor left release" })
hl.bind("mouse:273",  hl.dsp.exec_cmd(catEv .. " R"), { non_consuming = true, description = "CatCursor right click" })
hl.bind("mouse:274",  hl.dsp.exec_cmd(catEv .. " M"), { non_consuming = true, description = "CatCursor middle click" })
hl.bind("mouse_up",   hl.dsp.exec_cmd(catEv .. " U"), { non_consuming = true, description = "CatCursor scroll up" })
hl.bind("mouse_down", hl.dsp.exec_cmd(catEv .. " D"), { non_consuming = true, description = "CatCursor scroll down" })
