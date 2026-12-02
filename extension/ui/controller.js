// Côté GNOME du chef d'orchestre. La logique (démarrage, relecture du disque, file
// des événements, registre, réglages, pannes) est dans core/conductor.js, partagée
// avec l'application ; ici ne reste que ce qui est propre à GNOME Shell :
//   - les fichiers et leur surveillance (Gio), l'état d'un processus (/proc) ;
//   - le « Ne pas déranger » (réglages de GNOME) et la liste de notifications ;
//   - la fenêtre du terminal à mettre devant, les portraits, la vue du chat ;
//   - les signaux du bureau (écrans, vue d'ensemble) reliés à la vue.
//
// Règles tenues ici comme dans le noyau : aucun accès au disque n'est attendu dans
// le fil du Shell, aucun minuteur régulier, tout rappel est protégé.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as MessageTray from 'resource:///org/gnome/shell/ui/messageTray.js';

import {Conductor} from '../core/conductor.js';
import {parseProcStat} from '../core/reader.js';
import {CatView} from './cat.js';
import * as Files from './files.js';
import {Scheduler, now} from './scheduler.js';

const PORTRAIT_MAX = 1048576;
const PORTRAITS_MAX = 12;
const PORTRAIT_FILE = /^([a-z]+)\.png$/;

/** Ce que le chef d'orchestre attend d'une plateforme (voir l'en-tête de core/conductor.js). */
class GnomePlatform {
    constructor(extension) {
        const runtime = `${GLib.get_user_runtime_dir()}/chat-meme`;
        const config = `${GLib.get_user_config_dir()}/chat-meme`;
        const state = `${GLib.get_user_state_dir()}/chat-meme`;
        this.version = extension.metadata['version-name'] ?? '?';
        this.paths = {
            runtime, config, state,
            events: `${runtime}/events`,
            status: `${runtime}/status`,
            snapshot: `${runtime}/state.json`,
            health: `${runtime}/health.json`,
            overflow: `${runtime}/overflow`,
            marker: `${state}/starting`,
            stop: `${config}/stop`,
            prefs: `${config}/prefs.json`,
            userSettings: `${config}/settings.json`,
            portraits: `${config}/portraits`,
            registry: `${GLib.get_home_dir()}/.claude/sessions`,
            data: `${extension.path}/data`,
            images: `${extension.path}/images`,
        };
        this.files = Files;
        this.source = null;
        this._signals = [];
        this._notifications = null;
        this._portraitCache = new Map();
        this._scheduler = null;
        this._view = null;

        // « Ne pas déranger » de GNOME : les bannières de notification sont coupées.
        this.quiet = {
            get: () => !this._desktopSettings().get_boolean('show-banners'),
            watch: callback => {
                const settings = this._desktopSettings();
                const id = settings.connect('changed::show-banners', () => callback(!settings.get_boolean('show-banners')));
                return () => settings.disconnect(id);
            },
        };
        // Liste de notifications de GNOME : les bulles y sont rangées sans bannière.
        this.history = {
            add: effect => {
                if (!this.source) {
                    this.source = new MessageTray.Source({title: 'Chat-meme', iconName: 'face-smile-symbolic'});
                    this.source.connect('destroy', () => {
                        this.source = null;
                    });
                    Main.messageTray.add(this.source);
                }
                this.source.addNotification(new MessageTray.Notification({
                    source: this.source,
                    title: effect.lines[0] ?? '',
                    body: effect.lines[1] ?? '',
                    urgency: MessageTray.Urgency.LOW,
                }));
            },
            clear: () => {
                try {
                    this.source?.destroy();
                } finally {
                    this.source = null;
                }
            },
        };
    }

    now() {
        return now();
    }

    /** La langue de la session (« fr_FR.UTF-8 »), pour « auto ». */
    locale() {
        return GLib.get_language_names()[0] ?? '';
    }

    /** L'extension n'a pas de page de réglages et ses libellés sont en français : ses bulles aussi. */
    defaultLanguage() {
        return 'fr';
    }

    log(text) {
        console.log(text);
    }

    warn(text) {
        console.warn(text);
    }

    error(text) {
        console.error(text);
    }

    createScheduler(onError) {
        // Le même minuteur sert au chef d'orchestre et à la vue : une seule alarme en tout.
        this._scheduler = new Scheduler(onError);
        return this._scheduler;
    }

    createCancel() {
        return new Gio.Cancellable();
    }

    isCancelled(error) {
        return error instanceof GLib.Error && error.matches(Gio.IOErrorEnum, Gio.IOErrorEnum.CANCELLED);
    }

    /** Surveille un dossier et traduit les signaux de Gio dans les mots du chef d'orchestre. */
    watch(folder, onChange) {
        const monitor = Gio.File.new_for_path(folder).monitor_directory(Gio.FileMonitorFlags.NONE, null);
        monitor.connect('changed', (source, file, other, type) => {
            const name = file.get_basename();
            if (type === Gio.FileMonitorEvent.DELETED && file.get_path() === folder) {
                // Un dossier surveillé qui disparaît ferait revérifier son chemin toutes
                // les 4 s : la surveillance est retirée.
                monitor.cancel();
                onChange({name, type: 'gone'});
            } else if (type === Gio.FileMonitorEvent.CHANGES_DONE_HINT) {
                onChange({name, type: 'written'});
            } else {
                onChange({name, type: type === Gio.FileMonitorEvent.DELETED ? 'deleted' : 'changed'});
            }
        });
        return monitor;
    }

    async processInfo(pid, cancel) {
        const text = await Files.readBounded(`/proc/${pid}/stat`, 2048, cancel);
        return text === null ? {state: 'missing'} : parseProcStat(text);
    }

    /**
     * Met au premier plan une fenêtre du terminal qui héberge la session : on remonte
     * des processus parents jusqu'à en trouver un qui possède des fenêtres. S'il en a
     * plusieurs, on prend celle dont le titre cite la session, sinon la dernière utilisée.
     */
    async goTo(line, settings, cancel) {
        const windows = new Map();
        for (const actor of global.get_window_actors()) {
            const window = actor.meta_window;
            const pid = window?.get_pid() ?? 0;
            if (pid <= 0)
                continue;
            if (!windows.has(pid))
                windows.set(pid, []);
            windows.get(pid).push(window);
        }
        let pid = line?.pid ?? null;
        for (let depth = 0; pid !== null && pid > 1 && depth < 12; depth++) {
            const owned = windows.get(pid);
            if (owned) {
                // D'abord les fenêtres dont le titre cite le nom de la session, sinon son
                // dossier, sinon toutes ; parmi elles, la dernière utilisée.
                const hints = [line.name?.replace(/…$/, ''), line.folder].filter(hint => hint);
                const matching = hints
                    .map(hint => owned.filter(window => (window.get_title() ?? '').includes(hint)))
                    .find(list => list.length > 0) ?? owned;
                Main.activateWindow(matching.reduce(
                    (best, window) => (window.get_user_time() > best.get_user_time() ? window : best)));
                return;
            }
            const text = await Files.readBounded(`/proc/${pid}/stat`, 2048, cancel);
            if (cancel?.is_cancelled())
                return;
            pid = (text === null ? null : parseProcStat(text))?.ppid ?? null;
        }
        // À défaut, le terminal habituel passe devant, s'il est déjà ouvert. Le chat ne
        // lance jamais un programme de lui-même.
        const terminal = Shell.AppSystem.get_default().lookup_app(settings.terminalApp);
        if (terminal && terminal.get_n_windows() > 0)
            terminal.activate();
    }

    /**
     * Portraits déposés par Jonas dans ~/.config/chat-meme/portraits/<humeur>.png.
     * Chaque image est lue en mémoire : un fichier remplacé sous le même nom est ainsi
     * repris, ce que le cache d'images du Shell, rangé par chemin, ne ferait pas. Une
     * image est reconnue à sa date et à sa taille : une copie garde souvent la date de
     * l'original, la date seule ne suffirait pas.
     */
    async findPortraits(cancel) {
        const found = {};
        const kept = new Map();
        const entries = (await Files.list(this.paths.portraits, cancel))
            .filter(entry => PORTRAIT_FILE.test(entry.name))
            .slice(0, PORTRAITS_MAX);
        for (const entry of entries) {
            const path = `${this.paths.portraits}/${entry.name}`;
            const key = `${path}:${entry.mtime}:${entry.size}`;
            let icon = this._portraitCache.get(key);
            if (!icon) {
                const bytes = await Files.readBytes(path, PORTRAIT_MAX, cancel);
                if (bytes === null || bytes.length === 0)
                    continue;
                icon = new Gio.BytesIcon({bytes: new GLib.Bytes(bytes)});
            }
            kept.set(key, icon);
            found[PORTRAIT_FILE.exec(entry.name)[1]] = {key, icon};
        }
        this._portraitCache = kept;
        return found;
    }

    /** Construit le chat et le relie aux signaux du bureau. */
    createView(options) {
        const view = new CatView({...options, imagesDir: this.paths.images, scheduler: this._scheduler});
        this._view = view;
        const listen = (object, signal, callback) => {
            this._signals.push([object, object.connect(signal, () => {
                try {
                    callback();
                } catch (error) {
                    options.onError(error);
                }
            })]);
        };
        listen(Main.layoutManager, 'monitors-changed', () => this._view?.relayout());
        listen(Main.overview, 'showing', () => this._view?.setObscured(true));
        listen(Main.overview, 'hidden', () => this._view?.setObscured(false));
        view.setObscured(Main.overview.visible);
        return view;
    }

    /** Le chef d'orchestre s'est arrêté : on rend ce qui est propre à GNOME. */
    stopped() {
        for (const [object, id] of this._signals)
            object.disconnect(id);
        this._signals = [];
        this._view = null;
        this._scheduler = null;
        this._notifications = null;
    }

    _desktopSettings() {
        this._notifications ??= new Gio.Settings({schema_id: 'org.gnome.desktop.notifications'});
        return this._notifications;
    }
}

export class Controller {
    constructor(extension) {
        this._extension = extension;
        this._platform = null;
        this._conductor = null;
    }

    start() {
        this._platform = new GnomePlatform(this._extension);
        this._conductor = new Conductor(this._platform);
        this._conductor.start();
    }

    stop() {
        this._conductor?.stop();
    }

    get engine() {
        return this._conductor?.engine ?? null;
    }

    get view() {
        return this._conductor?.view ?? null;
    }

    // ── Ce que regardent les scénarios d'essai (tests/shell) ──

    _pump() {
        this._conductor.pump();
    }

    get _errors() {
        return this._conductor.errors;
    }

    get _lastError() {
        return this._conductor.lastError;
    }

    get _safe() {
        return this._conductor.safe;
    }

    get _settings() {
        return this._conductor.settings;
    }

    get _health() {
        return this._conductor.health;
    }

    get _scheduler() {
        return this._conductor.scheduler;
    }

    get _monitors() {
        return this._conductor.watches;
    }

    get _portraitsMonitor() {
        return this._conductor.portraitsWatch;
    }

    get _source() {
        return this._platform.source;
    }
}
