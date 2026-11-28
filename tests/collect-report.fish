#!/usr/bin/env fish
# Rassemble tout ce qu'il faut pour diagnostiquer, dans un seul fichier à envoyer.
# Ne modifie rien. Usage : fish tests/collect-report.fish [notes libres...]

set -g out ~/lickintosh-plugin-report-(date +%Y%m%d-%H%M%S).md

function section
    echo >> $out
    echo "## $argv" >> $out
end
function run
    echo '```' >> $out
    echo "\$ $argv" >> $out
    eval $argv >> $out 2>&1
    echo '```' >> $out
end

echo "# Rapport lickintosh-plugin" > $out
echo "Date : "(date -Is) >> $out
if test (count $argv) -gt 0
    echo "Notes : $argv" >> $out
end

section "Hyprland"
run hyprctl version
run hyprctl plugin list

section "Options de flou"
for o in decoration:blur:enabled decoration:blur:variant decoration:blur:new_optimizations decoration:blur:xray
    run hyprctl getoption $o
end

section "Moniteurs"
run "hyprctl monitors -j | string collect"

section "Dépôt du plugin"
if test -d .git
    run "git log -3 --format='%h %an %ad %s' --date=short"
    run "git status --short"
end

section "Processus Hyprland"
set -l pid (pgrep -x Hyprland | head -n1)
if test -n "$pid"
    run "echo pid=$pid fd="(count /proc/$pid/fd/*)
    run "grep -E 'VmRSS|VmHWM|Threads' /proc/$pid/status"
else
    echo "Hyprland introuvable" >> $out
end

section "Journal Hyprland (erreurs et plugin, 80 dernières lignes)"
set -l log "$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE/hyprland.log"
if test -n "$HYPRLAND_INSTANCE_SIGNATURE" -a -f "$log"
    run "grep -iE 'error|warn|plugin|crash|egl|dmabuf' \"$log\" | tail -n 80"
else
    echo "journal non trouvé : $log" >> $out
end

section "Rapports de plantage"
set -l crashes ~/.cache/hyprland/hyprlandCrashReport*.txt
if test (count $crashes) -gt 0
    set crashes (ls -t $crashes | head -n 3)
end
if test (count $crashes) -gt 0
    for c in $crashes
        echo "### $c" >> $out
        run "head -n 60 $c"
    end
else
    echo "aucun" >> $out
end

section "GPU"
if command -q eglinfo
    run "eglinfo -B 2>&1 | head -n 25"
end
if command -q lspci
    run "lspci | grep -iE 'vga|3d|display'"
end

echo "Rapport écrit : $out"
