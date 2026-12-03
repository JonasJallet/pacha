import {assert, test} from './harness.js';
import {readText} from './env.js';
import {parseHook, parseProcStat, parseRegistry, parseStatus} from '../../core/reader.js';

const SESSION = '3980c3b7-8b21-4be9-b8ca-0be6ced79e75';

function hook(fields) {
    return JSON.stringify({session_id: SESSION, cwd: '/home/x/Dev/test', ...fields});
}

test('parseHook reads an end of turn with its last message and background tasks', () => {
    const event = parseHook(hook({
        hook_event_name: 'Stop',
        last_assistant_message: 'The tests pass.',
        background_tasks: [{id: 'a'}, {id: 'b'}],
    }));
    assert.equal(event.event, 'Stop');
    assert.equal(event.sessionId, SESSION);
    assert.equal(event.cwd, '/home/x/Dev/test');
    assert.equal(event.lastMessage, 'The tests pass.');
    assert.equal(event.backgroundTasks, 2);
    assert.equal(event.partial, false);
});

test('parseHook sums up a permission request for a command', () => {
    const event = parseHook(hook({
        hook_event_name: 'PermissionRequest',
        tool_name: 'Bash',
        tool_input: {command: 'npm run build', description: 'Builds the project'},
    }));
    assert.equal(event.tool, 'Bash');
    assert.equal(event.toolDetail, 'npm run build');
});

test('parseHook sums up a permission request for a file by its name', () => {
    const event = parseHook(hook({
        hook_event_name: 'PermissionRequest',
        tool_name: 'Edit',
        tool_input: {file_path: '/home/x/Dev/test/src/Invoice.php', old_string: 'a', new_string: 'b'},
    }));
    assert.equal(event.toolDetail, 'Invoice.php');
});

test('parseHook reads the type and message of a notification', () => {
    const event = parseHook(hook({
        hook_event_name: 'Notification',
        notification_type: 'permission_prompt',
        message: 'Claude needs your permission to use Bash',
    }));
    assert.equal(event.notificationType, 'permission_prompt');
    assert.equal(event.message, 'Claude needs your permission to use Bash');
});

test('parseHook reads the reason of a stop on an error', () => {
    const event = parseHook(hook({hook_event_name: 'StopFailure', error: 'rate_limit', error_details: '429'}));
    assert.equal(event.error, 'rate_limit');
    assert.equal(event.errorDetails, '429');
});

test('parseHook reads the session title when it is given', () => {
    const event = parseHook(hook({hook_event_name: 'UserPromptSubmit', prompt: 'fix it', session_title: 'Invoice migration'}));
    assert.equal(event.title, 'Invoice migration');
});

test('parseHook keeps only the end of a very long last message', () => {
    const long = `${'x'.repeat(9000)} End of the message?`;
    const event = parseHook(hook({hook_event_name: 'Stop', last_assistant_message: long}));
    assert.ok(event.lastMessage.length <= 4000, `length ${event.lastMessage.length}`);
    assert.ok(event.lastMessage.endsWith('End of the message?'));
});

const HALF = /[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/;

test('parseHook does not split an emoji at the end of a long command', () => {
    const event = parseHook(hook({
        hook_event_name: 'PermissionRequest',
        tool_name: 'Bash',
        tool_input: {command: `echo ${'a'.repeat(394)}😀 and the rest`},
    }));
    assert.equal(HALF.test(event.toolDetail), false, 'no half emoji');
    assert.equal(event.toolDetail.length, 399);
    assert.ok(event.toolDetail.startsWith('echo aaa') && event.toolDetail.endsWith('aaa'));
});

test('parseHook does not split an emoji at the end of a long field', () => {
    const event = parseHook(hook({hook_event_name: 'Notification', message: `${'m'.repeat(399)}😀 rest`}));
    assert.equal(HALF.test(event.message), false, 'no half emoji');
    assert.equal(event.message.length, 399);
    const command = parseHook(JSON.stringify({pacha: `${'c'.repeat(39)}😀`}));
    assert.equal(command.command, 'c'.repeat(39));
});

test('parseHook does not split an emoji at the start of the kept end of a long message', () => {
    const event = parseHook(hook({hook_event_name: 'Stop', last_assistant_message: `start 😀${'x'.repeat(3999)}`}));
    assert.equal(HALF.test(event.lastMessage), false, 'no half emoji');
    assert.equal(event.lastMessage.length, 3999);
});

test('parseHook salvages the essentials of a JSON cut off midway', () => {
    const cut = hook({hook_event_name: 'Stop', last_assistant_message: 'A long message that'}).slice(0, -12);
    const event = parseHook(cut);
    assert.equal(event.event, 'Stop');
    assert.equal(event.sessionId, SESSION);
    assert.equal(event.cwd, '/home/x/Dev/test');
    assert.equal(event.partial, true);
});

test('parseHook returns null for empty content or content without a session id', () => {
    assert.equal(parseHook(''), null);
    assert.equal(parseHook('not json'), null);
    assert.equal(parseHook(JSON.stringify({hook_event_name: 'Stop'})), null);
});

test('parseHook accepts an unknown event and keeps its name right', () => {
    const event = parseHook(hook({hook_event_name: 'FutureEvent', unknown: 1}));
    assert.equal(event.event, 'FutureEvent');
});

test('parseHook reads an internal cat command', () => {
    const event = parseHook(JSON.stringify({pacha: 'test'}));
    assert.equal(event.command, 'test');
});

test('parseRegistry reads the useful fields and nothing else', () => {
    const record = parseRegistry(JSON.stringify({
        pid: 11533, sessionId: SESSION, cwd: '/home/x/Dev/test', name: 'test-71', nameSource: 'derived',
        status: 'waiting', waitingFor: 'dialog open', statusUpdatedAt: 1795432512549, procStart: '9655',
        kind: 'interactive', messagingSocketPath: '/run/user/1000/secret.sock',
    }));
    assert.deepEqual(record, {
        pid: 11533, sessionId: SESSION, cwd: '/home/x/Dev/test', name: 'test-71', nameSource: 'derived',
        status: 'waiting', waitingFor: 'dialog open', statusUpdatedAt: 1795432512549, procStart: '9655',
        kind: 'interactive',
    });
});

test('parseRegistry returns null without a process id or without a session', () => {
    assert.equal(parseRegistry(JSON.stringify({sessionId: SESSION})), null);
    assert.equal(parseRegistry(JSON.stringify({pid: 12})), null);
    assert.equal(parseRegistry('{'), null);
});

test('parseStatus reads the context, quota, name and cost', () => {
    const info = parseStatus(JSON.stringify({
        session_id: SESSION, session_name: 'Invoice migration',
        context_window: {used_percentage: 43.2, context_window_size: 200000},
        rate_limits: {five_hour: {used_percentage: 20, resets_at: 1795542600}, seven_day: {used_percentage: 56, resets_at: 1795557600}},
        cost: {total_cost_usd: 1.25},
    }));
    assert.equal(info.sessionId, SESSION);
    assert.equal(info.sessionName, 'Invoice migration');
    assert.equal(info.contextPct, 43.2);
    assert.deepEqual(info.fiveHour, {pct: 20, resetsAt: 1795542600000});
    assert.deepEqual(info.sevenDay, {pct: 56, resetsAt: 1795557600000});
    assert.equal(info.cost, 1.25);
});

test('parseStatus tolerates missing quota and context', () => {
    const info = parseStatus(JSON.stringify({session_id: SESSION}));
    assert.equal(info.contextPct, null);
    assert.equal(info.fiveHour, null);
    assert.equal(info.sevenDay, null);
});

test('parseProcStat tells a suspended process from a running one', () => {
    const fields = Array.from({length: 49}, (_, i) => String(i + 4));
    fields[18] = '9655';
    assert.deepEqual(parseProcStat(`11533 (claude) T ${fields.join(' ')}`), {state: 'stopped', startTime: '9655', ppid: 4});
    assert.equal(parseProcStat(`11533 (claude) S ${fields.join(' ')}`).state, 'running');
    assert.equal(parseProcStat(`11533 (claude) Z ${fields.join(' ')}`).state, 'missing');
});

test('parseProcStat copes with a program name containing parentheses', () => {
    const fields = Array.from({length: 49}, () => '1');
    fields[18] = '777';
    assert.equal(parseProcStat(`42 (my (odd) name) R ${fields.join(' ')}`).startTime, '777');
});

test('parseProcStat returns null for unreadable content', () => {
    assert.equal(parseProcStat(''), null);
});

function real(name) {
    return parseHook(readText(import.meta.url, `../fixtures/claude-2.1.331/${name}.json`));
}

test('real event: session start', () => {
    const event = real('SessionStart');
    assert.equal(event.event, 'SessionStart');
    assert.equal(event.source, 'startup');
    assert.equal(event.cwd, '/home/x/Dev/project');
    assert.equal(event.partial, false);
});

test('real event: prompt submitted', () => {
    assert.equal(real('UserPromptSubmit').event, 'UserPromptSubmit');
});

test('real event: the end of turn carries the last message and background tasks', () => {
    const event = real('Stop');
    assert.equal(event.event, 'Stop');
    assert.equal(event.lastMessage, 'ok');
    assert.equal(event.backgroundTasks, 0);
});

test('real event: session end', () => {
    const event = real('SessionEnd');
    assert.equal(event.event, 'SessionEnd');
    assert.equal(event.reason, 'other');
});
