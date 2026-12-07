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

test('parseHook tells running agents from other background tasks and leaves monitors out', () => {
    const event = parseHook(hook({
        hook_event_name: 'Stop',
        last_assistant_message: 'Three searches are running.',
        background_tasks: [
            {id: 'm', type: 'monitor', status: 'running', description: 'live updates'},
            {id: 'a', type: 'subagent', status: 'running', agent_type: 'general-purpose'},
            {id: 'b', type: 'subagent', status: 'running'},
            {id: 'c', type: 'subagent', status: 'completed'},
            {id: 's', type: 'shell', status: 'running', command: 'npm run dev'},
            {id: 'd', type: 'shell', status: 'killed'},
            null,
        ],
    }));
    assert.equal(event.backgroundAgents, 2);
    assert.equal(event.backgroundTasks, 1);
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

test('a permission request keeps its request id', () => {
    const event = parseHook(hook({hook_event_name: 'PermissionRequest', tool_name: 'Bash', tool_input: {command: 'git push'}, pacha_request: 'r123-456'}));
    assert.equal(event.requestId, 'r123-456');
});

test('an event without pacha_request has no request id', () => {
    const event = parseHook(hook({hook_event_name: 'PermissionRequest', tool_name: 'Bash', tool_input: {command: 'git push'}}));
    assert.equal(event.requestId, null);
    assert.equal(event.request.kind, 'command');
});

test('a Bash request keeps every line of its command', () => {
    const event = parseHook(hook({hook_event_name: 'PermissionRequest', tool_name: 'Bash', tool_input: {command: 'cd /tmp\nls -la\n\techo "done"'}}));
    assert.deepEqual(event.request, {kind: 'command', lines: [
        {text: 'cd /tmp', tone: 'plain'}, {text: 'ls -la', tone: 'plain'}, {text: '  echo "done"', tone: 'plain'},
    ], questions: [], truncated: false});
});

test('an Edit request shows the path, the removed lines then the added lines', () => {
    const event = parseHook(hook({hook_event_name: 'PermissionRequest', tool_name: 'Edit',
        tool_input: {file_path: '/home/x/a.rs', old_string: 'let a = 1;\nlet b = 2;', new_string: 'let a = 3;'}}));
    assert.deepEqual(event.request.kind, 'edit');
    assert.deepEqual(event.request.lines, [
        {text: '/home/x/a.rs', tone: 'muted'}, {text: 'let a = 1;', tone: 'removed'},
        {text: 'let b = 2;', tone: 'removed'}, {text: 'let a = 3;', tone: 'added'},
    ]);
    const multi = parseHook(hook({hook_event_name: 'PermissionRequest', tool_name: 'MultiEdit',
        tool_input: {file_path: '/home/x/a.rs', edits: [{old_string: 'a', new_string: 'b'}, {old_string: 'c', new_string: 'd'}]}}));
    assert.deepEqual(multi.request.lines.map(line => `${line.tone}:${line.text}`),
        ['muted:/home/x/a.rs', 'removed:a', 'added:b', 'removed:c', 'added:d']);
});

test('a Write request shows the path then the content', () => {
    const event = parseHook(hook({hook_event_name: 'PermissionRequest', tool_name: 'Write',
        tool_input: {file_path: '/home/x/hello.txt', content: 'hello\nworld'}}));
    assert.equal(event.request.kind, 'write');
    assert.deepEqual(event.request.lines.map(line => `${line.tone}:${line.text}`),
        ['muted:/home/x/hello.txt', 'plain:hello', 'plain:world']);
});

test('a question request keeps its questions and labels', () => {
    const event = parseHook(hook({hook_event_name: 'PermissionRequest', tool_name: 'AskUserQuestion', tool_input: {questions: [
        {question: 'Je crée salut.txt ?', header: 'Fichier', options: [{label: 'Oui', description: 'Créer'}, {label: 'Non'}], multiSelect: false},
    ]}}));
    assert.deepEqual(event.request, {kind: 'question', lines: [],
        questions: [{question: 'Je crée salut.txt ?', labels: ['Oui', 'Non'], multiSelect: false}], truncated: false});
});

test('a plan request has no lines', () => {
    const event = parseHook(hook({hook_event_name: 'PermissionRequest', tool_name: 'ExitPlanMode', tool_input: {plan: '1. Do it'}}));
    assert.deepEqual(event.request, {kind: 'plan', lines: [], questions: [], truncated: false});
});

test('another tool shows each of its fields', () => {
    const event = parseHook(hook({hook_event_name: 'PermissionRequest', tool_name: 'WebFetch', tool_input: {url: 'https://example.com', prompt: 'x', depth: 2}}));
    assert.deepEqual(event.request, {kind: 'other', lines: [
        {text: 'url: https://example.com', tone: 'plain'}, {text: 'prompt: x', tone: 'plain'}, {text: 'depth: 2', tone: 'plain'},
    ], questions: [], truncated: false});
});

test('a tool with a command shows its other fields', () => {
    const event = parseHook(hook({hook_event_name: 'PermissionRequest', tool_name: 'mcp__ssh__run', tool_input: {command: 'uptime', host: 'prod-1', description: 'Load'}}));
    assert.deepEqual(event.request.lines, [{text: 'uptime', tone: 'plain'}, {text: 'host: prod-1', tone: 'muted'}]);
});

test('a Bash request shows a sandbox escape', () => {
    const event = parseHook(hook({hook_event_name: 'PermissionRequest', tool_name: 'Bash', tool_input: {command: 'ls ~', dangerouslyDisableSandbox: true}}));
    assert.deepEqual(event.request.lines, [{text: 'ls ~', tone: 'plain'}, {text: 'dangerouslyDisableSandbox: true', tone: 'removed'}]);
});

test('an Edit replacing every occurrence says so', () => {
    const event = parseHook(hook({hook_event_name: 'PermissionRequest', tool_name: 'Edit',
        tool_input: {file_path: '/home/x/a.rs', old_string: 'a', new_string: 'b', replace_all: true}}));
    assert.deepEqual(event.request.lines.map(line => `${line.tone}:${line.text}`),
        ['muted:/home/x/a.rs', 'muted:replace_all: true', 'removed:a', 'added:b']);
});

test('an Edit keeps its added lines after many removed ones', () => {
    const removed = Array.from({length: 2500}, (_, index) => `old ${index}`).join('\n');
    const event = parseHook(hook({hook_event_name: 'PermissionRequest', tool_name: 'Edit',
        tool_input: {file_path: '/home/x/a.rs', old_string: removed, new_string: 'new line'}}));
    assert.ok(event.request.lines.some(line => line.tone === 'added' && line.text === 'new line'), 'the added line is shown');
    assert.equal(event.request.truncated, true);
});

test('a short command is not marked as cut, a long line is', () => {
    const short = parseHook(hook({hook_event_name: 'PermissionRequest', tool_name: 'Bash', tool_input: {command: 'git push'}}));
    assert.equal(short.request.truncated, false);
    const long = parseHook(hook({hook_event_name: 'PermissionRequest', tool_name: 'Bash', tool_input: {command: 'x'.repeat(12001)}}));
    assert.equal(long.request.truncated, true);
    assert.equal(long.request.lines[0].text.length, 12000);
});

test('a long command is kept whole, every line and every character', () => {
    const steps = Array.from({length: 130}, (_, index) => `echo "step ${index + 1} of a long deployment script"`);
    const wide = `curl ${'a'.repeat(600)}`;
    const event = parseHook(hook({hook_event_name: 'PermissionRequest', tool_name: 'Bash', tool_input: {command: [...steps, wide].join('\n')}}));
    assert.equal(event.request.truncated, false);
    assert.deepEqual(event.request.lines.map(line => line.text), [...steps, wide]);
});

test('a long file is kept whole in a Write request', () => {
    const content = Array.from({length: 400}, (_, index) => `line ${index + 1}`).join('\n');
    const event = parseHook(hook({hook_event_name: 'PermissionRequest', tool_name: 'Write', tool_input: {file_path: '/home/demo/notes.txt', content}}));
    assert.equal(event.request.truncated, false);
    assert.equal(event.request.lines.length, 401);
    assert.equal(event.request.lines[400].text, 'line 400');
});

test('a request clipped by the hook is marked as cut', () => {
    const event = parseHook(hook({hook_event_name: 'PermissionRequest', tool_name: 'Bash', tool_input: {command: 'ls'}, pacha_clipped: true}));
    assert.equal(event.request.truncated, true);
});

test('a RequestEnd event keeps its request id', () => {
    const event = parseHook(hook({hook_event_name: 'RequestEnd', pacha_request: 'r1-2'}));
    assert.equal(event.event, 'RequestEnd');
    assert.equal(event.requestId, 'r1-2');
    assert.equal(event.request, null);
});

test('a huge or escaped command stays bounded, its escapes shown', () => {
    const line = '\x1b[31mrm -rf build\x1b[0m\r\n' + 'x'.repeat(600) + '‮\n';
    const event = parseHook(hook({hook_event_name: 'PermissionRequest', tool_name: 'Bash', tool_input: {command: line.repeat(1500)}}));
    const lines = event.request.lines;
    assert.ok(lines.length <= 2000, `${lines.length} lines`);
    assert.ok(lines.every(entry => entry.text.length <= 12000), 'every line is clipped');
    assert.ok(lines.every(entry => !/[\x00-\x08\x0b-\x1f\x7f-\x9f‪-‮⁦-⁩]/.test(entry.text)), 'no raw control character');
    assert.equal(lines[0].text, '\\x1b[31mrm -rf build\\x1b[0m\\x0d');
    assert.equal(event.request.truncated, true);
    const unterminated = parseHook(hook({hook_event_name: 'PermissionRequest', tool_name: 'Bash', tool_input: {command: 'echo \x1b]title\nrm -rf ~'}}));
    assert.deepEqual(unterminated.request.lines.map(entry => entry.text), ['echo \\x1b]title', 'rm -rf ~'], 'nothing is swallowed');
});
