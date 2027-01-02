pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io
import qs.services
import "../ui/topbar/statusarea/ai"

Singleton {
    id: root

    readonly property bool recording: speech.recording
    readonly property bool transcribing: speech.transcribing
    property double startedAt: 0
    property int elapsed: 0

    readonly property string elapsedText: Math.floor(root.elapsed / 60) + ":" + String(root.elapsed % 60).padStart(2, "0")

    function cancel() { speech.cancel() }

    Timer {
        interval: 500
        running: root.recording
        repeat: true
        onTriggered: root.elapsed = Math.floor((Date.now() - root.startedAt) / 1000)
    }

    function toggle() {
        if (speech.transcribing) return
        if (speech.recording) {
            speech.stop()
            return
        }
        root.startedAt = Date.now()
        root.elapsed = 0
        speech.start()
        if (!ShellConfig.options.topbar.notchVisible)
            root.say(I18n.tr("Parle, puis appuie de nouveau sur SUPER + N."))
    }

    function say(msg) { Quickshell.execDetached(["notify-send", "-a", "Lickintosh", "-t", "4000", "--", I18n.tr("Dictée"), msg]) }

    AiSpeech {
        id: speech
        resultCallback: function(text) {
            Quickshell.execDetached(["sh", "-c", "sleep 0.2; printf '%s' \"$1\" | wl-copy; command -v wtype >/dev/null && wtype -- \"$1\" || notify-send -a Lickintosh -- \"$2\" \"$3\"", "sh", text, I18n.tr("Dictée"), I18n.tr("Texte copié dans le presse-papiers.")])
        }
        errorCallback: function(msg) { root.say(msg) }
    }

    IpcHandler {
        target: "dictation"
        function toggle(): void { root.toggle() }
    }

    GlobalShortcut {
        appid: "lickintosh"
        name: "dictation"
        onPressed: root.toggle()
    }
}
