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
const expected = height => ({width: Math.round(440 * height / 342), height: Math.round(456 * height / 342)});
const lastRender = () => {
    const [, bytes] = GLib.file_get_contents(`${OUT}/cat.log`);
    const lines = new TextDecoder().decode(bytes).split('\n').filter(line => line.includes('render '));
    return lines.length > 0 ? /render (\d+)x(\d+)/.exec(lines[lines.length - 1]).slice(1).map(Number) : null;
};

async function verify(label, height, right, bottom, monitor) {
    const size = expected(height);
    let place = null;
    await waitFor(() => {
        place = ours().length > 0 ? rectOf(ours()[0]) : null;
        return place !== null && place.width === size.width && place.height === size.height &&
            place.x + place.width === monitor.width - right;
    }, 8000, `${label}: window of ${size.width}×${size.height}`).catch(() => {});
    note(label, place);
    check(`${label}: the window has the size of the cat`, place?.width === size.width && place?.height === size.height,
        JSON.stringify(place));
    check(`${label}: it is in its place`, place && place.x + place.width === monitor.width - right &&
        place.y + place.height === monitor.height - bottom, JSON.stringify(place));
    await sleep(700);
    const render = lastRender();
    check(`${label}: the cat is redrawn at the size of the window`,
        render !== null && render[0] === size.width && render[1] === size.height, JSON.stringify(render));
    await capture(label);
}

export async function run() {
    await settle();
    const monitor = Main.layoutManager.primaryMonitor;
    const config = `${GLib.get_user_config_dir()}/pacha`;
    GLib.mkdir_with_parents(config, 0o700);
    const write = settings => GLib.file_set_contents(`${config}/settings.json`, JSON.stringify(settings));
    write({height: 220, marginRight: 100, marginBottom: 30, life: 'frozen'});

    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.setenv('PACHA_TRACE', '1', true);
    launcher.set_stderr_file_path(`${OUT}/cat.log`);
    const cat = launcher.spawnv([BINARY]);
    const started = GLib.get_monotonic_time();
    try {
        await waitFor(() => ours().length > 0, 15000, 'cat window');
        await verify('at startup', 220, 100, 30, monitor);
        write({height: 150, marginRight: 100, marginBottom: 30, life: 'frozen'});
        await verify('smaller, live', 150, 100, 30, monitor);
        write({height: 260, marginRight: 20, marginBottom: 0, life: 'frozen'});
        await verify('bigger, live', 260, 20, 0, monitor);
    } catch (error) {
        check(`the scenario finishes (${error.message})`, false);
    }
    await sleep(Math.max(0, 11000 - (GLib.get_monotonic_time() - started) / 1000));
    cat.send_signal(15);
    await sleep(400);
    try {
        await page();
    } catch (error) {
        check(`the settings page finishes (${error.message})`, false);
        await capture('page-failure');
    }
    try {
        await languages();
    } catch (error) {
        check(`switching from one language to another finishes (${error.message})`, false);
        await capture('language-failure');
    }
    finish();
}

async function languages() {
    const log = 'cat-language.log';
    const prefs = () => {
        try {
            return JSON.parse(readText(`${GLib.get_user_config_dir()}/pacha/prefs.json`));
        } catch {
            return {};
        }
    };
    const cat = launchAs(log);
    try {
        await waitFor(() => catWindow() !== null, 15000, 'cat window');
        await sleep(11000);
        await openSettings(log);
        check('the page offers three flags, each named in its own language, without "Automatique"', ['Français', 'English', '日本語']
            .every(label => controls(log)[label] !== undefined) && !Object.keys(controls(log)).some(label => label.startsWith('Automatique')),
            Object.keys(controls(log)).join(', '));
        await capture('page-flags');
        await clickControl(log, 'English');
        await waitFor(() => controls(log)['Back'] !== undefined, 4000, 'page in English').catch(() => {});
        check('"English": the page switches to English', controls(log)['Back'] !== undefined && controls(log)['Launch at login'] !== undefined,
            Object.keys(controls(log)).slice(-14).join(', '));
        check('and the choice is kept', prefs().language === 'en', JSON.stringify(prefs()));
        await clickControl(log, '日本語');
        await waitFor(() => controls(log)['戻る'] !== undefined, 4000, 'page in Japanese').catch(() => {});
        await sleep(300);
        await capture('page-japanese');
        check('"日本語": the page switches to Japanese', controls(log)['戻る'] !== undefined && controls(log)['ログイン時に起動'] !== undefined,
            Object.keys(controls(log)).slice(-14).join(', '));
        await clickControl(log, '戻る');
        await waitFor(() => controls(log)['終了'] !== undefined, 4000, 'board in Japanese').catch(() => {});
        await sleep(300);
        await capture('board-japanese');
        check('the board is in Japanese too', controls(log)['終了'] !== undefined && controls(log)['設定'] !== undefined,
            Object.keys(controls(log)).slice(-6).join(', '));
        await clickControl(log, '設定');
        await clickControl(log, 'Français');
        await waitFor(() => controls(log)['Retour'] !== undefined, 4000, 'back to French').catch(() => {});
        check('the French flag brings French back', controls(log)['Retour'] !== undefined && prefs().language === 'fr', JSON.stringify(prefs()));
        check('the trace gives the languages taken', /language: en[\s\S]*language: ja[\s\S]*language: fr/.test(readText(`${OUT}/${log}`)));
    } finally {
        cat.send_signal(15);
        await sleep(400);
    }

    const fresh = 'cat-install.log';
    await waitFor(() => catWindow() === null, 5000, 'cat gone').catch(() => {});
    await sleep(800);
    GLib.file_set_contents(`${GLib.get_user_config_dir()}/pacha/prefs.json`, '{}');
    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.setenv('PACHA_TRACE', '1', true);
    launcher.unsetenv('PACHA_LANGUAGE');
    launcher.set_stderr_file_path(`${OUT}/${fresh}`);
    const installed = launcher.spawnv([BINARY]);
    try {
        await waitFor(() => catWindow() !== null, 15000, 'cat window');
        await sleep(1500);
        for (let attempt = 0; attempt < 4 && controls(fresh)['Quit'] === undefined; attempt++) {
            const place = rectOf(catWindow());
            await click(place.x + place.width * 0.42, place.y + place.height * 0.55);
            await sleep(700);
        }
        check('on install, the cat speaks English (system in French)', controls(fresh)['Quit'] !== undefined &&
            controls(fresh)['Settings'] !== undefined, Object.keys(controls(fresh)).join(', '));
    } finally {
        installed.send_signal(15);
        await sleep(400);
    }
}

const A = 'aaaaaaaa-0000-4000-8000-000000000001';
const B = 'bbbbbbbb-0000-4000-8000-000000000002';
const SOUNDS = () => `${OUT}/sounds.log`;
const readText = path => {
    try {
        return new TextDecoder().decode(GLib.file_get_contents(path)[1]);
    } catch {
        return '';
    }
};
const soundLines = () => readText(SOUNDS()).split('\n').filter(line => line.length > 0);
const exists = path => GLib.file_test(path, GLib.FileTest.EXISTS);

function launchAs(log, player = null) {
    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.setenv('PACHA_TRACE', '1', true);
    if (player)
        launcher.setenv('PACHA_SOUND_PLAYER', player, true);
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
const permission = session => fire({session_id: session, cwd: '/home/demo/Dev/shop', hook_event_name: 'PermissionRequest',
    tool_name: 'Bash', tool_input: {command: 'ls'}});

const catWindow = () => ours().sort((a, b) => rectOf(b).y + rectOf(b).height - rectOf(a).y - rectOf(a).height)[0] ?? null;
const panelWindow = () => {
    const cat = catWindow();
    return ours().find(actor => actor !== cat) ?? null;
};

let pointer = null;
function device() {
    pointer ??= Clutter.get_default_backend().get_default_seat().create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);
    return pointer;
}
async function click(x, y, quick = false) {
    if (!quick) {
        device().notify_absolute_motion(GLib.get_monotonic_time(), x - 4, y - 3);
        await sleep(180);
    }
    device().notify_absolute_motion(GLib.get_monotonic_time(), x, y);
    await sleep(quick ? 20 : 180);
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.PRESSED);
    await sleep(quick ? 30 : 70);
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.RELEASED);
    await sleep(quick ? 20 : 250);
}

async function moveTo(x, y) {
    device().notify_absolute_motion(GLib.get_monotonic_time(), x, y);
    await sleep(120);
}

function controls(log) {
    const found = {};
    for (const match of readText(`${OUT}/${log}`).matchAll(/control "(.+?)" (-?[\d.]+) (-?[\d.]+) ([\d.]+) ([\d.]+)/g))
        found[match[1]] = {x: Number(match[2]), y: Number(match[3]), width: Number(match[4]), height: Number(match[5])};
    return found;
}
async function clickControl(log, label, {fraction = 0.5, quick = false} = {}) {
    await waitFor(() => panelWindow() !== null && controls(log)[label] !== undefined, 5000, `control "${label}"`);
    const panel = rectOf(panelWindow());
    const control = controls(log)[label];
    await click(panel.x + control.x + control.width * fraction, panel.y + control.y + control.height / 2, quick);
}
const lastStartup = log => [...readText(`${OUT}/${log}`).matchAll(/settings: autostart (yes|no)/g)].pop()?.[1] ?? null;

function tableShown(log) {
    const panel = panelWindow();
    const quit = controls(log)['Quitter'];
    const last = [...readText(`${OUT}/${log}`).matchAll(/control "(.+?)"/g)].slice(-2).map(match => match[1]);
    return panel !== null && quit !== undefined && rectOf(panel).height >= quit.y + quit.height &&
        last.join(' ') === 'Quitter Fermer';
}

async function openTable(log) {
    for (let attempt = 0; attempt < 4 && !tableShown(log); attempt++) {
        const place = rectOf(catWindow());
        await click(place.x + place.width * 0.42, place.y + place.height * 0.55);
        await sleep(700);
    }
}

async function openSettings(log) {
    await openTable(log);
    await clickControl(log, 'Réglages');
    await sleep(400);
}

async function page() {
    const log = 'cat-page.log';
    const home = GLib.get_home_dir();
    const config = GLib.get_user_config_dir();
    const work = OUT.replace(/\/out$/, '');
    const scratch = folder => folder.startsWith(`${work}/`) || folder.startsWith(`${GLib.get_tmp_dir()}/`);
    note('page folders', {home, config});
    if (!scratch(home) || !scratch(config)) {
        check('autostart targets a bench folder', false, `${home} · ${config}`);
        return;
    }
    check('autostart targets a bench folder', true, config);
    const autostart = `${config}/autostart/pacha.desktop`;
    const prefsFile = `${GLib.get_user_config_dir()}/pacha/prefs.json`;
    GLib.file_set_contents(`${GLib.get_user_config_dir()}/pacha/settings.json`, JSON.stringify({life: 'frozen'}));

    const cat = launchAs(log);
    try {
        await waitFor(() => catWindow() !== null, 15000, 'cat window');
        await sleep(1500);

        await permission(A);
        await waitFor(() => soundLines().includes('meow.wav 0.50'), 6000, 'meow').catch(() => {});
        check('a permission meows', soundLines().includes('meow.wav 0.50'), JSON.stringify(soundLines()));
        await waitFor(() => panelWindow() !== null, 4000, 'bubble').catch(() => {});
        await sleep(600);
        await clickControl(log, 'Vu');
        await waitFor(() => panelWindow() === null, 4000, 'permission seen').catch(() => {});

        await openSettings(log);
        const settingsButton = controls(log)['Réglages'];
        const quitButton = controls(log)['Quitter'];
        check('in the board, "Réglages" is right before "Quitter"', settingsButton && quitButton &&
            Math.abs(settingsButton.y - quitButton.y) <= 2 && settingsButton.x < quitButton.x &&
            quitButton.x - (settingsButton.x + settingsButton.width) < 20, JSON.stringify({settingsButton, quitButton}));
        await waitFor(() => controls(log)['Retour'] !== undefined, 4000, 'page').catch(() => {});
        check('"Réglages" opens the page', controls(log)['Retour'] !== undefined, Object.keys(controls(log)).join(', '));
        const cargo = readText(`${ROOT}/native/Cargo.toml`).match(/^version = "(.+)"/m)?.[1];
        const version = controls(log)[`version ${cargo}`];
        const back = controls(log)['Retour'];
        const close = controls(log)['Fermer'];
        check(`the version (${cargo}) is at the bottom of the page, "Retour" at the top left on the line of the cross`,
            version !== undefined && back !== undefined && close !== undefined && version.y > back.y + 100 && back.x < 30 &&
            Math.abs(back.y + back.height / 2 - (close.y + close.height / 2)) <= 2,
            JSON.stringify({version, back, close}));
        await capture('settings-page');
        await clickControl(log, 'Noir');
        await waitFor(() => readText(`${OUT}/${log}`).includes('coat black · pattern spots'), 4000, 'black').catch(() => {});
        check('change the coat while a session is waiting', readText(`${OUT}/${log}`).includes('coat black · pattern spots') &&
            !/coat \S+ · pattern \S+: /.test(readText(`${OUT}/${log}`)), readText(`${OUT}/${log}`).split('\n').filter(line => line.includes('coat ')).join(' | '));
        await capture('coat-black');

        await clickControl(log, 'Roux');
        await clickControl(log, 'Tigré');
        await waitFor(() => readText(`${OUT}/${log}`).includes('coat ginger · pattern tabby'), 4000, 'ginger tabby').catch(() => {});
        await sleep(300);
        const prefs = JSON.parse(readText(prefsFile) || '{}');
        check('choosing "Roux" then "Tigré" changes the cat and keeps it',
            readText(`${OUT}/${log}`).includes('coat ginger · pattern tabby') && prefs.coat === 'ginger' && prefs.pattern === 'tabby', JSON.stringify(prefs));
        await capture('ginger-tabby');

        await clickControl(log, 'Lancer à l\'ouverture de session');
        await waitFor(() => exists(autostart), 3000, 'desktop entry').catch(() => {});
        check('ticking "Lancer à l\'ouverture de session" writes the file', exists(autostart) && lastStartup(log) === 'yes', autostart);
        await clickControl(log, 'Lancer à l\'ouverture de session');
        await waitFor(() => !exists(autostart), 3000, 'entry removed').catch(() => {});
        check('unticking removes it', !exists(autostart) && lastStartup(log) === 'no');
        await clickControl(log, 'Lancer à l\'ouverture de session', {quick: true});
        await clickControl(log, 'Lancer à l\'ouverture de session', {quick: true});
        await sleep(800);
        check('two quick toggles: the final system state follows the box',
            exists(autostart) === (lastStartup(log) === 'yes'), `file ${exists(autostart)}, box ${lastStartup(log)}`);
        if (exists(autostart)) {
            await clickControl(log, 'Lancer à l\'ouverture de session');
            await waitFor(() => !exists(autostart), 3000, 'entry removed').catch(() => {});
        }

        await clickControl(log, 'Volume', {fraction: 0.3});
        await waitFor(() => soundLines().some(line => /^mrrp\.wav 0\.(2[5-9]|3[0-5])$/.test(line)), 3000, 'mrrp').catch(() => {});
        check('releasing the volume plays mrrp at the new volume', soundLines().some(line => /^mrrp\.wav 0\.(2[5-9]|3[0-5])$/.test(line)),
            JSON.stringify(soundLines()));

        await clickControl(log, 'Sons');
        await waitFor(() => JSON.parse(readText(prefsFile) || '{}').sound === false, 3000, 'sounds off').catch(() => {});
        let before = soundLines().length;
        await command('test');
        await sleep(2500);
        check('sounds off: nothing', JSON.parse(readText(prefsFile) || '{}').sound === false && soundLines().length === before,
            JSON.stringify(soundLines().slice(before)));
        await openSettings(log);
        await clickControl(log, 'Sons');
        await waitFor(() => JSON.parse(readText(prefsFile) || '{}').sound === true, 3000, 'sounds back on').catch(() => {});

        await openSettings(log);
        await clickControl(log, 'Plus court');
        await waitFor(() => JSON.parse(readText(prefsFile) || '{}').closeMs === 5000, 3000, 'closing at 5 s').catch(() => {});
        check('"Fermeture auto" at 5 s', JSON.parse(readText(prefsFile) || '{}').closeMs === 5000, readText(prefsFile));
        const closesWithin = async (low, high) => {
            const start = GLib.get_monotonic_time();
            await waitFor(() => panelWindow() === null, high * 1000 + 500, 'closing').catch(() => {});
            const seconds = (GLib.get_monotonic_time() - start) / 1e6;
            return {ok: panelWindow() === null && seconds >= low && seconds <= high, seconds: seconds.toFixed(1)};
        };
        await moveTo(40, 40);
        let closed = await closesWithin(3.5, 8);
        check('the page closes by itself', closed.ok, `${closed.seconds} s`);
        await openTable(log);
        const panel = rectOf(panelWindow());
        await moveTo(panel.x + panel.width / 2, panel.y + 20);
        await sleep(8000);
        check('not under the mouse', panelWindow() !== null);
        await moveTo(40, 40);
        closed = await closesWithin(3.5, 8);
        check('it closes once the mouse is gone', closed.ok, `${closed.seconds} s`);
        await command('test');
        await waitFor(() => panelWindow() !== null, 4000, 'test bubble').catch(() => {});
        closed = await closesWithin(3.5, 8);
        check('a bubble closes by itself', closed.ok, `${closed.seconds} s`);
        const catAt = rectOf(catWindow());
        const onCat = [catAt.x + catAt.width * 0.42, catAt.y + catAt.height * 0.55];
        await click(...onCat);
        await waitFor(() => panelWindow() !== null, 3000, 'board opened with a click').catch(() => {});
        await click(...onCat);
        await waitFor(() => panelWindow() === null, 3000, 'board closed with a click').catch(() => {});
        await sleep(6500);
        await click(...onCat);
        await sleep(1500);
        check('reopened with a single click after a close by click, the board stays open', panelWindow() !== null);
        await moveTo(40, 40);
        await closesWithin(3.5, 8);

        await command('quiet', 'on');
        await sleep(5500);
        before = soundLines().length;
        await permission(B);
        await sleep(3000);
        check('"quiet": no meow', !soundLines().slice(before).some(line => line.startsWith('meow')), JSON.stringify(soundLines().slice(before)));
        await command('quiet', 'off');

        before = soundLines().length;
        await command('pet');
        await waitFor(() => soundLines().slice(before).some(line => line.startsWith('purr.wav')), 3000, 'purr').catch(() => {});
        check('petting purrs', soundLines().slice(before).some(line => line.startsWith('purr.wav')), JSON.stringify(soundLines().slice(before)));
        await openTable(log);
        before = soundLines().length;
        await command('pet');
        await waitFor(() => soundLines().slice(before).some(line => line.startsWith('purr.wav')), 2000, 'purr').catch(() => {});
        if (!tableShown(log))
            await openTable(log);
        await clickControl(log, 'Quitter', {quick: true});
        await waitFor(() => catWindow() === null, 5000, 'cat gone').catch(() => {});
        await sleep(1500);
        const [, out] = GLib.spawn_command_line_sync('pgrep -f fake-player');
        const left = new TextDecoder().decode(out).trim();
        check('quitting during a purr leaves no player', catWindow() === null && left === '', left);
    } finally {
        cat.send_signal(15);
        await sleep(400);
    }

    const silent = launchAs('cat-no-player.log', '/nonexistent/player');
    try {
        await waitFor(() => catWindow() !== null, 15000, 'cat window');
        await sleep(800);
        await permission(A);
        await sleep(800);
        const start = GLib.get_monotonic_time();
        const code = await command('status');
        const seconds = (GLib.get_monotonic_time() - start) / 1e6;
        check('missing player: the cat answers', code === 0 && seconds < 2 && catWindow() !== null, `code ${code}, ${seconds.toFixed(2)} s`);
    } finally {
        silent.send_signal(15);
        await sleep(400);
    }
}
