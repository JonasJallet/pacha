import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {check, finish, note, settle} from './lib.js';

export const METRICS = {};

export async function run() {
    await settle();
    const monitors = Main.layoutManager.monitors.map(monitor => ({x: monitor.x, y: monitor.y, width: monitor.width, height: monitor.height}));
    note('écrans', monitors);
    check('deux écrans', monitors.length === 2, JSON.stringify(monitors));
    const sizes = monitors.map(monitor => `${monitor.width}x${monitor.height}`).sort();
    check('de 1280×720 et 1024×768', JSON.stringify(sizes) === JSON.stringify(['1024x768', '1280x720']), sizes.join(', '));
    finish();
}
