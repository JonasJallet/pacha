import {assert, test} from './harness.js';
import {A, B, C, T0, hook, newEngine, record, session} from './fixtures.js';

test('le tableau place d\'abord ce qui attend une réponse, puis ce qui travaille, puis le repos', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    engine.hookEvent(hook(B, 'UserPromptSubmit'), T0);
    engine.hookEvent(hook(C, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    assert.deepEqual(engine.view(T0).sessions.map(s => s.id), [C, B, A]);
});

test('parmi les sessions qui attendent, la plus ancienne vient d\'abord', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0 + 5000);
    engine.hookEvent(hook(B, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    assert.deepEqual(engine.view(T0 + 6000).sessions.map(s => s.id), [B, A]);
});

test('au repos complet, le chat est caché et sans pastille', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    const view = engine.view(T0);
    assert.equal(view.pose, 'hidden');
    assert.equal(view.badge, null);
    assert.equal(view.mood, 'calme');
});

test('une session qui attend met le chat au guet, avec une pastille urgente', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    const view = engine.view(T0);
    assert.equal(view.pose, 'peek');
    assert.deepEqual(view.badge, {count: 1, tone: 'urgent'});
    assert.equal(view.mood, 'attend');
});

test('une session finie non vue donne une pastille d\'information', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Fini.'}), T0);
    assert.deepEqual(engine.view(T0).badge, {count: 1, tone: 'info'});
});

test('la pastille compte ensemble ce qui attend et ce qui a fini, sur le ton le plus pressant', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Fini.'}), T0);
    engine.hookEvent(hook(B, 'StopFailure', {error: 'server_error'}), T0);
    assert.deepEqual(engine.view(T0).badge, {count: 2, tone: 'urgent'});
});

test('une session vue ne compte plus dans la pastille', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    engine.action({type: 'seen', sessionId: A}, T0 + 1000);
    const view = engine.view(T0 + 1000);
    assert.equal(view.badge, null);
    assert.equal(view.pose, 'hidden');
});

test('tout marquer comme vu vide la pastille', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    engine.hookEvent(hook(B, 'Stop', {lastMessage: 'Fini.'}), T0);
    engine.action({type: 'seenAll'}, T0 + 1000);
    assert.equal(engine.view(T0 + 1000).badge, null);
});

test('chaque ligne du tableau dit l\'état et depuis quand', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    const line = session(engine, A, T0 + 3 * 60000);
    assert.equal(line.label, 'attend ta permission');
    assert.equal(line.sinceText, '3 min');
});

test('une session non suivie le dit dans son libellé', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111, {status: 'busy', statusUpdatedAt: T0}), T0);
    assert.equal(session(engine, A).label, 'travaille (non suivie)');
});

test('une session suspendue le dit dans son libellé', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    engine.processInfo(111, {state: 'stopped', startTime: '1000', ppid: 1}, T0);
    assert.match(session(engine, A).label, /^suspendue/);
});

test('une permission devenue incertaine change de libellé et sort de la pastille', () => {
    const engine = newEngine({staleMs: 1000});
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    engine.tick(T0 + 1001);
    const view = engine.view(T0 + 1001);
    assert.equal(view.sessions[0].label, 'attendait une permission ?');
    assert.equal(view.badge, null);
});

test('le contexte lu dans la barre d\'état apparaît sur la ligne de la session', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.statusInfo({sessionId: A, sessionName: null, contextPct: 43.2, fiveHour: null, sevenDay: null, cost: 1.5}, T0);
    assert.equal(session(engine, A).contextPct, 43);
});

test('le nom de session de la barre d\'état sert de titre', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.statusInfo({sessionId: A, sessionName: 'Migration des factures', contextPct: null, fiveHour: null, sevenDay: null, cost: null}, T0);
    assert.equal(session(engine, A).name, 'Migration des factures');
});

test('en mode discret, le tableau montre le dossier et aucun détail', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    engine.hookEvent(hook(A, 'Stop', {title: 'Migration des factures', lastMessage: 'Tout est vert.'}), T0);
    engine.setEnvironment({discreet: true}, T0);
    const line = session(engine, A);
    assert.equal(line.name, 'test');
    assert.equal(line.detail, '');
});

test('l\'humeur monte avec le nombre de relances', () => {
    const engine = newEngine({remind: {permission: [1000, 2000], question: [], failed: []}});
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    engine.registryRecord(record(A, 111, {status: 'waiting', waitingFor: 'dialog open', statusUpdatedAt: T0}), T0);
    engine.tick(T0 + 700);
    assert.equal(engine.view(T0 + 700).mood, 'attend');
    engine.action({type: 'bubbleClosed'}, T0 + 800);
    engine.tick(T0 + 2100);
    assert.equal(engine.view(T0 + 2100).mood, 'insiste');
});

test('le chat malade le montre, quel que soit le reste', () => {
    const engine = newEngine();
    engine.setEnvironment({sick: true}, T0);
    const view = engine.view(T0);
    assert.equal(view.mood, 'malade');
    assert.equal(view.pose, 'peek');
});
