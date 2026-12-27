// The light around something that moves: rings that fade outwards, over a margin of 48 pixels.
import QtQuick

Item {
    id: around
    property color tint
    property real corner: 12
    property int margin: 48
    Repeater {
        model: 7
        Rectangle {
            required property int index
            readonly property int out: index * 6
            x: around.margin - out; y: around.margin - out
            width: around.width - 2 * around.margin + 2 * out; height: around.height - 2 * around.margin + 2 * out
            radius: around.corner + out
            color: "transparent"
            border.width: index ? 6 : 2
            border.color: Qt.alpha(around.tint, index ? 0.34 * (1 - index / 7) : 0.95)
            antialiasing: true
        }
    }
}
