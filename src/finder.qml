pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Qt.labs.folderlistmodel
import Quickshell
import Quickshell.Io
import qs.components
import qs.services

FloatingWindow {
    id: root

    visible: true
    title: I18n.tr("Finder")
    implicitWidth: 1000
    implicitHeight: 640
    minimumSize: Qt.size(940, 520)
    color: "transparent"

    readonly property string homeDir: Quickshell.env("HOME")
    readonly property string trashDir: (Quickshell.env("XDG_DATA_HOME") || (root.homeDir + "/.local/share")) + "/Trash/files"

    property var xdgDirs: ({})
    property string currentDir: Quickshell.env("LICKINTOSH_FINDER_PATH") || root.homeDir
    property var history: []
    property int historyIndex: -1
    readonly property bool canGoBack: root.historyIndex > 0
    readonly property bool canGoForward: root.historyIndex >= 0 && root.historyIndex < root.history.length - 1

    property string viewMode: "icons"
    property string sortBy: "name"
    property bool sortOpen: false
    property string searchQuery: ""
    property string selectedPath: ""
    property var entries: []
    property bool loadError: false

    property var tabs: []
    property int activeTab: -1
    property bool _loadingTab: false
    property string renamingPath: ""
    property string renameText: ""
    property var clipboardPaths: []
    property string clipboardMode: "copy"
    property bool _pastePending: false
    property string _pasteMode: "copy"
    property string _renameTargetPath: ""
    property bool contextOpen: false
    property real contextX: 0
    property real contextY: 0
    property string contextTarget: ""

    readonly property string currentFolderName: root.folderNameFor(root.currentDir)

    readonly property var sortOptions: [
        { key: "name", label: I18n.tr("Nom") },
        { key: "date", label: I18n.tr("Date de modification") },
        { key: "size", label: I18n.tr("Taille") },
        { key: "kind", label: I18n.tr("Type") }
    ]

    readonly property var contextItems: {
        var target = root.contextTarget
        var out = []
        if (target !== "") {
            var entry = root.entryByPath(target)
            out.push({ label: I18n.tr("Ouvrir"), icon: "notch/folder.svg", action: "open" })
            if (entry && entry.isDir)
                out.push({ label: I18n.tr("Ouvrir dans un nouvel onglet"), icon: "notch/plus-square.svg", action: "open-tab" })
            out.push({ divider: true })
            out.push({ label: I18n.tr("Renommer"), icon: "notch/edit-2.svg", action: "rename" })
            out.push({ label: I18n.tr("Copier"), icon: "notch/copy.svg", action: "copy" })
            out.push({ label: I18n.tr("Couper"), icon: "notch/file-minus.svg", action: "cut" })
            if (entry && entry.isDir && root.clipboardPaths.length > 0)
                out.push({ label: I18n.tr("Coller"), icon: "notch/clipboard.svg", action: "paste" })
            out.push({ divider: true })
            out.push({ label: I18n.tr("Placer dans la corbeille"), icon: "notch/trash.svg", action: "trash", danger: true })
        } else {
            out.push({ label: I18n.tr("Nouveau dossier"), icon: "notch/folder-plus.svg", action: "new-folder" })
            out.push({ label: I18n.tr("Coller"), icon: "notch/clipboard.svg", action: "paste", enabled: root.clipboardPaths.length > 0 })
        }
        return out
    }

    readonly property var sidebarSections: [
        {
            title: I18n.tr("Favoris"),
            items: [
                { key: "DESKTOP", label: I18n.tr("Bureau"), path: root.dirFor("DESKTOP", "Desktop"), icon: "user-desktop" },
                { key: "DOCUMENTS", label: I18n.tr("Documents"), path: root.dirFor("DOCUMENTS", "Documents"), icon: "folder-documents" },
                { key: "DOWNLOADS", label: I18n.tr("Téléchargements"), path: root.dirFor("DOWNLOADS", "Downloads"), icon: "folder-downloads" },
                { key: "PICTURES", label: I18n.tr("Images"), path: root.dirFor("PICTURES", "Pictures"), icon: "folder-pictures" },
                { key: "MUSIC", label: I18n.tr("Musique"), path: root.dirFor("MUSIC", "Music"), icon: "folder-music" },
                { key: "VIDEOS", label: I18n.tr("Vidéos"), path: root.dirFor("VIDEOS", "Videos"), icon: "folder-videos" }
            ]
        },
        {
            title: I18n.tr("Emplacements"),
            items: [
                { key: "HOME", label: I18n.tr("Maison"), path: root.homeDir, icon: "user-home" },
                { key: "ROOT", label: I18n.tr("Ordinateur"), path: "/", icon: "computer" },
                { key: "TRASH", label: I18n.tr("Corbeille"), path: root.trashDir, icon: "user-trash" }
            ]
        }
    ]

    function dirFor(key, fallback) {
        var value = root.xdgDirs[key]
        if (value && value !== "") return value
        return root.homeDir + "/" + fallback
    }

    function folderNameFor(path) {
        if (path === "/") return I18n.tr("Ordinateur")
        if (path === root.homeDir) return I18n.tr("Maison")
        if (path === root.trashDir) return I18n.tr("Corbeille")
        var parts = String(path).split("/").filter(function(p) { return p !== "" })
        return parts.length > 0 ? decodeURIComponent(parts[parts.length - 1]) : "/"
    }

    function sidebarIcon(name) {
        var path = IconResolver.byName(name)
        if (path !== "") return path
        if (name === "computer") return IconResolver.byName("computer")
        if (name === "user-home") return IconResolver.forFolder()
        return IconResolver.forFolder()
    }

    function formatDate(ms) {
        if (!ms) return ""
        var date = new Date(ms)
        return Qt.formatDateTime(date, "dd/MM/yyyy HH:mm")
    }

    function formatSize(size) {
        if (!size || size <= 0) return "--"
        return DesktopFiles.formatSize(size)
    }

    function extensionOf(name) {
        return name.indexOf(".") > 0 ? name.split(".").pop().toLowerCase() : ""
    }

    function sortEntries(list) {
        var mode = root.sortBy
        list.sort(function(a, b) {
            if (a.isDir !== b.isDir) return a.isDir ? -1 : 1
            if (mode === "date") return b.modified - a.modified || a.name.localeCompare(b.name)
            if (mode === "size") return b.size - a.size || a.name.localeCompare(b.name)
            if (mode === "kind") {
                var ka = a.isDir ? "" : root.extensionOf(a.name)
                var kb = b.isDir ? "" : root.extensionOf(b.name)
                return ka.localeCompare(kb) || a.name.localeCompare(b.name)
            }
            return a.name.localeCompare(b.name)
        })
        return list
    }

    function rebuild() {
        if (folderModel.status === FolderListModel.Error) {
            root.loadError = true
            root.entries = []
            return
        }
        root.loadError = false
        var query = root.searchQuery.trim().toLowerCase()
        var list = []
        for (var i = 0; i < folderModel.count; i++) {
            var name = String(folderModel.get(i, "fileName") || "")
            if (name === "" || name === "." || name === "..") continue
            if (query !== "" && name.toLowerCase().indexOf(query) === -1) continue
            var isDir = folderModel.get(i, "fileIsDir") === true
            var path = String(folderModel.get(i, "filePath") || (root.currentDir + "/" + name))
            var sizeValue = Number(folderModel.get(i, "fileSize") || 0)
            var modifiedValue = Number(folderModel.get(i, "fileModified") || 0)
            list.push({
                name: name,
                path: path,
                isDir: isDir,
                size: isNaN(sizeValue) ? 0 : sizeValue,
                modified: isNaN(modifiedValue) ? 0 : modifiedValue,
                icon: DesktopFiles.iconPathFor(name, isDir),
                thumbnail: !isDir && DesktopFiles.isImage(name)
            })
        }
        root.entries = root.sortEntries(list)
    }

    function applyFolder() {
        root.selectedPath = ""
        root.renamingPath = ""
        root.renameText = ""
        folderModel.folder = ""
        folderModel.folder = "file://" + root.currentDir
    }

    function saveActiveTab() {
        if (root._loadingTab || root.activeTab < 0 || root.activeTab >= root.tabs.length) return
        var list = root.tabs.slice()
        list[root.activeTab] = {
            path: root.currentDir,
            history: root.history.slice(),
            historyIndex: root.historyIndex,
            viewMode: root.viewMode,
            sortBy: root.sortBy,
            searchQuery: root.searchQuery
        }
        root.tabs = list
    }

    function loadTab(index) {
        if (index < 0 || index >= root.tabs.length) return
        root._loadingTab = true
        var tab = root.tabs[index]
        root.activeTab = index
        root.currentDir = tab.path
        root.history = (tab.history && tab.history.length > 0) ? tab.history.slice() : [tab.path]
        root.historyIndex = tab.historyIndex !== undefined ? tab.historyIndex : root.history.length - 1
        root.viewMode = tab.viewMode || "icons"
        root.sortBy = tab.sortBy || "name"
        root.searchQuery = tab.searchQuery || ""
        searchField.text = root.searchQuery
        root.sortOpen = false
        root._loadingTab = false
        root.applyFolder()
        root.rebuild()
    }

    function selectTab(index) {
        if (index === root.activeTab) return
        root.saveActiveTab()
        root.loadTab(index)
    }

    function addTab(path) {
        root.saveActiveTab()
        var dir = path || root.currentDir
        var list = root.tabs.slice()
        list.push({
            path: dir,
            history: [dir],
            historyIndex: 0,
            viewMode: root.viewMode,
            sortBy: root.sortBy,
            searchQuery: ""
        })
        root.tabs = list
        root.loadTab(list.length - 1)
    }

    function closeTab(index) {
        if (root.tabs.length <= 1) {
            Qt.quit()
            return
        }
        root.saveActiveTab()
        var list = root.tabs.slice()
        list.splice(index, 1)
        var active = root.activeTab
        if (index < active) active -= 1
        else if (index === active) active = Math.min(index, list.length - 1)
        root.tabs = list
        root.loadTab(active)
    }

    function setViewMode(mode) {
        if (root.viewMode === mode) return
        root.viewMode = mode
        root.saveActiveTab()
    }

    function setSortBy(key) {
        root.sortBy = key
        root.sortOpen = false
        root.saveActiveTab()
    }

    function openDir(path) {
        if (!path) return
        if (path.length > 1 && path.charAt(path.length - 1) === "/") path = path.slice(0, -1)
        if (path === root.currentDir) return
        var hist = root.history.slice(0, root.historyIndex + 1)
        hist.push(path)
        root.history = hist
        root.historyIndex = hist.length - 1
        root.currentDir = path
        root._loadingTab = true
        searchField.text = ""
        root._loadingTab = false
        root.searchQuery = ""
        root.sortOpen = false
        root.applyFolder()
        root.saveActiveTab()
    }

    function goBack() {
        if (!root.canGoBack) return
        root.historyIndex -= 1
        root.currentDir = root.history[root.historyIndex]
        root._loadingTab = true
        searchField.text = ""
        root._loadingTab = false
        root.searchQuery = ""
        root.applyFolder()
        root.saveActiveTab()
    }

    function goForward() {
        if (!root.canGoForward) return
        root.historyIndex += 1
        root.currentDir = root.history[root.historyIndex]
        root._loadingTab = true
        searchField.text = ""
        root._loadingTab = false
        root.searchQuery = ""
        root.applyFolder()
        root.saveActiveTab()
    }

    function refresh() {
        root.applyFolder()
    }

    function entryByPath(path) {
        for (var i = 0; i < root.entries.length; i++) {
            if (root.entries[i].path === path) return root.entries[i]
        }
        return null
    }

    function openEntry(entry) {
        if (entry.isDir) root.openDir(entry.path)
        else DesktopFiles.open(entry.path, entry.name)
    }

    function newFolder() {
        if (createProc.running) return
        var base = I18n.tr("nouveau dossier")
        var script = 'd="$1/$2"; n=2; while [ -e "$d" ]; do d="$1/$2 $n"; n=$((n+1)); done; mkdir -- "$d" && printf "%s" "$d"'
        createProc.command = ["sh", "-c", script, "sh", root.currentDir, base]
        createProc.running = true
    }

    function startRename() {
        if (root.selectedPath === "") return
        var entry = root.entryByPath(root.selectedPath)
        if (!entry) return
        root.renameText = entry.name
        root.renamingPath = entry.path
    }

    function cancelRename() {
        root.renamingPath = ""
        root.renameText = ""
    }

    function commitRename() {
        if (root.renamingPath === "") return
        var oldPath = root.renamingPath
        var newName = String(root.renameText).trim()
        root.cancelRename()
        if (newName === "" || newName === "." || newName === ".." || newName.indexOf("/") >= 0) return
        var dir = oldPath.slice(0, oldPath.lastIndexOf("/") + 1)
        var newPath = dir + newName
        if (newPath === oldPath) return
        root._renameTargetPath = newPath
        renameProc.command = ["sh", "-c", '[ -e "$2" ] && exit 1; mv -n -- "$1" "$2"', "sh", oldPath, newPath]
        renameProc.running = true
    }

    function copySelected() {
        if (root.selectedPath === "") return
        root.clipboardPaths = [root.selectedPath]
        root.clipboardMode = "copy"
    }

    function cutSelected() {
        if (root.selectedPath === "") return
        root.clipboardPaths = [root.selectedPath]
        root.clipboardMode = "move"
    }

    function runTransfer(mode, paths, targetDir) {
        if (!paths || paths.length === 0 || !targetDir || transferProc.running) return false
        var label = I18n.tr("copie")
        var script = 'mode="$1"; target="$2"; label="$3"; shift 3; ' +
            'for src in "$@"; do [ -e "$src" ] || continue; ' +
            'if [ "$mode" = "move" ]; then case "$target" in "$src"/*) continue;; esac; [ "$(dirname -- "$src")" = "$target" ] && continue; fi; ' +
            'base=$(basename -- "$src"); dest="$target/$base"; ' +
            'if [ -e "$dest" ]; then dest="$target/$base $label"; n=2; while [ -e "$dest" ]; do dest="$target/$base $label $n"; n=$((n+1)); done; fi; ' +
            'if [ "$mode" = "move" ]; then mv -- "$src" "$dest" || true; else cp -a -- "$src" "$dest" || true; fi; done'
        transferProc.command = ["sh", "-c", script, "sh", mode, targetDir, label].concat(paths)
        transferProc.running = true
        return true
    }

    function pasteClipboardTo(targetDir) {
        if (root.clipboardPaths.length === 0) return
        var mode = root.clipboardMode === "move" ? "move" : "copy"
        if (root.runTransfer(mode, root.clipboardPaths.slice(), targetDir)) {
            root._pasteMode = mode
            root._pastePending = true
        }
    }

    function pasteClipboard() {
        root.pasteClipboardTo(root.currentDir)
    }

    function openContext(path, x, y) {
        root.sortOpen = false
        root.contextTarget = path
        root.contextX = x
        root.contextY = y
        root.contextOpen = true
    }

    function closeContext() {
        root.contextOpen = false
    }

    function handleContextAction(action) {
        var target = root.contextTarget
        root.contextOpen = false
        if (action === "open") {
            var entry = root.entryByPath(target)
            if (entry) root.openEntry(entry)
        } else if (action === "open-tab") {
            root.addTab(target)
        } else if (action === "rename") {
            root.selectedPath = target
            root.startRename()
        } else if (action === "copy") {
            root.selectedPath = target
            root.copySelected()
        } else if (action === "cut") {
            root.selectedPath = target
            root.cutSelected()
        } else if (action === "paste") {
            root.pasteClipboardTo(target !== "" ? target : root.currentDir)
        } else if (action === "trash") {
            if (target !== "") root.trashPaths([target])
        } else if (action === "new-folder") {
            root.newFolder()
        }
    }

    function trashPaths(paths) {
        if (!paths || paths.length === 0 || trashProc.running) return
        var script = 'trash="$1"; shift; for p in "$@"; do [ -e "$p" ] || continue; ' +
            'case "$p" in "$trash"/*) rm -rf -- "$p" || true;; *) gio trash -- "$p" 2>/dev/null || trash-put -- "$p" 2>/dev/null || true;; esac; done'
        trashProc.command = ["sh", "-c", script, "sh", root.trashDir].concat(paths)
        trashProc.running = true
    }

    function trashSelected() {
        if (root.selectedPath === "") return
        root.trashPaths([root.selectedPath])
    }

    function decodeUrl(url) {
        var s = String(url || "")
        if (s.indexOf("file://") !== 0) return ""
        return decodeURIComponent(s.substring(7))
    }

    function isPathText(text) {
        var s = String(text || "").trim()
        if (s === "") return false
        var first = s.split("\n")[0].trim()
        return first.charAt(0) === "/"
    }

    function handleDropText(text, targetDir) {
        var raw = String(text || "").split("\n")
        var paths = []
        for (var i = 0; i < raw.length; i++) {
            var p = raw[i].trim()
            if (p.charAt(0) === "/") paths.push(p)
        }
        if (paths.length === 0) return
        if (targetDir === root.trashDir) root.trashPaths(paths)
        else root.runTransfer("move", paths, targetDir)
    }

    function handleDropUrls(urls, targetDir) {
        if (!urls || urls.length === 0) return
        var paths = []
        for (var i = 0; i < urls.length; i++) {
            var p = root.decodeUrl(urls[i])
            if (p !== "") paths.push(p)
        }
        if (paths.length === 0) return
        if (targetDir === root.trashDir) root.trashPaths(paths)
        else root.runTransfer("copy", paths, targetDir)
    }

    Connections {
        target: Quickshell
        function onReloadCompleted() { Quickshell.watchFiles = false }
    }

    Component.onCompleted: {
        Quickshell.watchFiles = false
        Theme.applyToCompositor = false
        root.history = [root.currentDir]
        root.historyIndex = 0
        root.tabs = [{
            path: root.currentDir,
            history: [root.currentDir],
            historyIndex: 0,
            viewMode: root.viewMode,
            sortBy: root.sortBy,
            searchQuery: ""
        }]
        root.activeTab = 0
        xdgProc.running = true
        root.applyFolder()
    }

    onClosed: Qt.quit()

    onSortByChanged: {
        root.rebuild()
        if (!root._loadingTab) root.saveActiveTab()
    }

    Process {
        id: xdgProc
        running: false
        command: ["sh", "-c", 'for k in DESKTOP DOCUMENTS DOWNLOADS MUSIC PICTURES VIDEOS; do printf "%s\\t%s\\n" "$k" "$(xdg-user-dir "$k" 2>/dev/null)"; done']
        stdout: StdioCollector {
            onStreamFinished: {
                var dirs = {}
                var lines = text.split("\n")
                for (var i = 0; i < lines.length; i++) {
                    var parts = lines[i].split("\t")
                    if (parts.length >= 2 && parts[0] !== "" && parts[1].trim() !== "")
                        dirs[parts[0]] = parts[1].trim()
                }
                root.xdgDirs = dirs
            }
        }
    }

    FolderListModel {
        id: folderModel
        showDirs: true
        showFiles: true
        showDirsFirst: true
        showHidden: false
        showDotAndDotDot: false
        sortField: FolderListModel.Name
        sortReversed: false
        folder: ""
        onCountChanged: root.rebuild()
        onStatusChanged: root.rebuild()
        onFolderChanged: root.rebuild()
    }

    Process {
        id: createProc
        stdout: StdioCollector {
            onStreamFinished: {
                var created = text.trim()
                root.refresh()
                if (created !== "") root.selectedPath = created
            }
        }
    }

    Process {
        id: renameProc
        onExited: function(exitCode) {
            root.refresh()
            if (exitCode === 0) root.selectedPath = root._renameTargetPath
        }
    }

    Process {
        id: transferProc
        onExited: {
            if (root._pastePending) {
                if (root._pasteMode === "move") {
                    root.clipboardPaths = []
                    root.clipboardMode = "copy"
                }
                root._pastePending = false
            }
            root.refresh()
        }
    }

    Process {
        id: trashProc
        onExited: {
            if (root.clipboardMode === "move") {
                root.clipboardPaths = []
                root.clipboardMode = "copy"
            }
            root.refresh()
        }
    }

    Shortcut {
        sequence: "Ctrl+T"
        onActivated: root.addTab()
    }

    Shortcut {
        sequence: "Ctrl+W"
        enabled: root.tabs.length > 1
        onActivated: root.closeTab(root.activeTab)
    }

    Shortcut {
        sequence: "Ctrl+C"
        enabled: !searchField.activeFocus && root.renamingPath === ""
        onActivated: root.copySelected()
    }

    Shortcut {
        sequence: "Ctrl+X"
        enabled: !searchField.activeFocus && root.renamingPath === ""
        onActivated: root.cutSelected()
    }

    Shortcut {
        sequence: "Ctrl+V"
        enabled: !searchField.activeFocus && root.renamingPath === ""
        onActivated: root.pasteClipboard()
    }

    Shortcut {
        sequence: "Delete"
        enabled: !searchField.activeFocus && root.renamingPath === ""
        onActivated: root.trashSelected()
    }

    Shortcut {
        sequence: "F2"
        enabled: !searchField.activeFocus && root.renamingPath === ""
        onActivated: root.startRename()
    }

    Shortcut {
        sequence: "Escape"
        enabled: root.contextOpen
        onActivated: root.closeContext()
    }

    Rectangle {
        id: windowCard
        anchors.fill: parent
        radius: 14
        color: Theme.window
        border.width: 1
        border.color: Theme.panelRim
        clip: true

        RowLayout {
            anchors.fill: parent
            anchors.margins: 8
            spacing: 0

            Rectangle {
                id: sidebar
                Layout.preferredWidth: 214
                Layout.fillHeight: true
                radius: 12
                color: Theme.panel
                border.width: 1
                border.color: Theme.panelRim
                clip: true

                ColumnLayout {
                    anchors.fill: parent
                    spacing: 0

                    Item {
                        id: titleRow
                        Layout.fillWidth: true
                        Layout.preferredHeight: 52
                        Layout.topMargin: 4

                        MouseArea {
                            anchors.fill: parent
                            acceptedButtons: Qt.LeftButton
                            onPressed: function(mouse) { root.startSystemMove() }
                        }

                        Row {
                            x: 14
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 8

                            Rectangle {
                                width: 13
                                height: 13
                                radius: 7
                                color: "#FF5F57"

                                CFVI {
                                    anchors.centerIn: parent
                                    icon: "x-bold.svg"
                                    size: 8
                                    visible: closeArea.containsMouse
                                    color: "#801A0000"
                                }

                                MouseArea {
                                    id: closeArea
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: Qt.quit()
                                }
                            }

                            Rectangle {
                                width: 13
                                height: 13
                                radius: 7
                                color: "#FEBC2E"

                                CFVI {
                                    anchors.centerIn: parent
                                    icon: "windows/minimize.svg"
                                    size: 8
                                    visible: minArea.containsMouse
                                    color: "#80663D00"
                                }

                                MouseArea {
                                    id: minArea
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: root.minimized = true
                                }
                            }

                            Rectangle {
                                width: 13
                                height: 13
                                radius: 7
                                color: "#28C840"

                                CFVI {
                                    anchors.centerIn: parent
                                    icon: "windows/maximize.svg"
                                    size: 7
                                    visible: maxArea.containsMouse
                                    color: "#80006B0E"
                                }

                                MouseArea {
                                    id: maxArea
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: Quickshell.execDetached(["hyprctl", "dispatch", "hl.dsp.window.fullscreen({ mode = \"maximized\", action = \"toggle\" })"])
                                }
                            }
                        }

                        Text {
                            x: 84
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - 94
                            text: I18n.tr("Finder")
                            elide: Text.ElideRight
                            color: Theme.textSecondary
                            font.pixelSize: 13
                            font.weight: Font.DemiBold
                            font.family: "SF Pro Text"
                            renderType: Text.NativeRendering
                        }
                    }

                    Flickable {
                        id: sidebarFlick
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        Layout.topMargin: 4
                        contentWidth: width
                        contentHeight: sidebarColumn.implicitHeight + 16
                        clip: true
                        boundsBehavior: Flickable.StopAtBounds

                        Column {
                            id: sidebarColumn
                            x: 8
                            width: sidebarFlick.width - 16
                            spacing: 2

                            Repeater {
                                model: root.sidebarSections

                                Column {
                                    id: sectionColumn
                                    required property var modelData
                                    required property int index
                                    width: sidebarColumn.width
                                    spacing: 2

                                    Text {
                                        x: 10
                                        topPadding: 12
                                        bottomPadding: 4
                                        text: sectionColumn.modelData.title
                                        color: Theme.textSecondary
                                        font.pixelSize: 11
                                        font.weight: Font.Bold
                                        font.family: "SF Pro Text"
                                        renderType: Text.NativeRendering
                                    }

                                    Repeater {
                                        model: sectionColumn.modelData.items

                                        Rectangle {
                                            id: sideRow
                                            required property var modelData
                                            width: sectionColumn.width
                                            height: 32
                                            radius: 8
                                            readonly property bool active: root.currentDir === sideRow.modelData.path
                                            color: (sideDrop.containsDrag && sideRow.modelData.path !== root.currentDir) ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.34) : (sideRow.active ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.22) : (sideMouse.containsMouse ? Theme.fillHover : "transparent"))

                                            RowLayout {
                                                anchors.fill: parent
                                                anchors.leftMargin: 9
                                                anchors.rightMargin: 9
                                                spacing: 9

                                                Image {
                                                    Layout.preferredWidth: 18
                                                    Layout.preferredHeight: 18
                                                    source: root.sidebarIcon(sideRow.modelData.icon)
                                                    sourceSize: Qt.size(36, 36)
                                                    fillMode: Image.PreserveAspectFit
                                                    asynchronous: true
                                                }

                                                Text {
                                                    Layout.fillWidth: true
                                                    text: sideRow.modelData.label
                                                    elide: Text.ElideRight
                                                    color: Theme.textPrimary
                                                    font.pixelSize: 13
                                                    font.weight: sideRow.active ? Font.DemiBold : Font.Normal
                                                    font.family: "SF Pro Text"
                                                    renderType: Text.NativeRendering
                                                }
                                            }

                                            MouseArea {
                                                id: sideMouse
                                                anchors.fill: parent
                                                hoverEnabled: true
                                                cursorShape: Qt.PointingHandCursor
                                                onClicked: root.openDir(sideRow.modelData.path)
                                            }

                                            DropArea {
                                                id: sideDrop
                                                anchors.fill: parent
                                                keys: ["text/plain", "text/uri-list"]
                                                onEntered: function(drag) {
                                                    if (sideRow.modelData.path === root.currentDir) {
                                                        drag.accepted = false
                                                        return
                                                    }
                                                    if (drag.hasUrls) drag.accepted = true
                                                    else drag.accepted = drag.hasText && root.isPathText(drag.text)
                                                }
                                                onDropped: function(drop) {
                                                    if (sideRow.modelData.path === root.currentDir) return
                                                    if (drop.hasUrls) {
                                                        drop.accept(sideRow.modelData.path === root.trashDir ? Qt.MoveAction : Qt.CopyAction)
                                                        root.handleDropUrls(drop.urls, sideRow.modelData.path)
                                                    } else if (drop.hasText && root.isPathText(drop.text)) {
                                                        drop.accept(Qt.MoveAction)
                                                        root.handleDropText(drop.text, sideRow.modelData.path)
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            Rectangle {
                id: content
                Layout.fillWidth: true
                Layout.fillHeight: true
                color: "transparent"

                ColumnLayout {
                    anchors.fill: parent
                    spacing: 0

                    Item {
                        id: tabBar
                        Layout.fillWidth: true
                        Layout.preferredHeight: 34

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 12
                            spacing: 4

                            Flickable {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                contentWidth: tabRow.width
                                contentHeight: height
                                clip: true
                                boundsBehavior: Flickable.StopAtBounds

                                Row {
                                    id: tabRow
                                    height: 34
                                    spacing: 4

                                    Repeater {
                                        model: root.tabs

                                        Rectangle {
                                            id: tabPill
                                            required property var modelData
                                            required property int index
                                            readonly property bool active: tabPill.index === root.activeTab
                                            y: (tabRow.height - height) / 2
                                            width: Math.min(240, Math.max(150, tabLabel.implicitWidth + 84))
                                            height: 26
                                            radius: 7
                                            color: tabPill.active ? Theme.fillControl : (tabMouse.containsMouse ? Theme.fillHover : "transparent")

                                            MouseArea {
                                                id: tabMouse
                                                anchors.fill: parent
                                                hoverEnabled: true
                                                cursorShape: Qt.PointingHandCursor
                                                onClicked: root.selectTab(tabPill.index)
                                            }

                                            RowLayout {
                                                anchors.fill: parent
                                                anchors.leftMargin: 9
                                                anchors.rightMargin: 5
                                                spacing: 6

                                                CFVI {
                                                    icon: "notch/folder.svg"
                                                    size: 12
                                                    gray: !tabPill.active
                                                }

                                                Text {
                                                    id: tabLabel
                                                    Layout.fillWidth: true
                                                    text: root.folderNameFor(tabPill.modelData.path)
                                                    elide: Text.ElideRight
                                                    color: Theme.textPrimary
                                                    font.pixelSize: 12
                                                    font.weight: tabPill.active ? Font.DemiBold : Font.Normal
                                                    font.family: "SF Pro Text"
                                                    renderType: Text.NativeRendering
                                                }

                                                Rectangle {
                                                    Layout.preferredWidth: 16
                                                    Layout.preferredHeight: 16
                                                    radius: 8
                                                    color: tabCloseMouse.containsMouse ? Theme.fillHover : "transparent"

                                                    CFVI {
                                                        anchors.centerIn: parent
                                                        icon: "x.svg"
                                                        size: 8
                                                        gray: true
                                                    }

                                                    MouseArea {
                                                        id: tabCloseMouse
                                                        anchors.fill: parent
                                                        hoverEnabled: true
                                                        cursorShape: Qt.PointingHandCursor
                                                        onClicked: root.closeTab(tabPill.index)
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            Rectangle {
                                Layout.preferredWidth: 24
                                Layout.preferredHeight: 24
                                radius: 6
                                color: addTabMouse.containsMouse ? Theme.fillControl : "transparent"

                                CFVI {
                                    anchors.centerIn: parent
                                    icon: "notch/plus.svg"
                                    size: 13
                                    gray: true
                                }

                                MouseArea {
                                    id: addTabMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: root.addTab()
                                }

                                ToolTip.visible: addTabMouse.containsMouse
                                ToolTip.delay: 500
                                ToolTip.text: I18n.tr("Nouvel onglet")
                            }
                        }
                    }

                    Item {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 52

                        MouseArea {
                            anchors.fill: parent
                            acceptedButtons: Qt.LeftButton
                            onPressed: function(mouse) { root.startSystemMove() }
                        }

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 14
                            anchors.rightMargin: 14
                            spacing: 8

                            Rectangle {
                                Layout.preferredWidth: 28
                                Layout.preferredHeight: 28
                                radius: 7
                                color: backMouse.containsMouse && root.canGoBack ? Theme.fillControl : "transparent"
                                opacity: root.canGoBack ? 1 : 0.35

                                CFVI {
                                    anchors.centerIn: parent
                                    icon: "chevron-left.svg"
                                    size: 15
                                    gray: true
                                }

                                MouseArea {
                                    id: backMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: root.goBack()
                                }

                                ToolTip.visible: backMouse.containsMouse
                                ToolTip.delay: 500
                                ToolTip.text: I18n.tr("Back")
                            }

                            Rectangle {
                                Layout.preferredWidth: 28
                                Layout.preferredHeight: 28
                                radius: 7
                                color: forwardMouse.containsMouse && root.canGoForward ? Theme.fillControl : "transparent"
                                opacity: root.canGoForward ? 1 : 0.35

                                CFVI {
                                    anchors.centerIn: parent
                                    icon: "chevron-right.svg"
                                    size: 15
                                    gray: true
                                }

                                MouseArea {
                                    id: forwardMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: root.goForward()
                                }

                                ToolTip.visible: forwardMouse.containsMouse
                                ToolTip.delay: 500
                                ToolTip.text: I18n.tr("Avancer")
                            }

                            Text {
                                Layout.fillWidth: true
                                Layout.leftMargin: 4
                                text: root.currentFolderName
                                elide: Text.ElideRight
                                color: Theme.textPrimary
                                font.pixelSize: 15
                                font.weight: Font.DemiBold
                                font.family: "SF Pro Text"
                                renderType: Text.NativeRendering
                            }

                            Rectangle {
                                Layout.preferredWidth: 156
                                Layout.preferredHeight: 28
                                radius: 7
                                color: Theme.fillSubtle
                                border.width: searchField.activeFocus ? 2 : 0
                                border.color: Theme.accent

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 8
                                    anchors.rightMargin: 8
                                    spacing: 6

                                    CFVI {
                                        icon: "search.svg"
                                        size: 13
                                        gray: true
                                    }

                                    TextInput {
                                        id: searchField
                                        Layout.fillWidth: true
                                        color: Theme.textPrimary
                                        selectionColor: Theme.accent
                                        selectedTextColor: Theme.onAccent
                                        font.pixelSize: 12
                                        font.family: "SF Pro Text"
                                        renderType: Text.NativeRendering
                                        clip: true
                                        selectByMouse: true
                                        onTextChanged: {
                                            if (root._loadingTab) return
                                            root.searchQuery = text
                                            root.rebuild()
                                            root.saveActiveTab()
                                        }
                                        Keys.onEscapePressed: text = ""

                                        Text {
                                            anchors.verticalCenter: parent.verticalCenter
                                            visible: searchField.text.length === 0
                                            text: I18n.tr("Rechercher")
                                            color: Theme.textTertiary
                                            font: searchField.font
                                            renderType: Text.NativeRendering
                                        }
                                    }
                                }
                            }

                            Rectangle {
                                Layout.preferredWidth: 28
                                Layout.preferredHeight: 28
                                radius: 7
                                color: newMouse.containsMouse ? Theme.fillControl : "transparent"

                                CFVI {
                                    anchors.centerIn: parent
                                    icon: "notch/folder-plus.svg"
                                    size: 16
                                    gray: true
                                }

                                MouseArea {
                                    id: newMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: root.newFolder()
                                }

                                ToolTip.visible: newMouse.containsMouse
                                ToolTip.delay: 500
                                ToolTip.text: I18n.tr("Nouveau dossier")
                            }

                            Rectangle {
                                Layout.preferredWidth: 28
                                Layout.preferredHeight: 28
                                radius: 7
                                color: copyMouse.containsMouse ? Theme.fillControl : "transparent"
                                opacity: root.selectedPath !== "" ? 1 : 0.35

                                CFVI {
                                    anchors.centerIn: parent
                                    icon: "notch/copy.svg"
                                    size: 15
                                    gray: true
                                }

                                MouseArea {
                                    id: copyMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: root.copySelected()
                                }

                                ToolTip.visible: copyMouse.containsMouse
                                ToolTip.delay: 500
                                ToolTip.text: I18n.tr("Copier")
                            }

                            Rectangle {
                                Layout.preferredWidth: 28
                                Layout.preferredHeight: 28
                                radius: 7
                                color: pasteMouse.containsMouse ? Theme.fillControl : "transparent"
                                opacity: root.clipboardPaths.length > 0 ? 1 : 0.35

                                CFVI {
                                    anchors.centerIn: parent
                                    icon: "notch/clipboard.svg"
                                    size: 15
                                    gray: true
                                }

                                MouseArea {
                                    id: pasteMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: root.pasteClipboard()
                                }

                                ToolTip.visible: pasteMouse.containsMouse
                                ToolTip.delay: 500
                                ToolTip.text: I18n.tr("Coller")
                            }

                            Rectangle {
                                Layout.preferredWidth: 28
                                Layout.preferredHeight: 28
                                radius: 7
                                color: cutMouse.containsMouse ? Theme.fillControl : "transparent"
                                opacity: root.selectedPath !== "" ? 1 : 0.35

                                CFVI {
                                    anchors.centerIn: parent
                                    icon: "notch/file-minus.svg"
                                    size: 15
                                    gray: true
                                }

                                MouseArea {
                                    id: cutMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: root.cutSelected()
                                }

                                ToolTip.visible: cutMouse.containsMouse
                                ToolTip.delay: 500
                                ToolTip.text: I18n.tr("Couper")
                            }

                            Rectangle {
                                Layout.preferredWidth: 28
                                Layout.preferredHeight: 28
                                radius: 7
                                color: renameMouse.containsMouse ? Theme.fillControl : "transparent"
                                opacity: root.selectedPath !== "" ? 1 : 0.35

                                CFVI {
                                    anchors.centerIn: parent
                                    icon: "notch/edit-2.svg"
                                    size: 15
                                    gray: true
                                }

                                MouseArea {
                                    id: renameMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: root.startRename()
                                }

                                ToolTip.visible: renameMouse.containsMouse
                                ToolTip.delay: 500
                                ToolTip.text: I18n.tr("Renommer")
                            }

                            Rectangle {
                                Layout.preferredWidth: 28
                                Layout.preferredHeight: 28
                                radius: 7
                                color: deleteMouse.containsMouse ? Theme.fillControl : "transparent"
                                opacity: root.selectedPath !== "" ? 1 : 0.35

                                CFVI {
                                    anchors.centerIn: parent
                                    icon: "notch/trash.svg"
                                    size: 15
                                    gray: true
                                }

                                MouseArea {
                                    id: deleteMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: root.trashSelected()
                                }

                                ToolTip.visible: deleteMouse.containsMouse
                                ToolTip.delay: 500
                                ToolTip.text: I18n.tr("Supprimer")
                            }

                            Rectangle {
                                Layout.preferredWidth: 28
                                Layout.preferredHeight: 28
                                radius: 7
                                color: sortMouse.containsMouse || root.sortOpen ? Theme.fillControl : "transparent"

                                CFVI {
                                    anchors.centerIn: parent
                                    icon: "notch/list.svg"
                                    size: 15
                                    gray: true
                                }

                                MouseArea {
                                    id: sortMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                                                            onClicked: { root.contextOpen = false; root.sortOpen = !root.sortOpen }
                                }

                                ToolTip.visible: sortMouse.containsMouse && !root.sortOpen
                                ToolTip.delay: 500
                                ToolTip.text: I18n.tr("Trier par")
                            }

                            Rectangle {
                                id: viewSwitch
                                Layout.preferredWidth: 62
                                Layout.preferredHeight: 28
                                radius: 7
                                color: Theme.fillSubtle

                                Row {
                                    anchors.fill: parent
                                    anchors.margins: 2
                                    spacing: 0

                                    Rectangle {
                                        width: 29
                                        height: 24
                                        radius: 5
                                        color: root.viewMode === "icons" ? Theme.fillControl : "transparent"

                                        CFVI {
                                            anchors.centerIn: parent
                                            icon: "notch/grid.svg"
                                            size: 14
                                            gray: root.viewMode !== "icons"
                                        }

                                        MouseArea {
                                            anchors.fill: parent
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: root.setViewMode("icons")
                                        }
                                    }

                                    Rectangle {
                                        width: 29
                                        height: 24
                                        radius: 5
                                        color: root.viewMode === "list" ? Theme.fillControl : "transparent"

                                        CFVI {
                                            anchors.centerIn: parent
                                            icon: "notch/list.svg"
                                            size: 14
                                            gray: root.viewMode !== "list"
                                        }

                                        MouseArea {
                                            anchors.fill: parent
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: root.setViewMode("list")
                                        }
                                    }
                                }
                            }
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 1
                        Layout.leftMargin: 12
                        Layout.rightMargin: 12
                        color: Theme.separator
                    }

                    Item {
                        Layout.fillWidth: true
                        Layout.fillHeight: true

                        MouseArea {
                            anchors.fill: parent
                            acceptedButtons: Qt.RightButton
                            onPressed: function(mouse) {
                                if (mouse.button !== Qt.RightButton) return
                                var p = mapToItem(windowCard, mouse.x, mouse.y)
                                root.selectedPath = ""
                                root.openContext("", p.x, p.y)
                            }
                        }

                        DropArea {
                            id: contentDrop
                            anchors.fill: parent
                            keys: ["text/uri-list"]
                            onEntered: function(drag) { drag.accepted = drag.hasUrls }
                            onDropped: function(drop) {
                                if (!drop.hasUrls) return
                                drop.accept(Qt.CopyAction)
                                root.handleDropUrls(drop.urls, root.currentDir)
                            }
                        }

                        Flickable {
                            id: gridFlick
                            visible: root.viewMode === "icons"
                            anchors.fill: parent
                            anchors.margins: 8
                            contentWidth: width
                            contentHeight: gridFlow.implicitHeight + 8
                            clip: true
                            boundsBehavior: Flickable.StopAtBounds

                            Flow {
                                id: gridFlow
                                width: gridFlick.width
                                spacing: 6

                                Repeater {
                                    model: root.entries

                                    Rectangle {
                                        id: gridCell
                                        required property var modelData
                                        readonly property bool selected: root.selectedPath === gridCell.modelData.path
                                        readonly property bool renaming: root.renamingPath === gridCell.modelData.path
                                        readonly property bool cutItem: root.clipboardMode === "move" && root.clipboardPaths.indexOf(gridCell.modelData.path) >= 0
                                        width: 112
                                        height: 116
                                        radius: 9
                                        opacity: gridCell.cutItem ? 0.4 : 1.0
                                        color: (gridCell.modelData.isDir && gridDrop.containsDrag) ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.34) : (gridCell.selected ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.24) : (gridMouse.containsMouse ? Theme.fillHover : "transparent"))

                                        Drag.active: gridDragHandler.active
                                        Drag.dragType: Drag.Automatic
                                        Drag.supportedActions: Qt.MoveAction
                                        Drag.proposedAction: Qt.MoveAction
                                        Drag.mimeData: ({ "text/plain": gridCell.modelData.path })
                                        Drag.hotSpot.x: gridCell.width / 2
                                        Drag.hotSpot.y: gridCell.height / 2

                                        Image {
                                            id: gridIcon
                                            anchors.horizontalCenter: parent.horizontalCenter
                                            y: 10
                                            width: 56
                                            height: 56
                                            source: gridCell.modelData.thumbnail ? "file://" + gridCell.modelData.path : gridCell.modelData.icon
                                            sourceSize: Qt.size(112, 112)
                                            fillMode: gridCell.modelData.thumbnail ? Image.PreserveAspectCrop : Image.PreserveAspectFit
                                            asynchronous: true
                                            cache: true
                                        }

                                        Text {
                                            visible: !gridCell.renaming
                                            anchors.top: gridIcon.bottom
                                            anchors.topMargin: 6
                                            anchors.left: parent.left
                                            anchors.right: parent.right
                                            anchors.leftMargin: 5
                                            anchors.rightMargin: 5
                                            horizontalAlignment: Text.AlignHCenter
                                            text: gridCell.modelData.name
                                            color: Theme.textPrimary
                                            font.pixelSize: 12
                                            font.family: "SF Pro Text"
                                            renderType: Text.NativeRendering
                                            wrapMode: Text.Wrap
                                            maximumLineCount: 2
                                            elide: Text.ElideRight
                                        }

                                        Rectangle {
                                            visible: gridCell.renaming
                                            anchors.top: gridIcon.bottom
                                            anchors.topMargin: 4
                                            anchors.left: parent.left
                                            anchors.right: parent.right
                                            anchors.leftMargin: 4
                                            anchors.rightMargin: 4
                                            height: 34
                                            radius: 5
                                            color: Theme.fillControl
                                            border.width: 1
                                            border.color: Theme.accent
                                            clip: true

                                            TextInput {
                                                id: gridRenameInput
                                                anchors.fill: parent
                                                anchors.leftMargin: 3
                                                anchors.rightMargin: 3
                                                verticalAlignment: TextInput.AlignVCenter
                                                horizontalAlignment: TextInput.AlignHCenter
                                                color: Theme.textPrimary
                                                selectionColor: Theme.accent
                                                selectedTextColor: Theme.onAccent
                                                font.pixelSize: 12
                                                font.family: "SF Pro Text"
                                                renderType: Text.NativeRendering
                                                clip: true
                                                selectByMouse: true
                                                onTextChanged: if (gridCell.renaming) root.renameText = text
                                                onAccepted: root.commitRename()
                                                Keys.onEscapePressed: root.cancelRename()
                                            }
                                        }

                                        function focusRenameInput() {
                                            gridRenameInput.text = root.renameText
                                            Qt.callLater(function() {
                                                if (gridCell.renaming) {
                                                    gridRenameInput.forceActiveFocus()
                                                    gridRenameInput.selectAll()
                                                }
                                            })
                                        }

                                        onRenamingChanged: {
                                            if (gridCell.renaming) gridCell.focusRenameInput()
                                        }

                                        Component.onCompleted: {
                                            if (gridCell.renaming) gridCell.focusRenameInput()
                                        }

                                        MouseArea {
                                            id: gridMouse
                                            anchors.fill: parent
                                            hoverEnabled: true
                                            acceptedButtons: Qt.LeftButton | Qt.RightButton
                                            onPressed: function(mouse) {
                                                if (mouse.button !== Qt.LeftButton) return
                                                root.selectedPath = gridCell.modelData.path
                                            }
                                            onClicked: function(mouse) {
                                                root.selectedPath = gridCell.modelData.path
                                                if (mouse.button === Qt.RightButton) {
                                                    var p = gridCell.mapToItem(windowCard, mouse.x, mouse.y)
                                                    root.openContext(gridCell.modelData.path, p.x, p.y)
                                                } else if (mouse.button === Qt.LeftButton && mouse.modifiers & Qt.ControlModifier) {
                                                    root.openEntry(gridCell.modelData)
                                                }
                                            }
                                            onDoubleClicked: {
                                                root.selectedPath = gridCell.modelData.path
                                                root.openEntry(gridCell.modelData)
                                            }
                                        }

                                        DragHandler {
                                            id: gridDragHandler
                                            target: null
                                            enabled: !gridCell.renaming
                                            grabPermissions: PointerHandler.CanTakeOverFromAnything
                                        }

                                        DropArea {
                                            id: gridDrop
                                            anchors.fill: parent
                                            enabled: gridCell.modelData.isDir
                                            keys: ["text/plain", "text/uri-list"]
                                            onEntered: function(drag) {
                                                if (!gridCell.modelData.isDir) {
                                                    drag.accepted = false
                                                    return
                                                }
                                                if (drag.hasUrls) {
                                                    drag.accepted = true
                                                    return
                                                }
                                                if (!drag.hasText || !root.isPathText(drag.text)) {
                                                    drag.accepted = false
                                                    return
                                                }
                                                var first = drag.text.split("\n")[0].trim()
                                                drag.accepted = gridCell.modelData.path !== first && gridCell.modelData.path.indexOf(first + "/") !== 0
                                            }
                                            onDropped: function(drop) {
                                                if (drop.hasUrls) {
                                                    drop.accept(Qt.CopyAction)
                                                    root.handleDropUrls(drop.urls, gridCell.modelData.path)
                                                } else if (drop.hasText && root.isPathText(drop.text)) {
                                                    drop.accept(Qt.MoveAction)
                                                    root.handleDropText(drop.text, gridCell.modelData.path)
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        ColumnLayout {
                            visible: root.viewMode === "list"
                            anchors.fill: parent
                            anchors.leftMargin: 14
                            anchors.rightMargin: 14
                            anchors.topMargin: 4
                            spacing: 0

                            Rectangle {
                                Layout.fillWidth: true
                                Layout.preferredHeight: 28
                                color: "transparent"
                                border.color: Theme.separator
                                border.width: 1
                                Rectangle {
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.bottom: parent.bottom
                                    height: 1
                                    color: Theme.separator
                                }

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 8
                                    anchors.rightMargin: 8
                                    spacing: 10

                                    Text {
                                        Layout.fillWidth: true
                                        text: I18n.tr("Nom")
                                        color: Theme.textSecondary
                                        font.pixelSize: 11
                                        font.weight: Font.DemiBold
                                        font.family: "SF Pro Text"
                                        renderType: Text.NativeRendering
                                    }

                                    Text {
                                        Layout.preferredWidth: 140
                                        text: I18n.tr("Date de modification")
                                        color: Theme.textSecondary
                                        font.pixelSize: 11
                                        font.weight: Font.DemiBold
                                        font.family: "SF Pro Text"
                                        renderType: Text.NativeRendering
                                    }

                                    Text {
                                        Layout.preferredWidth: 76
                                        horizontalAlignment: Text.AlignRight
                                        text: I18n.tr("Taille")
                                        color: Theme.textSecondary
                                        font.pixelSize: 11
                                        font.weight: Font.DemiBold
                                        font.family: "SF Pro Text"
                                        renderType: Text.NativeRendering
                                    }
                                }
                            }

                            Flickable {
                                id: listFlick
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                contentWidth: width
                                contentHeight: listColumn.implicitHeight
                                clip: true
                                boundsBehavior: Flickable.StopAtBounds

                                Column {
                                    id: listColumn
                                    width: listFlick.width

                                    Repeater {
                                        model: root.entries

                                        Rectangle {
                                            id: listRow
                                            required property var modelData
                                            readonly property bool selected: root.selectedPath === listRow.modelData.path
                                            readonly property bool renaming: root.renamingPath === listRow.modelData.path
                                            readonly property bool cutItem: root.clipboardMode === "move" && root.clipboardPaths.indexOf(listRow.modelData.path) >= 0
                                            width: listColumn.width
                                            height: 30
                                            radius: 6
                                            opacity: listRow.cutItem ? 0.4 : 1.0
                                            color: (listRow.modelData.isDir && listDrop.containsDrag) ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.34) : (listRow.selected ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.24) : (listMouse.containsMouse ? Theme.fillHover : "transparent"))

                                            Drag.active: listDragHandler.active
                                            Drag.dragType: Drag.Automatic
                                            Drag.supportedActions: Qt.MoveAction
                                            Drag.proposedAction: Qt.MoveAction
                                            Drag.mimeData: ({ "text/plain": listRow.modelData.path })
                                            Drag.hotSpot.x: 40
                                            Drag.hotSpot.y: listRow.height / 2

                                            RowLayout {
                                                anchors.fill: parent
                                                anchors.leftMargin: 8
                                                anchors.rightMargin: 8
                                                spacing: 10

                                                Image {
                                                    Layout.preferredWidth: 18
                                                    Layout.preferredHeight: 18
                                                    source: listRow.modelData.icon
                                                    sourceSize: Qt.size(36, 36)
                                                    fillMode: Image.PreserveAspectFit
                                                    asynchronous: true
                                                }

                                                Text {
                                                    visible: !listRow.renaming
                                                    Layout.fillWidth: true
                                                    text: listRow.modelData.name
                                                    elide: Text.ElideRight
                                                    color: Theme.textPrimary
                                                    font.pixelSize: 12
                                                    font.family: "SF Pro Text"
                                                    renderType: Text.NativeRendering
                                                }

                                                Rectangle {
                                                    visible: listRow.renaming
                                                    Layout.fillWidth: true
                                                    Layout.preferredHeight: 22
                                                    radius: 5
                                                    color: Theme.fillControl
                                                    border.width: 1
                                                    border.color: Theme.accent
                                                    clip: true

                                                    TextInput {
                                                        id: listRenameInput
                                                        anchors.fill: parent
                                                        anchors.leftMargin: 4
                                                        anchors.rightMargin: 4
                                                        verticalAlignment: TextInput.AlignVCenter
                                                        color: Theme.textPrimary
                                                        selectionColor: Theme.accent
                                                        selectedTextColor: Theme.onAccent
                                                        font.pixelSize: 12
                                                        font.family: "SF Pro Text"
                                                        renderType: Text.NativeRendering
                                                        clip: true
                                                        selectByMouse: true
                                                        onTextChanged: if (listRow.renaming) root.renameText = text
                                                        onAccepted: root.commitRename()
                                                        Keys.onEscapePressed: root.cancelRename()
                                                    }
                                                }

                                                Text {
                                                    Layout.preferredWidth: 140
                                                    text: root.formatDate(listRow.modelData.modified)
                                                    elide: Text.ElideRight
                                                    color: Theme.textSecondary
                                                    font.pixelSize: 11
                                                    font.family: "SF Pro Text"
                                                    renderType: Text.NativeRendering
                                                }

                                                Text {
                                                    Layout.preferredWidth: 76
                                                    horizontalAlignment: Text.AlignRight
                                                    text: listRow.modelData.isDir ? "--" : root.formatSize(listRow.modelData.size)
                                                    color: Theme.textSecondary
                                                    font.pixelSize: 11
                                                    font.family: "SF Pro Text"
                                                    renderType: Text.NativeRendering
                                                }
                                            }

                                            function focusRenameInput() {
                                                listRenameInput.text = root.renameText
                                                Qt.callLater(function() {
                                                    if (listRow.renaming) {
                                                        listRenameInput.forceActiveFocus()
                                                        listRenameInput.selectAll()
                                                    }
                                                })
                                            }

                                            onRenamingChanged: {
                                                if (listRow.renaming) listRow.focusRenameInput()
                                            }

                                            Component.onCompleted: {
                                                if (listRow.renaming) listRow.focusRenameInput()
                                            }

                                            MouseArea {
                                                id: listMouse
                                                anchors.fill: parent
                                                hoverEnabled: true
                                                acceptedButtons: Qt.LeftButton | Qt.RightButton
                                                onPressed: function(mouse) {
                                                    if (mouse.button !== Qt.LeftButton) return
                                                    root.selectedPath = listRow.modelData.path
                                                }
                                                onClicked: function(mouse) {
                                                    root.selectedPath = listRow.modelData.path
                                                    if (mouse.button === Qt.RightButton) {
                                                        var p = listRow.mapToItem(windowCard, mouse.x, mouse.y)
                                                        root.openContext(listRow.modelData.path, p.x, p.y)
                                                    } else if (mouse.button === Qt.LeftButton && mouse.modifiers & Qt.ControlModifier) {
                                                        root.openEntry(listRow.modelData)
                                                    }
                                                }
                                                onDoubleClicked: {
                                                    root.selectedPath = listRow.modelData.path
                                                    root.openEntry(listRow.modelData)
                                                }
                                            }

                                            DragHandler {
                                                id: listDragHandler
                                                target: null
                                                enabled: !listRow.renaming
                                                grabPermissions: PointerHandler.CanTakeOverFromAnything
                                            }

                                            DropArea {
                                                id: listDrop
                                                anchors.fill: parent
                                                enabled: listRow.modelData.isDir
                                                keys: ["text/plain", "text/uri-list"]
                                                onEntered: function(drag) {
                                                    if (!listRow.modelData.isDir) {
                                                        drag.accepted = false
                                                        return
                                                    }
                                                    if (drag.hasUrls) {
                                                        drag.accepted = true
                                                        return
                                                    }
                                                    if (!drag.hasText || !root.isPathText(drag.text)) {
                                                        drag.accepted = false
                                                        return
                                                    }
                                                    var first = drag.text.split("\n")[0].trim()
                                                    drag.accepted = listRow.modelData.path !== first && listRow.modelData.path.indexOf(first + "/") !== 0
                                                }
                                                onDropped: function(drop) {
                                                    if (drop.hasUrls) {
                                                        drop.accept(Qt.CopyAction)
                                                        root.handleDropUrls(drop.urls, listRow.modelData.path)
                                                    } else if (drop.hasText && root.isPathText(drop.text)) {
                                                        drop.accept(Qt.MoveAction)
                                                        root.handleDropText(drop.text, listRow.modelData.path)
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        Column {
                            anchors.centerIn: parent
                            spacing: 8
                            visible: root.entries.length === 0 && !root.loadError

                            CFVI {
                                anchors.horizontalCenter: parent.horizontalCenter
                                icon: "notch/folder.svg"
                                size: 42
                                gray: true
                            }

                            Text {
                                anchors.horizontalCenter: parent.horizontalCenter
                                text: root.searchQuery !== "" ? I18n.tr("Aucun élément") : I18n.tr("Dossier vide")
                                color: Theme.textSecondary
                                font.pixelSize: 14
                                font.family: "SF Pro Text"
                                renderType: Text.NativeRendering
                            }
                        }

                        Text {
                            anchors.centerIn: parent
                            visible: root.loadError
                            text: I18n.tr("Impossible d'ouvrir ce dossier")
                            color: Theme.textSecondary
                            font.pixelSize: 14
                            font.family: "SF Pro Text"
                            renderType: Text.NativeRendering
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 1
                        Layout.leftMargin: 12
                        Layout.rightMargin: 12
                        color: Theme.separator
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 30
                        Layout.leftMargin: 16
                        Layout.rightMargin: 16
                        spacing: 12

                        Text {
                            text: root.entries.length + " " + (root.entries.length === 1 ? I18n.tr("élément") : I18n.tr("éléments"))
                            color: Theme.textSecondary
                            font.pixelSize: 11
                            font.family: "SF Pro Text"
                            renderType: Text.NativeRendering
                        }

                        Text {
                            Layout.fillWidth: true
                            horizontalAlignment: Text.AlignRight
                            text: root.currentDir
                            elide: Text.ElideLeft
                            color: Theme.textTertiary
                            font.pixelSize: 11
                            font.family: "SF Pro Text"
                            renderType: Text.NativeRendering
                        }
                    }
                }
            }
        }
    }

    MouseArea {
        anchors.fill: parent
        visible: root.sortOpen
        z: 29
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onClicked: root.sortOpen = false
    }

    MouseArea {
        anchors.fill: parent
        visible: root.contextOpen
        z: 39
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onClicked: root.closeContext()
    }

    Rectangle {
        id: contextMenu
        visible: root.contextOpen
        z: 40
        width: 224
        height: contextColumn.implicitHeight + 12
        radius: 10
        color: Theme.isLight ? "#ffffff" : "#2c2c2e"
        border.width: 1
        border.color: Theme.panelRim
        x: Math.max(8, Math.min(root.width - width - 8, root.contextX))
        y: Math.max(8, Math.min(root.height - height - 8, root.contextY))

        Column {
            id: contextColumn
            x: 6
            y: 6
            width: parent.width - 12
            spacing: 0

            Repeater {
                model: root.contextItems

                Rectangle {
                    id: ctxRow
                    required property var modelData
                    width: contextColumn.width
                    height: ctxRow.modelData.divider === true ? 9 : 30
                    radius: 6
                    color: ctxRow.modelData.divider === true ? "transparent" : (ctxMouse.containsMouse && ctxRow.modelData.enabled !== false ? Theme.fillHover : "transparent")

                    Rectangle {
                        visible: ctxRow.modelData.divider === true
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.left: parent.left
                        anchors.right: parent.right
                        height: 1
                        color: Theme.separator
                    }

                    RowLayout {
                        visible: ctxRow.modelData.divider !== true
                        anchors.fill: parent
                        anchors.leftMargin: 8
                        anchors.rightMargin: 8
                        spacing: 8

                        CFVI {
                            icon: ctxRow.modelData.icon || ""
                            size: 14
                            gray: true
                            visible: ctxRow.modelData.icon !== undefined
                        }

                        Text {
                            Layout.fillWidth: true
                            text: ctxRow.modelData.label || ""
                            color: ctxRow.modelData.danger === true ? "#ff5f57" : Theme.textPrimary
                            opacity: ctxRow.modelData.enabled === false ? 0.4 : 1
                            font.pixelSize: 12
                            font.family: "SF Pro Text"
                            renderType: Text.NativeRendering
                            elide: Text.ElideRight
                        }
                    }

                    MouseArea {
                        id: ctxMouse
                        visible: ctxRow.modelData.divider !== true
                        anchors.fill: parent
                        hoverEnabled: true
                        enabled: ctxRow.modelData.enabled !== false
                        cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onClicked: root.handleContextAction(ctxRow.modelData.action)
                    }
                }
            }
        }
    }

    Rectangle {
        visible: root.sortOpen
        z: 30
        width: 202
        height: sortColumn.implicitHeight + 12
        radius: 10
        color: Theme.isLight ? "#ffffff" : "#2c2c2e"
        border.width: 1
        border.color: Theme.panelRim
        x: root.width - width - 60
        y: 96

        Column {
            id: sortColumn
            x: 6
            y: 6
            width: parent.width - 12
            spacing: 1

            Repeater {
                model: root.sortOptions

                Rectangle {
                    id: sortRow
                    required property var modelData
                    width: sortColumn.width
                    height: 30
                    radius: 6
                    color: sortMouseRow.containsMouse ? Theme.fillHover : "transparent"

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 8
                        anchors.rightMargin: 8
                        spacing: 8

                        Text {
                            Layout.fillWidth: true
                            text: sortRow.modelData.label
                            color: Theme.textPrimary
                            font.pixelSize: 12
                            font.family: "SF Pro Text"
                            renderType: Text.NativeRendering
                        }

                        CFVI {
                            visible: root.sortBy === sortRow.modelData.key
                            icon: "check.svg"
                            size: 12
                            color: Theme.accent
                        }
                    }

                    MouseArea {
                        id: sortMouseRow
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.setSortBy(sortRow.modelData.key)
                    }
                }
            }
        }
    }
}
