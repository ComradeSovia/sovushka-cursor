// SPDX-License-Identifier: MIT
// The app renders the owl. This extension only displays its four transparent
// layers and relays pointer position while the user has Follow switched on.
import Clutter from 'gi://Clutter';
import Cogl from 'gi://Cogl';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';
import St from 'gi://St';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as Config from 'resource:///org/gnome/shell/misc/config.js';

const CURSOR = 'work.sovia.Sovushka.Cursor';
const SHELL_VERSION = Number.parseInt(Config.PACKAGE_VERSION, 10);
// Shell 51 dropped pointerWatcher.js. Never try to resolve it on new Shells.
const PointerWatcher = SHELL_VERSION < 51
    ? await import('resource:///org/gnome/shell/ui/pointerWatcher.js') : null;
const PATH = '/work/sovia/Sovushka/Follow';
const IFACE = 'work.sovia.Sovushka.Follow';
const XML = '<node><interface name="work.sovia.Sovushka.Follow">' +
    '<method name="Start"/><method name="Stop"/>' +
    '<method name="Draw"><arg type="ai" direction="in"/>' +
    '<arg type="ay" direction="in"/><arg type="ay" direction="in"/>' +
    '<arg type="ay" direction="in"/><arg type="ay" direction="in"/></method>' +
    '</interface></node>';

export default class SovushkaFollow extends Extension {
    enable() {
        this._owner = null;
        this._approved = null;
        this._session = null;
        this._bus = Gio.DBus.session;
        this._watch = Gio.bus_watch_name_on_connection(this._bus, CURSOR,
            Gio.BusNameWatcherFlags.NONE, (_bus, _name, owner) => {
                this._owner = owner;
            }, () => {
                this._stop();
                this._owner = null;
                this._approved = null;
            });
        this._object = Gio.DBusExportedObject.wrapJSObject(XML, this);
        this._object.export(this._bus, PATH);
    }

    disable() {
        if (this._session)
            this._call('Disabled', null);
        this._stop();
        this._object.unexport();
        Gio.bus_unwatch_name(this._watch);
        this._watch = 0;
        this._object = null;
        this._owner = null;
        this._approved = null;
        this._bus = null;
    }

    _allowed(invocation) {
        if (this._owner && invocation.get_sender() === this._owner)
            return true;
        invocation.return_dbus_error('org.freedesktop.DBus.Error.AccessDenied',
            'Sovushka Cursor is not active.');
        return false;
    }

    _call(method, parameters, finish = null) {
        const session = this._session;
        this._bus.call(this._owner, PATH, IFACE, method, parameters, null,
            Gio.DBusCallFlags.NO_AUTO_START, 2000, null, (bus, result) => {
                try {
                    bus.call_finish(result);
                    if (session === this._session)
                        finish?.();
                } catch {
                    if (session === this._session)
                        this._stop();
                }
            });
    }

    _moved(x, y) {
        const session = this._session;
        if (!session)
            return;
        x = Math.floor(x);
        y = Math.floor(y);
        const output = Main.layoutManager.monitors.find(m =>
            x >= m.x && x < m.x + m.width && y >= m.y && y < m.y + m.height);
        if (!output)
            return;
        if (session.pending) {
            session.last = [x, y];
            return;
        }
        session.pending = true;
        this._call('Moved', new GLib.Variant('(iiiiii)',
            [x, y, output.x, output.y, output.width, output.height]), () => {
            session.pending = false;
            const last = session.last;
            session.last = null;
            if (last)
                this._moved(...last);
        });
    }

    _stop() {
        const session = this._session;
        if (!session)
            return;
        this._session = null;
        session.pointer?.remove();
        if (session.motion)
            session.tracker.disconnect(session.motion);
        if (session.timer)
            GLib.Source.remove(session.timer);
        if (session.monitors)
            Main.layoutManager.disconnect(session.monitors);
        for (const actor of session.layers) {
            Main.layoutManager.removeChrome(actor);
            actor.destroy();
        }
    }

    _loginAllowed(pid) {
        // A login launch has no focused window. Allow only the system
        // executable with an explicit, per-user autostart entry.
        try {
            if (GLib.file_read_link('/proc/' + pid + '/exe') !== '/usr/bin/sovushka')
                return false;
            const file = new GLib.KeyFile();
            const path = GLib.build_filenamev([GLib.get_user_config_dir(), 'autostart',
                'work.sovia.Sovushka.desktop']);
            file.load_from_file(path, GLib.KeyFileFlags.NONE);
            return file.get_boolean('Desktop Entry', 'X-Sovushka-Cursor') &&
                file.get_string('Desktop Entry', 'Exec') === '"/usr/bin/sovushka" --login';
        } catch {
            return false;
        }
    }

    StartAsync(_args, invocation) {
        if (!this._allowed(invocation))
            return;
        // A well-known bus name alone is not proof of a user action. The
        // first Start needs a focused app window or an explicit login item.
        // Keep that grant only for this connection, so closing the preview
        // can resume without waiting for a second window to gain focus.
        if (this._approved === this._owner) {
            this._start(invocation);
            return;
        }
        const owner = this._owner;
        this._bus.call('org.freedesktop.DBus', '/org/freedesktop/DBus',
            'org.freedesktop.DBus', 'GetConnectionUnixProcessID',
            new GLib.Variant('(s)', [owner]), new GLib.VariantType('(u)'),
            Gio.DBusCallFlags.NONE, 1000, null, (bus, result) => {
                try {
                    const [pid] = bus.call_finish(result).deepUnpack();
                    const window = global.display.focus_window;
                    const active = window?.get_pid() === pid &&
                        Shell.WindowTracker.get_default().get_window_app(window)?.get_id() ===
                        'work.sovia.Sovushka.desktop';
                    if (owner === this._owner && (active || this._loginAllowed(pid))) {
                        this._approved = owner;
                        this._start(invocation);
                        return;
                    }
                } catch {
                    // Fail closed if Shell cannot establish the active client.
                }
                invocation.return_dbus_error(IFACE + '.FocusRequired',
                    'Start follow from the active Sovushka Settings window.');
            });
    }

    _start(invocation) {
        this._stop();
        const session = {layers: [], pending: false, last: null};
        this._session = session;
        try {
            // Since Shell 50, hit-testing follows actor reactivity directly.
            const options = {trackFullscreen: true};
            if (SHELL_VERSION < 50)
                options.affectsInputRegion = false;
            for (let i = 0; i < 4; i++) {
                const actor = new Clutter.Actor({reactive: false, visible: false});
                Main.layoutManager.addTopChrome(actor, options);
                session.layers.push(actor);
            }
            if (PointerWatcher) {
                session.pointer = PointerWatcher.getPointerWatcher().addWatch(20,
                    (x, y) => this._moved(x, y));
            } else {
                session.tracker = global.backend.get_cursor_tracker();
                session.motion = session.tracker.connect('position-invalidated', () => {
                    // Coalesce high-rate mice. No recurring timer runs at rest.
                    if (session.timer)
                        return;
                    session.timer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 16, () => {
                        session.timer = 0;
                        const [x, y] = global.get_pointer();
                        this._moved(x, y);
                        return GLib.SOURCE_REMOVE;
                    });
                });
            }
            session.monitors = Main.layoutManager.connect('monitors-changed', () => {
                this._call('Disabled', null);
                this._stop();
            });
            invocation.return_value(null);
            const [x, y] = global.get_pointer();
            this._moved(x, y);
        } catch (error) {
            this._stop();
            invocation.return_dbus_error(IFACE + '.Unavailable', error.message);
        }
    }

    StopAsync(_args, invocation) {
        if (!this._allowed(invocation))
            return;
        this._stop();
        invocation.return_value(null);
    }

    DrawAsync([geometry, ...pixels], invocation) {
        if (!this._allowed(invocation))
            return;
        try {
            if (!this._session || geometry.length !== 16)
                throw new Error('Follow is paused.');
            for (const [index, actor] of this._session.layers.entries()) {
                const [x, y, side, opacity] = geometry.slice(index * 4, index * 4 + 4);
                if (!opacity) {
                    actor.hide();
                    continue;
                }
                const data = pixels[index];
                if (side < 1 || side > 2048 || opacity < 1 || opacity > 255 ||
                    (data.length !== 0 && data.length !== side * side * 4))
                    throw new Error('Invalid sprite.');
                if (data.length) {
                    const image = St.ImageContent.new_with_preferred_size(side, side);
                    const args = [data, Cogl.PixelFormat.BGRA_8888_PRE, side, side, side * 4];
                    if (SHELL_VERSION >= 48)
                        args.unshift(global.stage.context.get_backend().get_cogl_context());
                    image.set_data(...args);
                    actor.set_content(image);
                }
                actor.set_position(x, y);
                actor.set_size(side, side);
                actor.opacity = opacity;
                actor.show();
            }
            invocation.return_value(null);
        } catch (error) {
            this._stop();
            invocation.return_dbus_error(IFACE + '.BadFrame', error.message);
        }
    }
}
