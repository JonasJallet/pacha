// Témoin du banc d'essai : une fenêtre X11 ordinaire (GTK) est-elle affichée par le Shell de test ?
//   tests/shell/run.sh tests/shell/temoin-x11.js --no-extension --x11=Gjs
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import {OUT, capture, finish, note, settle, sleep} from './lib.js';
export const METRICS = {};
export async function run() {
    await settle();
    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.setenv('GDK_BACKEND', 'x11', true);
    launcher.set_stderr_file_path(`${OUT}/temoin.log`);
    const child = launcher.spawnv(['gjs', '-c', `
        imports.gi.versions.Gtk = '3.0';
        const {Gtk} = imports.gi;
        Gtk.init(null);
        const w = new Gtk.Window({title: 'Temoin-X11', default_width: 300, default_height: 200});
        w.add(new Gtk.Label({label: 'témoin'}));
        w.show_all();
        Gtk.main();`]);
    await sleep(2500);
    note('fenêtres connues', global.display.list_all_windows().map(w => `${w.get_title()} | ${w.get_wm_class()} | client ${w.get_client_type()}`));
    const probe = Gio.Subprocess.new(['sh', '-c',
        `{ wmctrl -m; echo ---; xprop -root _NET_SUPPORTING_WM_CHECK _NET_CLIENT_LIST _NET_ACTIVE_WINDOW; echo ---; xwininfo -root -all | sed -n '/Someone wants/,/Do not propagate/p'; echo ---; xwininfo -name Temoin-X11 | grep -E 'Map State|Override'; xprop -name Temoin-X11 WM_STATE _NET_WM_STATE; } > '${OUT}/x11.txt' 2>&1`], Gio.SubprocessFlags.NONE);
    await new Promise(resolve => probe.wait_async(null, () => resolve()));
    await capture('temoin');
    child.force_exit();
    await sleep(200);
    finish();
}
