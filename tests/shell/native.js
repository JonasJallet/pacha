import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {OUT, ROOT, capture, check, finish, note, settle, sleep, waitFor} from './lib.js';

export const METRICS = {};

const BINARY = GLib.getenv('PACHA_BINARY') ?? `${ROOT}/native/target/debug/pacha`;
const A = 'aaaaaaaa-0000-4000-8000-000000000001';
const B = 'bbbbbbbb-0000-4000-8000-000000000002';

function launch() {
    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.setenv('PACHA_TRACE', '1', true);
    launcher.set_stderr_file_path(`${OUT}/cat.log`);
    launcher.set_stdout_file_path(`${OUT}/cat.out`);
    return launcher.spawnv([BINARY]);
}

function fire(payload) {
    const args = payload.hook_event_name === 'PermissionRequest' ? [BINARY, 'hook', '--wait'] : [BINARY, 'hook'];
    const process = Gio.Subprocess.new(args, Gio.SubprocessFlags.STDIN_PIPE);
    const done = new Promise((resolve, reject) => {
        process.communicate_utf8_async(JSON.stringify(payload), null, (source, result) => {
            try {
                source.communicate_utf8_finish(result);
                resolve();
            } catch (error) {
                reject(error);
            }
        });
    });
    if (payload.hook_event_name !== 'PermissionRequest')
        return done;
    done.catch(() => {});
    return sleep(150);
}

function launchWindow() {
    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.setenv('GDK_BACKEND', 'wayland', true);
    launcher.set_stderr_file_path(`${OUT}/neighbour.log`);
    return launcher.spawnv(['gjs', '-c', `
        imports.gi.versions.Gtk = '3.0';
        const {Gtk} = imports.gi;
        Gtk.init(null);
        const w = new Gtk.Window({title: 'Neighbour', default_width: 500, default_height: 340});
        w.add(new Gtk.Label({label: 'An ordinary window'}));
        w.show_all();
        Gtk.main();`]);
}

const ours = () => global.get_window_actors().filter(actor => /pacha/i.test(actor.meta_window.get_wm_class() ?? ''));
const rectOf = actor => {
    const rect = actor.meta_window.get_frame_rect();
    return {x: rect.x, y: rect.y, width: rect.width, height: rect.height};
};
const catWindow = () => ours().sort((a, b) => rectOf(b).y + rectOf(b).height - rectOf(a).y - rectOf(a).height)[0] ?? null;
const panelWindow = () => {
    const cat = catWindow();
    return ours().find(actor => actor !== cat) ?? null;
};

let pointer = null;
function device() {
    pointer ??= Clutter.get_default_backend().get_default_seat()
        .create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);
    return pointer;
}

async function moveTo(x, y, pause = 60) {
    device().notify_absolute_motion(GLib.get_monotonic_time(), x, y);
    await sleep(pause);
}

async function click(x, y) {
    await moveTo(x - 4, y - 3, 180);
    await moveTo(x, y, 180);
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.PRESSED);
    await sleep(70);
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.RELEASED);
    await sleep(250);
}

function control(label) {
    let text = '';
    try {
        text = new TextDecoder().decode(GLib.file_get_contents(`${OUT}/cat.log`)[1]);
    } catch {}
    const found = [...text.matchAll(/control "(.+?)" (-?\d+) (-?\d+) (\d+) (\d+)/g)].filter(match => match[1] === label).pop();
    return found ? {x: Number(found[2]), y: Number(found[3]), width: Number(found[4]), height: Number(found[5])} : null;
}

function threads(pid) {
    const found = {};
    const dir = Gio.File.new_for_path(`/proc/${pid}/task`);
    const children = dir.enumerate_children('standard::name', Gio.FileQueryInfoFlags.NONE, null);
    let info;
    while ((info = children.next_file(null)) !== null) {
        const tid = info.get_name();
        try {
            const name = new TextDecoder().decode(GLib.file_get_contents(`/proc/${pid}/task/${tid}/comm`)[1]).trim();
            const fields = new TextDecoder().decode(GLib.file_get_contents(`/proc/${pid}/task/${tid}/stat`)[1]).split(') ')[1].split(' ');
            found[`${name} (${tid})`] = Number(fields[11]) + Number(fields[12]);
        } catch {}
    }
    return found;
}

function fontMemory(pid) {
    let text = '';
    try {
        text = new TextDecoder().decode(GLib.file_get_contents(`/proc/${pid}/smaps`)[1]);
    } catch {
        return null;
    }
    const found = {file: null, size: 0, rss: 0, pss: 0};
    let inside = false;
    for (const line of text.split('\n')) {
        const header = /^[0-9a-f]+-[0-9a-f]+ \S+ \S+ \S+ \S+\s*(.*)$/.exec(line);
        if (header) {
            inside = /CJK|\.ttc$|Gothic|Hiragino/i.test(header[1]);
            if (inside)
                found.file = header[1];
            continue;
        }
        const field = /^(Size|Rss|Pss):\s+(\d+) kB/.exec(line);
        if (inside && field)
            found[field[1].toLowerCase()] += Number(field[2]);
    }
    return found.file === null ? null : found;
}

function usage(pid) {
    const [, status] = GLib.file_get_contents(`/proc/${pid}/status`);
    const text = new TextDecoder().decode(status);
    const read = field => Number(new RegExp(`${field}:\\s+(\\d+)`).exec(text)?.[1] ?? 0);
    const [, stat] = GLib.file_get_contents(`/proc/${pid}/stat`);
    const fields = new TextDecoder().decode(stat).split(') ')[1].split(' ');
    return {rss: read('VmRSS'), anon: read('RssAnon'), cpu: Number(fields[11]) + Number(fields[12])};
}

export async function run() {
    await settle();
    const prefs = GLib.getenv('PACHA_TEST_PREFS');
    const settings = GLib.getenv('PACHA_TEST_SETTINGS');
    const config = `${GLib.get_user_config_dir()}/pacha`;
    GLib.mkdir_with_parents(config, 0o700);
    if (prefs)
        GLib.file_set_contents(`${config}/prefs.json`, prefs);
    if (settings)
        GLib.file_set_contents(`${config}/settings.json`, settings);
    const cat = launch();
    try {
        await play(cat);
    } catch (error) {
        check(`the scenario finishes (${error.message})`, false);
        await capture('failure');
    }
    cat.send_signal(15);
    await sleep(500);
    finish();
}

async function play(cat) {
    const monitor = Main.layoutManager.primaryMonitor;
    const pid = Number(cat.get_identifier());

    await waitFor(() => catWindow() !== null, 15000, 'cat window');
    await sleep(800);
    const actor = catWindow();
    const window = actor.meta_window;
    const place = rectOf(actor);
    note('window', {...place, type: window.get_window_type(), layer: window.get_layer(), taskbar: !window.is_skip_taskbar()});
    check('the cat sits on the bottom edge of the screen', place.y + place.height === monitor.height, `${place.y + place.height}`);
    check('on the right, with its margin', place.x + place.width === monitor.width - 48, `${place.x + place.width}`);
    check('it is in front of ordinary windows', window.get_layer() === 4, `layer ${window.get_layer()}`);
    check('it is not in the taskbar', window.is_skip_taskbar());
    check('it did not take the keyboard', !window.has_focus());

    await waitFor(() => panelWindow() !== null, 8000, 'welcome bubble');
    await sleep(900);
    const hello = rectOf(panelWindow());
    note('bubble', hello);
    check('the bubble is above the cat', hello.y + hello.height <= place.y + place.height / 2 && hello.y >= 0, JSON.stringify(hello));
    check('it does not overflow the screen', hello.x >= 0 && hello.x + hello.width <= monitor.width);
    await capture('1-welcome');
    await waitFor(() => control('Fermer') !== null, 3000, 'bubble close cross').catch(() => {});
    const cross = control('Fermer');
    check('the bubble has its cross at the top right', cross !== null && cross.x + cross.width > hello.width - 40 && cross.y < 30,
        JSON.stringify({cross, bubble: hello}));
    if (cross)
        await click(hello.x + cross.x + cross.width / 2, hello.y + cross.y + cross.height / 2);
    await sleep(600);
    await capture('1b-after-close');
    note('windows after "Fermer"', ours().map(rectOf));
    await waitFor(() => panelWindow() === null, 4000, 'bubble closed by its cross');
    check('the cross closes the bubble', panelWindow() === null);
    await sleep(1600);

    await fire({session_id: A, cwd: '/home/demo/Dev/shop', hook_event_name: 'UserPromptSubmit', prompt: 'x', session_title: 'Invoice migration'});
    await sleep(400);
    await capture('2-at-work');
    await fire({session_id: A, cwd: '/home/demo/Dev/shop', hook_event_name: 'PermissionRequest', tool_name: 'Bash', tool_input: {command: 'npm run build'}});
    await waitFor(() => panelWindow() !== null, 8000, 'permission bubble');
    await sleep(1200);
    await capture('3-permission');
    const seen = control('Vu');
    check('the permission bubble shows "Vu", "Refuser" and "Valider"', seen !== null && control('Refuser') !== null && control('Valider') !== null);
    if (seen) {
        const panel = rectOf(panelWindow());
        await click(panel.x + seen.x + seen.width / 2, panel.y + seen.y + seen.height / 2);
    }
    await waitFor(() => panelWindow() === null, 4000, 'bubble closed by "Vu"');
    check('"Vu" closes the permission bubble', panelWindow() === null);
    await sleep(1500);

    await fire({session_id: B, cwd: '/home/demo/Dev/game', hook_event_name: 'Stop', last_assistant_message: 'I fixed the shader.\n\nEverything compiles.'});
    await waitFor(() => panelWindow() !== null, 8000, 'end of turn bubble');
    await sleep(700);
    await capture('4-jump-for-joy');
    await sleep(1800);
    await capture('5-end-of-turn');

    await click(place.x + place.width * 0.42, place.y + place.height * 0.55);
    await sleep(900);
    await capture('6-board');
    const table = panelWindow() ? rectOf(panelWindow()) : null;
    note('board', table);
    check('a click on the cat opens the board', table !== null && table.height > 120, JSON.stringify(table));

    const catLog = () => new TextDecoder().decode(GLib.file_get_contents(`${OUT}/cat.log`)[1]);
    const tables = () => (catLog().match(/control "Quitter"/g) ?? []).length;
    await click(place.x + place.width * 0.42, place.y + place.height * 0.55);
    await sleep(900);
    const spot = [...catLog().matchAll(/badge (\d+) at \((-?[\d.]+), (-?[\d.]+)\), radius ([\d.]+)/g)].pop();
    check('the badge is shown next to the cat', spot !== undefined, catLog().split('\n').filter(line => line.includes('badge')).slice(-2).join(' | '));
    if (spot) {
        const before = tables();
        await click(place.x + Number(spot[2]), place.y + Number(spot[3]));
        await waitFor(() => tables() > before, 3000, 'board through the badge').catch(() => {});
        check('a click on the badge opens the board', tables() > before, `${before} → ${tables()}`);
        await capture('6b-board-through-the-badge');
        await click(place.x + place.width * 0.42, place.y + place.height * 0.55);
        await sleep(600);
    }

    const hands = pattern => (catLog().match(pattern) ?? []).length;
    await moveTo(200, 200, 400);
    const [handsBefore, arrowsBefore] = [hands(/cursor: hand$/gm), hands(/cursor: arrow$/gm)];
    await moveTo(place.x + place.width * 0.42, place.y + place.height * 0.55, 600);
    check('over the cat, the pointer is a hand', hands(/cursor: hand$/gm) > handsBefore,
        catLog().split('\n').filter(line => line.includes('cursor')).slice(-3).join(' | '));
    await moveTo(200, 200, 600);
    check('away from the cat, the arrow comes back', hands(/cursor: arrow$/gm) > arrowsBefore,
        catLog().split('\n').filter(line => line.includes('cursor')).slice(-3).join(' | '));

    const other = launchWindow();
    let neighbour = null;
    await waitFor(() => {
        neighbour = global.get_window_actors().find(candidate => candidate.meta_window.get_title() === 'Neighbour') ?? null;
        return neighbour !== null;
    }, 8000, 'neighbour window');
    await sleep(600);
    neighbour.meta_window.move_resize_frame(true, monitor.width - 560, monitor.height - 360, 500, 340);
    neighbour.meta_window.activate(global.get_current_time());
    await sleep(800);
    let order = global.get_window_actors();
    check('the cat stays in front of an ordinary window', order.indexOf(actor) > order.indexOf(neighbour));
    check('the neighbour keeps the keyboard', neighbour.meta_window.has_focus());
    await click(place.x + place.width * 0.42, place.y + place.height * 0.55);
    await sleep(500);
    check('a click on the cat does not give it the keyboard', neighbour.meta_window.has_focus() && !window.has_focus());
    await sleep(600);
    const under = (x, y) => {
        let found = global.stage.get_actor_at_pos(Clutter.PickMode.REACTIVE, x, y);
        while (found && found !== actor && found !== neighbour)
            found = found.get_parent();
        return found;
    };
    const empty = [place.x + 6, place.y + place.height - 60];
    check('the empty space around the cat lets the mouse through', under(...empty) === neighbour, String(under(...empty)));
    check('the cat itself receives it', under(place.x + place.width * 0.42, place.y + place.height * 0.6) === actor);
    await capture('7-in-front-of-a-window');
    neighbour.meta_window.make_fullscreen();
    await sleep(1500);
    order = global.get_window_actors();
    check('it steps back behind a fullscreen window', order.indexOf(actor) < order.indexOf(neighbour),
        `layer ${window.get_layer()}`);
    neighbour.meta_window.unmake_fullscreen();
    await sleep(600);
    other.force_exit();
    await sleep(600);

    const [cx, cy] = [place.x + place.width * 0.42, place.y + place.height * 0.5];
    for (let step = 0; step < 14; step++)
        await moveTo(cx + (step % 2 ? 22 : -22), cy, 70);
    await sleep(500);
    await capture('8-petting');
    await moveTo(200, 200, 200);

    await sleep(4000);
    const before = usage(pid);
    const threadsBefore = threads(pid);
    await sleep(20000);
    const after = usage(pid);
    const threadsAfter = threads(pid);
    const spent = {};
    for (const [name, cpu] of Object.entries(threadsAfter)) {
        const delta = cpu - (threadsBefore[name] ?? 0);
        if (delta > 0)
            spent[name] = delta;
    }
    note('idle processor per thread (hundredths of a second)', spent);
    note('cat memory (KB)', {rss: after.rss, anon: after.anon});
    const font = fontMemory(pid);
    note('Japanese font in memory (KB)', font);
    check('the Japanese font is mapped, not copied: less than 2 MB read', font === null || font.rss < 2048, JSON.stringify(font));
    note('processor over 20 s of idle (hundredths of a second)', after.cpu - before.cpu);
    check('idle, the cat uses less than 5 % of a core (over 20 s)', after.cpu - before.cpu <= 100, `${after.cpu - before.cpu}`);
    const log = new TextDecoder().decode(GLib.file_get_contents(`${OUT}/cat.log`)[1]);
    const reads = [...log.matchAll(/work areas read (\d+) times/g)].map(match => Number(match[1])).slice(-3);
    check('idle, the work areas are not read again on every frame', reads.length > 0 && Math.max(...reads) <= 2, JSON.stringify(reads));
    let children = '';
    try {
        children = new TextDecoder().decode(GLib.file_get_contents(`/proc/${pid}/task/${pid}/children`)[1]).trim();
    } catch {}
    check('idle, no child process (sound player)', children === '', children);
    await capture('9-idle');

    check('the cat is still running', !cat.get_if_exited() && !cat.get_if_signaled());
}
