import QtQuick
import QtQuick.Layouts
import QtQuick.Window
import Skew.Forma 1.0
import "../components"
import "../control"

// One project: trust first, then its toolchains and services.
ControlPage {
    id: page

    readonly property var project: Studio.project
    readonly property var toolchains: project.toolchains || []
    readonly property var services: project.services || []
    readonly property bool trusted: project.trust === "trusted"
    readonly property bool changed: project.trust === "changed"
    readonly property bool podman: project.podman === true
    readonly property bool idle: Studio.busy === ""
    readonly property bool missing: toolchains.some(t => !t.installed)

    title: project.name || ""

    component Body: Text {
        Layout.fillWidth: true
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.family: Forma.fontFamily
        font.pixelSize: Forma.bodyMedium
        color: Forma.onSurface
    }
    component Detail: Body {
        font.pixelSize: Forma.bodySmall
        color: Forma.onSurfaceVariant
    }
    // Name and detail on the left, state on the right.
    component Row_: RowLayout {
        property alias name: nameText.text
        property alias detail: detailText.text
        property alias state_: stateText.text
        property bool good: false
        Layout.fillWidth: true
        spacing: Forma.space4
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 0
            Body { id: nameText }
            Detail { id: detailText; visible: text !== "" }
        }
        Text {
            id: stateText
            font.family: Forma.fontFamily
            font.pixelSize: Forma.labelLarge
            color: parent.good ? Forma.primary : Forma.onSurfaceVariant
        }
    }

    ColumnLayout {
        Layout.fillWidth: true
        Layout.topMargin: -Forma.space4
        spacing: Forma.space3
        Detail { text: Studio.path }
        RowLayout {
            spacing: Forma.space2
            FormaButton {
                variant: "tonal"
                text: "Open terminal here"
                enabled: page.idle
                onClicked: Studio.openTerminal()
            }
            FormaButton {
                variant: "outlined"
                text: "Export…"
                enabled: page.idle
                onClicked: Window.window.askExport()
            }
            FormaButton {
                variant: "text"
                text: "Refresh"
                enabled: page.idle
                onClicked: Studio.refresh()
            }
            Text {
                text: Studio.busy
                font.family: Forma.fontFamily
                font.pixelSize: Forma.bodySmall
                color: Forma.onSurfaceVariant
            }
        }
    }

    ErrorBanner { message: Studio.error }

    Detail {
        visible: text !== ""
        text: Studio.notice
        maximumLineCount: 8
        elide: Text.ElideRight
    }

    // Trust banner.
    FormaSurface {
        id: banner
        Layout.fillWidth: true
        implicitHeight: trustColumn.implicitHeight + Forma.space4 * 2
        level: 0
        cornerToken: "lg"
        fillColor: page.trusted ? Forma.surfaceContainerLow : Forma.secondaryContainer
        borderWidth: 0

        ColumnLayout {
            id: trustColumn
            x: Forma.space4
            y: Forma.space4
            width: banner.width - Forma.space4 * 2
            spacing: Forma.space3

            RowLayout {
                Layout.fillWidth: true
                spacing: Forma.space4
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: Forma.space1
                    Body {
                        font.pixelSize: Forma.titleMedium
                        font.weight: Font.DemiBold
                        color: page.trusted ? Forma.onSurface : Forma.onSecondaryContainer
                        text: page.trusted ? "Trusted"
                              : page.changed ? "Changed since you trusted it" : "Not trusted"
                    }
                    Body {
                        color: page.trusted ? Forma.onSurfaceVariant : Forma.onSecondaryContainer
                        text: page.trusted
                              ? "Its services may run. Editing .skew/project.toml revokes this."
                              : page.services.length === 0
                                ? "It declares no services. Nothing from it runs until you trust it."
                                : page.changed
                                  ? "Nothing new starts until you trust it again. It now asks to run:"
                                  : "Nothing from it runs until you trust it. It asks to run:"
                    }
                }
                FormaButton {
                    variant: page.trusted ? "outlined" : "filled"
                    text: page.trusted ? "Revoke trust" : "Trust this project"
                    enabled: page.idle
                    onClicked: page.trusted ? Studio.untrust() : Studio.trust()
                }
            }

            Repeater {
                model: page.trusted ? [] : page.services
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 0
                    Body {
                        color: Forma.onSecondaryContainer
                        text: modelData.name + "  ·  " + modelData.image
                    }
                    Detail {
                        color: Forma.onSecondaryContainer
                        font.family: Forma.monoFontFamily
                        text: "ports: " + (modelData.ports.join(", ") || "none")
                              + "\nenvironment: " + (modelData.env_keys.join(", ") || "none")
                    }
                }
            }
        }
    }

    ColumnLayout {
        Layout.fillWidth: true
        spacing: Forma.space3
        RowLayout {
            Layout.fillWidth: true
            spacing: Forma.space2
            SectionTitle {
                text: "Toolchains"
                detail: page.toolchains.length === 0 ? "This project declares none." : ""
            }
            // Keeps the actions on the right when there is no detail line.
            Item { visible: page.toolchains.length > 0; Layout.fillWidth: true }
            FormaButton {
                visible: page.missing
                variant: "tonal"
                text: "Install missing…"
                enabled: page.idle
                onClicked: Window.window.askInstall(page.toolchains)
            }
        }
        Repeater {
            model: page.toolchains
            Row_ {
                name: modelData.name
                detail: modelData.packages.join(", ")
                state_: modelData.installed ? "installed" : "missing"
                good: modelData.installed
            }
        }
    }

    ColumnLayout {
        Layout.fillWidth: true
        spacing: Forma.space3
        RowLayout {
            Layout.fillWidth: true
            spacing: Forma.space2
            SectionTitle {
                text: "Services"
                detail: page.services.length === 0 ? "This project declares none."
                        : !page.podman ? "Podman is not installed: install the podman package to run services."
                        : !page.trusted ? "Trust the project to start them." : ""
            }
            // Keeps the actions on the right when there is no detail line.
            Item { visible: page.services.length > 0 && page.trusted && page.podman; Layout.fillWidth: true }
            FormaButton {
                visible: page.services.length > 0
                variant: "tonal"
                text: "Start all"
                enabled: page.idle && page.trusted && page.podman
                onClicked: Studio.startServices()
            }
            FormaButton {
                // Stopping runs nothing from the project, so it needs no trust (D-024).
                visible: page.services.length > 0
                variant: "outlined"
                text: "Stop all"
                enabled: page.idle && page.podman
                onClicked: Studio.stopServices()
            }
        }
        Repeater {
            model: page.services
            Row_ {
                name: modelData.name
                // The banner already lists these while the project is untrusted.
                detail: page.trusted ? modelData.image + "  ·  " + (modelData.ports.join(", ") || "no ports") : ""
                state_: modelData.state || "unknown"
                good: modelData.state === "running"
            }
        }
    }
}
