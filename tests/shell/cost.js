import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {OUT, ROOT, check, finish, note, settle, sleep, waitFor} from './lib.js';

export const METRICS = {};

const BINARY = GLib.getenv('PACHA_BINARY') ?? `${ROOT}/native/target/debug/pacha`;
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

function memory(pid) {
    const kb = Number(/RssAnon:\s+(\d+)/.exec(readText(`/proc/${pid}/status`))?.[1] ?? 0);
    return Math.round(kb / 102.4) / 10;
}

async function measure(label, pids, run) {
    const before = Object.fromEntries(Object.entries(pids).map(([key, pid]) => [key, threads(pid)]));
    const started = GLib.get_monotonic_time();
    await run();
    const seconds = (GLib.get_monotonic_time() - started) / 1e6;
    const result = {seconds: Math.round(seconds * 10) / 10};
    for (const [key, pid] of Object.entries(pids)) {
        const after = threads(pid);
        const parts = {};
        for (const [family, value] of Object.entries(after)) {
            const spent = value - (before[key][family] ?? 0);
            if (spent > 0)
                parts[family] = Math.round(spent / seconds * 10) / 10;
        }
        result[key] = {total: Math.round((sum(after) - sum(before[key])) / seconds * 10) / 10, threads: parts};
    }
    result.drawing = readText(`${OUT}/cat-cost.log`).split('\n').filter(line => line.includes('drawing at')).pop()?.replace(/^\[pacha\] /, '') ?? null;
    note(`cost — ${label} (percentage of a core)`, result);
    METRICS[label] = result.cat.total;
    return result;
}

export async function run() {
    await settle();
    const monitors = Main.layoutManager.monitors.map(monitor => ({x: monitor.x, y: monitor.y, width: monitor.width, height: monitor.height}));
    note('screens', monitors);
    const left = Math.min(...monitors.map(monitor => monitor.x));
    const right = Math.max(...monitors.map(monitor => monitor.x + monitor.width));
    GLib.mkdir_with_parents(config(), 0o700);
    GLib.file_set_contents(`${config()}/settings.json`, JSON.stringify({dozeMs: 600000, yarnAwakeMs: 20000}));
    GLib.file_set_contents(`${config()}/prefs.json`, JSON.stringify({hookupAsked: true}));
    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.setenv('PACHA_TRACE', '1', true);
    launcher.set_stderr_file_path(`${OUT}/cat-cost.log`);
    const cat = launcher.spawnv([BINARY]);
    try {
        await waitFor(() => catWindow() !== null, 15000, 'cat window');
        await sleep(12000);
        const pid = Number(cat.get_identifier());
        const pids = {cat: pid, shell: Number(GLib.file_read_link('/proc/self')), xwayland: pidOf('Xwayland')};
        note('measured binary', BINARY);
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
        note('cat graphics rendering', {dri: fds, libraries: drivers});
        note('private memory at the start (MB)', memory(pid));

        await measure('awake idle, 30 s', pids, () => sleep(30000));
        await measure('a bubble shown', pids, async () => {
            await command('test');
            await sleep(6000);
        });
        await sleep(6000);
        await measure('6 s of petting', pids, async () => {
            for (let stroke = 0; stroke < 4; stroke++) {
                await command('pet');
                await sleep(1500);
            }
        });
        await sleep(4000);

        const place = rectOf(catWindow());
        const floorY = place.y + place.height - 20;
        await moveTo(left + 200, floorY, 100);
        await command('play');
        await sleep(1500);
        const game = await measure('a laser game, 12 s of running', pids, async () => {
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
        note('private memory after the game (MB)', memory(pid));
        await button(Clutter.ButtonState.PRESSED);
        await button(Clutter.ButtonState.RELEASED);
        await sleep(3000);

        const now = rectOf(catWindow());
        const grip = {x: now.x + now.width * 0.42, y: now.y + now.height * 0.55};
        await moveTo(grip.x, grip.y, 200);
        await measure('a 6 s carry', pids, async () => {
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
        note('private memory after the carry (MB)', memory(pid));

        await sleep(3000);
        const costLog = () => readText(`${OUT}/cat-cost.log`);
        await command('yarn');
        await waitFor(() => /yarn: started/.test(costLog()), 5000, 'yarn game').catch(() => {});
        await sleep(1000);
        await measure('a yarn game, 12 s', pids, () => sleep(12000));
        await waitFor(() => /cat: pose loaf/.test(costLog().split('yarn: started').slice(-1)[0]), 40000, 'yarn nap').catch(() => {});
        await sleep(2000);
        await measure('the yarn nap, 20 s', pids, () => sleep(20000));
        note('private memory after the yarn game (MB)', memory(pid));
        const napping = ours().find(actor => rectOf(actor).width > 100 && rectOf(actor).width < 260);
        if (napping) {
            const spot = rectOf(napping);
            await moveTo(spot.x + spot.width * 0.45, spot.y + spot.height * 0.7, 200);
            await button(Clutter.ButtonState.PRESSED);
            await button(Clutter.ButtonState.RELEASED);
        }
        await sleep(3000);

        GLib.file_set_contents(`${config()}/settings.json`, JSON.stringify({dozeMs: 1000}));
        await sleep(6000);
        await measure('asleep, 30 s', pids, () => sleep(30000));
        note('private memory at the end (MB)', memory(pid));
        check('the measurements are taken', game.cat.total >= 0);
    } catch (error) {
        check(`the measurement finishes (${error.message})`, false);
    }
    cat.send_signal(15);
    await sleep(500);
    finish();
}
