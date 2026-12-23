import QtQuick
import QtQuick.Layouts
import QtQuick.Controls
import Skew.Forma 1.0
import "../components"

// Appearance: wallpaper, colours, shape and motion, all through
// org.skewlinux.Theme1 (`Theme`). Controls show the service's state; a change
// is sent and the page follows once the service announces it, so the page
// never shows a setting that was not saved.
Item {
    id: page

    readonly property var appearanceKeys: ["dark", "light"]
    readonly property var variantKeys: ["tonal-spot", "vibrant", "expressive", "monochrome", "fidelity"]
    readonly property var motionKeys: ["off", "reduced", "default", "playful"]
    // Seed presets. Amber is the brand default (D-015); the rest span the hue
    // wheel at similar lightness so every preset yields a usable scheme.
    readonly property var accents: [
        { name: "Amber",    hex: "#FFB547" },
        { name: "Coral",    hex: "#FF7A59" },
        { name: "Rose",     hex: "#E05A84" },
        { name: "Violet",   hex: "#8B6CEF" },
        { name: "Blue",     hex: "#4C8DFF" },
        { name: "Teal",     hex: "#2BB3A3" },
        { name: "Green",    hex: "#5FB85A" },
        { name: "Graphite", hex: "#8A8F98" }
    ]

    Flickable {
        id: flick
        anchors.fill: parent
        contentHeight: column.implicitHeight + Forma.space6 * 2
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

        ColumnLayout {
            id: column
            x: Forma.space6
            y: Forma.space6
            width: flick.width - Forma.space6 * 2
            spacing: Forma.space6

            Text {
                text: "Appearance"
                font.family: Forma.fontFamily
                font.pixelSize: Forma.headlineSize
                color: Forma.onSurface
            }

            // Service unreachable or a rejected change: say so plainly.
            FormaSurface {
                visible: Theme.lastError !== ""
                Layout.fillWidth: true
                implicitHeight: errorText.implicitHeight + Forma.space3 * 2
                level: 0
                fillColor: Forma.errorContainer
                borderWidth: 0
                Text {
                    id: errorText
                    x: Forma.space3
                    y: Forma.space3
                    width: column.width - Forma.space3 * 2
                    wrapMode: Text.Wrap
                    text: Theme.available ? Theme.lastError
                                          : "The theme service (org.skewlinux.Theme1) is not available: " + Theme.lastError
                    font.family: Forma.fontFamily
                    font.pixelSize: Forma.bodyMedium
                    color: Forma.onErrorContainer
                }
            }

            // ── Colours ──────────────────────────────────────────────────
            SectionTitle {
                text: "Colours"
                detail: Theme.mode === "colors" ? "Picked colour " + Theme.seed
                      : Theme.mode === "palette" ? "From the wallpaper's palette"
                      : "From the wallpaper (" + Theme.seed + ")"
            }

            SettingRow {
                label: "Appearance"
                FormaSegmentedControl {
                    enabled: Theme.available
                    model: ["Dark", "Light"]
                    currentIndex: Math.max(0, page.appearanceKeys.indexOf(Theme.appearance))
                    onActivated: function(i) { Theme.setAppearance(page.appearanceKeys[i]) }
                }
            }

            SettingRow {
                label: "Accent"
                RowLayout {
                    spacing: Forma.space2
                    enabled: Theme.available
                    FormaChip {
                        text: "Wallpaper"
                        selected: Theme.mode !== "colors"
                        enabled: Theme.wallpaper !== ""
                        // Re-derive from the wallpaper, keeping dark/light.
                        onClicked: Theme.setWallpaper(Theme.wallpaper, Theme.appearance)
                    }
                    Repeater {
                        model: page.accents
                        ColorSwatch {
                            color: modelData.hex
                            name: modelData.name
                            selected: Theme.mode === "colors"
                                      && Theme.seed.toUpperCase() === modelData.hex.toUpperCase()
                            onClicked: Theme.setColor(modelData.hex)
                        }
                    }
                    FormaTextField {
                        id: hexField
                        Layout.preferredWidth: 120
                        placeholderText: "#RRGGBB"
                        onAccepted: {
                            if (/^#?[0-9a-fA-F]{6}$/.test(text))
                                Theme.setColor(text.startsWith("#") ? text : "#" + text)
                        }
                    }
                }
            }

            SettingRow {
                label: "Style"
                FormaSegmentedControl {
                    enabled: Theme.available
                    model: ["Tonal", "Vibrant", "Expressive", "Mono", "Fidelity"]
                    currentIndex: Math.max(0, page.variantKeys.indexOf(Theme.variant))
                    onActivated: function(i) { Theme.setVariant(page.variantKeys[i]) }
                }
            }

            // ── Shape & motion ───────────────────────────────────────────
            SectionTitle { text: "Shape and motion" }

            SettingRow {
                label: "Roundness"
                RowLayout {
                    spacing: Forma.space3
                    FormaSlider {
                        id: roundSlider
                        Layout.preferredWidth: 280
                        enabled: Theme.available
                        from: 0.0
                        to: 1.5
                        stepSize: 0.05
                        value: Theme.roundness
                        // One write per gesture, not one per drag frame.
                        onCommitted: function(v) { Theme.setRoundness(Math.round(v * 100) / 100) }
                    }
                    Text {
                        text: roundSlider.value === 0 ? "Square" : Math.round(roundSlider.value * 100) + "%"
                        font.family: Forma.fontFamily
                        font.pixelSize: Forma.bodyMedium
                        color: Forma.onSurfaceVariant
                    }
                }
            }

            SettingRow {
                label: "Motion"
                FormaSegmentedControl {
                    enabled: Theme.available
                    model: ["Off", "Reduced", "Default", "Playful"]
                    currentIndex: Math.max(0, page.motionKeys.indexOf(Theme.motion))
                    onActivated: function(i) { Theme.setMotion(page.motionKeys[i]) }
                }
            }

            // ── Wallpaper ────────────────────────────────────────────────
            SectionTitle {
                text: "Wallpaper"
                detail: Theme.name !== "" ? Theme.name : ""
            }

            GridLayout {
                id: grid
                Layout.fillWidth: true
                enabled: Theme.available
                readonly property int tileWidth: 200
                columns: Math.max(1, Math.floor((width + columnSpacing) / (tileWidth + columnSpacing)))
                columnSpacing: Forma.space3
                rowSpacing: Forma.space3

                Repeater {
                    model: Theme.wallpapers
                    WallpaperTile {
                        Layout.fillWidth: true
                        Layout.preferredHeight: implicitHeight
                        source: Theme.fileUrl(modelData.path)
                        label: modelData.name
                        selected: modelData.path === Theme.wallpaper
                        // Official wallpapers bring their palette's appearance.
                        onClicked: Theme.setWallpaper(modelData.path, "auto")
                    }
                }
            }

            Text {
                visible: Theme.available && Theme.wallpapers.length === 0
                text: "No wallpapers found in /usr/share/backgrounds/skew or ~/.local/share/backgrounds/skew."
                font.family: Forma.fontFamily
                font.pixelSize: Forma.bodyMedium
                color: Forma.onSurfaceVariant
            }

            FormaButton {
                Layout.topMargin: Forma.space2
                variant: "outlined"
                text: "Restore defaults"
                enabled: Theme.available
                onClicked: Theme.reset()
            }
        }
    }

    // Keep the slider on the saved value when the theme changes elsewhere.
    Connections {
        target: Theme
        function onThemeChanged() { roundSlider.value = Theme.roundness }
    }

    component SectionTitle: ColumnLayout {
        property alias text: title.text
        property string detail: ""
        Layout.fillWidth: true
        Layout.topMargin: Forma.space2
        spacing: Forma.space1
        Text {
            id: title
            font.family: Forma.fontFamily
            font.pixelSize: Forma.titleMedium
            font.weight: Font.DemiBold
            color: Forma.onSurface
        }
        Text {
            visible: text !== ""
            text: parent.detail
            font.family: Forma.fontFamily
            font.pixelSize: Forma.bodySmall
            color: Forma.onSurfaceVariant
        }
    }

    component SettingRow: RowLayout {
        property alias label: rowLabel.text
        default property alias control: holder.data
        Layout.fillWidth: true
        spacing: Forma.space4
        Text {
            id: rowLabel
            Layout.preferredWidth: 120
            font.family: Forma.fontFamily
            font.pixelSize: Forma.bodyLarge
            color: Forma.onSurface
        }
        Item {
            id: holder
            Layout.fillWidth: true
            implicitHeight: childrenRect.height
            implicitWidth: childrenRect.width
        }
    }
}
