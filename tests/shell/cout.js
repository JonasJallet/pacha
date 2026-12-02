// Ce que coûte le chat, situation par situation, dans le Shell de test : au repos éveillé,
// une bulle, une caresse, une partie de laser, un transport, endormi. Pour chacune, le temps
// de processeur du chat fil par fil (le rendu logiciel de Mesa, « llvmpipe », à part : sur
// une vraie carte graphique, ce travail-là n'est pas fait par le processeur), celui du Shell
// (le compositeur) et de XWayland, et la mémoire propre du chat.
//   tests/shell/run.sh tests/shell/cout.js --no-extension --x11=pacha [--screens=1280x720,1024x768]
//   CHAT_MEME_BINARY=natif/target/release/pacha pour mesurer la version à distribuer.
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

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
const readText = path => {
    try {
        return new TextDecoder().decode(GLib.file_get_contents(path)[1]);
    } catch {
        return '';
    }
};
const config = () => `${GLib.get_user_config_dir()}/pacha`;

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
async function moveTo(x, y, pause = 30) {
    device().notify_absolute_motion(GLib.get_monotonic_time(), x, y);
    await sleep(pause);
}
async function button(state) {
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, state);
    await sleep(80);
}

/** Temps de processeur (centièmes de seconde) d'un processus, par famille de fils. */
function threads(pid) {
    const found = {};
    let children;
    try {
        children = Gio.File.new_for_path(`/proc/${pid}/task`).enumerate_children('standard::name', Gio.FileQueryInfoFlags.NONE, null);
    } catch {
        return found;
    }
    let info;
    while ((info = children.next_file(null)) !== null) {
        const tid = info.get_name();
        const name = readText(`/proc/${pid}/task/${tid}/comm`).trim();
        const stat = readText(`/proc/${pid}/task/${tid}/stat`);
        const fields = stat.slice(stat.lastIndexOf(')') + 2).split(' ');
        const family = name.startsWith('llvmpipe') ? 'llvmpipe' : name.replace(/[-:]?\d+$/, '');
        found[family] = (found[family] ?? 0) + Number(fields[11]) + Number(fields[12]);
    }
    return found;
}
const sum = parts => Object.values(parts).reduce((total, value) => total + value, 0);

function pidOf(name) {
    const proc = Gio.File.new_for_path('/proc').enumerate_children('standard::name', Gio.FileQueryInfoFlags.NONE, null);
    let info;
    while ((info = proc.next_file(null)) !== null) {
        if (/^\d+$/.test(info.get_name()) && readText(`/proc/${info.get_name()}/comm`).trim() === name)
            return Number(info.get_name());
    }
    return null;
}

/** Mémoire propre du chat, en Mo. */
function memory(pid) {
    const kb = Number(/RssAnon:\s+(\d+)/.exec(readText(`/proc/${pid}/status`))?.[1] ?? 0);
    return Math.round(kb / 102.4) / 10;
}

/** Mesure le coût d'une situation : `run` la joue ; rend la part d'un cœur, et la note. */
async function measure(label, pids, run) {
    const before = Object.fromEntries(Object.entries(pids).map(([key, pid]) => [key, threads(pid)]));
    const started = GLib.get_monotonic_time();
    await run();
    const seconds = (GLib.get_monotonic_time() - started) / 1e6;
    const result = {secondes: Math.round(seconds * 10) / 10};
    for (const [key, pid] of Object.entries(pids)) {
        const after = threads(pid);
        const parts = {};
        for (const [family, value] of Object.entries(after)) {
            const spent = value - (before[key][family] ?? 0);
            if (spent > 0)
                parts[family] = Math.round(spent / seconds * 10) / 10;
        }
        result[key] = {total: Math.round((sum(after) - sum(before[key])) / seconds * 10) / 10, fils: parts};
    }
    // La dernière note de dessin du chat (PACHA_TRACE) : images, temps de peinture.
    result.dessin = readText(`${OUT}/chat-cout.log`).split('\n').filter(line => line.includes('dessin à')).pop()?.replace(/^\[pacha\] /, '') ?? null;
    note(`coût — ${label} (pourcentage d'un cœur)`, result);
    METRICS[label] = result.chat.total;
    return result;
}

export async function run() {
    await settle();
    const monitors = Main.layoutManager.monitors.map(monitor => ({x: monitor.x, y: monitor.y, width: monitor.width, height: monitor.height}));
    note('écrans', monitors);
    const left = Math.min(...monitors.map(monitor => monitor.x));
    const right = Math.max(...monitors.map(monitor => monitor.x + monitor.width));
    GLib.mkdir_with_parents(config(), 0o700);
    // Éveillé tant qu'on ne le dit pas : il ne se recouche qu'au bout de 10 min de calme.
    GLib.file_set_contents(`${config()}/settings.json`, JSON.stringify({dozeMs: 600000}));
    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.setenv('PACHA_TRACE', '1', true);
    launcher.set_stderr_file_path(`${OUT}/chat-cout.log`);
    const cat = launcher.spawnv([BINARY]);
    try {
        await waitFor(() => catWindow() !== null, 15000, 'fenêtre du chat');
        await sleep(12000);
        const pid = Number(cat.get_identifier());
        const pids = {chat: pid, shell: Number(GLib.file_read_link('/proc/self')), xwayland: pidOf('Xwayland')};
        note('binaire mesuré', BINARY);
        // Le rendu graphique du chat : la carte (un /dev/dri ouvert, son pilote chargé) ou le logiciel.
        const fds = [];
        const fdDir = Gio.File.new_for_path(`/proc/${pid}/fd`).enumerate_children('standard::name', Gio.FileQueryInfoFlags.NONE, null);
        let fd;
        while ((fd = fdDir.next_file(null)) !== null) {
            try {
                const target = GLib.file_read_link(`/proc/${pid}/fd/${fd.get_name()}`);
                if (target.startsWith('/dev/dri'))
                    fds.push(target);
            } catch {}
        }
        const drivers = [...new Set(readText(`/proc/${pid}/maps`).split('\n').map(line => line.split(/\s+/).pop())
            .filter(path => /dri|gallium|llvm|radeon|amdgpu|swrast|zink/i.test(path ?? '')))];
        note('rendu graphique du chat', {dri: fds, bibliotheques: drivers});
        note('mémoire propre au départ (Mo)', memory(pid));

        await measure('repos éveillé, 30 s', pids, () => sleep(30000));
        await measure('une bulle montrée', pids, async () => {
            await command('essai');
            await sleep(6000);
        });
        await sleep(6000);
        await measure('une caresse de 6 s', pids, async () => {
            for (let stroke = 0; stroke < 4; stroke++) {
                await command('caresse');
                await sleep(1500);
            }
        });
        await sleep(4000);

        // Une partie : le point va et vient au ras du sol, d'un bord à l'autre, à 1300 points/s.
        const place = rectOf(catWindow());
        const floorY = place.y + place.height - 20;
        await moveTo(left + 200, floorY, 100);
        await command('jouer');
        await sleep(1500);
        const game = await measure('une partie de laser, 12 s de course', pids, async () => {
            const started = GLib.get_monotonic_time();
            let x = left + 200;
            let direction = 1;
            while (GLib.get_monotonic_time() - started < 12e6) {
                x += direction * 40;
                if (x >= right - 200 || x <= left + 200)
                    direction = -direction;
                await moveTo(x, floorY, 30);
            }
        });
        note('mémoire propre après la partie (Mo)', memory(pid));
        await button(Clutter.ButtonState.PRESSED);
        await button(Clutter.ButtonState.RELEASED);
        await sleep(3000);

        // Un transport : attrapé, promené 6 s, lâché.
        const now = rectOf(catWindow());
        const grip = {x: now.x + now.width * 0.42, y: now.y + now.height * 0.55};
        await moveTo(grip.x, grip.y, 200);
        await measure('un transport de 6 s', pids, async () => {
            await button(Clutter.ButtonState.PRESSED);
            await sleep(450);
            const started = GLib.get_monotonic_time();
            let step = 0;
            while (GLib.get_monotonic_time() - started < 6e6) {
                step++;
                await moveTo(grip.x - 300 + 250 * Math.sin(step / 15), grip.y - 250 + 60 * Math.cos(step / 9), 30);
            }
            await button(Clutter.ButtonState.RELEASED);
            await sleep(1200);
        });
        note('mémoire propre après le transport (Mo)', memory(pid));

        // Endormi.
        GLib.file_set_contents(`${config()}/settings.json`, JSON.stringify({dozeMs: 1000}));
        await sleep(6000);
        await measure('endormi, 30 s', pids, () => sleep(30000));
        note('mémoire propre à la fin (Mo)', memory(pid));
        check('les mesures sont faites', game.chat.total >= 0);
    } catch (error) {
        check(`la mesure va au bout (${error.message})`, false);
    }
    cat.send_signal(15);
    await sleep(500);
    finish();
}
