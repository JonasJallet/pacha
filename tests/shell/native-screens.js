import Clutter from 'gi://Clutter';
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
const readJson = path => {
    try {
        return JSON.parse(readText(path));
    } catch {
        return null;
    }
};
const config = () => `${GLib.get_user_config_dir()}/pacha`;
const prefsFile = () => `${config()}/prefs.json`;

function launch(log) {
    GLib.unlink(`${GLib.get_home_dir()}/.local/state/pacha/starting`);
    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.setenv('PACHA_TRACE', '1', true);
    launcher.set_stderr_file_path(`${OUT}/${log}`);
    return launcher.spawnv([BINARY]);
}

function command(...args) {
    const process = Gio.Subprocess.new([BINARY, ...args], Gio.SubprocessFlags.STDOUT_SILENCE | Gio.SubprocessFlags.STDERR_SILENCE);
    return new Promise(resolve => process.wait_async(null, (source, result) => {
        source.wait_finish(result);
        resolve(source.get_exit_status());
    }));
}

let pointer = null;
function device() {
    pointer ??= Clutter.get_default_backend().get_default_seat().create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);
    return pointer;
}

async function moveTo(x, y, pause = 60) {
    device().notify_absolute_motion(GLib.get_monotonic_time(), x, y);
    await sleep(pause);
}

async function glide(fromX, x, y) {
    const steps = Math.max(2, Math.round(Math.abs(x - fromX) / 40));
    for (let step = 1; step <= steps; step++)
        await moveTo(fromX + (x - fromX) * step / steps, y, 30);
}

async function press(button = Clutter.BUTTON_PRIMARY) {
    device().notify_button(GLib.get_monotonic_time(), button, Clutter.ButtonState.PRESSED);
    await sleep(60);
}

async function release(button = Clutter.BUTTON_PRIMARY) {
    device().notify_button(GLib.get_monotonic_time(), button, Clutter.ButtonState.RELEASED);
    await sleep(120);
}

function cpu(pid) {
    const fields = readText(`/proc/${pid}/stat`).split(') ')[1].split(' ');
    return Number(fields[11]) + Number(fields[12]);
}

async function stop(cat) {
    cat.send_signal(15);
    await waitFor(() => ours().length === 0, 5000, 'cat stopped').catch(() => {});
}

function screensSeen(log) {
    const seen = [];
    for (const match of readText(`${OUT}/${log}`).matchAll(/screen (\S+) (\d+)x(\d+)\+(-?\d+)\+(-?\d+)( \(primary\))?/g)) {
        if (!seen.some(screen => screen.name === match[1]))
            seen.push({name: match[1], width: Number(match[2]), height: Number(match[3]), x: Number(match[4]), y: Number(match[5]), primary: match[6] !== undefined});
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

export async function run() {
    await settle();
    const monitors = Main.layoutManager.monitors.map(monitor => ({x: monitor.x, y: monitor.y, width: monitor.width, height: monitor.height}));
    note('bench screens', monitors);
    if (monitors.length !== 2) {
        check('the bench has two screens', false, JSON.stringify(monitors));
        finish();
        return;
    }
    const [first, second] = [...monitors].sort((a, b) => a.x - b.x);
    GLib.mkdir_with_parents(config(), 0o700);
    GLib.file_set_contents(`${config()}/settings.json`, JSON.stringify({life: 'frozen'}));

    let cat = launch('cat-screens-1.log');
    await placed();
    await sleep(800);
    const seen = screensSeen('cat-screens-1.log');
    note('screens seen by the cat', seen);
    check('both screens are seen', seen.length === 2, JSON.stringify(seen));
    await stop(cat);
    const other = seen.find(screen => screen.x === second.x);

    if (other) {
        GLib.file_set_contents(prefsFile(), JSON.stringify({home: {screen: other.name, fraction: 0.5}}));
        cat = launch('cat-screens-2.log');
        const place = await placed();
        note('place on screen 2', place);
        check('a home on screen 2 puts the cat there, right on its floor', place !== null && place.x >= second.x &&
            place.x + place.width <= second.x + second.width && place.y + place.height === second.y + second.height, JSON.stringify(place));
        await capture('home-screen-2');
        await stop(cat);
    } else {
        check('a home on screen 2 puts the cat there, right on its floor', false, 'screen 2 not seen');
    }

    GLib.file_set_contents(prefsFile(), JSON.stringify({home: {screen: 'UNPLUGGED-SCREEN', fraction: 0.2}}));
    cat = launch('cat-screens-3.log');
    const corner = await placed();
    const primary = monitors.find(monitor => seen.find(screen => screen.primary && screen.x === monitor.x)) ?? first;
    check('a home on an unknown screen puts the cat in its corner of the primary screen', corner !== null &&
        corner.x + corner.width === primary.x + primary.width - 48 && corner.y + corner.height === primary.y + primary.height, JSON.stringify(corner));
    check('and the remembered home is not erased', readJson(prefsFile())?.home?.screen === 'UNPLUGGED-SCREEN', readText(prefsFile()));
    await stop(cat);

    GLib.unlink(prefsFile());
    try {
        await game(first, second, other);
    } catch (error) {
        check(`the game on two screens finishes (${error.message})`, false);
    }

    GLib.unlink(prefsFile());
    try {
        await carry(first, second, other);
    } catch (error) {
        check(`the carry finishes (${error.message})`, false);
    }
    finish();
}

function controls(log) {
    const found = {};
    for (const match of readText(`${OUT}/${log}`).matchAll(/control "(.+?)" (-?[\d.]+) (-?[\d.]+) ([\d.]+) ([\d.]+)/g))
        found[match[1]] = {x: Number(match[2]), y: Number(match[3]), width: Number(match[4]), height: Number(match[5])};
    return found;
}

const panelWindow = () => {
    const cat = catWindow();
    return ours().find(actor => actor !== cat) ?? null;
};

async function carry(first, second, other) {
    const log = 'cat-screens-carry.log';
    const text = () => readText(`${OUT}/${log}`);
    const count = pattern => (text().match(new RegExp(pattern, 'g')) ?? []).length;
    const cat = launch(log);
    const start = await placed();
    await sleep(1500);
    const middle = {x: start.x + start.width * 0.42, y: start.y + start.height * 0.55};
    await moveTo(middle.x, middle.y, 200);
    await press();
    await release();
    await waitFor(() => controls(log)['Quitter'] !== undefined, 4000, 'board').catch(() => {});
    check('a short click still opens the board', controls(log)['Quitter'] !== undefined, Object.keys(controls(log)).join(', '));
    await press();
    await release();
    await sleep(800);
    await moveTo(middle.x, middle.y, 200);
    await press();
    await sleep(700);
    await release();
    await waitFor(() => count('carry: landed') >= 1, 4000, 'put down').catch(() => {});
    const still = await placed();
    check('grabbed without moving then dropped, it stays in its place', still !== null && Math.abs(still.x - start.x) <= 2 && still.y === start.y,
        JSON.stringify({start, still}));
    check('and its remembered home does not change', (readJson(prefsFile())?.home ?? null) === null, readText(prefsFile()));
    await sleep(800);
    await command('test');
    await waitFor(() => panelWindow() !== null, 4000, 'bubble').catch(() => {});
    const bubbleBefore = panelWindow() !== null;
    await moveTo(middle.x, middle.y, 200);
    await press();
    await sleep(450);
    await waitFor(() => count('carry: picked up') >= 2, 3000, 'picked up').catch(() => {});
    check('a held press grabs the cat', count('carry: picked up') >= 2, text().split('\n').filter(line => line.includes('carry')).join(' | '));
    check('the pointer is a closed hand during the carry', /cursor: grabbing/.test(text()));
    check('the bubble hides during the carry', bubbleBefore && panelWindow() === null, `bubble before: ${bubbleBefore}`);
    const aloft = {x: second.x + Math.round(second.width / 2), y: second.y + 200};
    for (let step = 1; step <= 20; step++)
        await moveTo(middle.x + (aloft.x - middle.x) * step / 20, middle.y + (aloft.y - middle.y) * step / 20, 40);
    await capture('carried');
    await release();
    await waitFor(() => count('carry: landed') >= 2, 4000, 'landed').catch(() => {});
    const landed = await placed();
    note('put down after the carry', landed);
    check('dropped in the air above screen 2: it falls onto its floor', count('carry: dropped') >= 2 && count('carry: landed') >= 2 &&
        landed !== null && landed.x >= second.x && landed.y + landed.height === second.y + second.height, JSON.stringify(landed));
    check('its home is remembered on screen 2', other !== undefined && readJson(prefsFile())?.home?.screen === other.name, readText(prefsFile()));
    await waitFor(() => panelWindow() !== null, 3000, 'bubble back').catch(() => {});
    check('the bubble comes back afterwards', panelWindow() !== null);
    await capture('down-after-carry');
    await sleep(3000);
    await stop(cat);
    const again = launch('cat-screens-carry-2.log');
    const back = await placed();
    check('restarted, it comes back where it was put down', back !== null && back.x >= second.x && back.y + back.height === second.y + second.height, JSON.stringify(back));
    await sleep(2000);
    await stop(again);
}

async function game(first, second, other) {
    const log = 'cat-screens-game.log';
    const text = () => readText(`${OUT}/${log}`);
    const cat = launch(log);
    const start = await placed();
    await sleep(1500);
    const pid = Number(cat.get_identifier());
    await moveTo(first.x + 300, first.y + first.height - 30);
    await command('play');
    const covers = () => {
        const place = catWindow() ? rectOf(catWindow()) : null;
        return place !== null && place.x <= first.x && place.x + place.width >= second.x + second.width;
    };
    await waitFor(covers, 6000, 'game window over both screens').catch(() => {});
    note('game window', catWindow() ? rectOf(catWindow()) : null);
    check('during the game, the window covers both screens', covers(), JSON.stringify(catWindow() ? rectOf(catWindow()) : null));
    const before = cpu(pid);
    const raced = GLib.get_monotonic_time();
    await glide(first.x + 300, second.x + 600, second.y + second.height - 30);
    await waitFor(() => /game: leaps from \(\d+, \d+\) to \(\d+, 0\)/.test(text()), 10000, 'leap over the step').catch(() => {});
    await sleep(3000);
    const jumps = text().split('\n').filter(line => line.includes('game: leaps') || line.includes('game: runs')).slice(-6);
    note('going from one screen to the other', jumps);
    check('a dot on the other screen makes the cat cross over, leaping at the step', /game: leaps from \(\d+, \d+\) to \(\d+, 0\)/.test(text()) &&
        /game: runs from \(\d+, 0\) to \((1[3-9]\d\d|2\d\d\d), 0\)/.test(text()), jumps.join(' | '));
    await capture('game-two-screens');
    for (let lap = 0; lap < 2; lap++) {
        await glide(second.x + 600, first.x + 900, first.y + first.height - 30);
        await glide(first.x + 900, second.x + 600, second.y + second.height - 30);
    }
    const seconds = (GLib.get_monotonic_time() - raced) / 1e6;
    const share = (cpu(pid) - before) / (seconds * 100);
    METRICS.twoScreens = share;
    note('processor during a game on two screens (share of a core)', share.toFixed(3));
    check('a game on two screens costs at most 60 % of a core', share <= 0.6, `${(share * 100).toFixed(1)} %`);
    await press();
    await release();
    await waitFor(() => !covers(), 5000, 'end of game').catch(() => {});
    await waitFor(() => readJson(prefsFile())?.home?.screen !== undefined, 4000, 'home remembered').catch(() => {});
    check('once the game is over, its home is on screen 2', other !== undefined && readJson(prefsFile())?.home?.screen === other.name, readText(prefsFile()));
    const after = await placed();
    check('and its window takes its size back there', after !== null && after.width === start.width && after.x >= second.x, JSON.stringify(after));
    await sleep(2000);
    await stop(cat);
}
