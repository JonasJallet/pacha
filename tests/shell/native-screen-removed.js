import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {OUT, ROOT, capture, check, finish, note, settle, sleep, waitFor} from './lib.js';

export const METRICS = {};

const BINARY = GLib.getenv('PACHA_BINARY') ?? `${ROOT}/native/target/debug/pacha`;
const ours = () => global.get_window_actors().filter(actor => /pacha/i.test(actor.meta_window.get_wm_class() ?? ''));
const rectOf = actor => {
    const rect = actor.meta_window.get_frame_rect();
    return {x: rect.x, y: rect.y, width: rect.width, height: rect.height};
};
const catWindow = () => ours().sort((a, b) => rectOf(b).y + rectOf(b).height - rectOf(a).y - rectOf(a).height)[0] ?? null;
const readText = path => {
    try {
        return new TextDecoder().decode(GLib.file_get_contents(path)[1]);
    } catch {
        return '';
    }
};
const config = () => `${GLib.get_user_config_dir()}/pacha`;
const monitorsNow = () => Main.layoutManager.monitors.map(monitor => ({x: monitor.x, y: monitor.y, width: monitor.width, height: monitor.height}));
const inside = (place, monitor) => place !== null && place.x >= monitor.x && place.x + place.width <= monitor.x + monitor.width &&
    place.y >= monitor.y && place.y + place.height <= monitor.y + monitor.height;

function launch(log) {
    GLib.unlink(`${GLib.get_home_dir()}/.local/state/pacha/starting`);
    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.setenv('PACHA_TRACE', '1', true);
    launcher.set_stderr_file_path(`${OUT}/${log}`);
    return launcher.spawnv([BINARY]);
}

async function stop(cat) {
    cat.send_signal(15);
    await waitFor(() => ours().length === 0, 5000, 'cat stopped').catch(() => {});
}

function screensSeen(log) {
    const seen = [];
    for (const match of readText(`${OUT}/${log}`).matchAll(/screen (\S+) (\d+)x(\d+)\+(-?\d+)\+(-?\d+)/g)) {
        if (!seen.some(screen => screen.name === match[1]))
            seen.push({name: match[1], width: Number(match[2]), height: Number(match[3]), x: Number(match[4]), y: Number(match[5])});
    }
    return seen;
}

async function placed() {
    let last = null;
    let stable = 0;
    await waitFor(() => {
        const cat = catWindow();
        const place = cat ? rectOf(cat) : null;
        stable = place && last && JSON.stringify(place) === JSON.stringify(last) ? stable + 1 : 0;
        last = place;
        return stable >= 3;
    }, 15000, 'cat window placed').catch(() => {});
    return last;
}

function displayConfig(method, parameters = null, type = null) {
    return new Promise((resolve, reject) => Gio.DBus.session.call('org.gnome.Mutter.DisplayConfig', '/org/gnome/Mutter/DisplayConfig',
        'org.gnome.Mutter.DisplayConfig', method, parameters, type ? new GLib.VariantType(type) : null,
        Gio.DBusCallFlags.NONE, 5000, null, (connection, result) => {
            try {
                resolve(connection.call_finish(result));
            } catch (error) {
                reject(error);
            }
        }));
}

async function applyScreens(keep) {
    const [serial, monitors, logical] = (await displayConfig('GetCurrentState')).deepUnpack();
    const current = new Map();
    for (const [[connector], modes] of monitors) {
        const mode = modes.find(([, , , , , , properties]) => properties['is-current']?.deepUnpack()) ??
            modes.find(([, , , , , , properties]) => properties['is-preferred']?.deepUnpack()) ?? modes[0];
        current.set(connector, mode[0]);
    }
    const kept = logical.filter(([x]) => keep(x));
    const hasPrimary = kept.some(([, , , , primary]) => primary);
    const layout = kept.map(([x, y, scale, transform, primary, assigned], index) =>
        [x, y, scale, transform, primary || (!hasPrimary && index === 0), assigned.map(([connector]) => [connector, current.get(connector), {}])]);
    await displayConfig('ApplyMonitorsConfig', new GLib.Variant('(uua(iiduba(ssa{sv}))a{sv})', [serial, 1, layout, {}]));
}

export async function run() {
    await settle();
    const monitors = monitorsNow();
    note('bench screens', monitors);
    if (monitors.length !== 2) {
        check('the bench has two screens', false, JSON.stringify(monitors));
        finish();
        return;
    }
    const [first, second] = [...monitors].sort((a, b) => a.x - b.x);
    GLib.mkdir_with_parents(config(), 0o700);
    GLib.file_set_contents(`${config()}/settings.json`, JSON.stringify({life: 'frozen'}));

    let cat = launch('cat-removed-0.log');
    await placed();
    await sleep(800);
    const other = screensSeen('cat-removed-0.log').find(screen => screen.x === second.x);
    await stop(cat);
    if (!other) {
        check('screen 2 is seen by the cat', false, readText(`${OUT}/cat-removed-0.log`).slice(0, 2000));
        finish();
        return;
    }
    GLib.file_set_contents(`${config()}/prefs.json`, JSON.stringify({home: {screen: other.name, fraction: 0.9}, hookupAsked: true}));

    const log = 'cat-removed.log';
    cat = launch(log);
    const start = await placed();
    note('starting place', start);
    check('the cat first sits on screen 2', inside(start, second), JSON.stringify(start));
    await sleep(1500);

    const traced = readText(`${OUT}/${log}`).length;
    try {
        await applyScreens(x => x === first.x);
    } catch (error) {
        check(`screen 2 is turned off (${error.message})`, false);
        await stop(cat);
        finish();
        return;
    }
    await waitFor(() => monitorsNow().length === 1, 5000, 'a single screen').catch(() => {});
    note('screens after turning off', monitorsNow());
    const remaining = monitorsNow()[0];
    const corner = place => place !== null && place.x + place.width === remaining.x + remaining.width - 48 &&
        place.y + place.height === remaining.y + remaining.height;
    const moved = await waitFor(() => catWindow() !== null && corner(rectOf(catWindow())), 10000, 'cat back')
        .then(() => true, () => false);
    const after = catWindow() ? rectOf(catWindow()) : null;
    note('place after turning off', after);
    await capture('screen-removed');
    check('with screen 2 turned off, the cat sits in its corner of the remaining screen', moved, JSON.stringify({after, remaining}));
    const since = readText(`${OUT}/${log}`).slice(traced);
    check('it sees that only one screen is left, and sits on it', !/ screen \S+ 1024x768/.test(since) && /placed at \d+,\d+ \(screen \S+ 1280x720\)/.test(since),
        since.split('\n').filter(line => / screen |placed at/.test(line)).join(' | '));
    check('its home remembered on screen 2 is not erased', readText(`${config()}/prefs.json`).includes(other.name), readText(`${config()}/prefs.json`));

    try {
        await applyScreensBack(first, second);
    } catch (error) {
        check(`screen 2 is given back (${error.message})`, false);
    }
    await waitFor(() => monitorsNow().length === 2, 5000, 'two screens').catch(() => {});
    const back = await waitFor(() => catWindow() !== null && inside(rectOf(catWindow()), monitorsNow().sort((a, b) => a.x - b.x)[1]), 10000, 'cat returned')
        .then(() => true, () => false);
    note('place after screen 2 comes back', catWindow() ? rectOf(catWindow()) : null);
    check('with screen 2 given back, the cat returns to it', back, JSON.stringify(catWindow() ? rectOf(catWindow()) : null));
    await sleep(500);
    const trace = readText(`${OUT}/${log}`);
    note('screens seen by the cat during the test', trace.split('\n').filter(line => / screen |placed at/.test(line)).slice(-12));

    const before = readText(`${OUT}/${log}`).length;
    const lines = () => readText(`${OUT}/${log}`).slice(before);
    await new Promise(resolve => Gio.Subprocess.new([BINARY, 'yarn'], Gio.SubprocessFlags.STDOUT_SILENCE | Gio.SubprocessFlags.STDERR_SILENCE)
        .wait_async(null, () => resolve()));
    const started = await waitFor(() => /yarn: started/.test(lines()), 5000, 'yarn game').then(() => true, () => false);
    check('a yarn game starts on the two screens', started, lines().split('\n').filter(line => line.includes('yarn')).join(' | '));
    await sleep(1500);
    let changedAt = null;
    const samples = [];
    const changed = Main.layoutManager.connect('monitors-changed', () => {
        changedAt ??= GLib.get_monotonic_time() / 1000;
    });
    const sampling = global.stage.connect('after-paint', () => {
        if (changedAt !== null)
            samples.push({ms: Math.round(GLib.get_monotonic_time() / 1000 - changedAt), windows: ours().map(rectOf)});
    });
    try {
        await applyScreens(x => x === first.x);
    } catch (error) {
        check(`screen 2 is turned off during the yarn game (${error.message})`, false);
    }
    await waitFor(() => monitorsNow().length === 1, 5000, 'a single screen again').catch(() => {});
    const ended = await waitFor(() => /yarn: (over|the screens changed)/.test(lines()), 6000, 'yarn game over').then(() => true, () => false);
    const alone = monitorsNow()[0];
    await waitFor(() => ours().length === 1 && inside(rectOf(catWindow()), alone), 8000, 'cat on the remaining screen').catch(() => {});
    await sleep(500);
    global.stage.disconnect(sampling);
    Main.layoutManager.disconnect(changed);
    const centered = rect => {
        const [x, y] = [rect.x + rect.width / 2, rect.y + rect.height / 2];
        return x >= alone.x && x <= alone.x + alone.width && y >= alone.y && y <= alone.y + alone.height;
    };
    const returned = samples.findIndex(sample => sample.windows.length > 0 && sample.windows.every(centered));
    const astray = returned < 0 ? [] : samples.slice(returned).filter(sample => !sample.windows.every(centered));
    note('screen gone during a yarn game', {firstOnTheRemainingScreen: returned < 0 ? null : samples[returned].ms, astray: astray.slice(0, 3)});
    check('once screen 2 is gone, the cat is on the remaining screen within half a second, and stays there',
        returned >= 0 && samples[returned].ms <= 500 && astray.length === 0, JSON.stringify({returned: returned < 0 ? null : samples[returned], astray: astray.slice(0, 3)}));
    await capture('screen-removed-yarn');
    check('a screen turned off during a yarn game ends it, and the cat sits on the remaining screen',
        ended && ours().length === 1 && inside(rectOf(catWindow()), alone),
        JSON.stringify({ended, windows: ours().map(rectOf), alone}));
    try {
        await applyScreensBack(first, second);
    } catch (error) {
        check(`screen 2 is given back again (${error.message})`, false);
    }
    await waitFor(() => monitorsNow().length === 2, 5000, 'two screens again').catch(() => {});
    await stop(cat);
    finish();
}

async function applyScreensBack(first, second) {
    const [serial, monitors, logical] = (await displayConfig('GetCurrentState')).deepUnpack();
    if (logical.length >= 2)
        return;
    const used = new Set(logical.flatMap(([, , , , , assigned]) => assigned.map(([connector]) => connector)));
    const layout = logical.map(([x, y, scale, transform, primary, assigned]) => [x, y, scale, transform, primary,
        assigned.map(([connector]) => {
            const [, modes] = monitors.find(([[name]]) => name === connector);
            const mode = modes.find(([, , , , , , properties]) => properties['is-current']?.deepUnpack()) ?? modes[0];
            return [connector, mode[0], {}];
        })]);
    for (const [[connector], modes] of monitors) {
        if (used.has(connector))
            continue;
        const mode = modes.find(([, width, height]) => width === second.width && height === second.height) ??
            modes.find(([, , , , , , properties]) => properties['is-preferred']?.deepUnpack()) ?? modes[0];
        layout.push([first.x + first.width, second.y, 1.0, 0, false, [[connector, mode[0], {}]]]);
    }
    await displayConfig('ApplyMonitorsConfig', new GLib.Variant('(uua(iiduba(ssa{sv}))a{sv})', [serial, 1, layout, {}]));
}
