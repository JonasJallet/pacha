// Fausse plateforme, tout en mémoire, pour essayer le chef d'orchestre sans GNOME
// ni Node : disque, horloge, surveillances, processus et vue sont simulés, et le
// temps n'avance que quand l'essai le demande.
import {Scheduler} from '../../core/scheduler.js';
import {defer, readText} from './env.js';
import {T0} from './fixtures.js';

export const PATHS = {
    runtime: '/run/chat-meme',
    config: '/config/chat-meme',
    state: '/state/chat-meme',
    events: '/run/chat-meme/events',
    status: '/run/chat-meme/status',
    snapshot: '/run/chat-meme/state.json',
    health: '/run/chat-meme/health.json',
    overflow: '/run/chat-meme/overflow',
    marker: '/state/chat-meme/starting',
    stop: '/config/chat-meme/stop',
    prefs: '/config/chat-meme/prefs.json',
    userSettings: '/config/chat-meme/settings.json',
    portraits: '/config/chat-meme/portraits',
    registry: '/home/.claude/sessions',
    data: '/app/data',
    images: '/app/images',
};

const DATA = {
    settings: readText(import.meta.url, '../../data/settings.json'),
    languages: Object.fromEntries(['fr', 'en', 'ja'].map(code => [code, readText(import.meta.url, `../../data/langues/${code}.json`)])),
};

/** Laisse se vider toutes les promesses en attente (un tour complet de la boucle). */
export function settle() {
    return new Promise(resolve => defer(resolve));
}

function parentOf(path) {
    return path.slice(0, Math.max(1, path.lastIndexOf('/')));
}

class Cancelled extends Error {}

/**
 * @param {object} [options]
 * @param {boolean} [options.registry] - le dossier du registre des sessions existe
 * @param {boolean} [options.minimal] - hôte réduit à l'essentiel, comme un programme qui
 *     parle par messages : ni jeton d'annulation, ni rappel d'arrêt, et un « Ne pas
 *     déranger » qui répond par une promesse
 */
export function memoryPlatform({registry = true, minimal = false} = {}) {
    const files = new Map();
    const folders = new Set(['/']);
    const watchers = [];
    const alarms = [];
    const platform = {
        version: 'essai',
        paths: PATHS,
        time: T0,
        // La langue du système : le français, sauf essai qui en donne une autre.
        localeName: 'fr_FR.UTF-8',
        locale: () => platform.localeName,
        // La langue de départ que donne l'hôte (PACHA_LANGUE) : le français, pour que les essais
        // lisent leurs bulles en français ; sans elle, le défaut du produit (l'anglais).
        defaultLanguageName: 'fr',
        defaultLanguage: () => platform.defaultLanguageName,
        logs: [],
        warnings: [],
        failures: [],
        processes: new Map(),
        portraits: {},
        went: [],
        views: [],
        stops: 0,
        dnd: false,
        dndWatchers: [],
        /** Fonctions (opération, chemin) → vrai pour faire échouer cet accès au disque. */
        failing: [],
        reads: 0,

        now: () => platform.time,
        log: text => platform.logs.push(text),
        warn: text => platform.warnings.push(text),
        error: text => platform.failures.push(text),

        // ── disque ──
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
                    throw new Error(`dossier absent pour ${path}`);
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
                throw new Cancelled('annulé');
            if (platform.failing.some(rule => rule(operation, path)))
                throw new Error(`panne simulée : ${operation} ${path}`);
        },

        // ── horloge et minuteur ──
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
        /** Fait passer `duration` ms : chaque alarme sonne à son heure, promesses vidées entre deux. */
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

        // ── surveillances ──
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
        /** Signale un changement aux surveillances du dossier. */
        emit(folder, name, type) {
            for (const watcher of watchers.filter(other => other.active && other.folder === folder)) {
                if (type === 'gone')
                    watcher.active = false;
                watcher.onChange({name, type});
            }
        },
        /** Écrit un fichier et le signale comme écrit puis fermé. */
        drop(folder, name, content) {
            platform.put(`${folder}/${name}`, content);
            platform.emit(folder, name, 'written');
        },

        // ── système ──
        async processInfo(pid, cancel) {
            platform._access('processInfo', String(pid), cancel);
            return platform.processes.has(pid) ? platform.processes.get(pid) : {state: 'running', startTime: null, ppid: 1};
        },
        quiet: {
            get: () => platform.dnd,
            watch(callback) {
                platform.dndWatchers.push(callback);
                return () => {
                    platform.dndWatchers = platform.dndWatchers.filter(other => other !== callback);
                };
            },
        },
        setDnd(value) {
            platform.dnd = value;
            for (const callback of [...platform.dndWatchers])
                callback(value);
        },
        async goTo(line, settings) {
            platform.went.push({line, settings});
        },
        async findPortraits(cancel) {
            platform._access('findPortraits', PATHS.portraits, cancel);
            return platform.portraits;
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
                resetHome: () => view.calls.push('resetHome'),
                applySettings: settings => view.calls.push(['applySettings', settings]),
                applyPrefs: prefs => view.calls.push(['applyPrefs', prefs]),
                setPortraits: portraits => view.calls.push(['setPortraits', portraits]),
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
    platform.history = {
        entries: [],
        clears: 0,
        add: effect => platform.history.entries.push(effect),
        clear() {
            platform.history.clears++;
            platform.history.entries = [];
        },
    };
    if (minimal) {
        delete platform.createCancel;
        delete platform.isCancelled;
        delete platform.stopped;
        platform.quiet = {
            get: async () => platform.dnd,
            watch(callback) {
                platform.dndWatchers.push(callback);
            },
        };
    }
    platform.put(`${PATHS.data}/settings.json`, DATA.settings);
    for (const [code, content] of Object.entries(DATA.languages))
        platform.put(`${PATHS.data}/langues/${code}.json`, content);
    if (registry)
        platform.mkdir(PATHS.registry);
    return platform;
}
