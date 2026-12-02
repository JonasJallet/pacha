export class Scheduler {
    constructor(onError, clock) {
        this._onError = onError;
        this._clock = clock;
        this._tasks = new Map();
        this._alarm = null;
        this._armedFor = Infinity;
        this.wakeups = 0;
    }

    set(key, time, callback) {
        this._tasks.set(key, {time, callback});
        this._arm();
    }

    clear(key) {
        if (this._tasks.delete(key))
            this._arm();
    }

    has(key) {
        return this._tasks.has(key);
    }

    destroy() {
        if (this._alarm !== null)
            this._clock.disarm(this._alarm);
        this._alarm = null;
        this._armedFor = Infinity;
        this._tasks.clear();
    }

    _arm() {
        let earliest = Infinity;
        for (const task of this._tasks.values())
            earliest = Math.min(earliest, task.time);
        if (this._alarm !== null && earliest === this._armedFor)
            return;
        if (this._alarm !== null) {
            this._clock.disarm(this._alarm);
            this._alarm = null;
        }
        this._armedFor = earliest;
        if (earliest === Infinity)
            return;
        this._alarm = this._clock.arm(Math.max(0, earliest - this._clock.now()), () => {
            this._alarm = null;
            this._armedFor = Infinity;
            this.wakeups++;
            this._run();
        });
    }

    _run() {
        const time = this._clock.now();
        for (const [key, task] of [...this._tasks]) {
            if (task.time > time || this._tasks.get(key) !== task)
                continue;
            this._tasks.delete(key);
            try {
                task.callback();
            } catch (error) {
                this._onError(error);
            }
        }
        this._arm();
    }
}
