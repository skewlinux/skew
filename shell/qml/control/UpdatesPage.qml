import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Skew.Forma 1.0
import "../components"

ControlPage {
    id: page
    title: "Updates"

    component UpdateText: Text {
        Layout.fillWidth: true
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.family: Forma.fontFamily
        font.pixelSize: Forma.bodyMedium
        color: Forma.onSurface
    }

    ColumnLayout {
        Layout.fillWidth: true
        spacing: Forma.space3
        RowLayout {
            spacing: Forma.space3
            FormaButton {
                objectName: "checkForUpdates"
                text: "Check for updates"
                enabled: !Updates.busy
                variant: Updates.updates.length ? "tonal" : "filled"
                onClicked: Updates.checkForUpdates()
            }
            FormaButton {
                objectName: "installUpdates"
                text: "Install updates"
                enabled: !Updates.busy && Updates.updates.length > 0
                onClicked: Updates.installUpdates()
            }
        }
        UpdateText {
            visible: !Updates.skewSourcePresent
            text: "The default Skew update source or signing key is missing. Install skew-apt-config 0.1.1 or later, or check your custom mirror."
            color: Forma.onSurfaceVariant
        }
        UpdateText {
            visible: Updates.snapshotEnabled
            text: "A snapshot is taken before updating"
            color: Forma.onSurfaceVariant
        }
        UpdateText {
            visible: text !== ""
            text: Updates.message
        }
        FormaProgress {
            Layout.fillWidth: true
            visible: Updates.busy
            indeterminate: Updates.percentage < 0
            value: Updates.percentage / 100
        }
        UpdateText {
            visible: Updates.installing && text !== ""
            text: Updates.currentPackage
            color: Forma.onSurfaceVariant
        }
        ErrorBanner { message: Updates.lastError }
        UpdateText {
            visible: Updates.restartRequired
            text: "Restart required"
            font.weight: Font.DemiBold
            color: Forma.primary
        }
    }

    // Keep the actions in reach even for a full distribution upgrade.
    ListView {
        id: packages
        Layout.fillWidth: true
        Layout.preferredHeight: page.height / 2
        visible: count > 0
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        spacing: Forma.space4
        model: Updates.updates
        ScrollBar.vertical: ScrollBar {
            width: Forma.space2
            background: Item {}
            contentItem: Rectangle {
                radius: Forma.radius("full", width, height)
                color: Forma.withAlpha(Forma.onSurfaceVariant, 0.35)
            }
        }
        delegate: ColumnLayout {
            id: row
            required property var modelData
            width: packages.width - Forma.space4
            spacing: Forma.space1
            RowLayout {
                Layout.fillWidth: true
                spacing: Forma.space3
                UpdateText {
                    text: row.modelData.name
                    font.weight: Font.DemiBold
                }
                UpdateText {
                    Layout.fillWidth: false
                    visible: row.modelData.security
                    text: "Security"
                    font.weight: Font.DemiBold
                    color: Forma.primary
                }
            }
            UpdateText {
                text: (row.modelData.oldVersion || "Unknown") + " → " + row.modelData.newVersion
                color: Forma.onSurfaceVariant
            }
        }
    }
}
