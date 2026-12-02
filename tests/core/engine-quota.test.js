import {assert, test} from './harness.js';
import {A, B, C, SETTINGS, T0, advance, bubbles, hook, newEngine, record} from './fixtures.js';

const R1 = T0 + 3 * 3600000;
const R2 = R1 + 5 * 3600000;
const WEEK = T0 + 3 * 24 * 3600000;

function status(sessionId, fields = {}) {
    return {sessionId, sessionName: null, contextPct: null, fiveHour: null, sevenDay: null, cost: null, ...fields};
}

function fiveHour(pct, resetsAt = R1) {
    return {fiveHour: {pct, resetsAt}};
}

test('le premier relevé de quota sert de point de départ, sans bulle', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, fiveHour(80)), T0);
    assert.equal(bubbles(advance(engine, T0 + 10000)).length, 0);
    assert.equal(engine.view(T0 + 10000).quota.fiveHour.pct, 80);
});

test('franchir un seuil de quota produit une bulle, une seule fois', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, fiveHour(40)), T0);
    engine.statusInfo(status(A, fiveHour(51)), T0 + 1000);
    const first = bubbles(advance(engine, T0 + 20000));
    assert.deepEqual(first.map(b => b.kind), ['quota5h']);
    assert.match(first[0].lines[0], /51 %/);
    engine.statusInfo(status(A, fiveHour(52)), T0 + 30000);
    assert.equal(bubbles(advance(engine, T0 + 60000)).length, 0);
    engine.statusInfo(status(A, fiveHour(76)), T0 + 70000);
    assert.equal(bubbles(advance(engine, T0 + 90000)).length, 1);
});

test('le seuil haut du quota donne une bulle d\'alerte', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, fiveHour(80)), T0);
    engine.statusInfo(status(A, fiveHour(91)), T0 + 1000);
    assert.deepEqual(bubbles(advance(engine, T0 + 20000)).map(b => b.kind), ['quota5hHigh']);
});

test('une nouvelle fenêtre de quota réarme les seuils sans bulle', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, fiveHour(80)), T0);
    engine.statusInfo(status(A, fiveHour(10, R2)), R1 + 60000);
    assert.equal(bubbles(advance(engine, R1 + 120000)).length, 0);
    engine.statusInfo(status(A, fiveHour(55, R2)), R1 + 180000);
    assert.deepEqual(bubbles(advance(engine, R1 + 240000)).map(b => b.kind), ['quota5h']);
});

test('pour une même fenêtre, le quota retenu est le plus élevé des sessions', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, fiveHour(20)), T0);
    engine.statusInfo(status(B, fiveHour(35)), T0 + 100);
    engine.statusInfo(status(A, fiveHour(25)), T0 + 200);
    assert.equal(engine.view(T0 + 300).quota.fiveHour.pct, 35);
});

test('le relevé périmé d\'une session au repos ne fait pas reculer la fenêtre', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, fiveHour(10, R2)), R1 + 60000);
    engine.statusInfo(status(B, fiveHour(95, R1)), R1 + 61000);
    assert.equal(engine.view(R1 + 62000).quota.fiveHour.pct, 10);
});

test('après l\'heure de retour, le quota affiché est marqué ancien', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, fiveHour(40)), T0);
    assert.equal(engine.view(T0 + 1000).quota.fiveHour.stale, false);
    assert.equal(engine.view(R1 + 1000).quota.fiveHour.stale, true);
});

test('quand un quota élevé revient, le chat le dit à l\'heure du retour', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, fiveHour(80)), T0);
    engine.statusInfo(status(A, fiveHour(92)), T0 + 1000);
    advance(engine, T0 + 60000);
    const shown = bubbles(advance(engine, R1 + 5000));
    assert.deepEqual(shown.map(b => b.kind), ['quotaBack']);
});

test('un arrêt pour quota atteint annonce aussi le retour du quota', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, fiveHour(60)), T0);
    engine.hookEvent(hook(A, 'StopFailure', {error: 'rate_limit'}), T0 + 1000);
    const shown = bubbles(advance(engine, R1 + 5000)).map(b => b.kind);
    assert.ok(shown.includes('quotaBack'), shown.join(','));
});

test('le quota de 7 jours a ses propres seuils', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, {sevenDay: {pct: 70, resetsAt: WEEK}}), T0);
    engine.statusInfo(status(A, {sevenDay: {pct: 76, resetsAt: WEEK}}), T0 + 1000);
    assert.deepEqual(bubbles(advance(engine, T0 + 20000)).map(b => b.kind), ['quota7d']);
});

test('le contexte qui franchit un seuil produit une bulle pour la session', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.statusInfo(status(A, {contextPct: 60}), T0);
    engine.statusInfo(status(A, {contextPct: 72.4}), T0 + 1000);
    const shown = bubbles(advance(engine, T0 + 20000));
    assert.deepEqual(shown.map(b => b.kind), ['context']);
    assert.equal(shown[0].sessionId, A);
    assert.match(shown[0].lines[0], /72 %/);
});

test('le seuil haut du contexte conseille un résumé', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.statusInfo(status(A, {contextPct: 80}), T0);
    engine.statusInfo(status(A, {contextPct: 96}), T0 + 1000);
    assert.deepEqual(bubbles(advance(engine, T0 + 20000)).map(b => b.kind), ['contextHigh']);
});

test('après un compactage, les seuils de contexte sont réarmés', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.statusInfo(status(A, {contextPct: 60}), T0);
    engine.statusInfo(status(A, {contextPct: 72}), T0 + 1000);
    advance(engine, T0 + 20000);
    engine.statusInfo(status(A, {contextPct: 20}), T0 + 30000);
    engine.statusInfo(status(A, {contextPct: 71}), T0 + 40000);
    assert.equal(bubbles(advance(engine, T0 + 60000)).length, 1);
});

test('le contexte d\'une session inconnue du chat est ignoré', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, {contextPct: 60}), T0);
    engine.statusInfo(status(A, {contextPct: 99}), T0 + 1000);
    assert.equal(bubbles(advance(engine, T0 + 20000)).length, 0);
});

test('une session suspendue est annoncée une fois', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    engine.processInfo(111, {state: 'stopped', startTime: '1000', ppid: 1}, T0 + 100);
    assert.deepEqual(bubbles(advance(engine, T0 + 20000)).map(b => b.kind), ['suspended']);
    engine.processInfo(111, {state: 'stopped', startTime: '1000', ppid: 1}, T0 + 30000);
    assert.equal(bubbles(advance(engine, T0 + 60000)).length, 0);
});

test('une session inactive est signalée quand elle franchit le seuil', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0}), T0);
    assert.equal(bubbles(advance(engine, T0 + SETTINGS.forgottenMs - 1000)).length, 0);
    const shown = bubbles(advance(engine, T0 + SETTINGS.forgottenMs + 5000));
    assert.deepEqual(shown.map(b => b.kind), ['forgotten']);
    assert.match(shown[0].lines[0], /6 h/);
});

test('plusieurs sessions inactives donnent une seule bulle', () => {
    const engine = newEngine();
    for (const [id, pid] of [[A, 111], [B, 222], [C, 333]])
        engine.registryRecord(record(id, pid, {status: 'idle', statusUpdatedAt: T0}), T0);
    const shown = bubbles(advance(engine, T0 + SETTINGS.forgottenMs + 5000));
    assert.deepEqual(shown.map(b => b.kind), ['forgottenMany']);
    assert.match(shown[0].lines[0], /^3 sessions/);
});

test('une session déjà inactive depuis longtemps au premier relevé est signalée une seule fois', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0 - 8 * 3600000}), T0);
    assert.deepEqual(bubbles(advance(engine, T0 + 10000)).map(b => b.kind), ['forgotten']);
    assert.equal(bubbles(advance(engine, T0 + 5 * 3600000)).length, 0);
});

test('deux bulles de sessions inactives sont espacées du délai prévu', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0}), T0);
    engine.registryRecord(record(B, 222, {status: 'idle', statusUpdatedAt: T0 + 600000}), T0 + 600000);
    const first = bubbles(advance(engine, T0 + SETTINGS.forgottenMs + 5000));
    assert.equal(first.length, 1);
    const early = bubbles(advance(engine, T0 + SETTINGS.forgottenMs + 700000));
    assert.equal(early.length, 0);
    const later = bubbles(advance(engine, T0 + SETTINGS.forgottenMs + SETTINGS.forgottenGapMs + 10000));
    assert.equal(later.length, 1);
});

// ── défauts trouvés à la relecture du 24/11 ────────────────────────────────

test('le retour du quota n\'est annoncé qu\'une fois, même si d\'anciens relevés reviennent', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, fiveHour(80)), T0);
    engine.statusInfo(status(A, fiveHour(92)), T0 + 1000);
    advance(engine, T0 + 60000);
    assert.deepEqual(bubbles(advance(engine, R1 + 5000)).map(b => b.kind), ['quotaBack']);
    engine.statusInfo(status(A, fiveHour(92)), R1 + 60000);
    engine.statusInfo(status(B, fiveHour(95)), R1 + 120000);
    assert.equal(bubbles(advance(engine, R1 + 600000)).length, 0);
});

test('un arrêt pour quota atteint n\'annonce pas le retour d\'une fenêtre déjà passée', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, fiveHour(60)), T0);
    engine.hookEvent(hook(A, 'StopFailure', {error: 'rate_limit'}), R1 + 60000);
    const kinds = bubbles(advance(engine, R1 + 120000)).map(b => b.kind);
    assert.ok(!kinds.includes('quotaBack'), kinds.join(','));
});

test('après un arrêt pour quota, le retour est annoncé à l\'heure donnée par le relevé suivant', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, fiveHour(60)), T0);
    engine.hookEvent(hook(A, 'StopFailure', {error: 'rate_limit'}), R1 + 60000);
    engine.statusInfo(status(A, fiveHour(100, R2)), R1 + 61000);
    const kinds = bubbles(advance(engine, R2 + 5000)).map(b => b.kind);
    assert.equal(kinds.filter(kind => kind === 'quotaBack').length, 1, kinds.join(','));
});

// ── régressions trouvées à la seconde relecture du 24/11 ───────────────────

test('le retour du quota tombé pendant un verrouillage est annoncé au retour', () => {
    const first = newEngine();
    first.statusInfo(status(A, fiveHour(80)), T0);
    first.statusInfo(status(A, fiveHour(96)), T0 + 1000);
    advance(first, T0 + 60000);
    const saved = JSON.parse(JSON.stringify(first.snapshot()));
    const second = newEngine();
    second.restore(saved, R1 + 900000);
    second.beginReplay();
    second.setEnvironment({quiet: false, discreet: false}, R1 + 900000);
    second.endReplay(R1 + 900000);
    assert.deepEqual(bubbles(advance(second, R1 + 960000)).map(b => b.kind), ['quotaBack']);
});

test('quand c\'est le quota de 7 jours qui bloque, le chat n\'annonce pas le retour du quota de 5 h', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, {fiveHour: {pct: 30, resetsAt: R1}, sevenDay: {pct: 100, resetsAt: WEEK}}), T0);
    engine.hookEvent(hook(A, 'StopFailure', {error: 'rate_limit'}), T0 + 1000);
    const kinds = bubbles(advance(engine, R1 + 60000)).map(b => b.kind);
    assert.ok(!kinds.includes('quotaBack'), kinds.join(','));
});
