// Pont entre le chef d'orchestre (core/conductor.js) et le programme natif.
//
// Le programme ne fournit qu'une fonction, `__host(opération, arguments en JSON)`,
// qui rend un résultat en JSON et lève une erreur en cas d'échec. Tout le reste est
// construit ici : la plateforme attendue par le chef d'orchestre, le minuteur, les
// surveillances de dossiers et la vue.
//
// Dans l'autre sens, le programme n'appelle qu'une fonction, `dispatch(nom,
// arguments en JSON)`, quand il démarre, qu'une alarme sonne, qu'un dossier change
// ou que Jonas fait un geste.
import {Conductor} from './core/conductor.js';
import {Director} from './core/director.js';
import {Scheduler} from './core/scheduler.js';
import {wellFormed} from './core/text.js';

// Un texte venu d'ailleurs peut porter une moitié d'émoji isolée. JavaScript s'en
// accommode ; le programme, lui, refuserait tout le message : on la remplace ici.
const tidy = (key, value) => typeof value === 'string' ? wellFormed(value) : value;

function call(operation, ...args) {
    return JSON.parse(__host(operation, JSON.stringify(args, tidy)));
}

/** La même demande, en promesse : un échec devient un rejet, pas une exception. */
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

// Le metteur en scène traduit l'état du moteur en poses et en mouvements ; ses
// commandes partent vers le programme par l'opération « cat ».
let director = null;
let directorAlarm = null;
let directorDue = null;

/** Envoie les commandes du metteur en scène et arme son prochain réveil. */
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

/** Passe un événement au metteur en scène, puis envoie ce qu'il en fait. */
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
    /** Une caresse, de la main ou demandée par `pacha caresse` : il ronronne, et le moteur l'apprend. */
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
    /** Les choix de la page des réglages : pelage, motif, sons, volume. */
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
    // Les réglages de Claude Code, à côté de son registre des sessions.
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
            // Pas de surveillance, pas de chat : s'il ne voit rien arriver, il doit le dire
            // (le démarrage échoue) plutôt que rester à l'écran, sourd.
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
    /** Démarre le chat. `paths` : les chemins attendus par le chef d'orchestre. */
    start(paths, version) {
        conductor = new Conductor(platform(paths, version));
        conductor.start();
    },

    stop() {
        conductor?.stop();
        conductor = null;
    },

    /** Une alarme posée par `arm` vient de sonner. */
    fire(id) {
        const alarm = alarms.get(id);
        alarms.delete(id);
        alarm?.();
    },

    /** Un dossier surveillé a changé. Avec le type « gone », la surveillance est finie. */
    watchEvent(id, name, type) {
        const listener = watches.get(id);
        if (type === 'gone')
            watches.delete(id);
        listener?.({name, type});
    },

    /** Un geste de Jonas, tel que la vue le rapporte : {type, …}. */
    action(gesture) {
        conductor?.action(gesture);
        // Une bulle fermée par Jonas l'est par la vue elle-même : le chef d'orchestre
        // ne la fera pas cacher, c'est donc ici que le metteur en scène l'apprend.
        if (gesture?.type === 'bubbleClosed' && gesture.id !== undefined)
            direct(at => director.bubbleGone(gesture.id, at));
    },

    /** Un geste sur le chat lui-même : « pet » (caresse), « hover » (survol). */
    gesture(type) {
        if (type === 'pet')
            view.pet();
        else
            direct(at => director.gesture(type, at));
    },

    /**
     * Le jeu du laser commence ou s'arrête. C'est la vue qui le dit, quand elle a déroulé
     * (ou replié) sa bande de jeu ; `field` : le terrain (voir Director.play).
     */
    play(on, field) {
        direct(at => director.play(on === true, at, field));
    },

    /** Le point rouge est en `x`, à `y` points au-dessus du sol ; ou a quitté l'écran de jeu (`x` nul). */
    pointer(x, y) {
        direct(at => director.pointer(x, y ?? 0, at));
    },

    /** Attrapé par la main de Jonas (`on`), ou lâché (voir Director.carry). */
    carry(on) {
        direct(at => director.carry(on === true, at));
    },

    /** Pour le diagnostic et les essais : ce que le chef d'orchestre sait de lui-même. */
    probe() {
        if (!conductor)
            return {alive: false};
        return {
            alive: conductor.alive, errors: conductor.errors, lastError: conductor.lastError,
            safe: conductor.safe, health: conductor.health, alarms: alarms.size, watches: watches.size,
        };
    },
};

/** Seule porte d'entrée du programme : `name` parmi les entrées ci-dessus. */
export function dispatch(name, json) {
    const entry = entries[name];
    if (!entry)
        throw new Error(`entrée inconnue : ${name}`);
    return JSON.stringify(entry(...JSON.parse(json)) ?? null);
}
