import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0
import "../components"

// Date & Time through systemd-timedated (timedatectl). Changing the time
// zone or NTP asks for an administrator password (polkit).
ControlPage {
    id: page
    title: "Date & Time"

    property string zone: ""
    property bool ntp: false
    property bool synced: false
    property string now: ""
    property var zones: []
    property string error: ""

    function refresh() {
        Sys.run("timedatectl", ["show"], function (r) {
            const get = (k) => { const m = new RegExp("^" + k + "=(.*)$", "m").exec(r.out); return m ? m[1] : "" }
            page.zone = get("Timezone"); page.ntp = get("NTP") === "yes"; page.synced = get("NTPSynchronized") === "yes"
        })
    }
    function tick() { page.now = Qt.formatDateTime(new Date(), "dddd d MMMM yyyy, HH:mm") }
    function set(args) {
        page.error = ""
        Sys.run("timedatectl", args, function (r) { if (r.code !== 0) page.error = (r.err || r.out).trim(); page.refresh() }, "", 120000)
    }
    Component.onCompleted: {
        refresh(); tick()
        Sys.run("timedatectl", ["list-timezones"], (r) => page.zones = r.out.split("\n").filter(z => z !== ""))
    }
    Timer { interval: 1000; running: page.visible; repeat: true; onTriggered: page.tick() }

    ErrorBanner { message: page.error }
    Text { text: page.now; font.family: Forma.fontFamily; font.pixelSize: Forma.titleLarge; color: Forma.onSurface }

    SettingRow {
        label: "Set automatically"
        RowLayout {
            FormaSwitch { checked: page.ntp; onToggled: (on) => page.set(["set-ntp", on ? "true" : "false"]) }
            Text {
                text: page.ntp ? (page.synced ? "Synchronised with internet time" : "Waiting for internet time…") : "Off"
                font.family: Forma.fontFamily; font.pixelSize: Forma.bodySmall; color: Forma.onSurfaceVariant
            }
        }
    }

    SectionTitle { text: "Time zone"; detail: "Current: " + (page.zone || "unknown") + ". Type a city or region to change it." }
    FormaTextField { id: search; Layout.fillWidth: true; placeholderText: "Search, for example Bucharest or Europe" }
    Repeater {
        model: search.text.length < 2 ? [] : page.zones.filter(z => z.toLowerCase().indexOf(search.text.toLowerCase().replace(/ /g, "_")) >= 0).slice(0, 8)
        ItemCard {
            title: modelData.replace(/_/g, " ")
            highlighted: modelData === page.zone
            FormaButton {
                visible: modelData !== page.zone
                variant: "tonal"; text: "Use"
                onClicked: { page.set(["set-timezone", modelData]); search.text = "" }
            }
        }
    }
}
