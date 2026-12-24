import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0
import "../components"

// Mouse & Touchpad, via org.skewlinux.Settings1 ([input.mouse] and
// [input.touchpad] in compositor.toml). The compositor applies them to every
// libinput device that supports each option, at once.
ControlPage {
    id: page
    title: "Mouse & Touchpad"

    readonly property var v: Settings.values

    ErrorBanner {
        message: Settings.lastError === "" ? ""
               : Settings.available ? Settings.lastError
               : "The settings service (org.skewlinux.Settings1) is not available: " + Settings.lastError
    }

    SectionTitle { text: "Mouse" }
    SettingRow {
        label: "Pointer speed"
        RowLayout {
            width: 360
            Text { text: "Slow"; font.family: Forma.fontFamily; font.pixelSize: Forma.bodySmall; color: Forma.onSurfaceVariant }
            FormaSlider {
                Layout.fillWidth: true
                enabled: Settings.available
                from: -1; to: 1; stepSize: 0.1
                value: page.v["input.mouse.speed"] ?? 0
                onCommitted: (val) => Settings.set("input.mouse.speed", Math.round(val * 10) / 10)
            }
            Text { text: "Fast"; font.family: Forma.fontFamily; font.pixelSize: Forma.bodySmall; color: Forma.onSurfaceVariant }
        }
    }
    SettingRow {
        label: "Natural scrolling"
        FormaSwitch {
            enabled: Settings.available
            text: "Content moves with your fingers, like a phone"
            checked: page.v["input.mouse.natural_scroll"] === true
            onToggled: (on) => Settings.set("input.mouse.natural_scroll", on)
        }
    }

    SectionTitle { text: "Touchpad"; detail: "Laptops only; ignored when there is no touchpad." }
    SettingRow {
        label: "Pointer speed"
        RowLayout {
            width: 360
            Text { text: "Slow"; font.family: Forma.fontFamily; font.pixelSize: Forma.bodySmall; color: Forma.onSurfaceVariant }
            FormaSlider {
                Layout.fillWidth: true
                enabled: Settings.available
                from: -1; to: 1; stepSize: 0.1
                value: page.v["input.touchpad.speed"] ?? 0
                onCommitted: (val) => Settings.set("input.touchpad.speed", Math.round(val * 10) / 10)
            }
            Text { text: "Fast"; font.family: Forma.fontFamily; font.pixelSize: Forma.bodySmall; color: Forma.onSurfaceVariant }
        }
    }
    SettingRow {
        label: "Tap to click"
        FormaSwitch {
            enabled: Settings.available
            checked: page.v["input.touchpad.tap_to_click"] !== false
            onToggled: (on) => Settings.set("input.touchpad.tap_to_click", on)
        }
    }
    SettingRow {
        label: "Natural scrolling"
        FormaSwitch {
            enabled: Settings.available
            checked: page.v["input.touchpad.natural_scroll"] !== false
            onToggled: (on) => Settings.set("input.touchpad.natural_scroll", on)
        }
    }
    SettingRow {
        label: "Disable while typing"
        FormaSwitch {
            enabled: Settings.available
            checked: page.v["input.touchpad.disable_while_typing"] !== false
            onToggled: (on) => Settings.set("input.touchpad.disable_while_typing", on)
        }
    }
}
