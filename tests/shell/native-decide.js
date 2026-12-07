import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import {OUT, ROOT, capture, check, finish, note, settle, sleep, waitFor} from './lib.js';

const BINARY = GLib.getenv('PACHA_BINARY') ?? `${ROOT}/native/target/debug/pacha`;
const LOG = 'cat.log';
const A = 'aaaaaaaa-0000-4000-8000-000000000001';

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

function readText(path) {
    try {
        return new TextDecoder().decode(GLib.file_get_contents(path)[1]);
    } catch {
        return '';
    }
}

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

function controls() {
    const found = {};
    for (const match of readText(`${OUT}/${LOG}`).matchAll(/control "(.+?)" (-?[\d.]+) (-?[\d.]+) ([\d.]+) ([\d.]+)/g))
        found[match[1]] = {x: Number(match[2]), y: Number(match[3]), width: Number(match[4]), height: Number(match[5])};
    return found;
}
async function clickControl(label, quick = false) {
    await waitFor(() => panelWindow() !== null && controls()[label] !== undefined, 6000, `control "${label}"`);
    const panel = rectOf(panelWindow());
    const control = controls()[label];
    await click(panel.x + control.x + control.width / 2, panel.y + control.y + control.height / 2, quick);
}

function cardScroll() {
    const found = [...readText(`${OUT}/${LOG}`).matchAll(/card (-?\d+) (-?\d+) (\d+) (\d+) scrolled (\d+) of (\d+)/g)].pop();
    if (!found)
        return null;
    const [x, y, width, height, offset, room] = found.slice(1).map(Number);
    return {x, y, width, height, offset, room};
}
async function wheelOnCard(turns) {
    const panel = rectOf(panelWindow());
    const card = cardScroll();
    device().notify_absolute_motion(GLib.get_monotonic_time(), panel.x + card.x + card.width / 2, panel.y + card.y + card.height / 2);
    await sleep(150);
    for (let turn = 0; turn < turns; turn++) {
        device().notify_discrete_scroll(GLib.get_monotonic_time(), Clutter.ScrollDirection.DOWN, Clutter.ScrollSource.WHEEL);
        await sleep(25);
    }
    await sleep(400);
    return cardScroll();
}

async function hold(label, milliseconds) {
    const panel = rectOf(panelWindow());
    const control = controls()[label];
    device().notify_absolute_motion(GLib.get_monotonic_time(), panel.x + control.x + control.width / 2, panel.y + control.y + control.height / 2);
    await sleep(20);
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.PRESSED);
    await sleep(milliseconds);
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.RELEASED);
    await sleep(100);
}

function command(args) {
    const process = Gio.Subprocess.new([BINARY, ...args], Gio.SubprocessFlags.NONE);
    return new Promise(resolve => process.wait_async(null, () => resolve()));
}

function ask(toolName, toolInput) {
    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.STDIN_PIPE | Gio.SubprocessFlags.STDOUT_PIPE});
    launcher.setenv('PACHA_REQUEST_WAIT_MS', '30000', true);
    const process = launcher.spawnv([BINARY, 'hook', '--wait']);
    const payload = {session_id: A, cwd: '/home/demo/Dev/shop', hook_event_name: 'PermissionRequest', tool_name: toolName, tool_input: toolInput};
    return new Promise(resolve => {
        process.communicate_utf8_async(JSON.stringify(payload), null, (source, result) => {
            try {
                const [, stdout] = source.communicate_utf8_finish(result);
                resolve(stdout ?? '');
            } catch (error) {
                resolve(`error: ${error.message}`);
            }
        });
    });
}

async function answered(output, limit = 4000) {
    const text = await Promise.race([output, sleep(limit).then(() => null)]);
    if (text === null)
        return null;
    try {
        return JSON.parse(text.trim()).hookSpecificOutput?.decision ?? null;
    } catch {
        return {unreadable: text};
    }
}

async function nextBubble() {
    await waitFor(() => panelWindow() === null, 8000, 'previous bubble gone').catch(() => {});
    await sleep(1500);
}

export async function run() {
    await settle();
    const config = `${GLib.get_user_config_dir()}/pacha`;
    GLib.mkdir_with_parents(config, 0o700);
    GLib.file_set_contents(`${config}/settings.json`, JSON.stringify({life: 'frozen', settleMs: 200, gapMs: 400}));
    GLib.file_set_contents(`${config}/prefs.json`, JSON.stringify({closeMs: 10000, language: 'fr'}));
    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.setenv('PACHA_TRACE', '1', true);
    launcher.set_stderr_file_path(`${OUT}/${LOG}`);
    const cat = launcher.spawnv([BINARY]);
    try {
        await waitFor(() => catWindow() !== null, 15000, 'cat window');
        await sleep(2000);

        let output = ask('Bash', {command: 'npm run build', description: 'Build the project'});
        await waitFor(() => panelWindow() !== null && controls()['Valider'] !== undefined, 8000, 'decision bubble');
        await clickControl('Valider', true);
        const early = await answered(output, 400);
        check('a click in the first half second is ignored', early === null, JSON.stringify(early));

        await sleep(700);
        await capture('decision-bash');
        await clickControl('Valider');
        const allowed = await answered(output);
        check('Valider answers allow', allowed?.behavior === 'allow', JSON.stringify(allowed));
        await sleep(300);
        await capture('decision-result');

        await nextBubble();
        const held = ask('Bash', {command: 'make deploy'});
        await waitFor(() => panelWindow() !== null && controls()['Valider'] !== undefined, 8000, 'decision bubble again');
        await hold('Valider', 700);
        const late = await answered(held, 400);
        check('a press begun too early is ignored even when released late', late === null, JSON.stringify(late));
        await sleep(300);
        await clickControl('Refuser');
        await answered(held);

        await nextBubble();
        output = ask('Bash', {command: 'rm -rf build'});
        await waitFor(() => panelWindow() !== null, 8000, 'second bubble');
        await sleep(900);
        await clickControl('Refuser');
        const denied = await answered(output);
        check('Refuser answers deny and stops Claude', denied?.behavior === 'deny' && denied?.interrupt === true &&
            denied?.message === 'Denied from the Pacha bubble.', JSON.stringify(denied));

        await nextBubble();
        output = ask('AskUserQuestion', {questions: [{question: 'Je crée salut.txt ?', header: 'Fichier',
            options: [{label: 'Oui', description: 'Créer le fichier'}, {label: 'Non', description: 'Ne rien créer'}], multiSelect: false}]});
        await waitFor(() => panelWindow() !== null && controls()['Oui'] !== undefined, 8000, 'question bubble');
        await sleep(900);
        await capture('decision-question');
        await clickControl('Oui');
        const answer = await answered(output);
        check('a menu answer reaches Claude', answer?.behavior === 'allow' &&
            answer?.updatedInput?.answers?.['Je crée salut.txt ?'] === 'Oui', JSON.stringify(answer));

        await nextBubble();
        const long = Array.from({length: 130}, (_, index) => `echo "step ${index + 1} of a long deployment script"`).join('\n');
        output = ask('Bash', {command: long});
        await waitFor(() => panelWindow() !== null && controls()['Tout voir'] !== undefined, 8000, 'long command');
        await sleep(900);
        await capture('decision-long');
        const closedHeight = rectOf(panelWindow()).height;
        const closedStart = cardScroll();
        const closedScroll = closedStart ? await wheelOnCard(3) : null;
        check('the wheel scrolls the closed card', closedStart?.offset === 0 && closedScroll?.offset > 0 && closedScroll.offset < closedScroll.room,
            JSON.stringify({closedStart, closedScroll}));
        await capture('decision-long-scrolled');
        await clickControl('Tout voir');
        await sleep(600);
        await capture('decision-long-open');
        const openHeight = rectOf(panelWindow()).height;
        note('long card heights', {closedHeight, openHeight});
        check('the long card opens and stays bounded', openHeight > closedHeight && openHeight < 460, JSON.stringify({closedHeight, openHeight}));
        let openScroll = cardScroll();
        for (let round = 0; round < 12 && openScroll && openScroll.offset < openScroll.room; round++)
            openScroll = await wheelOnCard(30);
        check('the open card scrolls down to the end of the command', openScroll !== null && openScroll.room > 0 && openScroll.offset === openScroll.room,
            JSON.stringify(openScroll));
        await capture('decision-long-end');
        await clickControl('Refuser');
        await answered(output);

        await nextBubble();
        await command(['discreet', 'on']);
        await sleep(500);
        output = ask('Bash', {command: 'docker compose down --volumes'});
        await waitFor(() => panelWindow() !== null && controls()['Afficher'] !== undefined, 8000, 'masked bubble');
        await sleep(900);
        await capture('decision-masked');
        await clickControl('Valider');
        const blind = await answered(output, 600);
        check('Valider does nothing while the command is masked', blind === null, JSON.stringify(blind));
        await clickControl('Afficher');
        await sleep(900);
        await capture('decision-revealed');
        await clickControl('Valider');
        const revealed = await answered(output);
        check('once shown, Valider answers allow', revealed?.behavior === 'allow', JSON.stringify(revealed));
        await command(['discreet', 'off']);

        await nextBubble();
        const place = rectOf(catWindow());
        await click(place.x + place.width * 0.42, place.y + place.height * 0.55);
        await clickControl('Réglages');
        await waitFor(() => controls()['Mode discret'] !== undefined && controls()['Retour'] !== undefined, 6000, 'settings page');
        await sleep(800);
        await capture('settings-r1');
        await clickControl('Mode discret');
        const prefsFile = `${config}/prefs.json`;
        await waitFor(() => readText(prefsFile).includes('"discreet":true'), 4000, 'discreet saved').catch(() => {});
        check('the settings switch turns discreet mode on', readText(prefsFile).includes('"discreet":true'), readText(prefsFile));
        await sleep(600);
        await capture('settings-r1-discreet');
        await clickControl('Plus long');
        await waitFor(() => readText(prefsFile).includes('"closeMs":20000'), 4000, 'longer close').catch(() => {});
        check('the close stepper goes to the next value', readText(prefsFile).includes('"closeMs":20000'), readText(prefsFile));
    } finally {
        cat.send_signal(15);
        await sleep(500);
        finish();
    }
}
