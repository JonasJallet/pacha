// Un écran désactivé pendant que le chat y est assis : il doit revenir sur un écran qui reste
// (Jonas, 01/12/2026 : « je ne vois plus le chat alors que l'application est lancée, suite à
// la désactivation du second écran »). L'écran est désactivé comme le font les Paramètres de
// GNOME : par org.gnome.Mutter.DisplayConfig.
//   tests/shell/run.sh tests/shell/natif-ecran-retire.js --no-extension --x11=pacha --screens=1280x720,1024x768
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {OUT, ROOT, capture, check, finish, note, settle, sleep, waitFor} from './lib.js';

export const METRICS = {};

const BINARY = GLib.getenv('CHAT_MEME_BINARY') ?? `${ROOT}/natif/target/debug/pacha`;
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
    await waitFor(() => ours().length === 0, 5000, 'chat arrêté').catch(() => {});
}

/** Les écrans que le chat a vus, d'après sa trace : « écran NOM LxH+X+Y ». */
function screensSeen(log) {
    const seen = [];
    for (const match of readText(`${OUT}/${log}`).matchAll(/écran (\S+) (\d+)x(\d+)\+(-?\d+)\+(-?\d+)/g)) {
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
    }, 15000, 'fenêtre du chat posée').catch(() => {});
    return last;
}

/** Appel asynchrone : le service est dans ce processus même, un appel bloquant l'attendrait. */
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

/** Applique une configuration où ne restent que les écrans logiques gardés par `keep(x)`. */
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
    note('écrans du banc', monitors);
    if (monitors.length !== 2) {
        check('le banc a deux écrans', false, JSON.stringify(monitors));
        finish();
        return;
    }
    const [first, second] = [...monitors].sort((a, b) => a.x - b.x);
    GLib.mkdir_with_parents(config(), 0o700);
    GLib.file_set_contents(`${config()}/settings.json`, JSON.stringify({life: 'fige'}));

    // Le nom de l'écran 2, tel que le chat le voit, pour y retenir sa place.
    let cat = launch('chat-retire-0.log');
    await placed();
    await sleep(800);
    const other = screensSeen('chat-retire-0.log').find(screen => screen.x === second.x);
    await stop(cat);
    if (!other) {
        check('l\'écran 2 est vu par le chat', false, readText(`${OUT}/chat-retire-0.log`).slice(0, 2000));
        finish();
        return;
    }
    GLib.file_set_contents(`${config()}/prefs.json`, JSON.stringify({home: {screen: other.name, fraction: 0.9}}));

    const log = 'chat-retire.log';
    cat = launch(log);
    const start = await placed();
    note('place de départ', start);
    check('le chat est d\'abord assis sur l\'écran 2', inside(start, second), JSON.stringify(start));
    await sleep(1500);

    // ── l'écran 2 désactivé
    const traced = readText(`${OUT}/${log}`).length;
    try {
        await applyScreens(x => x === first.x);
    } catch (error) {
        check(`l'écran 2 est désactivé (${error.message})`, false);
        await stop(cat);
        finish();
        return;
    }
    await waitFor(() => monitorsNow().length === 1, 5000, 'un seul écran').catch(() => {});
    note('écrans après la désactivation', monitorsNow());
    const remaining = monitorsNow()[0];
    // Mutter range parfois de lui-même la fenêtre sur l'écran qui reste (dans ce banc, oui ; chez
    // Jonas, non) : c'est le chat qui doit s'y poser, dans son coin (48 points du bord droit).
    const corner = place => place !== null && place.x + place.width === remaining.x + remaining.width - 48 &&
        place.y + place.height === remaining.y + remaining.height;
    const moved = await waitFor(() => catWindow() !== null && corner(rectOf(catWindow())), 10000, 'chat revenu')
        .then(() => true, () => false);
    const after = catWindow() ? rectOf(catWindow()) : null;
    note('place après la désactivation', after);
    await capture('ecran-retire');
    check('l\'écran 2 désactivé, le chat se pose dans son coin de l\'écran qui reste', moved, JSON.stringify({after, remaining}));
    const since = readText(`${OUT}/${log}`).slice(traced);
    check('il voit qu\'il ne reste qu\'un écran, et s\'y pose', !/ écran \S+ 1024x768/.test(since) && /posée en \d+,\d+ \(écran \S+ 1280x720\)/.test(since),
        since.split('\n').filter(line => / écran |posée en/.test(line)).join(' | '));
    check('sa place retenue sur l\'écran 2 n\'est pas effacée', readText(`${config()}/prefs.json`).includes(other.name), readText(`${config()}/prefs.json`));

    // ── l'écran 2 rendu : le chat y retourne, à sa place
    try {
        await applyScreensBack(first, second);
    } catch (error) {
        check(`l'écran 2 est rendu (${error.message})`, false);
    }
    await waitFor(() => monitorsNow().length === 2, 5000, 'deux écrans').catch(() => {});
    const back = await waitFor(() => catWindow() !== null && inside(rectOf(catWindow()), monitorsNow().sort((a, b) => a.x - b.x)[1]), 10000, 'chat de retour')
        .then(() => true, () => false);
    note('place après le retour de l\'écran 2', catWindow() ? rectOf(catWindow()) : null);
    check('l\'écran 2 rendu, le chat y retourne', back, JSON.stringify(catWindow() ? rectOf(catWindow()) : null));
    await sleep(500);
    const trace = readText(`${OUT}/${log}`);
    note('écrans vus par le chat au fil de l\'essai', trace.split('\n').filter(line => / écran |posée en/.test(line)).slice(-12));
    await stop(cat);
    finish();
}

/** L'écran 2 n'est plus dans l'état courant une fois désactivé : on le remet à droite du premier. */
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
