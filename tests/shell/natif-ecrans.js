// Le programme natif sur deux écrans de tailles différentes : la place retenue avec son
// écran, le jeu du laser d'un écran à l'autre, et le chat qu'on attrape pour le déplacer.
//   tests/shell/run.sh tests/shell/natif-ecrans.js --no-extension --x11=pacha --screens=1280x720,1024x768
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {OUT, ROOT, capture, check, finish, note, settle, sleep, waitFor} from './lib.js';

export const METRICS = {};

const BINARY = GLib.getenv('CHAT_MEME_BINARY') ?? `${ROOT}/natif/target/debug/pacha`;
const ours = () => global.get_window_actors().filter(actor => /pacha/i.test(actor.meta_window.get_wm_class() ?? ''));
const rectOf = actor => {
    const rect = actor.meta_window.get_frame_rect();
    return {x: rect.x, y: rect.y, width: rect.width, height: rect.height};
};
const catWindow = () => ours().sort((a, b) => rectOf(b).y + rectOf(b).height - rectOf(a).y - rectOf(a).height)[0] ?? null;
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
const config = () => `${GLib.get_user_config_dir()}/pacha`;
const prefsFile = () => `${config()}/prefs.json`;

function launch(log) {
    // Le témoin de démarrage d'un lancement arrêté tôt ferait repartir le chat en mode sans échec.
    GLib.unlink(`${GLib.get_home_dir()}/.local/state/pacha/starting`);
    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.setenv('PACHA_TRACE', '1', true);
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

let pointer = null;
function device() {
    pointer ??= Clutter.get_default_backend().get_default_seat().create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);
    return pointer;
}

async function moveTo(x, y, pause = 60) {
    device().notify_absolute_motion(GLib.get_monotonic_time(), x, y);
    await sleep(pause);
}

/** Glisse la souris jusqu'en (x, y), comme une main : par petits pas. */
async function glide(fromX, x, y) {
    const steps = Math.max(2, Math.round(Math.abs(x - fromX) / 40));
    for (let step = 1; step <= steps; step++)
        await moveTo(fromX + (x - fromX) * step / steps, y, 30);
}

async function press(button = Clutter.BUTTON_PRIMARY) {
    device().notify_button(GLib.get_monotonic_time(), button, Clutter.ButtonState.PRESSED);
    await sleep(60);
}

async function release(button = Clutter.BUTTON_PRIMARY) {
    device().notify_button(GLib.get_monotonic_time(), button, Clutter.ButtonState.RELEASED);
    await sleep(120);
}

/** Temps de processeur du chat, en centièmes de seconde. */
function cpu(pid) {
    const fields = readText(`/proc/${pid}/stat`).split(') ')[1].split(' ');
    return Number(fields[11]) + Number(fields[12]);
}

async function stop(cat) {
    cat.send_signal(15);
    await waitFor(() => ours().length === 0, 5000, 'chat arrêté').catch(() => {});
}

/** Les écrans que le chat a vus, d'après sa trace : « écran NOM LxH+X+Y ». */
function screensSeen(log) {
    const seen = [];
    for (const match of readText(`${OUT}/${log}`).matchAll(/écran (\S+) (\d+)x(\d+)\+(-?\d+)\+(-?\d+)( \(principal\))?/g)) {
        if (!seen.some(screen => screen.name === match[1]))
            seen.push({name: match[1], width: Number(match[2]), height: Number(match[3]), x: Number(match[4]), y: Number(match[5]), primary: match[6] !== undefined});
    }
    return seen;
}

/** Attend que la fenêtre du chat soit posée et immobile, et rend sa place. */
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
    if (monitors.length !== 2) {
        check('le banc a deux écrans', false, JSON.stringify(monitors));
        finish();
        return;
    }
    const [first, second] = [...monitors].sort((a, b) => a.x - b.x);
    GLib.mkdir_with_parents(config(), 0o700);
    GLib.file_set_contents(`${config()}/settings.json`, JSON.stringify({life: 'fige'}));

    // ── les écrans vus, et la place sur l'autre écran
    let cat = launch('chat-ecrans-1.log');
    await placed();
    await sleep(800);
    const seen = screensSeen('chat-ecrans-1.log');
    note('écrans vus par le chat', seen);
    check('les deux écrans sont vus', seen.length === 2, JSON.stringify(seen));
    await stop(cat);
    const other = seen.find(screen => screen.x === second.x);

    if (other) {
        GLib.file_set_contents(prefsFile(), JSON.stringify({home: {screen: other.name, fraction: 0.5}}));
        cat = launch('chat-ecrans-2.log');
        const place = await placed();
        note('place sur l\'écran 2', place);
        check('une place sur l\'écran 2 y pose le chat, au ras de son sol', place !== null && place.x >= second.x &&
            place.x + place.width <= second.x + second.width && place.y + place.height === second.y + second.height, JSON.stringify(place));
        await capture('place-ecran-2');
        await stop(cat);
    } else {
        check('une place sur l\'écran 2 y pose le chat, au ras de son sol', false, 'écran 2 non vu');
    }

    GLib.file_set_contents(prefsFile(), JSON.stringify({home: {screen: 'ECRAN-DEBRANCHE', fraction: 0.2}}));
    cat = launch('chat-ecrans-3.log');
    const corner = await placed();
    const primary = monitors.find(monitor => seen.find(screen => screen.primary && screen.x === monitor.x)) ?? first;
    check('une place sur un écran inconnu pose le chat dans son coin de l\'écran principal', corner !== null &&
        corner.x + corner.width === primary.x + primary.width - 48 && corner.y + corner.height === primary.y + primary.height, JSON.stringify(corner));
    check('et la place retenue n\'est pas effacée', readJson(prefsFile())?.home?.screen === 'ECRAN-DEBRANCHE', readText(prefsFile()));
    await stop(cat);

    // ── le laser sur les deux écrans
    GLib.unlink(prefsFile());
    try {
        await game(first, second, other);
    } catch (error) {
        check(`le jeu sur deux écrans va au bout (${error.message})`, false);
    }

    // ── attraper le chat, le porter sur l'autre écran
    GLib.unlink(prefsFile());
    try {
        await carry(first, second, other);
    } catch (error) {
        check(`le transport va au bout (${error.message})`, false);
    }
    finish();
}

/** Les commandes du panneau, telles que le chat les note : « commande « libellé » x y l h ». */
function controls(log) {
    const found = {};
    for (const match of readText(`${OUT}/${log}`).matchAll(/commande « (.+?) » (-?[\d.]+) (-?[\d.]+) ([\d.]+) ([\d.]+)/g))
        found[match[1]] = {x: Number(match[2]), y: Number(match[3]), width: Number(match[4]), height: Number(match[5])};
    return found;
}

const panelWindow = () => {
    const cat = catWindow();
    return ours().find(actor => actor !== cat) ?? null;
};

async function carry(first, second, other) {
    const log = 'chat-ecrans-porte.log';
    const text = () => readText(`${OUT}/${log}`);
    const count = pattern => (text().match(new RegExp(pattern, 'g')) ?? []).length;
    const cat = launch(log);
    const start = await placed();
    await sleep(1500);
    // Un clic court : le tableau, comme toujours.
    const middle = {x: start.x + start.width * 0.42, y: start.y + start.height * 0.55};
    await moveTo(middle.x, middle.y, 200);
    await press();
    await release();
    await waitFor(() => controls(log)['Quitter'] !== undefined, 4000, 'tableau').catch(() => {});
    check('un clic court ouvre toujours le tableau', controls(log)['Quitter'] !== undefined, Object.keys(controls(log)).join(', '));
    await press();
    await release();
    await sleep(800);
    // Attrapé sans bouger, puis lâché : il reste où il était, et sa place ne change pas.
    await moveTo(middle.x, middle.y, 200);
    await press();
    await sleep(700);
    await release();
    await waitFor(() => count('transport : au sol') >= 1, 4000, 'posé').catch(() => {});
    const still = await placed();
    check('attrapé sans bouger puis lâché, il reste à sa place', still !== null && Math.abs(still.x - start.x) <= 2 && still.y === start.y,
        JSON.stringify({start, still}));
    check('et sa place retenue ne change pas', (readJson(prefsFile())?.home ?? null) === null, readText(prefsFile()));
    await sleep(800);
    // Une bulle est montrée, puis on attrape le chat.
    await command('essai');
    await waitFor(() => panelWindow() !== null, 4000, 'bulle').catch(() => {});
    const bubbleBefore = panelWindow() !== null;
    await moveTo(middle.x, middle.y, 200);
    await press();
    await sleep(450);
    await waitFor(() => count('transport : porté') >= 2, 3000, 'porté').catch(() => {});
    check('un appui maintenu attrape le chat', count('transport : porté') >= 2, text().split('\n').filter(line => line.includes('transport')).join(' | '));
    check('le pointeur est une main fermée pendant le transport', /curseur : main fermée/.test(text()));
    check('la bulle se cache pendant le transport', bubbleBefore && panelWindow() === null, `bulle avant : ${bubbleBefore}`);
    // Porté au-dessus de l'écran 2, en l'air, puis lâché.
    const aloft = {x: second.x + Math.round(second.width / 2), y: second.y + 200};
    for (let step = 1; step <= 20; step++)
        await moveTo(middle.x + (aloft.x - middle.x) * step / 20, middle.y + (aloft.y - middle.y) * step / 20, 40);
    await capture('porte');
    await release();
    await waitFor(() => count('transport : au sol') >= 2, 4000, 'au sol').catch(() => {});
    const landed = await placed();
    note('posé après le transport', landed);
    check('lâché en l\'air au-dessus de l\'écran 2 : il tombe sur son sol', count('transport : lâché') >= 2 && count('transport : au sol') >= 2 &&
        landed !== null && landed.x >= second.x && landed.y + landed.height === second.y + second.height, JSON.stringify(landed));
    check('sa place est retenue sur l\'écran 2', other !== undefined && readJson(prefsFile())?.home?.screen === other.name, readText(prefsFile()));
    await waitFor(() => panelWindow() !== null, 3000, 'bulle revenue').catch(() => {});
    check('la bulle revient après', panelWindow() !== null);
    await capture('pose-apres-transport');
    await sleep(3000);
    await stop(cat);
    // Relancé : il est là où on l'a posé.
    const again = launch('chat-ecrans-porte-2.log');
    const back = await placed();
    check('relancé, il revient là où on l\'a posé', back !== null && back.x >= second.x && back.y + back.height === second.y + second.height, JSON.stringify(back));
    await sleep(2000);
    await stop(again);
}

async function game(first, second, other) {
    const log = 'chat-ecrans-jeu.log';
    const text = () => readText(`${OUT}/${log}`);
    const cat = launch(log);
    const start = await placed();
    await sleep(1500);
    const pid = Number(cat.get_identifier());
    await moveTo(first.x + 300, first.y + first.height - 30);
    await command('jouer');
    const covers = () => {
        const place = catWindow() ? rectOf(catWindow()) : null;
        return place !== null && place.x <= first.x && place.x + place.width >= second.x + second.width;
    };
    await waitFor(covers, 6000, 'fenêtre de jeu sur les deux écrans').catch(() => {});
    note('fenêtre de jeu', catWindow() ? rectOf(catWindow()) : null);
    check('pendant la partie, la fenêtre couvre les deux écrans', covers(), JSON.stringify(catWindow() ? rectOf(catWindow()) : null));
    // Le point rouge sur l'autre écran, au ras de son sol : le chat y passe.
    const before = cpu(pid);
    const raced = GLib.get_monotonic_time();
    await glide(first.x + 300, second.x + 600, second.y + second.height - 30);
    await waitFor(() => /jeu : saute de \(\d+, \d+\) vers \(\d+, 0\)/.test(text()), 10000, 'saut de la marche').catch(() => {});
    await sleep(3000);
    const jumps = text().split('\n').filter(line => line.includes('jeu : saute') || line.includes('jeu : court')).slice(-6);
    note('le passage d\'un écran à l\'autre', jumps);
    check('un point sur l\'autre écran fait passer le chat, d\'un saut à la marche', /jeu : saute de \(\d+, \d+\) vers \(\d+, 0\)/.test(text()) &&
        /jeu : court de \(\d+, 0\) vers \((1[3-9]\d\d|2\d\d\d), 0\)/.test(text()), jumps.join(' | '));
    await capture('jeu-deux-ecrans');
    // Le coût : le point va et vient d'un écran à l'autre.
    for (let lap = 0; lap < 2; lap++) {
        await glide(second.x + 600, first.x + 900, first.y + first.height - 30);
        await glide(first.x + 900, second.x + 600, second.y + second.height - 30);
    }
    const seconds = (GLib.get_monotonic_time() - raced) / 1e6;
    const share = (cpu(pid) - before) / (seconds * 100);
    METRICS.deuxEcrans = share;
    note('processeur pendant une partie sur deux écrans (part d\'un cœur)', share.toFixed(3));
    // Repère : 35 % au plus pour une course sur un écran de 1280×720 ; ici, près de deux fois la
    // surface (2304×768), et la conception permet 1,5 fois le coût à surface égale.
    check('une partie sur deux écrans coûte au plus 60 % d\'un cœur', share <= 0.6, `${(share * 100).toFixed(1)} %`);
    // Un clic range le jeu : le chat reste sur l'écran 2, et sa place le dit.
    await press();
    await release();
    await waitFor(() => !covers(), 5000, 'fin de partie').catch(() => {});
    await waitFor(() => readJson(prefsFile())?.home?.screen !== undefined, 4000, 'place retenue').catch(() => {});
    check('la partie finie, sa place est sur l\'écran 2', other !== undefined && readJson(prefsFile())?.home?.screen === other.name, readText(prefsFile()));
    const after = await placed();
    check('et sa fenêtre y reprend sa taille', after !== null && after.width === start.width && after.x >= second.x, JSON.stringify(after));
    await sleep(2000);
    await stop(cat);
}
