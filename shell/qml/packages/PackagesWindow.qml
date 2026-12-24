import QtQuick
import QtQuick.Window
import QtQuick.Layouts
import Skew.Forma 1.0
import "../components"
import "../control"

// Skew Packages: search on the left, the selected package on the right.
// `Packages` (PackagesClient) talks to PackageKit; this only shows its answers.
Window {
    id: root

    visible: true
    width: 1040
    height: 720
    minimumWidth: 720
    minimumHeight: 480
    title: "Packages"
    color: Forma.surface

    property bool installedOnly: false
    property string selectedId: ""
    // Remove asks twice: the first click arms it, the second removes.
    property bool confirmRemove: false

    function runSearch() {
        selectedId = ""
        confirmRemove = false
        Packages.search(searchField.text, installedOnly)
    }

    Component.onCompleted: {
        searchField.text = initialQuery
        if (initialQuery !== "")
            runSearch()
        searchField.inputItem.forceActiveFocus()
    }

    RowLayout {
        anchors.fill: parent
        spacing: 0

        // Search and results.
        Rectangle {
            Layout.fillHeight: true
            Layout.preferredWidth: 420
            color: Forma.surfaceContainerLow

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: Forma.space3
                spacing: Forma.space2

                Text {
                    Layout.leftMargin: Forma.space3
                    Layout.topMargin: Forma.space2
                    text: "Packages"
                    font.family: Forma.fontFamily
                    font.pixelSize: Forma.titleLarge
                    font.weight: Font.DemiBold
                    color: Forma.onSurface
                }
                FormaTextField {
                    id: searchField
                    Layout.fillWidth: true
                    leadingGlyph: "\u2315"
                    placeholderText: "Search Debian packages by name"
                    enabled: !Packages.busy
                    onAccepted: root.runSearch()
                }
                RowLayout {
                    spacing: Forma.space2
                    FormaButton {
                        variant: "tonal"
                        compact: true
                        text: "All"
                        selected: !root.installedOnly
                        enabled: !Packages.busy
                        onClicked: { root.installedOnly = false; root.runSearch() }
                    }
                    FormaButton {
                        variant: "tonal"
                        compact: true
                        text: "Installed"
                        selected: root.installedOnly
                        enabled: !Packages.busy
                        onClicked: { root.installedOnly = true; root.runSearch() }
                    }
                }
                Text {
                    Layout.fillWidth: true
                    Layout.leftMargin: Forma.space3
                    visible: text !== ""
                    text: Packages.available ? Packages.message
                                             : "PackageKit support is not built in; packages cannot be managed here."
                    wrapMode: Text.Wrap
                    font.family: Forma.fontFamily
                    font.pixelSize: Forma.labelMedium
                    color: Forma.onSurfaceVariant
                }
                ListView {
                    id: list
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true
                    spacing: Forma.space1
                    boundsBehavior: Flickable.StopAtBounds
                    model: Packages.results
                    delegate: FormaMenuItem {
                        width: ListView.view.width
                        text: modelData.name
                        subtitle: modelData.summary
                        trailingText: modelData.installed ? "Installed" : modelData.version
                        accent: modelData.installed
                        selected: modelData.id === root.selectedId
                        enabled: !Packages.changing
                        onClicked: {
                            root.selectedId = modelData.id
                            root.confirmRemove = false
                            Packages.showDetails(modelData.id)
                        }
                    }
                }
            }
        }

        // The selected package.
        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.margins: Forma.space6
            spacing: Forma.space3

            ErrorBanner { message: Packages.lastError }

            Text {
                visible: root.selectedId === ""
                Layout.fillWidth: true
                Layout.topMargin: Forma.space6
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                text: "Search for a package, then pick it to see what it is and to install or remove it.\n"
                      + "Installing and removing ask for your password."
                font.family: Forma.fontFamily
                font.pixelSize: Forma.bodyLarge
                color: Forma.onSurfaceVariant
            }

            ColumnLayout {
                visible: root.selectedId !== ""
                Layout.fillWidth: true
                spacing: Forma.space2

                Text {
                    text: Packages.details.name || ""
                    font.family: Forma.fontFamily
                    font.pixelSize: Forma.titleLarge
                    font.weight: Font.DemiBold
                    color: Forma.onSurface
                }
                Text {
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    text: Packages.details.summary || ""
                    font.family: Forma.fontFamily
                    font.pixelSize: Forma.bodyLarge
                    color: Forma.onSurface
                }
                Text {
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    text: {
                        const d = Packages.details
                        const parts = []
                        if (d.version) parts.push("Version " + d.version)
                        if (d.arch) parts.push(d.arch)
                        if (d.size) parts.push(Math.max(1, Math.round(d.size / 1024)) + " KiB download")
                        if (d.license) parts.push(d.license)
                        return parts.join(" \u00B7 ")
                    }
                    font.family: Forma.fontFamily
                    font.pixelSize: Forma.labelMedium
                    color: Forma.onSurfaceVariant
                }
                Text {
                    visible: !!Packages.details.url
                    text: Packages.details.url || ""
                    font.family: Forma.fontFamily
                    font.pixelSize: Forma.labelMedium
                    color: Forma.primary
                }
                Text {
                    Layout.fillWidth: true
                    Layout.topMargin: Forma.space2
                    wrapMode: Text.Wrap
                    textFormat: Text.PlainText
                    text: Packages.details.description || ""
                    font.family: Forma.fontFamily
                    font.pixelSize: Forma.bodyMedium
                    color: Forma.onSurface
                }
                RowLayout {
                    Layout.topMargin: Forma.space3
                    spacing: Forma.space2
                    FormaButton {
                        visible: !Packages.details.installed
                        text: "Install"
                        enabled: !Packages.busy
                        onClicked: Packages.install(root.selectedId)
                    }
                    FormaButton {
                        visible: !!Packages.details.installed
                        variant: root.confirmRemove ? "filled" : "outlined"
                        text: root.confirmRemove ? "Remove " + Packages.details.name + "?" : "Remove"
                        enabled: !Packages.busy
                        onClicked: {
                            if (!root.confirmRemove) {
                                root.confirmRemove = true
                                return
                            }
                            root.confirmRemove = false
                            Packages.remove(root.selectedId)
                        }
                    }
                    FormaButton {
                        visible: root.confirmRemove
                        variant: "text"
                        text: "Cancel"
                        onClicked: root.confirmRemove = false
                    }
                }
                Text {
                    visible: root.confirmRemove
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    text: "Packages that need this one are not removed with it; if any are installed, nothing is removed and the reason is shown."
                    font.family: Forma.fontFamily
                    font.pixelSize: Forma.labelMedium
                    color: Forma.onSurfaceVariant
                }
            }

            // Progress of an install or removal.
            Rectangle {
                visible: Packages.changing
                Layout.fillWidth: true
                Layout.preferredHeight: Forma.space1
                radius: height / 2
                color: Forma.surfaceContainerHighest
                Rectangle {
                    width: Packages.percentage >= 0 ? parent.width * Packages.percentage / 100 : parent.width / 4
                    height: parent.height
                    radius: parent.radius
                    color: Forma.primary
                }
            }

            Item { Layout.fillHeight: true }
        }
    }
}
