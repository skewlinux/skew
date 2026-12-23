import QtQuick
import QtQuick.Window
import QtQuick.Layouts
import QtQuick.Controls
import Skew.Forma 1.0
import "../components"

Window {
    id: root

    visible: true
    width: 1200
    height: 760
    title: "Skew Forma Component Gallery"
    color: Forma.surface

    readonly property var _states: [
        { key: "normal",   label: "Normal" },
        { key: "hover",    label: "Hover" },
        { key: "focus",    label: "Focus" },
        { key: "pressed",  label: "Pressed" },
        { key: "disabled", label: "Disabled" },
        { key: "selected", label: "Selected" }
    ]

    readonly property var _motionKeys: ["off", "reduced", "default", "playful"]
    readonly property var _motionLabels: ["Off", "Reduced", "Default", "Playful"]

    readonly property var _swatches: [
        { name: "primary",          fill: Forma.primary,                 fg: Forma.onPrimary },
        { name: "secondary",        fill: Forma.secondary,               fg: Forma.onSecondary },
        { name: "tertiary",         fill: Forma.tertiary,                fg: Forma.onTertiary },
        { name: "error",            fill: Forma.error,                   fg: Forma.onError },
        { name: "containerLow",     fill: Forma.surfaceContainerLow,     fg: Forma.onSurface },
        { name: "container",        fill: Forma.surfaceContainer,        fg: Forma.onSurface },
        { name: "containerHigh",    fill: Forma.surfaceContainerHigh,    fg: Forma.onSurface },
        { name: "containerHighest", fill: Forma.surfaceContainerHighest, fg: Forma.onSurface },
        { name: "outline",          fill: Forma.outline,                 fg: Forma.surface }
    ]

    readonly property var _corners: ["xs", "sm", "md", "lg", "xl", "full"]

    // Live playground state
    property bool liveSwitch: true
    property bool liveCheck: true
    property int liveRadio: 0
    property bool liveChip0: true
    property bool liveChip1: false
    property bool liveTile: true
    property real liveSlider: 0.65
    property string liveText: "Skew Forma"
    property int liveSeg: 1
    property bool liveTooltipHover: false

    // Narrowest width the gallery rows lay out at without clipping. Floating
    // windows open at the compositor's default size (smaller than this), so the
    // gallery scrolls sideways instead of cutting off its right edge.
    readonly property int minimumLayoutWidth: 1200

    Flickable {
        id: flick
        anchors.fill: parent
        contentWidth: Math.max(width, root.minimumLayoutWidth)
        contentHeight: mainColumn.implicitHeight + Forma.space6 * 2
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        ScrollBar.vertical: ScrollBar {
            policy: ScrollBar.AsNeeded
            width: Forma.space2
            background: Item {}
            contentItem: Rectangle {
                radius: Forma.radius("full", width, height)
                color: Forma.withAlpha(Forma.onSurfaceVariant, 0.35)
            }
        }

        ScrollBar.horizontal: ScrollBar {
            policy: ScrollBar.AsNeeded
            height: Forma.space2
            background: Item {}
            contentItem: Rectangle {
                radius: Forma.radius("full", width, height)
                color: Forma.withAlpha(Forma.onSurfaceVariant, 0.35)
            }
        }

        ColumnLayout {
            id: mainColumn
            x: Forma.space6
            y: Forma.space6
            width: Math.max(0, flick.contentWidth - Forma.space6 * 2)
            spacing: Forma.space6

            // Header bar with canonical bird, title, theme badge, and live Forma toggles
            FormaSurface {
                Layout.fillWidth: true
                level: 2
                cornerToken: "lg"
                innerPadding: Forma.space4

                ColumnLayout {
                    width: parent.width
                    spacing: Forma.space4

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Forma.space3

                        Image {
                            source: "image://skew/bird/" + Forma.primary.toString().substring(1)
                            fillMode: Image.PreserveAspectFit
                            Layout.preferredWidth: Forma.space8 + Forma.space2
                            Layout.preferredHeight: Forma.space8 + Forma.space2
                        }

                        ColumnLayout {
                            spacing: 0

                            Text {
                                text: "Skew Forma"
                                font.family: Forma.fontFamily
                                font.pixelSize: Forma.headlineSize
                                font.weight: Font.Bold
                                color: Forma.onSurface
                            }

                            Text {
                                text: "Component Gallery"
                                font.family: Forma.fontFamily
                                font.pixelSize: Forma.bodySmall
                                color: Forma.onSurfaceVariant
                            }
                        }

                        Rectangle {
                            Layout.leftMargin: Forma.space2
                            implicitWidth: themeBadgeLabel.implicitWidth + Forma.space3 * 2
                            implicitHeight: Forma.space7
                            radius: Forma.radius("full", width, height)
                            color: Forma.primaryContainer

                            Text {
                                id: themeBadgeLabel
                                anchors.centerIn: parent
                                text: Forma.themeName !== "" ? Forma.themeName : "Default"
                                font.family: Forma.fontFamily
                                font.pixelSize: Forma.labelMedium
                                font.weight: Font.DemiBold
                                color: Forma.onPrimaryContainer
                            }
                        }

                        Item { Layout.fillWidth: true }

                        ColumnLayout {
                            spacing: Forma.space1
                            Text {
                                text: "Appearance"
                                font.family: Forma.fontFamily
                                font.pixelSize: Forma.labelSmall
                                color: Forma.onSurfaceVariant
                            }
                            FormaSegmentedControl {
                                model: ["Dark", "Light"]
                                currentIndex: Forma.dark ? 0 : 1
                                onActivated: function(idx) { Forma.dark = (idx === 0) }
                            }
                        }

                        ColumnLayout {
                            spacing: Forma.space1
                            Text {
                                text: "Density"
                                font.family: Forma.fontFamily
                                font.pixelSize: Forma.labelSmall
                                color: Forma.onSurfaceVariant
                            }
                            FormaSegmentedControl {
                                model: ["Comfortable", "Compact"]
                                currentIndex: Forma.compact ? 1 : 0
                                onActivated: function(idx) { Forma.compact = (idx === 1) }
                            }
                        }

                        ColumnLayout {
                            spacing: Forma.space1
                            Text {
                                text: "Roundness"
                                font.family: Forma.fontFamily
                                font.pixelSize: Forma.labelSmall
                                color: Forma.onSurfaceVariant
                            }
                            FormaSegmentedControl {
                                model: ["Sharp", "Default", "Soft"]
                                currentIndex: Forma.roundness <= 0.1 ? 0 : (Forma.roundness >= 1.25 ? 2 : 1)
                                onActivated: function(idx) {
                                    Forma.roundness = (idx === 0 ? 0.0 : (idx === 2 ? 1.5 : 1.0))
                                }
                            }
                        }

                        ColumnLayout {
                            spacing: Forma.space1
                            Text {
                                text: "Motion"
                                font.family: Forma.fontFamily
                                font.pixelSize: Forma.labelSmall
                                color: Forma.onSurfaceVariant
                            }
                            FormaSegmentedControl {
                                model: root._motionLabels
                                currentIndex: {
                                    var i = root._motionKeys.indexOf(Forma.motionLevel)
                                    return i >= 0 ? i : 2
                                }
                                onActivated: function(idx) {
                                    if (idx >= 0 && idx < root._motionKeys.length)
                                        Forma.motionLevel = root._motionKeys[idx]
                                }
                            }
                        }
                    }
                }
            }

            // Colour tokens & Corner hierarchy
            FormaSurface {
                Layout.fillWidth: true
                level: 1
                cornerToken: "lg"
                innerPadding: Forma.space4

                ColumnLayout {
                    width: parent.width
                    spacing: Forma.space4

                    Text {
                        text: "Tokens — Colour & Shape"
                        font.family: Forma.fontFamily
                        font.pixelSize: Forma.titleMedium
                        font.weight: Font.DemiBold
                        color: Forma.onSurface
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Forma.space2

                        Repeater {
                            model: root._swatches

                            Rectangle {
                                Layout.fillWidth: true
                                Layout.preferredHeight: Forma.space8 + Forma.space4
                                radius: Forma.radius("sm", width, height)
                                color: modelData.fill
                                border.width: 1
                                border.color: Forma.outlineVariant

                                Text {
                                    anchors.centerIn: parent
                                    width: parent.width - Forma.space2
                                    text: modelData.name
                                    font.family: Forma.monoFontFamily
                                    font.pixelSize: Forma.labelSmall
                                    color: modelData.fg
                                    horizontalAlignment: Text.AlignHCenter
                                    elide: Text.ElideRight
                                }
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Forma.space3

                        Text {
                            text: "Corners:"
                            font.family: Forma.fontFamily
                            font.pixelSize: Forma.labelMedium
                            color: Forma.onSurfaceVariant
                        }

                        Repeater {
                            model: root._corners

                            FormaSurface {
                                Layout.preferredWidth: Forma.space8 * 2 + Forma.space4
                                Layout.preferredHeight: Forma.space8 + Forma.space1
                                level: 3
                                cornerToken: modelData
                                fillColor: Forma.secondaryContainer
                                borderColor: Forma.outlineVariant

                                Text {
                                    anchors.centerIn: parent
                                    text: modelData
                                    font.family: Forma.monoFontFamily
                                    font.pixelSize: Forma.labelMedium
                                    font.weight: Font.Medium
                                    color: Forma.onSecondaryContainer
                                }
                            }
                        }

                        Item { Layout.fillWidth: true }
                    }
                }
            }

            // Live Interactive Playground
            FormaSurface {
                Layout.fillWidth: true
                level: 1
                cornerToken: "lg"
                innerPadding: Forma.space4

                ColumnLayout {
                    width: parent.width
                    spacing: Forma.space3

                    Text {
                        text: "Live Interactive Playground"
                        font.family: Forma.fontFamily
                        font.pixelSize: Forma.titleMedium
                        font.weight: Font.DemiBold
                        color: Forma.onSurface
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Forma.space4

                        FormaButton {
                            variant: "filled"
                            text: "Primary"
                            iconGlyph: "\u2726"
                        }

                        FormaSwitch {
                            checked: root.liveSwitch
                            text: "Dark Tint"
                            onToggled: function(c) { root.liveSwitch = c }
                        }

                        FormaCheckbox {
                            checked: root.liveCheck
                            text: "Animations"
                            onToggled: function(c) { root.liveCheck = c }
                        }

                        FormaRadio {
                            checked: root.liveRadio === 0
                            text: "Option A"
                            onClicked: root.liveRadio = 0
                        }

                        FormaRadio {
                            checked: root.liveRadio === 1
                            text: "Option B"
                            onClicked: root.liveRadio = 1
                        }

                        FormaChip {
                            text: "Filter"
                            selected: root.liveChip0
                            onClicked: root.liveChip0 = !root.liveChip0
                        }

                        FormaQuickTile {
                            title: "Wi-Fi"
                            subtitle: root.liveTile ? "Connected" : "Off"
                            iconGlyph: "\u25C9"
                            active: root.liveTile
                            onClicked: root.liveTile = !root.liveTile
                        }

                        Item { Layout.fillWidth: true }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Forma.space4

                        FormaTextField {
                            Layout.preferredWidth: Forma.space8 * 7
                            text: root.liveText
                            placeholderText: "Type here..."
                            leadingGlyph: "\u2315"
                            onTextChanged: root.liveText = text
                        }

                        FormaSlider {
                            Layout.preferredWidth: Forma.space8 * 6
                            value: root.liveSlider
                            onMoved: function(v) { root.liveSlider = v }
                        }

                        FormaProgress {
                            Layout.preferredWidth: Forma.space8 * 4
                            value: root.liveSlider
                        }

                        FormaProgress {
                            circular: true
                            value: root.liveSlider
                        }

                        FormaSegmentedControl {
                            model: ["Alpha", "Beta", "Gamma"]
                            currentIndex: root.liveSeg
                            onActivated: function(idx) { root.liveSeg = idx }
                        }

                        Item {
                            implicitWidth: tipBtn.implicitWidth
                            implicitHeight: tipBtn.implicitHeight

                            FormaButton {
                                id: tipBtn
                                variant: "outlined"
                                text: "Hover Tip"
                                MouseArea {
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    acceptedButtons: Qt.NoButton
                                    onEntered: root.liveTooltipHover = true
                                    onExited: root.liveTooltipHover = false
                                }
                            }

                            FormaTooltip {
                                text: "Forma Tooltip"
                                shown: root.liveTooltipHover
                                anchors.horizontalCenter: tipBtn.horizontalCenter
                                anchors.bottom: tipBtn.top
                                anchors.bottomMargin: Forma.space2
                            }
                        }

                        Item { Layout.fillWidth: true }
                    }
                }
            }

            // State Matrix across all components
            FormaSurface {
                Layout.fillWidth: true
                level: 1
                cornerToken: "lg"
                innerPadding: Forma.space4

                ColumnLayout {
                    width: parent.width
                    spacing: Forma.space3

                    Text {
                        text: "Component State Matrix"
                        font.family: Forma.fontFamily
                        font.pixelSize: Forma.titleMedium
                        font.weight: Font.DemiBold
                        color: Forma.onSurface
                    }

                    // Column headers
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Forma.space3

                        Item { Layout.preferredWidth: Forma.space8 * 5 }

                        Repeater {
                            model: root._states
                            Text {
                                Layout.fillWidth: true
                                Layout.preferredWidth: Forma.space8 * 4
                                text: modelData.label
                                font.family: Forma.fontFamily
                                font.pixelSize: Forma.labelMedium
                                font.weight: Font.DemiBold
                                color: Forma.onSurfaceVariant
                                horizontalAlignment: Text.AlignHCenter
                            }
                        }
                    }

                    // 1. FormaButton — filled
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Forma.space3
                        Text {
                            Layout.preferredWidth: Forma.space8 * 5
                            text: "Button (Filled)"
                            font.family: Forma.fontFamily
                            font.pixelSize: Forma.bodySmall
                            color: Forma.onSurfaceVariant
                        }
                        Repeater {
                            model: root._states
                            Item {
                                Layout.fillWidth: true
                                Layout.preferredWidth: Forma.space8 * 4
                                Layout.preferredHeight: Forma.space8 + Forma.space4
                                FormaButton {
                                    anchors.centerIn: parent
                                    variant: "filled"
                                    text: "Action"
                                    iconGlyph: "\u2726"
                                    forceState: modelData.key
                                }
                            }
                        }
                    }

                    // 2. FormaButton — tonal
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Forma.space3
                        Text {
                            Layout.preferredWidth: Forma.space8 * 5
                            text: "Button (Tonal)"
                            font.family: Forma.fontFamily
                            font.pixelSize: Forma.bodySmall
                            color: Forma.onSurfaceVariant
                        }
                        Repeater {
                            model: root._states
                            Item {
                                Layout.fillWidth: true
                                Layout.preferredWidth: Forma.space8 * 4
                                Layout.preferredHeight: Forma.space8 + Forma.space4
                                FormaButton {
                                    anchors.centerIn: parent
                                    variant: "tonal"
                                    text: "Action"
                                    forceState: modelData.key
                                }
                            }
                        }
                    }

                    // 3. FormaButton — outlined
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Forma.space3
                        Text {
                            Layout.preferredWidth: Forma.space8 * 5
                            text: "Button (Outlined)"
                            font.family: Forma.fontFamily
                            font.pixelSize: Forma.bodySmall
                            color: Forma.onSurfaceVariant
                        }
                        Repeater {
                            model: root._states
                            Item {
                                Layout.fillWidth: true
                                Layout.preferredWidth: Forma.space8 * 4
                                Layout.preferredHeight: Forma.space8 + Forma.space4
                                FormaButton {
                                    anchors.centerIn: parent
                                    variant: "outlined"
                                    text: "Action"
                                    forceState: modelData.key
                                }
                            }
                        }
                    }

                    // 4. FormaButton — text
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Forma.space3
                        Text {
                            Layout.preferredWidth: Forma.space8 * 5
                            text: "Button (Text)"
                            font.family: Forma.fontFamily
                            font.pixelSize: Forma.bodySmall
                            color: Forma.onSurfaceVariant
                        }
                        Repeater {
                            model: root._states
                            Item {
                                Layout.fillWidth: true
                                Layout.preferredWidth: Forma.space8 * 4
                                Layout.preferredHeight: Forma.space8 + Forma.space4
                                FormaButton {
                                    anchors.centerIn: parent
                                    variant: "text"
                                    text: "Action"
                                    forceState: modelData.key
                                }
                            }
                        }
                    }

                    // 5. FormaButton — icon
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Forma.space3
                        Text {
                            Layout.preferredWidth: Forma.space8 * 5
                            text: "Button (Icon)"
                            font.family: Forma.fontFamily
                            font.pixelSize: Forma.bodySmall
                            color: Forma.onSurfaceVariant
                        }
                        Repeater {
                            model: root._states
                            Item {
                                Layout.fillWidth: true
                                Layout.preferredWidth: Forma.space8 * 4
                                Layout.preferredHeight: Forma.space8 + Forma.space4
                                FormaButton {
                                    anchors.centerIn: parent
                                    variant: "icon"
                                    iconGlyph: "\u2699"
                                    forceState: modelData.key
                                }
                            }
                        }
                    }

                    // 6. FormaSwitch
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Forma.space3
                        Text {
                            Layout.preferredWidth: Forma.space8 * 5
                            text: "Switch"
                            font.family: Forma.fontFamily
                            font.pixelSize: Forma.bodySmall
                            color: Forma.onSurfaceVariant
                        }
                        Repeater {
                            model: root._states
                            Item {
                                Layout.fillWidth: true
                                Layout.preferredWidth: Forma.space8 * 4
                                Layout.preferredHeight: Forma.space8 + Forma.space4
                                FormaSwitch {
                                    anchors.centerIn: parent
                                    checked: modelData.key === "selected"
                                    forceState: modelData.key
                                }
                            }
                        }
                    }

                    // 7. FormaCheckbox
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Forma.space3
                        Text {
                            Layout.preferredWidth: Forma.space8 * 5
                            text: "Checkbox"
                            font.family: Forma.fontFamily
                            font.pixelSize: Forma.bodySmall
                            color: Forma.onSurfaceVariant
                        }
                        Repeater {
                            model: root._states
                            Item {
                                Layout.fillWidth: true
                                Layout.preferredWidth: Forma.space8 * 4
                                Layout.preferredHeight: Forma.space8 + Forma.space4
                                FormaCheckbox {
                                    anchors.centerIn: parent
                                    text: "Item"
                                    checked: modelData.key === "selected"
                                    forceState: modelData.key
                                }
                            }
                        }
                    }

                    // 8. FormaRadio
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Forma.space3
                        Text {
                            Layout.preferredWidth: Forma.space8 * 5
                            text: "Radio"
                            font.family: Forma.fontFamily
                            font.pixelSize: Forma.bodySmall
                            color: Forma.onSurfaceVariant
                        }
                        Repeater {
                            model: root._states
                            Item {
                                Layout.fillWidth: true
                                Layout.preferredWidth: Forma.space8 * 4
                                Layout.preferredHeight: Forma.space8 + Forma.space4
                                FormaRadio {
                                    anchors.centerIn: parent
                                    text: "Choice"
                                    checked: modelData.key === "selected"
                                    forceState: modelData.key
                                }
                            }
                        }
                    }

                    // 9. FormaChip
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Forma.space3
                        Text {
                            Layout.preferredWidth: Forma.space8 * 5
                            text: "Chip"
                            font.family: Forma.fontFamily
                            font.pixelSize: Forma.bodySmall
                            color: Forma.onSurfaceVariant
                        }
                        Repeater {
                            model: root._states
                            Item {
                                Layout.fillWidth: true
                                Layout.preferredWidth: Forma.space8 * 4
                                Layout.preferredHeight: Forma.space8 + Forma.space4
                                FormaChip {
                                    anchors.centerIn: parent
                                    text: "Tag"
                                    forceState: modelData.key
                                }
                            }
                        }
                    }

                    // 10. FormaMenuItem
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Forma.space3
                        Text {
                            Layout.preferredWidth: Forma.space8 * 5
                            text: "MenuItem"
                            font.family: Forma.fontFamily
                            font.pixelSize: Forma.bodySmall
                            color: Forma.onSurfaceVariant
                        }
                        Repeater {
                            model: root._states
                            Item {
                                Layout.fillWidth: true
                                Layout.preferredWidth: Forma.space8 * 4
                                Layout.preferredHeight: Forma.space8 + Forma.space6
                                FormaMenuItem {
                                    anchors.centerIn: parent
                                    width: Math.max(Forma.space8 * 4, parent.width - Forma.space2)
                                    text: "Settings"
                                    leadingGlyph: "\u2699"
                                    trailingText: "S"
                                    forceState: modelData.key
                                }
                            }
                        }
                    }

                    // 11. FormaMenuItem (Accent & Danger showcase)
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Forma.space3
                        Text {
                            Layout.preferredWidth: Forma.space8 * 5
                            text: "MenuItem (Accent/Danger)"
                            font.family: Forma.fontFamily
                            font.pixelSize: Forma.bodySmall
                            color: Forma.onSurfaceVariant
                        }
                        Repeater {
                            model: root._states
                            Item {
                                Layout.fillWidth: true
                                Layout.preferredWidth: Forma.space8 * 4
                                Layout.preferredHeight: Forma.space8 + Forma.space6
                                FormaMenuItem {
                                    anchors.centerIn: parent
                                    width: Math.max(Forma.space8 * 4, parent.width - Forma.space2)
                                    text: index % 2 === 0 ? "Gaming" : "Shut Down"
                                    leadingGlyph: index % 2 === 0 ? "\u25B6" : "\u23FB"
                                    accent: index % 2 === 0
                                    danger: index % 2 === 1
                                    forceState: modelData.key
                                }
                            }
                        }
                    }

                    // 12. FormaQuickTile
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Forma.space3
                        Text {
                            Layout.preferredWidth: Forma.space8 * 5
                            text: "QuickTile"
                            font.family: Forma.fontFamily
                            font.pixelSize: Forma.bodySmall
                            color: Forma.onSurfaceVariant
                        }
                        Repeater {
                            model: root._states
                            Item {
                                Layout.fillWidth: true
                                Layout.preferredWidth: Forma.space8 * 4
                                Layout.preferredHeight: Forma.space8 * 2 + Forma.space2
                                FormaQuickTile {
                                    anchors.centerIn: parent
                                    width: Math.max(Forma.space8 * 4, parent.width - Forma.space2)
                                    title: "Bluetooth"
                                    subtitle: modelData.key === "selected" ? "Active" : "Idle"
                                    iconGlyph: "\u2727"
                                    forceState: modelData.key
                                }
                            }
                        }
                    }

                    // 13. FormaTextField
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Forma.space3
                        Text {
                            Layout.preferredWidth: Forma.space8 * 5
                            text: "TextField"
                            font.family: Forma.fontFamily
                            font.pixelSize: Forma.bodySmall
                            color: Forma.onSurfaceVariant
                        }
                        Repeater {
                            model: root._states
                            Item {
                                Layout.fillWidth: true
                                Layout.preferredWidth: Forma.space8 * 4
                                Layout.preferredHeight: Forma.space8 + Forma.space5
                                FormaTextField {
                                    anchors.centerIn: parent
                                    width: Math.max(Forma.space8 * 4, parent.width - Forma.space2)
                                    text: modelData.key === "normal" ? "" : "Skew"
                                    placeholderText: "Search..."
                                    leadingGlyph: "\u2315"
                                    forceState: modelData.key
                                }
                            }
                        }
                    }

                    // 14. FormaSlider
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Forma.space3
                        Text {
                            Layout.preferredWidth: Forma.space8 * 5
                            text: "Slider"
                            font.family: Forma.fontFamily
                            font.pixelSize: Forma.bodySmall
                            color: Forma.onSurfaceVariant
                        }
                        Repeater {
                            model: root._states
                            Item {
                                Layout.fillWidth: true
                                Layout.preferredWidth: Forma.space8 * 4
                                Layout.preferredHeight: Forma.space8 + Forma.space3
                                FormaSlider {
                                    anchors.centerIn: parent
                                    width: Math.max(Forma.space8 * 4, parent.width - Forma.space2)
                                    value: 0.6
                                    forceState: modelData.key
                                }
                            }
                        }
                    }

                    // 15. FormaSegmentedControl
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Forma.space3
                        Text {
                            Layout.preferredWidth: Forma.space8 * 5
                            text: "SegmentedControl"
                            font.family: Forma.fontFamily
                            font.pixelSize: Forma.bodySmall
                            color: Forma.onSurfaceVariant
                        }
                        Repeater {
                            model: root._states
                            Item {
                                Layout.fillWidth: true
                                Layout.preferredWidth: Forma.space8 * 4
                                Layout.preferredHeight: Forma.space8 + Forma.space4
                                FormaSegmentedControl {
                                    anchors.centerIn: parent
                                    width: Math.max(Forma.space8 * 4, parent.width - Forma.space2)
                                    model: ["A", "B"]
                                    currentIndex: modelData.key === "selected" ? 1 : 0
                                    forceState: modelData.key
                                }
                            }
                        }
                    }

                    // 16. FormaProgress (Linear & Circular)
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Forma.space3
                        Text {
                            Layout.preferredWidth: Forma.space8 * 5
                            text: "Progress (Linear/Circ)"
                            font.family: Forma.fontFamily
                            font.pixelSize: Forma.bodySmall
                            color: Forma.onSurfaceVariant
                        }
                        Repeater {
                            model: [
                                { circ: false, indet: false, val: 0.25 },
                                { circ: false, indet: false, val: 0.65 },
                                { circ: false, indet: true,  val: 0.0  },
                                { circ: true,  indet: false, val: 0.35 },
                                { circ: true,  indet: false, val: 0.80 },
                                { circ: true,  indet: true,  val: 0.0  }
                            ]
                            Item {
                                Layout.fillWidth: true
                                Layout.preferredWidth: Forma.space8 * 4
                                Layout.preferredHeight: Forma.space8 + Forma.space4
                                FormaProgress {
                                    anchors.centerIn: parent
                                    width: modelData.circ ? (Forma.space8 + Forma.space2) : Math.max(Forma.space8 * 3, parent.width - Forma.space4)
                                    circular: modelData.circ
                                    indeterminate: modelData.indet
                                    value: modelData.val
                                }
                            }
                        }
                    }

                    // 17. FormaTooltip
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Forma.space3
                        Text {
                            Layout.preferredWidth: Forma.space8 * 5
                            text: "Tooltip"
                            font.family: Forma.fontFamily
                            font.pixelSize: Forma.bodySmall
                            color: Forma.onSurfaceVariant
                        }
                        Repeater {
                            model: root._states
                            Item {
                                Layout.fillWidth: true
                                Layout.preferredWidth: Forma.space8 * 4
                                Layout.preferredHeight: Forma.space8 + Forma.space2
                                FormaTooltip {
                                    anchors.centerIn: parent
                                    text: modelData.label
                                    shown: modelData.key !== "disabled"
                                }
                            }
                        }
                    }

                    // 18. AppIcon (normal, dimmed = minimized, no icon)
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Forma.space3
                        Text {
                            Layout.preferredWidth: Forma.space8 * 5
                            text: "App icon"
                            font.family: Forma.fontFamily
                            font.pixelSize: Forma.bodySmall
                            color: Forma.onSurfaceVariant
                        }
                        AppIcon { appId: "foot"; size: Forma.space5 }
                        AppIcon { appId: "foot"; size: Forma.space5; dimmed: true }
                        AppIcon { appId: ""; size: Forma.space5 }
                        Item { Layout.fillWidth: true }
                    }
                }
            }
        }
    }
}
