import Clutter from 'gi://Clutter';
import Cogl from 'gi://Cogl';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import Pango from 'gi://Pango';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';
import {trySpawn} from 'resource:///org/gnome/shell/misc/util.js';

const PROGRAM = 'pixeltrail-desktop';
const INSTALL_PAGE = 'https://github.com/MustafArikan/PixelTrail#install';
const MAP_WIDTH = 340;
const REFRESH_S = 1;
const TOOLTIP_DELAY_MS = 250;

const turkish = GLib.get_language_names()[0].startsWith('tr');
const locale = turkish ? 'tr' : 'en';
const text = turkish ? {
    explored: share => `Bugün ${share} gezdin`,
    untouched: 'Bugün henüz iz yok',
    off: 'Takip kapalı',
    offHint: 'Başlatınca imlecinin izleri burada belirir.',
    facts: (time, distance) => `${time} hareket, ${distance} piksel yol`,
    minutes: (h, m) => h ? `${h} sa ${m} dk` : m ? `${m} dk` : 'Bir dakikadan az',
    start: 'Takibi başlat',
    stop: 'Takibi durdur',
    open: 'Haritayı aç',
    missing: 'Uygulama kurulu değil',
    missingHint: 'Haritayı PixelTrail uygulaması çizer ve saklar. Önce onu kur.',
    install: 'Uygulamayı indir',
} : {
    explored: share => `${share} explored today`,
    untouched: 'No tracks yet today',
    off: 'Tracking is off',
    offHint: 'Start it and your cursor leaves tracks here.',
    facts: (time, distance) => `${time} moving, ${distance} pixels travelled`,
    minutes: (h, m) => h ? `${h} h ${m} min` : m ? `${m} min` : 'Less than a minute',
    start: 'Start tracking',
    stop: 'Stop tracking',
    open: 'Open the map',
    missing: 'The app is not installed',
    missingHint: 'The PixelTrail app draws and keeps your map. Install it first.',
    install: 'Get the app',
};

const percent = new Intl.NumberFormat(locale, {style: 'percent', maximumSignificantDigits: 2});
const compact = new Intl.NumberFormat(locale, {notation: 'compact', compactDisplay: 'long', maximumSignificantDigits: 3});

/** Engine map values: nothing, untouched, housing and keys, metal, touchpad, estimated, visited. */
const COLORS = new Map([
    [0, [0, 0, 0, 0]],
    [1, [38, 57, 86, 255]],
    [2, [66, 74, 90, 255]],
    [3, [150, 159, 174, 255]],
    [4, [128, 137, 152, 255]],
    [128, [120, 153, 204, 255]],
    [255, [255, 204, 133, 255]],
]);

/** The app may be installed or removed while the shell runs. */
function findProgram() {
    const local = GLib.build_filenamev([GLib.get_home_dir(), '.local', 'bin', PROGRAM]);
    return GLib.find_program_in_path(PROGRAM) ??
        (GLib.file_test(local, GLib.FileTest.IS_EXECUTABLE) ? local : null);
}

/** Always in the top bar. Hovering tells today's share, clicking shows today's map. */
export const Indicator = GObject.registerClass(
class PixelTrailIndicator extends PanelMenu.Button {
    /** `call(method, parameters)` asks the running engine and resolves to its answer. */
    _init(directory, call) {
        super._init(0.5, 'PixelTrail');
        this._call = call;
        this._tracking = false;
        this._timers = new Set();

        this._icon = new St.Icon({
            gicon: Gio.icon_new_for_string(`${directory}/icons/pixeltrail-symbolic.svg`),
            style_class: 'system-status-icon',
        });
        this.add_child(this._icon);

        const item = new PopupMenu.PopupBaseMenuItem({activate: false, hover: false, can_focus: false});
        const today = new St.BoxLayout({
            style_class: 'pixeltrail-today',
            orientation: Clutter.Orientation.VERTICAL,
            x_expand: true,
        });
        this._headline = new St.Label({style_class: 'pixeltrail-headline'});
        this._map = new Clutter.Actor({visible: false});
        this._facts = new St.Label({style_class: 'pixeltrail-facts'});
        this._facts.clutter_text.set({line_wrap: true, ellipsize: Pango.EllipsizeMode.NONE});
        for (const child of [this._headline, this._map, this._facts])
            today.add_child(child);
        item.add_child(today);
        this.menu.addMenuItem(item);
        this._toggle = this.menu.addAction('', () => {
            if (this._tracking)
                this._call('Stop', null).catch(e => console.warn(`PixelTrail: ${e.message}`));
            else
                this._launch('track');
        });
        this._open = this.menu.addAction('', () => {
            if (this._tracking || findProgram())
                this._openWindow();
            else
                Gio.AppInfo.launch_default_for_uri(INSTALL_PAGE, global.create_app_launch_context(0, -1));
        });

        this._tooltip = new St.Label({style_class: 'pixeltrail-tooltip', visible: false});
        Main.layoutManager.addTopChrome(this._tooltip);
        this.connect('notify::hover', () => this._onHover());
        this.menu.connect('open-state-changed', (_menu, open) => this._onOpen(open));
        this.connect('destroy', () => {
            for (const timer of this._timers)
                GLib.source_remove(timer);
            this._timers.clear();
            this._tooltip.destroy();
            this._gone = true;
        });
        this.setTracking(false);
    }

    setTracking(tracking) {
        this._tracking = tracking;
        this._icon.opacity = tracking ? 255 : 115;
        this._toggle.label.text = tracking ? text.stop : text.start;
        if (!tracking)
            this._show(null);
        else if (this.menu.isOpen)
            this._refresh();
    }

    _after(milliseconds, action) {
        const timer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, milliseconds, () => {
            this._timers.delete(timer);
            action();
            return GLib.SOURCE_REMOVE;
        });
        this._timers.add(timer);
    }

    async _status(width) {
        if (!this._tracking)
            return null;
        try {
            const answer = await this._call('Status', new GLib.Variant('(u)', [width]));
            const [observed, total, distance, active, w, h] = answer.deepUnpack();
            return {observed, total, distance, active, w, h, map: answer.get_child_value(6).get_data_as_bytes().toArray()};
        } catch (e) {
            console.warn(`PixelTrail: no status: ${e.message}`);
            return null;
        }
    }

    _headlineFor(status) {
        if (!this._tracking)
            return findProgram() ? text.off : text.missing;
        return status?.observed ? text.explored(percent.format(status.observed / status.total)) : text.untouched;
    }

    async _onHover() {
        if (!this.hover || this.menu.isOpen) {
            this._tooltip.hide();
            return;
        }
        const status = await this._status(0);
        if (this._gone)
            return;
        this._after(TOOLTIP_DELAY_MS, () => {
            if (!this.hover || this.menu.isOpen)
                return;
            this._tooltip.text = this._headlineFor(status);
            this._tooltip.show();
            const [x, y] = this.get_transformed_position();
            const monitor = Main.layoutManager.primaryMonitor;
            const left = x + (this.width - this._tooltip.width) / 2;
            this._tooltip.set_position(
                Math.round(Math.min(left, monitor.x + monitor.width - this._tooltip.width - 6)),
                Math.round(y + this.height + 6));
        });
    }

    _onOpen(open) {
        this._tooltip.hide();
        if (open)
            this._refresh();
    }

    /** Repeats itself while the menu is open. */
    async _refresh() {
        // Closing and opening again must not leave two loops running.
        const turn = this._turn = {};
        const scale = St.ThemeContext.get_for_stage(global.stage).scale_factor;
        const status = await this._status(MAP_WIDTH * scale);
        if (this._gone || turn !== this._turn)
            return;
        this._show(status);
        if (this._tracking && this.menu.isOpen) {
            this._after(REFRESH_S * 1000, () => {
                if (turn === this._turn && this.menu.isOpen)
                    this._refresh();
            });
        }
    }

    _show(status) {
        const missing = !this._tracking && !findProgram();
        this._toggle.visible = !missing;
        this._open.label.text = missing ? text.install : text.open;
        this._headline.text = this._headlineFor(status);
        const minutes = Math.round((status?.active ?? 0) / 60_000);
        this._facts.text = status
            ? text.facts(text.minutes(Math.floor(minutes / 60), minutes % 60), compact.format(status.distance))
            : missing ? text.missingHint : text.offHint;
        this._facts.visible = Boolean(status) || !this._tracking;
        this._map.visible = Boolean(status?.w && status.h);
        if (!this._map.visible)
            return;
        const {w, h, map} = status;
        const pixels = new Uint8Array(w * h * 4);
        for (let i = 0; i < map.length; i++)
            pixels.set(COLORS.get(map[i]) ?? COLORS.get(1), i * 4);
        const image = St.ImageContent.new_with_preferred_size(w, h);
        const context = global.stage.context.get_backend().get_cogl_context();
        image.set_bytes(context, new GLib.Bytes(pixels), Cogl.PixelFormat.RGBA_8888, w, h, w * 4);
        this._map.content = image;
        this._map.set_size(w, h);
    }

    _launch(...args) {
        const program = findProgram();
        try {
            if (!program)
                throw new Error(text.missing);
            trySpawn([program, ...args]);
        } catch (e) {
            Main.notifyError('PixelTrail', e.message);
        }
    }

    _openWindow() {
        const window = global.get_window_actors()
            .map(actor => actor.meta_window)
            .find(w => w.get_wm_class()?.toLowerCase() === PROGRAM);
        if (window)
            Main.activateWindow(window);
        else
            this._launch();
    }
});
