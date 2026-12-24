// What GNOME 46 (Ubuntu 24.04) and 48 (Debian 13) call by other names than GNOME 50 and 51.
import Clutter from 'gi://Clutter';
import St from 'gi://St';

const TURNS = !!St.BoxLayout.find_property('orientation');

export function boxLayout(vertical, params) {
    const way = TURNS ? {orientation: vertical ? Clutter.Orientation.VERTICAL : Clutter.Orientation.HORIZONTAL} : {vertical};
    return new St.BoxLayout({...params, ...way});
}

export function onRightClick(actor, call) {
    if (Clutter.ClickGesture) {
        const click = new Clutter.ClickGesture({required_button: Clutter.BUTTON_SECONDARY, recognize_on_press: true});
        click.connect('recognize', call);
        actor.add_action(click);
        return;
    }
    actor.connect('button-press-event', (_actor, event) => {
        if (event.get_button() !== Clutter.BUTTON_SECONDARY)
            return Clutter.EVENT_PROPAGATE;
        call();
        return Clutter.EVENT_STOP;
    });
}

// Clicks that are not on the actor, while everything goes to it. Returns how to stop listening.
export function onClickOutside(actor, call) {
    const outside = event => !actor.contains(global.stage.get_event_actor(event));
    if (Clutter.ClickGesture) {
        const click = new Clutter.ClickGesture({recognize_on_press: true});
        click.connect('may-recognize', gesture => outside(gesture.get_point_event(0)));
        click.connect('recognize', call);
        actor.add_action_full('window-shelf-outside', Clutter.EventPhase.CAPTURE, click);
        return () => actor.remove_action(click);
    }
    const id = actor.connect('captured-event', (_actor, event) => {
        if (event.type() !== Clutter.EventType.BUTTON_PRESS || !outside(event))
            return Clutter.EVENT_PROPAGATE;
        call();
        return Clutter.EVENT_STOP;
    });
    return () => actor.disconnect(id);
}
