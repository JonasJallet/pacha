// Le minuteur unique de l'extension : celui du noyau (core/scheduler.js), branché
// sur l'horloge et les alarmes de GLib.
import GLib from 'gi://GLib';

import {Scheduler as CoreScheduler} from '../core/scheduler.js';

/** Heure courante en millisecondes. */
export function now() {
    return Math.floor(GLib.get_real_time() / 1000);
}

const CLOCK = {
    now,
    arm(delay, fire) {
        const ring = () => {
            fire();
            return GLib.SOURCE_REMOVE;
        };
        // Au-delà de dix secondes, la précision à la seconde suffit et coûte moins.
        return delay >= 10000
            ? GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, Math.ceil(delay / 1000), ring)
            : GLib.timeout_add(GLib.PRIORITY_DEFAULT, delay, ring);
    },
    disarm(source) {
        GLib.source_remove(source);
    },
};

export class Scheduler extends CoreScheduler {
    constructor(onError) {
        super(onError, CLOCK);
    }
}
