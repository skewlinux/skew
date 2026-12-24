import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0
import "../components"

// About: the system, the hardware, and the computer's name (hostnamectl).
ControlPage {
    id: page
    title: "About"

    property string os: ""
    property string hostname: ""
    property string model: ""
    property string cpu: ""
    property string memory: ""
    property string disk: ""
    property string kernel: ""
    property string graphics: ""
    property string error: ""

    function field(text, key) { const m = new RegExp("^" + key + "\\s*[:=]\\s*\"?([^\"\\n]*)", "m").exec(text); return m ? m[1].trim() : "" }
    function refresh() {
        page.os = field(Sys.readFile("/etc/os-release"), "PRETTY_NAME")
        page.cpu = field(Sys.readFile("/proc/cpuinfo"), "model name")
        const kb = parseInt(field(Sys.readFile("/proc/meminfo"), "MemTotal")) || 0
        page.memory = (kb / 1048576).toFixed(1) + " GB"
        page.model = [Sys.readFile("/sys/class/dmi/id/sys_vendor").trim(), Sys.readFile("/sys/class/dmi/id/product_name").trim()].filter(s => s).join(" ")
        Sys.run("hostnamectl", ["hostname"], (r) => page.hostname = r.out.trim())
        Sys.run("uname", ["-r"], (r) => page.kernel = r.out.trim())
        Sys.run("df", ["-h", "--output=size,avail", "/"], function (r) {
            const f = (r.out.split("\n")[1] || "").trim().split(/\s+/)
            page.disk = f.length === 2 ? f[0] + " (" + f[1] + " free)" : ""
        })
        Sys.run("sh", ["-c", "for d in /sys/class/drm/card[0-9]; do basename \"$(readlink -f $d/device/driver)\"; done | sort -u"],
                (r) => page.graphics = r.out.trim().split("\n").join(", "))
    }
    Component.onCompleted: refresh()

    ErrorBanner { message: page.error }
    Image {
        Layout.alignment: Qt.AlignLeft
        source: "image://skew/bird/" + Forma.primary.toString().replace("#", "").slice(-6)
        sourceSize: Qt.size(56, 56)
    }
    SectionTitle { text: "Computer name"; detail: "How this computer appears on the network." }
    RowLayout {
        Layout.fillWidth: true
        spacing: Forma.space2
        FormaTextField { id: nameField; Layout.fillWidth: true; text: page.hostname }
        FormaButton {
            text: "Rename"
            enabled: nameField.text !== page.hostname && /^[a-zA-Z0-9][a-zA-Z0-9-]{0,62}$/.test(nameField.text)
            onClicked: Sys.run("hostnamectl", ["set-hostname", nameField.text], function (r) {
                page.error = r.code === 0 ? "" : (r.err || r.out).trim()
                page.refresh()
            }, "", 120000)
        }
    }
    SectionTitle { text: "System" }
    SettingRow { label: "Operating system"; Text { text: page.os; font.family: Forma.fontFamily; font.pixelSize: Forma.bodyLarge; color: Forma.onSurface; topPadding: Forma.space2 } }
    SettingRow { label: "Kernel"; Text { text: page.kernel; font.family: Forma.fontFamily; font.pixelSize: Forma.bodyLarge; color: Forma.onSurface; topPadding: Forma.space2 } }
    SectionTitle { text: "Hardware" }
    SettingRow { visible: page.model !== ""; label: "Model"; Text { text: page.model; font.family: Forma.fontFamily; font.pixelSize: Forma.bodyLarge; color: Forma.onSurface; topPadding: Forma.space2 } }
    SettingRow { label: "Processor"; Text { text: page.cpu; font.family: Forma.fontFamily; font.pixelSize: Forma.bodyLarge; color: Forma.onSurface; topPadding: Forma.space2; wrapMode: Text.Wrap; width: parent ? parent.width : 300 } }
    SettingRow { label: "Memory"; Text { text: page.memory; font.family: Forma.fontFamily; font.pixelSize: Forma.bodyLarge; color: Forma.onSurface; topPadding: Forma.space2 } }
    SettingRow { label: "Graphics driver"; Text { text: page.graphics; font.family: Forma.fontFamily; font.pixelSize: Forma.bodyLarge; color: Forma.onSurface; topPadding: Forma.space2 } }
    SettingRow { label: "Disk"; Text { text: page.disk; font.family: Forma.fontFamily; font.pixelSize: Forma.bodyLarge; color: Forma.onSurface; topPadding: Forma.space2 } }
}
