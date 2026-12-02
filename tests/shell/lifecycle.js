// Scénario de solidité : arrêts et relances répétés (comme à chaque verrouillage
// d'écran), événements arrivés pendant l'arrêt, coupe-circuit, mode sans échec,
// absence de réveil au repos.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import System from 'system';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {ExtensionState} from 'resource:///org/gnome/shell/misc/extensionUtils.js';

import {ROOT, capture, check, finish, memory, note, settle, sleep, waitFor} from './lib.js';

export const METRICS = {};

const UUID = 'chat-meme@jonas.local';
const A = 'aaaaaaaa-0000-4000-8000-000000000001';
const B = 'bbbbbbbb-0000-4000-8000-000000000002';
const C = 'cccccccc-0000-4000-8000-000000000003';

const extension = () => Main.extensionManager.lookup(UUID);
const controller = () => extension()?.stateObj?._controller ?? null;
const roots = () => Main.layoutManager.uiGroup.get_children().filter(actor => actor.name === 'chatMemeRoot');

function fire(payload) {
    const process = Gio.Subprocess.new([`${ROOT}/hooks/event.sh`], Gio.SubprocessFlags.STDIN_PIPE);
    return new Promise((resolve, reject) => {
        process.communicate_utf8_async(JSON.stringify(payload), null, (source, result) => {
            try {
                source.communicate_utf8_finish(result);
                resolve();
            } catch (error) {
                reject(error);
            }
        });
    });
}

async function turnOff() {
    Main.extensionManager.disableExtension(UUID);
    await waitFor(() => extension().state === ExtensionState.INACTIVE, 5000, 'extension arrêtée');
}

async function turnOn() {
    Main.extensionManager.enableExtension(UUID);
    await waitFor(() => extension().state === ExtensionState.ACTIVE, 5000, 'extension relancée');
}

async function ready() {
    await waitFor(() => controller()?.view && controller()?.engine, 8000, 'chat prêt');
}

/** Mémoire propre au processus (hors fichiers), après plusieurs passes du ramasse-miettes. */
async function settledMemory() {
    for (let pass = 0; pass < 4; pass++) {
        System.gc();
        await sleep(150);
    }
    return memory().anon;
}

let leftovers = 0;
let remembered = 0;
const past = [];
// Objets suivis à chaque cycle : l'adaptateur GNOME, sa plateforme, le chef
// d'orchestre, la vue et son acteur racine, le moteur, le minuteur.
const TRACKED = 7;

/** Garde une référence faible sur les objets du chat en cours, pour vérifier qu'ils disparaissent. */
function remember() {
    const current = controller();
    remembered++;
    for (const object of [current, current._platform, current._conductor, current.view, current.view?._root,
        current.engine, current._scheduler]) {
        if (object)
            past.push(new WeakRef(object));
    }
}

async function cycles(count, waitReady) {
    for (let cycle = 0; cycle < count; cycle++) {
        await turnOff();
        leftovers += roots().length;
        // Le ramasse-miettes passe de temps en temps, comme sur un vrai bureau : sans cela,
        // les déchets de 50 démarrages s'empilent et la mesure confond déchets et fuite.
        if (cycle % 10 === 9)
            System.gc();
        await turnOn();
        if (waitReady) {
            await ready();
            await sleep(120);
            remember();
        }
    }
}

export async function run() {
    await settle();
    await ready();
    const config = `${GLib.get_user_config_dir()}/chat-meme`;
    GLib.file_set_contents(`${config}/settings.json`, JSON.stringify({settleMs: 150, bubbleMs: 4000, gapMs: 300}));
    await sleep(1500);
    controller().engine.action({type: 'bubbleClosed'}, Date.now());

    // ── arrêts et relances ───────────────────────────────────────────────────
    // Témoin : mêmes cycles avec le chat à l'arrêt (fichier stop). Ce qui bouge
    // alors vient du Shell lui-même (chargement de la feuille de style, réglages).
    GLib.file_set_contents(`${config}/stop`, '');
    await waitFor(() => roots().length === 0, 5000, 'chat arrêté pour la mesure témoin');
    await cycles(10, false);
    const idle0 = await settledMemory();
    await cycles(50, false);
    const idle1 = await settledMemory();
    Gio.File.new_for_path(`${config}/stop`).delete(null);
    await turnOff();
    await turnOn();
    await ready();
    await cycles(10, true);
    const real0 = await settledMemory();
    await cycles(50, true);
    const real1 = await settledMemory();
    await cycles(50, true);
    await sleep(500);
    const real2 = await settledMemory();
    const perCycle = {
        shellAlone: Math.round((idle1 - idle0) / 50),
        withCat1: Math.round((real1 - real0) / 50),
        withCat2: Math.round((real2 - real1) / 50),
    };
    note('cyclesMemoryKo', {idle0, idle1, real0, real1, real2, perCycle});
    // La taille du processus est une mesure bruitée (± 1 Mo par série de 50) et inclut ce
    // que le Shell garde pour lui : c'est une alarme. Le contrôle strict est plus bas
    // (aucun objet d'un cycle passé ne reste vivant).
    check('100 cycles complets : moins de 250 Ko par cycle de taille de processus',
        (real2 - real0) - 2 * (idle1 - idle0) < 25600, JSON.stringify(perCycle));
    // Cycles coupés en plein démarrage : ce qui compte ici est qu'il ne reste rien.
    await cycles(20, false);
    await ready();
    check('après 130 cycles, un seul chat à l\'écran', roots().length === 1, roots().length);
    check('aucun acteur du chat n\'a survécu à un arrêt', leftovers === 0, leftovers);
    await turnOff();
    await settledMemory();
    const alive = past.filter(reference => reference.deref() !== undefined).length;
    check(`les ${TRACKED} objets du chat sont suivis à chacun des ${remembered} cycles complets`,
        remembered >= 100 && past.length === TRACKED * remembered, `${past.length} suivis`);
    check(`aucun objet des ${remembered} cycles passés ne reste vivant`, alive === 0, `${alive} sur ${past.length}`);
    await turnOn();
    await ready();
    check('après 50 cycles, aucune erreur', controller()._errors === 0, controller()._lastError ?? '');
    check('trois surveillances de dossier, pas plus', controller()._monitors.length <= 3, controller()._monitors.length);

    // ── événements arrivés pendant l'arrêt (écran verrouillé) ────────────────
    await turnOff();
    await fire({session_id: A, cwd: '/home/jonas/Dev/test', hook_event_name: 'Stop', last_assistant_message: 'Fini.'});
    await fire({session_id: B, cwd: '/home/jonas/Dev/game', hook_event_name: 'PermissionRequest', tool_name: 'Bash', tool_input: {command: 'dotnet build'}});
    await fire({session_id: C, cwd: '/home/jonas/Dev/test', hook_event_name: 'StopFailure', error: 'rate_limit'});
    // Une quatrième session a fini pendant l'arrêt, puis s'est remise au travail : son
    // événement de fin attend dans le dossier, et le registre, plus frais, la dit occupée.
    const D = 'dddddddd-0000-4000-8000-000000000004';
    await fire({session_id: D, cwd: '/home/jonas/Dev/test', hook_event_name: 'Stop', last_assistant_message: 'Fini.'});
    await sleep(300);
    const self = new Gio.Credentials().get_unix_pid();
    const startTime = new TextDecoder().decode(GLib.file_get_contents(`/proc/${self}/stat`)[1]).split(') ')[1].split(' ')[19];
    const registryFolder = `${GLib.get_home_dir()}/.claude/sessions`;
    GLib.file_set_contents(`${registryFolder}/${self}.json`, JSON.stringify({
        pid: self, sessionId: D, cwd: '/home/jonas/Dev/test', name: 'test-d4', nameSource: 'derived',
        status: 'busy', statusUpdatedAt: Date.now(), procStart: startTime, kind: 'interactive',
    }));
    await turnOn();
    await ready();
    const bubble = () => controller().view._bubble;
    await waitFor(() => bubble()?.actor.visible && bubble().actor.opacity === 255, 6000, 'bulle de retour');
    await sleep(400);
    // Pas de résumé « pendant ton absence » (Jonas, 01/12/2026) : la permission qui attend a
    // sa bulle ordinaire ; la fin de tour se tait, la pastille compte ce qui attend.
    const first = bubble()._title.text;
    check('au retour, pas de résumé : la permission qui attend a sa bulle ordinaire',
        /permission/.test(first) && !/absence/.test(first), first);
    const badge = controller().engine.view(Date.now()).badge;
    check('et la pastille compte la permission, l\'arrêt et la fin de tour', badge?.count === 3, JSON.stringify(badge));
    const fourth = controller().engine.view(Date.now()).sessions.find(session => session.id === D);
    check('un événement de fin ancien ne l\'emporte pas sur le registre, plus frais', fourth?.state === 'busy', fourth?.state);
    Gio.File.new_for_path(`${registryFolder}/${self}.json`).delete(null);
    check('les événements lus ont été retirés du dossier',
        Gio.File.new_for_path(`${GLib.get_user_runtime_dir()}/chat-meme/events`)
            .enumerate_children('standard::name', Gio.FileQueryInfoFlags.NONE, null).next_file(null) === null);
    await capture('10-retour');
    controller().engine.action({type: 'seenAll'}, Date.now());
    controller().engine.action({type: 'bubbleClosed'}, Date.now());
    controller().view.hideBubble(bubble().id);
    controller()._pump();

    // ── repos : aucun réveil ────────────────────────────────────────────────
    // On attend que le témoin de démarrage ait été retiré (10 s après le démarrage) :
    // c'est le dernier réveil dû au démarrage lui-même.
    await sleep(12000);
    const wakeups = controller()._scheduler.wakeups;
    const events = controller()._health.events;
    const registry = controller()._health.registry;
    await sleep(8000);
    check('au repos, le minuteur du chat ne se réveille pas', controller()._scheduler.wakeups === wakeups,
        `${controller()._scheduler.wakeups - wakeups} réveils en 8 s`);
    check('au repos, aucune lecture de fichier', controller()._health.events === events && controller()._health.registry === registry);
    note('deadlineAtRest', controller().engine.nextDeadline() - Date.now());

    // ── coupe-circuit : le fichier stop arrête le chat à chaud ──────────────
    GLib.file_set_contents(`${config}/stop`, '');
    await waitFor(() => roots().length === 0, 5000, 'chat arrêté par le fichier stop');
    check('le fichier stop arrête le chat sans désactiver l\'extension', extension().state === ExtensionState.ACTIVE);
    await turnOff();
    await turnOn();
    await sleep(800);
    check('tant que le fichier stop existe, le chat ne démarre pas', roots().length === 0, roots().length);
    Gio.File.new_for_path(`${config}/stop`).delete(null);
    await turnOff();

    // ── mode sans échec : un démarrage précédent interrompu ─────────────────
    const marker = `${GLib.get_user_state_dir()}/chat-meme/starting`;
    GLib.mkdir_with_parents(GLib.path_get_dirname(marker), 0o700);
    GLib.file_set_contents(marker, 'interrompu');
    await turnOn();
    await ready();
    await sleep(700);
    check('après un démarrage interrompu, le chat repart en mode sans échec', controller()._safe === true);
    check('en mode sans échec, le chat se montre malade', controller().view._pose === 'peek' || controller().view._propText === '🤒',
        `${controller().view._pose} ${controller().view._propText}`);
    check('en mode sans échec, aucune animation n\'est accordée', controller().view._time(500) === 0);
    await capture('11-sans-echec');
    await turnOff();
    check('un arrêt propre retire le témoin de démarrage', await waitFor(() => !GLib.file_test(marker, GLib.FileTest.EXISTS), 3000, 'témoin retiré'));
    await turnOn();
    await ready();
    check('le démarrage suivant est normal', controller()._safe === false);
    check('aucune erreur à la fin', controller()._errors === 0, controller()._lastError ?? '');
    finish();
}
