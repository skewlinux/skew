import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0
import "../components"

// Keyboard: shortcut preset, layout and key repeat, via org.skewlinux.Settings1.
ControlPage {
    id: page
    title: "Keyboard"

    readonly property var v: Settings.values
    // docs/KEYBINDINGS.md has the full tables.
    readonly property var presets: [
        { key: "skew",     name: "Skew",     info: "Omarchy's bindings plus Skew extras. The default." },
        { key: "omarchy",  name: "Omarchy",  info: "Exactly Omarchy's bindings." },
        { key: "hyprland", name: "Hyprland", info: "Hyprland's example config (Super as main modifier)." },
        { key: "windows",  name: "Windows",  info: "Windows-style shortcuts (Alt+Tab, Alt+F4, Ctrl+Alt+T)." },
        { key: "macos",    name: "macOS",    info: "Mac-style shortcuts, with Super as Cmd." }
    ]

    ErrorBanner {
        message: Settings.lastError === "" ? ""
               : Settings.available ? Settings.lastError
               : "The settings service (org.skewlinux.Settings1) is not available: " + Settings.lastError
    }

    SectionTitle {
        text: "Shortcuts"
        detail: "Which set of keyboard shortcuts the desktop uses. Changes apply immediately."
    }
    ColumnLayout {
        Layout.fillWidth: true
        spacing: Forma.space2
        Repeater {
            model: page.presets
            RowLayout {
                spacing: Forma.space3
                FormaRadio {
                    enabled: Settings.available
                    text: modelData.name
                    checked: page.v["keybindings.preset"] === modelData.key
                    onClicked: Settings.set("keybindings.preset", modelData.key)
                    Layout.preferredWidth: 140
                }
                Text {
                    text: modelData.info
                    font.family: Forma.fontFamily
                    font.pixelSize: Forma.bodySmall
                    color: Forma.onSurfaceVariant
                }
            }
        }
    }

    SectionTitle {
        text: "Layout"
        detail: "XKB layout codes, comma-separated for several (for example us,de). Empty uses the system default."
    }
    SettingRow {
        label: "Layouts"
        FormaTextField {
            width: 200
            enabled: Settings.available
            placeholderText: "e.g. us,de"
            text: page.v["input.keyboard.layout"] || ""
            onAccepted: Settings.set("input.keyboard.layout", text.trim().toLowerCase())
        }
    }
    SettingRow {
        label: "Options"
        FormaTextField {
            width: 320
            enabled: Settings.available
            placeholderText: "e.g. caps:escape"
            text: page.v["input.keyboard.options"] || ""
            onAccepted: Settings.set("input.keyboard.options", text.trim())
        }
    }

    SectionTitle { text: "Key repeat" }
    RepeatRow { label: "Delay"; key: "input.keyboard.repeat_delay"; from: 100; to: 2000; step: 10; unit: " ms" }
    RepeatRow { label: "Rate"; key: "input.keyboard.repeat_rate"; from: 1; to: 100; step: 1; unit: " per second" }

    component RepeatRow: SettingRow {
        id: row
        property string key
        property real from
        property real to
        property real step: 1
        property string unit: ""
        RowLayout {
            spacing: Forma.space3
            FormaSlider {
                id: slider
                Layout.preferredWidth: 280
                enabled: Settings.available
                from: row.from
                to: row.to
                stepSize: row.step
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
}
