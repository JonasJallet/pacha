// Outil de diagnostic : mesure ce que coûte en mémoire la création puis la
// destruction répétée de chaque pièce du chat, pour localiser une fuite.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';
import System from 'system';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {ExtensionState} from 'resource:///org/gnome/shell/misc/extensionUtils.js';

import {finish, memory, note, settle, sleep, waitFor} from './lib.js';

export const METRICS = {};

const UUID = 'chat-meme@jonas.local';
const ROUNDS = 60;

async function settled() {
    for (let pass = 0; pass < 4; pass++) {
        System.gc();
        await sleep(150);
    }
    return memory().anon;
}

/** Rend le coût moyen d'un tour, en Ko. */
async function measure(label, once, rounds = ROUNDS) {
    for (let warm = 0; warm < 5; warm++)
        await once();
    const before = await settled();
    for (let round = 0; round < rounds; round++)
        await once();
    const after = await settled();
    const perRound = Math.round((after - before) / rounds * 10) / 10;
    note(label, perRound);
    return perRound;
}

export async function run() {
    await settle();
    const extension = Main.extensionManager.lookup(UUID);
    await waitFor(() => extension.stateObj?._controller?.view, 8000, 'chat prêt');
    const base = `file://${extension.path}`;
    const {CatView} = await import(`${base}/ui/cat.js`);
    const {Bubble} = await import(`${base}/ui/bubble.js`);
    const {TableMenu} = await import(`${base}/ui/menu.js`);
    const {Scheduler} = await import(`${base}/ui/scheduler.js`);
    const {Controller} = await import(`${base}/ui/controller.js`);
    const settings = JSON.parse(new TextDecoder().decode(GLib.file_get_contents(`${extension.path}/data/settings.json`)[1]));

    // Le chat de l'extension est arrêté pendant les mesures.
    Main.extensionManager.disableExtension(UUID);
    await waitFor(() => extension.state === ExtensionState.INACTIVE, 5000, 'extension arrêtée');
    await sleep(500);

    // Témoin : le Shell active et désactive l'extension, mais le chat ne fait rien
    // (fichier stop). Seul reste le travail du Shell : charger puis décharger la
    // feuille de style. Avec une pause entre les deux, le Shell redessine tout.
    const config = `${GLib.get_user_config_dir()}/chat-meme`;
    const shellRound = delay => async () => {
        Main.extensionManager.enableExtension(UUID);
        await waitFor(() => extension.state === ExtensionState.ACTIVE, 5000, 'relancée');
        await sleep(delay);
        Main.extensionManager.disableExtension(UUID);
        await waitFor(() => extension.state === ExtensionState.INACTIVE, 5000, 'arrêtée');
        await sleep(delay);
    };
    GLib.file_set_contents(`${config}/stop`, '');
    await measure('Shell seul, sans pause (1)', shellRound(0), 50);
    await measure('Shell seul, pause de 300 ms (1)', shellRound(300), 40);
    await measure('Shell seul, pause de 300 ms (2)', shellRound(300), 40);
    Gio.File.new_for_path(`${config}/stop`).delete(null);
    await measure('avec le chat, pause de 300 ms (1)', shellRound(300), 40);
    await measure('avec le chat, pause de 300 ms (2)', shellRound(300), 40);
    finish();
}
