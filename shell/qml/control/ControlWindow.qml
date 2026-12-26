import QtQuick
import QtQuick.Window
import QtQuick.Layouts
import Skew.Forma 1.0
import "../components"

// The sidebar lists only pages supported by this build.
Window {
    id: root

    visible: true
    width: 1040
    height: 720
    minimumWidth: 720
    minimumHeight: 560
    title: "Skew Control"
    color: Forma.surface

    readonly property var pages: [
        { key: "displays",   label: "Displays",     source: "DisplaysPage.qml" },
        { key: "network",    label: "Network",      source: "NetworkPage.qml" },
        { key: "bluetooth",  label: "Bluetooth",    source: "BluetoothPage.qml" },
        { key: "sound",      label: "Sound",        source: "SoundPage.qml" },
        { key: "power",      label: "Power",        source: "PowerPage.qml" },
        { key: "appearance", label: "Appearance",   source: "AppearancePage.qml" },
        { key: "desktop",    label: "Desktop",      source: "DesktopPage.qml" },
        { key: "keyboard",   label: "Keyboard",     source: "KeyboardPage.qml" },
        { key: "mouse",      label: "Mouse & Touchpad", source: "MousePage.qml" },
        { key: "apps",       label: "Default Apps", source: "DefaultAppsPage.qml" },
        { key: "users",      label: "Users",        source: "UsersPage.qml" },
        { key: "region",     label: "Region & Language", source: "RegionPage.qml" },
        { key: "datetime",   label: "Date & Time",  source: "DateTimePage.qml" }
    ].concat(Updates.available ? [{ key: "updates", label: "Updates", source: "UpdatesPage.qml" }] : [])
     .concat([{ key: "about", label: "About", source: "AboutPage.qml" }])
    property int currentPage: Math.max(0, pages.findIndex(p => p.key === initialPage))

    RowLayout {
        anchors.fill: parent
        spacing: 0

        // Navigation rail.
        Rectangle {
            Layout.fillHeight: true
            Layout.preferredWidth: 220
            color: Forma.surfaceContainerLow

            // Scrolls: with every page listed the rail is taller than the
            // window the compositor opens it at (800x520 floating default).
            Flickable {
                id: rail
                anchors.fill: parent
                anchors.margins: Forma.space3
                contentHeight: railColumn.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                interactive: contentHeight > height

            ColumnLayout {
                id: railColumn
                width: rail.width
                spacing: Forma.space1

                Text {
                    Layout.leftMargin: Forma.space3
                    Layout.topMargin: Forma.space2
                    Layout.bottomMargin: Forma.space4
                    text: "Settings"
                    font.family: Forma.fontFamily
                    font.pixelSize: Forma.titleLarge
                    font.weight: Font.DemiBold
                    color: Forma.onSurface
                }

                Repeater {
                    model: root.pages
                    FormaMenuItem {
                        Layout.fillWidth: true
                        text: modelData.label
                        selected: index === root.currentPage
                        onClicked: root.currentPage = index
                    }
                }

            }
            }
        }

        Loader {
            Layout.fillWidth: true
            Layout.fillHeight: true
            source: root.pages[root.currentPage].source
        }
    }
}
