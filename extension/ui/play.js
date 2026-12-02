// Jeu du laser : un point rouge suit la souris dans une bande au bas de l'écran,
// le chat lui court après. Aucun suivi de la souris hors de cette bande, et
// aucun minuteur régulier : seuls les mouvements de souris font avancer le jeu.
import Clutter from 'gi://Clutter';
import St from 'gi://St';

import {now} from './scheduler.js';
import * as Style from './style.js';

const DOT = 14;
const RETARGET_MS = 90;
const POUNCE_MS = 800;

function clamp(value, low, high) {
    return Math.max(low, Math.min(value, high));
}

export class Play {
    /**
     * @param {object} context
     * @param {Clutter.Actor} context.layer - calque du chat (aux dimensions de l'écran)
     * @param {Clutter.Actor} context.box - boîte du chat, déplacée par translation
     * @param {Clutter.Actor} context.head - portrait, incliné et soulevé pendant le jeu
     * @param {number} context.size - côté du chat en pixels
     * @param {object} context.settings - réglages (playIdleStopMs, playMaxMs)
     * @param {object} context.scheduler - minuteur unique de l'extension
     * @param {Function} context.onEnd - appelé avec {catches, x} à la fin du jeu
     * @param {Function} context.guard - enveloppe de protection des rappels
     */
    constructor({layer, box, head, size, settings, scheduler, onEnd, guard}) {
        this._layer = layer;
        this._box = box;
        this._head = head;
        this._size = size;
        this._settings = settings;
        this._scheduler = scheduler;
        this._onEnd = onEnd;
        this._running = false;
        this._catches = 0;

        const stripHeight = Math.round(size * 2.2);
        this._strip = new St.Widget({reactive: true});
        this._strip.set_position(0, layer.height - stripHeight);
        this._strip.set_size(layer.width, stripHeight);
        this._dot = new St.Widget({style: Style.LASER, reactive: false});
        this._dotSize = DOT * St.ThemeContext.get_for_stage(global.stage).scale_factor;
        this._strip.connect('motion-event', guard((actor, event) => {
            this._onMotion(event);
            return Clutter.EVENT_STOP;
        }));
        this._strip.connect('button-release-event', guard(() => {
            this.stop();
            return Clutter.EVENT_STOP;
        }));
    }

    get running() {
        return this._running;
    }

    start() {
        if (this._running)
            return;
        this._running = true;
        this._started = now();
        this._lastMotion = this._started;
        this._lastTarget = 0;
        this._lastPounce = 0;
        // La bande va tout au fond du calque : la bulle et la tête restent cliquables.
        this._layer.insert_child_at_index(this._strip, 0);
        this._layer.add_child(this._dot);
        this._dot.set_position(this._box.x - this._size, this._layer.height - this._size * 0.6);
        this._arm();
    }

    /** Arrête le jeu ; le chat reste où le jeu l'a mené. */
    stop() {
        if (!this._running)
            return;
        this._running = false;
        this._scheduler.clear('play');
        this._layer.remove_child(this._strip);
        this._layer.remove_child(this._dot);
        this._box.remove_all_transitions();
        this._head.remove_all_transitions();
        this._head.set({rotation_angle_z: 0, translation_y: 0, scale_x: 1, scale_y: 1});
        this._onEnd({catches: this._catches, x: this._box.x + this._box.translation_x});
    }

    destroy() {
        if (this._running) {
            this._running = false;
            this._scheduler.clear('play');
        }
        this._strip.destroy();
        this._dot.destroy();
    }

    _arm() {
        const settings = this._settings;
        const deadline = Math.min(this._lastMotion + settings.playIdleStopMs, this._started + settings.playMaxMs);
        this._scheduler.set('play', deadline, () => {
            const time = now();
            if (time >= this._started + settings.playMaxMs || time >= this._lastMotion + settings.playIdleStopMs)
                this.stop();
            else
                this._arm();
        });
    }

    _onMotion(event) {
        const [stageX, stageY] = event.get_coords();
        const [, x, y] = this._layer.transform_stage_point(stageX, stageY);
        this._dot.set_position(Math.round(x - this._dotSize / 2), Math.round(y - this._dotSize / 2));
        const time = now();
        this._lastMotion = time;
        if (time - this._lastTarget < RETARGET_MS)
            return;
        this._lastTarget = time;

        const box = this._box;
        const size = this._size;
        const center = box.x + box.translation_x + size / 2;
        const distance = x - center;
        const target = clamp(x - size / 2, 4, this._layer.width - size - 4) - box.x;
        box.ease({
            translation_x: target,
            duration: clamp(Math.abs(distance) * 1.1, 120, 900),
            mode: Clutter.AnimationMode.EASE_OUT_QUAD,
        });
        this._head.ease({
            rotation_angle_z: clamp(distance / 14, -9, 9),
            duration: 140,
            mode: Clutter.AnimationMode.EASE_OUT_QUAD,
        });
        const close = Math.abs(distance) < size * 0.42 && y > this._layer.height - size * 1.25;
        if (close && time - this._lastPounce > POUNCE_MS) {
            this._lastPounce = time;
            this._catches++;
            this._head.ease({
                translation_y: -size * 0.28,
                duration: 130,
                mode: Clutter.AnimationMode.EASE_OUT_QUAD,
                onComplete: () => this._head.ease({
                    translation_y: 0,
                    duration: 300,
                    mode: Clutter.AnimationMode.EASE_OUT_BOUNCE,
                }),
            });
        }
    }
}
