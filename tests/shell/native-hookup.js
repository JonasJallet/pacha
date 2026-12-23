import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import {OUT, ROOT, capture, check, finish, note, settle, sleep, waitFor} from './lib.js';

export const METRICS = {};

const BINARY = GLib.getenv('PACHA_BINARY') ?? `${ROOT}/target/debug/pacha`;
const EVENTS = ['SessionStart', 'UserPromptSubmit', 'PermissionRequest', 'Notification', 'Stop', 'StopFailure', 'SessionEnd'];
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
const exists = path => GLib.file_test(path, GLib.FileTest.EXISTS);

function launch(log) {
    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.setenv('PACHA_TRACE', '1', true);
    launcher.set_stderr_file_path(`${OUT}/${log}`);
    return launcher.spawnv([BINARY]);
}

let pointer = null;
function device() {
    pointer ??= Clutter.get_default_backend().get_default_seat().create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);
    return pointer;
}
async function click(x, y) {
    device().notify_absolute_motion(GLib.get_monotonic_time(), x - 4, y - 3);
    await sleep(180);
    device().notify_absolute_motion(GLib.get_monotonic_time(), x, y);
    await sleep(180);
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.PRESSED);
    await sleep(70);
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.RELEASED);
    await sleep(250);
}

function controls(log) {
    const found = {};
    for (const match of readText(`${OUT}/${log}`).matchAll(/control "(.+?)" (-?[\d.]+) (-?[\d.]+) ([\d.]+) ([\d.]+)/g))
        found[match[1]] = {x: Number(match[2]), y: Number(match[3]), width: Number(match[4]), height: Number(match[5])};
    return found;
}

async function openSettings(log) {
    for (let attempt = 0; attempt < 4 && controls(log)['Réglages'] === undefined; attempt++) {
        const place = rectOf(catWindow());
        await click(place.x + place.width * 0.45, place.y + place.height * 0.7);
        await sleep(700);
    }
    await waitFor(() => panelWindow() !== null && controls(log)['Réglages'] !== undefined, 5000, 'board');
    await sleep(300);
    await capture('board');
    const panel = rectOf(panelWindow());
    const button = controls(log)['Réglages'];
    await click(panel.x + button.x + button.width / 2, panel.y + button.y + button.height / 2);
    await waitFor(() => controls(log)['Retour'] !== undefined, 4000, 'settings page');
}

async function stop(cat) {
    cat.send_signal(15);
    await waitFor(() => ours().length === 0, 5000, 'cat stopped').catch(() => {});
}

export async function run() {
    await settle();
    const home = GLib.get_home_dir();
    const work = OUT.replace(/\/out$/, '');
    if (!home.startsWith(`${work}/`)) {
        check('the Claude Code settings in use are the bench ones', false, home);
        finish();
        return;
    }
    check('the Claude Code settings in use are the bench ones', true, home);
    const settings = `${home}/.claude/settings.json`;
    GLib.file_set_contents(settings, `${JSON.stringify({model: 'opus', permissions: {allow: ['Bash(ls:*)']}}, null, 2)}\n`);
    const config = `${GLib.get_user_config_dir()}/pacha`;
    GLib.mkdir_with_parents(config, 0o700);
    GLib.file_set_contents(`${config}/settings.json`, JSON.stringify({life: 'frozen'}));
    const installed = `${GLib.get_user_data_dir()}/pacha/pacha`;
    note('program placed in', installed);

    const log = 'cat-hookup.log';
    let cat = launch(log);
    const started = GLib.get_monotonic_time();
    try {
        await waitFor(() => catWindow() !== null, 15000, 'cat window');
        await waitFor(() => panelWindow() !== null && controls(log)['Brancher'] !== undefined, 8000, 'the question').catch(() => {});
        check('not hooked up yet: the question comes at startup', controls(log)['Brancher'] !== undefined && controls(log)['Plus tard'] !== undefined,
            Object.keys(controls(log)).join(', '));
        await sleep(900);
        await capture('hookup-question');

        const panel = rectOf(panelWindow());
        const button = controls(log)['Brancher'];
        await click(panel.x + button.x + button.width / 2, panel.y + button.y + button.height / 2);
        await waitFor(() => readText(settings).includes(' hook'), 5000, 'settings written').catch(() => {});
        const written = readJson(settings) ?? {};
        note('Claude Code settings after "Brancher"', written);
        const wired = EVENTS.filter(event => JSON.stringify(written.hooks?.[event] ?? []).includes(`${installed}' hook`));
        check('"Brancher" writes the seven event scripts', wired.length === EVENTS.length, wired.join(', '));
        check('the rest of the settings is kept', written.model === 'opus' && written.permissions?.allow?.[0] === 'Bash(ls:*)', JSON.stringify(written));
        check('the program is placed where the settings point', exists(installed), installed);
        const backups = [];
        const folder = Gio.File.new_for_path(`${home}/.claude`).enumerate_children('standard::name', Gio.FileQueryInfoFlags.NONE, null);
        for (let info = folder.next_file(null); info !== null; info = folder.next_file(null)) {
            if (info.get_name().startsWith('settings.json.before-pacha-'))
                backups.push(info.get_name());
        }
        check('a backup of the settings is made first', backups.length === 1, backups.join(', '));
        check('the answer is kept', readJson(`${config}/prefs.json`)?.hookupAsked === true, readText(`${config}/prefs.json`));
        await sleep(1500);
        await capture('hooked');
    } catch (error) {
        check(`the scenario finishes (${error.message})`, false);
    }
    await sleep(Math.max(0, 11000 - (GLib.get_monotonic_time() - started) / 1000));
    await stop(cat);

    const again = 'cat-hookup-2.log';
    cat = launch(again);
    try {
        await waitFor(() => catWindow() !== null, 15000, 'cat window');
        await sleep(5000);
        check('hooked up: the question does not come back', controls(again)['Brancher'] === undefined, Object.keys(controls(again)).join(', '));
        await openSettings(again);
        await sleep(400);
        check('the settings page shows it, without a "Brancher" button', controls(again)['Branché sur Claude Code'] !== undefined &&
            controls(again)['Brancher sur Claude Code'] === undefined, Object.keys(controls(again)).join(', '));
        await capture('page-hooked');
    } catch (error) {
        check(`the restart finishes (${error.message})`, false);
    }
    await sleep(6000);
    await stop(cat);
    finish();
}
