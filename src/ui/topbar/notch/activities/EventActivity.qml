import QtQuick
import QtQuick.Layouts
import qs.services

Item {
    id: root

    ColumnLayout {
        anchors.centerIn: parent
        width: parent.width
        spacing: 8

        Text {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            text: CalendarState.soon ? CalendarState.soon.title : ""
            color: "#FFFFFF"
            font.pixelSize: 16
            font.family: "SF Pro Text"
            wrapMode: Text.Wrap
            maximumLineCount: 3
            elide: Text.ElideRight
        }

        Text {
            Layout.alignment: Qt.AlignHCenter
            text: CalendarState.soon ? Qt.formatDateTime(new Date(CalendarState.soon.at), "HH:mm") + " · " + CalendarState.soonText : ""
            color: "#0a84ff"
            font.pixelSize: 13
            font.family: "SF Pro Text"
        }
    }
}
