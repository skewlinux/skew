import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0
import "../components"

// Sound: devices and volumes through PipeWire. pw-dump (JSON) lists devices,
// app streams and the defaults; wpctl (WirePlumber) reads and sets volume,
// mute and the default device by node id.
ControlPage {
    id: page
    title: "Sound"

    property bool available: Sys.has("pw-dump") && Sys.has("wpctl")
    property string error: available ? "" : "PipeWire tools (pw-dump, wpctl) are not installed."
    property var outputs: []    // {id, name, desc, isDefault, volume, muted}
    property var inputs: []
    property var apps: []       // {id, desc, volume, muted}

    function refresh() {
        if (!available) return
        Sys.run("pw-dump", [], function (r) {
            if (r.code !== 0) { page.error = "PipeWire is not running: " + (r.err || "").trim(); return }
            let dump
            try { dump = JSON.parse(r.out) } catch (e) { page.error = "Could not read pw-dump output."; return }
            let defSink = "", defSource = ""
            for (const o of dump) {
                if (o.type === "PipeWire:Interface:Metadata" && o.props && o.props["metadata.name"] === "default")
                    for (const m of (o.metadata || [])) {
                        if (m.key === "default.audio.sink" && m.value) defSink = m.value.name
                        if (m.key === "default.audio.source" && m.value) defSource = m.value.name
                    }
            }
            const outs = [], ins = [], streams = []
            for (const o of dump) {
                if (o.type !== "PipeWire:Interface:Node" || !o.info || !o.info.props) continue
                const p = o.info.props, cls = p["media.class"]
                const n = { id: o.id, name: p["node.name"] || "", desc: p["node.description"] || p["node.nick"] || p["node.name"] || ("Node " + o.id), volume: 0, muted: false }
                if (cls === "Audio/Sink") { n.isDefault = n.name === defSink; outs.push(n) }
                else if (cls === "Audio/Source") { n.isDefault = n.name === defSource; ins.push(n) }
                else if (cls === "Stream/Output/Audio") { n.desc = p["application.name"] || n.desc; streams.push(n) }
            }
            page.outputs = outs; page.inputs = ins; page.apps = streams
            for (const list of ["outputs", "inputs", "apps"]) page[list].forEach((n, i) => readVolume(list, i, n.id))
        })
    }
    function readVolume(list, index, id) {
        Sys.run("wpctl", ["get-volume", String(id)], function (r) {
            const m = /Volume:\s*([0-9.]+)/.exec(r.out)
            if (!m) return
            const copy = page[list].slice()
            if (!copy[index] || copy[index].id !== id) return
            copy[index] = Object.assign({}, copy[index], { volume: parseFloat(m[1]), muted: r.out.indexOf("[MUTED]") >= 0 })
            page[list] = copy
        })
    }
    function setVolume(id, v) { Sys.run("wpctl", ["set-volume", String(id), v.toFixed(2)], () => {}) }
    function toggleMute(id) { Sys.run("wpctl", ["set-mute", String(id), "toggle"], () => page.refresh()) }
    function makeDefault(id) { Sys.run("wpctl", ["set-default", String(id)], () => page.refresh()) }

    Component.onCompleted: refresh()
    Timer { interval: 5000; running: page.visible && page.available; repeat: true; onTriggered: page.refresh() }

    ErrorBanner { message: page.error }

    component DeviceList: ColumnLayout {
        property var model: []
        property bool device: true
        property string empty: ""
        Layout.fillWidth: true
        spacing: Forma.space2
        Text {
            visible: parent.model.length === 0
            text: parent.empty
            font.family: Forma.fontFamily; font.pixelSize: Forma.bodyMedium; color: Forma.onSurfaceVariant
        }
        Repeater {
            model: parent.model
            FormaSurface {
                id: dev
                property bool dflt: !!modelData.isDefault
                Layout.fillWidth: true
                implicitHeight: col.implicitHeight + Forma.space3 * 2
                level: dflt ? 2 : 1
                borderColor: dflt ? Forma.primary : Forma.outlineVariant
                ColumnLayout {
                    id: col
                    anchors.fill: parent
                    anchors.margins: Forma.space3
                    spacing: Forma.space2
                    RowLayout {
                        Layout.fillWidth: true
                        Text {
                            Layout.fillWidth: true
                            text: modelData.desc + (dev.dflt ? "  ·  In use" : "")
                            elide: Text.ElideRight
                            font.family: Forma.fontFamily; font.pixelSize: Forma.bodyLarge; color: Forma.onSurface
                        }
                        FormaButton {
                            visible: device && !dev.dflt
                            variant: "tonal"; text: "Use"
                            onClicked: page.makeDefault(modelData.id)
                        }
                        FormaButton {
                            variant: modelData.muted ? "filled" : "outlined"
                            text: modelData.muted ? "Muted" : "Mute"
                            onClicked: page.toggleMute(modelData.id)
                        }
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        FormaSlider {
                            Layout.fillWidth: true
                            from: 0; to: 1.0; stepSize: 0.01
                            value: modelData.volume
                            onMoved: (v) => page.setVolume(modelData.id, v)
                        }
                        Text {
                            Layout.preferredWidth: 44
                            horizontalAlignment: Text.AlignRight
                            text: Math.round(modelData.volume * 100) + "%"
                            font.family: Forma.fontFamily; font.pixelSize: Forma.bodyMedium; color: Forma.onSurfaceVariant
                        }
                    }
                }
            }
        }
    }

    SectionTitle { text: "Output"; detail: "Speakers and headphones. The one in use plays all sound." }
    DeviceList { model: page.outputs; empty: "No output devices." }
    SectionTitle { text: "Input"; detail: "Microphones." }
    DeviceList { model: page.inputs; empty: "No input devices." }
    SectionTitle { text: "Apps"; detail: "Apps playing sound right now." }
    DeviceList { model: page.apps; device: false; empty: "No app is playing sound." }
}
