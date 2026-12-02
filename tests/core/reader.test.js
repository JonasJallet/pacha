import {assert, test} from './harness.js';
import {readText} from './env.js';
import {parseHook, parseProcStat, parseRegistry, parseStatus} from '../../core/reader.js';

const SESSION = '3980c3b7-8b21-4be9-b8ca-0be6ced79e75';

function hook(fields) {
    return JSON.stringify({session_id: SESSION, cwd: '/home/x/Dev/test', ...fields});
}

test('parseHook lit une fin de tour avec son dernier message et ses tâches de fond', () => {
    const event = parseHook(hook({
        hook_event_name: 'Stop',
        last_assistant_message: 'Les tests passent.',
        background_tasks: [{id: 'a'}, {id: 'b'}],
    }));
    assert.equal(event.event, 'Stop');
    assert.equal(event.sessionId, SESSION);
    assert.equal(event.cwd, '/home/x/Dev/test');
    assert.equal(event.lastMessage, 'Les tests passent.');
    assert.equal(event.backgroundTasks, 2);
    assert.equal(event.partial, false);
});

test('parseHook résume une demande de permission pour une commande', () => {
    const event = parseHook(hook({
        hook_event_name: 'PermissionRequest',
        tool_name: 'Bash',
        tool_input: {command: 'npm run build', description: 'Construit le projet'},
    }));
    assert.equal(event.tool, 'Bash');
    assert.equal(event.toolDetail, 'npm run build');
});

test('parseHook résume une demande de permission pour un fichier par son nom', () => {
    const event = parseHook(hook({
        hook_event_name: 'PermissionRequest',
        tool_name: 'Edit',
        tool_input: {file_path: '/home/x/Dev/test/src/Facture.php', old_string: 'a', new_string: 'b'},
    }));
    assert.equal(event.toolDetail, 'Facture.php');
});

test('parseHook lit le type et le message d\'une notification', () => {
    const event = parseHook(hook({
        hook_event_name: 'Notification',
        notification_type: 'permission_prompt',
        message: 'Claude needs your permission to use Bash',
    }));
    assert.equal(event.notificationType, 'permission_prompt');
    assert.equal(event.message, 'Claude needs your permission to use Bash');
});

test('parseHook lit la raison d\'un arrêt sur erreur', () => {
    const event = parseHook(hook({hook_event_name: 'StopFailure', error: 'rate_limit', error_details: '429'}));
    assert.equal(event.error, 'rate_limit');
    assert.equal(event.errorDetails, '429');
});

test('parseHook lit le titre de session quand il est fourni', () => {
    const event = parseHook(hook({hook_event_name: 'UserPromptSubmit', prompt: 'corrige', session_title: 'Migration des factures'}));
    assert.equal(event.title, 'Migration des factures');
});

test('parseHook ne garde que la fin d\'un très long dernier message', () => {
    const long = `${'x'.repeat(9000)} Fin du message ?`;
    const event = parseHook(hook({hook_event_name: 'Stop', last_assistant_message: long}));
    assert.ok(event.lastMessage.length <= 4000, `longueur ${event.lastMessage.length}`);
    assert.ok(event.lastMessage.endsWith('Fin du message ?'));
});

// Un émoji tient en deux unités : coupé au milieu, il laisse une moitié seule, qu'un
// JSON strict refuse (le programme natif ne recevrait alors plus rien).
const HALF = /[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/;

test('parseHook ne coupe pas un émoji en deux à la fin d\'une longue commande', () => {
    const event = parseHook(hook({
        hook_event_name: 'PermissionRequest',
        tool_name: 'Bash',
        tool_input: {command: `echo ${'a'.repeat(394)}😀 et la suite`},
    }));
    assert.equal(HALF.test(event.toolDetail), false, 'pas de moitié d\'émoji');
    assert.equal(event.toolDetail.length, 399);
    assert.ok(event.toolDetail.startsWith('echo aaa') && event.toolDetail.endsWith('aaa'));
});

test('parseHook ne coupe pas un émoji en deux à la fin d\'un long champ', () => {
    const event = parseHook(hook({hook_event_name: 'Notification', message: `${'m'.repeat(399)}😀 suite`}));
    assert.equal(HALF.test(event.message), false, 'pas de moitié d\'émoji');
    assert.equal(event.message.length, 399);
    const command = parseHook(JSON.stringify({chat_meme: `${'c'.repeat(39)}😀`}));
    assert.equal(command.command, 'c'.repeat(39));
});

test('parseHook ne coupe pas un émoji en deux au début de la fin d\'un long message', () => {
    const event = parseHook(hook({hook_event_name: 'Stop', last_assistant_message: `début 😀${'x'.repeat(3999)}`}));
    assert.equal(HALF.test(event.lastMessage), false, 'pas de moitié d\'émoji');
    assert.equal(event.lastMessage.length, 3999);
});

test('parseHook récupère l\'essentiel d\'un JSON coupé en cours de route', () => {
    const cut = hook({hook_event_name: 'Stop', last_assistant_message: 'Un long message qui'}).slice(0, -12);
    const event = parseHook(cut);
    assert.equal(event.event, 'Stop');
    assert.equal(event.sessionId, SESSION);
    assert.equal(event.cwd, '/home/x/Dev/test');
    assert.equal(event.partial, true);
});

test('parseHook rend null pour un contenu vide ou sans identifiant de session', () => {
    assert.equal(parseHook(''), null);
    assert.equal(parseHook('pas du json'), null);
    assert.equal(parseHook(JSON.stringify({hook_event_name: 'Stop'})), null);
});

test('parseHook accepte un événement inconnu sans se tromper sur son nom', () => {
    const event = parseHook(hook({hook_event_name: 'FuturEvenement', inconnu: 1}));
    assert.equal(event.event, 'FuturEvenement');
});

test('parseHook lit une commande interne du chat', () => {
    const event = parseHook(JSON.stringify({chat_meme: 'test'}));
    assert.equal(event.command, 'test');
});

test('parseRegistry lit les champs utiles et rien d\'autre', () => {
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

test('parseRegistry rend null sans numéro de processus ou sans session', () => {
    assert.equal(parseRegistry(JSON.stringify({sessionId: SESSION})), null);
    assert.equal(parseRegistry(JSON.stringify({pid: 12})), null);
    assert.equal(parseRegistry('{'), null);
});

test('parseStatus lit le contexte, le quota, le nom et le coût', () => {
    const info = parseStatus(JSON.stringify({
        session_id: SESSION, session_name: 'Migration des factures',
        context_window: {used_percentage: 43.2, context_window_size: 200000},
        rate_limits: {five_hour: {used_percentage: 20, resets_at: 1795542600}, seven_day: {used_percentage: 56, resets_at: 1795557600}},
        cost: {total_cost_usd: 1.25},
    }));
    assert.equal(info.sessionId, SESSION);
    assert.equal(info.sessionName, 'Migration des factures');
    assert.equal(info.contextPct, 43.2);
    assert.deepEqual(info.fiveHour, {pct: 20, resetsAt: 1795542600000});
    assert.deepEqual(info.sevenDay, {pct: 56, resetsAt: 1795557600000});
    assert.equal(info.cost, 1.25);
});

test('parseStatus tolère l\'absence de quota et de contexte', () => {
    const info = parseStatus(JSON.stringify({session_id: SESSION}));
    assert.equal(info.contextPct, null);
    assert.equal(info.fiveHour, null);
    assert.equal(info.sevenDay, null);
});

test('parseProcStat distingue un processus suspendu d\'un processus qui tourne', () => {
    const fields = Array.from({length: 49}, (_, i) => String(i + 4));
    fields[18] = '9655';
    assert.deepEqual(parseProcStat(`11533 (claude) T ${fields.join(' ')}`), {state: 'stopped', startTime: '9655', ppid: 4});
    assert.equal(parseProcStat(`11533 (claude) S ${fields.join(' ')}`).state, 'running');
    assert.equal(parseProcStat(`11533 (claude) Z ${fields.join(' ')}`).state, 'missing');
});

test('parseProcStat résiste à un nom de programme contenant des parenthèses', () => {
    const fields = Array.from({length: 49}, () => '1');
    fields[18] = '777';
    assert.equal(parseProcStat(`42 (mon (drôle) de nom) R ${fields.join(' ')}`).startTime, '777');
});

test('parseProcStat rend null pour un contenu illisible', () => {
    assert.equal(parseProcStat(''), null);
});

// Événements réels, enregistrés avec Claude Code 2.1.331 (identifiants et chemins remplacés).
function real(name) {
    return parseHook(readText(import.meta.url, `../fixtures/claude-2.1.331/${name}.json`));
}

test('événement réel : début de session', () => {
    const event = real('SessionStart');
    assert.equal(event.event, 'SessionStart');
    assert.equal(event.source, 'startup');
    assert.equal(event.cwd, '/home/x/Dev/projet');
    assert.equal(event.partial, false);
});

test('événement réel : demande soumise', () => {
    assert.equal(real('UserPromptSubmit').event, 'UserPromptSubmit');
});

test('événement réel : la fin de tour porte le dernier message et les tâches de fond', () => {
    const event = real('Stop');
    assert.equal(event.event, 'Stop');
    assert.equal(event.lastMessage, 'ok');
    assert.equal(event.backgroundTasks, 0);
});

test('événement réel : fin de session', () => {
    const event = real('SessionEnd');
    assert.equal(event.event, 'SessionEnd');
    assert.equal(event.reason, 'other');
});
