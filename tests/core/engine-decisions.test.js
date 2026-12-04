import {assert, test} from './harness.js';
import {A, B, SETTINGS, T0, advance, bubbles, hook, newEngine, record} from './fixtures.js';

const SHOWN = T0 + SETTINGS.settleMs;
const COMMAND = {kind: 'command', lines: [{text: 'git push', tone: 'plain'}], questions: [], truncated: false};
const QUESTION = {kind: 'question', lines: [], questions: [{question: 'Je crée salut.txt ?', labels: ['Oui', 'Non'], multiSelect: false}]};

function ask(sessionId, requestId, request = COMMAND, tool = 'Bash') {
    return hook(sessionId, 'PermissionRequest', {tool, toolDetail: 'git push', requestId, request});
}

function replies(effects) {
    return effects.filter(e => e.type === 'reply');
}

function shownRequest(sessionId = A, requestId = 'r1', request = COMMAND, tool = 'Bash', engine = newEngine()) {
    engine.hookEvent(ask(sessionId, requestId, request, tool), T0);
    const shown = bubbles(advance(engine, SHOWN));
    return {engine, shown};
}

test('a permission request shows a decision bubble with its card', () => {
    const {shown} = shownRequest();
    assert.equal(shown.length, 1);
    assert.equal(shown[0].kind, 'permission');
    assert.deepEqual(shown[0].lines, ['Je peux lancer ça ?']);
    assert.deepEqual(shown[0].decision, {requestId: 'r1', kind: 'command', tool: 'Bash', name: 'test',
        lines: [{text: 'git push', tone: 'plain'}], choices: null, masked: false, truncated: false});
});

test('allowing emits a reply then a short result bubble', () => {
    const {engine} = shownRequest();
    engine.action({type: 'decide', requestId: 'r1', value: 'allow'}, SHOWN + 2000);
    const effects = engine.drainEffects();
    assert.deepEqual(replies(effects), [{type: 'reply', requestId: 'r1', body: {decision: 'allow'}}]);
    const result = bubbles(effects);
    assert.equal(result.length, 1);
    assert.equal(result[0].kind, 'decided');
    assert.deepEqual(result[0].lines, ['Validé · Claude continue']);
    assert.equal(result[0].decision, null);
    const later = advance(engine, SHOWN + 2000 + SETTINGS.decisionResultMs);
    assert.ok(later.some(e => e.type === 'hideBubble' && e.id === result[0].id), 'the result goes away');
});

test('denying emits a deny reply', () => {
    const {engine} = shownRequest();
    engine.action({type: 'decide', requestId: 'r1', value: 'deny'}, SHOWN + 2000);
    const effects = engine.drainEffects();
    assert.deepEqual(replies(effects), [{type: 'reply', requestId: 'r1', body: {decision: 'deny'}}]);
    assert.deepEqual(bubbles(effects)[0].lines, ['Refusé · Claude attend tes instructions']);
});

test('answering a question emits the chosen label', () => {
    const {engine, shown} = shownRequest(A, 'r1', QUESTION, 'AskUserQuestion');
    assert.deepEqual(shown[0].lines, ['Je crée salut.txt ?']);
    assert.deepEqual(shown[0].decision.choices, ['Oui', 'Non']);
    assert.deepEqual(shown[0].decision.lines, []);
    engine.action({type: 'answer', requestId: 'r1', label: 'Peut-être'}, SHOWN + 1000);
    assert.deepEqual(replies(engine.drainEffects()), []);
    engine.action({type: 'answer', requestId: 'r1', label: 'Oui'}, SHOWN + 2000);
    const effects = engine.drainEffects();
    assert.deepEqual(replies(effects), [{type: 'reply', requestId: 'r1', body: {decision: 'answer', label: 'Oui'}}]);
    assert.deepEqual(bubbles(effects)[0].lines, ['« Oui » envoyé à Claude']);
});

test('a reply for another request id changes nothing', () => {
    const {engine} = shownRequest();
    engine.action({type: 'decide', requestId: 'zz', value: 'allow'}, SHOWN + 1000);
    const effects = engine.drainEffects();
    assert.deepEqual(replies(effects), []);
    assert.deepEqual(effects.filter(e => e.type === 'hideBubble'), []);
});

test('the session moving on releases the request with gone', () => {
    const gone = [{type: 'reply', requestId: 'r1', body: {decision: 'gone'}}];
    const moves = [
        engine => engine.registryRecord(record(A, 4242, {status: 'busy', statusUpdatedAt: SHOWN + 5000}), SHOWN + 5000),
        engine => engine.hookEvent(hook(A, 'UserPromptSubmit'), SHOWN + 5000),
        engine => engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Done.'}), SHOWN + 5000),
        engine => engine.hookEvent(hook(A, 'SessionEnd'), SHOWN + 5000),
    ];
    for (const move of moves) {
        const {engine} = shownRequest();
        move(engine);
        assert.deepEqual(replies(engine.drainEffects()), gone);
    }
});

test('a permission_prompt notification keeps the request open', () => {
    const {engine} = shownRequest();
    engine.hookEvent(hook(A, 'Notification', {notificationType: 'permission_prompt', message: 'Claude needs your permission'}), SHOWN + 6000);
    assert.deepEqual(replies(engine.drainEffects()), []);
    engine.action({type: 'decide', requestId: 'r1', value: 'allow'}, SHOWN + 7000);
    assert.equal(replies(engine.drainEffects()).length, 1);
});

test('a new request in the same session releases the previous one', () => {
    const {engine} = shownRequest();
    engine.hookEvent(ask(A, 'r2'), SHOWN + 1000);
    assert.deepEqual(replies(engine.drainEffects()), [{type: 'reply', requestId: 'r1', body: {decision: 'gone'}}]);
    const shown = bubbles(advance(engine, SHOWN + 10000));
    assert.equal(shown.at(-1).decision.requestId, 'r2');
});

test('RequestEnd closes the request without a reply', () => {
    const {engine, shown} = shownRequest();
    engine.hookEvent(hook(A, 'RequestEnd', {requestId: 'r1'}), SHOWN + 1000);
    const effects = engine.drainEffects();
    assert.deepEqual(replies(effects), []);
    assert.ok(effects.some(e => e.type === 'hideBubble' && e.id === shown[0].id));
    engine.action({type: 'decide', requestId: 'r1', value: 'allow'}, SHOWN + 2000);
    assert.deepEqual(replies(engine.drainEffects()), []);
});

test('a plan or a multi-select menu shows no decision', () => {
    const plan = shownRequest(A, 'r1', {kind: 'plan', lines: [], questions: []}, 'ExitPlanMode').shown[0];
    assert.equal(plan.decision, null);
    assert.match(plan.lines[0], /permission/);
    const several = {kind: 'question', lines: [], questions: [{question: 'Lesquels ?', labels: ['A', 'B'], multiSelect: true}]};
    assert.equal(shownRequest(A, 'r1', several, 'AskUserQuestion').shown[0].decision, null);
});

test('in discreet mode the card is masked', () => {
    const engine = newEngine();
    engine.setEnvironment({discreet: true}, T0);
    const {shown} = shownRequest(A, 'r1', COMMAND, 'Bash', engine);
    assert.equal(shown[0].decision.masked, true);
    const question = newEngine();
    question.setEnvironment({discreet: true}, T0);
    assert.equal(shownRequest(A, 'r1', QUESTION, 'AskUserQuestion', question).shown[0].decision, null);
});

test('turning discreet on re-shows the decision masked', () => {
    const {engine, shown} = shownRequest();
    engine.setEnvironment({discreet: true}, SHOWN + 1000);
    const effects = advance(engine, SHOWN + 1000 + SETTINGS.gapMs);
    assert.ok(effects.some(e => e.type === 'hideBubble' && e.id === shown[0].id));
    const again = bubbles(effects);
    assert.equal(again.length, 1);
    assert.equal(again[0].decision.requestId, 'r1');
    assert.equal(again[0].decision.masked, true);
});

test('in quiet mode a request is released at once with gone', () => {
    const engine = newEngine();
    engine.setEnvironment({quiet: true}, T0);
    engine.hookEvent(ask(A, 'r1'), T0);
    const effects = advance(engine, SHOWN);
    assert.deepEqual(replies(effects), [{type: 'reply', requestId: 'r1', body: {decision: 'gone'}}]);
    assert.deepEqual(bubbles(effects), []);
});

test('a request without an id keeps the bubble of today', () => {
    const engine = newEngine();
    engine.hookEvent(hook(B, 'PermissionRequest', {tool: 'Bash', toolDetail: 'npm run build'}), T0);
    const shown = bubbles(advance(engine, SHOWN));
    assert.equal(shown[0].decision, null);
    assert.equal(shown[0].lines[1], '« Bash : npm run build »');
});

test('a decision bubble ignores the auto close', () => {
    for (const closeMs of [10000, null]) {
        const engine = newEngine();
        engine.setEnvironment({closeMs}, T0);
        const {shown} = shownRequest(A, 'r1', COMMAND, 'Bash', engine);
        engine.action({type: 'bubbleHover', on: true}, SHOWN + 1000);
        engine.action({type: 'bubbleHover', on: false}, SHOWN + 2000);
        const effects = advance(engine, SHOWN + 60000);
        assert.deepEqual(effects.filter(e => e.type === 'hideBubble' && e.id === shown[0].id), [], `closeMs ${closeMs}`);
    }
});

test('a decision bubble is not replaced by another notice', () => {
    for (const closeMs of [10000, null]) {
        const engine = newEngine();
        engine.setEnvironment({closeMs}, T0);
        const {shown} = shownRequest(A, 'r1', COMMAND, 'Bash', engine);
        engine.hookEvent(hook(B, 'Stop', {lastMessage: 'Done.'}), SHOWN + 1000);
        const effects = advance(engine, SHOWN + 30000);
        assert.deepEqual(bubbles(effects), [], `closeMs ${closeMs}`);
        assert.deepEqual(effects.filter(e => e.type === 'hideBubble' && e.id === shown[0].id), []);
    }
});

test('two waiting requests show one after the other, oldest first', () => {
    const engine = newEngine();
    engine.hookEvent(ask(A, 'r1'), T0);
    engine.hookEvent(ask(B, 'r2'), T0 + 100);
    const first = bubbles(advance(engine, SHOWN + 5000));
    assert.deepEqual(first.map(bubble => bubble.decision?.requestId), ['r1']);
    engine.action({type: 'decide', requestId: 'r1', value: 'allow'}, SHOWN + 6000);
    const after = advance(engine, SHOWN + 6000 + SETTINGS.decisionResultMs + SETTINGS.gapMs + 1000);
    assert.deepEqual(replies(after), [{type: 'reply', requestId: 'r1', body: {decision: 'allow'}}]);
    assert.deepEqual(bubbles(after).map(bubble => bubble.decision?.requestId ?? bubble.kind), ['decided', 'r2']);
});

test('Vu closes the decision bubble and shows the next one', () => {
    const engine = newEngine();
    engine.hookEvent(ask(A, 'r1'), T0);
    engine.hookEvent(ask(B, 'r2'), T0 + 100);
    const first = bubbles(advance(engine, SHOWN + 1000));
    engine.action({type: 'seen', sessionId: A}, SHOWN + 2000);
    const after = advance(engine, SHOWN + 2000 + SETTINGS.gapMs + 1000);
    assert.ok(after.some(e => e.type === 'hideBubble' && e.id === first[0].id));
    assert.deepEqual(replies(after), []);
    assert.deepEqual(bubbles(after).map(bubble => bubble.decision?.requestId), ['r2']);
});

test('a request expires after requestWaitMs', () => {
    const {engine, shown} = shownRequest();
    const effects = advance(engine, T0 + SETTINGS.requestWaitMs + 1);
    assert.ok(effects.some(e => e.type === 'hideBubble' && e.id === shown[0].id));
    assert.deepEqual(replies(effects), []);
    engine.action({type: 'decide', requestId: 'r1', value: 'allow'}, T0 + SETTINGS.requestWaitMs + 1000);
    assert.deepEqual(replies(engine.drainEffects()), []);
});

test('a RequestEnd for an unknown session creates nothing', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'RequestEnd', {requestId: 'r9'}), T0);
    assert.equal(engine.view(T0).sessions.length, 0);
});

test('a cut card is marked in the decision', () => {
    const {shown} = shownRequest(A, 'r1', {...COMMAND, truncated: true});
    assert.equal(shown[0].decision.truncated, true);
});
