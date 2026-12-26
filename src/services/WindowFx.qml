pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io

Singleton {
    id: root

    property bool enabled: true
    property var rectProvider: null
    property int openDuration: 520
    readonly property string fxdPath: (Quickshell.env("LICKINTOSH_DATA") || (Quickshell.env("HOME") + "/.local/share/lickintosh")) + "/bin/lickintosh-fxd"
    readonly property string shaderDir: Quickshell.shellDir + "/assets/shaders/windowfx"
    property bool _running: false

    readonly property var effects: ({
        genie: { vert: "genie", frag: "genie", cols: "24", rows: "32", duration: root.openDuration, icon: true },
        scale: { vert: "scale", frag: "genie", cols: "24", rows: "32", duration: root.openDuration, icon: true },
        paper: { vert: "paper", frag: "paper", cols: "48", rows: "48", duration: 900 },
        burn: { vert: "full", frag: "burn", cols: "1", rows: "1", duration: 1100 },
        drop: { vert: "full", frag: "drop", cols: "1", rows: "1", duration: 1000 },
        shatter: { vert: "shatter", frag: "shatter", cols: "15", rows: "11", duration: 1000 }
    })
    readonly property var effect: ShellConfig.options.appearance.reduceMotion ? undefined : root.effects[ShellConfig.options.appearance.windowAnimation]
    readonly property bool closeHooked: root.enabled && root._running && root.effect !== undefined
    onCloseHookedChanged: root._flagClose()
    Component.onCompleted: root._flagClose()

    property var launches: ({})
    property var _closing: ({})
    property var _minimizing: ({})
    property var _queue: []

    function _num(v) { return Math.round(v * 100) / 100 }

    function _later(ms, fn) {
        root._queue.push({ at: Date.now() + ms, fn: fn })
        queueTimer.start()
    }

    function _flagClose() {
        Quickshell.execDetached(["sh", "-c", (root.closeHooked ? "touch" : "rm -f") + " \"$XDG_RUNTIME_DIR/lickintosh-close-fx\""])
    }

    function _play(verb, address, key) {
        var e = root.effect
        if (!e || !root._running)
            return false
        var cmd = [verb, address, root.shaderDir + "/" + e.vert + ".vert", root.shaderDir + "/" + e.frag + ".frag", e.cols, e.rows, String(e.duration), 8000, 8000, 8000, 8000]
        if (e.icon) {
            var r = root.rectProvider ? root.rectProvider(key) : null
            if (!r)
                return false
            cmd.push(root._num(r.x), root._num(r.y), root._num(r.w), root._num(r.h))
        }
        fxd.write(cmd.join("\t") + "\n")
        return true
    }

    function _window(address) {
        return Hyprland.toplevels.values.find(t => "0x" + t.address === address)
    }

    function _dispatchClose(address) {
        Hyprland.dispatch('hl.dsp.window.close({ window = "address:' + address + '" })')
    }

    function _noAnim(address, value) {
        Hyprland.dispatch('hl.dsp.window.set_prop({ prop = "no_anim", value = "' + value + '", window = "address:' + address + '" })')
    }

    function close(address) {
        if (root._closing[address])
            return
        var w = root._window(address)
        var key = w && w.wayland ? w.wayland.appId.toLowerCase() : ""
        var token = { at: Date.now() }
        if (!w || !root._play("fxr", address, key)) {
            root._dispatchClose(address)
            return
        }
        root._closing[address] = token
        root._later(root.effect.duration + 1500, function() {
            if (root._closing[address] === token)
                root._finishClose(address)
        })
    }

    function _finishClose(address) {
        var token = root._closing[address]
        if (!token || token.sent)
            return
        token.sent = true
        root._noAnim(address, "1")
        root._dispatchClose(address)
        root._later(700, function() {
            delete root._closing[address]
            fxd.write("release\t" + address + "\n")
            if (root._window(address))
                root._noAnim(address, "0")
        })
    }

    Connections {
        target: Hyprland
        function onRawEvent(event) {
            if (event.name === "custom" && event.data.startsWith("lickintosh-close:"))
                root.close(event.data.slice(17))
        }
    }

    function expectLaunch(key, names) {
        if (!root.enabled || key === "")
            return
        var l = Object.assign({}, root.launches)
        var stamp = Date.now()
        l[key] = { names: names.map(n => (n || "").toLowerCase()).filter(n => n.length >= 3), stamp: stamp }
        root.launches = l
        root._later(15000, function() { root._endLaunch(key, stamp) })
    }

    function _endLaunch(key, stamp) {
        if (!root.launches[key] || root.launches[key].stamp !== stamp)
            return
        var l = Object.assign({}, root.launches)
        delete l[key]
        root.launches = l
    }

    function _onOpened(f) {
        if (f.length < 3)
            return
        var appId = f[2].toLowerCase()
        var launched = ""
        for (var key in root.launches) {
            if (appId === "" || !root.launches[key].names.some(n => appId.indexOf(n) !== -1 || n.indexOf(appId) !== -1))
                continue
            launched = key
            root._endLaunch(key, root.launches[key].stamp)
            break
        }
        if (!root.effect)
            return
        if (!root.effect.icon)
            root._play("fx", f[1], appId)
        else if (launched !== "")
            root._play("fx", f[1], launched)
    }

    function _move(address, workspace, follow) {
        Hyprland.dispatch('hl.dsp.window.move({ workspace = ' + workspace + ', window = "address:' + address + '", follow = ' + follow + ' })')
    }

    function minimize(address, key, workspaceName) {
        if (root._minimizing[address])
            return
        var target = '"' + workspaceName + '"'
        if (!root._play("fxr", address, key)) {
            root._move(address, target, false)
            return
        }
        var token = { target: target }
        root._minimizing[address] = token
        root._later(root.effect.duration + 300, function() {
            if (root._minimizing[address] === token)
                root._finishMinimize(address)
        })
    }

    function _finishMinimize(address) {
        var token = root._minimizing[address]
        if (!token)
            return
        delete root._minimizing[address]
        root._move(address, token.target, false)
    }

    function restore(address, key, workspaceId) {
        if (!root._play("fx", address, key)) {
            root._move(address, workspaceId, true)
            return
        }
        root._later(30, function() { root._move(address, workspaceId, true) })
    }

    Timer {
        id: queueTimer
        interval: 16
        repeat: true
        onTriggered: {
            var now = Date.now()
            var due = root._queue.filter(q => q.at <= now)
            root._queue = root._queue.filter(q => q.at > now)
            due.forEach(q => q.fn())
            if (root._queue.length === 0)
                stop()
        }
    }

    Process {
        id: fxd
        command: [root.fxdPath, "--watch"]
        running: root.enabled
        stdinEnabled: true
        stdout: SplitParser {
            onRead: function(line) {
                var f = line.split("\t")
                if (f[0] === "opened")
                    root._onOpened(f)
                else if (f[0] === "finished" || f[0] === "failed") {
                    root._finishMinimize(f[1])
                    var token = root._closing[f[1]]
                    if (token && root.effect && Date.now() - token.at >= root.effect.duration * 0.8)
                        root._finishClose(f[1])
                }
            }
        }
        onExited: function(code) { root._running = false }
        onStarted: root._running = true
    }
}
