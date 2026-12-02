// Scénario des fonctions : quota et contexte lus par la vraie enveloppe de barre
// d'état, jeu du laser, clics qui traversent, plein écran, vue d'ensemble, mode discret.
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as Scripting from 'resource:///org/gnome/shell/ui/scripting.js';

import {ROOT, capture, check, finish, note, settle, sleep, waitFor} from './lib.js';

export const METRICS = {};

const UUID = 'chat-meme@jonas.local';
const A = 'aaaaaaaa-0000-4000-8000-000000000001';
const B = 'bbbbbbbb-0000-4000-8000-000000000002';

const controller = () => Main.extensionManager.lookup(UUID)?.stateObj?._controller ?? null;

function pipe(script, payload) {
    const process = Gio.Subprocess.new([`${ROOT}/hooks/${script}`],
        Gio.SubprocessFlags.STDIN_PIPE | Gio.SubprocessFlags.STDOUT_SILENCE);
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

const fire = payload => pipe('event.sh', payload);
const statusLine = payload => pipe('statusline.sh', payload);

let pointer = null;
function device() {
    pointer ??= Clutter.get_default_backend().get_default_seat()
        .create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);
    return pointer;
}

async function moveTo(x, y) {
    device().notify_absolute_motion(GLib.get_monotonic_time(), x, y);
    await sleep(40);
}

async function press(button = Clutter.BUTTON_PRIMARY) {
    device().notify_button(GLib.get_monotonic_time(), button, Clutter.ButtonState.PRESSED);
    await sleep(60);
    device().notify_button(GLib.get_monotonic_time(), button, Clutter.ButtonState.RELEASED);
    await sleep(150);
}

function inside(actor, ancestor) {
    for (let current = actor; current; current = current.get_parent()) {
        if (current === ancestor)
            return true;
    }
    return false;
}

async function bubbleShown(view, label) {
    await waitFor(() => view._bubble?.actor.visible && view._bubble.actor.opacity === 255, 8000, label);
    await sleep(300);
    return view._bubble._title.text;
}

async function closeBubble(view) {
    controller().engine.action({type: 'bubbleClosed'}, Date.now());
    view.hideBubble(view._bubble?.id);
    controller()._pump();
    await sleep(500);
}

export async function run() {
    await settle();
    await waitFor(() => controller()?.view, 8000, 'chat prêt');
    const view = controller().view;
    const config = `${GLib.get_user_config_dir()}/chat-meme`;
    GLib.file_set_contents(`${config}/settings.json`, JSON.stringify({settleMs: 150, bubbleMs: 3500, gapMs: 300}));
    GLib.file_set_contents(`${config}/statusline-original`, 'cat >/dev/null');
    await bubbleShown(view, 'bulle de bienvenue');
    await closeBubble(view);
    await sleep(600);

    // ── quota et contexte, par la vraie enveloppe de la barre d'état ─────────
    const reset = Math.floor(Date.now() / 1000) + 3 * 3600;
    const bar = (context, quota) => ({
        session_id: A, session_name: 'Migration des factures',
        context_window: {used_percentage: context},
        rate_limits: {five_hour: {used_percentage: quota, resets_at: reset}, seven_day: {used_percentage: 56, resets_at: reset + 86400}},
        cost: {total_cost_usd: 1.2},
    });
    await fire({session_id: A, cwd: '/home/jonas/Dev/test', hook_event_name: 'UserPromptSubmit', prompt: 'x'});
    await statusLine(bar(60, 40));
    await sleep(2200);
    check('la barre d\'état donne le contexte de la session', controller().engine.view(Date.now()).sessions[0]?.contextPct === 60,
        JSON.stringify(controller().engine.view(Date.now()).sessions[0] ?? null));
    check('le nom de session de la barre d\'état sert de titre', controller().engine.view(Date.now()).sessions[0]?.name === 'Migration des factures');
    await statusLine(bar(72, 51));
    await fire({session_id: A, cwd: '/home/jonas/Dev/test', hook_event_name: 'UserPromptSubmit', prompt: 'y'});
    const quotaText = await bubbleShown(view, 'bulle de quota');
    check('franchir 50 % du quota de 5 h produit une bulle', /quota de 5 h est à 51 %/.test(quotaText), quotaText);
    await capture('20-quota');
    await closeBubble(view);
    const contextText = await bubbleShown(view, 'bulle de contexte');
    check('franchir 70 % de contexte produit une bulle', /contexte de Migration des factures est plein à 72 %/.test(contextText), contextText);
    await capture('21-contexte');
    await closeBubble(view);

    // ── le tableau montre quota et contexte ──────────────────────────────────
    const [buttonX, buttonY] = view._button.get_transformed_position();
    const [buttonWidth, buttonHeight] = view._button.get_transformed_size();
    await moveTo(buttonX + buttonWidth / 2, buttonY + Math.min(10, buttonHeight / 2));
    await sleep(500);
    check('survoler les oreilles fait lever les yeux au chat', view._pose === 'peek', view._pose);
    await press();
    await waitFor(() => view._menu?.isOpen, 4000, 'tableau ouvert');
    await sleep(1900);
    const labels = view._menu._menu._getMenuItems().map(item => {
        const texts = [];
        for (const child of item.actor?.get_children?.() ?? item.get_children())
            child.text && texts.push(child.text);
        return texts.join(' | ');
    });
    note('tableau', labels);
    check('le tableau donne le quota', labels.some(text => /5 h : 51 %/.test(text) && /7 j : 56 %/.test(text)), labels.join(' // '));
    check('le tableau donne le contexte de la session', labels.some(text => /contexte 72 %/.test(text)));
    await capture('22-tableau');
    view._menu.close();
    await sleep(500);

    // ── les clics traversent partout sauf sur la tête ────────────────────────
    const monitor = Main.layoutManager.primaryMonitor;
    const far = global.stage.get_actor_at_pos(Clutter.PickMode.REACTIVE, monitor.width / 2, monitor.height / 2);
    check('au milieu de l\'écran, un clic ne touche pas le chat', !inside(far, view._root), far?.constructor.name);
    const beside = global.stage.get_actor_at_pos(Clutter.PickMode.REACTIVE, view._box.x - 30, monitor.height - 20);
    check('juste à côté du chat, un clic ne le touche pas', !inside(beside, view._root), beside?.constructor.name);
    await moveTo(10, 200);
    await sleep(600);
    check('au repos, seules les oreilles dépassent', view._pose === 'hidden', view._pose);
    const [, headY] = view._button.get_transformed_position();
    const above = global.stage.get_actor_at_pos(Clutter.PickMode.REACTIVE, view._box.x + view._size / 2, headY - 30);
    check('au-dessus des oreilles, un clic ne touche pas le chat', !inside(above, view._root), above?.constructor.name);
    const ears = global.stage.get_actor_at_pos(Clutter.PickMode.REACTIVE, view._box.x + view._size / 2, monitor.height - 8);
    check('sur les oreilles, un clic touche le chat', ears === view._button, ears?.constructor.name);

    // ── jeu du laser ─────────────────────────────────────────────────────────
    const homeBefore = view._box.x;
    view.startPlay();
    await sleep(500);
    check('le jeu démarre et le chat sort', view.playing && view._pose === 'up', `${view.playing} ${view._pose}`);
    for (let x = monitor.width - 200; x > 420; x -= 40)
        await moveTo(x, monitor.height - 70);
    await sleep(700);
    const moved = view._box.x + view._box.translation_x;
    check('le chat suit le point rouge', moved < homeBefore - 200, `de ${homeBefore} à ${Math.round(moved)}`);
    await capture('23-laser');
    for (let step = 0; step < 14; step++)
        await moveTo(moved + view._size / 2 + (step % 2 ? 12 : -12), monitor.height - 40);
    await sleep(900);
    check('le chat attrape le point quand il passe à sa portée', view._play._catches >= 1, view._play._catches);
    await press();
    await sleep(600);
    check('un clic arrête le jeu', !view.playing);
    check('le chat reste où le jeu l\'a mené', Math.abs(view._box.x - moved) < 60 && view.moved, `${view._box.x} contre ${Math.round(moved)}`);
    await sleep(600);
    const [, prefsBytes] = GLib.file_get_contents(`${config}/prefs.json`);
    // La place : {screen, fraction} depuis le 01/12/2026 (l'extension n'a qu'un écran : screen nul).
    const home = JSON.parse(new TextDecoder().decode(prefsBytes)).home;
    check('la nouvelle place est gardée sur disque', typeof home?.fraction === 'number' && home.screen === null, JSON.stringify(home));
    // Pas de score à la fin d'une partie (demande de Jonas du 28/11/2026).
    await sleep(2000);
    check('pas de bulle de score à la fin du jeu', !(view._bubble?.actor.visible ?? false), view._bubble?._title.text ?? '');
    await capture('24-fin-du-jeu');

    // ── mode discret, demandé par un fichier de commande ─────────────────────
    // Une bulle qui cite une session est à l'écran, et l'historique en garde d'autres.
    await fire({session_id: B, cwd: '/home/jonas/Dev/game', hook_event_name: 'Stop', last_assistant_message: 'Le mot de passe est changé.'});
    await bubbleShown(view, 'bulle avant le mode discret');
    check('avant le mode discret, la bulle cite la session', view._bubble._quote.visible);
    check('avant le mode discret, l\'historique des notifications existe', controller()._source !== null);
    const events = `${GLib.get_user_runtime_dir()}/chat-meme/events`;
    GLib.file_set_contents(`${events}/commande-1.json`, JSON.stringify({chat_meme: 'discreet', argument: 'on'}));
    await waitFor(() => controller().engine.view(Date.now()).discreet, 4000, 'mode discret actif');
    await sleep(500);
    check('activer le mode discret retire la bulle affichée', !view._bubble.actor.visible || view._bubble.actor.opacity < 255);
    check('activer le mode discret vide l\'historique des notifications', controller()._source === null);
    await fire({session_id: B, cwd: '/home/jonas/Dev/game', hook_event_name: 'PermissionRequest', tool_name: 'Bash', tool_input: {command: 'dotnet publish --secret'}});
    const discreetText = await bubbleShown(view, 'bulle en mode discret');
    check('en mode discret, la bulle ne cite rien de la session', !view._bubble._quote.visible && !/secret/.test(discreetText), discreetText);
    await capture('25-discret');
    await closeBubble(view);

    // ── vue d'ensemble et plein écran ────────────────────────────────────────
    Main.overview.show();
    await waitFor(() => Main.overview.visible, 4000, 'vue d\'ensemble ouverte');
    await sleep(400);
    check('pendant la vue d\'ensemble, le chat est caché', !view._layer.visible);
    Main.overview.hide();
    await waitFor(() => !Main.overview.visible, 4000, 'vue d\'ensemble fermée');
    await sleep(400);
    check('après la vue d\'ensemble, le chat revient', view._layer.visible);

    await Scripting.createTestWindow({width: 640, height: 480});
    await Scripting.waitTestWindows();
    await sleep(500);
    const window = global.get_window_actors().map(actor => actor.meta_window).find(candidate => candidate);
    if (window) {
        window.make_fullscreen();
        await sleep(1200);
        check('quand une fenêtre passe en plein écran, le chat disparaît', !view._root.visible);
        window.unmake_fullscreen();
        await sleep(1200);
        check('à la sortie du plein écran, le chat revient', view._root.visible);
    } else {
        note('pleinEcran', 'aucune fenêtre de test disponible');
    }
    await Scripting.destroyTestWindows();

    // ── portraits relus à chaud ──────────────────────────────────────────────
    const portraits = `${config}/portraits`;
    GLib.mkdir_with_parents(portraits, 0o700);
    await sleep(1200);
    Gio.File.new_for_path(`${Main.extensionManager.lookup(UUID).path}/images/malade.png`)
        .copy(Gio.File.new_for_path(`${portraits}/calme.png`), Gio.FileCopyFlags.OVERWRITE, null, null);
    await waitFor(() => view._image?.startsWith(`${portraits}/calme.png`), 5000, 'portrait déposé pris en compte');
    check('un portrait déposé dans le dossier est pris sans rouvrir la session', view._image.startsWith(`${portraits}/calme.png`));
    const firstImage = view._image;
    await sleep(1100);
    // L'image de remplacement est préparée à côté, avec exactement la même date que la
    // première (une copie garde souvent la date d'origine), puis glissée à sa place :
    // seul son contenu dit qu'elle a changé.
    const dated = 'time::modified,time::modified-usec';
    const firstDate = Gio.File.new_for_path(`${portraits}/calme.png`).query_info(dated, Gio.FileQueryInfoFlags.NONE, null);
    const replacement = Gio.File.new_for_path(`${config}/remplacement.png`);
    Gio.File.new_for_path(`${Main.extensionManager.lookup(UUID).path}/images/poli.png`)
        .copy(replacement, Gio.FileCopyFlags.OVERWRITE, null, null);
    replacement.set_attribute_uint64('time::modified', firstDate.get_attribute_uint64('time::modified'), Gio.FileQueryInfoFlags.NONE, null);
    replacement.set_attribute_uint32('time::modified-usec', firstDate.get_attribute_uint32('time::modified-usec'), Gio.FileQueryInfoFlags.NONE, null);
    replacement.move(Gio.File.new_for_path(`${portraits}/calme.png`), Gio.FileCopyFlags.OVERWRITE, null, null);
    const sameDate = Gio.File.new_for_path(`${portraits}/calme.png`).query_info(dated, Gio.FileQueryInfoFlags.NONE, null);
    check('l\'image de remplacement porte la même date que la première',
        sameDate.get_attribute_uint64('time::modified') === firstDate.get_attribute_uint64('time::modified') &&
        sameDate.get_attribute_uint32('time::modified-usec') === firstDate.get_attribute_uint32('time::modified-usec'));
    await waitFor(() => view._image !== firstImage, 5000, 'portrait remplacé pris en compte');
    check('un portrait remplacé sous le même nom est repris', view._image !== firstImage && view._image.startsWith(`${portraits}/calme.png`));
    Gio.File.new_for_path(`${portraits}/calme.png`).delete(null);
    Gio.File.new_for_path(portraits).delete(null);
    await sleep(1500);
    check('le dossier des portraits supprimé, sa surveillance est retirée', controller()._portraitsMonitor === null);
    check('sans portrait de Jonas, le chat reprend celui livré', view._image.endsWith('/images/poli.png'), view._image);

    check('aucune erreur dans le chat', controller()._errors === 0, controller()._lastError ?? '');
    finish();
}
