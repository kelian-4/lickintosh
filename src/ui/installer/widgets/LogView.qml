import QtQuick
import QtQuick.Layouts
import QtQuick.Controls
import qs.components
import qs.components.glass
import qs.services

BoxGlass {
    id: root

    property int viewHeight: 240

    Layout.fillWidth: true
    implicitHeight: root.viewHeight
    radius: 14
    color: Theme.card
    light: Theme.cardRim
    rimStrength: 0.8

    function kindColor(k) {
        return k === "ok" ? "#30D158" : k === "warn" ? "#FF9F0A" : k === "step" ? Theme.textPrimary : (k === "dim" ? Theme.textTertiary : Theme.textSecondary)
    }

    CFText {
        anchors.centerIn: parent
        visible: InstallerState.logEmpty
        text: I18n.tr("La sortie s'affiche ici")
        font.pixelSize: 12
        gray: true
    }

    CFText {
        id: _status
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.margins: 12
        height: visible ? implicitHeight : 0
        visible: InstallerState.busy || InstallerState.elapsedSecs > 0
        elide: Text.ElideRight
        font.pixelSize: 12
        color: InstallerState.busy && InstallerState.idleSecs >= 30 ? "#FF9F0A" : Theme.textSecondary
        text: {
            if (!InstallerState.busy)
                return I18n.tr("Terminé en %1").replace("%1", InstallerState.fmtDuration(InstallerState.elapsedSecs))
            var parts = []
            if (InstallerState.currentStep !== "") parts.push(I18n.tr("En cours : %1").replace("%1", InstallerState.currentStep))
            parts.push(I18n.tr("%1 écoulées").replace("%1", InstallerState.fmtDuration(InstallerState.elapsedSecs)))
            parts.push(InstallerState.idleSecs >= 30
                ? I18n.tr("aucune sortie depuis %1 s : compilation longue ou blocage ?").replace("%1", InstallerState.idleSecs)
                : I18n.tr("dernière sortie il y a %1 s").replace("%1", InstallerState.idleSecs))
            return parts.join(" · ")
        }
    }

    ListView {
        id: _list
        anchors.top: _status.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.margins: 12
        clip: true
        spacing: 2
        model: InstallerState.logModel
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded; width: 4 }

        delegate: Text {
            required property string line
            required property string kind
            width: _list.width - 8
            text: line
            wrapMode: Text.WrapAnywhere
            font.family: "monospace"
            font.pixelSize: 12
            font.weight: kind === "step" ? Font.Bold : Font.Normal
            color: root.kindColor(kind)
        }

        onCountChanged: Qt.callLater(function() { _list.positionViewAtEnd() })
    }
}
