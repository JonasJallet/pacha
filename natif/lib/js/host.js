import {Conductor} from './core/conductor.js';
import {Director} from './core/director.js';
import {Scheduler} from './core/scheduler.js';
import {wellFormed} from './core/text.js';

const tidy = (key, value) => typeof value === 'string' ? wellFormed(value) : value;

function call(operation, ...args) {
    return JSON.parse(__host(operation, JSON.stringify(args, tidy)));
}

function later(operation, ...args) {
    return new Promise(resolve => resolve(call(operation, ...args)));
}

const alarms = new Map();
const watches = new Map();
let serial = 0;
let conductor = null;

const clock = {
    now: () => call('now'),
    arm(delay, fire) {
        const id = ++serial;
        alarms.set(id, fire);
        call('arm', id, delay);
        return id;
    },
    disarm(id) {
        if (alarms.delete(id))
            call('disarm', id);
    },
};

let director = null;
let directorAlarm = null;
let directorDue = null;

function stage(at) {
    if (!director)
        return;
    const commands = director.drain();
    if (commands.length > 0)
        call('cat', commands);
    const next = director.nextDeadline();
    if (next === directorDue)
        return;
    if (directorAlarm !== null)
        clock.disarm(directorAlarm);
    directorAlarm = null;
    directorDue = next;
    if (next === null)
        return;
    directorAlarm = clock.arm(Math.max(0, next - at), () => {
        directorAlarm = null;
        directorDue = null;
        const time = clock.now();
        director?.tick(time);
        stage(time);
    });
}

function direct(act) {
    if (!director)
        return;
    const at = clock.now();
    act(at);
    stage(at);
}

const view = {
    update(state) {
        call('view', 'update', state);
        direct(at => director.view(state, at));
    },
    showBubble(effect) {
        call('view', 'showBubble', effect);
        direct(at => director.bubble(effect, at));
    },
    hideBubble(id) {
        call('view', 'hideBubble', id);
        direct(at => director.bubbleGone(id, at));
    },
    pet() {
        direct(at => director.gesture('pet', at));
        conductor?.action({type: 'pet'});
    },
    startPlay: () => call('view', 'startPlay'),
    resetHome: () => call('view', 'resetHome'),
    applySettings(settings) {
        call('view', 'applySettings', settings);
        direct(at => director.configure(settings, at));
    },
    applyPrefs: prefs => call('view', 'applyPrefs', prefs),
    setPortraits() {},
    destroy() {
        if (directorAlarm !== null)
            clock.disarm(directorAlarm);
        directorAlarm = null;
        directorDue = null;
        director = null;
        call('view', 'destroy');
    },
};

function platform(paths, version) {
    const claudeSettings = `${paths.registry.replace(/[\\/]+[^\\/]+[\\/]*$/, '')}/settings.json`;
    return {
        version,
        now: clock.now,
        locale: () => call('locale'),
        defaultLanguage: () => call('defaultLanguage'),
        log: text => call('log', 'info', String(text)),
        warn: text => call('log', 'warn', String(text)),
        error: text => call('log', 'error', String(text)),
        paths,
        files: {
            kind: path => later('kind', path),
            ensureFolder: path => later('ensureFolder', path),
            readBounded: (path, max) => later('readBounded', path, max),
            readTail: (path, max) => later('readTail', path, max),
            writeText: (path, text) => later('writeText', path, text),
            remove: path => later('remove', path),
            list: path => later('list', path),
        },
        createScheduler: onError => new Scheduler(onError, clock),
        watch(folder, onChange) {
            const id = call('watch', folder);
            if (!id)
                throw new Error(`surveillance impossible de ${folder}`);
            watches.set(id, onChange);
            return {
                cancel() {
                    if (watches.delete(id))
                        call('unwatch', id);
                },
            };
        },
        processInfo: pid => later('processInfo', pid),
        setup: {
            status: () => later('setupStatus', claudeSettings),
            hookup: () => later('hookup', claudeSettings, paths.config),
        },
        quiet: {
            get: () => call('quiet') === true,
            watch() {},
        },
        history: {
            add: effect => later('history', effect),
            clear: () => later('historyClear'),
        },
        goTo: (line, settings) => later('goTo', line, settings?.terminalApp ?? null),
        findPortraits: () => Promise.resolve({}),
        createView(options) {
            call('view', 'create', {settings: options.settings, safe: options.safe, home: options.home, prefs: options.prefs});
            director = new Director({
                settings: options.settings, safe: options.safe === true,
                seed: Math.floor(clock.now()) % 4294967296,
            });
            return view;
        },
        stopped: () => call('stopped'),
    };
}

const entries = {
    start(paths, version) {
        conductor = new Conductor(platform(paths, version));
        conductor.start();
    },

    stop() {
        conductor?.stop();
        conductor = null;
    },

    fire(id) {
        const alarm = alarms.get(id);
        alarms.delete(id);
        alarm?.();
    },

    watchEvent(id, name, type) {
        const listener = watches.get(id);
        if (type === 'gone')
            watches.delete(id);
        listener?.({name, type});
    },

    action(gesture) {
        conductor?.action(gesture);
        if (gesture?.type === 'bubbleClosed' && gesture.id !== undefined)
            direct(at => director.bubbleGone(gesture.id, at));
    },

    gesture(type) {
        if (type === 'pet')
            view.pet();
        else
            direct(at => director.gesture(type, at));
    },

    play(on, field) {
        direct(at => director.play(on === true, at, field));
    },

    pointer(x, y) {
        direct(at => director.pointer(x, y ?? 0, at));
    },

    carry(on) {
        direct(at => director.carry(on === true, at));
    },

    probe() {
        if (!conductor)
            return {alive: false};
        return {
            alive: conductor.alive, errors: conductor.errors, lastError: conductor.lastError,
            safe: conductor.safe, health: conductor.health, alarms: alarms.size, watches: watches.size,
        };
    },
};

export function dispatch(name, json) {
    const entry = entries[name];
    if (!entry)
        throw new Error(`entrée inconnue : ${name}`);
    return JSON.stringify(entry(...JSON.parse(json)) ?? null);
}
