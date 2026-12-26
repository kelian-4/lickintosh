pragma Singleton
pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Io
import "EmojiData.js" as Data

Singleton {
    id: root

    readonly property var all: Data.list()
    readonly property string cacheDir: Quickshell.env("HOME") + "/.cache/lickintosh/emojis"
    readonly property string cdnBase: "https://cdn.jsdelivr.net/npm/emoji-datasource-apple@15.1.2/img/apple/64/"
    property var cachedMap: ({})
    property int cacheRev: 0

    function search(query, limit) {
        var q = String(query || "").trim().toLowerCase()
        var max = limit && limit > 0 ? limit : 60
        var out = []
        var src = root.all
        for (var i = 0; i < src.length && out.length < max; i++) {
            var row = src[i]
            if (q === "" || row[1].indexOf(q) !== -1 || row[2].indexOf(q) !== -1) {
                out.push(row)
            }
        }
        return out
    }

    function codeKey(emoji) {
        if (!emoji || emoji === "") return ""
        var codes = []
        var s = String(emoji)
        for (var i = 0; i < s.length; i++) {
            var hi = s.charCodeAt(i)
            var cp = hi
            if (hi >= 0xD800 && hi <= 0xDBFF && i + 1 < s.length) {
                var lo = s.charCodeAt(i + 1)
                if (lo >= 0xDC00 && lo <= 0xDFFF) {
                    cp = ((hi - 0xD800) << 10) + (lo - 0xDC00) + 0x10000
                    i++
                }
            }
            codes.push(cp.toString(16))
        }
        return codes.join("-")
    }

    function cdnUrl(emoji) {
        var key = root.codeKey(emoji)
        if (key === "") return ""
        var rev = root.cacheRev
        if (rev >= 0 && root.cachedMap[key + ".png"]) {
            return "file://" + root.cacheDir + "/" + key + ".png"
        }
        return root.cdnBase + key + ".png"
    }

    function prefetchMissing() {
        if (_fetchProc.running) return
        var missing = []
        var seen = {}
        var src = root.all
        for (var i = 0; i < src.length; i++) {
            var key = root.codeKey(src[i][0])
            if (key === "" || seen[key]) continue
            seen[key] = true
            if (!root.cachedMap[key + ".png"]) missing.push(key)
        }
        if (missing.length === 0) return
        var listStr = missing.join("\n")
        _fetchProc.command = [
            "sh", "-c",
            'dir="$1"; base="$2"; keys="$3"; mkdir -p "$dir"; ' +
            'command -v curl >/dev/null 2>&1 || exit 0; ' +
            'printf "%s\\n" "$keys" | xargs -P 12 -I{} sh -c ' +
            '\'f="$1/$3.png"; if [ ! -s "$f" ]; then if curl -fsSL --max-time 6 "$2$3.png" -o "$f.tmp" && [ -s "$f.tmp" ]; then mv -f "$f.tmp" "$f"; else rm -f "$f.tmp"; fi; fi\' ' +
            'sh "$dir" "$base" {}',
            "sh", root.cacheDir, root.cdnBase, listStr
        ]
        _fetchProc.running = true
    }

    Process {
        id: _scanProc
        running: true
        command: ["sh", "-c", 'mkdir -p "$1"; ls -1 "$1" 2>/dev/null', "sh", root.cacheDir]
        stdout: StdioCollector {
            onStreamFinished: {
                var m = {}
                var lines = text.split("\n")
                for (var i = 0; i < lines.length; i++) {
                    var f = lines[i].trim()
                    if (f !== "" && f.endsWith(".png")) m[f] = true
                }
                root.cachedMap = m
                root.cacheRev = root.cacheRev + 1
                root.prefetchMissing()
            }
        }
    }

    Process {
        id: _fetchProc
        onExited: {
            if (!_rescanProc.running) _rescanProc.running = true
        }
    }

    Process {
        id: _rescanProc
        command: ["sh", "-c", 'ls -1 "$1" 2>/dev/null', "sh", root.cacheDir]
        stdout: StdioCollector {
            onStreamFinished: {
                var m = {}
                var lines = text.split("\n")
                for (var i = 0; i < lines.length; i++) {
                    var f = lines[i].trim()
                    if (f !== "" && f.endsWith(".png")) m[f] = true
                }
                root.cachedMap = m
                root.cacheRev = root.cacheRev + 1
            }
        }
    }
}
