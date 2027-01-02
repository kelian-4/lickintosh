pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io
import qs.services
import "../ui/topbar/statusarea/ai"

Singleton {
    id: root

    function toggle() {
        if (speech.transcribing) return
        if (speech.recording) {
            speech.stop()
            return
        }
        speech.start()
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
