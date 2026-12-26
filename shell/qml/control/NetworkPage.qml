import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0
import "../components"

// Network: Wi-Fi, wired and VPN through NetworkManager (nmcli, terse mode).
ControlPage {
    id: page
    title: "Network"

    property bool available: Sys.has("nmcli")
    property string error: available ? "" : "NetworkManager's nmcli is not installed."
    property bool wifiOn: false
    property bool airplane: false
    property var networks: []     // {ssid, signal, secure, active}
    property var devices: []      // {device, type, state, connection}
    property var saved: []        // {name, type, active}
    property string connecting: ""
    property string askPassword: ""
    property bool scanning: false
    readonly property bool hasWifi: devices.some(d => d.type === "wifi")

    function nm(args, cb, input) {
        Sys.run("nmcli", args, function (r) {
            if (r.code !== 0)
                page.error = (r.err || r.out).trim() || ("nmcli " + args.join(" ") + " failed")
            else if (cb)
                cb(r.out)
        }, input || "")
    }
    function lines(out) { return out.split("\n").filter(l => l.length > 0).map(l => Sys.splitTerse(l)) }

    function refresh() {
        if (!available) return
        nm(["-t", "-f", "WIFI,WWAN", "radio"], function (out) {
            const f = lines(out)[0] || []
            page.wifiOn = f[0] === "enabled"
            page.airplane = f[0] === "disabled" && f[1] !== "enabled"
        })
        nm(["-t", "-f", "DEVICE,TYPE,STATE,CONNECTION", "device"], function (out) {
            page.devices = lines(out).filter(f => f[1] !== "loopback" && f[1] !== "wifi-p2p")
                .map(f => ({ device: f[0], type: f[1], state: f[2], connection: f[3] }))
        })
        nm(["-t", "-f", "NAME,TYPE,ACTIVE", "connection", "show"], function (out) {
            page.saved = lines(out).filter(f => f[1] !== "loopback")
                .map(f => ({ name: f[0], type: f[1], active: f[2] === "yes" }))
        })
        scan(false)
    }
    function scan(rescan) {
        page.scanning = true
        Sys.run("nmcli", ["-t", "-f", "IN-USE,SSID,SIGNAL,SECURITY", "device", "wifi", "list", "--rescan", rescan ? "yes" : "auto"], function (r) {
            page.scanning = false
            if (r.code !== 0) { page.networks = []; return }
            const best = {}
            for (const f of lines(r.out)) {
                if (f[1] === "") continue   // hidden network
                const n = { ssid: f[1], signal: parseInt(f[2]) || 0, secure: f[3] !== "" && f[3] !== "--", active: f[0] === "*" }
                if (!best[n.ssid] || n.active || n.signal > best[n.ssid].signal) best[n.ssid] = n
            }
            page.networks = Object.values(best).sort((a, b) => (b.active - a.active) || (b.signal - a.signal))
        }, "", 45000)
    }
    function isSaved(ssid) { return page.saved.some(s => s.name === ssid) }
    function connect(n, password) {
        page.error = ""
        page.connecting = n.ssid
        const args = isSaved(n.ssid) && password === undefined
            ? ["connection", "up", "id", n.ssid]
            : ["device", "wifi", "connect", n.ssid].concat(password ? ["password", password] : [])
        Sys.run("nmcli", args, function (r) {
            page.connecting = ""
            if (r.code !== 0) {
                const msg = (r.err || r.out).trim()
                // NetworkManager says "Secrets were required" for a missing or wrong password.
                if (n.secure && /secret|password|802-11-wireless-security/i.test(msg)) page.askPassword = n.ssid
                else page.error = msg
            } else {
                page.askPassword = ""
            }
            page.refresh()
        }, "", 60000)
    }

    Component.onCompleted: refresh()
    Timer { interval: 8000; running: page.visible && page.available; repeat: true; onTriggered: page.refresh() }

    ErrorBanner { message: page.error }

    // No Wi-Fi hardware (desktops on a cable, VMs): no Wi-Fi section at all.
    SectionTitle { visible: page.hasWifi; text: "Wi-Fi"; detail: "Networks in range. Secured networks ask for their password once; NetworkManager remembers it." }
    SettingRow {
        visible: page.hasWifi
        label: "Wi-Fi"
        FormaSwitch {
            enabled: page.available
            checked: page.wifiOn
            onToggled: (on) => page.nm(["radio", "wifi", on ? "on" : "off"], () => page.refresh())
        }
    }
    SettingRow {
        visible: page.hasWifi
        label: "Airplane mode"
        FormaSwitch {
            enabled: page.available
            checked: page.airplane
            onToggled: (on) => page.nm(["radio", "all", on ? "off" : "on"], () => page.refresh())
        }
    }
    RowLayout {
        visible: page.hasWifi && page.wifiOn
        FormaButton {
            variant: "tonal"
            text: page.scanning ? "Searching…" : "Search again"
            enabled: !page.scanning
            onClicked: page.scan(true)
        }
    }
    Text {
        visible: page.hasWifi && page.wifiOn && page.networks.length === 0 && !page.scanning
        text: "No Wi-Fi networks found."
        font.family: Forma.fontFamily; font.pixelSize: Forma.bodyMedium; color: Forma.onSurfaceVariant
    }
    Repeater {
        model: page.hasWifi && page.wifiOn ? page.networks : []
        ColumnLayout {
            Layout.fillWidth: true
            spacing: Forma.space2
            ItemCard {
                title: modelData.ssid
                detail: (modelData.active ? "Connected · " : "") + "Signal " + modelData.signal + "%"
                        + (modelData.secure ? " · Secured" : " · Open") + (page.isSaved(modelData.ssid) && !modelData.active ? " · Saved" : "")
                highlighted: modelData.active
                FormaButton {
                    visible: !modelData.active
                    variant: "tonal"
                    text: page.connecting === modelData.ssid ? "Connecting…" : "Connect"
                    enabled: page.connecting === ""
                    onClicked: {
                        if (modelData.secure && !page.isSaved(modelData.ssid)) page.askPassword = modelData.ssid
                        else page.connect(modelData)
                    }
                }
                FormaButton {
                    visible: modelData.active
                    variant: "outlined"
                    text: "Disconnect"
                    onClicked: page.nm(["connection", "down", "id", modelData.ssid], () => page.refresh())
                }
            }
            RowLayout {
                visible: page.askPassword === modelData.ssid
                Layout.fillWidth: true
                spacing: Forma.space2
                FormaTextField {
                    id: pw
                    Layout.fillWidth: true
                    placeholderText: "Password for " + modelData.ssid
                    echoMode: TextInput.Password
                    onAccepted: page.connect(modelData, text)
                }
                FormaButton { text: "Join"; onClicked: page.connect(modelData, pw.text) }
                FormaButton { variant: "text"; text: "Cancel"; onClicked: page.askPassword = "" }
            }
        }
    }

    SectionTitle { text: "Connections"; detail: "Network hardware and what it is connected to." }
    Repeater {
        model: page.devices
        ItemCard {
            title: ({ ethernet: "Wired", wifi: "Wi-Fi", wireguard: "WireGuard VPN", vpn: "VPN", bridge: "Bridge", tun: "Tunnel" })[modelData.type] || modelData.type
            detail: modelData.device + " · " + modelData.state + (modelData.connection ? " · " + modelData.connection : "")
            highlighted: modelData.state === "connected"
        }
    }

    SectionTitle { text: "Saved networks and VPNs"; detail: "Forget removes the saved password and settings." }
    Repeater {
        model: page.saved
        ItemCard {
            title: modelData.name
            detail: ({ "802-11-wireless": "Wi-Fi", "802-3-ethernet": "Wired", wireguard: "WireGuard VPN", vpn: "VPN" })[modelData.type] || modelData.type
            highlighted: modelData.active
            FormaButton {
                visible: (modelData.type === "vpn" || modelData.type === "wireguard")
                variant: "tonal"
                text: modelData.active ? "Disconnect" : "Connect"
                onClicked: page.nm(["connection", modelData.active ? "down" : "up", "id", modelData.name], () => page.refresh())
            }
            FormaButton {
                variant: "text"
                text: "Forget"
                onClicked: page.nm(["connection", "delete", "id", modelData.name], () => page.refresh())
            }
        }
    }

    SectionTitle { text: "Add a VPN"; detail: "Import a WireGuard (.conf) or OpenVPN (.ovpn) file. OpenVPN needs the network-manager-openvpn package." }
    RowLayout {
        Layout.fillWidth: true
        spacing: Forma.space2
        FormaTextField { id: vpnFile; Layout.fillWidth: true; placeholderText: "/home/you/Downloads/vpn.conf" }
        FormaButton {
            text: "Import"
            enabled: vpnFile.text !== ""
            onClicked: page.nm(["connection", "import", "type", vpnFile.text.endsWith(".ovpn") ? "openvpn" : "wireguard", "file", vpnFile.text],
                               () => { vpnFile.text = ""; page.refresh() })
        }
    }
}
