import QtQuick
import QtQuick.Layouts
import qs.components
import qs.services
import qs.ui.topbar.notch.activities

Item {
    id: root

    readonly property bool isDashboard: !NotchState.hasUrgentActivity && ["transfer", "dictation", "event"].indexOf(NotchState.primaryKind) < 0
    readonly property string kind: root.isDashboard ? "none" : NotchState.primaryKind

    ColumnLayout {
        anchors.fill: parent
        spacing: 10

        Text {
            Layout.fillWidth: true
            visible: !root.isDashboard
            text: root.title(root.kind)
            color: "#FFFFFF"
            font.pixelSize: 13
            font.bold: true
            font.family: "SF Pro Text"
        }

        PageLoader {
            Layout.fillWidth: true
            Layout.fillHeight: true
            index: root.pageIndex(root.kind)
            pages: [dashboardComp, timerComp, alarmComp, notificationComp, bluetoothComp, transferComp, dictationComp, eventComp]
        }
    }

    Component { id: timerComp;        TimerActivity {} }
    Component { id: alarmComp;        AlarmActivity {} }
    Component { id: notificationComp; NotificationActivity {} }
    Component { id: bluetoothComp;    BluetoothActivity {} }
    Component { id: transferComp;     TransferActivity {} }
    Component { id: dictationComp;    DictationActivity {} }
    Component { id: eventComp;        EventActivity {} }
    Component { id: dashboardComp;    NotchDashboard {} }

    function pageIndex(k) {
        switch (k) {
            case "timer":        return 1
            case "alarm":        return 2
            case "notification": return 3
            case "bluetooth":    return 4
            case "transfer":     return 5
            case "dictation":    return 6
            case "event":        return 7
            default:             return 0
        }
    }

    function title(k) {
        switch (k) {
            case "timer":        return "Minuteur"
            case "alarm":        return "Alarme"
            case "notification": return "Notification"
            case "bluetooth":    return "Bluetooth"
            case "transfer":     return I18n.tr("Transferts")
            case "dictation":    return I18n.tr("Dictée")
            case "event":        return I18n.tr("Événement")
            default:             return ""
        }
    }
}
