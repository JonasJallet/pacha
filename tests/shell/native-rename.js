import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import {OUT, ROOT, check, finish, note, settle, sleep, waitFor} from './lib.js';

export const METRICS = {};

const BINARY = GLib.getenv('PACHA_BINARY') ?? `${ROOT}/native/target/debug/pacha`;
const A = 'aaaaaaaa-0000-4000-8000-000000000001';
const NAMES = `${GLib.get_user_state_dir()}/pacha/names.json`;
const ours = () => global.get_window_actors().filter(actor => /pacha/i.test(actor.meta_window.get_wm_class() ?? ''));
const rectOf = actor => {
    const rect = actor.meta_window.get_frame_rect();
    return {x: rect.x, y: rect.y, width: rect.width, height: rect.height};
};
const catWindow = () => ours().sort((a, b) => rectOf(b).y + rectOf(b).height - rectOf(a).y - rectOf(a).height)[0] ?? null;
const panelActor = () => {
    const cat = catWindow();
    return ours().find(actor => actor !== cat) ?? null;
};
const panel = () => {
    const actor = panelActor();
    return actor ? rectOf(actor) : null;
};

let logName = 'cat';
const log = () => {
    try {
        return new TextDecoder().decode(GLib.file_get_contents(`${OUT}/${logName}.log`)[1]);
    } catch {
        return '';
    }
};

const seat = () => Clutter.get_default_backend().get_default_seat();
let pointer = null;
let keyboard = null;

async function moveTo(x, y, pause = 150) {
    pointer ??= seat().create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);
    pointer.notify_absolute_motion(GLib.get_monotonic_time(), x, y);
    await sleep(pause);
}

async function click(x, y) {
    await moveTo(x - 3, y - 2);
    await moveTo(x, y);
    pointer.notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.PRESSED);
    await sleep(70);
    pointer.notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.RELEASED);
}

async function press(keyval) {
    keyboard ??= seat().create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE);
    keyboard.notify_keyval(GLib.get_monotonic_time(), keyval, Clutter.KeyState.PRESSED);
    await sleep(40);
    keyboard.notify_keyval(GLib.get_monotonic_time(), keyval, Clutter.KeyState.RELEASED);
    await sleep(60);
}

async function type(text) {
    for (const letter of text)
        await press(Clutter.unicode_to_keysym(letter.codePointAt(0)));
}

function controls(since = 0) {
    return [...log().slice(since).matchAll(/control "([^"]+)" (-?\d+) (-?\d+) (\d+) (\d+)/g)].map(found => found.slice(1));
}

function control(label) {
    const found = controls().filter(([known]) => known === label).pop();
    const place = panel();
    if (!found || !place)
        return null;
    const [x, y, width, height] = found.slice(1).map(Number);
    return {x: Math.round(place.x + x + width / 2), y: Math.round(place.y + y + height / 2)};
}

function shoot(name) {
    const image = panelActor()?.get_image(null);
    if (image)
        image.writeToPNG(`${OUT}/${name}.png`);
}

function saved() {
    try {
        return JSON.parse(new TextDecoder().decode(GLib.file_get_contents(NAMES)[1]));
    } catch {
        return null;
    }
}

function launch(name) {
    logName = name;
    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.setenv('PACHA_TRACE', '1', true);
    launcher.set_stderr_file_path(`${OUT}/${name}.log`);
    return launcher.spawnv([BINARY]);
}

async function openBoard() {
    for (let attempt = 0; attempt < 3 && panel() === null; attempt++) {
        const place = rectOf(catWindow());
        await click(Math.round(place.x + place.width * 0.45), Math.round(place.y + place.height * 0.7));
        await waitFor(() => panel() !== null, 3000, 'board').catch(() => {});
    }
    await sleep(700);
}

async function closeBoard() {
    for (let attempt = 0; attempt < 3 && panel() !== null; attempt++) {
        const cross = control('Fermer');
        if (cross)
            await click(cross.x, cross.y);
        await waitFor(() => panel() === null, 2000, 'board closed').catch(() => {});
    }
}

async function startRenaming(name) {
    const row = control(`row ${name}`);
    if (!row)
        return false;
    await moveTo(row.x, row.y, 400);
    step(`over the row of ${name}`);
    await waitFor(() => control(`Renommer ${name}`) !== null, 3000, 'pencil').catch(() => {});
    const pencil = control(`Renommer ${name}`);
    if (!pencil)
        return false;
    await click(pencil.x, pencil.y);
    step(`clicked the pencil of ${name} at ${pencil.x},${pencil.y}`);
    return waitFor(() => control('Surnom') !== null, 3000, 'field').then(() => true).catch(() => false);
}

let started = 0;
const steps = [];
function step(label) {
    const [x, y] = global.get_pointer();
    let actor = global.stage.get_actor_at_pos(Clutter.PickMode.REACTIVE, x, y);
    const owners = [];
    for (; actor && owners.length < 4; actor = actor.get_parent())
        owners.push(actor.meta_window ? `${actor.meta_window.get_wm_class()}:${actor.meta_window.get_description()}` : actor.constructor.name);
    steps.push(`${((GLib.get_monotonic_time() - started) / 1e6).toFixed(2)} s ${label} at ${x},${y} over ${owners.join('<')} panel ${JSON.stringify(panel())}`);
}

const focusOnBoard = () => {
    const focused = global.display.get_focus_window();
    return focused !== null && focused === panelActor()?.meta_window;
};

export async function run() {
    await settle();
    const config = `${GLib.get_user_config_dir()}/pacha`;
    const runtime = `${GLib.get_user_runtime_dir()}/pacha`;
    GLib.mkdir_with_parents(config, 0o700);
    GLib.mkdir_with_parents(`${runtime}/events`, 0o700);
    GLib.file_set_contents(`${config}/settings.json`, JSON.stringify({life: 'frozen'}));
    GLib.file_set_contents(`${config}/prefs.json`, JSON.stringify({hookupAsked: true}));
    const event = (n, name, fields = {}) => GLib.file_set_contents(`${runtime}/events/${n}.json`,
        JSON.stringify({session_id: A, cwd: '/home/demo/Dev/shop', hook_event_name: name, ...fields}));
    event(1, 'SessionStart', {source: 'startup'});
    event(2, 'UserPromptSubmit', {prompt: 'x'});
    event(3, 'Stop', {last_assistant_message: 'Fini.'});

    keyboard = seat().create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE);
    await press(Clutter.KEY_Shift_L);

    started = GLib.get_monotonic_time();
    let cat = launch('cat');
    let control11 = null;
    try {
        await waitFor(() => catWindow() !== null, 15000, 'cat window');
        await sleep(2500);
        step('before closing');
        await closeBoard();
        step('closed');
        await openBoard();
        step('opened');
        check('the board lists the session as "shop"', control('row shop') !== null, controls().map(([label]) => label).join(', '));
        check('no pencil before the row is hovered', !controls().some(([label]) => label.startsWith('Renommer')));

        const row = control('row shop');
        await moveTo(row.x, row.y, 500);
        step('hovering the row');
        check('hovering the row shows the pencil', await waitFor(() => control('Renommer shop'), 3000, 'pencil').then(() => true).catch(() => false));
        shoot('1-survol');

        check('the pencil opens the field', await startRenaming('shop'));
        check('the board asks for the keyboard', log().includes('panel: asks for the keyboard'));
        check('the board gets the keyboard', await waitFor(focusOnBoard, 3000, 'focus').then(() => true).catch(() => false),
            `focus on ${global.display.get_focus_window()?.get_title() ?? 'nothing'}`);
        await sleep(300);
        shoot('2-ouvert');
        await type('Boutique');
        await sleep(300);
        shoot('3-saisie');
        await press(Clutter.KEY_Return);
        const renamed = await waitFor(() => control('row Boutique'), 3000, 'renamed').then(() => true).catch(() => false);
        check('Enter renames the session in the board', renamed, controls().slice(-6).map(([label]) => label).join(', '));
        await moveTo(row.x, row.y, 300);
        shoot('4-renommee');
        check('the nickname is kept in names.json', await waitFor(() => saved()?.names?.[A]?.name === 'Boutique', 3000, 'names.json').then(() => true).catch(() => false),
            JSON.stringify(saved()));

        await closeBoard();
        const mark = log().length;
        await openBoard();
        const back = control('row Boutique');
        if (back)
            await moveTo(back.x, back.y, 500);
        await waitFor(() => controls(mark).some(([label]) => label === 'Renommer Boutique'), 3000, 'pencil after reopening').catch(() => {});
        const again = controls(mark).map(([label]) => label);
        check('reopened, the board shows the nickname and no open field', again.includes('Renommer Boutique') && !again.includes('Surnom'), again.join(', '));
        await closeBoard();

        cat.force_exit();
        await sleep(1500);
        cat = launch('cat-2');
        await waitFor(() => catWindow() !== null, 15000, 'cat window again');
        await sleep(2500);
        await closeBoard();
        await openBoard();
        check('after a restart, the board still shows the nickname', control('row Boutique') !== null, controls().map(([label]) => label).join(', '));

        const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
        launcher.setenv('GDK_BACKEND', 'x11', true);
        launcher.set_stderr_file_path(`${OUT}/control.log`);
        control11 = launcher.spawnv(['gjs', '-c', `
            imports.gi.versions.Gtk = '3.0';
            const {Gtk, Gdk} = imports.gi;
            Gtk.init(null);
            const w = new Gtk.Window({title: 'Elsewhere', default_width: 260, default_height: 160});
            w.move(40, 40);
            w.add(new Gtk.Label({label: 'elsewhere'}));
            w.show_all();
            Gtk.main();`]);
        const elsewhere = () => global.display.list_all_windows().find(window => window.get_title() === 'Elsewhere') ?? null;
        await waitFor(() => elsewhere() !== null, 8000, 'other window').catch(() => {});
        const other = elsewhere();
        note('other window', other ? `${other.get_wm_class()} ${JSON.stringify(other.get_frame_rect())}` : 'none');
        await sleep(500);
        await openBoard();
        const reopened = await startRenaming('Boutique');
        check('the pencil opens the field again', reopened);
        await waitFor(focusOnBoard, 3000, 'focus').catch(() => {});
        await sleep(300);
        await type('Atelier');
        await sleep(300);
        if (other) {
            const rect = other.get_frame_rect();
            await click(rect.x + Math.round(rect.width / 2), rect.y + Math.round(rect.height / 2));
        }
        check('another window really took the keyboard', other !== null && global.display.get_focus_window() === other,
            `focus on ${global.display.get_focus_window()?.get_title() ?? 'nothing'}`);
        check('leaving for another window keeps what was typed', await waitFor(() => saved()?.names?.[A]?.name === 'Atelier', 3000, 'Atelier').then(() => true).catch(() => false),
            JSON.stringify(saved()));

        const errors = ['cat', 'cat-2'].flatMap(name => {
            logName = name;
            return log().split('\n').filter(line => /error|panicked/i.test(line));
        });
        check('no error in the cat logs', errors.length === 0, errors.slice(0, 3).join(' | '));
    } catch (error) {
        check(`the scenario finishes (${error.message})`, false);
    }
    note('steps', steps);
    control11?.force_exit();
    cat.force_exit();
    finish();
}
