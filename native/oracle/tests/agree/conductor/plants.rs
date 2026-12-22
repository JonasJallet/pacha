const PAUSE_WAITS_ONE_MORE: &str = r"
Conductor.prototype._pause = function (delay) {
    return new Promise(resolve => {
        this._scheduler.set(`pause:${++this._pauses}`, this._now() + 151, resolve);
    });
};
";

const PUMP_DURING_THE_REPLAY: &str = r"
(() => {
    const pump = Conductor.prototype.pump;
    Conductor.prototype.pump = function () {
        const replaying = this._replaying;
        this._replaying = false;
        try {
            return pump.call(this);
        } finally {
            this._replaying = replaying;
        }
    };
})();
";

const PROCESS_CHECKED_AT_ONCE: &str = r"
Conductor.prototype._checkProcess = function (pid) {
    try {
        const info = JSON.parse(__host('processInfo', JSON.stringify([pid])));
        if (!this._alive || !this._engine || !info)
            return;
        this._engine.processInfo(pid, info, this._now());
        this.pump();
    } catch (error) {
        this._onError(error);
    }
};
";

const NAMES_WRITTEN_AS_VERSION_TWO: &str = r"
Conductor.prototype._writeNames = function () {
    const names = Object.fromEntries([...this._names].map(([id, entry]) => [id, {name: entry.name, seenAt: entry.seenAt}]));
    this._files.writeText(this._paths.names, JSON.stringify({version: 2, names}))
        .catch(error => this._onError(error));
};
";

const BACKLOG_NEWEST_FIRST: &str = r"
Conductor.prototype._readBacklog = async function () {
    const entries = (await this._files.list(this._paths.events, this._cancel))
        .filter(entry => entry.name.endsWith('.json'))
        .sort((a, b) => a.mtime - b.mtime);
    if (!this._alive)
        return;
    for (const entry of entries.slice(0, Math.max(0, entries.length - 400)))
        this._files.remove(`${this._paths.events}/${entry.name}`).catch(() => {});
    for (const entry of entries.slice(-400).reverse())
        this._enqueue(`${this._paths.events}/${entry.name}`, entry.mtime);
    await this._chain;
};
";

const SEEN_COMMAND_IGNORED: &str = r"
Conductor.prototype._command = function (event) {
    const time = this._now();
    switch (event.command) {
    case 'test':
    case 'hello':
        this._engine.command(event.command, time);
        break;
    case 'dump':
        this._files.writeText(this._paths.health, JSON.stringify(this._healthReport(true)))
            .catch(error => this._onError(error));
        break;
    case 'pet':
        this._view.pet();
        break;
    case 'play':
        this._view.startPlay();
        break;
    case 'yarn':
        this._startYarn();
        break;
    case 'home':
        this._act({type: 'resetHome'});
        break;
    case 'quiet':
        this._setPreference('quiet', event.argument !== 'off');
        break;
    case 'discreet':
        this._setPreference('discreet', event.argument !== 'off');
        break;
    default:
        break;
    }
    this.pump();
};
";

const SICK_AT_SIX_ERRORS: &str = r"
Conductor.prototype._onError = function (error) {
    if (this._isCancelled(error))
        return;
    this._errors++;
    this._lastError = String(error?.message ?? error).slice(0, 300);
    if (this._errors <= 10)
        this._platform.warn(`[pacha] error ${this._errors}: ${this._lastError}\n${error?.stack ?? ''}`);
    if (!this._alive)
        return;
    if (this._errors === 6 && this._engine) {
        try {
            this._engine.setEnvironment({sick: true}, this._now());
            this._engine.command('sick', this._now());
            this.pump();
        } catch (failure) {
            this._platform.warn(`[pacha] ${failure.message}`);
        }
    } else if (this._errors >= 25) {
        this._platform.warn('[pacha] too many errors: the cat stops until the next start');
        this.stop();
    }
};
";

const ONE_DUE_TASK_PER_ROUND: &str = r"
Scheduler.prototype._run = function () {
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
        break;
    }
    this._arm();
};
";

pub(super) const PLANTS: &[(&str, &str)] = &[
    ("_pause waits 151 ms", PAUSE_WAITS_ONE_MORE),
    ("pump ignores _replaying", PUMP_DURING_THE_REPLAY),
    ("_checkProcess without a microtask", PROCESS_CHECKED_AT_ONCE),
    ("_writeNames writes version 2", NAMES_WRITTEN_AS_VERSION_TWO),
    ("_readBacklog plays the newest first", BACKLOG_NEWEST_FIRST),
    ("_command ignores seen", SEEN_COMMAND_IGNORED),
    (
        "_onError makes the cat sick at 6 errors",
        SICK_AT_SIX_ERRORS,
    ),
    (
        "Scheduler._run runs only the first due task",
        ONE_DUE_TASK_PER_ROUND,
    ),
];
