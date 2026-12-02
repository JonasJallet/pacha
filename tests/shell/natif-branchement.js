// Le programme natif, pas encore branché sur Claude Code : au démarrage, une bulle le
// propose ; « Brancher » écrit les scripts d'événement dans les réglages de Claude Code
// du faux dossier personnel du banc (jamais dans les vrais), et la question ne revient pas.
//   tests/shell/run.sh tests/shell/natif-branchement.js --no-extension --x11=pacha
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import {OUT, ROOT, capture, check, finish, note, settle, sleep, waitFor} from './lib.js';

export const METRICS = {};

const BINARY = GLib.getenv('CHAT_MEME_BINARY') ?? `${ROOT}/natif/target/debug/pacha`;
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

/** Les commandes du panneau, telles que le chat les note : « commande « libellé » x y l h ». */
function controls(log) {
    const found = {};
    for (const match of readText(`${OUT}/${log}`).matchAll(/commande « (.+?) » (-?[\d.]+) (-?[\d.]+) ([\d.]+) ([\d.]+)/g))
        found[match[1]] = {x: Number(match[2]), y: Number(match[3]), width: Number(match[4]), height: Number(match[5])};
    return found;
}

/** Ouvre le tableau d'un clic sur le chat, puis la page des réglages. */
async function openSettings(log) {
    for (let attempt = 0; attempt < 4 && controls(log)['Réglages'] === undefined; attempt++) {
        const place = rectOf(catWindow());
        await click(place.x + place.width * 0.42, place.y + place.height * 0.55);
        await sleep(700);
    }
    await waitFor(() => panelWindow() !== null && controls(log)['Réglages'] !== undefined, 5000, 'tableau');
    await sleep(300);
    await capture('tableau');
    const panel = rectOf(panelWindow());
    const button = controls(log)['Réglages'];
    await click(panel.x + button.x + button.width / 2, panel.y + button.y + button.height / 2);
    await waitFor(() => controls(log)['Retour'] !== undefined, 4000, 'page des réglages');
}

/** Le chat éteint proprement, puis plus de fenêtre. */
async function stop(cat) {
    cat.send_signal(15);
    await waitFor(() => ours().length === 0, 5000, 'chat arrêté').catch(() => {});
}

export async function run() {
    await settle();
    // Tout se joue dans le faux dossier personnel du banc : on le vérifie avant d'écrire.
    const home = GLib.get_home_dir();
    const work = OUT.replace(/\/out$/, '');
    if (!home.startsWith(`${work}/`)) {
        check('les réglages de Claude Code visés sont ceux du banc', false, home);
        finish();
        return;
    }
    check('les réglages de Claude Code visés sont ceux du banc', true, home);
    const settings = `${home}/.claude/settings.json`;
    GLib.file_set_contents(settings, `${JSON.stringify({model: 'opus', permissions: {allow: ['Bash(ls:*)']}}, null, 2)}\n`);
    const config = `${GLib.get_user_config_dir()}/pacha`;
    GLib.mkdir_with_parents(config, 0o700);
    GLib.file_set_contents(`${config}/settings.json`, JSON.stringify({life: 'fige'}));
    // Là où le chat range son programme : le dossier de données de la session (l'outil de
    // test de GNOME en donne un temporaire).
    const installed = `${GLib.get_user_data_dir()}/pacha/pacha`;
    note('programme rangé dans', installed);

    const log = 'chat-branchement.log';
    let cat = launch(log);
    const started = GLib.get_monotonic_time();
    try {
        await waitFor(() => catWindow() !== null, 15000, 'fenêtre du chat');
        await waitFor(() => panelWindow() !== null && controls(log)['Brancher'] !== undefined, 8000, 'la question').catch(() => {});
        check('pas encore branché : la question vient au démarrage', controls(log)['Brancher'] !== undefined && controls(log)['Plus tard'] !== undefined,
            Object.keys(controls(log)).join(', '));
        await capture('question-brancher');

        const panel = rectOf(panelWindow());
        const button = controls(log)['Brancher'];
        await click(panel.x + button.x + button.width / 2, panel.y + button.y + button.height / 2);
        await waitFor(() => readText(settings).includes(' hook'), 5000, 'réglages écrits').catch(() => {});
        const written = readJson(settings) ?? {};
        note('réglages de Claude Code après « Brancher »', written);
        const wired = EVENTS.filter(event => JSON.stringify(written.hooks?.[event] ?? []).includes(`${installed}' hook`));
        check('« Brancher » écrit les sept scripts d\'événement', wired.length === EVENTS.length, wired.join(', '));
        check('le reste des réglages est gardé', written.model === 'opus' && written.permissions?.allow?.[0] === 'Bash(ls:*)', JSON.stringify(written));
        check('le programme est rangé à l\'endroit où les réglages renvoient', exists(installed), installed);
        const backups = [];
        const folder = Gio.File.new_for_path(`${home}/.claude`).enumerate_children('standard::name', Gio.FileQueryInfoFlags.NONE, null);
        for (let info = folder.next_file(null); info !== null; info = folder.next_file(null)) {
            if (info.get_name().startsWith('settings.json.avant-pacha-'))
                backups.push(info.get_name());
        }
        check('une sauvegarde des réglages est faite avant', backups.length === 1, backups.join(', '));
        check('la réponse est gardée', readJson(`${config}/prefs.json`)?.hookupAsked === true, readText(`${config}/prefs.json`));
        await sleep(1500);
        await capture('branche');
    } catch (error) {
        check(`le scénario va au bout (${error.message})`, false);
    }
    // Un chat arrêté dans ses dix premières secondes repart en mode sans échec.
    await sleep(Math.max(0, 11000 - (GLib.get_monotonic_time() - started) / 1000));
    await stop(cat);

    // ── redémarré : branché, plus de question
    const again = 'chat-branchement-2.log';
    cat = launch(again);
    try {
        await waitFor(() => catWindow() !== null, 15000, 'fenêtre du chat');
        await sleep(5000);
        check('branché : la question ne revient pas', controls(again)['Brancher'] === undefined, Object.keys(controls(again)).join(', '));
        await openSettings(again);
        await sleep(400);
        check('la page des réglages le montre, sans bouton « Brancher »', controls(again)['Branché sur Claude Code'] !== undefined &&
            controls(again)['Brancher sur Claude Code'] === undefined, Object.keys(controls(again)).join(', '));
        await capture('page-branche');
    } catch (error) {
        check(`le redémarrage va au bout (${error.message})`, false);
    }
    await sleep(6000);
    await stop(cat);
    finish();
}
