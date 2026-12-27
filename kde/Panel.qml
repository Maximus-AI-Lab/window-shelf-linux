// The icons of a Shelf Bar.
import QtQuick
import org.kde.kirigami as Kirigami

Item {
    id: panel
    property var bar
    property var look
    readonly property var o: bar.options
    readonly property size wanted: bar.rows.length ? Qt.size(grid.implicitWidth, grid.implicitHeight) : Qt.size(empty.implicitWidth, empty.implicitHeight)
    readonly property int size: o.icon_size
    readonly property color hover: Qt.rgba(look.hover[0] / 255, look.hover[1] / 255, look.hover[2] / 255, 1)

    function cellOf(choice) {
        const row = bar.choices[choice];
        for (let i = 0; i < cells.count; i++) {
            if (row && cells.itemAt(i)?.row.index === row.index)
                return cells.itemAt(i);
        }
        return null;
    }
    function reveal(cell) {
        const [at, length, room, end] = bar.vertical ? [cell.y, cell.height, view.height, view.contentHeight] : [cell.x, cell.width, view.width, view.contentWidth];
        const now = bar.vertical ? view.contentY : view.contentX, next = Math.max(0, Math.min(end - room, at < now ? at : at + length > now + room ? at + length - room : now));
        if (bar.vertical)
            view.contentY = next;
        else
            view.contentX = next;
    }
    function light(pointer, ms) {
        wave.createObject(panel, {pointer, ms});
    }
    Component {
        id: wave
        Wave {
            anchors.fill: parent
            z: 1
            style: panel.bar.host.look.glow_style
            tint: panel.bar.tint
            side: panel.o.side
            corner: panel.o.radius
            onDone: destroy()
        }
    }

    Text {
        id: empty
        visible: !panel.bar.rows.length
        anchors.centerIn: parent
        text: "Add apps in the settings"
        textFormat: Text.PlainText
        padding: 8
        color: panel.look.text
    }

    Flickable {
        id: view
        anchors.fill: parent
        anchors.margins: panel.o.spacing
        contentWidth: grid.implicitWidth
        contentHeight: grid.implicitHeight
        interactive: false
        clip: contentWidth > width + 1 || contentHeight > height + 1

        WheelHandler {
            acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
            onWheel: event => {
                const by = -(event.angleDelta.x + event.angleDelta.y) / 120 * panel.size;
                if (panel.bar.vertical)
                    view.contentY = Math.max(0, Math.min(view.contentHeight - view.height, view.contentY + by));
                else
                    view.contentX = Math.max(0, Math.min(view.contentWidth - view.width, view.contentX + by));
            }
        }

        Grid {
            id: grid
            spacing: panel.o.spacing
            flow: panel.bar.vertical ? Grid.LeftToRight : Grid.TopToBottom
            rows: panel.bar.vertical ? -1 : panel.o.tracks
            columns: panel.bar.vertical ? panel.o.tracks : -1
            horizontalItemAlignment: Grid.AlignHCenter
            verticalItemAlignment: Grid.AlignVCenter
            Repeater {
                id: cells
                model: panel.bar.rows
                Loader {
                    required property var modelData
                    readonly property var row: modelData
                    sourceComponent: ({separator: line, spacer: gap})[modelData.item.kind] ?? button
                }
            }
        }
    }
    Component {
        id: line
        Rectangle {
            implicitWidth: panel.bar.vertical ? panel.size : 1
            implicitHeight: panel.bar.vertical ? 1 : panel.size
            color: Qt.rgba(panel.look.rim[0] / 255, panel.look.rim[1] / 255, panel.look.rim[2] / 255, 0.35)
        }
    }
    Component {
        id: gap
        Item {
            implicitWidth: panel.bar.vertical ? 1 : panel.size / 2
            implicitHeight: panel.bar.vertical ? panel.size / 2 : 1
        }
    }
    Component {
        id: button
        Item {
            id: cell
            readonly property var row: parent?.row ?? null
            readonly property bool chosen: panel.bar.keyboard && !!row && panel.bar.choices[panel.bar.chosen]?.index === row.index
            readonly property bool lit: mouse.hovered || chosen
            readonly property bool deep: panel.o.three_d
            implicitWidth: content.implicitWidth + 12
            implicitHeight: content.implicitHeight + 12
            Accessible.role: Accessible.Button
            Accessible.name: row?.name ?? ""
            onLitChanged: panel.bar.host.tip(lit && panel.o.labels === "none" && panel.bar.shown && !panel.bar.popup ? {cell, name: row.name, bar: panel.bar} : null, cell)

            // The key under the pointer leans towards it.
            property real leanX: deep && mouse.hovered ? Math.max(-1, Math.min(1, mouse.point.position.x / width * 2 - 1)) * 20 : 0
            property real leanY: deep && mouse.hovered ? -Math.max(-1, Math.min(1, mouse.point.position.y / height * 2 - 1)) * 20 : 0
            Behavior on leanX { NumberAnimation { duration: 120; easing.type: Easing.OutQuad } }
            Behavior on leanY { NumberAnimation { duration: 120; easing.type: Easing.OutQuad } }
            transform: [
                Rotation { origin.x: cell.width / 2; origin.y: cell.height / 2; axis: Qt.vector3d(0, 1, 0); angle: cell.leanX },
                Rotation { origin.x: cell.width / 2; origin.y: cell.height / 2; axis: Qt.vector3d(1, 0, 0); angle: cell.leanY }
            ]

            Rectangle {
                visible: cell.deep
                x: 0; y: 3; width: parent.width; height: parent.height
                radius: 8
                color: Qt.rgba(0, 0, 0, 0.35)
            }
            Rectangle {
                anchors.fill: parent
                radius: 8
                border.width: cell.chosen ? 2 : cell.deep ? 1 : 0
                border.color: cell.chosen ? panel.bar.tint : Qt.alpha(panel.hover, 0.3)
                color: cell.lit ? Qt.alpha(panel.hover, 0.16) : "transparent"
                gradient: cell.deep ? relief : null
                Gradient {
                    id: relief
                    GradientStop { position: 0; color: Qt.alpha(panel.hover, cell.lit ? 0.42 : 0.26) }
                    GradientStop { position: 1; color: Qt.alpha(panel.hover, cell.lit ? 0.2 : 0.07) }
                }
            }
            Grid {
                id: content
                anchors.centerIn: parent
                columns: panel.o.labels === "beside" ? 2 : 1
                spacing: panel.o.labels === "beside" ? 9 : 4
                horizontalItemAlignment: Grid.AlignHCenter
                verticalItemAlignment: Grid.AlignVCenter
                Item {
                    implicitWidth: panel.size; implicitHeight: panel.size
                    Kirigami.Icon {
                        id: icon
                        anchors.fill: parent
                        roundToIconSize: false
                        source: cell.row?.info?.icons[0] ?? "application-x-executable"
                        fallback: cell.row?.info?.icons[1] ?? "application-x-executable"
                        scale: press.pressed ? 0.82 : cell.lit ? cell.deep ? 1.24 : 1.14 : 1
                        Behavior on scale { NumberAnimation { duration: 160; easing.type: cell.lit ? Easing.OutBack : Easing.OutQuad } }
                    }
                    Rectangle {
                        anchors.horizontalCenter: parent.horizontalCenter
                        y: parent.height + 2
                        width: 8; height: 3; radius: 2
                        color: panel.bar.tint
                        opacity: 0.9
                        visible: !!(cell.row?.app && panel?.bar?.host?.isOpen(cell.row.item, cell.row.info, panel.bar.host.changes))
                    }
                }
                Text {
                    visible: panel.o.labels !== "none"
                    width: panel.o.labels === "beside" ? 130 : Math.min(implicitWidth, panel.size + 40)
                    horizontalAlignment: panel.o.labels === "below" ? Text.AlignHCenter : Text.AlignLeft
                    text: cell.row?.name ?? ""
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    maximumLineCount: 1
                    font.pixelSize: 12
                    color: panel.look.text
                }
            }
            HoverHandler {
                id: mouse
            }
            MouseArea {
                id: press
                anchors.fill: parent
                acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
                onClicked: event => {
                    if (event.button === Qt.RightButton)
                        panel.bar.menu(cell.row, cell);
                    else
                        panel.bar.open(cell.row, event.button === Qt.MiddleButton || (event.modifiers & Qt.ControlModifier) !== 0);
                }
            }
        }
    }
}
