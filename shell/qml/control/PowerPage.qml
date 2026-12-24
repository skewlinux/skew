import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0
import "../components"

// Power: battery (UPower's upower) and power mode (power-profiles-daemon).
ControlPage {
    id: page
    title: "Power"

    property var batteries: []      // {name, percent, state, time}
    property bool profilesAvailable: Sys.has("powerprofilesctl")
    property var profiles: []
    property string profile: ""
    property string error: ""

    function refresh() {
        if (Sys.has("upower"))
            Sys.run("upower", ["-e"], function (r) {
                const paths = r.out.split("\n").filter(p => /battery_/.test(p))
                const found = []
                if (paths.length === 0) page.batteries = []
                paths.forEach(function (path) {
                    Sys.run("upower", ["-i", path], function (i) {
                        const get = (k) => { const m = new RegExp("^\\s*" + k + ":\\s*(.*)$", "m").exec(i.out); return m ? m[1].trim() : "" }
                        if (get("present") === "no") return
                        found.push({ name: get("model") || "Battery", percent: get("percentage"), state: get("state"),
                                     time: get("time to empty") || get("time to full") })
                        page.batteries = found.slice()
                    })
                })
            })
        if (profilesAvailable) {
            Sys.run("powerprofilesctl", ["get"], (r) => page.profile = r.out.trim())
            Sys.run("powerprofilesctl", ["list"], function (r) {
                const names = []
                for (const l of r.out.split("\n")) { const m = /^\s*\*?\s*([a-z-]+):$/.exec(l); if (m) names.push(m[1]) }
                page.profiles = ["power-saver", "balanced", "performance"].filter(p => names.includes(p))
            })
        }
    }
    Component.onCompleted: refresh()
    Timer { interval: 15000; running: page.visible; repeat: true; onTriggered: page.refresh() }

    ErrorBanner { message: page.error }

    SectionTitle { text: "Battery" }
    Text {
        visible: page.batteries.length === 0
        text: "No battery: this computer runs on mains power."
        font.family: Forma.fontFamily; font.pixelSize: Forma.bodyMedium; color: Forma.onSurfaceVariant
    }
    Repeater {
        model: page.batteries
        ColumnLayout {
            Layout.fillWidth: true
            spacing: Forma.space2
            ItemCard {
                title: modelData.percent + "  ·  " + modelData.state.replace(/-/g, " ")
                detail: modelData.name + (modelData.time ? " · " + modelData.time + (modelData.state === "charging" ? " until full" : " left") : "")
            }
            FormaProgress { Layout.fillWidth: true; value: (parseFloat(modelData.percent) || 0) / 100 }
        }
    }

    SectionTitle { text: "Power mode"; detail: page.profilesAvailable ? "Balanced suits most use. Power saver stretches the battery; Performance runs the CPU faster and warmer." : "power-profiles-daemon is not installed." }
    RowLayout {
        visible: page.profiles.length > 0
        spacing: Forma.space2
        Repeater {
            model: page.profiles
            FormaChip {
                text: ({ "power-saver": "Power saver", balanced: "Balanced", performance: "Performance" })[modelData]
                selected: page.profile === modelData
                onClicked: Sys.run("powerprofilesctl", ["set", modelData], function (r) {
                    if (r.code !== 0) page.error = (r.err || r.out).trim()
                    page.refresh()
                })
            }
        }
    }
}
