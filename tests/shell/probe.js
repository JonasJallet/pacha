import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {capture, check, finish, note, settle} from './lib.js';

export const METRICS = {};

export async function run() {
    await settle();
    const monitor = Main.layoutManager.primaryMonitor;
    note('monitor', `${monitor.width}x${monitor.height}`);
    check('a test screen exists', monitor.width > 0);
    await capture('probe');
    finish();
}
