import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {OUT, ROOT, capture, check, finish, note, settle, sleep, waitFor} from './lib.js';

export const METRICS = {};

const BINARY = GLib.getenv('PACHA_BINARY') ?? `${ROOT}/native/target/debug/pacha`;
const UNIT = 130 / 342;
const OWN = {width: Math.round(440 * UNIT), height: Math.round(456 * UNIT)};

const ours = () => global.get_window_actors().filter(actor => /pacha/i.test(actor.meta_window.get_wm_class() ?? ''));
const rectOf = actor => {
    const rect = actor.meta_window.get_frame_rect();
    return {x: rect.x, y: rect.y, width: rect.width, height: rect.height};
};
const catWindow = () => ours().sort((a, b) => rectOf(b).y + rectOf(b).height - rectOf(a).y - rectOf(a).height)[0] ?? null;
const place = () => (catWindow() ? rectOf(catWindow()) : null);
let launches = 0;
const log = () => {
    const [, bytes] = GLib.file_get_contents(`${OUT}/cat-${launches}.log`);
    return new TextDecoder().decode(bytes);
};
const placements = () => [...log().matchAll(/window (\d+)x\d+ placed at (-?\d+),/g)].map(match => [Number(match[2]), Number(match[1])]);

function launch() {
    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.setenv('PACHA_TRACE', '1', true);
    launcher.set_stderr_file_path(`${OUT}/cat-${++launches}.log`);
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
    pointer ??= Clutter.get_default_backend().get_default_seat()
        .create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);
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

async function dragClick(x, y) {
    await moveTo(x, y, 120);
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.PRESSED);
    for (let step = 1; step <= 4; step++)
        await moveTo(x - step * 10, y + step * 3, 25);
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.RELEASED);
    await sleep(250);
}

function usage(pid) {
    const [, status] = GLib.file_get_contents(`/proc/${pid}/status`);
    const anon = Number(/RssAnon:\s+(\d+)/.exec(new TextDecoder().decode(status))?.[1] ?? 0);
    const [, stat] = GLib.file_get_contents(`/proc/${pid}/stat`);
    const fields = new TextDecoder().decode(stat).split(') ')[1].split(' ');
    return {anon, cpu: Number(fields[11]) + Number(fields[12])};
}

async function click(x, y) {
    await moveTo(x - 4, y - 3, 180);
    await moveTo(x, y, 180);
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.PRESSED);
    await sleep(70);
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.RELEASED);
    await sleep(250);
}

export async function run() {
    await settle();
    const monitor = Main.layoutManager.primaryMonitor;
    const work = Main.layoutManager.getWorkAreaForMonitor(Main.layoutManager.primaryIndex);
    const ground = work.y + work.height;
    note('work area', {x: work.x, y: work.y, width: work.width, height: work.height});
    const config = `${GLib.get_user_config_dir()}/pacha`;
    GLib.mkdir_with_parents(config, 0o700);
    GLib.file_set_contents(`${config}/settings.json`, JSON.stringify({life: 'frozen'}));
    GLib.mkdir_with_parents(`${GLib.get_user_runtime_dir()}/pacha`, 0o700);
    const prefs = () => {
        try {
            const [, bytes] = GLib.file_get_contents(`${config}/prefs.json`);
            return JSON.parse(new TextDecoder().decode(bytes));
        } catch {
            return {};
        }
    };

    let cat = launch();
    try {
        await waitFor(() => place() !== null && place().width === OWN.width, 15000, 'cat window');
        await sleep(1500);
        const corner = place();
        note('in its corner', corner);
        check('at the start, the cat is in its corner', corner.x + corner.width === monitor.width - 48, JSON.stringify(corner));

        await moveTo(640, Math.max(1, work.y - 5));
        check('"pacha play" is taken by the cat', await command('play') === 0);
        const covers = () => {
            const at = place();
            return at !== null && at.x === work.x && at.y === work.y && at.width === work.width && at.height === work.height;
        };
        await waitFor(covers, 5000, 'game window').catch(() => {});
        const strip = place();
        note('game window', strip);
        check('during the game, the window covers the work area', covers(), JSON.stringify(strip));
        check('it stays in front of windows, without taking the keyboard',
            catWindow().meta_window.get_layer() === 4 && !catWindow().meta_window.has_focus());
        await sleep(400);
        await capture('game-1-standing');

        const y = ground - 30;
        await glide(900, 300, y);
        await sleep(700);
        await capture('game-2-run');
        const reach = Math.round(100 * UNIT);
        await waitFor(() => /game: leaps from \(\d+, \d+\) to \(300, 0\)/.test(log()), 8000, 'pounce on the dot').catch(() => {});
        const text = log();
        note('moves', text.split('\n').filter(line => line.includes('game:')));
        check('it runs to stop within paw reach of the dot', new RegExp(`game: runs from \\(\\d+, 0\\) to \\(${300 + reach}, 0\\)`).test(text));
        check('then it pounces on the dot', /game: leaps from \(\d+, \d+\) to \(300, 0\)/.test(text));
        await sleep(900);
        await capture('game-3-catch');

        await glide(300, 760, y);
        await waitFor(() => /game: leaps from \(\d+, \d+\) to \(760, 0\)/.test(log()), 8000, 'second pounce').catch(() => {});
        check('once the dot moves away, it chases it to the other side and pounces again', /game: leaps from \(\d+, \d+\) to \(760, 0\)/.test(log()));
        await sleep(900);
        await capture('game-4-turned');

        await click(760, y);
        await waitFor(() => place()?.width === OWN.width, 5000, 'cat window after the game').catch(() => {});
        await sleep(600);
        const after = place();
        note('after the game', after);
        const middle = after.x + 200 * UNIT;
        check('once the game is over, the window takes its size back', after.width === OWN.width && after.height === OWN.height &&
            after.y + after.height === ground, JSON.stringify(after));
        check('the cat stays where the game took it', Math.abs(middle - 760) <= 6, `middle at ${middle}`);
        check('the end of the game is noted with its catches', /game: over, 2 catch\(es\)/.test(log()), log().split('\n').filter(line => line.includes('game: over')).join());
        await sleep(2500);
        check('once the game is over, it says nothing', !/showBubble/.test(log().split('game: over')[1] ?? ''),
            log().split('\n').filter(line => line.includes('view:')).map(line => line.slice(0, 90)).join(' | '));
        const fraction = () => prefs().home?.fraction;
        await waitFor(() => typeof fraction() === 'number', 3000, 'home remembered').catch(() => {});
        check('its home is remembered, with its screen', typeof fraction() === 'number' && fraction() > 0.3 && fraction() < 0.8 &&
            typeof prefs().home.screen === 'string', JSON.stringify(prefs()));
        await capture('game-5-over');

        cat.send_signal(15);
        await waitFor(() => ours().length === 0, 5000, 'cat stopped');
        cat = launch();
        await waitFor(() => place() !== null && place().width === OWN.width, 15000, 'restarted cat window');
        await sleep(1200);
        const again = place();
        note('on restart', again);
        check('on restart, it is where the game left it', Math.abs(again.x - after.x) <= 2, `${again.x} vs ${after.x}`);

        check('"pacha home" is taken by the cat', await command('home') === 0);
        await waitFor(() => place().x + place().width === monitor.width - 48, 4000, 'back to the corner').catch(() => {});
        const back = place();
        check('it goes back to its corner', back.x + back.width === monitor.width - 48, JSON.stringify(back));
        await sleep(300);
        check('and its home is forgotten', prefs().home === null || prefs().home === undefined, JSON.stringify(prefs()));

        await moveTo(640, Math.max(1, work.y - 5));
        await command('play');
        await waitFor(covers, 5000, 'game window before the height change').catch(() => {});
        GLib.file_set_contents(`${config}/settings.json`, JSON.stringify({life: 'frozen', height: 200}));
        const taller = {width: Math.round(440 * 200 / 342), height: Math.round(456 * 200 / 342)};
        await waitFor(() => place()?.width === taller.width, 5000, 'window at the new size').catch(() => {});
        await sleep(500);
        const resized = place();
        check('the height changes during a game: the game is put away and the window takes the new size',
            resized.width === taller.width && resized.height === taller.height &&
            resized.y + resized.height === ground && resized.x + resized.width === monitor.width - 48,
            JSON.stringify(resized));
        check('the interrupted game is really over', (log().match(/game: over/g) ?? []).length === 1,
            log().split('\n').filter(line => line.includes('game:')).join(' | '));

        const before = placements().length;
        GLib.file_set_contents(`${config}/settings.json`, JSON.stringify({life: 'frozen'}));
        await waitFor(() => place()?.width === OWN.width, 5000, 'window back to its size').catch(() => {});
        await sleep(500);
        const moves = placements().slice(before);
        check('while shrinking, the window does not leave its corner, even for a moment',
            moves.length > 0 && moves.every(([x, width]) => x + width === monitor.width - 48), JSON.stringify(moves));

        GLib.file_set_contents(`${config}/settings.json`, JSON.stringify({life: 'frozen', playIdleStopMs: 1500}));
        await sleep(1200);
        await moveTo(640, Math.max(1, work.y - 5));
        await command('play');
        await waitFor(covers, 5000, 'second game window').catch(() => {});
        check('a second game starts', covers(), JSON.stringify(place()));
        await waitFor(() => place()?.width === OWN.width, 6000, 'end of the game without a mouse').catch(() => {});
        await waitFor(() => place().x === back.x, 3000, 'back to its home').catch(() => {});
        await sleep(400);
        const idle = place();
        check('nobody plays: the game stops by itself, the cat did not move',
            idle.width === OWN.width && Math.abs(idle.x - back.x) <= 2, JSON.stringify(idle));
        GLib.file_set_contents(`${config}/settings.json`, JSON.stringify({life: 'frozen'}));
        await sleep(1200);
        const pid = Number(cat.get_identifier());
        const beforeGame = usage(pid);
        await moveTo(640, Math.max(1, work.y - 5));
        await command('play');
        await waitFor(covers, 5000, 'game window for climbing').catch(() => {});
        const running = usage(pid);
        const threadsBefore = threads(pid);
        const startedRace = GLib.get_monotonic_time();
        for (let lap = 0; lap < 3; lap++) {
            await glide(900, 300, ground - 30);
            await glide(300, 900, ground - 30);
        }
        const ran = usage(pid);
        const spent = {};
        for (const [name, cpu] of Object.entries(threads(pid))) {
            if (cpu - (threadsBefore[name] ?? 0) > 0)
                spent[name] = cpu - (threadsBefore[name] ?? 0);
        }
        note('processor during the run, per thread (hundredths of a second)', spent);
        const seconds = (GLib.get_monotonic_time() - startedRace) / 1e6;
        const share = (ran.cpu - running.cpu) / (seconds * 100);
        note('processor during a run (share of a core)', share.toFixed(3));
        check('during a run, at most 35 % of a core (25 % with the old strip)', share <= 0.35, `${(share * 100).toFixed(1)} %`);
        const high = {x: work.x + work.width - 20, y: ground - Math.round(work.height * 0.75)};
        await glide(900, high.x, high.y);
        await waitFor(() => /game: wall "right"/.test(log()) && /game: climbs/.test(log()), 10000, 'climb').catch(() => {});
        check('a high dot near the right edge makes the cat climb', /game: wall "right"/.test(log()) && /game: climbs/.test(log()),
            log().split('\n').filter(line => line.includes('game:')).slice(-6).join(' | '));
        await sleep(1500);
        await capture('game-6-climb');
        await dragClick(high.x, high.y);
        await waitFor(() => place()?.width === OWN.width, 5000, 'end of the game during the climb').catch(() => {});
        await sleep(800);
        const landed = place();
        check('a click while moving, during the climb, puts the game away, the cat ends on the ground',
            landed.width === OWN.width && landed.y + landed.height === ground && /game: wall null/.test(log()), JSON.stringify(landed));
        await capture('game-7-on-the-ground');
        const afterGame = usage(pid);
        note('private memory before and after the game (KB)', {before: beforeGame.anon, after: afterGame.anon});
        check('after the game, the memory comes back to within 5 MB of what it was', afterGame.anon - beforeGame.anon < 5 * 1024,
            `${Math.round((afterGame.anon - beforeGame.anon) / 1024)} MB more`);

        check('no error in the cat log', !/error|panicked/i.test(log()),
            log().split('\n').filter(line => /error|panicked/i.test(line)).join(' | '));
    } catch (error) {
        check(`the scenario finishes (${error.message})`, false);
        await capture('failure');
    }
    cat.send_signal(15);
    await sleep(500);
    finish();
}
