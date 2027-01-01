pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

Singleton {
    id: root

    readonly property var colorNames: ({
        "#0088ff": "blue", "#cb30e0": "purple", "#ff2d55": "pink", "#ff383c": "red",
        "#ff8d28": "orange", "#ffcc00": "yellow", "#34c759": "green", "#8e8e93": "gray"
    })
    readonly property string wanted: ShellConfig.options.appearance.tintedIcons
        ? (root.colorNames[ShellConfig.options.appearance.accentOverride] || "blue") + " " + (Theme.isLight ? "light" : "dark")
        : ""
    readonly property string style: ShellConfig.options.appearance.iconStyle === "dark" ? "dark"
        : ShellConfig.options.appearance.iconStyle === "clear" ? (Theme.isLight ? "clear-light" : "clear-dark")
        : ShellConfig.options.appearance.iconStyle === "auto" && !Theme.isLight ? "dark"
        : ""
    readonly property string request: root.wanted !== "" ? root.wanted : root.style

    property var loaded: ({ directory: "", extension: ".svg", names: ({}) })

    onRequestChanged: root._apply()
    Component.onCompleted: root._apply()

    function path(name) {
        var set = root.loaded
        return set.directory !== "" && set.names[name] === true ? "file://" + set.directory + "/" + name + set.extension : ""
    }

    function _apply() {
        if (root.request === "") {
            root.loaded = { directory: "", extension: ".svg", names: ({}) }
        } else if (!selector.running) {
            selector.applied = root.request
            selector.command = root.wanted !== ""
                ? ["python3", Quickshell.shellDir + "/tools/tinted-icons.py", "select"].concat(root.wanted.split(" "))
                : ["sh", "-c", "d=\"${LICKINTOSH_DATA:-$HOME/.local/share/lickintosh}/appearance/$1\"; [ -d \"$d\" ] || exit 1; echo \"$d\"; ls \"$d\" | sed -n 's/\\.png$//p'", "sh", root.style]
            selector.running = true
        }
    }

    Process {
        id: selector
        property string applied: ""
        stdout: StdioCollector {
            onStreamFinished: {
                var lines = this.text.split("\n").filter(l => l !== "")
                if (selector.applied !== root.request)
                    return
                if (lines.length < 2) {
                    root.loaded = { directory: "", extension: ".svg", names: ({}) }
                    return
                }
                var set = {}
                for (var i = 1; i < lines.length; i++)
                    set[lines[i]] = true
                root.loaded = { directory: lines[0], extension: root.wanted !== "" ? ".svg" : ".png", names: set }
            }
        }
        onExited: if (selector.applied !== root.request) Qt.callLater(root._apply)
    }
}
