// The menu of an icon. Under it, over everything else, a clear window waits for a click that closes it.
import QtQuick

Window {
    id: menu
    property var bar
    property var lines
    property string side
    property rect cell
    property rect area
    property int chosen: -1
    readonly property var look: ({ground: "#f01c1f24", text: "#f3f7fa", line: "#33ffffff"})
    color: "transparent"
    title: "window-shelf-menu"
    flags: Qt.FramelessWindowHint | Qt.BypassWindowManagerHint
    x: area.x; y: area.y; width: area.width; height: area.height
    visible: true
    function leave() {
        visible = false;
        destroy(50);
    }
    function pressed(name) {
        const real = lines.map((l, i) => l.run ? i : -1).filter(i => i >= 0), at = real.indexOf(chosen);
        if (name === "Escape")
            bar.closeMenu();
        else if (name === "Down" || name === "Tab")
            chosen = real[(at + 1) % real.length];
        else if (name === "Up" || name === "BackTab")
            chosen = real[(Math.max(at, 0) - 1 + real.length) % real.length];
        else if ((name === "Return" || name === "Space") && at >= 0)
            pick(chosen);
    }
    function pick(index) {
        const {run} = lines[index];
        bar.closeMenu();
        run();
    }

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        onPressed: menu.bar.closeMenu()
    }
    Rectangle {
        readonly property int gap: 12
        readonly property var at: ({
            left: [menu.cell.x + menu.cell.width + gap, menu.cell.y], right: [menu.cell.x - width - gap, menu.cell.y],
            top: [menu.cell.x + (menu.cell.width - width) / 2, menu.cell.y + menu.cell.height + gap], bottom: [menu.cell.x + (menu.cell.width - width) / 2, menu.cell.y - height - gap],
        })[menu.side]
        x: Math.round(Math.max(4, Math.min(menu.width - width - 4, at[0] - menu.x)))
        y: Math.round(Math.max(4, Math.min(menu.height - height - 4, at[1] - menu.y)))
        width: column.width + 12; height: column.height + 12
        radius: 10
        color: menu.look.ground
        border.color: menu.look.line
        MouseArea {
            anchors.fill: parent
        }
        Column {
            id: column
            x: 6; y: 6
            width: Math.max(...Array.from(children).map(c => c.wanted ?? 0), 150)
            Repeater {
                model: menu.lines
                Rectangle {
                    required property var modelData
                    required property int index
                    readonly property bool real: !!modelData.run
                    readonly property real wanted: real ? Math.min(360, label.implicitWidth + 24) : 0
                    width: column.width; height: real ? 32 : 9
                    radius: 6
                    color: real && (touch.hovered || menu.chosen === index) ? "#26ffffff" : "transparent"
                    Rectangle {
                        visible: !parent.real
                        x: 4; y: 4; width: parent.width - 8; height: 1
                        color: menu.look.line
                    }
                    Text {
                        id: label
                        x: 12; width: parent.width - 24
                        anchors.verticalCenter: parent.verticalCenter
                        text: parent.modelData.text ?? ""
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        color: menu.look.text
                        font.pixelSize: 13
                    }
                    HoverHandler {
                        id: touch
                    }
                    MouseArea {
                        anchors.fill: parent
                        onClicked: if (parent.real) menu.pick(parent.index)
                    }
                }
            }
        }
    }
}
