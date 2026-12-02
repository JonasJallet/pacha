import {assert, test} from './harness.js';
import {A, B, C, SETTINGS, T0, advance, hook, newEngine, record, session} from './fixtures.js';

test('une demande soumise rend la session occupée', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    assert.equal(session(engine, A).state, 'busy');
});

test('une fin de tour rend la session finie, avec sa dernière phrase', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'J\'ai corrigé le test. Tout est vert.'}), T0);
    assert.equal(session(engine, A).state, 'done');
    assert.equal(session(engine, A).detail, 'Tout est vert.');
});

test('une fin de tour qui se termine par une question devient une question', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'C\'est prêt.\n\nVeux-tu que je lance les tests ?'}), T0);
    assert.equal(session(engine, A).state, 'question');
    assert.equal(session(engine, A).detail, 'Veux-tu que je lance les tests ?');
});

test('une fin de tour avec des tâches de fond garde leur nombre', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Le build tourne.', backgroundTasks: 2}), T0);
    assert.equal(session(engine, A).state, 'done');
    assert.equal(session(engine, A).background, 2);
});

test('une demande de permission place la session en attente, avec l\'outil et la commande', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'npm run build'}), T0);
    assert.equal(session(engine, A).state, 'permission');
    assert.equal(session(engine, A).detail, 'Bash : npm run build');
});

test('une notification de permission suffit sans demande préalable', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Notification', {notificationType: 'permission_prompt', message: 'Claude needs your permission to use Bash'}), T0);
    assert.equal(session(engine, A).state, 'permission');
    assert.equal(session(engine, A).detail, 'Claude needs your permission to use Bash');
});

test('la notification qui suit une demande de permission ne remplace pas son détail', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'npm run build'}), T0);
    engine.hookEvent(hook(A, 'Notification', {notificationType: 'permission_prompt', message: 'Claude needs your permission'}), T0 + 50);
    assert.equal(session(engine, A).detail, 'Bash : npm run build');
    assert.equal(session(engine, A).since, T0);
});

test('une notification de dialogue place la session en attente de réponse', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Notification', {notificationType: 'elicitation_dialog', message: 'Quel environnement ?'}), T0);
    assert.equal(session(engine, A).state, 'question');
});

test('une notification d\'inactivité sur une session crue occupée la marque finie', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.hookEvent(hook(A, 'Notification', {notificationType: 'idle_prompt', message: 'Claude is waiting for your input'}), T0 + 60000);
    assert.equal(session(engine, A).state, 'done');
});

test('un arrêt sur erreur donne l\'état d\'échec et sa raison en clair', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'StopFailure', {error: 'rate_limit', errorDetails: '429'}), T0);
    assert.equal(session(engine, A).state, 'failed');
    assert.equal(session(engine, A).detail, 'quota atteint');
});

test('une raison d\'arrêt inconnue reste lisible', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'StopFailure', {error: 'nouveau_code'}), T0);
    assert.equal(session(engine, A).detail, 'erreur inconnue');
});

test('la fin de session retire la session', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.hookEvent(hook(A, 'SessionEnd', {reason: 'prompt_input_exit'}), T0 + 1000);
    assert.equal(session(engine, A), undefined);
});

test('un événement inconnu ne change pas l\'état', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.hookEvent(hook(A, 'FuturEvenement'), T0 + 10);
    assert.equal(session(engine, A).state, 'busy');
});

test('une fiche du registre crée une session non suivie', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    assert.equal(session(engine, A).tracked, false);
    assert.equal(session(engine, A).state, 'idle');
    assert.equal(session(engine, A).name, 'test', 'le dossier, sans le numéro du registre');
});

test('un événement de session rend la session suivie', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0 + 10);
    assert.equal(session(engine, A).tracked, true);
});

test('le registre qui repasse à occupé lève une attente de permission', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    engine.registryRecord(record(A, 111, {status: 'busy', statusUpdatedAt: T0 + 5000}), T0 + 5000);
    assert.equal(session(engine, A).state, 'busy');
});

test('une fiche du registre plus ancienne que l\'état courant est ignorée', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Fini.'}), T0);
    engine.registryRecord(record(A, 111, {status: 'busy', statusUpdatedAt: T0 - 30000}), T0 + 100);
    assert.equal(session(engine, A).state, 'done');
});

test('le registre qui passe au repos sans événement de fin donne une session finie', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111, {status: 'busy', statusUpdatedAt: T0 - 1000}), T0);
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0 + 60000}), T0 + 60000);
    assert.equal(session(engine, A).state, 'done');
});

test('l\'événement de fin qui suit le registre complète la session sans la redater', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111, {status: 'busy', statusUpdatedAt: T0 - 1000}), T0);
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0 + 60000}), T0 + 60000);
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Tout est vert.'}), T0 + 60020);
    assert.equal(session(engine, A).detail, 'Tout est vert.');
    assert.equal(session(engine, A).since, T0 + 60000);
});

test('la première fiche au repos date la session de son dernier changement de statut', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0 - 7200000}), T0);
    assert.equal(session(engine, A).state, 'idle');
    assert.equal(session(engine, A).since, T0 - 7200000);
});

test('le registre en attente d\'un dialogue place la session en attente de réponse', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111, {status: 'waiting', waitingFor: 'dialog open', statusUpdatedAt: T0}), T0);
    assert.equal(session(engine, A).state, 'question');
});

test('le registre en attente d\'une permission place la session en attente de permission', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111, {status: 'waiting', waitingFor: 'permission prompt', statusUpdatedAt: T0}), T0);
    assert.equal(session(engine, A).state, 'permission');
});

test('le registre en attente ne rétrograde pas une permission connue en simple question', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    engine.registryRecord(record(A, 111, {status: 'waiting', waitingFor: 'dialog open', statusUpdatedAt: T0 + 20}), T0 + 20);
    assert.equal(session(engine, A).state, 'permission');
    assert.equal(session(engine, A).detail, 'Bash : ls');
});

test('un statut inconnu du registre ne change pas l\'état', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111, {status: 'busy', statusUpdatedAt: T0}), T0);
    engine.registryRecord(record(A, 111, {status: 'statut-futur', statusUpdatedAt: T0 + 1000}), T0 + 1000);
    assert.equal(session(engine, A).state, 'busy');
});

test('un nouvel identifiant de session pour le même processus remplace l\'ancienne session', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    engine.registryRecord(record(B, 111), T0 + 1000);
    assert.equal(session(engine, A), undefined);
    assert.ok(session(engine, B));
});

test('la disparition de la fiche du registre retire la session', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    engine.registryGone(111, T0 + 1000);
    assert.equal(session(engine, A), undefined);
});

test('le nom donné par Jonas l\'emporte sur le titre, qui l\'emporte sur le dossier', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    assert.equal(session(engine, A).name, 'test');
    engine.hookEvent(hook(A, 'UserPromptSubmit', {title: 'Migration des factures'}), T0 + 10);
    assert.equal(session(engine, A).name, 'Migration des factures');
    engine.registryRecord(record(A, 111, {name: 'factures', nameSource: 'user', status: 'busy', statusUpdatedAt: T0 + 20}), T0 + 20);
    assert.equal(session(engine, A).name, 'factures');
});

test('sans registre ni titre, la session porte le nom de son dossier', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    assert.equal(session(engine, A).name, 'test');
});

test('un titre trop long est coupé', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit', {title: 'Un titre vraiment beaucoup trop long pour tenir dans une bulle de chat'}), T0);
    assert.ok(session(engine, A).name.length <= 32, session(engine, A).name);
});

test('une session suspendue est marquée, puis démarquée quand elle reprend', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    engine.processInfo(111, {state: 'stopped', startTime: '1000', ppid: 1}, T0 + 10);
    assert.equal(session(engine, A).suspended, true);
    engine.processInfo(111, {state: 'running', startTime: '1000', ppid: 1}, T0 + 20);
    assert.equal(session(engine, A).suspended, false);
});

test('un processus disparu retire la session', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    engine.processInfo(111, {state: 'missing'}, T0 + 10);
    assert.equal(session(engine, A), undefined);
});

test('un numéro de processus réutilisé par un autre programme est traité comme disparu', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    engine.processInfo(111, {state: 'running', startTime: '9999', ppid: 1}, T0 + 10);
    assert.equal(session(engine, A), undefined);
});

test('une nouvelle fiche du registre demande une vérification du processus', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    assert.ok(engine.drainEffects().some(e => e.type === 'checkProcess' && e.pid === 111));
});

test('une fin de tour demande la lecture de la barre d\'état de la session', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Fini.'}), T0);
    assert.ok(engine.drainEffects().some(e => e.type === 'readStatus' && e.sessionId === A));
});

test('une session finie repasse au repos après le délai prévu', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Fini.'}), T0);
    advance(engine, T0 + SETTINGS.doneRestMs + 1);
    assert.equal(session(engine, A, T0 + SETTINGS.doneRestMs + 1).state, 'idle');
});

test('dire vu sur une session finie la passe au repos', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Fini.'}), T0);
    engine.action({type: 'seen', sessionId: A}, T0 + 1000);
    assert.equal(session(engine, A).state, 'idle');
});

test('dire vu sur une permission la garde en attente, mais vue', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    engine.action({type: 'seen', sessionId: A}, T0 + 1000);
    assert.equal(session(engine, A).state, 'permission');
    assert.equal(session(engine, A).seen, true);
});

test('une permission que rien ne confirme devient incertaine après le délai', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    advance(engine, T0 + SETTINGS.staleMs + 1);
    assert.equal(session(engine, A, T0 + SETTINGS.staleMs + 1).uncertain, true);
});

test('une permission confirmée par le registre ne devient pas incertaine', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    engine.registryRecord(record(A, 111, {status: 'waiting', waitingFor: 'dialog open', statusUpdatedAt: T0 + 30}), T0 + 30);
    advance(engine, T0 + SETTINGS.staleMs + 1);
    assert.equal(session(engine, A, T0 + SETTINGS.staleMs + 1).uncertain, false);
});

test('trois sessions restent distinctes', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.hookEvent(hook(B, 'Stop', {lastMessage: 'Fini.'}), T0);
    engine.hookEvent(hook(C, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    assert.deepEqual(['busy', 'done', 'permission'], [A, B, C].map(id => session(engine, id).state));
});

test('après un inventaire du registre, les sessions dont la fiche a disparu sont retirées', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    engine.registryRecord(record(B, 222), T0);
    engine.hookEvent(hook(C, 'UserPromptSubmit'), T0);
    engine.registrySync([222], T0 + 1000);
    assert.deepEqual(engine.view(T0 + 1000).sessions.map(s => s.id).sort(), [B, C]);
});

test('une demande de rafraîchissement vérifie chaque processus et relit chaque barre d\'état', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    engine.hookEvent(hook(B, 'UserPromptSubmit'), T0);
    engine.drainEffects();
    engine.requestRefresh(T0 + 1000);
    const effects = engine.drainEffects();
    assert.deepEqual(effects.filter(e => e.type === 'checkProcess').map(e => e.pid), [111]);
    assert.deepEqual(effects.filter(e => e.type === 'readStatus').map(e => e.sessionId).sort(), [A, B]);
});

// ── défauts trouvés à la relecture du 24/11 ────────────────────────────────

test('le registre au repos ne rétrograde pas une fin de tour qui pose une question', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'On continue ?'}), T0);
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0 + 300}), T0 + 300);
    assert.equal(session(engine, A).state, 'question');
    assert.equal(session(engine, A).detail, 'On continue ?');
});

test('pour une session non suivie, le registre au repos met fin à une attente', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111, {status: 'waiting', waitingFor: 'dialog open', statusUpdatedAt: T0}), T0);
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0 + 5000}), T0 + 5000);
    assert.equal(session(engine, A).state, 'done');
});

test('une fin de tour coupée garde le nombre de tâches de fond connu', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Le build tourne.', backgroundTasks: 2}), T0);
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0 + 1000);
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Encore.', backgroundTasks: 3}), T0 + 2000);
    engine.hookEvent(hook(A, 'Stop', {partial: true}), T0 + 2100);
    assert.equal(session(engine, A).background, 3);
});

test('l\'inventaire du registre fait revérifier le processus de chaque session gardée', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    engine.drainEffects();
    engine.registrySync([111], T0 + 1000);
    assert.ok(engine.drainEffects().some(e => e.type === 'checkProcess' && e.pid === 111));
});

test('l\'inventaire du registre retire une session sans processus connu et muette depuis longtemps', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Fini.'}), T0);
    engine.hookEvent(hook(B, 'UserPromptSubmit'), T0 + SETTINGS.doneRestMs);
    engine.registrySync([], T0 + SETTINGS.doneRestMs + 60000);
    assert.deepEqual(engine.view(T0 + SETTINGS.doneRestMs + 60000).sessions.map(s => s.id), [B]);
});

// ── régressions trouvées à la seconde relecture du 24/11 ───────────────────

test('une permission refusée (registre au repos, pas de fin de tour) n\'est plus en attente', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    engine.registryRecord(record(A, 111, {status: 'waiting', waitingFor: 'dialog open', statusUpdatedAt: T0 + 10}), T0 + 10);
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0 + 20000}), T0 + 20000);
    assert.equal(session(engine, A).state, 'done');
    assert.equal(engine.view(T0 + 20000).badge?.tone, 'info');
});

test('une question confirmée par le registre, puis annulée, n\'est plus en attente', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.registryRecord(record(A, 111, {status: 'waiting', waitingFor: 'input needed', statusUpdatedAt: T0 + 1000}), T0 + 1000);
    assert.equal(session(engine, A).state, 'question');
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0 + 20000}), T0 + 20000);
    assert.equal(session(engine, A).state, 'done');
});

test('une permission devenue incertaine redevient sûre quand le registre la confirme', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    engine.tick(T0 + SETTINGS.staleMs + 1000);
    assert.equal(session(engine, A, T0 + SETTINGS.staleMs + 1000).uncertain, true);
    engine.registryRecord(record(A, 111, {status: 'waiting', waitingFor: 'dialog open', statusUpdatedAt: T0 + 50}), T0 + SETTINGS.staleMs + 2000);
    const view = engine.view(T0 + SETTINGS.staleMs + 2000);
    assert.equal(view.sessions[0].uncertain, false);
    assert.deepEqual(view.badge, {count: 1, tone: 'urgent'});
});
