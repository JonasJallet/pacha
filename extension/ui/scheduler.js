import GLib from 'gi://GLib';

import {Scheduler as CoreScheduler} from '../core/scheduler.js';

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
