// Outils communs aux scénarios joués dans le Shell de test.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as Scripting from 'resource:///org/gnome/shell/ui/scripting.js';

export const OUT = GLib.getenv('CHAT_MEME_TEST_OUT');
export const ROOT = GLib.getenv('CHAT_MEME_TEST_ROOT');

export const sleep = Scripting.sleep;

const report = {checks: [], notes: {}};

/** Attend que `condition()` soit vraie, au plus `timeout` ms. */
export async function waitFor(condition, timeout = 5000, label = '') {
    const deadline = GLib.get_monotonic_time() + timeout * 1000;
    while (GLib.get_monotonic_time() < deadline) {
        if (condition())
            return true;
        await sleep(50);
    }
    throw new Error(`Attente dépassée : ${label || condition}`);
}

/** Attend la fin du démarrage du Shell et quitte la vue d'ensemble. */
export async function settle() {
    // Le programme d'appoint de l'outil de test s'arrête seul pendant les longs
    // scénarios ; on ne lui demandera donc pas de s'arrêter à la fin.
    await Scripting.disableHelperAutoExit();
    // L'outil de test enregistre en mémoire un journal de performance pendant tout
    // le scénario : coupé, sinon il fausse les mesures de mémoire.
    Shell.PerfLog.get_default().set_enabled(false);
    await waitFor(() => !Main.layoutManager._startingUp, 20000, 'démarrage du Shell');
    if (Main.overview.visible)
        Main.overview.hide();
    await waitFor(() => !Main.overview.visible, 5000, 'sortie de la vue d\'ensemble');
    await sleep(300);
}

/** Enregistre l'image de l'écran de test dans le dossier de sortie. */
export function capture(name) {
    const file = Gio.File.new_for_path(`${OUT}/${name}.png`);
    const stream = file.replace(null, false, Gio.FileCreateFlags.NONE, null);
    const shooter = new Shell.Screenshot();
    return new Promise((resolve, reject) => {
        shooter.screenshot(false, stream, (source, result) => {
            try {
                source.screenshot_finish(result);
                stream.close(null);
                resolve();
            } catch (error) {
                reject(error);
            }
        });
    });
}

/** Note un contrôle ; le scénario échoue à la fin si l'un d'eux est faux. */
export function check(label, ok, detail = '') {
    report.checks.push({label, ok: !!ok, detail: String(detail)});
}

export function note(key, value) {
    report.notes[key] = value;
}

/** Mémoire du processus du Shell de test, en Ko. */
export function memory() {
    const status = Shell.get_file_contents_utf8_sync('/proc/self/status');
    const read = field => Number(new RegExp(`${field}:\\s+(\\d+)`).exec(status)?.[1] ?? 0);
    return {rss: read('VmRSS'), peak: read('VmHWM'), anon: read('RssAnon')};
}

/** Écrit le rapport ; lève une erreur si un contrôle a échoué. */
export function finish() {
    report.notes.memory = memory();
    const failed = report.checks.filter(c => !c.ok);
    report.summary = `${report.checks.length - failed.length}/${report.checks.length} contrôles réussis`;
    GLib.file_set_contents(`${OUT}/report.json`, JSON.stringify(report, null, 1));
    if (failed.length > 0)
        throw new Error(`Contrôles en échec : ${failed.map(c => c.label).join(' ; ')}`);
}
