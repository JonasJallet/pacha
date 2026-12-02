// Le chef d'orchestre, essayé sur une plateforme tout en mémoire : démarrage,
// relecture du disque, coupe-circuit, mode sans échec, pannes, préférences, commandes.
import {assert, test} from './harness.js';
import {A, B, T0} from './fixtures.js';
import {PATHS, memoryPlatform, settle} from './memory-platform.js';
import {Conductor} from '../../core/conductor.js';

function hook(sessionId, event, fields = {}) {
    return JSON.stringify({session_id: sessionId, cwd: '/home/x/Dev/boutique', hook_event_name: event, ...fields});
}

function record(sessionId, pid, fields = {}) {
    return JSON.stringify({
        pid, sessionId, cwd: '/home/x/Dev/boutique', name: `boutique-${pid}`, nameSource: 'derived',
        status: 'idle', waitingFor: null, statusUpdatedAt: T0 - 1000, procStart: '1000', kind: 'interactive',
        ...fields,
    });
}

/** Démarre un chef d'orchestre ; `prepare` garnit le faux disque avant. */
async function boot(prepare = () => {}, {firstRun = false} = {}) {
    const platform = memoryPlatform();
    if (!firstRun)
        platform.mkdir(PATHS.runtime);
    prepare(platform);
    const conductor = new Conductor(platform);
    conductor.start();
    await settle();
    return {platform, conductor, view: platform.views[0] ?? null};
}

const kinds = view => view.bubbles.map(bubble => bubble.kind);
const sessionOf = (conductor, platform, id) => conductor.engine.view(platform.time).sessions.find(line => line.id === id);

// ───────────────────────────── démarrage ─────────────────────────────

test('chef d\'orchestre : au premier démarrage, il crée ses dossiers, la vue, et dit bonjour', async () => {
    const {platform, conductor, view} = await boot(() => {}, {firstRun: true});
    for (const folder of [PATHS.events, PATHS.status, PATHS.config, PATHS.state])
        assert.ok(platform.has(folder), `dossier ${folder}`);
    assert.ok(view, 'vue construite');
    assert.equal(view.options.settings.size, 128);
    assert.equal(view.options.safe, false);
    assert.equal(view.options.home, null);
    assert.equal(typeof view.options.onAction, 'function');
    assert.deepEqual(platform.watched().sort(), [PATHS.config, PATHS.events, PATHS.registry].sort());
    assert.deepEqual(kinds(view), [], 'aucune bulle avant le délai de pose');
    await platform.advance(1000);
    assert.deepEqual(kinds(view), ['hello']);
    assert.equal(conductor.errors, 0, conductor.lastError ?? '');
    conductor.stop();
});

test('chef d\'orchestre : pas de bonjour quand le chat a déjà tourné', async () => {
    const {platform, conductor, view} = await boot();
    await platform.advance(5000);
    assert.deepEqual(kinds(view), []);
    assert.equal(view.last().pose, 'hidden');
    conductor.stop();
});

test('chef d\'orchestre : sans dossier de registre, il ne le surveille pas et le dit', async () => {
    const platform = memoryPlatform({registry: false});
    platform.mkdir(PATHS.runtime);
    const conductor = new Conductor(platform);
    conductor.start();
    await settle();
    assert.deepEqual(platform.watched().sort(), [PATHS.config, PATHS.events].sort());
    assert.equal(conductor.health.registryFound, false);
    assert.match(platform.views[0].options.describeHealth(), /registre des sessions introuvable/);
    conductor.stop();
});

test('chef d\'orchestre : des données illisibles empêchent le démarrage, sans exception', async () => {
    const {platform, conductor, view} = await boot(p => p.put(`${PATHS.data}/langues/fr.json`, '{cassé'));
    assert.equal(view, null);
    assert.equal(conductor.alive, false);
    assert.equal(platform.failures.length, 1);
    assert.match(platform.failures[0], /démarrage impossible/);
    assert.equal(platform.stops, 1);
});

test('chef d\'orchestre : les réglages et préférences de l\'utilisateur sont pris au démarrage', async () => {
    const {platform, conductor, view} = await boot(p => {
        p.put(PATHS.userSettings, {size: 144});
        p.put(PATHS.prefs, {discreet: true, quiet: true, home: 0.25});
    });
    assert.equal(view.options.settings.size, 144);
    assert.deepEqual(view.options.home, {screen: null, fraction: 0.25}, 'l\'ancien nombre : une fraction sur l\'écran principal');
    const state = conductor.engine.view(platform.time);
    assert.equal(state.discreet, true);
    assert.equal(state.quiet, true);
    conductor.stop();
});

// ───────────────────────────── relecture du disque ─────────────────────────────

test('chef d\'orchestre : le titre de la session vient de la fin de son journal', async () => {
    const journal = `/home/.claude/projects/-home-x-Dev-private/${A}.jsonl`;
    const {conductor, view} = await boot(p => {
        p.put(`${PATHS.registry}/101.json`, record(A, 101, {cwd: '/home/x/Dev/private', name: 'private-79'}));
        p.put(journal, `{"type":"user"}\n{"type":"ai-title","aiTitle":"Refonte des factures","sessionId":"${A}"}\n`);
    });
    const line = view.last().sessions.find(session => session.id === A);
    assert.equal(line?.name, 'Refonte des factures', JSON.stringify(line));
    conductor.stop();
});

test('chef d\'orchestre : sans journal, la session garde le nom de son dossier', async () => {
    const {conductor, view} = await boot(p => {
        p.put(`${PATHS.registry}/101.json`, record(A, 101, {cwd: '/home/x/Dev/private', name: 'private-79'}));
    });
    assert.equal(view.last().sessions.find(session => session.id === A)?.name, 'private');
    assert.equal(conductor.errors, 0);
    conductor.stop();
});

test('chef d\'orchestre : après l\'arrêt, pas de résumé ; la session qui attend a sa bulle', async () => {
    const {platform, conductor, view} = await boot(p => {
        p.put(`${PATHS.events}/1.json`, hook(A, 'UserPromptSubmit', {prompt: 'x'}), T0 - 60000);
        p.put(`${PATHS.events}/2.json`, hook(A, 'Stop', {last_assistant_message: 'C\'est fait.'}), T0 - 30000);
        p.put(`${PATHS.events}/3.json`, hook(B, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'ls'}}), T0 - 20000);
        p.put(`${PATHS.registry}/101.json`, record(A, 101, {statusUpdatedAt: T0 - 30000}));
        p.put(`${PATHS.registry}/102.json`, record(B, 102, {status: 'waiting', waitingFor: 'permission prompt', statusUpdatedAt: T0 - 20000}));
    });
    assert.deepEqual(kinds(view), [], 'rien ne sort pendant la relecture');
    assert.equal(conductor.health.events, 3);
    assert.deepEqual([1, 2, 3].map(n => platform.has(`${PATHS.events}/${n}.json`)), [false, false, false], 'événements lus puis supprimés');
    assert.equal(sessionOf(conductor, platform, A).state, 'done');
    assert.equal(sessionOf(conductor, platform, B).state, 'permission');
    await platform.advance(1000);
    assert.deepEqual(kinds(view), ['permission']);
    assert.equal(view.last().badge.count, 2);
    assert.equal(conductor.errors, 0, conductor.lastError ?? '');
    conductor.stop();
});

test('chef d\'orchestre : le registre, plus frais, corrige ce que disent de vieux événements', async () => {
    const {platform, conductor} = await boot(p => {
        p.put(`${PATHS.events}/1.json`, hook(A, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'ls'}}), T0 - 600000);
        p.put(`${PATHS.registry}/101.json`, record(A, 101, {status: 'idle', statusUpdatedAt: T0 - 5000}));
    });
    assert.equal(sessionOf(conductor, platform, A).state, 'done', 'la permission d\'il y a dix minutes n\'est plus en attente');
    conductor.stop();
});

test('chef d\'orchestre : les événements en attente sont joués du plus ancien au plus récent', async () => {
    const {platform, conductor} = await boot(p => {
        // Noms dans le désordre : seule l'heure du fichier compte.
        p.put(`${PATHS.events}/9.json`, hook(A, 'UserPromptSubmit', {prompt: 'x'}), T0 - 50000);
        p.put(`${PATHS.events}/1.json`, hook(A, 'Stop', {last_assistant_message: 'Fini.'}), T0 - 10000);
    });
    assert.equal(sessionOf(conductor, platform, A).state, 'done');
    conductor.stop();
});

test('chef d\'orchestre : une session du registre dont le processus a disparu est oubliée', async () => {
    const {platform, conductor} = await boot(p => {
        p.put(`${PATHS.registry}/101.json`, record(A, 101, {status: 'busy'}));
        p.processes.set(101, {state: 'missing'});
    });
    assert.equal(sessionOf(conductor, platform, A), undefined);
    conductor.stop();
});

test('chef d\'orchestre : une heure de départ inconnue ne fait pas oublier la session', async () => {
    const {platform, conductor} = await boot(p => {
        p.put(`${PATHS.registry}/101.json`, record(A, 101, {status: 'busy'}));
        p.processes.set(101, {state: 'running', startTime: null, ppid: null});
    });
    assert.equal(sessionOf(conductor, platform, A).state, 'busy');
    conductor.stop();
});

test('chef d\'orchestre : l\'état est repris d\'un démarrage à l\'autre', async () => {
    const {platform, conductor} = await boot();
    platform.drop(PATHS.events, '1.json', hook(A, 'UserPromptSubmit', {prompt: 'x'}));
    await platform.advance(100);
    assert.equal(sessionOf(conductor, platform, A).state, 'busy');
    conductor.stop();
    await settle();
    assert.ok(platform.json(PATHS.snapshot), 'état sauvegardé à l\'arrêt');
    const next = new Conductor(platform);
    next.start();
    await settle();
    assert.equal(sessionOf(next, platform, A).state, 'busy');
    next.stop();
});

// ───────────────────────────── événements en marche ─────────────────────────────

test('chef d\'orchestre : un événement déposé en marche fait parler le chat', async () => {
    const {platform, conductor, view} = await boot();
    platform.drop(PATHS.events, '1.json', hook(A, 'UserPromptSubmit', {prompt: 'x'}));
    platform.drop(PATHS.events, '2.json', hook(A, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'npm test'}}));
    await platform.advance(1000);
    assert.deepEqual(kinds(view), ['permission']);
    assert.equal(view.last().badge.tone, 'urgent');
    assert.equal(platform.has(`${PATHS.events}/1.json`), false);
    assert.equal(conductor.health.events, 2);
    assert.equal(platform.history.entries.length, 1, 'la bulle est rangée dans la liste du système');
    conductor.stop();
});

test('chef d\'orchestre : seul un fichier écrit et fermé est lu', async () => {
    const {platform, conductor} = await boot();
    platform.put(`${PATHS.events}/1.json`, hook(A, 'UserPromptSubmit', {prompt: 'x'}));
    platform.emit(PATHS.events, '1.json', 'changed');
    await platform.advance(500);
    assert.equal(conductor.health.events, 0);
    platform.emit(PATHS.events, '1.json', 'written');
    await platform.advance(500);
    assert.equal(conductor.health.events, 1);
    conductor.stop();
});

test('chef d\'orchestre : un événement tout frais et tronqué est relu une fois, un peu plus tard', async () => {
    const {platform, conductor} = await boot();
    const whole = hook(A, 'Stop', {last_assistant_message: 'Tout est en place. Tu valides ?'});
    platform.drop(PATHS.events, '1.json', whole.slice(0, 60));
    await settle();
    assert.equal(conductor.health.events, 0, 'pas encore compté : une relecture est prévue');
    assert.ok(platform.has(`${PATHS.events}/1.json`), 'le fichier reste en place jusqu\'à la relecture');
    platform.put(`${PATHS.events}/1.json`, whole);
    await platform.advance(200);
    assert.equal(conductor.health.events, 1);
    assert.equal(conductor.health.unreadable, 0);
    assert.equal(sessionOf(conductor, platform, A).state, 'question', 'la fin du message, arrivée après coup, est lue');
    assert.equal(platform.has(`${PATHS.events}/1.json`), false);
    conductor.stop();
});

test('chef d\'orchestre : resté tronqué, l\'événement est repris pour ce qu\'il contient', async () => {
    const {platform, conductor} = await boot();
    const whole = hook(A, 'Stop', {last_assistant_message: 'Tout est en place. Tu valides ?'});
    platform.drop(PATHS.events, '1.json', whole.slice(0, whole.length - 12));
    await platform.advance(200);
    assert.equal(conductor.health.events, 1);
    assert.equal(conductor.health.unreadable, 0);
    assert.ok(sessionOf(conductor, platform, A), 'la session est connue malgré la coupure');
    conductor.stop();
});

test('chef d\'orchestre : un événement en attente au démarrage n\'est jamais relu deux fois', async () => {
    const whole = hook(A, 'Stop', {last_assistant_message: 'Fini.'});
    const {platform, conductor} = await boot(p => p.put(`${PATHS.events}/1.json`, whole.slice(0, whole.length - 5), T0 - 5000));
    assert.equal(conductor.health.events, 1, 'lu d\'un coup pendant la relecture du disque');
    assert.equal(platform.alarms().some(alarm => alarm.at - platform.time === 150), false);
    conductor.stop();
});

test('chef d\'orchestre : un fichier illisible est compté et supprimé', async () => {
    const {platform, conductor} = await boot();
    platform.drop(PATHS.events, '1.json', 'pas du json');
    await platform.advance(300);
    assert.equal(conductor.health.unreadable, 1);
    assert.equal(platform.has(`${PATHS.events}/1.json`), false);
    assert.equal(conductor.errors, 0);
    conductor.stop();
});

// ───────────────────────────── registre et barre d'état ─────────────────────────────

test('chef d\'orchestre : les signaux du registre sont regroupés avant lecture', async () => {
    const {platform, conductor} = await boot();
    platform.put(`${PATHS.registry}/101.json`, record(A, 101, {status: 'busy', statusUpdatedAt: T0}));
    for (const type of ['changed', 'changed', 'written'])
        platform.emit(PATHS.registry, '101.json', type);
    platform.emit(PATHS.registry, 'autre.txt', 'written');
    await platform.advance(100);
    assert.equal(conductor.health.registry, 0, 'rien avant 120 ms');
    await platform.advance(50);
    assert.equal(conductor.health.registry, 1, 'une seule lecture pour trois signaux');
    assert.equal(sessionOf(conductor, platform, A).state, 'busy');
    conductor.stop();
});

test('chef d\'orchestre : une fiche du registre supprimée retire la session', async () => {
    const {platform, conductor} = await boot(p => p.put(`${PATHS.registry}/101.json`, record(A, 101, {status: 'busy'})));
    assert.ok(sessionOf(conductor, platform, A));
    platform.files.remove(`${PATHS.registry}/101.json`);
    platform.emit(PATHS.registry, '101.json', 'deleted');
    await platform.advance(200);
    assert.equal(sessionOf(conductor, platform, A), undefined);
    conductor.stop();
});

test('chef d\'orchestre : la copie de la barre d\'état est lue un peu après l\'événement', async () => {
    const {platform, conductor} = await boot();
    platform.put(`${PATHS.status}/${A}.json`, {session_id: A, session_name: 'Migration', context_window: {used_percentage: 60}});
    platform.drop(PATHS.events, '1.json', hook(A, 'UserPromptSubmit', {prompt: 'x'}));
    await platform.advance(1000);
    assert.equal(sessionOf(conductor, platform, A).contextPct, null, 'pas avant 1,2 s');
    await platform.advance(400);
    assert.equal(sessionOf(conductor, platform, A).contextPct, 60);
    assert.equal(sessionOf(conductor, platform, A).name, 'Migration');
    conductor.stop();
});

test('chef d\'orchestre : la fin d\'une session supprime sa copie de barre d\'état', async () => {
    const {platform, conductor} = await boot();
    platform.put(`${PATHS.status}/${A}.json`, {session_id: A});
    platform.drop(PATHS.events, '1.json', hook(A, 'UserPromptSubmit', {prompt: 'x'}));
    await platform.advance(100);
    platform.drop(PATHS.events, '2.json', hook(A, 'SessionEnd', {reason: 'exit'}));
    await platform.advance(100);
    assert.equal(platform.has(`${PATHS.status}/${A}.json`), false);
    conductor.stop();
});

// ───────────────────────────── coupe-circuit et mode sans échec ─────────────────────────────

test('chef d\'orchestre : le fichier stop empêche tout démarrage', async () => {
    const {platform, conductor, view} = await boot(p => p.put(PATHS.stop, ''));
    assert.equal(view, null, 'aucune vue');
    assert.equal(conductor.alive, false);
    assert.equal(platform.has(PATHS.events), false, 'rien n\'est créé');
    assert.deepEqual(platform.watched(), []);
    assert.equal(platform.stops, 1);
    assert.match(platform.logs.join('\n'), /à l'arrêt/);
});

test('chef d\'orchestre : le fichier stop déposé en marche arrête le chat', async () => {
    const {platform, conductor, view} = await boot();
    platform.drop(PATHS.config, 'stop', '');
    await platform.advance(300);
    assert.equal(conductor.alive, true, 'pas avant le délai de regroupement');
    await platform.advance(200);
    assert.equal(conductor.alive, false);
    assert.equal(view.destroyed, true);
    assert.deepEqual(platform.watched(), []);
    assert.equal(platform.alarms().length, 0, 'plus aucun minuteur');
    assert.equal(platform.stops, 1);
    assert.ok(platform.json(PATHS.health), 'dernier état écrit');
    assert.equal(platform.has(PATHS.marker), false, 'arrêt propre : témoin retiré');
});

test('chef d\'orchestre : le témoin de démarrage est posé, puis retiré après dix secondes', async () => {
    const {platform, conductor} = await boot();
    assert.ok(platform.has(PATHS.marker));
    await platform.advance(9000);
    assert.ok(platform.has(PATHS.marker));
    await platform.advance(1500);
    assert.equal(platform.has(PATHS.marker), false);
    conductor.stop();
});

test('chef d\'orchestre : après un démarrage interrompu, le suivant est en mode sans échec', async () => {
    const first = await boot(() => {}, {firstRun: true});
    // Le premier chef d'orchestre disparaît sans arrêt propre : son témoin reste.
    const conductor = new Conductor(first.platform);
    first.platform.views.length = 0;
    conductor.start();
    await settle();
    const [view] = first.platform.views;
    assert.equal(conductor.safe, true);
    assert.equal(view.options.safe, true);
    assert.match(first.platform.warnings.join('\n'), /mode sans échec/);
    assert.match(view.options.describeHealth(), /mode sans échec/);
    conductor.stop();
    await settle();
    const next = new Conductor(first.platform);
    next.start();
    await settle();
    assert.equal(next.safe, false, 'après un arrêt propre, le démarrage suivant est normal');
    next.stop();
    first.conductor.stop();
});

test('chef d\'orchestre : en mode sans échec, pas de bonjour même au premier démarrage', async () => {
    const {platform, conductor, view} = await boot(p => p.put(PATHS.marker, '1'), {firstRun: true});
    assert.equal(conductor.safe, true);
    await platform.advance(2000);
    assert.deepEqual(kinds(view), []);
    conductor.stop();
});

// ───────────────────────────── pannes ─────────────────────────────

test('chef d\'orchestre : cinq erreurs rendent le chat malade, vingt-cinq l\'arrêtent', async () => {
    const {platform, conductor, view} = await boot();
    // Chaque événement lu échoue à la suppression de son fichier : une erreur par événement.
    platform.failing.push((operation, path) => operation === 'remove' && path.startsWith(PATHS.events));
    for (let n = 1; n <= 4; n++)
        platform.drop(PATHS.events, `${n}.json`, hook(A, 'UserPromptSubmit', {prompt: 'x'}));
    await platform.advance(100);
    assert.equal(conductor.errors, 4);
    assert.equal(conductor.engine.view(platform.time).sick, false);
    platform.drop(PATHS.events, '5.json', hook(A, 'UserPromptSubmit', {prompt: 'x'}));
    await platform.advance(100);
    assert.equal(conductor.errors, 5);
    assert.equal(conductor.engine.view(platform.time).sick, true);
    assert.equal(view.last().mood, 'malade');
    assert.deepEqual(kinds(view), ['sick'], 'le chat dit qu\'il ne voit plus bien');
    for (let n = 6; n <= 24; n++)
        platform.drop(PATHS.events, `${n}.json`, hook(A, 'UserPromptSubmit', {prompt: 'x'}));
    await platform.advance(100);
    assert.equal(conductor.errors, 24);
    assert.equal(conductor.alive, true);
    platform.drop(PATHS.events, '25.json', hook(A, 'UserPromptSubmit', {prompt: 'x'}));
    await platform.advance(100);
    assert.equal(conductor.errors, 25);
    assert.equal(conductor.alive, false);
    assert.equal(view.destroyed, true);
    assert.match(platform.warnings.join('\n'), /trop d'erreurs/);
    assert.equal(platform.stops, 1);
});

test('chef d\'orchestre : une erreur dans la vue est comptée, pas propagée', async () => {
    const {platform, conductor, view} = await boot();
    view.showBubble = () => {
        throw new Error('vue cassée');
    };
    platform.drop(PATHS.events, '1.json', JSON.stringify({chat_meme: 'test'}));
    await platform.advance(100);
    assert.equal(conductor.errors, 1);
    assert.equal(conductor.lastError, 'vue cassée');
    assert.equal(conductor.alive, true);
    conductor.stop();
});

test('chef d\'orchestre : une lecture annulée par l\'arrêt n\'est pas une erreur', async () => {
    const platform = memoryPlatform();
    platform.mkdir(PATHS.runtime);
    const conductor = new Conductor(platform);
    conductor.start();
    conductor.stop();
    await settle();
    assert.equal(conductor.errors, 0);
    assert.equal(platform.failures.length, 0);
    assert.equal(platform.views.length, 0);
    assert.equal(platform.stops, 1);
});

test('chef d\'orchestre : un moteur qui redemande la main sans arrêt est ralenti', async () => {
    const {platform, conductor} = await boot();
    const engine = conductor.engine;
    const tick = engine.tick.bind(engine);
    let ticks = 0;
    engine.tick = at => {
        ticks++;
        return tick(at);
    };
    engine.nextDeadline = () => platform.time + 1;
    conductor.pump();
    await platform.advance(200);
    assert.equal(conductor.errors, 1);
    assert.match(conductor.lastError, /échéances trop rapprochées/);
    assert.equal(ticks, 20, 'vingt réveils rapprochés sont tolérés');
    await platform.advance(4000);
    assert.equal(ticks, 20, 'puis le moteur n\'est plus réveillé avant cinq secondes');
    await platform.advance(1200);
    assert.equal(ticks, 21);
    conductor.stop();
});

test('chef d\'orchestre : l\'historique en panne ne casse rien et n\'est plus sollicité', async () => {
    const {platform, conductor, view} = await boot();
    let calls = 0;
    platform.history.add = () => {
        calls++;
        throw new Error('liste indisponible');
    };
    platform.drop(PATHS.events, '1.json', hook(A, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'ls'}}));
    platform.drop(PATHS.events, '2.json', hook(B, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'ls'}}));
    await platform.advance(1000);
    view.options.onAction({type: 'bubbleClosed'});
    await platform.advance(5000);
    assert.equal(kinds(view).filter(kind => kind === 'permission').length, 2);
    assert.equal(calls, 1);
    assert.equal(conductor.errors, 1);
    conductor.stop();
});

// ───────────────────────────── surveillances ─────────────────────────────

test('chef d\'orchestre : un dossier surveillé qui disparaît n\'est plus surveillé', async () => {
    const {platform, conductor} = await boot(p => p.mkdir(PATHS.portraits));
    assert.ok(platform.watched().includes(PATHS.portraits));
    assert.ok(conductor.portraitsWatch);
    platform.rmdir(PATHS.portraits);
    platform.emit(PATHS.portraits, 'portraits', 'gone');
    await settle();
    assert.equal(platform.watched().includes(PATHS.portraits), false);
    assert.equal(conductor.portraitsWatch, null);
    assert.equal(conductor.watches.length, 3);
    assert.equal(conductor.errors, 0);
    conductor.stop();
});

test('chef d\'orchestre : le dossier des portraits est surveillé dès qu\'il apparaît', async () => {
    const {platform, conductor, view} = await boot();
    assert.equal(conductor.portraitsWatch, null);
    platform.mkdir(PATHS.portraits);
    platform.portraits = {calme: 'image'};
    platform.emit(PATHS.config, 'portraits', 'changed');
    await platform.advance(500);
    assert.ok(conductor.portraitsWatch);
    assert.deepEqual(view.calls.filter(call => call[0] === 'setPortraits').pop(), ['setPortraits', {calme: 'image'}]);
    conductor.stop();
});

test('chef d\'orchestre : des portraits impossibles à surveiller n\'empêchent pas de relire les réglages', async () => {
    const {platform, conductor, view} = await boot();
    const watch = platform.watch;
    platform.watch = (folder, onChange) => {
        if (folder === PATHS.portraits)
            throw new Error('surveillance impossible');
        return watch(folder, onChange);
    };
    platform.mkdir(PATHS.portraits);
    platform.drop(PATHS.config, 'settings.json', JSON.stringify({settleMs: 150}));
    await platform.advance(500);
    assert.equal(conductor.settings.settleMs, 150, 'les réglages sont pris malgré tout');
    assert.equal(view.calls.filter(call => call[0] === 'applySettings').length, 1);
    assert.equal(conductor.portraitsWatch, null);
    assert.equal(conductor.errors, 0, conductor.lastError ?? '');
    assert.equal(platform.warnings.filter(line => /portraits/.test(line)).length, 1, platform.warnings.join(' | '));
    // La panne est dite une fois, pas à chaque relecture.
    platform.drop(PATHS.config, 'settings.json', JSON.stringify({settleMs: 200}));
    await platform.advance(500);
    assert.equal(conductor.settings.settleMs, 200);
    assert.equal(platform.warnings.filter(line => /portraits/.test(line)).length, 1);
    conductor.stop();
});

test('chef d\'orchestre : des portraits impossibles à surveiller au démarrage ne comptent pas comme une panne', async () => {
    const platform = memoryPlatform();
    platform.mkdir(PATHS.runtime);
    platform.mkdir(PATHS.portraits);
    const watch = platform.watch;
    platform.watch = (folder, onChange) => {
        if (folder === PATHS.portraits)
            throw new Error('surveillance impossible');
        return watch(folder, onChange);
    };
    const conductor = new Conductor(platform);
    conductor.start();
    await settle();
    assert.equal(conductor.alive, true);
    assert.equal(conductor.errors, 0, conductor.lastError ?? '');
    assert.equal(platform.warnings.filter(line => /portraits/.test(line)).length, 1);
    conductor.stop();
});

test('chef d\'orchestre : les réglages sont relus à chaud', async () => {
    const {platform, conductor, view} = await boot();
    platform.drop(PATHS.config, 'settings.json', JSON.stringify({settleMs: 150}));
    platform.emit(PATHS.config, 'sans-rapport.txt', 'written');
    await platform.advance(500);
    assert.equal(conductor.settings.settleMs, 150);
    assert.equal(view.calls.filter(call => call[0] === 'applySettings').length, 1);
    conductor.stop();
});

// ───────────────────────────── préférences, gestes, commandes ─────────────────────────────

test('chef d\'orchestre : silence et mode discret sont gardés dans les préférences', async () => {
    const {platform, conductor, view} = await boot();
    platform.drop(PATHS.events, '1.json', hook(A, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'ls'}}));
    await platform.advance(1000);
    assert.equal(platform.history.entries.length, 1);
    view.options.onAction({type: 'quiet', value: true});
    view.options.onAction({type: 'discreet', value: true});
    await settle();
    assert.deepEqual(platform.json(PATHS.prefs), {quiet: true, discreet: true});
    assert.equal(view.last().quiet, true);
    assert.equal(view.last().discreet, true);
    assert.equal(platform.history.entries.length, 0, 'le mode discret vide la liste du système');
    view.options.onAction({type: 'quiet', value: false});
    await settle();
    assert.equal(view.last().quiet, false);
    assert.equal(platform.json(PATHS.prefs).quiet, false);
    conductor.stop();
});

test('chef d\'orchestre : pelage, motif, sons et volume sont gardés et renvoyés à la vue', async () => {
    const {platform, conductor, view} = await boot();
    assert.deepEqual(view.options.prefs, {coat: null, pattern: null, sound: true, volume: 50, closeMs: 10000, language: 'fr', hooked: null, languageShown: 'fr', languageSystem: 'fr'});
    view.options.onAction({type: 'coat', value: 'roux'});
    view.options.onAction({type: 'pattern', value: 'tigre'});
    view.options.onAction({type: 'sound', value: false});
    view.options.onAction({type: 'volume', value: 30});
    await settle();
    const prefs = platform.json(PATHS.prefs);
    assert.deepEqual({coat: prefs.coat, pattern: prefs.pattern, sound: prefs.sound, volume: prefs.volume},
        {coat: 'roux', pattern: 'tigre', sound: false, volume: 30});
    const sent = view.calls.filter(call => call[0] === 'applyPrefs');
    assert.equal(sent.length, 4, 'un envoi par choix');
    assert.deepEqual(sent[sent.length - 1][1], {coat: 'roux', pattern: 'tigre', sound: false, volume: 30, closeMs: 10000, language: 'fr', hooked: null, languageShown: 'fr', languageSystem: 'fr'});
    conductor.stop();
});

test('chef d\'orchestre : la durée de fermeture est gardée et suivie', async () => {
    const {platform, conductor, view} = await boot();
    assert.equal(view.options.prefs.closeMs, 10000, '10 s au départ');
    view.options.onAction({type: 'closeMs', value: 5000});
    await settle();
    assert.equal(platform.json(PATHS.prefs).closeMs, 5000);
    const sent = view.calls.filter(call => call[0] === 'applyPrefs');
    assert.equal(sent[sent.length - 1][1].closeMs, 5000);
    platform.drop(PATHS.events, '1.json', hook(A, 'Stop', {last_assistant_message: 'Fini.'}));
    await platform.advance(2000);
    const shown = view.bubbles[view.bubbles.length - 1];
    assert.ok(shown && shown.hideAt - platform.time <= 5000 && shown.hideAt - platform.time > 3000, JSON.stringify(shown));
    conductor.stop();
});

test('chef d\'orchestre : « Jamais » se garde', async () => {
    const first = await boot();
    first.view.options.onAction({type: 'closeMs', value: null});
    await settle();
    assert.equal(first.platform.json(PATHS.prefs).closeMs, null);
    first.conductor.stop();
    const again = await boot(p => p.put(PATHS.prefs, {closeMs: null}));
    assert.equal(again.view.options.prefs.closeMs, null);
    again.conductor.stop();
});

test('chef d\'orchestre : une durée abîmée vaut 10 s', async () => {
    for (const bad of [7, '5 s', 12345, -1]) {
        const {conductor, view} = await boot(p => p.put(PATHS.prefs, {closeMs: bad}));
        assert.equal(view.options.prefs.closeMs, 10000, JSON.stringify(bad));
        conductor.stop();
    }
});

test('chef d\'orchestre : un choix invalide est ignoré', async () => {
    const {platform, conductor, view} = await boot(p => p.put(PATHS.prefs, {coat: 'noir'}));
    for (const action of [{type: 'volume', value: 150}, {type: 'volume', value: 12.5}, {type: 'sound', value: 'oui'},
        {type: 'coat', value: 42}, {type: 'pattern', value: '../x'}, {type: 'coat', value: 'A'},
        {type: 'closeMs', value: 12345}, {type: 'closeMs', value: '10 s'}])
        view.options.onAction(action);
    await settle();
    assert.equal(view.calls.filter(call => call[0] === 'applyPrefs').length, 0);
    assert.deepEqual(platform.json(PATHS.prefs), {coat: 'noir'});
    conductor.stop();
});

test('chef d\'orchestre : des préférences abîmées donnent les défauts', async () => {
    const {conductor, view} = await boot(p => p.put(PATHS.prefs, {coat: 42, pattern: '../x', volume: 'fort', sound: null}));
    assert.deepEqual(view.options.prefs, {coat: null, pattern: null, sound: true, volume: 50, closeMs: 10000, language: 'fr', hooked: null, languageShown: 'fr', languageSystem: 'fr'});
    conductor.stop();
});

test('chef d\'orchestre : une vue sans applyPrefs (l\'extension GNOME) ne casse rien', async () => {
    const {platform, conductor, view} = await boot();
    delete view.applyPrefs;
    view.options.onAction({type: 'volume', value: 20});
    await settle();
    assert.equal(platform.json(PATHS.prefs).volume, 20);
    assert.equal(conductor.errors, 0);
    conductor.stop();
});

test('chef d\'orchestre : le « Ne pas déranger » du système vaut silence, sans effacer celui du chat', async () => {
    const {platform, conductor, view} = await boot();
    platform.setDnd(true);
    assert.equal(view.last().quiet, true);
    platform.setDnd(false);
    assert.equal(view.last().quiet, false);
    view.options.onAction({type: 'quiet', value: true});
    platform.setDnd(true);
    platform.setDnd(false);
    assert.equal(view.last().quiet, true, 'le silence demandé au chat reste');
    conductor.stop();
    assert.equal(platform.dndWatchers.length, 0, 'surveillance retirée à l\'arrêt');
});

test('chef d\'orchestre : la place du chat est gardée, puis oubliée sur demande', async () => {
    const {platform, conductor, view} = await boot();
    view.options.onAction({type: 'home', fraction: 0.4});
    await settle();
    assert.deepEqual(platform.json(PATHS.prefs).home, {screen: null, fraction: 0.4});
    view.options.onAction({type: 'resetHome'});
    await settle();
    assert.equal(platform.json(PATHS.prefs).home, null);
    assert.ok(view.calls.includes('resetHome'));
    conductor.stop();
});

test('chef d\'orchestre : la place retient son écran', async () => {
    const first = await boot();
    first.view.options.onAction({type: 'home', screen: 'DP-1', fraction: 0.4});
    await settle();
    assert.deepEqual(first.platform.json(PATHS.prefs).home, {screen: 'DP-1', fraction: 0.4});
    first.conductor.stop();
    const second = await boot(p => p.put(PATHS.prefs, {home: {screen: 'DP-1', fraction: 0.4}}));
    assert.deepEqual(second.view.options.home, {screen: 'DP-1', fraction: 0.4});
    second.conductor.stop();
});

test('chef d\'orchestre : une place abîmée vaut null, et ne s\'enregistre pas', async () => {
    for (const broken of [{screen: 3, fraction: 0.5}, {screen: 'DP-1', fraction: 2}, {screen: 'x'.repeat(65), fraction: 0.5}, 'x', -0.5]) {
        const {conductor, view} = await boot(p => p.put(PATHS.prefs, {home: broken}));
        assert.equal(view.options.home, null, JSON.stringify(broken));
        conductor.stop();
    }
    const {platform, conductor, view} = await boot();
    view.options.onAction({type: 'home', screen: 7, fraction: 0.5});
    view.options.onAction({type: 'home', screen: 'DP-1', fraction: 'loin'});
    await settle();
    assert.equal(platform.json(PATHS.prefs)?.home ?? null, null);
    conductor.stop();
});

test('chef d\'orchestre : la commande « home » renvoie le chat dans son coin', async () => {
    const {platform, conductor, view} = await boot(p => p.put(PATHS.prefs, {home: 0.3}));
    assert.deepEqual(view.options.home, {screen: null, fraction: 0.3});
    platform.drop(PATHS.events, 'commande-1.json', JSON.stringify({chat_meme: 'home'}));
    await settle();
    assert.ok(view.calls.includes('resetHome'), JSON.stringify(view.calls));
    assert.equal(platform.json(PATHS.prefs).home, null);
    assert.equal(conductor.errors, 0, conductor.lastError ?? '');
    conductor.stop();
});

test('chef d\'orchestre : « Y aller » marque la session vue et demande sa fenêtre à la plateforme', async () => {
    const {platform, conductor, view} = await boot(p => p.put(`${PATHS.registry}/101.json`, record(A, 101, {status: 'busy'})));
    platform.drop(PATHS.events, '1.json', hook(A, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'ls'}}));
    await platform.advance(1000);
    assert.equal(view.last().badge.count, 1);
    view.options.onAction({type: 'go', sessionId: A});
    await settle();
    assert.equal(view.last().badge, null);
    assert.equal(platform.went.length, 1);
    assert.equal(platform.went[0].line.pid, 101);
    assert.equal(platform.went[0].settings.terminalApp, 'dev.warp.Warp.desktop');
    conductor.stop();
});

test('chef d\'orchestre : les gestes de jeu et de caresse sont transmis', async () => {
    const {platform, conductor, view} = await boot();
    view.options.onAction({type: 'play'});
    assert.ok(view.calls.includes('startPlay'));
    view.options.onAction({type: 'playEnd', n: 3});
    view.options.onAction({type: 'pet'});
    await platform.advance(100);
    assert.deepEqual(kinds(view), [], 'ni score ni mot doux');
    assert.equal(conductor.errors, 0, conductor.lastError ?? '');
    conductor.stop();
});

test('chef d\'orchestre : les commandes déposées par la ligne de commande sont exécutées', async () => {
    const {platform, conductor, view} = await boot();
    const send = (name, command, argument) =>
        platform.drop(PATHS.events, `commande-${name}.json`, JSON.stringify({chat_meme: command, argument}));
    send(1, 'test');
    await platform.advance(100);
    assert.deepEqual(kinds(view), ['test']);
    send(2, 'pet');
    send(3, 'play');
    send(4, 'quiet', 'on');
    send(5, 'discreet', 'on');
    send(6, 'dump');
    await platform.advance(100);
    assert.ok(view.calls.includes('pet') && view.calls.includes('startPlay'));
    assert.equal(view.last().quiet, true);
    assert.equal(view.last().discreet, true);
    const health = platform.json(PATHS.health);
    assert.equal(health.version, 'essai');
    assert.equal(health.alive, true);
    assert.ok(Array.isArray(health.journal) && health.view.sessions, 'diagnostic complet');
    send(7, 'quiet', 'off');
    send(8, 'inconnue');
    await platform.advance(100);
    assert.equal(view.last().quiet, false);
    assert.equal(conductor.errors, 0, conductor.lastError ?? '');
    conductor.stop();
});

test('chef d\'orchestre : la commande « vu » vide la pastille', async () => {
    const {platform, conductor, view} = await boot();
    platform.drop(PATHS.events, '1.json', hook(A, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'ls'}}));
    await platform.advance(1000);
    assert.equal(view.last().badge.count, 1);
    platform.drop(PATHS.events, 'commande-1.json', JSON.stringify({chat_meme: 'seen'}));
    await platform.advance(100);
    assert.equal(view.last().badge, null);
    conductor.stop();
});

test('chef d\'orchestre : une commande restée en attente trop longtemps n\'est pas exécutée', async () => {
    const {platform, conductor, view} = await boot(p => {
        p.put(`${PATHS.events}/commande-1.json`, JSON.stringify({chat_meme: 'test'}), T0 - 60000);
        p.put(`${PATHS.events}/commande-2.json`, JSON.stringify({chat_meme: 'pet'}), T0 - 5000);
    });
    await platform.advance(1000);
    assert.deepEqual(kinds(view), [], 'l\'essai d\'il y a une minute est ignoré');
    assert.ok(view.calls.includes('pet'), 'la commande récente est exécutée');
    conductor.stop();
});

// ───────────────────────────── frontière avec l'hôte ─────────────────────────────

/** Vrai si la valeur peut partir telle quelle dans un message : ni fonction, ni objet du moteur. */
function assertPlain(value, where) {
    if (value === null || typeof value === 'string' || typeof value === 'boolean')
        return;
    if (typeof value === 'number') {
        assert.ok(Number.isFinite(value), `${where} : nombre non fini`);
        return;
    }
    assert.ok(typeof value === 'object', `${where} : ${typeof value}`);
    if (Array.isArray(value)) {
        value.forEach((item, index) => assertPlain(item, `${where}[${index}]`));
        return;
    }
    assert.ok([Object.prototype, null].includes(Object.getPrototypeOf(value)), `${where} : objet d'une classe`);
    for (const [key, item] of Object.entries(value))
        assertPlain(item, `${where}.${key}`);
}

test('chef d\'orchestre : un hôte réduit à l\'essentiel suffit', async () => {
    const platform = memoryPlatform({minimal: true});
    platform.mkdir(PATHS.runtime);
    platform.dnd = true;
    const conductor = new Conductor(platform);
    conductor.start();
    await settle();
    const [view] = platform.views;
    assert.ok(view, 'vue construite sans jeton d\'annulation');
    assert.equal(view.last().quiet, true, 'le « Ne pas déranger » lu par une promesse');
    platform.setDnd(false);
    assert.equal(view.last().quiet, false);
    platform.setDnd(true);
    assert.equal(view.last().quiet, true, 'la valeur portée par le signal suffit');
    platform.setDnd(false);
    platform.drop(PATHS.events, '1.json', hook(A, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'ls'}}));
    await platform.advance(1000);
    assert.deepEqual(kinds(view), ['permission']);
    conductor.stop();
    await settle();
    assert.equal(view.destroyed, true);
    assert.equal(conductor.errors, 0, conductor.lastError ?? '');
    assert.equal(platform.failures.length, 0);
});

test('chef d\'orchestre : sans jeton d\'annulation, ce qui arrive après l\'arrêt est ignoré', async () => {
    const early = memoryPlatform({minimal: true});
    const first = new Conductor(early);
    first.start();
    first.stop();
    await settle();
    assert.equal(early.views.length, 0);
    assert.equal(early.has(PATHS.events), false, 'rien n\'est créé après l\'arrêt');
    assert.equal(first.errors, 0);

    // Arrêté pendant la lecture du coupe-circuit : il ne conclut rien de ce qu'il lit ensuite.
    const halted = memoryPlatform({minimal: true});
    halted.put(PATHS.stop, '');
    const stopped = new Conductor(halted);
    stopped.start();
    stopped.stop();
    await settle();
    assert.deepEqual(halted.logs, []);

    const late = memoryPlatform({minimal: true});
    late.mkdir(PATHS.runtime);
    const second = new Conductor(late);
    second.start();
    await settle();
    late.put(`${PATHS.registry}/101.json`, record(A, 101, {status: 'busy'}));
    late.emit(PATHS.registry, '101.json', 'written');
    late.drop(PATHS.events, '1.json', hook(A, 'UserPromptSubmit', {prompt: 'x'}));
    second.stop();
    await late.advance(5000);
    assert.equal(second.errors, 0, second.lastError ?? '');
    assert.equal(late.failures.length, 0);
    assert.equal(late.views[0].updates.length, 1, 'plus aucune mise à jour de la vue après l\'arrêt');
});

test('chef d\'orchestre : un appel à la plateforme qui échoue plus tard est compté', async () => {
    const {platform, conductor, view} = await boot();
    let calls = 0;
    platform.history.add = () => {
        calls++;
        return Promise.reject(new Error('liste refusée'));
    };
    platform.goTo = () => Promise.reject(new Error('fenêtre introuvable'));
    platform.drop(PATHS.events, '1.json', hook(A, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'ls'}}));
    platform.drop(PATHS.events, '2.json', hook(B, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'ls'}}));
    await platform.advance(1000);
    assert.equal(conductor.errors, 1);
    assert.equal(conductor.lastError, 'liste refusée');
    view.options.onAction({type: 'bubbleClosed'});
    await platform.advance(5000);
    assert.equal(calls, 1, 'la liste en panne n\'est plus sollicitée');
    view.options.onAction({type: 'go', sessionId: A});
    await settle();
    assert.equal(conductor.errors, 2);
    assert.equal(conductor.lastError, 'fenêtre introuvable');
    conductor.stop();
});

test('chef d\'orchestre : tout ce qui part vers la vue et la plateforme est fait de valeurs simples', async () => {
    const {platform, conductor, view} = await boot(p => {
        p.put(`${PATHS.registry}/101.json`, record(A, 101, {status: 'busy'}));
        p.put(`${PATHS.status}/${A}.json`, {
            session_id: A, session_name: 'Migration', context_window: {used_percentage: 60},
            rate_limits: {five_hour: {used_percentage: 91, resets_at: (T0 + 3600000) / 1000}},
        });
    });
    platform.drop(PATHS.events, '1.json', hook(A, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'ls'}}));
    await platform.advance(3000);
    view.options.onAction({type: 'go', sessionId: A});
    platform.drop(PATHS.config, 'settings.json', JSON.stringify({size: 144}));
    await platform.advance(1000);
    assert.ok(view.bubbles.length >= 1 && platform.history.entries.length >= 1 && platform.went.length === 1);
    assertPlain(view.options.settings, 'réglages à la construction');
    view.updates.forEach((state, index) => assertPlain(state, `état ${index}`));
    view.bubbles.forEach((bubble, index) => assertPlain(bubble, `bulle ${index}`));
    view.hidden.forEach((id, index) => assertPlain(id, `bulle cachée ${index}`));
    view.calls.filter(call => call[0] === 'applySettings').forEach(call => assertPlain(call[1], 'réglages relus'));
    platform.history.entries.forEach((entry, index) => assertPlain(entry, `historique ${index}`));
    assertPlain(platform.went[0], 'fenêtre demandée');
    assertPlain(platform.json(PATHS.prefs) ?? {}, 'préférences');
    conductor.stop();
});

test('chef d\'orchestre : la vue ne partage aucun objet avec le moteur', async () => {
    // Des relances remises dans les réglages de l'utilisateur : il y a un tableau à abîmer.
    const {platform, conductor, view} = await boot(platform =>
        platform.put(PATHS.userSettings, JSON.stringify({remind: {permission: [120000, 600000]}})));
    platform.drop(PATHS.events, '1.json', hook(A, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'ls'}}));
    // Le registre confirme l'attente : la relance aura lieu.
    platform.drop(PATHS.registry, '101.json', record(A, 101, {status: 'waiting', waitingFor: 'permission prompt', statusUpdatedAt: T0}));
    await platform.advance(1000);
    // Une vue maladroite abîme tout ce qu'elle a reçu.
    view.options.settings.size = 1;
    view.options.settings.remind.permission.length = 0;
    view.bubbles[0].lines.length = 0;
    view.bubbles[0].hideAt = 0;
    view.last().sessions.length = 0;
    view.last().badge.count = 99;
    platform.drop(PATHS.config, 'settings.json', JSON.stringify({bubbleMs: 7001, remind: {permission: [120000, 600000]}}));
    await platform.advance(500);
    view.calls.filter(call => call[0] === 'applySettings').pop()[1].remind.permission.length = 0;
    assert.equal(conductor.settings.size, 128);
    assert.equal(conductor.settings.remind.permission.length, 2);
    const state = conductor.engine.view(platform.time);
    assert.equal(state.sessions.length, 1);
    assert.equal(state.badge.count, 1);
    view.options.onAction({type: 'bubbleClosed'});
    await platform.advance(130000);
    assert.equal(kinds(view).filter(kind => kind === 'permission').length, 2, 'la relance sort toujours');
    assert.ok(view.bubbles[view.bubbles.length - 1].lines.length >= 1);
    conductor.stop();
});

test('chef d\'orchestre : l\'état envoyé à la vue porte la ligne de diagnostic', async () => {
    const {platform, conductor, view} = await boot();
    assert.equal(view.last().health, view.options.describeHealth());
    assert.match(view.last().health, /aucun événement reçu · aucune erreur/);
    platform.drop(PATHS.events, '1.json', hook(A, 'UserPromptSubmit', {prompt: 'x'}));
    await platform.advance(100);
    assert.match(view.last().health, /dernier événement : à l'instant/);
    conductor.stop();
});

test('chef d\'orchestre : un geste qui casse la vue est compté, jamais propagé', async () => {
    const {conductor, view} = await boot();
    view.startPlay = () => {
        throw new Error('jeu cassé');
    };
    view.options.onAction({type: 'play'});
    conductor.action(null);
    conductor.action({type: 'inconnu'});
    assert.equal(conductor.errors, 1);
    assert.equal(conductor.lastError, 'jeu cassé');
    assert.equal(conductor.alive, true);
    conductor.stop();
    conductor.action({type: 'seenAll'});
});

test('chef d\'orchestre : une erreur signalée par la vue sous forme de texte est comptée', async () => {
    const {conductor, view} = await boot();
    view.options.onError('la fenêtre a disparu');
    view.options.onError({message: 'dessin impossible'});
    assert.equal(conductor.errors, 2);
    assert.equal(conductor.lastError, 'dessin impossible');
    conductor.stop();
});

test('chef d\'orchestre : il ne sert qu\'une fois', async () => {
    const {platform, conductor} = await boot();
    conductor.stop();
    conductor.start();
    await settle();
    assert.equal(conductor.alive, false);
    assert.equal(platform.views.length, 1);
    assert.equal(platform.stops, 1);
});

// ───────────────────────────── arrêt et économie ─────────────────────────────

test('chef d\'orchestre : l\'état est sauvegardé deux secondes après un changement', async () => {
    const {platform, conductor} = await boot();
    platform.drop(PATHS.events, '1.json', hook(A, 'UserPromptSubmit', {prompt: 'x'}));
    await platform.advance(1500);
    assert.equal(platform.json(PATHS.snapshot), null);
    await platform.advance(700);
    assert.ok(platform.json(PATHS.snapshot));
    conductor.stop();
});

test('chef d\'orchestre : au repos, aucun minuteur ne tourne et rien n\'est lu', async () => {
    const {platform, conductor} = await boot();
    await platform.advance(15000);
    const wakeups = conductor.scheduler.wakeups;
    const reads = platform.reads;
    assert.equal(platform.alarms().length, 0, 'aucune alarme posée');
    await platform.advance(3600000);
    assert.equal(conductor.scheduler.wakeups, wakeups);
    assert.equal(platform.reads, reads);
    conductor.stop();
});

test('chef d\'orchestre : l\'arrêt libère tout, une seule fois', async () => {
    const {platform, conductor, view} = await boot();
    conductor.stop();
    conductor.stop();
    await settle();
    assert.equal(view.destroyed, true);
    assert.equal(conductor.view, null);
    assert.equal(conductor.engine, null);
    assert.deepEqual(platform.watched(), []);
    assert.equal(platform.alarms().length, 0);
    assert.equal(platform.stops, 1);
    assert.ok(platform.history.clears >= 1);
    assert.equal(platform.has(PATHS.marker), false);
    const health = platform.json(PATHS.health);
    assert.equal(health.alive, false);
    assert.equal(health.errors, 0);
});

// ───────────────────────────── branchement sur Claude Code ─────────────────────────────

/** Une plateforme qui sait dire et faire le branchement (le programme natif). */
function wiring(status, result = {ok: true, message: 'branché'}) {
    return p => {
        p.hookups = 0;
        p.setup = {
            status: () => Promise.resolve(status),
            hookup: () => {
                p.hookups++;
                return Promise.resolve(result);
            },
        };
    };
}

const lastPrefs = view => view.calls.filter(call => call[0] === 'applyPrefs').at(-1)?.[1] ?? view.options.prefs;

test('chef d\'orchestre : pas encore branché, il propose de se brancher', async () => {
    const {platform, conductor, view} = await boot(wiring('unhooked'));
    await platform.advance(2000);
    assert.deepEqual(kinds(view), ['hookup']);
    const bubble = view.bubbles[0];
    assert.equal(bubble.lines[0], 'Me brancher sur Claude Code ?');
    assert.deepEqual(bubble.choices.map(choice => choice.label), ['Brancher', 'Plus tard']);
    assert.deepEqual(bubble.choices.map(choice => choice.action.type), ['hookup', 'hookupLater']);
    assert.equal(lastPrefs(view).hooked, false, 'la page des réglages le sait aussi');
    assert.equal(platform.hookups, 0, 'rien n\'est fait sans réponse');
    assert.equal(conductor.errors, 0, conductor.lastError ?? '');
    conductor.stop();
});

test('chef d\'orchestre : « Plus tard » est gardé, la question ne revient pas', async () => {
    const first = await boot(wiring('unhooked'));
    await first.platform.advance(2000);
    first.view.options.onAction({type: 'hookupLater'});
    await settle();
    assert.equal(first.platform.json(PATHS.prefs).hookupAsked, true);
    assert.equal(first.platform.hookups, 0);
    first.conductor.stop();

    const second = await boot(p => {
        wiring('unhooked')(p);
        p.put(PATHS.prefs, {hookupAsked: true});
    });
    await second.platform.advance(5000);
    assert.deepEqual(kinds(second.view), []);
    assert.equal(lastPrefs(second.view).hooked, false, 'le bouton des réglages reste');
    second.conductor.stop();
});

test('chef d\'orchestre : « Brancher » branche, puis le dit', async () => {
    const {platform, conductor, view} = await boot(wiring('unhooked'));
    await platform.advance(2000);
    view.options.onAction({type: 'hookup'});
    await settle();
    await platform.advance(2000);
    assert.equal(platform.hookups, 1);
    assert.equal(platform.json(PATHS.prefs).hookupAsked, true);
    assert.equal(view.bubbles.at(-1).kind, 'hookupDone');
    assert.equal(lastPrefs(view).hooked, true);
    assert.equal(conductor.errors, 0, conductor.lastError ?? '');
    conductor.stop();
});

test('chef d\'orchestre : un branchement refusé dit pourquoi', async () => {
    const reason = 'réglages inattendus (« hooks » n\'a pas la forme prévue par Claude Code) : rien n\'est modifié.';
    const {platform, conductor, view} = await boot(wiring('unhooked', {ok: false, message: reason}));
    await platform.advance(2000);
    view.options.onAction({type: 'hookup'});
    await settle();
    await platform.advance(2000);
    const said = view.bubbles.at(-1);
    assert.equal(said.kind, 'hookupFailed');
    assert.ok(said.lines[0].includes(reason), said.lines[0]);
    assert.equal(lastPrefs(view).hooked, false);
    conductor.stop();
});

test('chef d\'orchestre : déjà branché, ou sans Claude Code, pas de question', async () => {
    for (const [status, hooked] of [['hooked', true], ['absent', null]]) {
        const {platform, conductor, view} = await boot(wiring(status));
        await platform.advance(5000);
        assert.deepEqual(kinds(view), [], status);
        assert.equal(lastPrefs(view).hooked, hooked, status);
        conductor.stop();
    }
});

test('chef d\'orchestre : un état du branchement illisible n\'arrête pas le chat', async () => {
    const {platform, conductor, view} = await boot(p => {
        p.setup = {status: () => Promise.reject(new Error('réglages illisibles')), hookup: () => Promise.resolve({ok: true})};
    });
    await platform.advance(3000);
    assert.equal(conductor.alive, true, 'il tourne toujours');
    assert.deepEqual(kinds(view), [], 'pas de question');
    assert.ok(conductor.errors >= 1, 'l\'erreur est comptée');
    conductor.stop();
});
