// Le programme natif et ses réglages : hauteur et marges lues au démarrage, puis
// changées à chaud. À chaque fois la fenêtre prend sa taille, se replace, et le chat
// est redessiné à la taille de la fenêtre (jamais une image étirée ou rognée).
// Puis la page « Réglages » : lancement à l'ouverture de session (dans le faux dossier
// personnel du banc), pelage et motif, sons (par le lecteur factice du banc).
//   tests/shell/run.sh tests/shell/natif-reglages.js --no-extension --x11=pacha
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {OUT, ROOT, capture, check, finish, note, settle, sleep, waitFor} from './lib.js';

export const METRICS = {};

const BINARY = GLib.getenv('CHAT_MEME_BINARY') ?? `${ROOT}/natif/target/debug/pacha`;
const ours = () => global.get_window_actors().filter(actor => /pacha/i.test(actor.meta_window.get_wm_class() ?? ''));
const rectOf = actor => {
    const rect = actor.meta_window.get_frame_rect();
    return {x: rect.x, y: rect.y, width: rect.width, height: rect.height};
};
// Fenêtre attendue pour une hauteur de chat : (largeur du dessin + marge) × (sol + marges), à l'échelle.
const expected = height => ({width: Math.round(440 * height / 342), height: Math.round(456 * height / 342)});
const lastRender = () => {
    const [, bytes] = GLib.file_get_contents(`${OUT}/chat.log`);
    const lines = new TextDecoder().decode(bytes).split('\n').filter(line => line.includes('rendu '));
    return lines.length > 0 ? /rendu (\d+)x(\d+)/.exec(lines[lines.length - 1]).slice(1).map(Number) : null;
};

async function verify(label, height, right, bottom, monitor) {
    const size = expected(height);
    let place = null;
    await waitFor(() => {
        place = ours().length > 0 ? rectOf(ours()[0]) : null;
        return place !== null && place.width === size.width && place.height === size.height &&
            place.x + place.width === monitor.width - right;
    }, 8000, `${label} : fenêtre de ${size.width}×${size.height}`).catch(() => {});
    note(label, place);
    check(`${label} : la fenêtre a la taille du chat`, place?.width === size.width && place?.height === size.height,
        JSON.stringify(place));
    check(`${label} : elle est à sa place`, place && place.x + place.width === monitor.width - right &&
        place.y + place.height === monitor.height - bottom, JSON.stringify(place));
    await sleep(700);
    const render = lastRender();
    check(`${label} : le chat est redessiné à la taille de la fenêtre`,
        render !== null && render[0] === size.width && render[1] === size.height, JSON.stringify(render));
    await capture(label);
}

export async function run() {
    await settle();
    const monitor = Main.layoutManager.primaryMonitor;
    const config = `${GLib.get_user_config_dir()}/pacha`;
    GLib.mkdir_with_parents(config, 0o700);
    const write = settings => GLib.file_set_contents(`${config}/settings.json`, JSON.stringify(settings));
    write({height: 220, marginRight: 100, marginBottom: 30, life: 'fige'});

    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.setenv('PACHA_TRACE', '1', true);
    launcher.set_stderr_file_path(`${OUT}/chat.log`);
    const cat = launcher.spawnv([BINARY]);
    const started = GLib.get_monotonic_time();
    try {
        await waitFor(() => ours().length > 0, 15000, 'fenêtre du chat');
        await verify('au démarrage', 220, 100, 30, monitor);
        write({height: 150, marginRight: 100, marginBottom: 30, life: 'fige'});
        await verify('plus petit, à chaud', 150, 100, 30, monitor);
        write({height: 260, marginRight: 20, marginBottom: 0, life: 'fige'});
        await verify('plus grand, à chaud', 260, 20, 0, monitor);
    } catch (error) {
        check(`le scénario va au bout (${error.message})`, false);
    }
    // Un chat arrêté dans ses dix premières secondes repart en mode sans échec (muet,
    // sans mouvement) : on le laisse finir de démarrer avant la page des réglages.
    await sleep(Math.max(0, 11000 - (GLib.get_monotonic_time() - started) / 1000));
    cat.send_signal(15);
    await sleep(400);
    try {
        await page();
    } catch (error) {
        check(`la page des réglages va au bout (${error.message})`, false);
        await capture('page-echec');
    }
    try {
        await languages();
    } catch (error) {
        check(`le passage d'une langue à l'autre va au bout (${error.message})`, false);
        await capture('langue-echec');
    }
    finish();
}

// ───────────────────────────── la langue ─────────────────────────────

/** Les Réglages en anglais, puis en japonais (tableau compris), puis de nouveau en automatique. */
async function languages() {
    const log = 'chat-langue.log';
    const prefs = () => {
        try {
            return JSON.parse(readText(`${GLib.get_user_config_dir()}/pacha/prefs.json`));
        } catch {
            return {};
        }
    };
    const cat = launchAs(log);
    try {
        await waitFor(() => catWindow() !== null, 15000, 'fenêtre du chat');
        await sleep(11000);
        await openSettings(log);
        check('la page propose trois drapeaux, nommés chacun dans sa langue, sans « Automatique »', ['Français', 'English', '日本語']
            .every(label => controls(log)[label] !== undefined) && !Object.keys(controls(log)).some(label => label.startsWith('Automatique')),
            Object.keys(controls(log)).join(', '));
        await capture('page-drapeaux');
        await clickControl(log, 'English');
        await waitFor(() => controls(log)['Back'] !== undefined, 4000, 'page en anglais').catch(() => {});
        check('« English » : la page passe en anglais', controls(log)['Back'] !== undefined && controls(log)['Launch at login'] !== undefined,
            Object.keys(controls(log)).slice(-14).join(', '));
        check('et le choix est gardé', prefs().language === 'en', JSON.stringify(prefs()));
        await clickControl(log, '日本語');
        await waitFor(() => controls(log)['戻る'] !== undefined, 4000, 'page en japonais').catch(() => {});
        await sleep(300);
        await capture('page-japonais');
        check('« 日本語 » : la page passe en japonais', controls(log)['戻る'] !== undefined && controls(log)['ログイン時に起動'] !== undefined,
            Object.keys(controls(log)).slice(-14).join(', '));
        await clickControl(log, '戻る');
        await waitFor(() => controls(log)['終了'] !== undefined, 4000, 'tableau en japonais').catch(() => {});
        await sleep(300);
        await capture('tableau-japonais');
        check('le tableau aussi est en japonais', controls(log)['終了'] !== undefined && controls(log)['設定'] !== undefined,
            Object.keys(controls(log)).slice(-6).join(', '));
        await clickControl(log, '設定');
        await clickControl(log, 'Français');
        await waitFor(() => controls(log)['Retour'] !== undefined, 4000, 'retour au français').catch(() => {});
        check('le drapeau français ramène le français', controls(log)['Retour'] !== undefined && prefs().language === 'fr', JSON.stringify(prefs()));
        check('la trace dit les langues prises', /langue : en[\s\S]*langue : ja[\s\S]*langue : fr/.test(readText(`${OUT}/${log}`)));
    } finally {
        cat.send_signal(15);
        await sleep(400);
    }

    // À l'installation : rien de choisi, et pas de PACHA_LANGUE (le banc en met une) : l'anglais.
    const fresh = 'chat-installation.log';
    // L'ancien chat écrit encore ses préférences en partant : on attend qu'il soit parti.
    await waitFor(() => catWindow() === null, 5000, 'chat parti').catch(() => {});
    await sleep(800);
    GLib.file_set_contents(`${GLib.get_user_config_dir()}/pacha/prefs.json`, '{}');
    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.setenv('PACHA_TRACE', '1', true);
    launcher.unsetenv('PACHA_LANGUE');
    launcher.set_stderr_file_path(`${OUT}/${fresh}`);
    const installed = launcher.spawnv([BINARY]);
    try {
        await waitFor(() => catWindow() !== null, 15000, 'fenêtre du chat');
        await sleep(1500);
        for (let attempt = 0; attempt < 4 && controls(fresh)['Quit'] === undefined; attempt++) {
            const place = rectOf(catWindow());
            await click(place.x + place.width * 0.42, place.y + place.height * 0.55);
            await sleep(700);
        }
        check('à l\'installation, le chat parle anglais (système en français)', controls(fresh)['Quit'] !== undefined &&
            controls(fresh)['Settings'] !== undefined, Object.keys(controls(fresh)).join(', '));
    } finally {
        installed.send_signal(15);
        await sleep(400);
    }
}

// ───────────────────────────── la page « Réglages » ─────────────────────────────
const A = 'aaaaaaaa-0000-4000-8000-000000000001';
const B = 'bbbbbbbb-0000-4000-8000-000000000002';
const SOUNDS = () => `${OUT}/sons.log`;
const readText = path => {
    try {
        return new TextDecoder().decode(GLib.file_get_contents(path)[1]);
    } catch {
        return '';
    }
};
const soundLines = () => readText(SOUNDS()).split('\n').filter(line => line.length > 0);
const exists = path => GLib.file_test(path, GLib.FileTest.EXISTS);

function launchAs(log, player = null) {
    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.setenv('PACHA_TRACE', '1', true);
    if (player)
        launcher.setenv('PACHA_SOUND_PLAYER', player, true);
    launcher.set_stderr_file_path(`${OUT}/${log}`);
    return launcher.spawnv([BINARY]);
}

function command(...args) {
    const process = Gio.Subprocess.new([BINARY, ...args], Gio.SubprocessFlags.STDOUT_SILENCE | Gio.SubprocessFlags.STDERR_SILENCE);
    return new Promise(resolve => process.wait_async(null, (source, result) => {
        source.wait_finish(result);
        resolve(source.get_exit_status());
    }));
}

function fire(payload) {
    const process = Gio.Subprocess.new([BINARY, 'hook'], Gio.SubprocessFlags.STDIN_PIPE);
    return new Promise((resolve, reject) => {
        process.communicate_utf8_async(JSON.stringify(payload), null, (source, result) => {
            try {
                source.communicate_utf8_finish(result);
                resolve();
            } catch (error) {
                reject(error);
            }
        });
    });
}
const permission = session => fire({session_id: session, cwd: '/home/demo/Dev/boutique', hook_event_name: 'PermissionRequest',
    tool_name: 'Bash', tool_input: {command: 'ls'}});

const catWindow = () => ours().sort((a, b) => rectOf(b).y + rectOf(b).height - rectOf(a).y - rectOf(a).height)[0] ?? null;
const panelWindow = () => {
    const cat = catWindow();
    return ours().find(actor => actor !== cat) ?? null;
};

let pointer = null;
function device() {
    pointer ??= Clutter.get_default_backend().get_default_seat().create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);
    return pointer;
}
async function click(x, y, quick = false) {
    if (!quick) {
        device().notify_absolute_motion(GLib.get_monotonic_time(), x - 4, y - 3);
        await sleep(180);
    }
    device().notify_absolute_motion(GLib.get_monotonic_time(), x, y);
    await sleep(quick ? 20 : 180);
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.PRESSED);
    await sleep(quick ? 30 : 70);
    device().notify_button(GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.RELEASED);
    await sleep(quick ? 20 : 250);
}

async function moveTo(x, y) {
    device().notify_absolute_motion(GLib.get_monotonic_time(), x, y);
    await sleep(120);
}

/** Les commandes du panneau, telles que le chat les note : « commande « libellé » x y l h ». */
function controls(log) {
    const found = {};
    for (const match of readText(`${OUT}/${log}`).matchAll(/commande « (.+?) » (-?[\d.]+) (-?[\d.]+) ([\d.]+) ([\d.]+)/g))
        found[match[1]] = {x: Number(match[2]), y: Number(match[3]), width: Number(match[4]), height: Number(match[5])};
    return found;
}
async function clickControl(log, label, {fraction = 0.5, quick = false} = {}) {
    await waitFor(() => panelWindow() !== null && controls(log)[label] !== undefined, 5000, `commande « ${label} »`);
    const panel = rectOf(panelWindow());
    const control = controls(log)[label];
    await click(panel.x + control.x + control.width * fraction, panel.y + control.y + control.height / 2, quick);
}
const lastStartup = log => [...readText(`${OUT}/${log}`).matchAll(/réglages : lancement automatique (oui|non)/g)].pop()?.[1] ?? null;

/**
 * Vrai si le panneau montre le tableau : ses commandes (« Quitter », puis sa croix) sont les
 * dernières notées, et le
 * panneau est assez haut pour « Quitter » (une bulle arrivée entre-temps est plus petite).
 */
function tableShown(log) {
    const panel = panelWindow();
    const quit = controls(log)['Quitter'];
    const last = [...readText(`${OUT}/${log}`).matchAll(/commande « (.+?) »/g)].slice(-2).map(match => match[1]);
    return panel !== null && quit !== undefined && rectOf(panel).height >= quit.y + quit.height &&
        last.join(' ') === 'Quitter Fermer';
}

/** Ouvre le tableau, quoi que montre le panneau (bulle, page, rien). */
async function openTable(log) {
    for (let attempt = 0; attempt < 4 && !tableShown(log); attempt++) {
        const place = rectOf(catWindow());
        await click(place.x + place.width * 0.42, place.y + place.height * 0.55);
        await sleep(700);
    }
}

async function openSettings(log) {
    await openTable(log);
    await clickControl(log, 'Réglages');
    await sleep(400);
}

async function page() {
    const log = 'chat-page.log';
    // L'entrée de démarrage va là où GNOME la lit : dans le dossier de configuration de
    // la session, que le banc fait pointer vers un dossier temporaire. Jamais ailleurs.
    const home = GLib.get_home_dir();
    const config = GLib.get_user_config_dir();
    const work = OUT.replace(/\/out$/, '');
    const scratch = folder => folder.startsWith(`${work}/`) || folder.startsWith(`${GLib.get_tmp_dir()}/`);
    note('dossiers de la page', {home, config});
    if (!scratch(home) || !scratch(config)) {
        check('le lancement automatique vise un dossier du banc', false, `${home} · ${config}`);
        return;
    }
    check('le lancement automatique vise un dossier du banc', true, config);
    const autostart = `${config}/autostart/pacha.desktop`;
    const prefsFile = `${GLib.get_user_config_dir()}/pacha/prefs.json`;
    GLib.file_set_contents(`${GLib.get_user_config_dir()}/pacha/settings.json`, JSON.stringify({life: 'fige'}));

    const cat = launchAs(log);
    try {
        await waitFor(() => catWindow() !== null, 15000, 'fenêtre du chat');
        await sleep(1500);

        // ── une permission miaule
        await permission(A);
        await waitFor(() => soundLines().includes('miaou.wav 0.50'), 6000, 'miaou').catch(() => {});
        check('une permission miaule', soundLines().includes('miaou.wav 0.50'), JSON.stringify(soundLines()));
        await waitFor(() => panelWindow() !== null, 4000, 'bulle').catch(() => {});
        await sleep(600);

        // ── la page, pendant qu'une session attend
        await openSettings(log);
        const settingsButton = controls(log)['Réglages'];
        const quitButton = controls(log)['Quitter'];
        check('dans le tableau, « Réglages » est juste avant « Quitter »', settingsButton && quitButton &&
            Math.abs(settingsButton.y - quitButton.y) <= 2 && settingsButton.x < quitButton.x &&
            quitButton.x - (settingsButton.x + settingsButton.width) < 20, JSON.stringify({settingsButton, quitButton}));
        await waitFor(() => controls(log)['Retour'] !== undefined, 4000, 'page').catch(() => {});
        check('« Réglages » ouvre la page', controls(log)['Retour'] !== undefined, Object.keys(controls(log)).join(', '));
        // La version, discrète, en bas à gauche, sur la rangée de « Retour ».
        const cargo = readText(`${ROOT}/natif/Cargo.toml`).match(/^version = "(.+)"/m)?.[1];
        const version = controls(log)[`version ${cargo}`];
        const back = controls(log)['Retour'];
        check(`la version (${cargo}) est en bas de la page, à gauche de « Retour »`,
            version !== undefined && back !== undefined && version.x + version.width < back.x &&
            Math.abs(version.y + version.height / 2 - (back.y + back.height / 2)) <= 4,
            JSON.stringify({version, back}));
        await capture('page-reglages');
        await clickControl(log, 'Noir');
        await waitFor(() => readText(`${OUT}/${log}`).includes('pelage noir · motif taches'), 4000, 'noir').catch(() => {});
        check('changer de pelage pendant qu\'une session attend', readText(`${OUT}/${log}`).includes('pelage noir · motif taches') &&
            !/pelage .* : /.test(readText(`${OUT}/${log}`)), readText(`${OUT}/${log}`).split('\n').filter(line => line.includes('pelage')).join(' | '));
        await capture('pelage-noir');

        // ── pelage et motif, gardés
        await clickControl(log, 'Roux');
        await clickControl(log, 'Tigré');
        await waitFor(() => readText(`${OUT}/${log}`).includes('pelage roux · motif tigre'), 4000, 'roux tigré').catch(() => {});
        await sleep(300);
        const prefs = JSON.parse(readText(prefsFile) || '{}');
        check('choisir « Roux » puis « Tigré » change le chat et le garde',
            readText(`${OUT}/${log}`).includes('pelage roux · motif tigre') && prefs.coat === 'roux' && prefs.pattern === 'tigre', JSON.stringify(prefs));
        await capture('roux-tigre');

        // ── le lancement à l'ouverture de session
        await clickControl(log, 'Lancer à l\'ouverture de session');
        await waitFor(() => exists(autostart), 3000, 'entrée de bureau').catch(() => {});
        check('cocher « Lancer à l\'ouverture de session » pose le fichier', exists(autostart) && lastStartup(log) === 'oui', autostart);
        await clickControl(log, 'Lancer à l\'ouverture de session');
        await waitFor(() => !exists(autostart), 3000, 'entrée retirée').catch(() => {});
        check('décocher le retire', !exists(autostart) && lastStartup(log) === 'non');
        await clickControl(log, 'Lancer à l\'ouverture de session', {quick: true});
        await clickControl(log, 'Lancer à l\'ouverture de session', {quick: true});
        await sleep(800);
        check('deux bascules rapides : l\'état final du système suit la case',
            exists(autostart) === (lastStartup(log) === 'oui'), `fichier ${exists(autostart)}, case ${lastStartup(log)}`);
        if (exists(autostart)) {
            await clickControl(log, 'Lancer à l\'ouverture de session');
            await waitFor(() => !exists(autostart), 3000, 'entrée retirée').catch(() => {});
        }

        // ── le volume : au lâcher, un « mrrp » au nouveau volume
        await clickControl(log, 'Volume', {fraction: 0.3});
        await waitFor(() => soundLines().some(line => /^mrrp\.wav 0\.(2[5-9]|3[0-5])$/.test(line)), 3000, 'mrrp').catch(() => {});
        check('lâcher le volume joue mrrp au nouveau volume', soundLines().some(line => /^mrrp\.wav 0\.(2[5-9]|3[0-5])$/.test(line)),
            JSON.stringify(soundLines()));

        // ── sons coupés : rien
        await clickControl(log, 'Sons');
        await waitFor(() => JSON.parse(readText(prefsFile) || '{}').sound === false, 3000, 'sons coupés').catch(() => {});
        let before = soundLines().length;
        await command('essai');
        await sleep(2500);
        check('sons coupés : rien', JSON.parse(readText(prefsFile) || '{}').sound === false && soundLines().length === before,
            JSON.stringify(soundLines().slice(before)));
        await openSettings(log);
        await clickControl(log, 'Sons');
        await waitFor(() => JSON.parse(readText(prefsFile) || '{}').sound === true, 3000, 'sons remis').catch(() => {});

        // ── fermeture automatique : 5 s, la souris met en pause
        await openSettings(log);
        await clickControl(log, 'Fermeture auto', {fraction: 0.03});
        await waitFor(() => JSON.parse(readText(prefsFile) || '{}').closeMs === 5000, 3000, 'fermeture à 5 s').catch(() => {});
        check('« Fermeture auto » à 5 s', JSON.parse(readText(prefsFile) || '{}').closeMs === 5000, readText(prefsFile));
        const closesWithin = async (low, high) => {
            const start = GLib.get_monotonic_time();
            await waitFor(() => panelWindow() === null, high * 1000 + 500, 'fermeture').catch(() => {});
            const seconds = (GLib.get_monotonic_time() - start) / 1e6;
            return {ok: panelWindow() === null && seconds >= low && seconds <= high, seconds: seconds.toFixed(1)};
        };
        await moveTo(40, 40);
        let closed = await closesWithin(3.5, 8);
        check('la page se ferme seule', closed.ok, `${closed.seconds} s`);
        await openTable(log);
        const panel = rectOf(panelWindow());
        await moveTo(panel.x + panel.width / 2, panel.y + 20);
        await sleep(8000);
        check('pas sous la souris', panelWindow() !== null);
        await moveTo(40, 40);
        closed = await closesWithin(3.5, 8);
        check('elle se ferme une fois la souris partie', closed.ok, `${closed.seconds} s`);
        await command('essai');
        await waitFor(() => panelWindow() !== null, 4000, 'bulle d\'essai').catch(() => {});
        closed = await closesWithin(3.5, 8);
        check('une bulle se ferme seule', closed.ok, `${closed.seconds} s`);
        // Fermé par un clic sur le chat, puis rouvert bien plus tard d'un seul clic : le
        // tableau reste ouvert (l'échéance d'avant ne compte plus).
        const catAt = rectOf(catWindow());
        const onCat = [catAt.x + catAt.width * 0.42, catAt.y + catAt.height * 0.55];
        await click(...onCat);
        await waitFor(() => panelWindow() !== null, 3000, 'tableau ouvert d\'un clic').catch(() => {});
        await click(...onCat);
        await waitFor(() => panelWindow() === null, 3000, 'tableau fermé d\'un clic').catch(() => {});
        await sleep(6500);
        await click(...onCat);
        await sleep(1500);
        check('rouvert d\'un seul clic après une fermeture par clic, le tableau reste ouvert', panelWindow() !== null);
        await moveTo(40, 40);
        await closesWithin(3.5, 8);

        // ── « Silence » : pas de miaou
        await command('silence', 'on');
        await sleep(5500);
        before = soundLines().length;
        await permission(B);
        await sleep(3000);
        check('« Silence » : pas de miaou', !soundLines().slice(before).some(line => line.startsWith('miaou')), JSON.stringify(soundLines().slice(before)));
        await command('silence', 'off');

        // ── une caresse ronronne ; quitter pendant le ronron ne laisse aucun lecteur
        before = soundLines().length;
        await command('caresse');
        await waitFor(() => soundLines().slice(before).some(line => line.startsWith('ronron.wav')), 3000, 'ronron').catch(() => {});
        check('une caresse ronronne', soundLines().slice(before).some(line => line.startsWith('ronron.wav')), JSON.stringify(soundLines().slice(before)));
        // Le tableau (sa venue peut faire paraître une bulle en attente, d'où les essais
        // répétés), une caresse, et « Quitter » pendant que le ronron joue.
        await openTable(log);
        before = soundLines().length;
        await command('caresse');
        await waitFor(() => soundLines().slice(before).some(line => line.startsWith('ronron.wav')), 2000, 'ronron').catch(() => {});
        if (!tableShown(log))
            await openTable(log);
        await clickControl(log, 'Quitter', {quick: true});
        await waitFor(() => catWindow() === null, 5000, 'chat parti').catch(() => {});
        await sleep(1500);
        const [, out] = GLib.spawn_command_line_sync('pgrep -f lecteur-factice');
        const left = new TextDecoder().decode(out).trim();
        check('quitter pendant un ronron ne laisse aucun lecteur', catWindow() === null && left === '', left);
    } finally {
        cat.send_signal(15);
        await sleep(400);
    }

    // ── un lecteur absent : le chat se tait, mais répond
    const silent = launchAs('chat-absent.log', '/nonexistent/lecteur');
    try {
        await waitFor(() => catWindow() !== null, 15000, 'fenêtre du chat');
        await sleep(800);
        await permission(A);
        await sleep(800);
        const start = GLib.get_monotonic_time();
        const code = await command('etat');
        const seconds = (GLib.get_monotonic_time() - start) / 1e6;
        check('lecteur absent : le chat répond', code === 0 && seconds < 2 && catWindow() !== null, `code ${code}, ${seconds.toFixed(2)} s`);
    } finally {
        silent.send_signal(15);
        await sleep(400);
    }
}
