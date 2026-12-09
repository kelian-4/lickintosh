#!/usr/bin/env bash
set -uo pipefail

{
    LC_ALL=C stat -c '%N' /proc/[0-9]*/exe 2>/dev/null
    printf '@@\n'
    printf '%s\n' /proc/[0-9]*
} | awk '
BEGIN {
    excl = "^(ps|awk|bash|sh|sleep|grep|cut|nproc|readlink|basename|cat|sort|head|find|dirname|mktemp|stat|sample-processes\\.sh|find-app-icon\\.sh)$"
    section = 0
}

section == 0 {
    if ($0 == "@@") { section = 1; next }
    n = split($0, q, "\047")
    if (n >= 4) {
        pid = q[2]
        sub(/^\/proc\//, "", pid)
        sub(/\/exe$/, "", pid)
        name = q[4]
        sub(/ \(deleted\)$/, "", name)
        sub(/^.*\//, "", name)
        exe[pid] = name
    }
    next
}

{
    pid = $0
    sub(/^\/proc\//, "", pid)
    base = "/proc/" pid

    comm = ""
    if ((getline comm < (base "/comm")) <= 0) { close(base "/comm"); next }
    close(base "/comm")
    if (comm ~ excl) next

    s = ""
    if ((getline s < (base "/stat")) <= 0) { close(base "/stat"); next }
    close(base "/stat")
    sub(/^.*\) /, "", s)
    split(s, f, " ")
    ticks = f[12] + f[13]

    name = (pid in exe) ? exe[pid] : comm
    sub(/^\./, "", name)
    sub(/-wrapped$/, "", name)
    sub(/\.wrapped$/, "", name)
    if (name == "") name = "unknown"
    if (name ~ excl) next

    rss = 0
    swap = 0
    sf = base "/status"
    while ((getline line < sf) > 0) {
        if (line ~ /^VmRSS:/)  { split(line, a, " "); rss = a[2] }
        else if (line ~ /^VmSwap:/) { split(line, a, " "); swap = a[2] }
    }
    close(sf)

    if (rss > 40960) {
        pf = base "/smaps_rollup"
        pss = -1
        spss = 0
        while ((getline line < pf) > 0) {
            if (line ~ /^Pss:/)     { split(line, a, " "); pss = a[2] }
            else if (line ~ /^SwapPss:/) { split(line, a, " "); spss = a[2] }
        }
        close(pf)
        if (pss >= 0) { rss = pss; swap = spss }
    }

    cpu[name] += ticks
    mem[name] += rss
    sw[name] += swap
}

END {
    for (k in cpu) printf "%s;%d;%d;%d\n", k, cpu[k], mem[k], sw[k]
}
'
