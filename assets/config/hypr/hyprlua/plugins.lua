-- Plugins Hyprland installés par setup.fish dans ~/.local/share/lickintosh/plugins.
-- Un plugin absent est ignoré sans erreur : le shell utilise alors sa capture classique
-- et le signale par une notification.
local home = os.getenv("HOME") or ""
local dir = home .. "/.local/share/lickintosh/plugins/"

local function exists(path)
    local f = io.open(path, "r")
    if f then
        f:close()
        return true
    end
    return false
end

-- Scène rendue par le compositeur, utilisée par le verre du shell (lickintosh-plugin).
if exists(dir .. "lickintosh_blur.so") then
    hl.plugin.load(dir .. "lickintosh_blur.so")
end
