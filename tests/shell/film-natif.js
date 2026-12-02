// Démonstration filmée du programme natif : une petite histoire jouée dans le Shell de
// test, enregistrée image par image. tools/film.py en fait une image animée.
//   CHAT_MEME_BINARY=natif/target/release/pacha CHAT_MEME_TEST_KEEP=1 \
//       tests/shell/run.sh tests/shell/film-natif.js --no-extension --x11=pacha
//   python3 tools/film.py DOSSIER/out sortie.gif
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {OUT, ROOT, capture, finish, note, settle, sleep, waitFor} from './lib.js';

export const METRICS = {};

const BINARY = GLib.getenv('CHAT_MEME_BINARY') ?? `${ROOT}/natif/target/debug/pacha`;
const A = 'aaaaaaaa-0000-4000-8000-000000000001';

function fire(payload) {
    const process = Gio.Subprocess.new([BINARY, 'hook'], Gio.SubprocessFlags.STDIN_PIPE);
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

async function click(x, y) {
    await moveTo(x - 4, y - 3, 180);
    await moveTo(x, y, 180);
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.PRESSED);
    await sleep(70);
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.RELEASED);
    await sleep(250);
}

/** Glisse la souris jusqu'en (x, y), comme une main : par petits pas. */
async function glide(fromX, x, y, pace = 34) {
    const steps = Math.max(2, Math.round(Math.abs(x - fromX) / 22));
    for (let step = 1; step <= steps; step++)
        await moveTo(fromX + (x - fromX) * step / steps, y, pace);
}

/** Lance une commande du programme et attend qu'elle ait fini. */
function command(...args) {
    const process = Gio.Subprocess.new([BINARY, ...args], Gio.SubprocessFlags.STDOUT_SILENCE | Gio.SubprocessFlags.STDERR_SILENCE);
    return new Promise(resolve => process.wait_async(null, (source, result) => {
        source.wait_finish(result);
        resolve();
    }));
}

async function clickButton(offset) {
    const panel = rectOf(panelWindow());
    await click(panel.x + offset, panel.y + panel.height - 40);
}

// ── prise de vues : une image après l'autre, avec l'heure de chacune ──────────
/** La croix « Fermer », en haut à droite du panneau. */
async function closeCross() {
    const panel = panelWindow();
    if (!panel)
        return;
    const rect = rectOf(panel);
    await click(rect.x + rect.width - 22, rect.y + 21);
}

const frames = [];
let filming = false;

async function film() {
    filming = true;
    const start = GLib.get_monotonic_time();
    for (let index = 0; filming && index < 1500; index++) {
        const name = `image-${String(index).padStart(4, '0')}`;
        const at = Math.round((GLib.get_monotonic_time() - start) / 1000);
        await capture(name);
        frames.push({name, at});
        await sleep(22);
    }
}

export async function run() {
    await settle();
    // Des délais courts pour le film : il se recouche vite quand tout est calme.
    const config = `${GLib.get_user_config_dir()}/pacha`;
    GLib.mkdir_with_parents(config, 0o700);
    GLib.file_set_contents(`${config}/settings.json`, JSON.stringify({settleMs: 200, gapMs: 400, dozeMs: 3500}));
    // Les bulles restent le temps qu'on les ferme (une minute au plus).
    GLib.file_set_contents(`${config}/prefs.json`, JSON.stringify({closeMs: 60000}));
    const work = Main.layoutManager.getWorkAreaForMonitor(Main.layoutManager.primaryIndex);

    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.set_stderr_file_path(`${OUT}/chat.log`);
    const cat = launcher.spawnv([BINARY]);
    await waitFor(() => catWindow() !== null, 15000, 'fenêtre du chat');
    const place = rectOf(catWindow());
    const filmed = film();

    // Il se présente.
    await waitFor(() => panelWindow() !== null, 8000, 'bulle de bienvenue');
    await sleep(2600);
    await closeCross();
    await sleep(1200);

    // Une session se met au travail : il veille, assis.
    await fire({session_id: A, cwd: '/home/demo/Dev/boutique', hook_event_name: 'UserPromptSubmit', prompt: 'x', session_title: 'Migration des factures'});
    await sleep(3200);

    // Elle demande une permission : il lève la patte.
    await fire({session_id: A, cwd: '/home/demo/Dev/boutique', hook_event_name: 'PermissionRequest', tool_name: 'Bash', tool_input: {command: 'npm run build'}});
    await waitFor(() => panelWindow() !== null, 8000, 'bulle de permission');
    await sleep(3400);
    await clickButton(32);
    await sleep(1800);

    // Elle finit son tour : il saute de joie.
    await fire({session_id: A, cwd: '/home/demo/Dev/boutique', hook_event_name: 'Stop', last_assistant_message: 'Les factures sont migrées.\n\nLes 212 essais passent.'});
    await waitFor(() => panelWindow() !== null, 8000, 'bulle de fin de tour');
    await sleep(3600);
    await clickButton(32);
    await sleep(1500);

    // Une caresse.
    const [cx, cy] = [place.x + place.width * 0.42, place.y + place.height * 0.5];
    for (let step = 0; step < 16; step++)
        await moveTo(cx + (step % 2 ? 22 : -22), cy, 70);
    await sleep(2600);
    await moveTo(900, 330, 100);
    await sleep(600);

    // Le laser, sur tout l'écran : il court après le point rouge et bondit dessus ; un point
    // trop haut au milieu, il le regarde et tente sa chance ; à mi-hauteur, un grand saut ;
    // très haut près du bord droit, il grimpe. Puis on range le jeu.
    await moveTo(640, Math.max(1, work.y - 5), 100);
    await command('jouer');
    await waitFor(() => rectOf(catWindow()).height > 400, 5000, 'fenêtre de jeu');
    await sleep(500);
    const ground = work.y + work.height - 30;
    await glide(1000, 640, ground);
    await sleep(3300);
    await glide(640, 1020, ground);
    await sleep(3000);
    await glide(1020, 620, ground - 280, 30);
    await sleep(5500);
    await glide(620, 760, ground - 150, 30);
    await sleep(3200);
    await glide(760, work.x + work.width - 20, work.y + 120, 30);
    await sleep(6000);
    await click(work.x + work.width - 20, work.y + 120);
    await sleep(1500);
    await moveTo(900, 330, 100);
    await sleep(700);

    // Il retourne dans son coin ; plus rien ne tourne : il se recouche et s'endort.
    await command('coin');
    await sleep(9500);

    filming = false;
    await filmed;
    GLib.file_set_contents(`${OUT}/frames.json`, JSON.stringify(frames));
    note('images', frames.length);
    note('durée (ms)', frames.length > 0 ? frames[frames.length - 1].at : 0);
    cat.send_signal(15);
    await sleep(400);
    finish();
}
