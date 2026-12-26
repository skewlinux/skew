import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0
import "../components"

// Desktop: mode, spacing and default apps, via org.skewlinux.Settings1
// (`Settings`, compositor.toml). The compositor applies every change live.
ControlPage {
    id: page
    title: "Desktop"

    readonly property var v: Settings.values
    readonly property var modeKeys: ["classic", "modern", "tiling"]
    readonly property var modeInfo: [
        "A panel along the bottom with your windows; windows float and overlap.",
        "A slim top bar and a dock; windows float.",
        "Windows tile side by side automatically, keyboard first."
    ]

    ErrorBanner {
        message: Settings.lastError === "" ? ""
               : Settings.available ? Settings.lastError
               : "The settings service (org.skewlinux.Settings1) is not available: " + Settings.lastError
    }

    SectionTitle { text: "Mode" }
    SettingRow {
        label: "Desktop mode"
        ColumnLayout {
            width: parent.width
            spacing: Forma.space2
            FormaSegmentedControl {
                id: modeSeg
                enabled: Settings.available
                model: ["Classic", "Modern", "Tiling"]
                currentIndex: Math.max(0, page.modeKeys.indexOf(page.v["general.mode"]))
                onActivated: function(i) { Settings.set("general.mode", page.modeKeys[i]) }
            }
            Text {
                text: page.modeInfo[modeSeg.currentIndex]
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                font.family: Forma.fontFamily
                font.pixelSize: Forma.bodySmall
                color: Forma.onSurfaceVariant
            }
        }
    }

    SectionTitle {
        text: "Spacing"
        detail: "Gaps and borders apply to tiled windows."
    }
    NumberRow { label: "Outer gap"; key: "layout.outer_gap"; to: 48; unit: " px" }
    NumberRow { label: "Inner gap"; key: "layout.inner_gap"; to: 48; unit: " px" }
    NumberRow { label: "Border"; key: "layout.border_width"; to: 8; unit: " px" }

    SectionTitle {
        text: "Default apps"
        detail: "Commands run by Super+Enter and Super+Shift+Enter."
    }
    CommandRow { label: "Terminal"; key: "general.terminal" }
    CommandRow { label: "Browser"; key: "general.browser" }

    // A whole-number slider bound to one setting; writes once per gesture.
    component NumberRow: SettingRow {
        id: row
        property string key
        property real to: 100
        property real from: 0
        property string unit: ""
        RowLayout {
            spacing: Forma.space3
            FormaSlider {
                id: slider
                Layout.preferredWidth: 280
                enabled: Settings.available
                from: row.from
                to: row.to
                stepSize: 1
                value: page.v[row.key] !== undefined ? page.v[row.key] : row.from
                onCommitted: function(x) { Settings.set(row.key, Math.round(x)) }
            }
            Text {
                text: Math.round(slider.value) + row.unit
                font.family: Forma.fontFamily
                font.pixelSize: Forma.bodyMedium
                color: Forma.onSurfaceVariant
            }
        }
        Connections {
            target: Settings
            function onValuesChanged() { slider.value = page.v[row.key] }
        }
    }

    // A command field: Enter saves, the service validates.
    component CommandRow: SettingRow {
        id: crow
        property string key
        FormaTextField {
            width: 280
            enabled: Settings.available
            text: page.v[crow.key] || ""
            onAccepted: if (text !== page.v[crow.key]) Settings.set(crow.key, text)
        }
    }
}
