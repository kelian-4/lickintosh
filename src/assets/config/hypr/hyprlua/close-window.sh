#!/bin/sh
address=$(hyprctl activewindow | awk '/^Window/ { print $2; exit }')
if [ -n "$address" ] && [ -f "$XDG_RUNTIME_DIR/lickintosh-close-fx" ] && { pgrep -x quickshell >/dev/null || pgrep -x qs >/dev/null; }; then
    exec hyprctl dispatch "hl.dsp.event(\"lickintosh-close:0x$address\")"
fi
exec hyprctl dispatch 'hl.dsp.window.close()'
