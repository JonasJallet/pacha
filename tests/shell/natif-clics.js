import Clutter from 'gi://Clutter';
import GdkPixbuf from 'gi://GdkPixbuf';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import {OUT, ROOT, check, finish, note, settle, sleep, waitFor} from './lib.js';

export const METRICS = {};

const BINARY = GLib.getenv('CHAT_MEME_BINARY') ?? `${ROOT}/natif/target/debug/pacha`;
const PROMPT = 600;
const now = () => Math.round(GLib.get_monotonic_time() / 1000);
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
const log = () => new TextDecoder().decode(GLib.file_get_contents(`${OUT}/chat.log`)[1]);

let pointer = null;
function device() {
    pointer ??= Clutter.get_default_backend().get_default_seat().create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);
    return pointer;
}

async function moveTo(x, y, pause = 150) {
    device().notify_absolute_motion(GLib.get_monotonic_time(), x, y);
    await sleep(pause);
}

async function click(button, x, y) {
    await moveTo(x - 3, y - 2);
    await moveTo(x, y);
    device().notify_button(GLib.get_monotonic_time(), button, Clutter.ButtonState.PRESSED);
    await sleep(70);
    device().notify_button(GLib.get_monotonic_time(), button, Clutter.ButtonState.RELEASED);
}

function control(label) {
    const found = [...log().matchAll(new RegExp(`commande « ${label} » (-?\\d+) (-?\\d+) (\\d+) (\\d+)`, 'g'))].pop();
    const place = panel();
    if (!found || !place)
        return null;
    const [x, y, width, height] = found.slice(1).map(Number);
    return {x: Math.round(place.x + x + width / 2), y: Math.round(place.y + y + height / 2)};
}

const framed = new Set();
const shots = [];
let filming = null;
global.display.connect('window-created', (display, window) => {
    GLib.idle_add(GLib.PRIORITY_DEFAULT, () => {
        const actor = window.get_compositor_private();
        if (actor && /pacha/i.test(window.get_wm_class() ?? ''))
            actor.connect('first-frame', () => framed.add(actor));
        return GLib.SOURCE_REMOVE;
    });
});
global.stage.connect('after-paint', () => {
    const actor = panelActor();
    if (filming === null || !actor || !framed.has(actor) || shots.length >= 400)
        return;
    const image = actor.get_image(null);
    if (!image)
        return;
    const name = `${filming}-${String(shots.length).padStart(3, '0')}`;
    image.writeToPNG(`${OUT}/${name}.png`);
    shots.push({name, film: filming, at: now(), window: rectOf(actor)});
});

function visible(name) {
    const image = GdkPixbuf.Pixbuf.new_from_file(`${OUT}/${name}.png`);
    if (!image.get_has_alpha())
        return image.get_width() * image.get_height();
    const pixels = image.get_pixels();
    const stride = image.get_rowstride();
    let count = 0;
    for (let y = 0; y < image.get_height(); y++) {
        for (let x = 0; x < image.get_width(); x++) {
            if (pixels[y * stride + x * 4 + 3] > 24)
                count++;
        }
    }
    return count;
}

async function closePanel() {
    for (let attempt = 0; attempt < 3 && panel() !== null; attempt++) {
        const cross = control('Fermer');
        if (cross)
            await click(Clutter.BUTTON_PRIMARY, cross.x, cross.y);
        await waitFor(() => panel() === null, 2000, 'panneau fermé').catch(() => {});
    }
}

async function starts(label, action) {
    const before = log().length;
    await action();
    const clicked = now();
    const started = await waitFor(() => log().slice(before).includes('jeu : la partie commence'), 3000, label).then(() => now() - clicked).catch(() => null);
    note(`${label} : partie commencée après (ms)`, started);
    return started !== null && started <= PROMPT;
}

async function diagnose(label, pid) {
    const id = catWindow()?.meta_window.get_description() ?? '';
    const script = `{ echo "== $(date +%T.%N)"; ps -L -o tid,stat,wchan:32,pcpu -p ${pid}; xwininfo -shape -id ${id} | grep -iE 'geometry|shape|map'; xwininfo -id ${id} -shape -stats 2>/dev/null | head -0; } >> '${OUT}/diagnostic-${label}.txt' 2>&1`;
    const probe = Gio.Subprocess.new(['sh', '-c', script], Gio.SubprocessFlags.NONE);
    await new Promise(resolve => probe.wait_async(null, () => resolve()));
}

function catTakes(x, y) {
    const cat = catWindow();
    for (let actor = global.stage.get_actor_at_pos(Clutter.PickMode.REACTIVE, x, y); actor; actor = actor.get_parent()) {
        if (actor === cat)
            return true;
    }
    return false;
}

async function endGame(pid) {
    await click(Clutter.BUTTON_PRIMARY, 900, 1150);
    const ended = await waitFor(() => rectOf(catWindow()).width < 600, 5000, 'fin de partie').then(() => true).catch(() => false);
    if (!ended) {
        note('partie non finie : fenêtre', rectOf(catWindow()));
        const under = global.stage.get_actor_at_pos(Clutter.PickMode.REACTIVE, 900, 1150);
        const owner = actor => actor ? (actor.meta_window?.get_wm_class?.() ?? actor.constructor.name) : null;
        note('partie non finie : sous le pointeur', [owner(under), owner(under?.get_parent()), owner(under?.get_parent()?.get_parent())]);
        note('partie non finie : nos fenêtres', ours().map(actor => [actor.meta_window.get_description(), rectOf(actor), actor.visible]));
        await diagnose('fin', pid);
    }
    await sleep(1200);
}

export async function run() {
    await settle();
    const config = `${GLib.get_user_config_dir()}/pacha`;
    GLib.mkdir_with_parents(config, 0o700);
    GLib.file_set_contents(`${config}/settings.json`, JSON.stringify({life: 'fige'}));
    GLib.file_set_contents(`${config}/prefs.json`, JSON.stringify({hookupAsked: true}));
    GLib.mkdir_with_parents(`${GLib.get_user_runtime_dir()}/pacha`, 0o700);
    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.setenv('PACHA_TRACE', '1', true);
    launcher.set_stderr_file_path(`${OUT}/chat.log`);
    const cat = launcher.spawnv([BINARY]);
    try {
        await waitFor(() => catWindow() !== null, 15000, 'fenêtre du chat');
        await sleep(2500);
        await closePanel();
        const spot = () => {
            const place = rectOf(catWindow());
            return {x: Math.round(place.x + place.width * 0.42), y: Math.round(place.y + place.height * 0.55)};
        };

        const opened = [];
        for (let round = 0; round < 3; round++) {
            const at = spot();
            filming = `tableau-${round}`;
            await click(Clutter.BUTTON_PRIMARY, at.x, at.y);
            await waitFor(() => panel() !== null, 3000, 'tableau').catch(() => {});
            await sleep(900);
            filming = null;
            opened.push(panel());
            await closePanel();
            await sleep(600);
        }
        note('tableaux', opened);
        const wrong = [];
        for (const film of new Set(shots.map(shot => shot.film))) {
            const taken = shots.filter(shot => shot.film === film);
            const final = opened[Number(film.split('-')[1])];
            const whole = visible(taken[taken.length - 1].name);
            for (const shot of taken) {
                const seen = visible(shot.name);
                const placed = final && ['x', 'y', 'width', 'height'].every(key => Math.abs(shot.window[key] - final[key]) <= 1);
                if (seen > 0 && (!placed || Math.abs(seen - whole) > whole * 0.02))
                    wrong.push(`${shot.name} : ${seen} pixels vus sur ${whole}, fenêtre ${JSON.stringify(shot.window)}, attendue ${JSON.stringify(final)}`);
            }
        }
        check('le tableau a été vu', shots.length > 0 && opened.every(place => place !== null), `${shots.length} images`);
        check('le tableau ne se montre qu\'entier, à sa taille et à sa place', wrong.length === 0, wrong.slice(0, 4).join(' ; '));
        const cleared = [...log().matchAll(/fond transparent : fenêtre (0x[0-9a-f]+)/g)].map(found => found[1]);
        check('le chat pose un fond transparent sur sa fenêtre et sur chaque tableau', new Set(cleared).size >= 4, cleared.join(', '));

        for (let round = 0; round < 2; round++) {
            const at = spot();
            await click(Clutter.BUTTON_PRIMARY, at.x, at.y);
            await waitFor(() => panel() !== null && control('Jouer au laser') !== null, 3000, 'tableau').catch(() => {});
            await sleep(400);
            const button = control('Jouer au laser');
            check(`le tableau a son bouton « Jouer au laser » (${round + 1})`, button !== null);
            if (!button)
                break;
            check(`« Jouer au laser » lance la partie tout de suite (${round + 1})`,
                await starts(`tableau ${round + 1}`, () => click(Clutter.BUTTON_PRIMARY, button.x, button.y)));
            await sleep(800);
            check(`pendant la partie, toute la bande reçoit la souris (${round + 1})`,
                [[900, 1150], [100, 600], [1800, 100]].every(([x, y]) => catTakes(x, y)), JSON.stringify(rectOf(catWindow())));
            await endGame(cat.get_identifier());
        }
        const at = spot();
        check('le clic du milieu lance la partie tout de suite', await starts('milieu', () => click(Clutter.BUTTON_MIDDLE, at.x, at.y)));
        await sleep(800);
        check('pendant la partie lancée du milieu, toute la bande reçoit la souris',
            [[900, 1150], [100, 600], [1800, 100]].every(([x, y]) => catTakes(x, y)), JSON.stringify(rectOf(catWindow())));
        await endGame(cat.get_identifier());
        check('aucune erreur dans le journal du chat', !/erreur|panicked|Error/i.test(log()),
            log().split('\n').filter(line => /erreur|panicked|Error/i.test(line)).slice(0, 3).join(' | '));
    } catch (error) {
        check(`le scénario va au bout (${error.message})`, false);
    }
    cat.force_exit();
    finish();
}
