import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0
import "../components"

// Bluetooth through BlueZ's bluetoothctl (one command per call).
ControlPage {
    id: page
    title: "Bluetooth"

    property bool available: Sys.has("bluetoothctl")
    property string error: available ? "" : "BlueZ (bluetoothctl) is not installed."
    property bool controller: false
    property bool powered: false
    property var devices: []     // {mac, name, paired, connected}
    property bool scanning: false
    property string busy: ""

    function bt(args, cb, timeout) {
        Sys.run("bluetoothctl", args, function (r) {
            if (r.code !== 0 && cb === undefined) page.error = (r.err || r.out).trim()
            if (cb) cb(r)
        }, "", timeout || 30000)
    }
    function parseDevices(out) {
        const list = []
        for (const l of out.split("\n")) {
            const m = /^Device ([0-9A-F:]{17}) (.*)$/.exec(l.trim())
            if (m) list.push({ mac: m[1], name: m[2] })
        }
        return list
    }
    function refresh() {
        if (!available) return
        bt(["show"], function (r) {
            page.controller = r.code === 0 && r.out.indexOf("Controller") >= 0
            page.powered = /Powered: yes/.test(r.out)
            if (!page.controller) { page.devices = []; return }
            bt(["devices"], function (all) {
                bt(["devices", "Paired"], function (paired) {
                    bt(["devices", "Connected"], function (conn) {
                        const p = parseDevices(paired.out).map(d => d.mac)
                        const c = parseDevices(conn.out).map(d => d.mac)
                        page.devices = parseDevices(all.out)
                            .filter(d => d.name.replace(/-/g, ":") !== d.mac)   // unnamed beacons
                            .map(d => ({ mac: d.mac, name: d.name, paired: p.includes(d.mac), connected: c.includes(d.mac) }))
                            .sort((a, b) => (b.connected - a.connected) || (b.paired - a.paired) || a.name.localeCompare(b.name))
                    })
                })
            })
        })
    }
    function scan() {
        page.scanning = true
        bt(["--timeout", "12", "scan", "on"], function () { page.scanning = false; page.refresh() }, 20000)
    }
    function act(mac, steps) {
        page.error = ""
        page.busy = mac
        const next = function (i) {
            if (i >= steps.length) { page.busy = ""; page.refresh(); return }
            bt([steps[i], mac], function (r) {
                if (r.code !== 0) { page.error = (r.err || r.out).trim().split("\n").pop(); page.busy = ""; page.refresh(); return }
                next(i + 1)
            }, 45000)
        }
        next(0)
    }

    Component.onCompleted: refresh()
    Timer { interval: 6000; running: page.visible && page.available && !page.scanning; repeat: true; onTriggered: page.refresh() }

    ErrorBanner { message: page.error }
    Text {
        visible: page.available && !page.controller
        Layout.fillWidth: true
        wrapMode: Text.Wrap
        text: "No Bluetooth adapter found. If this computer has one, it may be switched off in the firmware or blocked (rfkill)."
        font.family: Forma.fontFamily; font.pixelSize: Forma.bodyMedium; color: Forma.onSurfaceVariant
    }

    SettingRow {
        visible: page.controller
        label: "Bluetooth"
        FormaSwitch {
            checked: page.powered
            onToggled: (on) => page.bt(["power", on ? "on" : "off"], () => page.refresh())
        }
    }
    SectionTitle { visible: page.controller && page.powered; text: "Devices"; detail: "Put a device in pairing mode, then search. Paired devices reconnect on their own." }
    FormaButton {
        visible: page.controller && page.powered
        variant: "tonal"
        text: page.scanning ? "Searching… (12 s)" : "Search for devices"
        enabled: !page.scanning
        onClicked: page.scan()
    }
    Repeater {
        model: page.controller && page.powered ? page.devices : []
        ItemCard {
            title: modelData.name
            detail: (modelData.connected ? "Connected" : modelData.paired ? "Paired" : "Not paired") + " · " + modelData.mac
            highlighted: modelData.connected
            FormaButton {
                visible: !modelData.paired
                variant: "tonal"
                text: page.busy === modelData.mac ? "Pairing…" : "Pair"
                enabled: page.busy === ""
                onClicked: page.act(modelData.mac, ["pair", "trust", "connect"])
            }
            FormaButton {
                visible: modelData.paired
                variant: modelData.connected ? "outlined" : "tonal"
                text: page.busy === modelData.mac ? "…" : modelData.connected ? "Disconnect" : "Connect"
                enabled: page.busy === ""
                onClicked: page.act(modelData.mac, [modelData.connected ? "disconnect" : "connect"])
            }
            FormaButton {
                visible: modelData.paired
                variant: "text"
                text: "Forget"
                enabled: page.busy === ""
                onClicked: page.act(modelData.mac, ["remove"])
            }
        }
    }
}
