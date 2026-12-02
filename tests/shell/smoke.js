// Scénario principal : le chat apparaît, parle quand une session demande une
// permission, réagit aux clics, ouvre son tableau, se laisse caresser.
// Les événements passent par le vrai script hooks/event.sh.
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {ROOT, capture, check, finish, note, settle, sleep, waitFor} from './lib.js';

export const METRICS = {};

const UUID = 'chat-meme@jonas.local';
const A = 'aaaaaaaa-0000-4000-8000-000000000001';
const B = 'bbbbbbbb-0000-4000-8000-000000000002';
const GHOST = 'cccccccc-0000-4000-8000-000000000003';

function controller() {
    return Main.extensionManager.lookup(UUID)?.stateObj?._controller ?? null;
}

function write(path, value) {
    GLib.mkdir_with_parents(GLib.path_get_dirname(path), 0o700);
    GLib.file_set_contents(path, typeof value === 'string' ? value : JSON.stringify(value));
}

/** Envoie un événement de session par le vrai script de dépôt. */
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
async function click(actor, button = Clutter.BUTTON_PRIMARY) {
    pointer ??= Clutter.get_default_backend().get_default_seat()
        .create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);
    const [x, y] = actor.get_transformed_position();
    const [width, height] = actor.get_transformed_size();
    pointer.notify_absolute_motion(GLib.get_monotonic_time(), x + width / 2, y + height / 2);
    await sleep(150);
    pointer.notify_button(GLib.get_monotonic_time(), button, Clutter.ButtonState.PRESSED);
    await sleep(60);
    pointer.notify_button(GLib.get_monotonic_time(), button, Clutter.ButtonState.RELEASED);
    await sleep(150);
}

export async function run() {
    await settle();
    const extension = Main.extensionManager.lookup(UUID);
    check('l\'extension est chargée sans erreur', extension && !extension.error, extension?.error ?? 'absente');
    await waitFor(() => controller()?.view, 8000, 'le chat est construit');
    const view = controller().view;
    // Premier démarrage de la session : le chat dit bonjour, puis va se cacher.
    await waitFor(() => view._bubble?.actor.visible && view._bubble.actor.opacity === 255, 5000, 'bulle de bienvenue');
    const bubble = view._bubble.actor;
    await sleep(500);
    check('au premier démarrage, le chat dit bonjour', view._bubble._title.text.startsWith('Bonjour'), view._bubble._title.text);
    await capture('00-bonjour');
    await click(view._bubble._box);
    await waitFor(() => !bubble.visible, 4000, 'bulle de bienvenue fermée');
    await sleep(600);
    check('au repos, le chat est caché sous le bord', view._pose === 'hidden', view._pose);
    await capture('01-repos');

    // Réglages plus vifs pour l'essai : relus à chaud par le chat.
    write(`${GLib.get_user_config_dir()}/chat-meme/settings.json`, {settleMs: 150, bubbleMs: 5000, gapMs: 300});
    await sleep(1000);
    check('les réglages sont relus à chaud', controller()._settings.settleMs === 150, controller()._settings.settleMs);

    // Deux sessions dans le registre : la nôtre (un vrai processus) et une fiche fantôme.
    const self = new Gio.Credentials().get_unix_pid();
    const [, stat] = GLib.file_get_contents(`/proc/${self}/stat`);
    const startTime = new TextDecoder().decode(stat).split(') ')[1].split(' ')[19];
    const registry = `${GLib.get_home_dir()}/.claude/sessions`;
    write(`${registry}/${self}.json`, {
        pid: self, sessionId: A, cwd: '/home/jonas/Dev/test', name: 'test-71', nameSource: 'derived',
        status: 'busy', statusUpdatedAt: Date.now(), procStart: startTime, kind: 'interactive',
    });
    write(`${registry}/3999999.json`, {
        pid: 3999999, sessionId: GHOST, cwd: '/tmp/fantome', name: 'fantome-00', nameSource: 'derived',
        status: 'idle', statusUpdatedAt: Date.now() - 3600000, procStart: '1', kind: 'interactive',
    });
    await waitFor(() => controller().engine.view(Date.now()).sessions.some(s => s.id === A), 5000, 'session A vue dans le registre');
    await sleep(600);
    const ids = controller().engine.view(Date.now()).sessions.map(s => s.id);
    check('la fiche fantôme (processus disparu) est écartée', !ids.includes(GHOST), ids.join(','));

    // Une demande de permission.
    await fire({session_id: A, cwd: '/home/jonas/Dev/test', hook_event_name: 'UserPromptSubmit', prompt: 'x', session_title: 'Migration des factures'});
    await fire({session_id: A, cwd: '/home/jonas/Dev/test', hook_event_name: 'PermissionRequest', tool_name: 'Bash', tool_input: {command: 'npm run build'}});
    await waitFor(() => bubble.visible && bubble.opacity === 255, 5000, 'bulle de permission');
    await sleep(700);
    check('la bulle nomme la session par son titre', view._bubble._title.text.includes('Migration des factures'), view._bubble._title.text);
    check('la bulle cite la commande', view._bubble._quote.text === '« Bash : npm run build »', view._bubble._quote.text);
    check('le chat est sorti', view._pose === 'up', view._pose);
    check('la pastille compte une session', view._badge.visible && view._badge.text === '1', view._badge.text);
    await capture('02-permission');

    // Clic sur « Vu ».
    const seen = view._bubble._actions.get_first_child();
    await click(seen);
    await waitFor(() => !bubble.visible, 4000, 'bulle fermée par « Vu »');
    check('après « Vu », plus de pastille', !view._badge.visible);
    check('après « Vu », le chat retourne se cacher', view._pose === 'hidden', view._pose);

    // Une fin de tour dans une autre session, non suivie par le registre.
    await fire({session_id: B, cwd: '/home/jonas/Dev/game', hook_event_name: 'Stop', last_assistant_message: 'J\'ai corrigé le shader.\n\nTout compile.', background_tasks: []});
    await waitFor(() => bubble.visible && bubble.opacity === 255, 5000, 'bulle de fin de tour');
    await sleep(700);
    check('la fin de tour cite la dernière phrase', view._bubble._quote.text === '« Tout compile. »', view._bubble._quote.text);
    await capture('03-fin-de-tour');
    await click(view._bubble._box);
    await waitFor(() => !bubble.visible, 4000, 'bulle fermée au clic');
    await sleep(600);
    check('une session finie non vue laisse le chat au guet', view._pose === 'peek', view._pose);
    await capture('03b-guet');

    // Le tableau au clic sur la tête.
    await sleep(500);
    await click(view._button);
    await waitFor(() => view._menu?.isOpen, 4000, 'tableau ouvert');
    await sleep(900);
    check('le tableau liste les deux sessions', view._menu._menu._getMenuItems().length >= 6);
    await capture('04-tableau');
    // Clic sur la ligne de la session qui a fini : le menu doit se fermer et rendre le clavier.
    const line = view._menu._menu._getMenuItems().find(item => item.label?.text?.includes('game'));
    check('la session finie a sa ligne dans le tableau', !!line);
    await click(line);
    await waitFor(() => !view._menu.isOpen, 4000, 'tableau fermé par le clic sur une ligne');
    await sleep(400);
    check('après le clic sur sa ligne, la session est marquée vue', controller().engine.view(Date.now()).badge === null,
        JSON.stringify(controller().engine.view(Date.now()).badge));
    check('après le clic, le Shell a rendu le clavier et la souris', Main.actionMode === 1, Main.actionMode);

    // Une caresse (molette sur la tête) : plus de mot doux depuis le 28/11/2026, à la
    // demande de Jonas ; le chat ronronne sans bulle.
    await sleep(600);
    view.pet();
    await sleep(2500);
    check('une caresse ne fait apparaître aucune bulle', !(bubble.visible && bubble.opacity === 255));
    await capture('05-caresse');

    check('aucune erreur dans le chat', controller()._errors === 0, controller()._lastError ?? '');
    note('animationSpentMs', view.animationSpent);
    note('timerWakeups', controller()._scheduler.wakeups);
    finish();
}
