import QtQuick
import Skew.Forma 1.0

// Background layer: the theme's wallpaper, cross-faded on change (DESIGN.md §3:
// one spring, instant under reduced/off motion via FormaSpring). Two image slots
// alternate; the incoming one only fades in once it has decoded, so a switch
// never flashes the bare surface colour. With no wallpaper, Forma.surface shows.
Rectangle {
    id: root
    color: Forma.surface

    // Which slot is in front: false = a, true = b.
    property bool _bInFront: false
    // The image waiting to fade in. Only it may flip the slots: the hidden slot
    // also reloads on resize, and that must not bring the old wallpaper back.
    property url _pending: ""
    property bool _waiting: false

    function _show(url) {
        var back = _bInFront ? a : b
        _pending = url
        _waiting = true
        back.source = url
        if (url.toString() === "" || back.status === Image.Ready) {
            _flipTo(back)
        }
    }

    function _flipTo(slot) {
        if (!_waiting || slot.source !== _pending) {
            return
        }
        _waiting = false
        _bInFront = (slot === b)
    }

    Component.onCompleted: _show(Shell.wallpaper)

    Connections {
        target: Shell
        function onWallpaperChanged() { root._show(Shell.wallpaper) }
    }

    FormaSpring {
        id: fade
        preset: "gentle"
        target: root._bInFront ? 1.0 : 0.0
        // Once the fade is over, drop the hidden image to free its texture.
        onSettledChanged: if (settled && !root._waiting) (root._bInFront ? a : b).source = ""
    }

    component Slot: Image {
        anchors.fill: parent
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        cache: false
        smooth: true
        // Decode at screen size: a 4K PNG stays sharp without holding a larger
        // texture than the output can show.
        sourceSize: Qt.size(root.width, root.height)
    }

    Slot {
        id: a
        opacity: 1.0 - fade.value
        onStatusChanged: if (status === Image.Ready) root._flipTo(a)
    }
    Slot {
        id: b
        opacity: fade.value
        onStatusChanged: if (status === Image.Ready) root._flipTo(b)
    }
}
