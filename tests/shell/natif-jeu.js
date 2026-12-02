import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {OUT, ROOT, capture, check, finish, note, settle, sleep, waitFor} from './lib.js';

export const METRICS = {};

const BINARY = GLib.getenv('CHAT_MEME_BINARY') ?? `${ROOT}/natif/target/debug/pacha`;
const UNIT = 130 / 342;
const OWN = {width: Math.round(440 * UNIT), height: Math.round(456 * UNIT)};

const ours = () => global.get_window_actors().filter(actor => /pacha/i.test(actor.meta_window.get_wm_class() ?? ''));
const rectOf = actor => {
    const rect = actor.meta_window.get_frame_rect();
    return {x: rect.x, y: rect.y, width: rect.width, height: rect.height};
};
const catWindow = () => ours().sort((a, b) => rectOf(b).y + rectOf(b).height - rectOf(a).y - rectOf(a).height)[0] ?? null;
const place = () => (catWindow() ? rectOf(catWindow()) : null);
let launches = 0;
const log = () => {
    const [, bytes] = GLib.file_get_contents(`${OUT}/chat-${launches}.log`);
    return new TextDecoder().decode(bytes);
};
const placements = () => [...log().matchAll(/fenêtre (\d+)x\d+ posée en (-?\d+),/g)].map(match => [Number(match[2]), Number(match[1])]);

function launch() {
    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.setenv('PACHA_TRACE', '1', true);
    launcher.set_stderr_file_path(`${OUT}/chat-${++launches}.log`);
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
    pointer ??= Clutter.get_default_backend().get_default_seat()
        .create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);
    return pointer;
}

async function moveTo(x, y, pause = 60) {
    device().notify_absolute_motion(GLib.get_monotonic_time(), x, y);
    await sleep(pause);
}

async function glide(fromX, x, y) {
    const steps = Math.max(2, Math.round(Math.abs(x - fromX) / 40));
    for (let step = 1; step <= steps; step++)
        await moveTo(fromX + (x - fromX) * step / steps, y, 30);
}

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

async function dragClick(x, y) {
    await moveTo(x, y, 120);
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.PRESSED);
    for (let step = 1; step <= 4; step++)
        await moveTo(x - step * 10, y + step * 3, 25);
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.RELEASED);
    await sleep(250);
}

function usage(pid) {
    const [, status] = GLib.file_get_contents(`/proc/${pid}/status`);
    const anon = Number(/RssAnon:\s+(\d+)/.exec(new TextDecoder().decode(status))?.[1] ?? 0);
    const [, stat] = GLib.file_get_contents(`/proc/${pid}/stat`);
    const fields = new TextDecoder().decode(stat).split(') ')[1].split(' ');
    return {anon, cpu: Number(fields[11]) + Number(fields[12])};
}

async function click(x, y) {
    await moveTo(x - 4, y - 3, 180);
    await moveTo(x, y, 180);
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.PRESSED);
    await sleep(70);
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.RELEASED);
    await sleep(250);
}

export async function run() {
    await settle();
    const monitor = Main.layoutManager.primaryMonitor;
    const work = Main.layoutManager.getWorkAreaForMonitor(Main.layoutManager.primaryIndex);
    const ground = work.y + work.height;
    note('zone utile', {x: work.x, y: work.y, width: work.width, height: work.height});
    const config = `${GLib.get_user_config_dir()}/pacha`;
    GLib.mkdir_with_parents(config, 0o700);
    GLib.file_set_contents(`${config}/settings.json`, JSON.stringify({life: 'fige'}));
    GLib.mkdir_with_parents(`${GLib.get_user_runtime_dir()}/pacha`, 0o700);
    const prefs = () => {
        try {
            const [, bytes] = GLib.file_get_contents(`${config}/prefs.json`);
            return JSON.parse(new TextDecoder().decode(bytes));
        } catch {
            return {};
        }
    };

    let cat = launch();
    try {
        await waitFor(() => place() !== null && place().width === OWN.width, 15000, 'fenêtre du chat');
        await sleep(1500);
        const corner = place();
        note('dans son coin', corner);
        check('au départ, le chat est dans son coin', corner.x + corner.width === monitor.width - 48, JSON.stringify(corner));

        await moveTo(640, Math.max(1, work.y - 5));
        check('« pacha jouer » est pris par le chat', await command('jouer') === 0);
        const covers = () => {
            const at = place();
            return at !== null && at.x === work.x && at.y === work.y && at.width === work.width && at.height === work.height;
        };
        await waitFor(covers, 5000, 'fenêtre de jeu').catch(() => {});
        const strip = place();
        note('fenêtre de jeu', strip);
        check('pendant la partie, la fenêtre couvre la zone utile', covers(), JSON.stringify(strip));
        check('elle reste devant les fenêtres, sans prendre le clavier',
            catWindow().meta_window.get_layer() === 4 && !catWindow().meta_window.has_focus());
        await sleep(400);
        await capture('jeu-1-debout');

        const y = ground - 30;
        await glide(900, 300, y);
        await sleep(700);
        await capture('jeu-2-course');
        const reach = Math.round(100 * UNIT);
        await waitFor(() => /jeu : saute de \(\d+, \d+\) vers \(300, 0\)/.test(log()), 8000, 'bond sur le point').catch(() => {});
        const text = log();
        note('déplacements', text.split('\n').filter(line => line.includes('jeu :')));
        check('il court s\'arrêter à portée de patte du point', new RegExp(`jeu : court de \\(\\d+, 0\\) vers \\(${300 + reach}, 0\\)`).test(text));
        check('puis il bondit sur le point', /jeu : saute de \(\d+, \d+\) vers \(300, 0\)/.test(text));
        await sleep(900);
        await capture('jeu-3-prise');

        await glide(300, 760, y);
        await waitFor(() => /jeu : saute de \(\d+, \d+\) vers \(760, 0\)/.test(log()), 8000, 'second bond').catch(() => {});
        check('le point reparti, il le poursuit de l\'autre côté et bondit encore', /jeu : saute de \(\d+, \d+\) vers \(760, 0\)/.test(log()));
        await sleep(900);
        await capture('jeu-4-retourne');

        await click(760, y);
        await waitFor(() => place()?.width === OWN.width, 5000, 'fenêtre du chat après le jeu').catch(() => {});
        await sleep(600);
        const after = place();
        note('après le jeu', after);
        const middle = after.x + 200 * UNIT;
        check('la partie finie, la fenêtre reprend sa taille', after.width === OWN.width && after.height === OWN.height &&
            after.y + after.height === ground, JSON.stringify(after));
        check('le chat reste là où le jeu l\'a mené', Math.abs(middle - 760) <= 6, `milieu en ${middle}`);
        check('la fin de partie est notée avec ses prises', /jeu : fini, 2 prise\(s\)/.test(log()), log().split('\n').filter(line => line.includes('fini')).join());
        await sleep(2500);
        check('la partie finie, il ne dit rien', !/showBubble/.test(log().split('jeu : fini')[1] ?? ''),
            log().split('\n').filter(line => line.includes('vue :')).map(line => line.slice(0, 90)).join(' | '));
        const fraction = () => prefs().home?.fraction;
        await waitFor(() => typeof fraction() === 'number', 3000, 'place retenue').catch(() => {});
        check('sa place est retenue, avec son écran', typeof fraction() === 'number' && fraction() > 0.3 && fraction() < 0.8 &&
            typeof prefs().home.screen === 'string', JSON.stringify(prefs()));
        await capture('jeu-5-fini');

        cat.send_signal(15);
        await waitFor(() => ours().length === 0, 5000, 'arrêt du chat');
        cat = launch();
        await waitFor(() => place() !== null && place().width === OWN.width, 15000, 'fenêtre du chat relancé');
        await sleep(1200);
        const again = place();
        note('au redémarrage', again);
        check('au redémarrage, il est là où le jeu l\'a laissé', Math.abs(again.x - after.x) <= 2, `${again.x} contre ${after.x}`);

        check('« pacha coin » est pris par le chat', await command('coin') === 0);
        await waitFor(() => place().x + place().width === monitor.width - 48, 4000, 'retour dans le coin').catch(() => {});
        const back = place();
        check('il retourne dans son coin', back.x + back.width === monitor.width - 48, JSON.stringify(back));
        await sleep(300);
        check('et sa place est oubliée', prefs().home === null || prefs().home === undefined, JSON.stringify(prefs()));

        await moveTo(640, Math.max(1, work.y - 5));
        await command('jouer');
        await waitFor(covers, 5000, 'fenêtre de jeu avant le changement de hauteur').catch(() => {});
        GLib.file_set_contents(`${config}/settings.json`, JSON.stringify({life: 'fige', height: 200}));
        const taller = {width: Math.round(440 * 200 / 342), height: Math.round(456 * 200 / 342)};
        await waitFor(() => place()?.width === taller.width, 5000, 'fenêtre à la nouvelle taille').catch(() => {});
        await sleep(500);
        const resized = place();
        check('la hauteur change en pleine partie : le jeu se range et la fenêtre prend la nouvelle taille',
            resized.width === taller.width && resized.height === taller.height &&
            resized.y + resized.height === ground && resized.x + resized.width === monitor.width - 48,
            JSON.stringify(resized));
        check('la partie interrompue est bien finie', (log().match(/jeu : fini/g) ?? []).length === 1,
            log().split('\n').filter(line => line.includes('jeu :')).join(' | '));

        const before = placements().length;
        GLib.file_set_contents(`${config}/settings.json`, JSON.stringify({life: 'fige'}));
        await waitFor(() => place()?.width === OWN.width, 5000, 'fenêtre revenue à sa taille').catch(() => {});
        await sleep(500);
        const moves = placements().slice(before);
        check('en rétrécissant, la fenêtre ne quitte pas son coin, même un instant',
            moves.length > 0 && moves.every(([x, width]) => x + width === monitor.width - 48), JSON.stringify(moves));

        GLib.file_set_contents(`${config}/settings.json`, JSON.stringify({life: 'fige', playIdleStopMs: 1500}));
        await sleep(1200);
        await moveTo(640, Math.max(1, work.y - 5));
        await command('jouer');
        await waitFor(covers, 5000, 'seconde fenêtre de jeu').catch(() => {});
        check('une seconde partie commence', covers(), JSON.stringify(place()));
        await waitFor(() => place()?.width === OWN.width, 6000, 'fin de la partie sans souris').catch(() => {});
        await waitFor(() => place().x === back.x, 3000, 'retour à sa place').catch(() => {});
        await sleep(400);
        const idle = place();
        check('personne ne joue : la partie s\'arrête d\'elle-même, le chat n\'a pas bougé',
            idle.width === OWN.width && Math.abs(idle.x - back.x) <= 2, JSON.stringify(idle));
        GLib.file_set_contents(`${config}/settings.json`, JSON.stringify({life: 'fige'}));
        await sleep(1200);
        const pid = Number(cat.get_identifier());
        const beforeGame = usage(pid);
        await moveTo(640, Math.max(1, work.y - 5));
        await command('jouer');
        await waitFor(covers, 5000, 'fenêtre de jeu pour grimper').catch(() => {});
        const running = usage(pid);
        const threadsBefore = threads(pid);
        const startedRace = GLib.get_monotonic_time();
        for (let lap = 0; lap < 3; lap++) {
            await glide(900, 300, ground - 30);
            await glide(300, 900, ground - 30);
        }
        const ran = usage(pid);
        const spent = {};
        for (const [name, cpu] of Object.entries(threads(pid))) {
            if (cpu - (threadsBefore[name] ?? 0) > 0)
                spent[name] = cpu - (threadsBefore[name] ?? 0);
        }
        note('processeur pendant la course, par fil (centièmes de seconde)', spent);
        const seconds = (GLib.get_monotonic_time() - startedRace) / 1e6;
        const share = (ran.cpu - running.cpu) / (seconds * 100);
        note('processeur pendant une course (part d\'un cœur)', share.toFixed(3));
        check('pendant une course, au plus 35 % d\'un cœur (25 % avec l\'ancienne bande)', share <= 0.35, `${(share * 100).toFixed(1)} %`);
        const high = {x: work.x + work.width - 20, y: ground - Math.round(work.height * 0.75)};
        await glide(900, high.x, high.y);
        await waitFor(() => /jeu : mur "right"/.test(log()) && /jeu : grimpe/.test(log()), 10000, 'escalade').catch(() => {});
        check('un point haut près du bord droit fait grimper le chat', /jeu : mur "right"/.test(log()) && /jeu : grimpe/.test(log()),
            log().split('\n').filter(line => line.includes('jeu :')).slice(-6).join(' | '));
        await sleep(1500);
        await capture('jeu-6-escalade');
        await dragClick(high.x, high.y);
        await waitFor(() => place()?.width === OWN.width, 5000, 'fin de la partie pendant l\'escalade').catch(() => {});
        await sleep(800);
        const landed = place();
        check('un clic en bougeant, pendant l\'escalade, range le jeu ; le chat finit au sol',
            landed.width === OWN.width && landed.y + landed.height === ground && /jeu : mur null/.test(log()), JSON.stringify(landed));
        await capture('jeu-7-au-sol');
        const afterGame = usage(pid);
        note('mémoire propre avant et après la partie (Ko)', {avant: beforeGame.anon, après: afterGame.anon});
        check('après la partie, la mémoire revient à moins de 5 Mo de celle d\'avant', afterGame.anon - beforeGame.anon < 5 * 1024,
            `${Math.round((afterGame.anon - beforeGame.anon) / 1024)} Mo de plus`);

        check('aucune erreur dans le journal du chat', !/erreur|panicked|Error/i.test(log()),
            log().split('\n').filter(line => /erreur|panicked|Error/i.test(line)).join(' | '));
    } catch (error) {
        check(`le scénario va au bout (${error.message})`, false);
        await capture('echec');
    }
    cat.send_signal(15);
    await sleep(500);
    finish();
}
