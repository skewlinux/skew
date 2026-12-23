import QtQuick
import QtQuick.Window
import QtQuick.Layouts
import QtQuick.Dialogs
import Skew.Forma 1.0
import "../components"
import "../control"

// Skew Studio: recent projects on the left, the open project on the right.
// `Studio` runs the skew CLI; this only shows its answers.
Window {
    id: root

    visible: true
    width: 1040
    height: 720
    minimumWidth: 720
    minimumHeight: 480
    title: "Skew Studio"
    color: Forma.surface

    // The Qt file dialogs take their colours from here.
    palette.window: Forma.surfaceContainerHigh
    palette.windowText: Forma.onSurface
    palette.base: Forma.surfaceContainer
    palette.text: Forma.onSurface
    palette.button: Forma.secondaryContainer
    palette.buttonText: Forma.onSecondaryContainer
    palette.highlight: Forma.primary
    palette.highlightedText: Forma.onPrimary
    palette.light: Forma.surfaceContainerHighest
    palette.midlight: Forma.surfaceContainerHigh
    palette.mid: Forma.outlineVariant
    palette.dark: Forma.onSurfaceVariant

    readonly property bool idle: Studio.busy === ""

    // project.toml may have been edited while the window was in the background.
    onActiveChanged: if (active && !dialog.open) Studio.refresh()

    function askNewProject(folder) {
        dialog.ask("new", "New project", Studio.localPath(folder), "Create project",
                   { folder: folder, name: Studio.projectNameFor(Studio.folderName(folder)) })
    }

    RowLayout {
        anchors.fill: parent
        spacing: 0

        Rectangle {
            Layout.fillHeight: true
            Layout.preferredWidth: 240
            color: Forma.surfaceContainerLow

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: Forma.space3
                spacing: Forma.space2

                Text {
                    Layout.leftMargin: Forma.space3
                    Layout.topMargin: Forma.space2
                    Layout.bottomMargin: Forma.space3
                    text: "Studio"
                    font.family: Forma.fontFamily
                    font.pixelSize: Forma.titleLarge
                    font.weight: Font.DemiBold
                    color: Forma.onSurface
                }
                FormaButton {
                    Layout.fillWidth: true
                    text: "Open folder…"
                    enabled: root.idle
                    onClicked: openDialog.open()
                }
                FormaButton {
                    Layout.fillWidth: true
                    variant: "tonal"
                    text: "New project…"
                    enabled: root.idle
                    onClicked: newDialog.open()
                }
                FormaButton {
                    Layout.fillWidth: true
                    variant: "text"
                    text: "Restore…"
                    enabled: root.idle
                    onClicked: archiveDialog.open()
                }
                Text {
                    visible: Studio.recent.length > 0
                    Layout.leftMargin: Forma.space3
                    Layout.topMargin: Forma.space3
                    text: "Recent"
                    font.family: Forma.fontFamily
                    font.pixelSize: Forma.labelMedium
                    color: Forma.onSurfaceVariant
                }
                ListView {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true
                    spacing: Forma.space1
                    boundsBehavior: Flickable.StopAtBounds
                    model: Studio.recent
                    delegate: FormaMenuItem {
                        width: ListView.view.width
                        text: modelData.name
                        // Two folders of the same name: say where each one is.
                        subtitle: Studio.recent.filter(r => r.name === modelData.name).length > 1
                                  ? modelData.path.split("/").slice(-2, -1)[0] : ""
                        selected: modelData.path === Studio.path
                        enabled: root.idle
                        onClicked: Studio.openPath(modelData.path)
                    }
                }
            }
        }

        Loader {
            Layout.fillWidth: true
            Layout.fillHeight: true
            source: Studio.project.name !== undefined ? "ProjectPage.qml" : "EmptyPage.qml"
        }
    }

    FolderDialog {
        id: openDialog
        title: "Open a project folder"
        currentFolder: Studio.homeFolder()
        acceptLabel: "Open"
        onAccepted: Studio.openFolder(selectedFolder)
    }
    FolderDialog {
        id: newDialog
        title: "Folder for the new project"
        currentFolder: Studio.homeFolder()
        acceptLabel: "Choose"
        onAccepted: root.askNewProject(selectedFolder)
    }
    FileDialog {
        id: archiveDialog
        title: "Exported project to restore"
        currentFolder: Studio.homeFolder()
        acceptLabel: "Choose"
        nameFilters: ["Project archives (*.tar.gz)", "All files (*)"]
        onAccepted: {
            restoreFolderDialog.archive = selectedFile
            restoreFolderDialog.open()
        }
    }
    FolderDialog {
        id: restoreFolderDialog
        property url archive
        title: "Restore into which folder?"
        currentFolder: Studio.homeFolder()
        acceptLabel: "Choose"
        onAccepted: {
            // "shop-2026-01-02.tar.gz" suggests "shop".
            const name = Studio.folderName(archive).replace(/(-\d{4}-\d{2}-\d{2})?\.tar\.gz$/, "")
            dialog.ask("restore", "Restore project", "Into a new folder inside " + Studio.localPath(selectedFolder),
                       "Restore", { archive: archive, folder: selectedFolder, name: name })
        }
    }
    FileDialog {
        id: exportDialog
        title: "Export the project"
        acceptLabel: "Export"
        fileMode: FileDialog.SaveFile
        defaultSuffix: "tar.gz"
        nameFilters: ["Project archives (*.tar.gz)"]
        onAccepted: Studio.exportTo(selectedFile)
    }

    // Opened by ProjectPage.
    function askExport() {
        const file = Studio.defaultExportFile()
        exportDialog.currentFolder = String(file).replace(/\/[^\/]*$/, "")
        exportDialog.selectedFile = file
        exportDialog.open()
    }
    function askInstall(toolchains) {
        const packages = []
        toolchains.filter(t => !t.installed).forEach(t => packages.push(...t.packages))
        dialog.ask("install", "Install toolchains",
                   "These Debian packages (and what they depend on) will be installed. "
                   + "You may be asked for your password.\n\n" + packages.join("\n"),
                   "Install", {})
    }

    StudioDialog {
        id: dialog
        anchors.fill: parent
        onConfirmed: function(kind, data, name, toolchains) {
            if (kind === "new")
                Studio.create(data.folder, name, toolchains)
            else if (kind === "restore")
                Studio.restore(data.archive, data.folder, name)
            else if (kind === "install")
                Studio.installToolchains()
        }
    }
}
