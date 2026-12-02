// Le programme natif dans le Shell de test, de bout en bout : fenêtre, bulles,
// script d'événement intégré, clics, tableau, voisinage avec les autres fenêtres,
// mémoire et processeur au repos.
//   tests/shell/run.sh tests/shell/natif.js --no-extension --x11=pacha
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {OUT, ROOT, capture, check, finish, note, settle, sleep, waitFor} from './lib.js';

export const METRICS = {};

// CHAT_MEME_BINARY : pour essayer la version à distribuer (natif/target/release/pacha).
const BINARY = GLib.getenv('CHAT_MEME_BINARY') ?? `${ROOT}/natif/target/debug/pacha`;
const A = 'aaaaaaaa-0000-4000-8000-000000000001';
const B = 'bbbbbbbb-0000-4000-8000-000000000002';

function launch() {
    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.setenv('PACHA_TRACE', '1', true);
    launcher.set_stderr_file_path(`${OUT}/chat.log`);
    launcher.set_stdout_file_path(`${OUT}/chat.out`);
    return launcher.spawnv([BINARY]);
}

/** Envoie un événement de session comme le fait Claude Code : par le script d'événement. */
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

/** Une fenêtre ordinaire, native Wayland, pour voir comment le chat se tient à côté. */
function launchWindow() {
    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.setenv('GDK_BACKEND', 'wayland', true);
    launcher.set_stderr_file_path(`${OUT}/voisine.log`);
    return launcher.spawnv(['gjs', '-c', `
        imports.gi.versions.Gtk = '3.0';
        const {Gtk} = imports.gi;
        Gtk.init(null);
        const w = new Gtk.Window({title: 'Voisine', default_width: 500, default_height: 340});
        w.add(new Gtk.Label({label: 'Une fenêtre ordinaire'}));
        w.show_all();
        Gtk.main();`]);
}

const ours = () => global.get_window_actors().filter(actor => /pacha/i.test(actor.meta_window.get_wm_class() ?? ''));
const rectOf = actor => {
    const rect = actor.meta_window.get_frame_rect();
    return {x: rect.x, y: rect.y, width: rect.width, height: rect.height};
};
/** La fenêtre du chat est la plus basse ; le panneau (bulle ou tableau) est au-dessus. */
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
    // Comme une vraie souris : le pointeur arrive, se pose, puis le bouton est pressé.
    await moveTo(x - 4, y - 3, 180);
    await moveTo(x, y, 180);
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.PRESSED);
    await sleep(70);
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.RELEASED);
    await sleep(250);
}

/** Clique sur le n-ième bouton de la dernière rangée du panneau (comptés depuis la gauche). */
async function clickButton(offset) {
    const panel = rectOf(panelWindow());
    note(`clic sur le panneau (${offset})`, {panel, x: panel.x + offset, y: panel.y + panel.height - 40});
    await click(panel.x + offset, panel.y + panel.height - 40);
}

/** La place d'une commande du panneau, telle que le chat la note : « commande « libellé » x y l h ». */
function control(label) {
    let text = '';
    try {
        text = new TextDecoder().decode(GLib.file_get_contents(`${OUT}/chat.log`)[1]);
    } catch {}
    const found = [...text.matchAll(/commande « (.+?) » (-?\d+) (-?\d+) (\d+) (\d+)/g)].filter(match => match[1] === label).pop();
    return found ? {x: Number(found[2]), y: Number(found[3]), width: Number(found[4]), height: Number(found[5])} : null;
}

/** Temps de processeur de chaque fil du chat : {nom (tid): centièmes de seconde}. */
function threads(pid) {
    const found = {};
    const dir = Gio.File.new_for_path(`/proc/${pid}/task`);
    const children = dir.enumerate_children('standard::name', Gio.FileQueryInfoFlags.NONE, null);
    let info;
    while ((info = children.next_file(null)) !== null) {
        const tid = info.get_name();
        try {
            const name = new TextDecoder().decode(GLib.file_get_contents(`/proc/${pid}/task/${tid}/comm`)[1]).trim();
            const fields = new TextDecoder().decode(GLib.file_get_contents(`/proc/${pid}/task/${tid}/stat`)[1]).split(') ')[1].split(' ');
            found[`${name} (${tid})`] = Number(fields[11]) + Number(fields[12]);
        } catch {}
    }
    return found;
}

/** Ce que la police japonaise projetée en mémoire occupe vraiment (Ko) : ses pages lues, et
 *  leur part propre au chat (Pss, partagée avec les autres programmes qui l'utilisent). */
function fontMemory(pid) {
    let text = '';
    try {
        text = new TextDecoder().decode(GLib.file_get_contents(`/proc/${pid}/smaps`)[1]);
    } catch {
        return null;
    }
    const found = {file: null, size: 0, rss: 0, pss: 0};
    let inside = false;
    for (const line of text.split('\n')) {
        const header = /^[0-9a-f]+-[0-9a-f]+ \S+ \S+ \S+ \S+\s*(.*)$/.exec(line);
        if (header) {
            inside = /CJK|\.ttc$|Gothic|Hiragino/i.test(header[1]);
            if (inside)
                found.file = header[1];
            continue;
        }
        const field = /^(Size|Rss|Pss):\s+(\d+) kB/.exec(line);
        if (inside && field)
            found[field[1].toLowerCase()] += Number(field[2]);
    }
    return found.file === null ? null : found;
}

/** Mémoire (Ko) et temps de processeur (centièmes de seconde) du chat. */
function usage(pid) {
    const [, status] = GLib.file_get_contents(`/proc/${pid}/status`);
    const text = new TextDecoder().decode(status);
    const read = field => Number(new RegExp(`${field}:\\s+(\\d+)`).exec(text)?.[1] ?? 0);
    const [, stat] = GLib.file_get_contents(`/proc/${pid}/stat`);
    const fields = new TextDecoder().decode(stat).split(') ')[1].split(' ');
    return {rss: read('VmRSS'), anon: read('RssAnon'), cpu: Number(fields[11]) + Number(fields[12])};
}

export async function run() {
    await settle();
    // CHAT_MEME_TEST_PREFS : des choix de la page des réglages à poser avant le lancement
    // (pour mesurer, par exemple, un autre pelage).
    const prefs = GLib.getenv('CHAT_MEME_TEST_PREFS');
    const settings = GLib.getenv('CHAT_MEME_TEST_SETTINGS');
    const config = `${GLib.get_user_config_dir()}/pacha`;
    GLib.mkdir_with_parents(config, 0o700);
    if (prefs)
        GLib.file_set_contents(`${config}/prefs.json`, prefs);
    // CHAT_MEME_TEST_SETTINGS : des réglages à poser avant le lancement (pour une mesure).
    if (settings)
        GLib.file_set_contents(`${config}/settings.json`, settings);
    const cat = launch();
    try {
        await play(cat);
    } catch (error) {
        check(`le scénario va au bout (${error.message})`, false);
        await capture('echec');
    }
    cat.send_signal(15);
    await sleep(500);
    finish();
}

async function play(cat) {
    const monitor = Main.layoutManager.primaryMonitor;
    const pid = Number(cat.get_identifier());

    // ── la fenêtre du chat
    await waitFor(() => catWindow() !== null, 15000, 'fenêtre du chat');
    await sleep(800);
    const actor = catWindow();
    const window = actor.meta_window;
    const place = rectOf(actor);
    note('fenêtre', {...place, type: window.get_window_type(), couche: window.get_layer(), barre: !window.is_skip_taskbar()});
    check('le chat est posé sur le bord bas de l\'écran', place.y + place.height === monitor.height, `${place.y + place.height}`);
    check('à droite, avec sa marge', place.x + place.width === monitor.width - 48, `${place.x + place.width}`);
    check('il est devant les fenêtres ordinaires', window.get_layer() === 4, `couche ${window.get_layer()}`);
    check('il n\'est pas dans la barre des tâches', window.is_skip_taskbar());
    check('il n\'a pas pris le clavier', !window.has_focus());

    // ── premier démarrage : il se présente dans une bulle
    await waitFor(() => panelWindow() !== null, 8000, 'bulle de bienvenue');
    await sleep(900);
    const hello = rectOf(panelWindow());
    note('bulle', hello);
    check('la bulle est au-dessus du chat', hello.y + hello.height <= place.y + place.height / 2 && hello.y >= 0, JSON.stringify(hello));
    check('elle ne déborde pas de l\'écran', hello.x >= 0 && hello.x + hello.width <= monitor.width);
    await capture('1-bienvenue');
    // « Fermer » : une croix en haut à droite de la bulle.
    await waitFor(() => control('Fermer') !== null, 3000, 'croix de la bulle').catch(() => {});
    const cross = control('Fermer');
    check('la bulle a sa croix en haut à droite', cross !== null && cross.x + cross.width > hello.width - 40 && cross.y < 30,
        JSON.stringify({cross, bulle: hello}));
    if (cross)
        await click(hello.x + cross.x + cross.width / 2, hello.y + cross.y + cross.height / 2);
    await sleep(600);
    await capture('1b-apres-fermer');
    note('fenêtres après « Fermer »', ours().map(rectOf));
    await waitFor(() => panelWindow() === null, 4000, 'bulle fermée par sa croix');
    check('la croix ferme la bulle', panelWindow() === null);
    await sleep(1600);

    // ── une session demande une permission
    await fire({session_id: A, cwd: '/home/demo/Dev/boutique', hook_event_name: 'UserPromptSubmit', prompt: 'x', session_title: 'Migration des factures'});
    await sleep(400);
    await capture('2-au-travail');
    await fire({session_id: A, cwd: '/home/demo/Dev/boutique', hook_event_name: 'PermissionRequest', tool_name: 'Bash', tool_input: {command: 'npm run build'}});
    await waitFor(() => panelWindow() !== null, 8000, 'bulle de permission');
    await sleep(1200);
    await capture('3-permission');
    await clickButton(32);                               // « Vu »
    await waitFor(() => panelWindow() === null, 4000, 'bulle fermée par « Vu »');
    check('« Vu » ferme la bulle de permission', panelWindow() === null);
    await sleep(1500);

    // ── une autre session finit son tour
    await fire({session_id: B, cwd: '/home/demo/Dev/jeu', hook_event_name: 'Stop', last_assistant_message: 'J\'ai corrigé le shader.\n\nTout compile.'});
    await waitFor(() => panelWindow() !== null, 8000, 'bulle de fin de tour');
    await sleep(700);
    await capture('4-saut-de-joie');
    await sleep(1800);
    await capture('5-fin-de-tour');

    // ── un clic sur le chat ouvre le tableau des sessions
    await click(place.x + place.width * 0.42, place.y + place.height * 0.55);
    await sleep(900);
    await capture('6-tableau');
    const table = panelWindow() ? rectOf(panelWindow()) : null;
    note('tableau', table);
    check('un clic sur le chat ouvre le tableau', table !== null && table.height > 120, JSON.stringify(table));

    // ── la pastille de notification, cliquable comme le chat (demande de Jonas du 01/12/2026)
    const chatLog = () => new TextDecoder().decode(GLib.file_get_contents(`${OUT}/chat.log`)[1]);
    const tables = () => (chatLog().match(/commande « Quitter »/g) ?? []).length;
    await click(place.x + place.width * 0.42, place.y + place.height * 0.55);       // referme le tableau
    await sleep(900);
    const spot = [...chatLog().matchAll(/pastille (\d+) en \((-?[\d.]+), (-?[\d.]+)\), rayon ([\d.]+)/g)].pop();
    check('la pastille est montrée à côté du chat', spot !== undefined, chatLog().split('\n').filter(line => line.includes('pastille')).slice(-2).join(' | '));
    if (spot) {
        const before = tables();
        await click(place.x + Number(spot[2]), place.y + Number(spot[3]));
        await waitFor(() => tables() > before, 3000, 'tableau par la pastille').catch(() => {});
        check('un clic sur la pastille ouvre le tableau', tables() > before, `${before} → ${tables()}`);
        await capture('6b-tableau-par-la-pastille');
        await click(place.x + place.width * 0.42, place.y + place.height * 0.55);   // le referme
        await sleep(600);
    }

    // ── la main du pointeur sur le chat, comme sur la pastille (demande de Jonas du 02/12/2026)
    const hands = pattern => (chatLog().match(pattern) ?? []).length;
    await moveTo(200, 200, 400);
    const [handsBefore, arrowsBefore] = [hands(/curseur : main$/gm), hands(/curseur : flèche$/gm)];
    await moveTo(place.x + place.width * 0.42, place.y + place.height * 0.55, 600);
    check('sur le chat, le pointeur est une main', hands(/curseur : main$/gm) > handsBefore,
        chatLog().split('\n').filter(line => line.includes('curseur')).slice(-3).join(' | '));
    await moveTo(200, 200, 600);
    check('hors du chat, la flèche revient', hands(/curseur : flèche$/gm) > arrowsBefore,
        chatLog().split('\n').filter(line => line.includes('curseur')).slice(-3).join(' | '));

    // ── à côté des autres fenêtres
    const other = launchWindow();
    let neighbour = null;
    await waitFor(() => {
        neighbour = global.get_window_actors().find(candidate => candidate.meta_window.get_title() === 'Voisine') ?? null;
        return neighbour !== null;
    }, 8000, 'fenêtre voisine');
    await sleep(600);
    neighbour.meta_window.move_resize_frame(true, monitor.width - 560, monitor.height - 360, 500, 340);
    neighbour.meta_window.activate(global.get_current_time());
    await sleep(800);
    let order = global.get_window_actors();
    check('le chat reste devant une fenêtre ordinaire', order.indexOf(actor) > order.indexOf(neighbour));
    check('la voisine garde le clavier', neighbour.meta_window.has_focus());
    await click(place.x + place.width * 0.42, place.y + place.height * 0.55);    // referme le tableau
    await sleep(500);
    check('un clic sur le chat ne lui donne pas le clavier', neighbour.meta_window.has_focus() && !window.has_focus());
    // Le vide autour du chat (bord gauche de sa fenêtre, loin de la bulle) laisse la souris à la voisine.
    await sleep(600);
    const under = (x, y) => {
        let found = global.stage.get_actor_at_pos(Clutter.PickMode.REACTIVE, x, y);
        while (found && found !== actor && found !== neighbour)
            found = found.get_parent();
        return found;
    };
    const empty = [place.x + 6, place.y + place.height - 60];
    check('le vide autour du chat laisse passer la souris', under(...empty) === neighbour, String(under(...empty)));
    check('le chat lui-même la reçoit', under(place.x + place.width * 0.42, place.y + place.height * 0.6) === actor);
    await capture('7-devant-une-fenetre');
    neighbour.meta_window.make_fullscreen();
    await sleep(1500);
    order = global.get_window_actors();
    check('il s\'efface derrière une fenêtre en plein écran', order.indexOf(actor) < order.indexOf(neighbour),
        `couche ${window.get_layer()}`);
    neighbour.meta_window.unmake_fullscreen();
    await sleep(600);
    other.force_exit();
    await sleep(600);

    // ── une caresse : le pointeur va et vient sur le chat
    const [cx, cy] = [place.x + place.width * 0.42, place.y + place.height * 0.5];
    for (let step = 0; step < 14; step++)
        await moveTo(cx + (step % 2 ? 22 : -22), cy, 70);
    await sleep(500);
    await capture('8-caresse');
    await moveTo(200, 200, 200);

    // ── au repos : mémoire, et processeur sur vingt secondes (le chat éveillé cligne et
    // remue la queue de temps en temps : une fenêtre trop courte tombe ou non dessus)
    await sleep(4000);
    const before = usage(pid);
    const threadsBefore = threads(pid);
    await sleep(20000);
    const after = usage(pid);
    const threadsAfter = threads(pid);
    const spent = {};
    for (const [name, cpu] of Object.entries(threadsAfter)) {
        const delta = cpu - (threadsBefore[name] ?? 0);
        if (delta > 0)
            spent[name] = delta;
    }
    note('processeur au repos par fil (centièmes de seconde)', spent);
    note('mémoire du chat (Ko)', {rss: after.rss, anon: after.anon});
    const font = fontMemory(pid);
    note('police japonaise en mémoire (Ko)', font);
    check('la police japonaise est projetée, pas copiée : moins de 2 Mo lus', font === null || font.rss < 2048, JSON.stringify(font));
    note('processeur sur 20 s de repos (centièmes de seconde)', after.cpu - before.cpu);
    // Chaque image du chat est peinte par le processeur (3 à 4 ms) ; le seuil attrape une
    // boucle qui tournerait sans fin, pas les clignements de la vie au repos.
    check('au repos le chat consomme moins de 5 % d\'un cœur (sur 20 s)', after.cpu - before.cpu <= 100, `${after.cpu - before.cpu}`);
    // Au repos, la fenêtre ne redemande pas à X les zones de travail à chaque image.
    const log = new TextDecoder().decode(GLib.file_get_contents(`${OUT}/chat.log`)[1]);
    const reads = [...log.matchAll(/zones de travail lues (\d+) fois/g)].map(match => Number(match[1])).slice(-3);
    check('au repos, les zones de travail ne sont pas relues à chaque image', reads.length > 0 && Math.max(...reads) <= 2, JSON.stringify(reads));
    // Les sons passent par des lecteurs lancés à la demande : au repos, il n'en reste aucun.
    let children = '';
    try {
        children = new TextDecoder().decode(GLib.file_get_contents(`/proc/${pid}/task/${pid}/children`)[1]).trim();
    } catch {}
    check('au repos, aucun processus fils (lecteur de sons)', children === '', children);
    await capture('9-repos');

    check('le chat tourne toujours', !cat.get_if_exited() && !cat.get_if_signaled());
}
