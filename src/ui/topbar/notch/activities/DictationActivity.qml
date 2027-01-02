import QtQuick
import QtQuick.Layouts
import qs.services

Item {
    id: root

    component Action: Rectangle {
        id: action
        property string label: ""
        property color tint: "#FFFFFF"
        signal triggered()

        Layout.preferredWidth: 120
        Layout.preferredHeight: 30
        radius: 15
        color: "#2A2A2A"

        Text { anchors.centerIn: parent; text: action.label; color: action.tint; font.pixelSize: 12; font.family: "SF Pro Text" }
        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: action.triggered() }
    }

    ColumnLayout {
        anchors.centerIn: parent
        spacing: 16

        Text {
            Layout.alignment: Qt.AlignHCenter
            text: DictationState.transcribing ? I18n.tr("Transcription…") : DictationState.elapsedText
            color: "#FF453A"
            font.pixelSize: DictationState.transcribing ? 16 : 34
            font.family: "SF Pro Text"
        }

        RowLayout {
            Layout.alignment: Qt.AlignHCenter
            spacing: 10

            Action { label: I18n.tr("Annuler"); onTriggered: { DictationState.cancel(); NotchState.close() } }
            Action { visible: DictationState.recording; label: I18n.tr("Terminer"); tint: "#0a84ff"; onTriggered: { NotchState.close(); DictationState.toggle() } }
        }
    }
}
