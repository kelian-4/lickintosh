pragma Singleton

import Quickshell
import QtQuick

Singleton {
    id: root

    function open(path) {
        var cmd = ["quickshell", "-p", Quickshell.shellDir + "/finder.qml"]
        if (path && path.length > 0)
            cmd = ["env", "LICKINTOSH_FINDER_PATH=" + path].concat(cmd)
        Quickshell.execDetached(cmd)
    }

    function openTrash() {
        var base = Quickshell.env("XDG_DATA_HOME")
        if (!base || base === "")
            base = Quickshell.env("HOME") + "/.local/share"
        root.open(base + "/Trash/files")
    }
}
