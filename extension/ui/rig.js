// Pantin articulé : le chat en pièces (tête, corps, pattes, queue, paupières…),
// chacune tournant, glissant ou s'étirant autour de son point d'attache.
//
// Le dessin, les poses et les animations sont décrits dans un fichier de données
// (rig.json). Ce fichier-ci ne fait que les jouer, en confiant chaque mouvement au
// compositeur : le code du chat ne tourne qu'aux images-clés, jamais à chaque image.
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import St from 'gi://St';

const Mode = Clutter.AnimationMode;
const PROPERTIES = {
    r: 'rotation_angle_z', x: 'translation_x', y: 'translation_y',
    sx: 'scale_x', sy: 'scale_y', o: 'opacity',
};
const REST = {r: 0, x: 0, y: 0, sx: 1, sy: 1, o: 255};
const EASES = {
    lin: Mode.LINEAR, in: Mode.EASE_IN_QUAD, out: Mode.EASE_OUT_QUAD, inout: Mode.EASE_IN_OUT_QUAD,
    sine: Mode.EASE_IN_OUT_SINE, back: Mode.EASE_OUT_BACK, bounce: Mode.EASE_OUT_BOUNCE,
    elastic: Mode.EASE_OUT_ELASTIC, cubic: Mode.EASE_IN_OUT_CUBIC,
};
const MIN_STEP_MS = 16;

function ease(name) {
    return EASES[name] ?? Mode.EASE_IN_OUT_QUAD;
}

export class Rig {
    /**
     * @param {object} options
     * @param {object} options.data - contenu de rig.json : canvas, parts, poses, animations
     * @param {string} options.folder - dossier des images des pièces
     * @param {number} options.height - hauteur à l'écran du canevas, en pixels
     */
    constructor({data, folder, height}) {
        this._data = data;
        this._folder = folder;
        this._parts = new Map();
        this._running = new Map();
        this._serial = 0;
        this._destroyed = false;
        this._flipped = false;

        const [canvasWidth, canvasHeight] = data.canvas;
        this._k = height / canvasHeight;
        this.width = Math.round(canvasWidth * this._k);
        this.height = Math.round(height);
        this.actor = new Clutter.Actor({width: this.width, height: this.height});
        this.actor.set_pivot_point(0.5, 1);
        // Deux calques au même squelette : les liserés blancs derrière, les pièces devant.
        // Ainsi le contour suit la silhouette entière, sans trait entre deux pièces.
        this._layers = [new Clutter.Actor(), new Clutter.Actor()];
        for (const layer of this._layers) {
            layer.set_size(this.width, this.height);
            this.actor.add_child(layer);
        }
        this._build();
        this.setPose(data.rest ?? Object.keys(data.poses ?? {})[0] ?? null);
    }

    _build() {
        const parts = this._data.parts ?? [];
        const byId = new Map(parts.map(part => [part.id, part]));
        const texture = (file, width, height) => {
            // L'image est chargée à sa taille d'origine (double définition), puis réduite
            // à l'affichage : elle reste nette quand la pièce tourne ou s'étire.
            const actor = St.TextureCache.get_default().load_file_async(
                Gio.File.new_for_path(`${this._folder}/${file}`), -1, -1, 1, 1);
            actor.set_size(width, height);
            actor.set_pivot_point(0.5, 0.5);
            return actor;
        };
        // Les parents d'abord ; une pièce dont le parent manque est attachée à la racine.
        const depth = part => {
            let levels = 0;
            for (let current = part; current.parent && byId.has(current.parent) && levels < 8; current = byId.get(current.parent))
                levels++;
            return levels;
        };
        for (const part of [...parts].sort((a, b) => depth(a) - depth(b))) {
            const [left, top, width, height] = part.box.map(value => value * this._k);
            const parent = part.parent ? this._parts.get(part.parent) : null;
            const origin = parent ? parent.origin : [0, 0];
            const holders = this._layers.map((layer, index) => {
                const image = index === 0 ? part.outline : part.image;
                const holder = new Clutter.Actor({x: left - origin[0], y: top - origin[1], width, height});
                holder.set_pivot_point((part.pivot[0] * this._k - left) / width, (part.pivot[1] * this._k - top) / height);
                if (image)
                    holder.add_child(texture(image, width, height));
                (parent ? parent.holders[index] : layer).add_child(holder);
                return holder;
            });
            this._parts.set(part.id, {holders, origin: [left, top], z: part.z ?? 0, parent});
        }
        // Ordre d'empilement : parmi les pièces d'un même parent, z croissant ; une pièce
        // au z négatif passe derrière l'image de son parent.
        for (const part of [...this._parts.values()].sort((a, b) => a.z - b.z)) {
            for (const holder of part.holders) {
                const container = holder.get_parent();
                if (part.z < 0 && part.parent)
                    container.set_child_below_sibling(holder, container.get_first_child());
                else
                    container.set_child_above_sibling(holder, null);
            }
        }
    }

    get poses() {
        return Object.keys(this._data.poses ?? {});
    }

    has(animation) {
        return !!this._data.animations?.[animation];
    }

    /** Vrai si le système autorise les animations (réglage d'accessibilité). */
    get animated() {
        return St.Settings.get().enable_animations;
    }

    /** Amène chaque pièce à la place que lui donne la pose. */
    setPose(name, duration = 0, easing = 'inout') {
        const pose = this._data.poses?.[name];
        if (!pose || this._destroyed)
            return;
        this.pose = name;
        this._serial++;
        this._running.clear();
        for (const [id, part] of this._parts) {
            const target = {...REST, ...(pose[id] ?? {})};
            const values = this._values(target);
            for (const holder of part.holders) {
                holder.remove_all_transitions();
                if (duration >= MIN_STEP_MS && this.animated)
                    holder.ease({...values, duration, mode: ease(easing)});
                else
                    holder.set(values);
            }
        }
    }

    /**
     * Joue une animation : pour chaque pièce et chaque grandeur, une suite de valeurs
     * à atteindre à des moments donnés (de 0 à 1). `loop` la rejoue sans fin ; `onDone`
     * est appelé à la fin d'une animation simple.
     */
    play(name, {onDone = null} = {}) {
        const animation = this._data.animations?.[name];
        if (!animation || this._destroyed)
            return false;
        const serial = ++this._serial;
        const duration = animation.duration ?? 400;
        // Animations coupées par le système : une boucle n'a pas de sens, et une
        // animation simple pose directement son dernier état.
        const instant = !this.animated || duration < MIN_STEP_MS;
        let pending = 0;
        const finished = () => {
            if (--pending > 0 || serial !== this._serial || this._destroyed)
                return;
            if (animation.loop && !instant) {
                this.play(name, {onDone});
                return;
            }
            // « then » : la pose à reprendre une fois l'animation finie.
            if (animation.then && this._data.poses?.[animation.then])
                this.setPose(animation.then, animation.settle ?? 200);
            onDone?.();
        };
        for (const [id, track] of Object.entries(animation.tracks ?? {})) {
            const part = this._parts.get(id);
            if (!part)
                continue;
            for (const [key, values] of Object.entries(track)) {
                const property = PROPERTIES[key];
                if (!property || !Array.isArray(values) || values.length === 0)
                    continue;
                const times = track.at?.length === values.length ? track.at
                    : values.map((value, index) => (values.length === 1 ? 1 : index / (values.length - 1)));
                const scaled = values.map(value => this._value(key, value));
                pending++;
                const step = index => {
                    if (serial !== this._serial || this._destroyed)
                        return;
                    if (index >= scaled.length) {
                        finished();
                        return;
                    }
                    const span = (times[index] - (index === 0 ? 0 : times[index - 1])) * duration;
                    for (const holder of part.holders) {
                        if (instant || span < MIN_STEP_MS) {
                            holder.remove_transition(property.replace(/_/g, '-'));
                            holder[property] = scaled[index];
                        } else {
                            holder.ease({
                                [property]: scaled[index], duration: span, mode: ease(track.ease ?? animation.ease),
                                onComplete: holder === part.holders[0] ? () => step(index + 1) : undefined,
                            });
                        }
                    }
                    if (instant || span < MIN_STEP_MS)
                        step(index + 1);
                };
                step(0);
            }
        }
        if (pending === 0)
            onDone?.();
        return true;
    }

    /** Arrête ce qui se joue ; les pièces restent où elles sont. */
    stop() {
        this._serial++;
        for (const part of this._parts.values()) {
            for (const holder of part.holders)
                holder.remove_all_transitions();
        }
    }

    /** Tourne le chat vers la droite (ou le remet vers la gauche). */
    setFlip(flipped) {
        if (flipped === this._flipped)
            return;
        this._flipped = flipped;
        const direction = flipped ? -1 : 1;
        for (const layer of this._layers) {
            layer.set_pivot_point(0.5, 0.5);
            layer.scale_x = direction;
        }
        // Les pièces marquées « noflip » (une photo, par exemple) gardent leur sens :
        // leur image est retournée une seconde fois.
        for (const part of this._data.parts ?? []) {
            if (!part.noflip)
                continue;
            for (const holder of this._parts.get(part.id)?.holders ?? []) {
                const image = holder.get_first_child();
                if (image)
                    image.scale_x = direction;
            }
        }
    }

    destroy() {
        this._destroyed = true;
        this._serial++;
        this.actor.destroy();
    }

    _value(key, value) {
        if (key === 'x' || key === 'y')
            return value * this._k;
        return value;
    }

    _values(target) {
        const values = {};
        for (const [key, property] of Object.entries(PROPERTIES))
            values[property] = this._value(key, target[key]);
        return values;
    }
}
