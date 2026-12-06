import {Scheduler} from '../../core/scheduler.js';
import {defer, readText} from './env.js';
import {T0} from './fixtures.js';

export const PATHS = {
    runtime: '/run/pacha',
    config: '/config/pacha',
    state: '/state/pacha',
    events: '/run/pacha/events',
    status: '/run/pacha/status',
    snapshot: '/run/pacha/state.json',
    health: '/run/pacha/health.json',
    overflow: '/run/pacha/overflow',
    marker: '/state/pacha/starting',
    stop: '/config/pacha/stop',
    prefs: '/config/pacha/prefs.json',
    names: '/state/pacha/names.json',
    userSettings: '/config/pacha/settings.json',
    registry: '/home/.claude/sessions',
    data: '/app/data',
};

const DATA = {
    settings: readText(import.meta.url, '../../data/settings.json'),
    languages: Object.fromEntries(['fr', 'en', 'ja'].map(code => [code, readText(import.meta.url, `../../data/languages/${code}.json`)])),
};

export function settle() {
    return new Promise(resolve => defer(resolve));
}

function parentOf(path) {
    return path.slice(0, Math.max(1, path.lastIndexOf('/')));
}

class Cancelled extends Error {}

export function memoryPlatform({registry = true, minimal = false} = {}) {
    const files = new Map();
    const folders = new Set(['/']);
    const watchers = [];
    const alarms = [];
    const platform = {
        version: 'test',
        paths: PATHS,
        time: T0,
        localeName: 'fr_FR.UTF-8',
        locale: () => platform.localeName,
        defaultLanguageName: 'fr',
        defaultLanguage: () => platform.defaultLanguageName,
        logs: [],
        warnings: [],
        failures: [],
        processes: new Map(),
        views: [],
        stops: 0,
        failing: [],
        reads: 0,

        now: () => platform.time,
        log: text => platform.logs.push(text),
        warn: text => platform.warnings.push(text),
        error: text => platform.failures.push(text),

        put(path, text, mtime = platform.time) {
            platform.mkdir(parentOf(path));
            files.set(path, {text: typeof text === 'string' ? text : JSON.stringify(text), mtime});
        },
        mkdir(path) {
            for (let folder = path; !folders.has(folder); folder = parentOf(folder))
                folders.add(folder);
        },
        rmdir(path) {
            folders.delete(path);
            for (const file of [...files.keys()]) {
                if (file.startsWith(`${path}/`))
                    files.delete(file);
            }
        },
        text: path => files.get(path)?.text ?? null,
        json: path => (files.has(path) ? JSON.parse(files.get(path).text) : null),
        has: path => files.has(path) || folders.has(path),
        files: {
            async kind(path, cancel) {
                platform._access('kind', path, cancel);
                if (folders.has(path))
                    return 'folder';
                return files.has(path) ? 'file' : null;
            },
            async ensureFolder(path) {
                platform._access('ensureFolder', path, null);
                platform.mkdir(path);
            },
            async readBounded(path, max, cancel) {
                platform._access('readBounded', path, cancel);
                platform.reads++;
                const file = files.get(path);
                return file ? file.text.slice(0, max) : null;
            },
            async readTail(path, max, cancel) {
                platform._access('readTail', path, cancel);
                const file = files.get(path);
                return file ? file.text.slice(-max) : null;
            },
            async writeText(path, text, cancel) {
                platform._access('writeText', path, cancel);
                if (!folders.has(parentOf(path)))
                    throw new Error(`missing folder for ${path}`);
                files.set(path, {text, mtime: platform.time});
            },
            async remove(path) {
                platform._access('remove', path, null);
                files.delete(path);
            },
            async list(path, cancel) {
                platform._access('list', path, cancel);
                const entries = [];
                for (const [file, {mtime}] of files) {
                    if (parentOf(file) === path)
                        entries.push({name: file.slice(path.length + 1), mtime});
                }
                for (const folder of folders) {
                    if (folder !== path && parentOf(folder) === path)
                        entries.push({name: folder.slice(path.length + 1), mtime: T0});
                }
                return entries;
            },
        },
        _access(operation, path, cancel) {
            if (cancel?.cancelled)
                throw new Cancelled('cancelled');
            if (platform.failing.some(rule => rule(operation, path)))
                throw new Error(`simulated failure: ${operation} ${path}`);
        },

        createScheduler: onError => new Scheduler(onError, {
            now: () => platform.time,
            arm(delay, fire) {
                const alarm = {at: platform.time + delay, fire, active: true};
                alarms.push(alarm);
                return alarm;
            },
            disarm(alarm) {
                alarm.active = false;
            },
        }),
        alarms: () => alarms.filter(alarm => alarm.active),
        async advance(duration) {
            const target = platform.time + duration;
            await settle();
            for (let guard = 0; guard < 2000; guard++) {
                const due = alarms.filter(alarm => alarm.active && alarm.at <= target).sort((a, b) => a.at - b.at)[0];
                if (!due)
                    break;
                due.active = false;
                platform.time = Math.max(platform.time, due.at);
                due.fire();
                await settle();
            }
            platform.time = target;
            await settle();
        },

        createCancel: () => ({
            cancelled: false,
            cancel() {
                this.cancelled = true;
            },
        }),
        isCancelled: error => error instanceof Cancelled,

        watch(folder, onChange) {
            const watcher = {
                folder, onChange, active: true,
                cancel() {
                    watcher.active = false;
                },
            };
            watchers.push(watcher);
            return watcher;
        },
        watched: () => watchers.filter(watcher => watcher.active).map(watcher => watcher.folder),
        emit(folder, name, type) {
            for (const watcher of watchers.filter(other => other.active && other.folder === folder)) {
                if (type === 'gone')
                    watcher.active = false;
                watcher.onChange({name, type});
            }
        },
        drop(folder, name, content) {
            platform.put(`${folder}/${name}`, content);
            platform.emit(folder, name, 'written');
        },

        async processInfo(pid, cancel) {
            platform._access('processInfo', String(pid), cancel);
            return platform.processes.has(pid) ? platform.processes.get(pid) : {state: 'running', startTime: null, ppid: 1};
        },
        createView(options) {
            const view = {
                options,
                updates: [],
                bubbles: [],
                hidden: [],
                calls: [],
                destroyed: false,
                animationSpent: 0,
                update: state => view.updates.push(state),
                showBubble: effect => view.bubbles.push(effect),
                hideBubble: id => view.hidden.push(id),
                pet: () => view.calls.push('pet'),
                startPlay: () => view.calls.push('startPlay'),
                startYarn: () => view.calls.push('startYarn'),
                resetHome: () => view.calls.push('resetHome'),
                applySettings: settings => view.calls.push(['applySettings', settings]),
                applyPrefs: prefs => view.calls.push(['applyPrefs', prefs]),
                destroy() {
                    view.destroyed = true;
                },
                last: () => view.updates[view.updates.length - 1],
            };
            platform.views.push(view);
            return view;
        },
        stopped() {
            platform.stops++;
        },
    };
    if (minimal) {
        delete platform.createCancel;
        delete platform.isCancelled;
        delete platform.stopped;
    }
    platform.put(`${PATHS.data}/settings.json`, DATA.settings);
    for (const [code, content] of Object.entries(DATA.languages))
        platform.put(`${PATHS.data}/languages/${code}.json`, content);
    if (registry)
        platform.mkdir(PATHS.registry);
    return platform;
}
