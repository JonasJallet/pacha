import {Engine} from './engine.js';
import {lastAiTitle, parseHook, parseRegistry, parseStatus} from './reader.js';
import {mergePhrases, mergeSettings} from './settings.js';
import {FALLBACK_FORMAT, cleanFormat, fill, formatDuration} from './text.js';

const EVENT_MAX = 1048576;
const SMALL_MAX = 65536;
const TITLE_TAIL = 65536;
const SNAPSHOT_MAX = 1048576;
const BACKLOG_MAX = 400;
const COMMAND_MAX_AGE_MS = 15000;
const ERRORS_SICK = 5;
const ERRORS_STOP = 25;
const MARKER_MS = 10000;
const HOOK_CAP = 250000;
const RETRY_MS = 150;
const SESSION_ID = /^[0-9a-fA-F-]{8,64}$/;
const PREF_NAME = /^[a-z][a-z-]{0,31}$/;
const CLOSE_CHOICES = [5000, 10000, 20000, 30000, 60000, 120000, 180000];
const NAMES_KEPT_MS = 30 * 24 * 3600 * 1000;
const NICKNAME_MAX = 32;
const NAMES_VERSION = 1;
const NAMES_TOUCH_MS = 3600 * 1000;
const CONTROL = /[\u0000-\u001f\u007f]/;
const VIEW_PREFS = {coat: null, pattern: null, sound: true, volume: 50, closeMs: 10000, language: 'en'};

export const LANGUAGES = Object.freeze(['fr', 'en', 'ja']);
const SOURCE_LANGUAGE = 'fr';
const FALLBACK_HEALTH = {
    safe: 'safe mode', none: 'no event received', last: 'last event: {duration}',
    noRegistry: 'session registry not found', lost: 'events were lost while stopped',
    noErrors: 'no errors', errors: '{n} error(s)',
};
const FALLBACK_LANGUAGE = 'en';

export function systemLanguage(locale) {
    const code = typeof locale === 'string' ? locale.slice(0, 2).toLowerCase() : '';
    return LANGUAGES.includes(code) ? code : FALLBACK_LANGUAGE;
}

function validPref(key, value) {
    switch (key) {
    case 'coat':
    case 'pattern':
        return typeof value === 'string' && PREF_NAME.test(value);
    case 'sound':
        return typeof value === 'boolean';
    case 'volume':
        return Number.isInteger(value) && value >= 0 && value <= 100;
    case 'closeMs':
        return value === null || CLOSE_CHOICES.includes(value);
    case 'language':
        return value === 'auto' || LANGUAGES.includes(value);
    default:
        return false;
    }
}
function validNickname(value) {
    if (typeof value !== 'string')
        return null;
    const clean = value.trim();
    return [...clean].length <= NICKNAME_MAX && !CONTROL.test(clean) ? clean : null;
}

function keptNames(saved, now) {
    const kept = new Map();
    if (!isObject(saved) || saved.version !== NAMES_VERSION || !isObject(saved.names))
        return kept;
    for (const [id, entry] of Object.entries(saved.names)) {
        const name = isObject(entry) ? validNickname(entry.name) : null;
        const seenAt = entry?.seenAt;
        if (SESSION_ID.test(id) && name && typeof seenAt === 'number' && Number.isFinite(seenAt) && now - seenAt <= NAMES_KEPT_MS)
            kept.set(id, {name, seenAt});
    }
    return kept;
}

function validHome(value) {
    const fraction = number => typeof number === 'number' && Number.isFinite(number) && number >= 0 && number <= 1;
    if (fraction(value))
        return {screen: null, fraction: value};
    if (!isObject(value) || !fraction(value.fraction))
        return null;
    const screen = value.screen ?? null;
    if (screen !== null && (typeof screen !== 'string' || screen.length === 0 || screen.length > 64))
        return null;
    return {screen, fraction: value.fraction};
}
const REGISTRY_FILE = /^(\d+)\.json$/;
const CONFIG_FILES = ['settings.json', 'stop'];
const USER_LANGUAGE = /^language-[a-z]{2}\.json$/;

function isObject(value) {
    return value !== null && typeof value === 'object' && !Array.isArray(value);
}

function plain(value) {
    return value === undefined ? null : JSON.parse(JSON.stringify(value));
}

let markerQueue = Promise.resolve();

function queued(operation) {
    const result = markerQueue.then(operation, operation);
    markerQueue = result.catch(() => {});
    return result;
}

export class Conductor {
    constructor(platform) {
        this._platform = platform;
        this._paths = platform.paths;
        this._names = new Map();
        this._namesTouchedAt = 0;
        this._files = platform.files;
        this._alive = false;
        this._started = false;
        this._booted = false;
        this._released = true;
        this._view = null;
        this._engine = null;
        this._scheduler = null;
        this._settings = null;
        this._watches = [];
        this._errors = 0;
        this._lastError = null;
        this._safe = false;
        this._health = null;
        this._hooked = null;
        this._hooking = false;
    }

    get alive() {
        return this._alive;
    }

    get engine() {
        return this._engine;
    }

    get view() {
        return this._view;
    }

    get settings() {
        return this._settings;
    }

    get scheduler() {
        return this._scheduler;
    }

    get health() {
        return this._health;
    }

    get errors() {
        return this._errors;
    }

    get lastError() {
        return this._lastError;
    }

    get safe() {
        return this._safe;
    }

    get watches() {
        return this._watches;
    }

    start() {
        if (this._started)
            return;
        const platform = this._platform;
        this._started = true;
        this._alive = true;
        this._booted = false;
        this._released = false;
        this._cancel = platform.createCancel ? platform.createCancel() : null;
        this._scheduler = platform.createScheduler(error => this._onError(error));
        this._watches = [];
        this._chain = Promise.resolve();
        this._registryPending = new Set();
        this._replaying = false;
        this._errors = 0;
        this._lastError = null;
        this._spin = 0;
        this._pauses = 0;
        this._safe = false;
        this._manualQuiet = false;
        this._health = {
            startedAt: this._now(), lastEventAt: null, lastRegistryAt: null,
            events: 0, registry: 0, unreadable: 0, overflow: false, registryFound: true,
        };
        this._boot().catch(error => this._fatal(error));
    }

    stop() {
        const wasBooted = this._alive && this._booted;
        this._alive = false;
        this._cancel?.cancel();
        for (const watch of this._watches)
            this._quietly(() => watch.cancel());
        this._watches = [];
        this._scheduler?.destroy();
        if (wasBooted) {
            const marker = this._paths.marker;
            const files = this._files;
            queued(() => files.remove(marker)).catch(() => {});
            if (this._engine) {
                this._touchNames(this._engine.view(this._now()).sessions.map(line => line.id), false);
                this._files.writeText(this._paths.snapshot, JSON.stringify(this._engine.snapshot())).catch(() => {});
                this._files.writeText(this._paths.health, JSON.stringify(this._healthReport(false))).catch(() => {});
            }
        }
        if (this._view)
            this._quietly(() => this._view.destroy());
        this._view = null;
        this._engine = null;
        if (!this._released) {
            this._released = true;
            if (this._platform.stopped)
                this._quietly(() => this._platform.stopped());
        }
    }

    async _boot() {
        const paths = this._paths;
        const files = this._files;
        const cancel = this._cancel;

        const stopKind = await files.kind(paths.stop, cancel);
        if (!this._alive)
            return;
        if (stopKind !== null) {
            this._platform.log(`[pacha] stopped: the file ${paths.stop} exists`);
            this.stop();
            return;
        }
        this._firstRun = await files.kind(paths.runtime, cancel) === null;
        if (!this._alive)
            return;
        await Promise.all([paths.events, paths.status, paths.config, paths.state].map(folder => files.ensureFolder(folder)));
        if (!this._alive)
            return;

        const platform = this._platform;
        const [defaults, userSettings, prefs, saved, marker, registryKind, overflow, locale, startLanguage, names] =
            await Promise.all([
                this._readJson(`${paths.data}/settings.json`, SMALL_MAX),
                this._readJson(paths.userSettings, SMALL_MAX),
                this._readJson(paths.prefs, SMALL_MAX),
                this._readJson(paths.snapshot, SNAPSHOT_MAX),
                queued(() => files.readBounded(paths.marker, 64, null)),
                files.kind(paths.registry, cancel),
                files.kind(paths.overflow, cancel),
                platform.locale?.(),
                platform.defaultLanguage?.(),
                this._readJson(paths.names, SMALL_MAX),
            ]);
        if (!this._alive)
            return;
        this._systemLanguage = systemLanguage(locale);
        this._defaultLanguage = validPref('language', startLanguage) ? startLanguage : VIEW_PREFS.language;
        this._prefs = isObject(prefs) ? prefs : {};
        const language = await this._loadLanguage();
        if (!this._alive)
            return;
        if (!isObject(defaults) || language === null)
            throw new Error('unreadable cat data files');
        this._defaults = defaults;
        this._settings = mergeSettings(defaults, userSettings);
        this._health.registryFound = registryKind === 'folder';
        this._health.overflow = overflow !== null;
        if (overflow !== null)
            files.remove(paths.overflow).catch(() => {});

        this._safe = marker !== null;
        this._booted = true;
        queued(() => files.writeText(paths.marker, String(platform.now()))).catch(() => {});
        this._scheduler.set('marker', this._now() + MARKER_MS, () => {
            queued(() => files.remove(paths.marker)).catch(() => {});
        });
        if (this._safe)
            this._platform.warn('[pacha] safe mode: the previous start was interrupted');

        this._words = language;
        this._engine = new Engine({settings: this._settings, ...language});
        this._engine.restore(saved, this._now());
        this._names = keptNames(names, this._now());
        const namesPruned = names?.version === NAMES_VERSION && isObject(names.names) && Object.keys(names.names).length !== this._names.size;
        for (const [id, {name}] of this._names)
            this._engine.setNickname(id, name);
        this._engine.beginReplay();
        this._replaying = true;
        this._manualQuiet = this._prefs.quiet === true;
        this._engine.setEnvironment({
            discreet: this._prefs.discreet === true,
            quiet: this._manualQuiet,
            closeMs: this._viewPrefs().closeMs,
        }, this._now());

        this._view = platform.createView({
            settings: plain(this._settings),
            safe: this._safe,
            home: validHome(this._prefs.home),
            prefs: this._viewPrefs(),
            onAction: action => this.action(action),
            onError: error => this._onError(error),
            describeHealth: () => this._describeHealth(),
        });
        this._watchEvents();
        this._watchRegistry();
        this._watchConfig();
        await this._readBacklog();
        if (!this._alive)
            return;
        await this._scanRegistry();
        if (!this._alive)
            return;
        await this._chain;
        if (!this._alive)
            return;
        this._replaying = false;
        this._engine.endReplay(this._now());
        this._touchNames(this._engine.view(this._now()).sessions.map(line => line.id), namesPruned);
        if (this._firstRun && !this._safe)
            this._engine.command('hello', this._now());
        this.pump();
        await this._askHookup();
    }

    _now() {
        return this._platform.now();
    }

    _guard(callback) {
        return (...args) => {
            if (!this._alive)
                return undefined;
            try {
                return callback(...args);
            } catch (error) {
                this._onError(error);
                return undefined;
            }
        };
    }

    _quietly(operation) {
        this._call(operation, error => this._platform.warn(`[pacha] ${error?.message ?? error}`));
    }

    async _readJson(path, max) {
        const text = await this._files.readBounded(path, max, this._cancel);
        if (text === null)
            return null;
        try {
            return JSON.parse(text);
        } catch {
            return null;
        }
    }

    _isCancelled(error) {
        return this._platform.isCancelled ? this._platform.isCancelled(error) === true : false;
    }

    _call(operation, onFailure) {
        try {
            const result = operation();
            if (result && typeof result.then === 'function')
                result.then(null, onFailure);
        } catch (error) {
            onFailure(error);
        }
    }

    _onError(error) {
        if (this._isCancelled(error))
            return;
        this._errors++;
        this._lastError = String(error?.message ?? error).slice(0, 300);
        if (this._errors <= 10)
            this._platform.warn(`[pacha] error ${this._errors}: ${this._lastError}\n${error?.stack ?? ''}`);
        if (!this._alive)
            return;
        if (this._errors === ERRORS_SICK && this._engine) {
            try {
                this._engine.setEnvironment({sick: true}, this._now());
                this._engine.command('sick', this._now());
                this.pump();
            } catch (failure) {
                this._platform.warn(`[pacha] ${failure.message}`);
            }
        } else if (this._errors >= ERRORS_STOP) {
            this._platform.warn('[pacha] too many errors: the cat stops until the next start');
            this.stop();
        }
    }

    _fatal(error) {
        if (this._isCancelled(error))
            return;
        this._platform.error(`[pacha] cannot start: ${error?.message ?? error}\n${error?.stack ?? ''}`);
        this._lastError = String(error?.message ?? error).slice(0, 300);
        this.stop();
    }

    _watch(folder, callback) {
        let watch = null;
        watch = this._platform.watch(folder, this._guard(change => {
            if (change.type === 'gone') {
                this._unwatch(watch);
                return;
            }
            callback({name: change.name, type: change.type, path: `${folder}/${change.name}`});
        }));
        this._watches.push(watch);
        return watch;
    }

    _unwatch(watch) {
        if (!watch)
            return;
        watch.cancel();
        this._watches = this._watches.filter(other => other !== watch);
    }

    _pause(delay) {
        return new Promise(resolve => {
            this._scheduler.set(`pause:${++this._pauses}`, this._now() + delay, resolve);
        });
    }

    pump() {
        if (!this._alive || !this._engine || this._replaying)
            return;
        const time = this._now();
        for (const effect of this._engine.drainEffects())
            this._apply(effect);
        const next = this._engine.nextDeadline();
        if (next === null) {
            this._scheduler.clear('engine');
            this._spin = 0;
        } else {
            this._spin = next - time < 20 ? this._spin + 1 : 0;
            if (this._spin === 21)
                this._onError(new Error('deadlines too close together: engine slowed down'));
            this._scheduler.set('engine', this._spin > 20 ? time + 5000 : next, () => {
                if (!this._alive || !this._engine)
                    return;
                this._engine.tick(this._now());
                this.pump();
            });
        }
        this._view?.update({...this._engine.view(time), health: this._describeHealth()});
        if (!this._scheduler.has('save')) {
            this._scheduler.set('save', time + 2000, () => {
                if (this._engine) {
                    this._files.writeText(this._paths.snapshot, JSON.stringify(this._engine.snapshot()))
                        .catch(error => this._onError(error));
                    const now = this._now();
                    if (now - this._namesTouchedAt >= NAMES_TOUCH_MS)
                        this._touchNames(this._engine.view(now).sessions.map(line => line.id), false);
                }
            });
        }
    }

    _apply(effect) {
        switch (effect.type) {
        case 'bubble':
            this._view.showBubble(effect);
            break;
        case 'hideBubble':
            this._view.hideBubble(effect.id);
            break;
        case 'checkProcess':
            this._checkProcess(effect.pid);
            break;
        case 'reply':
            Promise.resolve()
                .then(() => this._platform.requests?.reply(effect.requestId, effect.body))
                .catch(error => this._onError(error));
            break;
        case 'readStatus':
            if (SESSION_ID.test(effect.sessionId)) {
                this._scheduler.set(`status:${effect.sessionId}`, this._now() + 1200,
                    () => this._readStatus(effect.sessionId));
            }
            break;
        case 'forget':
            this._touchNames([effect.sessionId], false);
            if (SESSION_ID.test(effect.sessionId)) {
                this._scheduler.clear(`status:${effect.sessionId}`);
                this._files.remove(`${this._paths.status}/${effect.sessionId}.json`).catch(error => this._onError(error));
            }
            break;
        default:
            break;
        }
    }

    _checkProcess(pid) {
        Promise.resolve().then(() => this._platform.processInfo(pid, this._cancel)).then(info => {
            if (!this._alive || !this._engine || !info)
                return;
            this._engine.processInfo(pid, info, this._now());
            this.pump();
        }).catch(error => this._onError(error));
    }

    _readStatus(sessionId) {
        this._files.readBounded(`${this._paths.status}/${sessionId}.json`, SMALL_MAX, this._cancel).then(text => {
            if (!this._alive || !this._engine || text === null)
                return;
            this._engine.statusInfo(parseStatus(text), this._now());
            this.pump();
        }).catch(error => this._onError(error));
    }

    _watchEvents() {
        this._watch(this._paths.events, change => {
            if (change.type === 'written')
                this._enqueue(change.path, null);
        });
    }

    _enqueue(path, mtime) {
        if (!path.endsWith('.json'))
            return;
        this._chain = this._chain.then(() => this._consume(path, mtime)).catch(error => this._onError(error));
    }

    async _consume(path, mtime) {
        if (!this._alive)
            return;
        let text = await this._files.readBounded(path, EVENT_MAX, this._cancel);
        if (!this._alive || !this._engine || text === null)
            return;
        let event = parseHook(text);
        if ((event === null || event.partial) && mtime === null && text.length < HOOK_CAP) {
            await this._pause(RETRY_MS);
            if (!this._alive || !this._engine)
                return;
            const again = await this._files.readBounded(path, EVENT_MAX, this._cancel);
            if (!this._alive || !this._engine)
                return;
            if (again !== null) {
                text = again;
                event = parseHook(text);
            }
        }
        this._files.remove(path).catch(error => this._onError(error));
        const time = this._now();
        this._health.lastEventAt = time;
        this._health.events++;
        if (!event) {
            this._health.unreadable++;
            return;
        }
        if (event.command) {
            if (mtime === null || time - mtime <= COMMAND_MAX_AGE_MS)
                this._command(event);
            return;
        }
        this._engine.hookEvent(event, mtime === null ? time : Math.min(mtime, time));
        this.pump();
    }

    async _readBacklog() {
        const entries = (await this._files.list(this._paths.events, this._cancel))
            .filter(entry => entry.name.endsWith('.json'))
            .sort((a, b) => a.mtime - b.mtime);
        if (!this._alive)
            return;
        for (const entry of entries.slice(0, Math.max(0, entries.length - BACKLOG_MAX)))
            this._files.remove(`${this._paths.events}/${entry.name}`).catch(() => {});
        for (const entry of entries.slice(-BACKLOG_MAX))
            this._enqueue(`${this._paths.events}/${entry.name}`, entry.mtime);
        await this._chain;
    }

    _command(event) {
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
        case 'seen':
            this._engine.action({type: 'seenAll'}, time);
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
    }

    _watchRegistry() {
        if (!this._health.registryFound)
            return;
        this._watch(this._paths.registry, change => {
            if (!REGISTRY_FILE.test(change.name))
                return;
            this._registryPending.add(change.name);
            this._scheduler.set('registry', this._now() + 120, () => {
                this._flushRegistry().catch(error => this._onError(error));
            });
        });
    }

    async _flushRegistry() {
        const names = [...this._registryPending];
        this._registryPending.clear();
        for (const name of names) {
            const text = await this._files.readBounded(`${this._paths.registry}/${name}`, SMALL_MAX, this._cancel);
            if (!this._alive || !this._engine)
                return;
            this._health.lastRegistryAt = this._now();
            this._health.registry++;
            if (text === null) {
                this._engine.registryGone(Number(REGISTRY_FILE.exec(name)[1]), this._now());
            } else {
                const record = parseRegistry(text);
                if (record) {
                    this._engine.registryRecord(record, this._now());
                    await this._readTitle(record);
                }
            }
        }
        this.pump();
    }

    async _readTitle(record) {
        if (typeof this._files.readTail !== 'function' || !record.cwd || !this._engine)
            return;
        const claude = this._paths.registry.replace(/[\\/]+[^\\/]+[\\/]*$/, '');
        const folder = record.cwd.replace(/[^A-Za-z0-9]/g, '-');
        try {
            const tail = await this._files.readTail(`${claude}/projects/${folder}/${record.sessionId}.jsonl`, TITLE_TAIL, this._cancel);
            const title = lastAiTitle(tail);
            if (title !== null && this._alive && this._engine)
                this._engine.sessionTitle(record.sessionId, title, this._now());
        } catch (error) {
            if (!this._platform.isCancelled?.(error))
                this._platform.warn(`[pacha] unreadable session title: ${error?.message ?? error}`);
        }
    }

    async _scanRegistry() {
        if (!this._health.registryFound)
            return;
        const entries = await this._files.list(this._paths.registry, this._cancel);
        const pids = [];
        for (const entry of entries.slice(0, 200)) {
            if (!REGISTRY_FILE.test(entry.name))
                continue;
            const text = await this._files.readBounded(`${this._paths.registry}/${entry.name}`, SMALL_MAX, this._cancel);
            if (!this._alive || !this._engine)
                return;
            const record = text === null ? null : parseRegistry(text);
            if (record) {
                this._engine.registryRecord(record, this._now());
                pids.push(record.pid);
                await this._readTitle(record);
            }
        }
        if (!this._alive || !this._engine)
            return;
        this._engine.registrySync(pids, this._now());
        this._health.lastRegistryAt = this._now();
    }

    _syncQuiet() {
        this._engine.setEnvironment({quiet: this._manualQuiet}, this._now());
    }

    _watchConfig() {
        const reload = () => this._scheduler.set('config', this._now() + 400, () => {
            this._reloadConfig().catch(error => this._onError(error));
        });
        this._watch(this._paths.config, change => {
            if (CONFIG_FILES.includes(change.name) || USER_LANGUAGE.test(change.name))
                reload();
        });
    }

    async _reloadConfig() {
        if (await this._files.kind(this._paths.stop, this._cancel) !== null) {
            if (this._alive) {
                this._platform.log('[pacha] stop requested by the stop file');
                this.stop();
            }
            return;
        }
        const [userSettings, language] = await Promise.all([
            this._readJson(this._paths.userSettings, SMALL_MAX),
            this._loadLanguage(),
        ]);
        if (!this._alive || !this._engine)
            return;
        this._settings = mergeSettings(this._defaults, userSettings);
        if (language !== null)
            this._words = language;
        this._engine.configure({settings: this._settings, ...(language ?? {})});
        this._view.applySettings(plain(this._settings));
        this.pump();
    }

    _viewPrefs() {
        const prefs = {};
        for (const [key, fallback] of Object.entries(VIEW_PREFS))
            prefs[key] = validPref(key, this._prefs[key]) ? this._prefs[key] : fallback;
        prefs.hooked = this._hooked;
        prefs.outdated = this._outdated === true;
        prefs.discreet = this._prefs.discreet === true;
        if (!validPref('language', this._prefs.language))
            prefs.language = this._defaultLanguage;
        prefs.languageShown = this._language();
        prefs.languageSystem = this._systemLanguage;
        return prefs;
    }

    _language() {
        const chosen = validPref('language', this._prefs.language) ? this._prefs.language : this._defaultLanguage;
        return chosen === 'auto' ? this._systemLanguage : chosen;
    }

    async _loadLanguage() {
        const code = this._language();
        const read = name => this._readJson(name, SMALL_MAX);
        const [source, shipped, personal] = await Promise.all([
            read(`${this._paths.data}/languages/${SOURCE_LANGUAGE}.json`),
            code === SOURCE_LANGUAGE ? null : read(`${this._paths.data}/languages/${code}.json`),
            read(`${this._paths.config}/language-${code}.json`),
        ]);
        if (!isObject(source) || !isObject(source.phrases))
            return null;
        const layers = [shipped, personal].filter(layer => isObject(layer));
        let phrases = source.phrases;
        let format = cleanFormat(source.format);
        for (const layer of layers) {
            phrases = mergePhrases(phrases, layer.phrases);
            format = {...format, ...cleanFormat(layer.format)};
        }
        return {phrases, format};
    }

    async _askHookup() {
        const setup = this._platform.setup;
        if (!setup)
            return;
        let status;
        try {
            status = await setup.status(this._cancel);
        } catch (error) {
            this._onError(error);
            return;
        }
        if (!this._alive)
            return;
        this._hooked = status === 'hooked' || status === 'outdated' ? true : status === 'unhooked' ? false : null;
        this._outdated = status === 'outdated';
        this._view.applyPrefs?.(this._viewPrefs());
        if (this._safe)
            return;
        if (status === 'outdated') {
            this._engine.command('hookupUpdate', this._now());
            this.pump();
        } else if (status === 'unhooked' && this._prefs.hookupAsked !== true) {
            this._engine.command('hookup', this._now());
            this.pump();
        }
    }

    async _hookup() {
        const setup = this._platform.setup;
        if (!setup || this._hooking)
            return;
        this._hooking = true;
        this._setPreference('hookupAsked', true);
        let result;
        try {
            result = await setup.hookup(this._cancel);
        } catch (error) {
            result = {ok: false, message: String(error?.message ?? error)};
        }
        this._hooking = false;
        if (!this._alive)
            return;
        const ok = result?.ok === true;
        const reason = String(result?.message ?? '').slice(0, 200);
        this._engine.command(ok ? 'hookupDone' : 'hookupFailed', this._now(), {reason: reason});
        if (ok) {
            this._hooked = true;
            this._outdated = false;
            this._view.applyPrefs?.(this._viewPrefs());
        }
        this.pump();
    }

    async _switchLanguage(value) {
        this._setPreference('language', value);
        const language = await this._loadLanguage();
        if (!this._alive || !this._engine)
            return;
        if (language !== null) {
            this._words = language;
            this._engine.configure(language);
        }
        this._view.applyPrefs?.(this._viewPrefs());
        this._engine.requestRefresh(this._now());
        this.pump();
    }

    _touchNames(ids, changed) {
        const now = this._now();
        this._namesTouchedAt = now;
        let dirty = changed;
        for (const id of ids) {
            const entry = this._names.get(id);
            if (entry && entry.seenAt !== now) {
                entry.seenAt = now;
                dirty = true;
            }
        }
        if (dirty)
            this._writeNames();
    }

    _writeNames() {
        const names = Object.fromEntries([...this._names].map(([id, entry]) => [id, {name: entry.name, seenAt: entry.seenAt}]));
        this._files.writeText(this._paths.names, JSON.stringify({version: NAMES_VERSION, names}))
            .catch(error => this._onError(error));
    }

    _rename(action, time) {
        const name = validNickname(action.name);
        if (typeof action.sessionId !== 'string' || !SESSION_ID.test(action.sessionId) || name === null)
            return;
        if (!this._engine.view(time).sessions.some(line => line.id === action.sessionId))
            return;
        if (name === '')
            this._names.delete(action.sessionId);
        else
            this._names.set(action.sessionId, {name, seenAt: time});
        this._engine.setNickname(action.sessionId, name);
        this._writeNames();
    }

    _setPreference(key, value) {
        this._prefs[key] = value;
        if (key === 'quiet') {
            this._manualQuiet = value === true;
            this._syncQuiet();
        } else if (key === 'discreet') {
            this._engine.setEnvironment({discreet: value === true}, this._now());
        }
        this._files.writeText(this._paths.prefs, JSON.stringify(this._prefs)).catch(error => this._onError(error));
    }

    action(action) {
        if (!this._alive || !this._engine)
            return;
        try {
            this._act(action);
            this.pump();
        } catch (error) {
            this._onError(error);
        }
    }

    _startYarn() {
        if (this._engine?.bubbleShown) {
            this._platform.log('[pacha] yarn refused: a bubble is waiting');
            return;
        }
        this._view?.startYarn?.();
    }

    _act(action) {
        const time = this._now();
        switch (action?.type) {
        case 'seen':
        case 'seenAll':
        case 'bubbleClosed':
        case 'bubbleHover':
        case 'pet':
        case 'decide':
        case 'answer':
            this._engine.action(action, time);
            break;
        case 'rename':
            this._rename(action, time);
            break;
        case 'quiet':
            this._setPreference(action.type, action.value);
            break;
        case 'discreet':
            if (typeof action.value === 'boolean') {
                this._setPreference('discreet', action.value);
                this._view.applyPrefs?.(this._viewPrefs());
            }
            break;
        case 'language':
            if (validPref('language', action.value))
                this._switchLanguage(action.value).catch(error => this._onError(error));
            break;
        case 'coat':
        case 'pattern':
        case 'sound':
        case 'volume':
        case 'closeMs':
            if (validPref(action.type, action.value)) {
                this._setPreference(action.type, action.value);
                if (action.type === 'closeMs')
                    this._engine.setEnvironment({closeMs: action.value}, time);
                this._view.applyPrefs?.(this._viewPrefs());
            }
            break;
        case 'play':
            this._view.startPlay();
            break;
        case 'yarn':
            this._startYarn();
            break;
        case 'home': {
            const home = validHome({screen: action.screen ?? null, fraction: action.fraction});
            if (home !== null)
                this._setPreference('home', home);
            break;
        }
        case 'resetHome':
            this._view.resetHome();
            this._setPreference('home', null);
            break;
        case 'menuOpened':
            this._engine.requestRefresh(time);
            break;
        case 'hookup':
            this._hookup().catch(error => this._onError(error));
            break;
        case 'hookupLater':
            this._setPreference('hookupAsked', true);
            this._engine.command('hookupLater', time);
            break;
        default:
            break;
        }
    }

    _describeHealth() {
        const words = {...FALLBACK_HEALTH, ...(this._words?.phrases?.health ?? {})};
        const format = this._words?.format ?? FALLBACK_FORMAT;
        const parts = [];
        if (this._safe)
            parts.push(words.safe);
        const last = this._health.lastEventAt;
        parts.push(last === null ? words.none : fill(words.last, {duration: formatDuration(this._now() - last, format)}));
        if (!this._health.registryFound)
            parts.push(words.noRegistry);
        if (this._health.overflow)
            parts.push(words.lost);
        parts.push(this._errors === 0 ? words.noErrors : fill(words.errors, {n: this._errors}));
        return parts.join(' · ');
    }

    _healthReport(full) {
        const time = this._now();
        return {
            version: this._platform.version ?? '?',
            at: time,
            alive: this._alive,
            safe: this._safe,
            errors: this._errors,
            lastError: this._lastError,
            ...this._health,
            timerWakeups: this._scheduler?.wakeups ?? 0,
            animationSpentMs: this._view?.animationSpent ?? 0,
            engine: this._engine?.stats() ?? null,
            bubble: this._engine?.bubbleShown ?? false,
            view: full ? this._engine?.view(time) ?? null : null,
            journal: full ? this._engine?.journal() ?? [] : [],
        };
    }
}
