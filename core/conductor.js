// Chef d'orchestre : il relie les sources (événements de session, registre, barre
// d'état, réglages) au moteur de décision, et le moteur à l'affichage.
//
// Ce module ne connaît aucune plateforme : ni GNOME, ni Node, ni fenêtre. C'est de
// l'ECMAScript pur, sans aucune fonction d'hôte (pas de console, de minuteur, de
// fichier) : il tourne tel quel dans gjs, node ou un interpréteur embarqué comme
// QuickJS. Tout ce qui touche au système passe par l'objet `platform` qu'on lui
// donne ; l'extension GNOME en fournit un (extension/ui/controller.js), le
// programme natif un autre.
//
// Règles tenues ici :
//   - aucun accès au disque n'est attendu : lectures, écritures, contrôles
//     d'existence et créations de dossiers sont des promesses ;
//   - aucun minuteur régulier : un seul minuteur, armé sur la prochaine échéance ;
//   - tout rappel est protégé : une erreur est comptée, jamais propagée à l'hôte ;
//   - la vérité est sur disque : l'état est reconstruit à chaque démarrage, et
//     aucune bulle ne sort avant que le disque ait été relu ;
//   - ce qui passe la frontière (vers la plateforme, vers la vue) est fait de
//     valeurs simples — textes, nombres, booléens, listes, objets — que l'on peut
//     envoyer telles quelles dans un message. Seuls les rappels sont des fonctions.
//
// ── Ce que la plateforme doit fournir ──────────────────────────────────────────
//   version                  texte, pour le diagnostic
//   now()                    heure courante en millisecondes
//   log(texte), warn(texte), error(texte)
//   paths                    chemins absolus : runtime, config, state, events, status,
//                            snapshot, health, overflow, marker, stop, prefs,
//                            userSettings, portraits, registry, data
//                            (les sous-chemins sont formés ici avec « / » : les langues
//                            livrées dans data/langues/<code>.json, les personnelles
//                            dans config/langue-<code>.json)
//   locale()                 (facultatif) la langue du système, « fr_FR.UTF-8 » ; ou une
//                            promesse. Sans elle : l'anglais en « auto »
//   defaultLanguage()        (facultatif) la langue de départ, tant que rien n'est choisi
//                            (« fr », « en », « ja » ou « auto ») ; sans elle : l'anglais
//   files                    accès aux fichiers, tous en promesses :
//       kind(path)                       → 'folder' | 'file' | null (absent)
//       ensureFolder(path)               crée le dossier et ses parents
//       readBounded(path, max)           → texte (au plus `max` octets) ou null (absent)
//       readTail(path, max)              (facultatif) les `max` derniers octets, ou null
//       writeText(path, text)            remplace le fichier
//       remove(path)                     supprime ; l'absence n'est pas une erreur
//       list(path)                       → [{name, mtime}] (mtime en ms) ; dossier absent : []
//   createScheduler(onError) minuteur unique : set(key, time, callback), clear(key),
//                            has(key), destroy(), wakeups. core/scheduler.js en donne
//                            un à partir d'une horloge {now, arm, disarm}
//   watch(folder, onChange)  surveille un dossier ; rend {cancel()}. onChange reçoit
//                            {name, type} avec type :
//                              'written'  fichier écrit puis fermé (ou stabilisé)
//                              'changed'  autre changement (création, écriture en cours…)
//                              'deleted'  fichier supprimé
//                              'gone'     le dossier surveillé a disparu ; la
//                                         surveillance est déjà retirée
//   processInfo(pid)         → promesse de {state: 'running' | 'stopped' | 'missing',
//                            startTime, ppid} (startTime et ppid peuvent être null),
//                            ou null si on ne sait pas
//   quiet                    « Ne pas déranger » du système :
//       get()                → booléen, ou promesse de booléen
//       watch(callback)      callback(booléen) à chaque changement ; rend une
//                            fonction d'arrêt (ou rien s'il n'y a rien à surveiller)
//   history                  liste de notifications du système :
//       add(effect)          range une bulle ({kind, lines, …})
//       clear()              retire tout ce que le chat y a rangé
//   goTo(line, settings)     met devant la fenêtre du terminal de la session
//                            (`line` : sa ligne dans l'état du moteur, ou null) ; promesse
//   findPortraits()          → promesse d'une valeur passée telle quelle à la vue
//   createView(options)      construit la vue (voir ci-dessous)
//
// Facultatif :
//   setup                    le branchement sur Claude Code (le programme natif) :
//       status()             → promesse de 'hooked' | 'unhooked' | 'absent' (pas de
//                            dossier de Claude Code)
//       hookup()             → promesse de {ok, message} : branche le chat, et dit
//                            pourquoi s'il n'a pas pu
//                            Absent (extension GNOME) : ni question, ni bouton.
//   createCancel()           jeton d'annulation, avec une méthode cancel(). S'il existe,
//                            il est passé en dernier argument aux fonctions de fichiers,
//                            à processInfo, goTo et findPortraits, et annulé à l'arrêt.
//                            Un hôte peut s'en passer : chaque résultat tardif est
//                            de toute façon ignoré après l'arrêt.
//   isCancelled(error)       vrai si l'erreur vient d'une opération annulée par ce jeton
//   stopped()                appelé une fois quand le chef d'orchestre s'est arrêté,
//                            sur demande ou de lui-même : la plateforme y libère ce
//                            qui lui est propre
//
// ── Ce que la vue doit fournir ─────────────────────────────────────────────────
//   createView({settings, portraits, safe, home, prefs, onAction, onError, describeHealth})
//   update(state)            l'état rendu par Engine.view(), plus `health` : la ligne
//                            de diagnostic (celle que rend aussi describeHealth())
//   showBubble(effect), hideBubble(id)
//   pet(), startPlay(), resetHome()
//   applySettings(settings), setPortraits(portraits)
//   applyPrefs(prefs)        (facultatif) les choix de la page des réglages ont changé :
//                            {coat, pattern, sound, volume, closeMs, hooked}, aussi donnés
//                            à createView ; hooked : true, false ou null (on ne sait pas,
//                            ou pas de Claude Code)
//   destroy()
//   animationSpent           (facultatif) millisecondes d'animation dépensées
// La vue rend les gestes par onAction({type, …}) : seen, seenAll, bubbleClosed, pet,
// go, quiet, discreet, coat, pattern, sound, volume, closeMs, bubbleHover, play, home, resetHome,
// menuOpened, hookup, hookupLater ; et ses erreurs
// par onError(erreur ou texte).
//
// Un chef d'orchestre ne sert qu'une fois : pour redémarrer, on en construit un autre.
import {Engine} from './engine.js';
import {lastAiTitle, parseHook, parseRegistry, parseStatus} from './reader.js';
import {mergePhrases, mergeSettings} from './settings.js';
import {FORMAT_FR, cleanFormat, fill, formatDuration} from './text.js';

const EVENT_MAX = 1048576;
const SMALL_MAX = 65536;
// La fin d'un journal de session lue pour son titre : Claude Code le réécrit souvent.
const TITLE_TAIL = 65536;
const SNAPSHOT_MAX = 1048576;
const BACKLOG_MAX = 400;
const COMMAND_MAX_AGE_MS = 15000;
const ERRORS_SICK = 5;
const ERRORS_STOP = 25;
const MARKER_MS = 10000;
// Le script d'événement coupe lui-même les messages à cette longueur (hooks/event.sh).
const HOOK_CAP = 250000;
const RETRY_MS = 150;
const SESSION_ID = /^[0-9a-fA-F-]{8,64}$/;
// Les choix de la page des réglages : pelage et motif (des noms que la vue connaît),
// sons, volume. Une valeur abîmée sur disque vaut sa valeur par défaut.
const PREF_NAME = /^[a-z][a-z-]{0,31}$/;
// Fermeture automatique des fenêtres : les crans de la page (null : jamais).
const CLOSE_CHOICES = [5000, 10000, 20000, 30000, 60000, 120000, 180000];
// La langue au départ, à l'installation : l'anglais (demande de Jonas du 02/12/2026).
const VIEW_PREFS = {coat: null, pattern: null, sound: true, volume: 50, closeMs: 10000, language: 'en'};

/** Les langues de Pacha (data/langues/<code>.json) ; le français est la langue source. */
export const LANGUAGES = Object.freeze(['fr', 'en', 'ja']);
const SOURCE_LANGUAGE = 'fr';
// La ligne d'état si le fichier de langue n'en dit rien (données abîmées).
const HEALTH_FR = {
    safe: 'mode sans échec', none: 'aucun événement reçu', last: 'dernier événement : {duree}',
    noRegistry: 'registre des sessions introuvable', lost: 'des événements ont été perdus pendant l\'arrêt',
    noErrors: 'aucune erreur', errors: '{n} erreur(s)',
};
// Langue du système qu'il ne parle pas, ou système muet (C, POSIX) : l'anglais.
const FALLBACK_LANGUAGE = 'en';

/** La langue que donne le système (« ja_JP.UTF-8 ») : l'une des siennes, sinon l'anglais. */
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
/**
 * La place du chat : un écran (son nom ; null, l'écran principal) et une fraction de la
 * largeur où il peut se poser. L'ancien nombre seul vaut une fraction sur l'écran principal.
 * Une valeur abîmée : null (son coin).
 */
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
const CONFIG_FILES = ['settings.json', 'stop', 'portraits'];
// Un fichier de langue personnel (langue-<code>.json), relu à chaud comme les réglages.
const USER_LANGUAGE = /^langue-[a-z]{2}\.json$/;
const HISTORY_KINDS = new Set([
    'permission', 'question', 'failed', 'done', 'doneMany', 'welcomeBack', 'suspended',
    'forgotten', 'forgottenMany', 'quota5h', 'quota5hHigh', 'quota7d', 'quota7dHigh',
    'quotaBack', 'context', 'contextHigh',
]);

function isObject(value) {
    return value !== null && typeof value === 'object' && !Array.isArray(value);
}

/** Copie faite de valeurs simples : ce qui sort d'ici ne partage rien avec le moteur. */
function plain(value) {
    return value === undefined ? null : JSON.parse(JSON.stringify(value));
}

// Le témoin de démarrage est lu, écrit et retiré par des démarrages successifs.
// Ces opérations passent par une seule file, propre au processus, pour qu'un
// retrait tardif ne croise jamais la lecture du démarrage suivant.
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
        this._portraitsWatch = null;
        this._portraitsBlind = false;
        this._errors = 0;
        this._lastError = null;
        this._safe = false;
        this._health = null;
        this._hooked = null;
        this._hooking = false;
    }

    // Ce que l'hôte et les essais peuvent regarder.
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

    get portraitsWatch() {
        return this._portraitsWatch;
    }

    // ───────────────────────────── cycle de vie ─────────────────────────────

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
        this._portraitsWatch = null;
        this._portraitsBlind = false;
        this._stopQuietWatch = null;
        this._chain = Promise.resolve();
        this._registryPending = new Set();
        this._replaying = false;
        this._errors = 0;
        this._lastError = null;
        this._spin = 0;
        this._pauses = 0;
        this._historyBroken = false;
        this._safe = false;
        this._systemQuiet = false;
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
        this._portraitsWatch = null;
        this._portraitsBlind = false;
        if (this._stopQuietWatch)
            this._quietly(this._stopQuietWatch);
        this._stopQuietWatch = null;
        this._scheduler?.destroy();
        if (wasBooted) {
            // Arrêt propre : le témoin de démarrage n'a plus lieu d'être.
            const marker = this._paths.marker;
            const files = this._files;
            queued(() => files.remove(marker)).catch(() => {});
            if (this._engine) {
                this._files.writeText(this._paths.snapshot, JSON.stringify(this._engine.snapshot())).catch(() => {});
                this._files.writeText(this._paths.health, JSON.stringify(this._healthReport(false))).catch(() => {});
            }
        }
        this._forgetHistory();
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

        // Coupe-circuit : tant que ce fichier existe, le chat ne démarre pas.
        const stopKind = await files.kind(paths.stop, cancel);
        if (!this._alive)
            return;
        if (stopKind !== null) {
            this._platform.log(`[chat-meme] à l'arrêt : le fichier ${paths.stop} existe`);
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
        const [defaults, userSettings, prefs, saved, marker, portraits, registryKind, overflow, systemQuiet, locale, startLanguage] =
            await Promise.all([
                this._readJson(`${paths.data}/settings.json`, SMALL_MAX),
                this._readJson(paths.userSettings, SMALL_MAX),
                this._readJson(paths.prefs, SMALL_MAX),
                this._readJson(paths.snapshot, SNAPSHOT_MAX),
                queued(() => files.readBounded(paths.marker, 64, null)),
                platform.findPortraits(cancel),
                files.kind(paths.registry, cancel),
                files.kind(paths.overflow, cancel),
                platform.quiet.get(),
                platform.locale?.(),
                platform.defaultLanguage?.(),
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
            throw new Error('fichiers de données du chat illisibles');
        this._defaults = defaults;
        this._settings = mergeSettings(defaults, userSettings);
        this._health.registryFound = registryKind === 'folder';
        this._health.overflow = overflow !== null;
        if (overflow !== null)
            files.remove(paths.overflow).catch(() => {});

        // Si le témoin du démarrage précédent est resté, ce démarrage-là a mal fini :
        // le chat repart sans animation et le montre.
        this._safe = marker !== null;
        this._booted = true;
        queued(() => files.writeText(paths.marker, String(platform.now()))).catch(() => {});
        this._scheduler.set('marker', this._now() + MARKER_MS, () => {
            queued(() => files.remove(paths.marker)).catch(() => {});
        });
        if (this._safe)
            this._platform.warn('[chat-meme] mode sans échec : le démarrage précédent a été interrompu');

        this._words = language;
        this._engine = new Engine({settings: this._settings, ...language});
        this._engine.restore(saved, this._now());
        // Jusqu'à la fin de la relecture du disque, le moteur ne montre rien : ce qui
        // s'est passé pendant l'arrêt sera dit en un seul résumé.
        this._engine.beginReplay();
        this._replaying = true;
        this._manualQuiet = this._prefs.quiet === true;
        this._systemQuiet = systemQuiet === true;
        this._engine.setEnvironment({
            discreet: this._prefs.discreet === true,
            quiet: this._manualQuiet || this._systemQuiet,
            closeMs: this._viewPrefs().closeMs,
        }, this._now());

        this._view = platform.createView({
            settings: plain(this._settings),
            portraits,
            safe: this._safe,
            home: validHome(this._prefs.home),
            prefs: this._viewPrefs(),
            onAction: action => this.action(action),
            onError: error => this._onError(error),
            describeHealth: () => this._describeHealth(),
        });
        this._watchQuiet();
        this._watchEvents();
        this._watchRegistry();
        this._watchConfig();
        // D'abord les événements en attente, du plus ancien au plus récent ; ensuite le
        // registre, plus frais, qui corrige ce que des événements anciens auraient dit.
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
        if (this._firstRun && !this._safe)
            this._engine.command('hello', this._now());
        this.pump();
        await this._askHookup();
    }

    // ───────────────────────────── protections ─────────────────────────────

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

    /** Nettoyage qui ne doit jamais interrompre un arrêt. */
    _quietly(operation) {
        this._call(operation, error => this._platform.warn(`[chat-meme] ${error?.message ?? error}`));
    }

    /** Lit un petit fichier JSON. Rend null s'il est absent ou illisible. */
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

    /** Appelle la plateforme ; un échec, immédiat ou différé, va à `onFailure`. */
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
            this._platform.warn(`[chat-meme] erreur ${this._errors} : ${this._lastError}\n${error?.stack ?? ''}`);
        if (!this._alive)
            return;
        if (this._errors === ERRORS_SICK && this._engine) {
            // Un chat qui ne voit plus bien le dit, au lieu de se taire.
            try {
                this._engine.setEnvironment({sick: true}, this._now());
                this._engine.command('sick', this._now());
                this.pump();
            } catch (failure) {
                this._platform.warn(`[chat-meme] ${failure.message}`);
            }
        } else if (this._errors >= ERRORS_STOP) {
            this._platform.warn('[chat-meme] trop d\'erreurs : le chat s\'arrête jusqu\'au prochain démarrage');
            this.stop();
        }
    }

    _fatal(error) {
        if (this._isCancelled(error))
            return;
        this._platform.error(`[chat-meme] démarrage impossible : ${error?.message ?? error}\n${error?.stack ?? ''}`);
        this._lastError = String(error?.message ?? error).slice(0, 300);
        this.stop();
    }

    _watch(folder, callback) {
        let watch = null;
        watch = this._platform.watch(folder, this._guard(change => {
            // Un dossier surveillé qui disparaît : la plateforme a retiré sa surveillance.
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
        if (this._portraitsWatch === watch)
            this._portraitsWatch = null;
    }

    /** Attend `delay` ms sur le minuteur unique (jamais résolue si le chat s'arrête entre-temps). */
    _pause(delay) {
        return new Promise(resolve => {
            this._scheduler.set(`pause:${++this._pauses}`, this._now() + delay, resolve);
        });
    }

    // ───────────────────────────── moteur ─────────────────────────────

    /** Applique ce que le moteur demande, réarme le minuteur, rafraîchit l'affichage. */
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
            // Garde-fou : un moteur qui redemanderait la main sans arrêt est ralenti.
            this._spin = next - time < 20 ? this._spin + 1 : 0;
            if (this._spin === 21)
                this._onError(new Error('échéances trop rapprochées : moteur ralenti'));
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
                }
            });
        }
    }

    _apply(effect) {
        switch (effect.type) {
        case 'bubble':
            this._view.showBubble(effect);
            this._remember(effect);
            break;
        case 'hideBubble':
            this._view.hideBubble(effect.id);
            break;
        case 'checkProcess':
            this._checkProcess(effect.pid);
            break;
        case 'readStatus':
            // Petit délai : la barre d'état est écrite juste après l'événement.
            if (SESSION_ID.test(effect.sessionId)) {
                this._scheduler.set(`status:${effect.sessionId}`, this._now() + 1200,
                    () => this._readStatus(effect.sessionId));
            }
            break;
        case 'forget':
            // La session n'existe plus : sa copie de barre d'état non plus.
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

    // ───────────────────────────── événements de session ─────────────────────────────

    _watchEvents() {
        this._watch(this._paths.events, change => {
            // Le script d'événement écrit puis ferme le fichier : on lit à la fermeture.
            if (change.type === 'written')
                this._enqueue(change.path, null);
        });
    }

    /** Les événements sont traités un par un, dans l'ordre d'arrivée. */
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
        // Un événement tout juste arrivé et incomplet : là où la plateforme ne sait pas
        // dire qu'un fichier est fermé, le script n'a peut-être pas fini d'écrire. On
        // relit une fois, un peu plus tard, avant de se contenter de ce qui est lisible.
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

    /** Met en file les événements arrivés pendant que le chat était coupé, du plus ancien au plus récent. */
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
        case 'home':
            // Le chat retourne dans son coin, d'où un jeu l'avait sorti.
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

    // ───────────────────────────── registre des sessions ─────────────────────────────

    _watchRegistry() {
        // Surveiller un dossier absent ferait tourner une vérification régulière.
        if (!this._health.registryFound)
            return;
        this._watch(this._paths.registry, change => {
            if (!REGISTRY_FILE.test(change.name))
                return;
            this._registryPending.add(change.name);
            // Une écriture produit plusieurs signaux : on les regroupe.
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

    /**
     * Le titre d'une session, lu à la fin de son journal (`<Claude>/projects/<dossier>/<id>.jsonl`,
     * le dossier écrit comme Claude Code le fait : tout sauf lettres et chiffres devient « - »).
     * Rien si la plateforme ne sait pas lire la fin d'un fichier.
     */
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
                this._platform.warn(`[chat-meme] titre de session illisible : ${error?.message ?? error}`);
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

    // ───────────────────────────── silence et réglages ─────────────────────────────

    _watchQuiet() {
        this._stopQuietWatch = this._platform.quiet.watch(this._guard(value => {
            if (!this._engine)
                return;
            this._systemQuiet = value === true;
            this._syncQuiet();
            this.pump();
        })) ?? null;
    }

    /** Silence : le « Ne pas déranger » du système, ou le silence demandé au chat. */
    _syncQuiet() {
        this._engine.setEnvironment({quiet: this._systemQuiet || this._manualQuiet}, this._now());
    }

    _watchConfig() {
        const reload = () => this._scheduler.set('config', this._now() + 400, () => {
            this._reloadConfig().catch(error => this._onError(error));
        });
        this._watch(this._paths.config, change => {
            if (CONFIG_FILES.includes(change.name) || USER_LANGUAGE.test(change.name))
                reload();
        });
        this._reload = reload;
        this._watchPortraits().catch(error => this._onError(error));
    }

    /** Le dossier des portraits a sa propre surveillance, posée dès qu'il existe. */
    async _watchPortraits() {
        const present = await this._files.kind(this._paths.portraits, this._cancel) === 'folder';
        if (!this._alive)
            return;
        if (!present) {
            if (this._portraitsWatch)
                this._unwatch(this._portraitsWatch);
        } else if (!this._portraitsWatch) {
            // Sans cette surveillance, un portrait changé n'est vu qu'à la prochaine relecture
            // des réglages : ce n'est pas une raison de ne plus relire les réglages.
            try {
                this._portraitsWatch = this._watch(this._paths.portraits, () => this._reload());
                this._portraitsBlind = false;
            } catch (error) {
                if (!this._portraitsBlind)
                    this._platform.warn(`[chat-meme] dossier des portraits non surveillé : ${error?.message ?? error}`);
                this._portraitsBlind = true;
            }
        }
    }

    /** Relit à chaud les réglages, les phrases et les portraits. */
    async _reloadConfig() {
        if (await this._files.kind(this._paths.stop, this._cancel) !== null) {
            if (this._alive) {
                this._platform.log('[chat-meme] arrêt demandé par le fichier stop');
                this.stop();
            }
            return;
        }
        const [userSettings, language, portraits] = await Promise.all([
            this._readJson(this._paths.userSettings, SMALL_MAX),
            this._loadLanguage(),
            this._platform.findPortraits(this._cancel),
            this._watchPortraits(),
        ]);
        if (!this._alive || !this._engine)
            return;
        this._settings = mergeSettings(this._defaults, userSettings);
        if (language !== null)
            this._words = language;
        this._engine.configure({settings: this._settings, ...(language ?? {})});
        this._view.applySettings(plain(this._settings));
        this._view.setPortraits(portraits);
        this.pump();
    }

    /** Les choix de la page des réglages, valeurs abîmées remplacées par leur défaut ;
     *  le branchement sur Claude Code, pour son bouton ; la langue retenue
     *  (`languageShown`) et celle que donnerait « auto » (`languageSystem`). */
    _viewPrefs() {
        const prefs = {};
        for (const [key, fallback] of Object.entries(VIEW_PREFS))
            prefs[key] = validPref(key, this._prefs[key]) ? this._prefs[key] : fallback;
        prefs.hooked = this._hooked;
        if (!validPref('language', this._prefs.language))
            prefs.language = this._defaultLanguage;
        prefs.languageShown = this._language();
        prefs.languageSystem = this._systemLanguage;
        return prefs;
    }

    /** La langue du chat : celle des Réglages ; rien de choisi, celle de départ ; « auto »,
     *  celle du système. */
    _language() {
        const chosen = validPref('language', this._prefs.language) ? this._prefs.language : this._defaultLanguage;
        return chosen === 'auto' ? this._systemLanguage : chosen;
    }

    /** Phrases et formats de la langue du chat : le français dessous (une clé absente
     *  reste dite), la langue par-dessus, puis le fichier personnel (langue-<code>.json).
     *  Rend {phrases, format}, ou null si les fichiers livrés sont illisibles. */
    async _loadLanguage() {
        const code = this._language();
        const read = name => this._readJson(name, SMALL_MAX);
        const [source, shipped, personal] = await Promise.all([
            read(`${this._paths.data}/langues/${SOURCE_LANGUAGE}.json`),
            code === SOURCE_LANGUAGE ? null : read(`${this._paths.data}/langues/${code}.json`),
            read(`${this._paths.config}/langue-${code}.json`),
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

    // ───────────────────────────── branchement sur Claude Code ─────────────────────────────

    /** Pas encore branché : la question, tant qu'elle n'a pas eu de réponse. */
    async _askHookup() {
        const setup = this._platform.setup;
        if (!setup)
            return;
        let status;
        try {
            status = await setup.status(this._cancel);
        } catch (error) {
            // Un état illisible ne doit pas empêcher le chat de vivre : on le compte, sans question.
            this._onError(error);
            return;
        }
        if (!this._alive)
            return;
        this._hooked = status === 'hooked' ? true : status === 'unhooked' ? false : null;
        this._view.applyPrefs?.(this._viewPrefs());
        if (status === 'unhooked' && this._prefs.hookupAsked !== true && !this._safe) {
            this._engine.command('hookup', this._now());
            this.pump();
        }
    }

    /** « Brancher » : la bulle ou la page des réglages. Le résultat est dit dans une bulle. */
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
        this._engine.command(ok ? 'hookupDone' : 'hookupFailed', this._now(), {raison: reason});
        if (ok) {
            this._hooked = true;
            this._view.applyPrefs?.(this._viewPrefs());
        }
        this.pump();
    }

    /** Une autre langue : gardée dans les préférences, les bulles suivantes et l'état des
     *  sessions la parlent aussitôt ; la bulle déjà montrée reste telle qu'elle a été dite. */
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

    _setPreference(key, value) {
        this._prefs[key] = value;
        if (key === 'quiet') {
            this._manualQuiet = value === true;
            this._syncQuiet();
        } else if (key === 'discreet') {
            this._engine.setEnvironment({discreet: value === true}, this._now());
            // Les bulles déjà rangées dans la liste du système citent les sessions : on les retire.
            if (value === true)
                this._forgetHistory();
        }
        this._files.writeText(this._paths.prefs, JSON.stringify(this._prefs)).catch(error => this._onError(error));
    }

    // ───────────────────────────── gestes ─────────────────────────────

    /** Reçoit un geste venu de la vue (clic, caresse, choix du menu). Ne lève jamais d'erreur. */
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

    _act(action) {
        const time = this._now();
        switch (action?.type) {
        case 'seen':
        case 'seenAll':
        case 'bubbleClosed':
        case 'bubbleHover':
        case 'pet':
            this._engine.action(action, time);
            break;
        case 'go': {
            this._engine.action({type: 'seen', sessionId: action.sessionId}, time);
            const line = this._engine.view(time).sessions.find(session => session.id === action.sessionId) ?? null;
            this._call(() => this._platform.goTo(line, plain(this._settings), this._cancel), error => this._onError(error));
            break;
        }
        case 'quiet':
        case 'discreet':
            this._setPreference(action.type, action.value);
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

    // ───────────────────────────── historique et diagnostic ─────────────────────────────

    /** Range la bulle dans la liste de notifications du système, sans bannière. */
    _remember(effect) {
        if (this._historyBroken || !HISTORY_KINDS.has(effect.kind))
            return;
        this._call(() => this._platform.history.add(effect), error => {
            this._historyBroken = true;
            this._onError(error);
        });
    }

    _forgetHistory() {
        this._quietly(() => this._platform.history.clear());
    }

    /** La ligne d'état du tableau, dans la langue du chat (phrases.health). */
    _describeHealth() {
        const words = {...HEALTH_FR, ...(this._words?.phrases?.health ?? {})};
        const format = this._words?.format ?? FORMAT_FR;
        const parts = [];
        if (this._safe)
            parts.push(words.safe);
        const last = this._health.lastEventAt;
        parts.push(last === null ? words.none : fill(words.last, {duree: formatDuration(this._now() - last, format)}));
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
            view: full ? this._engine?.view(time) ?? null : null,
            journal: full ? this._engine?.journal() ?? [] : [],
        };
    }
}
