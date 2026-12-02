// Scénario de la commande « chat-meme » : essai, état, vu, journal.
import Gio from 'gi://Gio';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {ROOT, check, finish, note, settle, sleep, waitFor} from './lib.js';

export const METRICS = {};

const UUID = 'chat-meme@jonas.local';
const A = 'aaaaaaaa-0000-4000-8000-000000000001';
const controller = () => Main.extensionManager.lookup(UUID)?.stateObj?._controller ?? null;

function run_(argv, input = null) {
    const flags = Gio.SubprocessFlags.STDOUT_PIPE | Gio.SubprocessFlags.STDERR_MERGE |
        (input === null ? 0 : Gio.SubprocessFlags.STDIN_PIPE);
    const process = Gio.Subprocess.new(argv, flags);
    return new Promise((resolve, reject) => {
        process.communicate_utf8_async(input, null, (source, result) => {
            try {
                const [, output] = source.communicate_utf8_finish(result);
                resolve({code: source.get_exit_status(), output: output ?? ''});
            } catch (error) {
                reject(error);
            }
        });
    });
}

const cli = (...args) => run_([`${ROOT}/bin/chat-meme`, ...args]);

export async function run() {
    await settle();
    await waitFor(() => controller()?.view, 8000, 'chat prêt');
    const view = controller().view;
    await waitFor(() => view._bubble?.actor.visible, 5000, 'bulle de bienvenue');
    controller().engine.action({type: 'bubbleClosed'}, Date.now());
    view.hideBubble(view._bubble.id);
    controller()._pump();
    await sleep(1500);

    const test = await cli('essai');
    check('« chat-meme essai » réussit', test.code === 0, test.output);
    await waitFor(() => view._bubble.actor.visible && /Essai réussi/.test(view._bubble._title.text), 5000, 'bulle d\'essai');

    await run_([`${ROOT}/hooks/event.sh`], JSON.stringify({
        session_id: A, cwd: '/home/jonas/Dev/test', hook_event_name: 'PermissionRequest',
        tool_name: 'Bash', tool_input: {command: 'npm run build'},
    }));
    await waitFor(() => controller().engine.view(Date.now()).badge?.count === 1, 5000, 'session en attente');

    const state = await cli('etat');
    note('etat', state.output.split('\n'));
    check('« chat-meme etat » réussit sans trace d\'erreur', state.code === 0 && !/Traceback|Error/.test(state.output), state.output.slice(-300));
    check('« chat-meme etat » liste la session et son état', /test\s+attend ta permission/.test(state.output));
    check('« chat-meme etat » donne l\'heure du dernier événement', /dernier événement\s+: il y a \d+ s/.test(state.output));

    const journal = await cli('journal');
    check('« chat-meme journal » montre les décisions sans les mots de la session',
        journal.code === 0 && /bubble/.test(journal.output) && !/npm run build/.test(journal.output), journal.output.slice(-300));

    const seen = await cli('vu');
    check('« chat-meme vu » réussit', seen.code === 0, seen.output);
    await waitFor(() => controller().engine.view(Date.now()).badge === null, 5000, 'pastille vidée par « vu »');

    const quiet = await cli('silence', 'on');
    check('« chat-meme silence on » réussit', quiet.code === 0, quiet.output);
    await waitFor(() => controller().engine.view(Date.now()).quiet, 5000, 'silence actif');
    await cli('silence', 'off');
    await waitFor(() => !controller().engine.view(Date.now()).quiet, 5000, 'silence levé');

    const bad = await cli('silence');
    check('une commande incomplète le dit et échoue', bad.code !== 0 && /on ou off/.test(bad.output), bad.output);

    const stop = await cli('stop');
    check('« chat-meme stop » réussit', stop.code === 0, stop.output);
    await waitFor(() => !Main.layoutManager.uiGroup.get_children().some(actor => actor.name === 'chatMemeRoot'), 5000, 'chat arrêté');
    const stopped = await cli('essai');
    check('chat arrêté : la commande le dit et échoue, au lieu de réussir en silence', stopped.code !== 0 && /arrêt|ne répond pas|ne tourne pas/.test(stopped.output), stopped.output);
    finish();
}
