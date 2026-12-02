// Démonstration filmée : joue une petite histoire dans le Shell de test et
// enregistre l'écran image par image. tools/film.py en fait une image animée.
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {OUT, ROOT, capture, finish, note, settle, sleep, waitFor} from './lib.js';

export const METRICS = {};

const UUID = 'chat-meme@jonas.local';
const A = 'aaaaaaaa-0000-4000-8000-000000000001';
const B = 'bbbbbbbb-0000-4000-8000-000000000002';
const controller = () => Main.extensionManager.lookup(UUID)?.stateObj?._controller ?? null;

function fire(payload) {
    const process = Gio.Subprocess.new([`${ROOT}/hooks/event.sh`], Gio.SubprocessFlags.STDIN_PIPE);
    return new Promise((resolve, reject) => {
        process.communicate_utf8_async(JSON.stringify(payload), null, (source, result) => {
            try {
                source.communicate_utf8_finish(result);
                resolve();
            } catch (error) {
                reject(error);
            }
        });
    });
}

let pointer = null;
function device() {
    pointer ??= Clutter.get_default_backend().get_default_seat()
        .create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);
    return pointer;
}

async function moveTo(x, y, pause = 45) {
    device().notify_absolute_motion(GLib.get_monotonic_time(), x, y);
    await sleep(pause);
}

async function press() {
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.PRESSED);
    await sleep(60);
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.RELEASED);
    await sleep(120);
}

async function clickOn(actor) {
    const [x, y] = actor.get_transformed_position();
    const [width, height] = actor.get_transformed_size();
    await moveTo(x + width / 2, y + height / 2, 150);
    await press();
}

function closeBubble(view) {
    controller().engine.action({type: 'bubbleClosed'}, Date.now());
    view.hideBubble(view._bubble?.id);
    controller()._pump();
}

// ── prise de vues : une image après l'autre, avec l'heure de chacune ──────────
const frames = [];
let filming = false;

async function film() {
    filming = true;
    const start = GLib.get_monotonic_time();
    for (let index = 0; filming && index < 600; index++) {
        const name = `image-${String(index).padStart(4, '0')}`;
        const at = Math.round((GLib.get_monotonic_time() - start) / 1000);
        await capture(name);
        frames.push({name, at});
        await sleep(25);
    }
}

export async function run() {
    await settle();
    await waitFor(() => controller()?.view, 8000, 'chat prêt');
    const view = controller().view;
    const monitor = Main.layoutManager.primaryMonitor;
    // Les bulles restent jusqu'à ce que l'histoire les ferme.
    GLib.file_set_contents(`${GLib.get_user_config_dir()}/chat-meme/settings.json`,
        JSON.stringify({settleMs: 150, gapMs: 300, bubbleMs: 60000, bubbleMaxMs: 60000}));
    await waitFor(() => view._bubble?.actor.visible, 5000, 'bulle de bienvenue');
    await sleep(700);
    closeBubble(view);
    await sleep(1500);

    const filmed = film();
    await sleep(1000);                                   // au repos : deux oreilles

    // Une session demande une permission.
    await fire({session_id: A, cwd: '/home/demo/Dev/boutique', hook_event_name: 'UserPromptSubmit', prompt: 'x', session_title: 'Migration des factures'});
    await fire({session_id: A, cwd: '/home/demo/Dev/boutique', hook_event_name: 'PermissionRequest', tool_name: 'Bash', tool_input: {command: 'npm run build'}});
    await waitFor(() => view._bubble.actor.visible && view._bubble.actor.opacity === 255, 5000, 'bulle de permission');
    await sleep(2600);
    await clickOn(view._bubble._actions.get_first_child());   // « Vu »
    await sleep(1600);                                   // il replonge

    // Une autre session finit son tour.
    await fire({session_id: B, cwd: '/home/demo/Dev/jeu', hook_event_name: 'Stop', last_assistant_message: 'J\'ai corrigé le shader.\n\nTout compile.'});
    await waitFor(() => view._bubble.actor.visible && view._bubble.actor.opacity === 255, 5000, 'bulle de fin de tour');
    await sleep(2600);
    closeBubble(view);
    await sleep(1500);                                   // au guet, pastille bleue

    // Une caresse.
    view.pet();
    await sleep(2800);
    closeBubble(view);
    controller().engine.action({type: 'seenAll'}, Date.now());
    controller()._pump();
    await sleep(1400);                                   // tout est vu : il se cache

    // Le jeu du laser.
    view.startPlay();
    await sleep(600);
    const y = monitor.height - 70;
    for (let x = monitor.width - 150; x > 620; x -= 26)
        await moveTo(x, y);
    await sleep(700);
    let cat = view._box.x + view._box.translation_x + view._size / 2;
    for (let step = 0; step < 10; step++)
        await moveTo(cat + (step % 2 ? 14 : -14), monitor.height - 45, 60);
    await sleep(700);
    for (let x = 640; x < monitor.width - 260; x += 26)
        await moveTo(x, y);
    await sleep(700);
    cat = view._box.x + view._box.translation_x + view._size / 2;
    for (let step = 0; step < 10; step++)
        await moveTo(cat + (step % 2 ? 14 : -14), monitor.height - 45, 60);
    await sleep(800);
    await press();                                       // un clic arrête le jeu
    await sleep(2800);                                   // il annonce son score

    filming = false;
    await filmed;
    GLib.file_set_contents(`${OUT}/frames.json`, JSON.stringify(frames));
    note('images', frames.length);
    note('durée', frames.length > 0 ? frames[frames.length - 1].at : 0);
    note('erreurs', controller()._errors);
    finish();
}
