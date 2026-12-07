local programs = require("hyprlua/programs")

hl.env("XCURSOR_THEME", programs.cursor.theme)
hl.env("XCURSOR_SIZE", tostring(programs.cursor.size))
hl.env("HYPRCURSOR_THEME", programs.cursor.theme)
hl.env("HYPRCURSOR_SIZE", tostring(programs.cursor.size))
hl.env("QT_QPA_PLATFORMTHEME", "qt6ct")
hl.env("ELECTRON_OZONE_PLATFORM_HINT", "auto")
