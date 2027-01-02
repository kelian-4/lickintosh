pragma Singleton
pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Io

Singleton {
    id: root

    reloadableId: "calendarState"

    readonly property bool available: true
    readonly property string path: Quickshell.env("HOME") + "/.config/lickintosh/calendar.json"

    property var stored: []
    property var external: []
    property var upcoming: []
    property var events: []

    property double now: Date.now()
    readonly property var soon: {
        var limit = root.now + 600000
        var found = root.upcoming.filter(function(e) {
            var d = new Date(e.at)
            return e.at >= root.now - 60000 && e.at <= limit && (d.getHours() !== 0 || d.getMinutes() !== 0)
        })
        found.sort(function(a, b) { return a.at - b.at })
        return found.length > 0 ? found[0] : null
    }
    readonly property string soonText: {
        if (!root.soon) return ""
        var minutes = Math.max(0, Math.ceil((root.soon.at - root.now) / 60000))
        return minutes === 0 ? I18n.tr("Maintenant") : I18n.tr("%1 min").replace("%1", minutes)
    }

    Timer {
        interval: 15000
        running: root.upcoming.length > 0
        repeat: true
        triggeredOnStart: true
        onTriggered: root.now = Date.now()
    }

    function add(title, date) {
        root._load()
        var list = root.stored.slice()
        list.push({ id: "ev_" + Date.now(), title: title, at: date.getTime() })
        root._save(list)
    }

    function remove(id) {
        root._save(root.stored.filter(function(e) { return e.id !== id }))
    }

    function refresh() {
        _external.running = true
        root._rebuild()
    }

    function _save(list) {
        list.sort(function(a, b) { return a.at - b.at })
        root.stored = list
        _file.setText(JSON.stringify(list, null, 2))
        root._rebuild()
    }

    function _rebuild() {
        var now = new Date()
        var today = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime()
        root.upcoming = root.stored.filter(function(e) { return e.at >= today })
        var own = root.upcoming.filter(function(e) { return e.at < today + 3 * 86400000 }).map(function(e) {
            var d = new Date(e.at)
            return { time: Qt.formatDateTime(d, e.at < today + 86400000 ? "HH:mm" : "ddd HH:mm"), title: e.title }
        })
        root.events = own.concat(root.external).slice(0, 6)
    }

    function _load() {
        try {
            var data = JSON.parse(_file.text())
            root.stored = Array.isArray(data) ? data : []
        } catch (e) {
            root.stored = []
        }
    }

    Component.onCompleted: {
        root._load()
        root.refresh()
    }

    FileView {
        id: _file
        path: root.path
        watchChanges: true
        blockLoading: true
        blockWrites: true
        printErrors: false
        onFileChanged: reload()
        onLoaded: {
            root._load()
            root._rebuild()
        }
    }

    Process {
        id: _external
        command: ["sh", "-c", "command -v khal >/dev/null 2>&1 && khal list today 3d 2>/dev/null"]
        stdout: StdioCollector {
            onStreamFinished: {
                var result = []
                var lines = text.split("\n")
                for (var i = 0; i < lines.length; i++) {
                    var m = lines[i].trim().match(/^(\d{1,2}:\d{2}(?:-\d{1,2}:\d{2})?)\s+(.+)$/)
                    if (m) result.push({ time: m[1], title: m[2] })
                }
                root.external = result
                root._rebuild()
            }
        }
    }

    Timer {
        interval: 5 * 60 * 1000
        running: true
        repeat: true
        onTriggered: root.refresh()
    }
}
