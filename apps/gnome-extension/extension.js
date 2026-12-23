import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {Indicator} from './panel.js';

const NAME = 'io.github.mustafarikan.PixelTrail';
const PATH = '/io/github/mustafarikan/PixelTrail';
const INTERFACE = 'io.github.mustafarikan.PixelTrail1';
// One frame at 60 Hz.
const BATCH_MS = 16;
const MAX_BATCH = 4096;

export default class PixelTrailExtension extends Extension {
    // GNOME disables extensions on the lock screen, so nothing is captured there.
    enable() {
        this._indicator = new Indicator(this.path, (method, parameters) => this._ask(method, parameters));
        Main.panel.addToStatusArea(this.uuid, this._indicator);
        // The engine owns the bus name exactly while it is tracking.
        this._watch = Gio.bus_watch_name(Gio.BusType.SESSION, NAME,
            Gio.BusNameWatcherFlags.NONE,
            (_connection, _name, owner) => this._start(owner),
            () => this._stop());
    }

    disable() {
        if (this._owner) {
            this._flush();
            this._call('Gap', new GLib.Variant('(sx)', ['capture-disabled', -1]));
        }
        this._stop();
        Gio.bus_unwatch_name(this._watch);
        this._watch = null;
        this._indicator.destroy();
        this._indicator = null;
    }

    _start(owner) {
        this._stop();
        this._owner = owner;
        this._samples = [];
        this._lost = 0;
        this._last = null;

        this._sendLayout();
        Main.layoutManager.connectObject('monitors-changed', () => this._sendLayout(), this);
        this._tracker = global.backend.get_cursor_tracker();
        this._tracker.connectObject('position-invalidated', () => this._onMotion(), this);
        this._indicator.setTracking(true);
    }

    _stop() {
        this._tracker?.disconnectObject(this);
        this._tracker = null;
        Main.layoutManager.disconnectObject(this);
        if (this._timer)
            GLib.source_remove(this._timer);
        this._timer = 0;
        this._owner = null;
        this._samples = null;
        this._indicator.setTracking(false);
    }

    _onMotion() {
        const [point] = this._tracker.get_pointer();
        const {x, y} = point;
        if (this._last?.x === x && this._last?.y === y)
            return;
        this._last = {x, y};

        if (this._samples.length < MAX_BATCH)
            this._samples.push([GLib.get_monotonic_time(), x, y]);
        else
            this._lost++;
        // No timer runs while the cursor rests.
        this._timer ||= GLib.timeout_add(GLib.PRIORITY_DEFAULT, BATCH_MS, () => {
            this._timer = 0;
            this._flush();
            return GLib.SOURCE_REMOVE;
        });
    }

    _flush() {
        if (this._samples.length)
            this._call('Motion', new GLib.Variant('(a(tdd))', [this._samples]));
        this._samples = [];
        if (this._lost)
            this._call('Gap', new GLib.Variant('(sx)', ['shell-queue-full', this._lost]));
        this._lost = 0;
    }

    _sendLayout() {
        this._flush();
        const names = new Map(global.backend.get_monitor_manager().get_logical_monitors().map(l => [
            l.get_number(),
            l.get_monitors().map(m => `${m.get_vendor()} ${m.get_product()} ${m.get_serial()}`).join(' + '),
        ]));
        const monitors = Main.layoutManager.monitors.map(m => [
            names.get(m.index) ?? `monitor ${m.index}`,
            m.x, m.y, m.width, m.height,
            global.display.get_monitor_scale(m.index),
        ]);
        this._call('Layout', new GLib.Variant('(a(sddddd))', [monitors]));
    }

    _call(method, parameters) {
        this._ask(method, parameters).catch(e => console.warn(`PixelTrail: ${method} failed: ${e.message}`));
    }

    /** To the unique name, so a later owner of the name never receives old samples. */
    _ask(method, parameters) {
        return new Promise((resolve, reject) => {
            Gio.DBus.session.call(this._owner, PATH, INTERFACE, method, parameters, null,
                Gio.DBusCallFlags.NO_AUTO_START, -1, null, (connection, result) => {
                    try {
                        resolve(connection.call_finish(result));
                    } catch (e) {
                        reject(e);
                    }
                });
        });
    }
}
