// Le chat attrapé puis lâché sur deux écrans, filmé image par image : aucune image ne doit
// montrer un second chat, ailleurs (Jonas, 01/12/2026 : « je le vois en doublon une fraction
// de seconde sur un autre écran »). Les images vont dans le dossier de sortie ; tools/doublon.py
// y cherche les chats en trop.
//   CHAT_MEME_TEST_KEEP=1 tests/shell/run.sh tests/shell/natif-prise.js --no-extension --x11=pacha --screens=1280x720,1024x768
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {OUT, ROOT, check, finish, note, settle, sleep, waitFor} from './lib.js';

export const METRICS = {};

const BINARY = GLib.getenv('CHAT_MEME_BINARY') ?? `${ROOT}/natif/target/debug/pacha`;
const ours = () => global.get_window_actors().filter(actor => /pacha/i.test(actor.meta_window.get_wm_class() ?? ''));
const rectOf = actor => {
    const rect = actor.meta_window.get_frame_rect();
    return {x: rect.x, y: rect.y, width: rect.width, height: rect.height};
};
const catWindow = () => ours().sort((a, b) => rectOf(b).y + rectOf(b).height - rectOf(a).y - rectOf(a).height)[0] ?? null;
const config = () => `${GLib.get_user_config_dir()}/pacha`;
const now = () => GLib.get_monotonic_time() / 1000;

let pointer = null;
function device() {
    pointer ??= Clutter.get_default_backend().get_default_seat().create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);
    return pointer;
}

async function moveTo(x, y, pause = 30) {
    device().notify_absolute_motion(GLib.get_monotonic_time(), x, y);
    await sleep(pause);
}

function button(state) {
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, state);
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

/** Filme l'écran pendant `ms` millisecondes ; rend la liste des images avec leur instant. */
async function film(prefix, ms, during = async () => {}) {
    const frames = [];
    const end = now() + ms;
    const action = during();
    let index = 0;
    while (now() < end) {
        const name = `${prefix}-${String(index++).padStart(3, '0')}`;
        const at = now();
        await shoot(name);
        const cat = catWindow();
        frames.push({name, at: Math.round(at), window: cat ? rectOf(cat) : null});
    }
    await action;
    return frames;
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
    }, 15000, 'fenêtre du chat posée').catch(() => {});
    return last;
}

export async function run() {
    await settle();
    const monitors = Main.layoutManager.monitors.map(monitor => ({x: monitor.x, y: monitor.y, width: monitor.width, height: monitor.height}));
    note('écrans du banc', monitors);
    GLib.mkdir_with_parents(config(), 0o700);
    GLib.file_set_contents(`${config()}/settings.json`, JSON.stringify({life: 'fige'}));
    // Le fond, sans le chat : ce qui en diffère, sur une image, c'est lui.
    await moveTo(5, 5, 200);
    await shoot('fond');

    // Les places et tailles de la fenêtre, à chaque changement, avec l'instant.
    const moves = [];
    GLib.unlink(`${GLib.get_home_dir()}/.local/state/pacha/starting`);
    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.setenv('PACHA_TRACE', '1', true);
    launcher.set_stderr_file_path(`${OUT}/chat-prise.log`);
    const cat = launcher.spawnv([BINARY]);
    const start = await placed();
    note('place de départ', start);
    const actor = catWindow();
    const watch = () => moves.push({at: Math.round(now()), ...rectOf(actor)});
    const signals = [actor.meta_window.connect('position-changed', watch), actor.meta_window.connect('size-changed', watch)];
    await sleep(1500);

    const films = [];
    let place = start;
    for (let round = 0; round < 4; round++) {
        // Le chat a pu changer de place au tour précédent : on le prend où il est.
        const middle = {x: Math.round(place.x + place.width * 0.42), y: Math.round(place.y + place.height * 0.55)};
        await moveTo(middle.x, middle.y, 300);
        // La prise : appui maintenu, filmé du premier instant jusqu'au chat porté et promené.
        films.push({round, phase: 'prise', pressed: Math.round(now()), frames: await film(`prise-${round}`, 1400, async () => {
            button(Clutter.ButtonState.PRESSED);
            await sleep(700);
            const way = round % 2 === 0 ? -1 : 1;
            for (let step = 1; step <= 10; step++)
                await moveTo(middle.x + way * step * 12, middle.y - step * 8, 30);
        })});
        // Le lâcher : la chute, puis la fenêtre qui reprend sa taille.
        films.push({round, phase: 'pose', released: Math.round(now()), frames: await film(`pose-${round}`, 1800, async () => {
            button(Clutter.ButtonState.RELEASED);
        })});
        place = await placed();
        await sleep(800);
    }
    // Le laser : la fenêtre devient la bande de jeu (clic du milieu), puis reprend sa taille
    // (un clic). Ni doublon, ni partie figée.
    for (let round = 0; round < 2; round++) {
        const middle = {x: Math.round(place.x + place.width * 0.42), y: Math.round(place.y + place.height * 0.55)};
        await moveTo(middle.x, middle.y, 300);
        films.push({round, phase: 'laser', pressed: Math.round(now()), frames: await film(`laser-${round}`, 1500, async () => {
            device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_MIDDLE, Clutter.ButtonState.PRESSED);
            await sleep(60);
            device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_MIDDLE, Clutter.ButtonState.RELEASED);
            await sleep(400);
            for (let step = 1; step <= 12; step++)
                await moveTo(middle.x - 400 + step * 25, middle.y - 250, 50);
        })});
        films.push({round, phase: 'fin', released: Math.round(now()), frames: await film(`fin-${round}`, 1500, async () => {
            button(Clutter.ButtonState.PRESSED);
            await sleep(60);
            button(Clutter.ButtonState.RELEASED);
        })});
        place = await placed();
        await sleep(800);
    }
    const trace = (() => {
        try {
            return new TextDecoder().decode(GLib.file_get_contents(`${OUT}/chat-prise.log`)[1]);
        } catch {
            return '';
        }
    })();
    const count = pattern => (trace.match(new RegExp(pattern, 'g')) ?? []).length;
    check('les quatre prises sont lâchées', count('transport : lâché') === 4, `${count('transport : lâché')} lâchers`);
    check('les deux parties de laser commencent et finissent', count('jeu : la partie commence') === 2 && count('jeu : fini') === 2,
        `${count('jeu : la partie commence')} débuts, ${count('jeu : fini')} fins`);
    check('aucune partie n\'est arrêtée faute de bande de jeu', count('n\'est pas la bande de jeu') === 0);

    for (const id of signals)
        actor.meta_window.disconnect(id);
    note('films', films);
    note('fenêtre', moves);
    GLib.file_set_contents(`${OUT}/films.json`, JSON.stringify({monitors, start, films, moves}, null, 1));
    check('des images ont été prises', films.every(item => item.frames.length >= 5), films.map(item => item.frames.length).join(', '));
    cat.send_signal(15);
    await waitFor(() => ours().length === 0, 5000, 'chat arrêté').catch(() => {});
    finish();
}
