// Chat-meme : un chat-meme au bord de l'écran, porte-parole des sessions Claude Code.
//
// Ce fichier ne fait que démarrer et arrêter. Le reste :
//   core/  décide et orchestre, sans dépendance au Shell : c'est le noyau partagé
//          du projet, testé dans un terminal et copié ici à l'assemblage
//          (scripts/assemble-extension.sh) ;
//   ui/    affiche et lit les fichiers (toujours en tâche de fond).
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

import {Controller} from './ui/controller.js';

export default class ChatMemeExtension extends Extension {
    enable() {
        this._controller = new Controller(this);
        try {
            this._controller.start();
        } catch (error) {
            // Le Shell n'appelle pas disable() après un enable() en échec : on nettoie ici.
            this._controller.stop();
            this._controller = null;
            throw error;
        }
    }

    disable() {
        this._controller?.stop();
        this._controller = null;
    }
}
