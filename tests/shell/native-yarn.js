import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {OUT, ROOT, capture, check, finish, note, settle, sleep, waitFor} from './lib.js';

export const METRICS = {};

const BINARY = GLib.getenv('PACHA_BINARY') ?? `${ROOT}/native/target/debug/pacha`;
const LOG = 'cat-yarn.log';
const ours = () => global.get_window_actors().filter(actor => /pacha/i.test(actor.meta_window.get_wm_class() ?? ''));
const rectOf = actor => {
    const rect = actor.meta_window.get_frame_rect();
    return {x: rect.x, y: rect.y, width: rect.width, height: rect.height};
};
const sized = (low, high) => () => ours().find(actor => rectOf(actor).width >= low && rectOf(actor).width <= high) ?? null;
const catActor = sized(150, 190);
const ballActor = sized(10, 80);
const panelActor = sized(280, 320);
const now = () => GLib.get_monotonic_time() / 1000;
const readText = path => {
    try {
        return new TextDecoder().decode(GLib.file_get_contents(path)[1]);
    } catch {
        return '';
    }
};
const log = () => readText(`${OUT}/${LOG}`);
const count = pattern => (log().match(new RegExp(pattern, 'g')) ?? []).length;
const config = () => `${GLib.get_user_config_dir()}/pacha`;

let pointer = null;
function device() {
    pointer ??= Clutter.get_default_backend().get_default_seat().create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);
    return pointer;
}
async function moveTo(x, y, pause = 60) {
    device().notify_absolute_motion(GLib.get_monotonic_time(), x, y);
    await sleep(pause);
}
async function click(x, y, quick = false) {
    if (!quick)
        await moveTo(x - 4, y - 3, 180);
    await moveTo(x, y, quick ? 20 : 180);
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.PRESSED);
    await sleep(quick ? 40 : 70);
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.RELEASED);
    await sleep(quick ? 60 : 250);
}

function run_(args) {
    const process = Gio.Subprocess.new([BINARY, ...args], Gio.SubprocessFlags.STDOUT_PIPE | Gio.SubprocessFlags.STDERR_PIPE);
    return new Promise(resolve => process.communicate_utf8_async(null, null, (source, result) => {
        const [, stdout, stderr] = source.communicate_utf8_finish(result);
        resolve({code: source.get_exit_status(), out: `${stdout ?? ''}${stderr ?? ''}`});
    }));
}

function controls() {
    const found = {};
    for (const match of log().matchAll(/control "(.+?)" (-?[\d.]+) (-?[\d.]+) ([\d.]+) ([\d.]+)/g))
        found[match[1]] = {x: Number(match[2]), y: Number(match[3]), width: Number(match[4]), height: Number(match[5])};
    return found;
}
async function clickControl(label) {
    await waitFor(() => panelActor() !== null && controls()[label] !== undefined, 6000, `control "${label}"`);
    const panel = rectOf(panelActor());
    const control = controls()[label];
    await click(panel.x + control.x + control.width / 2, panel.y + control.y + control.height / 2);
}

function shoot(name) {
    const file = Gio.File.new_for_path(`${OUT}/${name}.png`);
    const stream = file.replace(null, false, Gio.FileCreateFlags.NONE, null);
    const shooter = new Shell.Screenshot();
    return new Promise((resolve, reject) => {
        shooter.screenshot(false, stream, (source, result) => {
            try {
                source.screenshot_finish(result);
                stream.close(null);
                resolve();
            } catch (error) {
                reject(error);
            }
        });
    });
}

function onScreen(rect, monitors) {
    const [x, y] = [rect.x + rect.width / 2, rect.y + rect.height / 2];
    return monitors.some(monitor => x >= monitor.x && x <= monitor.x + monitor.width && y >= monitor.y && y <= monitor.y + monitor.height);
}

function wakesAfter(since) {
    return [...log().matchAll(/wakes at ([\d.]+) s: (\d+) in (\d+) s/g)]
        .map(match => ({at: Number(match[1]), wakes: Number(match[2]), span: Number(match[3])}))
        .filter(item => item.at - item.span >= since);
}

export async function run() {
    await settle();
    const monitors = Main.layoutManager.monitors.map(monitor => ({x: monitor.x, y: monitor.y, width: monitor.width, height: monitor.height}));
    note('screens', monitors);
    GLib.mkdir_with_parents(config(), 0o700);
    GLib.file_set_contents(`${config()}/settings.json`, JSON.stringify({yarnAwakeMs: 25000}));
    GLib.file_set_contents(`${config()}/prefs.json`, JSON.stringify({hookupAsked: true, language: 'fr'}));
    GLib.mkdir_with_parents(`${GLib.get_user_runtime_dir()}/pacha`, 0o700);
    await moveTo(5, 5, 200);
    await shoot('background');
    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.setenv('PACHA_TRACE', '1', true);
    launcher.set_stderr_file_path(`${OUT}/${LOG}`);
    const cat = launcher.spawnv([BINARY]);
    let painted = null;
    let still = null;
    let posePoll = null;
    const samples = [];
    const stays = [];
    let pose = {name: null, rank: 0, since: 0};
    try {
        await waitFor(() => catActor() !== null, 15000, 'cat window');
        await sleep(2500);
        const start = rectOf(catActor());
        note('start', start);
        const actor = catActor();
        let resized = 0;
        const signal = actor.meta_window.connect('size-changed', () => resized++);

        await click(start.x + start.width * 0.45, start.y + start.height * 0.7);
        await clickControl('Jouer à la pelote');
        await waitFor(() => count('yarn: started') === 1, 5000, 'yarn game started').catch(() => {});
        check('the yarn game starts from the board', count('yarn: started') === 1, log().split('\n').filter(line => line.includes('yarn')).join(' | '));
        await waitFor(() => ballActor() !== null, 3000, 'ball window').catch(() => {});
        check('a small window shows the ball', ballActor() !== null);
        posePoll = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 100, () => {
            const found = [...log().matchAll(/cat: pose (\w+) at/g)];
            if (found.length !== pose.rank)
                pose = {name: found[found.length - 1][1], rank: found.length, since: now()};
            return GLib.SOURCE_CONTINUE;
        });
        still = global.stage.connect('after-paint', () => {
            const ball = ballActor();
            if ((pose.name !== 'sitPlay' && pose.name !== 'belly') || !ball)
                return;
            const place = rectOf(ball);
            if (stays.length === 0 || stays[stays.length - 1].rank !== pose.rank)
                stays.push({pose: pose.name, rank: pose.rank, since: pose.since, samples: []});
            stays[stays.length - 1].samples.push({t: now(), x: place.x, y: place.y});
        });

        painted = global.stage.connect('after-paint', () => {
            const cat = catActor();
            const ball = ballActor();
            const actors = global.get_window_actors();
            samples.push({t: Math.round(now()), cat: cat ? rectOf(cat) : null, ball: ball ? rectOf(ball) : null,
                ballAbove: cat && ball ? actors.indexOf(ball) > actors.indexOf(cat) : null});
        });
        const filmed = [];
        await sleep(9000);
        const filmStart = now();
        let index = 0;
        while (now() < filmStart + 2000) {
            const name = `yarn-${String(index++).padStart(3, '0')}`;
            const at = now();
            await shoot(name);
            filmed.push({name, at: Math.round(at), window: catActor() ? rectOf(catActor()) : null});
        }
        GLib.file_set_contents(`${OUT}/films.json`, JSON.stringify({monitors, start, films: [{phase: 'yarn', round: 0, pressed: filmed[0]?.at ?? 0, frames: filmed}]}, null, 1));
        global.stage.disconnect(painted);
        painted = null;
        note('samples', samples.length);
        const playing = samples.filter(sample => sample.cat !== null);
        check('the cat window always has its center on a screen', playing.every(sample => onScreen(sample.cat, monitors)),
            JSON.stringify(playing.find(sample => !onScreen(sample.cat, monitors))));
        check('the ball window always has its center on a screen', playing.every(sample => sample.ball === null || onScreen(sample.ball, monitors)),
            JSON.stringify(playing.find(sample => sample.ball !== null && !onScreen(sample.ball, monitors))));
        const jumps = [];
        for (let at = 1; at < playing.length; at++) {
            const [before, after] = [playing[at - 1], playing[at]];
            if (Math.abs(after.cat.x - before.cat.x) > 40 || Math.abs(after.cat.y - before.cat.y) > 40)
                jumps.push({cat: [before.cat, after.cat], ms: after.t - before.t});
            if (before.ball && after.ball && (Math.abs(after.ball.x - before.ball.x) > 80 || Math.abs(after.ball.y - before.ball.y) > 80))
                jumps.push({ball: [before.ball, after.ball], ms: after.t - before.t});
        }
        check('the cat and its ball never jump (no frozen frame)', jumps.length === 0, JSON.stringify(jumps.slice(0, 4)));
        const moves = playing.filter((sample, at) => at > 0 && sample.cat.x !== playing[at - 1].cat.x).length;
        note('cat window moves', moves);
        check('the cat window follows the cat', moves > 30, moves);
        check('the ball passes in front of the cat', samples.every(sample => sample.ballAbove !== false), JSON.stringify(samples.find(sample => sample.ballAbove === false)));

        const apart = () => {
            const [cat, ball] = [catActor(), ballActor()];
            if (!cat || !ball)
                return false;
            const [a, b] = [rectOf(cat), rectOf(ball)];
            const center = b.x + b.width / 2;
            return center > a.x + a.width + 5 || center < a.x - 5;
        };
        await waitFor(apart, 45000, 'the ball away from the cat').catch(() => {});
        const ball = apart() ? rectOf(ballActor()) : null;
        check('the ball rolls away from the cat at times', ball !== null);
        if (ball) {
            await click(ball.x + ball.width / 2, ball.y + ball.height / 2, true);
            await sleep(600);
            check('a click on the ball does not stop the game', count('yarn: over') === 0 && count('yarn: click') === 0);
        }
        const place = rectOf(catActor());
        await click(place.x + 3, place.y + 3, true);
        await sleep(600);
        check('a click in the cat window, beside the cat, does not stop the game', count('yarn: over') === 0, log().split('\n').filter(line => line.includes('yarn:')).slice(-3).join(' | '));

        const turnAndRun = () => (log().match(/yarn: faces (left|right) at [\d.]+ s\n\[pacha\] cat: play (?:run|walk)[^\n]*\n\[pacha\] yarn: runs/g) ?? []).length;
        let hits = 0;
        const attempts = [];
        for (let attempt = 0; attempt < 3; attempt++) {
            if (attempt > 0) {
                const before = count('yarn: started');
                await run_(['yarn']);
                await waitFor(() => count('yarn: started') > before, 5000, 'game again').catch(() => {});
            }
            const seen = turnAndRun();
            const overs = count('yarn: over');
            await waitFor(() => turnAndRun() > seen, 30000, 'a turn before a run').catch(() => {});
            const right = [...log().matchAll(/yarn: faces (left|right)/g)].pop()?.[1] === 'right';
            const turned = rectOf(catActor());
            await click(turned.x + turned.width * (right ? 0.8 : 0.2), turned.y + turned.height * 0.55, true);
            const stopped = await waitFor(() => count('yarn: over') > overs, 2000, 'game over').then(() => true, () => false);
            attempts.push({right, stopped});
            if (stopped)
                hits++;
            else {
                await run_(['yarn']);
                await sleep(300);
                const lingering = catActor() ? rectOf(catActor()) : null;
                if (lingering)
                    await click(lingering.x + lingering.width * 0.5, lingering.y + lingering.height * 0.62, true);
                await waitFor(() => count('yarn: over') > overs, 3000, 'game over at last').catch(() => {});
            }
            await sleep(1200);
        }
        await capture('yarn-click');
        note('clicks on the head right after a turn', attempts);
        check('a click on the head right after a turn stops the game, every time', hits === 3, JSON.stringify(attempts));
        const lines = log().split('\n');
        const lags = [];
        lines.forEach((line, index) => {
            const faced = /yarn: faces (?:left|right) at ([\d.]+) s/.exec(line);
            if (!faced)
                return;
            const shaped = lines.slice(index + 1).map(next => /shape: the silhouette \S+, at ([\d.]+) s/.exec(next)).find(Boolean);
            if (shaped)
                lags.push(Math.round((Number(shaped[1]) - Number(faced[1])) * 1000));
        });
        note('ms from a turn to its new clickable shape', lags);
        check('after every turn, the clickable shape follows within 150 ms', lags.length >= 3 && lags.every(lag => lag <= 150), JSON.stringify(lags));
        await waitFor(() => ballActor() === null, 3000, 'ball gone').catch(() => {});
        check('then the ball goes away', ballActor() === null);
        const playWakes = [...log().matchAll(/wakes at ([\d.]+) s: (\d+) in (\d+) s/g)].map(match => Number(match[2]));
        note('wakes per 5 s', playWakes);
        check('never more than 60 frames a second', playWakes.every(wakes => wakes <= 300), playWakes.join());

        await sleep(1500);
        const base = {started: count('yarn: started'), over: count('yarn: over'), offered: count('yarn: offered')};
        const started = await run_(['yarn']);
        await waitFor(() => count('yarn: started') === base.started + 1, 5000, 'second game').catch(() => {});
        check('"pacha yarn" starts a game', started.code === 0 && count('yarn: started') === base.started + 1, JSON.stringify(started));
        await sleep(2500);
        await run_(['test']);
        await waitFor(() => count('yarn: over') === base.over + 1 && panelActor() !== null, 6000, 'bubble').catch(() => {});
        await sleep(600);
        await capture('yarn-bubble');
        const panel = panelActor() ? rectOf(panelActor()) : null;
        const sitting = rectOf(catActor());
        check('a bubble stops the game and shows above the cat', count('yarn: over') === base.over + 1 && panel !== null &&
            panel.y + panel.height <= sitting.y + sitting.height * 0.5 && panel.x < sitting.x + sitting.width && panel.x + panel.width > sitting.x,
            JSON.stringify({panel, sitting}));

        const refused = await run_(['yarn']);
        check('while the bubble is there, "pacha yarn" says why and does nothing',
            refused.code === 1 && refused.out.includes('A bubble is waiting') && count('yarn: started') === base.started + 1, JSON.stringify(refused));
        await click(sitting.x + sitting.width * 0.45, sitting.y + sitting.height * 0.7);
        await sleep(800);
        await clickControl('Jouer à la pelote');
        await sleep(800);
        check('and the board entry starts nothing', count('yarn: offered') === base.offered + 1 && count('yarn: started') === base.started + 1,
            log().split('\n').filter(line => line.includes('yarn')).slice(-4).join(' | '));

        await moveTo(5, 5, 200);
        await waitFor(() => panelActor() === null, 20000, 'board and bubble closed').catch(() => {});
        await sleep(1000);
        for (let attempt = 0; attempt < 4 && count('yarn: started') < base.started + 2; attempt++) {
            await run_(['yarn']);
            await waitFor(() => count('yarn: started') === base.started + 2, 3000, 'third game').catch(() => {});
        }
        const third = count('yarn: started') === base.started + 2;
        await waitFor(() => /cat: pose loaf at ([\d.]+) s/.test(log().split('yarn: started').slice(-1)[0]), 45000, 'nap').catch(() => {});
        const napLine = /cat: pose loaf at ([\d.]+) s/.exec(log().split('yarn: started').slice(-1)[0]);
        check('after yarnAwakeMs the cat naps against its ball', third && napLine !== null, log().split('\n').filter(line => /yarn|loaf/.test(line)).slice(-5).join(' | '));
        await sleep(2000);
        const resting = rectOf(catActor());
        await sleep(24000);
        check('asleep, its window no longer moves', JSON.stringify(rectOf(catActor())) === JSON.stringify(resting));
        check('it breathes in its sleep', /cat: play snooze/.test(log().split('pose loaf').slice(-1)[0]));
        const napWakes = napLine ? wakesAfter(Number(napLine[1]) + 1) : [];
        note('wakes per 5 s while napping', napWakes);
        check('the nap only costs its breath', napWakes.length > 0 && napWakes.every(item => item.wakes / item.span * 5 <= 40), JSON.stringify(napWakes));
        await capture('yarn-nap');
        await click(resting.x + resting.width * 0.45, resting.y + resting.height * 0.7);
        await waitFor(() => count('yarn: over') === base.over + 2, 3000, 'woken').catch(() => {});
        await sleep(400);
        check('a click wakes it up and ends the game', count('yarn: over') === base.over + 2 && /cat: play stretch/.test(log().split('yarn: over').slice(-1)[0]));

        actor.meta_window.disconnect(signal);
        check('its window never changes size', resized === 0, resized);
        global.stage.disconnect(still);
        still = null;
        GLib.source_remove(posePoll);
        posePoll = null;
        const judged = stays.map(stay => {
            const kept = stay.samples.filter(sample => sample.t >= stay.since + 400);
            const moves = kept.filter((sample, at) => at > 0 && (sample.x !== kept[at - 1].x || sample.y !== kept[at - 1].y)).length;
            return {pose: stay.pose, ms: kept.length > 0 ? Math.round(kept[kept.length - 1].t - kept[0].t) : 0, frames: kept.length, moves};
        }).filter(stay => stay.ms >= 1100);
        note('stays on the spot', judged);
        check('on the spot, the ball window stays still (at most 4 moves per stay)', judged.length > 0 && judged.every(stay => stay.moves <= 4), JSON.stringify(judged));
    } catch (error) {
        if (painted !== null)
            global.stage.disconnect(painted);
        if (still !== null)
            global.stage.disconnect(still);
        if (posePoll !== null)
            GLib.source_remove(posePoll);
        check(`the scenario finishes (${error.message})`, false);
    }
    cat.send_signal(15);
    await sleep(500);
    finish();
}
