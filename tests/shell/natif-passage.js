// Le passage de chat-meme à Pacha, comme chez Jonas le 01/12/2026 : l'ancien chat tourne,
// Claude Code l'appelle sous l'ancien nom, puis Pacha est lancé. L'ancien s'arrête, un seul
// chat reste, les réglages sont repris et Claude Code est rebranché sur Pacha.
// Il faut un programme de l'ancien nom (0.3.x) :
//   CHAT_MEME_ANCIEN=/chemin/chat-meme-0.3.1 tests/shell/run.sh tests/shell/natif-passage.js \
//       --no-extension --x11=pacha --x11=chat-meme
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import {OUT, ROOT, check, finish, note, settle, sleep, waitFor} from './lib.js';

export const METRICS = {};

const BINARY = GLib.getenv('CHAT_MEME_BINARY') ?? `${ROOT}/natif/target/debug/pacha`;
const OLD = GLib.getenv('CHAT_MEME_ANCIEN');
const windows = pattern => global.get_window_actors().filter(actor => pattern.test(actor.meta_window.get_wm_class() ?? ''));
const readText = path => {
    try {
        return new TextDecoder().decode(GLib.file_get_contents(path)[1]);
    } catch {
        return '';
    }
};
const home = GLib.get_home_dir();
const configs = GLib.get_user_config_dir();
const EVENTS = ['SessionStart', 'UserPromptSubmit', 'PermissionRequest', 'Notification', 'Stop', 'StopFailure', 'SessionEnd'];

function launch(binary, log) {
    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.setenv('PACHA_TRACE', '1', true);
    launcher.setenv('CHAT_MEME_TRACE', '1', true);
    launcher.set_stderr_file_path(`${OUT}/${log}`);
    return launcher.spawnv([binary]);
}

export async function run() {
    await settle();
    if (!OLD || !GLib.file_test(OLD, GLib.FileTest.IS_EXECUTABLE)) {
        check('un programme de l\'ancien nom est donné (CHAT_MEME_ANCIEN)', false, String(OLD));
        finish();
        return;
    }
    // Branché sous l'ancien nom, comme le paquet 0.3 le laissait.
    const hooks = Object.fromEntries(EVENTS.map(event => [event, [{hooks: [{type: 'command', command: '\'/usr/bin/chat-meme\' hook', async: true}]}]]));
    hooks.PreToolUse = [{matcher: 'Bash', hooks: [{type: 'command', command: 'mon-script.sh'}]}];
    GLib.file_set_contents(`${home}/.claude/settings.json`, JSON.stringify({model: 'opus', hooks,
        statusLine: {type: 'command', command: '\'/usr/bin/chat-meme\' statusline'}}, null, 2));
    GLib.mkdir_with_parents(`${configs}/chat-meme`, 0o700);
    GLib.file_set_contents(`${configs}/chat-meme/statusline-original`, 'echo ma-barre');
    GLib.file_set_contents(`${configs}/chat-meme/prefs.json`, JSON.stringify({coat: 'roux', hookupAsked: true}));
    GLib.file_set_contents(`${configs}/chat-meme/settings.json`, JSON.stringify({life: 'fige'}));

    const old = launch(OLD, 'ancien.log');
    await waitFor(() => windows(/^chat-meme$/i).length > 0, 15000, 'ancien chat').catch(() => {});
    check('l\'ancien chat tourne', windows(/^chat-meme$/i).length > 0);
    await sleep(1500);

    const cat = launch(BINARY, 'pacha.log');
    await waitFor(() => windows(/^pacha$/i).length > 0, 15000, 'Pacha').catch(() => {});
    const stopped = await waitFor(() => windows(/^chat-meme$/i).length === 0, 10000, 'ancien arrêté').then(() => true, () => false);
    await sleep(1000);
    // Un seul programme, mais il peut avoir deux fenêtres : le chat et sa bulle.
    const pids = new Set(windows(/^pacha$/i).map(actor => actor.meta_window.get_pid()));
    check('Pacha lancé, l\'ancien chat s\'arrête : un seul chat reste', stopped && pids.size === 1 && old.get_if_exited(),
        `anciennes fenêtres : ${windows(/^chat-meme$/i).length}, programmes Pacha : ${pids.size}, ancien sorti : ${old.get_if_exited()}`);

    const settings = readText(`${home}/.claude/settings.json`);
    note('réglages de Claude Code après', settings);
    check('Claude Code n\'appelle plus l\'ancien nom', settings.length > 0 && !settings.includes('chat-meme'), settings.slice(0, 400));
    let parsed = null;
    try {
        parsed = JSON.parse(settings);
    } catch {}
    const ours = parsed ? EVENTS.every(event => parsed.hooks?.[event]?.some(group => group.hooks.some(hook => /pacha' hook$/.test(hook.command)))) : false;
    check('chaque événement appelle Pacha', ours);
    check('les scripts de Jonas restent', parsed?.hooks?.PreToolUse?.[0]?.hooks?.[0]?.command === 'mon-script.sh');
    check('la barre d\'état passe par Pacha', /pacha' statusline$/.test(parsed?.statusLine?.command ?? ''), parsed?.statusLine?.command);
    check('les réglages du chat sont repris', readText(`${configs}/pacha/prefs.json`).includes('"roux"') &&
        readText(`${configs}/pacha/statusline-original`) === 'echo ma-barre', readText(`${configs}/pacha/prefs.json`));
    note('trace de Pacha', readText(`${OUT}/pacha.log`).split('\n').filter(line => line.includes('passage')));

    cat.send_signal(15);
    old.send_signal(15);
    await waitFor(() => windows(/^(pacha|chat-meme)$/i).length === 0, 5000, 'arrêtés').catch(() => {});
    finish();
}
