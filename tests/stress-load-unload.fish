#!/usr/bin/env fish
# Charge et décharge le plugin N fois et vérifie que Hyprland reste stable.
# Usage : fish tests/stress-load-unload.fish /chemin/plugin.so [N=30]

if test (count $argv) -lt 1
    echo "usage : stress-load-unload.fish /chemin/plugin.so [N]"
    exit 2
end
set -l so $argv[1]
set -l n 30
if test (count $argv) -ge 2
    set n $argv[2]
end

set -l pid (pgrep -x Hyprland | head -n1)
if test -z "$pid"
    echo "FAIL  Hyprland introuvable"
    exit 1
end

set -l fd0 (count /proc/$pid/fd/*)
set -l rss0 (string match -r 'VmRSS:\s+(\d+)' < /proc/$pid/status)[2]
echo "début : pid=$pid fd=$fd0 rss=$rss0 kB"

for i in (seq $n)
    hyprctl plugin load $so >/dev/null 2>&1
    set -l l $status
    hyprctl plugin unload $so >/dev/null 2>&1
    set -l u $status
    if test $l -ne 0 -o $u -ne 0
        echo "FAIL  cycle $i : load=$l unload=$u"
        exit 1
    end
    if not test -d /proc/$pid; or grep -q '^State:.*Z' /proc/$pid/status
        echo "FAIL  Hyprland (pid $pid) a disparu au cycle $i"
        exit 1
    end
end

sleep 1
if not test -d /proc/$pid; or grep -q '^State:.*Z' /proc/$pid/status
    echo "FAIL  Hyprland (pid $pid) a disparu pendant ou juste après les cycles"
    exit 1
end

set -l fd1 (count /proc/$pid/fd/*)
set -l rss1 (string match -r 'VmRSS:\s+(\d+)' < /proc/$pid/status)[2]
echo "fin   : pid=$pid fd=$fd1 rss=$rss1 kB"

set -l dfd (math $fd1 - $fd0)
if test $dfd -gt 2 -o $dfd -lt -2
    echo "FAIL  descripteurs de fichiers : $fd0 -> $fd1"
    exit 1
end
echo "OK    $n cycles, Hyprland stable, descripteurs stables ($fd0 -> $fd1), RSS $rss0 -> $rss1 kB"
