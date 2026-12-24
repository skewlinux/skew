import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0
import "../components"

// Default apps: which installed app opens links and common file types
// (xdg-settings for the browser, xdg-mime for file types; both write
// ~/.config/mimeapps.list, which every desktop app reads).
ControlPage {
    id: page
    title: "Default Apps"

    readonly property var kinds: [
        { label: "Web", mime: "x-scheme-handler/https", also: ["x-scheme-handler/http", "text/html"] },
        { label: "Files", mime: "inode/directory", also: [] },
        { label: "Text", mime: "text/plain", also: [] },
        { label: "Images", mime: "image/png", also: ["image/jpeg", "image/gif", "image/webp"] },
        { label: "Video", mime: "video/mp4", also: ["video/x-matroska", "video/webm"] },
        { label: "Music", mime: "audio/mpeg", also: ["audio/flac", "audio/ogg"] },
        { label: "PDF", mime: "application/pdf", also: [] },
        { label: "Email", mime: "x-scheme-handler/mailto", also: [] }
    ]
    property var current: ({})
    property string error: ""

    function refresh() {
        for (const k of kinds)
            Sys.run("xdg-mime", ["query", "default", k.mime], function (r) {
                const c = Object.assign({}, page.current); c[k.mime] = r.out.trim(); page.current = c
            })
    }
    function choose(kind, id) {
        const mimes = [kind.mime].concat(kind.also)
        Sys.run("xdg-mime", ["default", id].concat(mimes), function (r) {
            page.error = r.code === 0 ? "" : (r.err || r.out).trim()
            page.refresh()
        })
    }
    Component.onCompleted: refresh()

    ErrorBanner { message: page.error }
    Text {
        visible: !Sys.has("xdg-mime")
        text: "xdg-utils is not installed."
        font.family: Forma.fontFamily; font.pixelSize: Forma.bodyMedium; color: Forma.error
    }
    Repeater {
        model: page.kinds
        ColumnLayout {
            id: kindCol
            property var kind: modelData
            property var apps: Sys.appsFor(modelData.mime)
            Layout.fillWidth: true
            spacing: Forma.space2
            SectionTitle {
                text: modelData.label
                detail: kindCol.apps.length === 0 ? "No installed app opens these." : ""
            }
            Flow {
                Layout.fillWidth: true
                spacing: Forma.space2
                Repeater {
                    model: kindCol.apps
                    FormaChip {
                        text: modelData.name
                        selected: page.current[kindCol.kind.mime] === modelData.id
                        onClicked: page.choose(kindCol.kind, modelData.id)
                    }
                }
            }
        }
    }
}
