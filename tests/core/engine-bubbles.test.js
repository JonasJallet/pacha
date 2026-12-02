import {assert, test} from './harness.js';
import {Engine} from '../../core/engine.js';
import {A, B, C, PHRASES, REMINDERS, SETTINGS, T0, advance, bubbles, hook, newEngine, record} from './fixtures.js';

const PERMISSION = {tool: 'Bash', toolDetail: 'npm run build'};
const WAITING = {status: 'waiting', waitingFor: 'dialog open'};

function hidden(effects) {
    return effects.filter(e => e.type === 'hideBubble').map(e => e.id);
}

test('une permission produit une bulle après le délai de regroupement', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    assert.equal(bubbles(engine.drainEffects()).length, 0);
    assert.equal(engine.nextDeadline(), T0 + SETTINGS.settleMs);
    const shown = bubbles(advance(engine, T0 + SETTINGS.settleMs));
    assert.equal(shown.length, 1);
    assert.equal(shown[0].kind, 'permission');
    assert.equal(shown[0].sessionId, A);
    assert.match(shown[0].lines[0], /test/);
    assert.equal(shown[0].lines[1], '« Bash : npm run build »');
    assert.equal(shown[0].actions, true);
});

test('un détail trop long est coupé dans la bulle', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'x'.repeat(300)}), T0);
    const [bubble] = bubbles(advance(engine, T0 + SETTINGS.settleMs));
    assert.ok(bubble.lines[1].length <= 96, `longueur ${bubble.lines[1].length}`);
});

test('la bulle disparaît seule après sa durée', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Fini.'}), T0);
    const [bubble] = bubbles(advance(engine, T0 + SETTINGS.settleMs));
    assert.deepEqual(hidden(advance(engine, bubble.hideAt)), [bubble.id]);
});

test('la durée d\'affichage grandit avec le texte et reste bornée', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Fini.'}), T0);
    const [bubble] = bubbles(advance(engine, T0 + SETTINGS.settleMs));
    const shownFor = bubble.hideAt - (T0 + SETTINGS.settleMs);
    assert.ok(shownFor > SETTINGS.bubbleMs && shownFor <= SETTINGS.bubbleMaxMs, `durée ${shownFor}`);
});

test('une seule bulle à la fois : la suivante attend la fin de la première', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    engine.hookEvent(hook(B, 'PermissionRequest', PERMISSION), T0);
    const first = bubbles(advance(engine, T0 + SETTINGS.settleMs));
    assert.equal(first.length, 1);
    assert.equal(first[0].sessionId, A);
    assert.equal(bubbles(advance(engine, first[0].hideAt + SETTINGS.gapMs - 1)).length, 0);
    const second = bubbles(advance(engine, first[0].hideAt + SETTINGS.gapMs));
    assert.equal(second.length, 1);
    assert.equal(second[0].sessionId, B);
});

test('une permission interrompt la bulle d\'une fin de tour', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Fini.'}), T0);
    const [done] = bubbles(advance(engine, T0 + SETTINGS.settleMs));
    engine.hookEvent(hook(B, 'PermissionRequest', PERMISSION), T0 + 1000);
    const effects = advance(engine, T0 + 1000 + SETTINGS.settleMs);
    assert.deepEqual(hidden(effects), [done.id]);
    assert.equal(bubbles(effects)[0].kind, 'permission');
});

test('plusieurs fins de tour arrivées ensemble donnent une seule bulle', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Fini.'}), T0);
    engine.hookEvent(hook(B, 'Stop', {lastMessage: 'Fini.'}), T0 + 100);
    engine.hookEvent(hook(C, 'Stop', {lastMessage: 'Fini.'}), T0 + 200);
    const shown = bubbles(advance(engine, T0 + 60000));
    assert.equal(shown.length, 1);
    assert.equal(shown[0].kind, 'doneMany');
    assert.match(shown[0].lines[0], /^3 sessions ont fini/);
    assert.equal(shown[0].lines.length, 1);
});

test('une fin de tour seule cite la dernière phrase de la session', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'J\'ai corrigé. Tout est vert.'}), T0);
    const [bubble] = bubbles(advance(engine, T0 + SETTINGS.settleMs));
    assert.equal(bubble.kind, 'done');
    assert.equal(bubble.lines[1], '« Tout est vert. »');
});

test('une fin de tour avec tâches de fond le dit', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Le build tourne.', backgroundTasks: 2}), T0);
    const [bubble] = bubbles(advance(engine, T0 + SETTINGS.settleMs));
    assert.match(bubble.lines[0], /2 tâche\(s\) de fond/);
});

test('une permission confirmée par le registre est relancée deux fois, pas plus', () => {
    const engine = newEngine(REMINDERS);
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    engine.registryRecord(record(A, 111, {...WAITING, statusUpdatedAt: T0 + 10}), T0 + 10);
    const shown = bubbles(advance(engine, T0 + 4 * 3600000));
    assert.deepEqual(shown.map(b => b.stage), [0, 1, 2]);
    assert.match(shown[1].lines[0], /2 min/);
    assert.equal(shown[1].sticky, true);
    assert.equal(shown[0].sticky, false);
});

test('une permission que le registre ne confirme pas n\'est pas relancée', () => {
    const engine = newEngine(REMINDERS);
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    assert.equal(bubbles(advance(engine, T0 + 4 * 3600000)).length, 1);
});

test('une question est relancée sans avoir besoin de confirmation', () => {
    const engine = newEngine(REMINDERS);
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'On continue ?'}), T0);
    const shown = bubbles(advance(engine, T0 + REMINDERS.remind.question[0] + 1000));
    assert.deepEqual(shown.map(b => `${b.kind}.${b.stage}`), ['question.0', 'question.1']);
    assert.match(shown[1].lines[0], /5 min/);
});

test('dire vu retire la bulle et arrête les relances', () => {
    const engine = newEngine(REMINDERS);
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'On continue ?'}), T0);
    const [bubble] = bubbles(advance(engine, T0 + SETTINGS.settleMs));
    engine.action({type: 'seen', sessionId: A}, T0 + 2000);
    assert.deepEqual(hidden(engine.drainEffects()), [bubble.id]);
    assert.equal(bubbles(advance(engine, T0 + 4 * 3600000)).length, 0);
});

test('la reprise du travail retire la bulle en cours', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    const [bubble] = bubbles(advance(engine, T0 + SETTINGS.settleMs));
    engine.registryRecord(record(A, 111, {status: 'busy', statusUpdatedAt: T0 + 3000}), T0 + 3000);
    assert.deepEqual(hidden(engine.drainEffects()), [bubble.id]);
});

test('fermer la bulle à la main laisse la place à la suivante', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    engine.hookEvent(hook(B, 'PermissionRequest', PERMISSION), T0);
    advance(engine, T0 + SETTINGS.settleMs);
    engine.action({type: 'bubbleClosed'}, T0 + 1000);
    const next = bubbles(advance(engine, T0 + 1000 + SETTINGS.gapMs));
    assert.equal(next.length, 1);
    assert.equal(next[0].sessionId, B);
});

test('en mode silencieux aucune bulle ne sort, mais la pastille compte', () => {
    const engine = newEngine();
    engine.setEnvironment({quiet: true}, T0);
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    assert.equal(bubbles(advance(engine, T0 + 30000)).length, 0);
    assert.equal(engine.view(T0 + 30000).badge.count, 1);
    assert.equal(engine.stats().bubblesMuted, 1);
});

test('à la fin du silence, ce qui attend encore est annoncé', () => {
    const engine = newEngine();
    engine.setEnvironment({quiet: true}, T0);
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    advance(engine, T0 + 60000);
    engine.setEnvironment({quiet: false}, T0 + 60000);
    const shown = bubbles(advance(engine, T0 + 62000));
    assert.deepEqual(shown.map(b => b.kind), ['permission']);
});

test('à la fin du silence, une fin de tour passée n\'est plus annoncée', () => {
    const engine = newEngine();
    engine.setEnvironment({quiet: true}, T0);
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Fini.'}), T0);
    advance(engine, T0 + 60000);
    engine.setEnvironment({quiet: false}, T0 + 60000);
    assert.equal(bubbles(advance(engine, T0 + 120000)).length, 0);
});

test('en mode discret la bulle ne porte aucun mot de la session', () => {
    const engine = newEngine();
    engine.setEnvironment({discreet: true}, T0);
    engine.registryRecord(record(A, 111), T0);
    engine.hookEvent(hook(A, 'UserPromptSubmit', {title: 'Migration des factures'}), T0);
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0 + 100);
    const [bubble] = bubbles(advance(engine, T0 + 5000));
    assert.equal(bubble.lines.length, 1);
    assert.match(bubble.lines[0], /test/);
    assert.ok(!/Migration|npm/.test(bubble.lines.join(' ')));
});

test('quand plus personne n\'attend après une file de plusieurs sessions, le chat ne dit rien (demande de Jonas du 01/12/2026)', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    engine.hookEvent(hook(B, 'PermissionRequest', PERMISSION), T0);
    advance(engine, T0 + 2000);
    engine.registryRecord(record(A, 111, {status: 'busy', statusUpdatedAt: T0 + 5000}), T0 + 5000);
    engine.registryRecord(record(B, 222, {status: 'busy', statusUpdatedAt: T0 + 5000}), T0 + 5000);
    const shown = bubbles(advance(engine, T0 + 60000));
    assert.deepEqual(shown.map(b => b.kind), [], '« Plus personne ne t\'attend » : pas besoin de le dire');
});

test('une seule session qui attendait ne déclenche pas de fête', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    advance(engine, T0 + 2000);
    engine.registryRecord(record(A, 111, {status: 'busy', statusUpdatedAt: T0 + 5000}), T0 + 5000);
    assert.equal(bubbles(advance(engine, T0 + 60000)).length, 0);
});

test('au retour d\'une absence, pas de résumé : chaque alerte a sa bulle, une fois, et les fins de tour se taisent', () => {
    // « Bon retour, pendant ton absence… » : pas de ça (demande de Jonas du 01/12/2026).
    const engine = newEngine();
    engine.beginReplay();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Fini.'}), T0 - 600000);
    engine.hookEvent(hook(B, 'PermissionRequest', PERMISSION), T0 - 300000);
    engine.hookEvent(hook(C, 'StopFailure', {error: 'server_error'}), T0 - 200000);
    engine.endReplay(T0);
    const shown = bubbles(advance(engine, T0 + 3600000));
    assert.deepEqual(shown.map(b => `${b.kind}.${b.stage}`), ['permission.0', 'failed.0']);
});

test('au retour d\'une absence sans rien de neuf, le chat se tait', () => {
    const engine = newEngine();
    engine.beginReplay();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0 - 1000);
    engine.endReplay(T0);
    assert.equal(bubbles(advance(engine, T0 + 30000)).length, 0);
});

test('la commande d\'essai produit une bulle tout de suite', () => {
    const engine = newEngine();
    engine.command('test', T0);
    assert.deepEqual(bubbles(engine.drainEffects()).map(b => b.kind), ['test']);
});

test('la commande de bienvenue produit une bulle', () => {
    const engine = newEngine();
    engine.command('hello', T0);
    assert.deepEqual(bubbles(advance(engine, T0 + 2000)).map(b => b.kind), ['hello']);
});

test('une caresse ne fait apparaître aucune bulle (demande de Jonas du 28/11)', () => {
    const engine = newEngine();
    for (const at of [T0, T0 + 500, T0 + 4000, T0 + 9000, T0 + 20000])
        engine.action({type: 'pet'}, at);
    assert.equal(bubbles(advance(engine, T0 + 30000)).length, 0);
});

test('une fin de partie de laser ne fait apparaître aucune bulle (demande de Jonas du 28/11)', () => {
    const engine = newEngine();
    engine.command('playEnd', T0, {n: 3});
    assert.equal(bubbles(advance(engine, T0 + 5000)).length, 0);
});

test('une caresse pendant une alerte vaut « vu »', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    const [bubble] = bubbles(advance(engine, T0 + SETTINGS.settleMs));
    engine.action({type: 'pet'}, T0 + 2000);
    assert.deepEqual(hidden(engine.drainEffects()), [bubble.id]);
    assert.equal(engine.view(T0 + 2000).badge, null);
});

test('le journal garde la raison de chaque bulle, sans les mots de la session', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    advance(engine, T0 + SETTINGS.settleMs);
    const journal = engine.journal();
    assert.ok(journal.some(entry => entry.what === 'bubble' && entry.kind === 'permission'));
    assert.ok(!JSON.stringify(journal).includes('npm run build'));
});

test('le journal reste borné', () => {
    const engine = newEngine();
    for (let i = 0; i < 1000; i++)
        engine.hookEvent(hook(A, i % 2 ? 'Stop' : 'UserPromptSubmit', {lastMessage: 'Fini.'}), T0 + i);
    assert.ok(engine.journal().length <= 200, `taille ${engine.journal().length}`);
});

test('les compteurs suivent les événements reçus et les bulles montrées', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    advance(engine, T0 + SETTINGS.settleMs);
    assert.equal(engine.stats().events, 1);
    assert.equal(engine.stats().bubblesShown, 1);
});

test('sans rien à faire, le moteur n\'a aucune échéance', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.drainEffects();
    assert.equal(engine.nextDeadline(), null);
});

// ── défauts trouvés à la relecture du 24/11 ────────────────────────────────

test('activer le mode discret retire la bulle en cours, qui cite la session', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    const [bubble] = bubbles(advance(engine, T0 + SETTINGS.settleMs));
    engine.setEnvironment({discreet: true}, T0 + 2000);
    assert.deepEqual(hidden(engine.drainEffects()), [bubble.id]);
});

test('en silence, une session inactive depuis longtemps ne fait pas tourner le moteur', () => {
    const engine = newEngine();
    engine.setEnvironment({quiet: true}, T0);
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0 - 8 * 3600000}), T0);
    engine.drainEffects();
    let wakeups = 0;
    for (let next = engine.nextDeadline(); next !== null && next <= T0 + 3600000 && wakeups < 50; next = engine.nextDeadline()) {
        engine.tick(next);
        wakeups++;
    }
    assert.ok(wakeups <= 2, `${wakeups} réveils en une heure`);
});

test('à la fin du silence, les sessions inactives depuis longtemps sont signalées', () => {
    const engine = newEngine();
    engine.setEnvironment({quiet: true}, T0);
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0 - 8 * 3600000}), T0);
    advance(engine, T0 + 60000);
    engine.setEnvironment({quiet: false}, T0 + 60000);
    assert.deepEqual(bubbles(advance(engine, T0 + 70000)).map(b => b.kind), ['forgotten']);
});

test('une deuxième demande de permission dans le même tour est annoncée, même après « vu »', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'npm test'}), T0);
    advance(engine, T0 + 2000);
    engine.action({type: 'seen', sessionId: A}, T0 + 3000);
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'git push --force'}), T0 + 30000);
    const shown = bubbles(advance(engine, T0 + 40000));
    assert.equal(shown.length, 1);
    assert.equal(shown[0].lines[1], '« Bash : git push --force »');
    assert.deepEqual(engine.view(T0 + 40000).badge, {count: 1, tone: 'urgent'});
});

test('la même demande de permission répétée plus tard compte comme une nouvelle demande', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    advance(engine, T0 + 2000);
    engine.action({type: 'seen', sessionId: A}, T0 + 3000);
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0 + 30000);
    assert.equal(bubbles(advance(engine, T0 + 40000)).length, 1);
});

test('une deuxième demande de permission garde la confirmation du registre pour ses relances', () => {
    const engine = newEngine(REMINDERS);
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'npm test'}), T0);
    engine.registryRecord(record(A, 111, {...WAITING, statusUpdatedAt: T0 + 10}), T0 + 10);
    advance(engine, T0 + 2000);
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'git push'}), T0 + 30000);
    const shown = bubbles(advance(engine, T0 + 30000 + REMINDERS.remind.permission[0] + 2000));
    assert.deepEqual(shown.map(b => b.stage), [0, 1]);
});

test('un événement arrivé après la fin de sa session ne la fait pas revivre', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.hookEvent(hook(A, 'SessionEnd', {reason: 'other'}), T0 + 1000);
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Fini.'}), T0 + 1050);
    assert.equal(engine.view(T0 + 2000).sessions.length, 0);
    assert.equal(bubbles(advance(engine, T0 + 10000)).length, 0);
});

test('la disparition d\'une session demande d\'oublier ses fichiers', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.drainEffects();
    engine.hookEvent(hook(A, 'SessionEnd', {reason: 'other'}), T0 + 1000);
    assert.ok(engine.drainEffects().some(e => e.type === 'forget' && e.sessionId === A));
});

test('une phrase donnée en texte simple est dite en entier', () => {
    const engine = new Engine({settings: SETTINGS, phrases: {...PHRASES, poli: {...PHRASES.poli, test: 'Tout va bien.'}}});
    engine.command('test', T0);
    assert.equal(bubbles(engine.drainEffects())[0].lines[0], 'Tout va bien.');
});

test('une liste de phrases vide retombe sur le ton sobre', () => {
    const engine = new Engine({settings: SETTINGS, phrases: {...PHRASES, poli: {...PHRASES.poli, test: []}}});
    engine.command('test', T0);
    assert.equal(bubbles(engine.drainEffects())[0].lines[0], 'Essai réussi.');
});

// ── régressions trouvées à la seconde relecture du 24/11 ───────────────────

test('une permission refusée ne donne plus aucune relance', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    engine.registryRecord(record(A, 111, {...WAITING, statusUpdatedAt: T0 + 10}), T0 + 10);
    advance(engine, T0 + 5000);
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0 + 20000}), T0 + 20000);
    const later = bubbles(advance(engine, T0 + 4 * 3600000)).map(b => b.kind);
    assert.ok(!later.includes('permission'), later.join(','));
});

test('une permission demandée pendant un verrouillage et confirmée par le registre compte au retour', () => {
    const engine = newEngine();
    engine.beginReplay();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0 - 3600000);
    engine.registryRecord(record(B, 222, {status: 'idle', statusUpdatedAt: T0 - 7200000}), T0);
    engine.registryRecord(record(A, 111, {...WAITING, statusUpdatedAt: T0 - 3600000 + 50}), T0);
    engine.endReplay(T0);
    const shown = bubbles(advance(engine, T0 + 30000));
    assert.deepEqual(shown.map(b => b.kind), ['permission']);
    assert.deepEqual(engine.view(T0 + 30000).badge, {count: 1, tone: 'urgent'});
});

test('après un long arrêt, une vieille question à laquelle Jonas a répondu depuis n\'est plus annoncée', () => {
    const engine = newEngine();
    engine.beginReplay();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'On continue ?'}), T0 - 3 * 3600000);
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0 - 2 * 3600000}), T0);
    engine.endReplay(T0);
    const shown = bubbles(advance(engine, T0 + 30000));
    assert.ok(!shown.some(b => /t'attend/.test(b.lines[0]) || b.kind === 'question'), shown.map(b => b.lines[0]).join(' | '));
    assert.equal(engine.view(T0 + 30000).badge, null);
});

test('des relances plus nombreuses que les phrases prévues reprennent la dernière phrase', () => {
    const engine = newEngine({remind: {permission: [60000, 120000, 300000, 600000], question: [], failed: []}});
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    engine.registryRecord(record(A, 111, {...WAITING, statusUpdatedAt: T0 + 10}), T0 + 10);
    const shown = bubbles(advance(engine, T0 + 3600000));
    assert.deepEqual(shown.map(b => b.stage), [0, 1, 2, 3, 4]);
    for (const bubble of shown)
        assert.ok(!/permission\.\d/.test(bubble.lines[0]), bubble.lines[0]);
});

// ───────────────────────── fermeture automatique (28/11) ─────────────────────────
function shownDone(engine) {
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Fini.'}), T0);
    const [bubble] = bubbles(advance(engine, T0 + SETTINGS.settleMs));
    return {bubble, at: T0 + SETTINGS.settleMs};
}

test('une bulle reste la durée réglée', () => {
    const engine = newEngine();
    engine.setEnvironment({closeMs: 5000}, T0);
    const {bubble, at} = shownDone(engine);
    assert.deepEqual(hidden(advance(engine, at + 4900)), []);
    assert.deepEqual(hidden(advance(engine, at + 5100)), [bubble.id]);
});

test('une alerte suit aussi la durée réglée, sa pastille reste', () => {
    const engine = newEngine();
    engine.setEnvironment({closeMs: 5000}, T0);
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    const at = T0 + SETTINGS.settleMs;
    const [bubble] = bubbles(advance(engine, at));
    assert.deepEqual(hidden(advance(engine, at + 5100)), [bubble.id]);
    assert.ok(engine.view(at + 5100).badge !== null, 'la pastille reste');
});

test('« Jamais » : la bulle reste', () => {
    const engine = newEngine();
    engine.setEnvironment({closeMs: null}, T0);
    const {at} = shownDone(engine);
    assert.deepEqual(hidden(advance(engine, at + 600000)), []);
});

test('la souris sur la bulle met le décompte en pause', () => {
    const engine = newEngine();
    engine.setEnvironment({closeMs: 5000}, T0);
    const {bubble, at} = shownDone(engine);
    advance(engine, at + 3000);
    engine.action({type: 'bubbleHover', on: true}, at + 3000);
    assert.deepEqual(hidden(advance(engine, at + 20000)), [], 'pas sous la souris');
    engine.action({type: 'bubbleHover', on: false}, at + 20000);
    assert.deepEqual(hidden(advance(engine, at + 24900)), []);
    assert.deepEqual(hidden(advance(engine, at + 25100)), [bubble.id], 'une durée pleine après la sortie');
});

test('changer la durée garde l\'échéance de la bulle affichée', () => {
    const engine = newEngine();
    engine.setEnvironment({closeMs: 5000}, T0);
    const {bubble, at} = shownDone(engine);
    engine.setEnvironment({closeMs: 60000}, at + 1000);
    assert.deepEqual(hidden(advance(engine, at + 5100)), [bubble.id]);
});

test('avec « Jamais », la bulle envoyée à la vue reste du JSON valide', () => {
    const engine = newEngine();
    engine.setEnvironment({closeMs: null}, T0);
    const {bubble} = shownDone(engine);
    assert.equal(JSON.parse(JSON.stringify(bubble)).hideAt, null);
});

test('« Jamais » : la bulle suivante la remplace, sauf sous la souris', () => {
    const engine = newEngine();
    engine.setEnvironment({closeMs: null}, T0);
    const {bubble, at} = shownDone(engine);
    engine.action({type: 'bubbleHover', on: true}, at + 1000);
    // Une fin de tour de plus, qui ne passe pas devant (une alerte, elle, passerait devant).
    engine.hookEvent(hook(B, 'Stop', {lastMessage: 'Fini aussi.'}), at + 1000);
    let effects = advance(engine, at + 30000);
    assert.deepEqual(hidden(effects), [], 'pas pendant qu\'on la lit');
    engine.action({type: 'bubbleHover', on: false}, at + 30000);
    effects = advance(engine, at + 30000 + SETTINGS.gapMs + SETTINGS.settleMs + 100);
    assert.deepEqual(hidden(effects), [bubble.id]);
    assert.deepEqual(bubbles(effects).map(next => next.kind), ['done']);
});

test('par défaut, une alerte n\'est dite qu\'une fois : pas de relance (demande de Jonas du 01/12/2026)', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    engine.registryRecord(record(A, 111, {...WAITING, statusUpdatedAt: T0 + 10}), T0 + 10);
    engine.hookEvent(hook(B, 'Stop', {lastMessage: 'On continue ?'}), T0 + 20);
    engine.hookEvent(hook(C, 'StopFailure', {error: 'server_error'}), T0 + 30);
    const shown = bubbles(advance(engine, T0 + 3 * 3600000)).map(b => `${b.kind}.${b.stage}`);
    assert.deepEqual(shown.sort(), ['failed.0', 'permission.0', 'question.0']);
});
