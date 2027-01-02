import QtQuick
import Quickshell
import Quickshell.Io
import qs.services

Item {
    id: root

    property var resultCallback: null
    property var errorCallback: null
    property bool recording: false
    property bool transcribing: false

    property string _tmpWav: ""

    function start() {
        if (root.recording || root.transcribing) return
        var dir = Quickshell.env("XDG_RUNTIME_DIR") || "/tmp"
        root._tmpWav = dir + "/lickintosh-stt-" + Date.now() + ".wav"
        recProc.command = ["pw-record", "--rate", "16000", "--channels", "1", "--format", "s16", root._tmpWav]
        recProc.running = true
        root.recording = true
        limitTimer.restart()
    }

    function stop() {
        if (!root.recording) return
        limitTimer.stop()
        root.recording = false
        root.transcribing = true
        recProc.running = false
    }

    function cancel() {
        if (!root.recording && !root.transcribing) return
        root._done()
        recProc.running = false
        asrProc.running = false
    }

    function _done() {
        root.recording = false
        root.transcribing = false
        limitTimer.stop()
        Quickshell.execDetached(["rm", "-f", "--", root._tmpWav])
    }

    function _fail(msg) {
        root._done()
        if (root.errorCallback) root.errorCallback(msg)
    }

    Timer {
        id: limitTimer
        interval: 120000
        onTriggered: root.stop()
    }

    Process {
        id: recProc
        stderr: StdioCollector { id: recErr }
        onExited: {
            if (!root.transcribing) {
                if (root.recording) root._fail(I18n.tr("Micro indisponible : vérifie que PipeWire tourne et que pw-record est installé.") + " " + recErr.text.trim().substring(0, 200))
                return
            }
            asrProc.command = ["sh", Quickshell.shellDir + "/tools/lickintosh-asr", "transcribe", root._tmpWav, I18n.lang]
            asrProc.running = true
        }
    }

    Process {
        id: asrProc
        stdout: StdioCollector { id: asrOut; waitForEnd: true }
        stderr: StdioCollector { id: asrErr; waitForEnd: true }
        onExited: function(exitCode) {
            if (!root.transcribing) return
            if (exitCode !== 0) {
                root._fail(I18n.tr("Transcription impossible (relance setup.fish pour installer TinyASR).") + " " + asrErr.text.trim().substring(0, 200))
                return
            }
            var txt = asrOut.text.trim()
            if (txt === "") {
                root._fail(I18n.tr("Aucune parole détectée."))
                return
            }
            root._done()
            if (root.resultCallback) root.resultCallback(txt)
        }
    }
}
