import QtQuick
import QtQuick.Layouts
import Skew.Forma 1.0
import "../components"

// Displays: per-monitor on/off, resolution, refresh rate, scale and order.
// Changes go to the compositor on trial (IPC displays-try); they are saved
// only when kept, and undone after 15 s otherwise, so a mode the monitor
// cannot show fixes itself.
ControlPage {
    id: page
    title: "Displays"

    property var outputs: []        // as the compositor reports them
    property var draft: ({})        // name -> {enabled, w, h, refresh, scale}
    property var order: []          // names, left to right
    property string error: ""
    property int countdown: 0

    component ChipLabel: Text {
        Layout.topMargin: Forma.space2
        font.family: Forma.fontFamily; font.pixelSize: Forma.bodyLarge; color: Forma.onSurface
    }
    readonly property bool dirty: JSON.stringify(draft) !== JSON.stringify(fromOutputs(outputs)) || JSON.stringify(order) !== JSON.stringify(currentOrder(outputs))

    function fromOutputs(list) {
        const d = {}
        for (const o of list)
            d[o.name] = { enabled: o.enabled, w: o.current ? o.current.width : 0, h: o.current ? o.current.height : 0,
                          refresh: o.current ? o.current.refresh : 0, scale: Math.round(o.scale * 100) / 100 }
        return d
    }
    function currentOrder(list) { return list.slice().sort((a, b) => a.x - b.x).map(o => o.name) }
    function refresh() {
        Sys.compositor("outputs", function (r) {
            if (!r.ok) { page.error = r.error; return }
            page.outputs = r.outputs
            page.draft = fromOutputs(r.outputs)
            page.order = currentOrder(r.outputs)
            if (!r.trial) page.countdown = 0
        })
    }
    function edit(name, change) {
        const d = JSON.parse(JSON.stringify(page.draft))
        Object.assign(d[name], change)
        page.draft = d
    }
    function move(name, step) {
        const o = page.order.slice(), i = o.indexOf(name), j = i + step
        if (j < 0 || j >= o.length) return
        o[i] = o[j]; o[j] = name
        page.order = o
    }
    function apply() {
        // Place the monitors left to right in the chosen order, by their
        // logical width (pixels / scale) at the new settings.
        const req = {}
        let x = 0
        for (const name of page.order) {
            const d = page.draft[name]
            req[name] = { enabled: d.enabled, scale: d.scale, x: x, y: 0 }
            if (d.w > 0) req[name].mode = d.w + "x" + d.h + "@" + (d.refresh / 1000).toFixed(3)
            if (d.enabled && d.w > 0) x += Math.round(d.w / d.scale)
        }
        page.error = ""
        Sys.compositor("displays-try " + JSON.stringify(req), function (r) {
            if (!r.ok) { page.error = r.error; page.refresh(); return }
            page.countdown = 15
            page.refresh()
        })
    }
    function keep() { Sys.compositor("displays-keep", function (r) { page.error = r.ok ? "" : r.error; page.countdown = 0; page.refresh() }) }
    function revert() { Sys.compositor("displays-revert", function (r) { page.error = r.ok ? "" : r.error; page.countdown = 0; page.refresh() }) }

    function resolutions(o) {
        const seen = [], out = []
        for (const m of o.modes) {
            const k = m.width + "x" + m.height
            if (!seen.includes(k)) { seen.push(k); out.push({ w: m.width, h: m.height, preferred: m.preferred }) }
        }
        return out.sort((a, b) => b.w * b.h - a.w * a.h)
    }
    function rates(o, w, h) {
        return o.modes.filter(m => m.width === w && m.height === h).map(m => m.refresh).sort((a, b) => b - a)
    }

    Component.onCompleted: refresh()
    Timer {
        interval: 1000; repeat: true; running: page.countdown > 0
        onTriggered: { page.countdown -= 1; if (page.countdown === 0) page.refresh() }
    }

    ErrorBanner { message: page.error }

    FormaSurface {
        visible: page.countdown > 0
        Layout.fillWidth: true
        implicitHeight: keepRow.implicitHeight + Forma.space4 * 2
        fillColor: Forma.primaryContainer
        RowLayout {
            id: keepRow
            anchors.fill: parent
            anchors.margins: Forma.space4
            spacing: Forma.space3
            Text {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                text: "Keep these display settings? Going back in " + page.countdown + " s."
                font.family: Forma.fontFamily; font.pixelSize: Forma.bodyLarge; color: Forma.onPrimaryContainer
            }
            FormaButton { text: "Keep"; onClicked: page.keep() }
            FormaButton { variant: "outlined"; text: "Go back"; onClicked: page.revert() }
        }
    }

    Repeater {
        model: page.order
        ColumnLayout {
            id: card
            required property string modelData
            required property int index
            readonly property var out: page.outputs.find(o => o.name === modelData) || ({ modes: [], name: modelData, label: modelData })
            readonly property var d: page.draft[modelData] || ({})
            property bool more: false
            Layout.fillWidth: true
            spacing: Forma.space2

            SectionTitle {
                text: card.out.label + (page.order.length > 1 ? "  ·  " + (card.index + 1) : "")
                detail: card.out.name + (card.out.width_mm > 0 ? " · " + Math.round(Math.sqrt(card.out.width_mm * card.out.width_mm + card.out.height_mm * card.out.height_mm) / 25.4) + "\u2033" : "")
            }
            SettingRow {
                visible: page.order.length > 1
                label: "On"
                FormaSwitch { checked: card.d.enabled === true; onToggled: (on) => page.edit(card.modelData, { enabled: on }) }
            }
            // Chip rows wrap to the page width: label above, chips below.
            ChipLabel { visible: card.d.enabled === true; text: "Resolution" }
            Flow {
                visible: card.d.enabled === true
                Layout.fillWidth: true
                spacing: Forma.space2
                Repeater {
                    // The six largest, plus always the current and the
                    // monitor's preferred one; "More" shows every mode.
                    model: {
                        const r = page.resolutions(card.out)
                        return card.more ? r : r.filter((x, i) => i < 6 || x.preferred || (x.w === card.d.w && x.h === card.d.h))
                    }
                    FormaChip {
                        text: modelData.w + " × " + modelData.h + (modelData.preferred ? " (recommended)" : "")
                        selected: card.d.w === modelData.w && card.d.h === modelData.h
                        onClicked: page.edit(card.modelData, { w: modelData.w, h: modelData.h, refresh: page.rates(card.out, modelData.w, modelData.h)[0] })
                    }
                }
            }
            FormaButton {
                visible: card.d.enabled === true && page.resolutions(card.out).length > 6
                variant: "text"
                text: card.more ? "Fewer resolutions" : "More resolutions"
                onClicked: card.more = !card.more
            }
            ChipLabel { visible: card.d.enabled === true && page.rates(card.out, card.d.w, card.d.h).length > 1; text: "Refresh rate" }
            Flow {
                visible: card.d.enabled === true && page.rates(card.out, card.d.w, card.d.h).length > 1
                Layout.fillWidth: true
                spacing: Forma.space2
                Repeater {
                    model: page.rates(card.out, card.d.w, card.d.h)
                    FormaChip {
                        text: (modelData / 1000).toFixed(Math.abs(modelData % 1000) < 50 ? 0 : 2) + " Hz"
                        selected: card.d.refresh === modelData
                        onClicked: page.edit(card.modelData, { refresh: modelData })
                    }
                }
            }
            ChipLabel { visible: card.d.enabled === true; text: "Scale" }
            Flow {
                visible: card.d.enabled === true
                Layout.fillWidth: true
                spacing: Forma.space2
                Repeater {
                    model: [1, 1.25, 1.5, 1.75, 2, 2.5, 3]
                    FormaChip {
                        text: Math.round(modelData * 100) + " %"
                        selected: Math.abs(card.d.scale - modelData) < 0.01
                        onClicked: page.edit(card.modelData, { scale: modelData })
                    }
                }
            }
            RowLayout {
                visible: page.order.length > 1
                spacing: Forma.space2
                FormaButton { variant: "tonal"; text: "Move left"; enabled: card.index > 0; onClicked: page.move(card.modelData, -1) }
                FormaButton { variant: "tonal"; text: "Move right"; enabled: card.index < page.order.length - 1; onClicked: page.move(card.modelData, 1) }
            }
        }
    }

    RowLayout {
        spacing: Forma.space2
        FormaButton { text: "Apply"; enabled: page.dirty && page.countdown === 0; onClicked: page.apply() }
        FormaButton { variant: "text"; text: "Reset"; enabled: page.dirty && page.countdown === 0; onClicked: page.refresh() }
    }
    Text {
        Layout.fillWidth: true
        wrapMode: Text.Wrap
        text: "Changes are tried first: if the screen goes black or looks wrong, wait 15 seconds and the old settings come back."
        font.family: Forma.fontFamily; font.pixelSize: Forma.bodySmall; color: Forma.onSurfaceVariant
    }
}
