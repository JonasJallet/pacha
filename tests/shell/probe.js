// Scénario minimal : le Shell de test démarre, rend une image et s'arrête.
// Sert à vérifier le banc d'essai lui-même, sans le chat.
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {capture, check, finish, note, settle} from './lib.js';

export const METRICS = {};

export async function run() {
    await settle();
    const monitor = Main.layoutManager.primaryMonitor;
    note('monitor', `${monitor.width}x${monitor.height}`);
    check('un écran de test existe', monitor.width > 0);
    await capture('probe');
    finish();
}
