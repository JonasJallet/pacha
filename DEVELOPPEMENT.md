# Pacha — développement

Ce que le [README](README.md) ne dit pas : compiler, comment c'est fait, les sons, ce que le chat coûte, ses limites et ses essais.

## Compiler soi-même

Il faut Rust (`rustup`). Sur ce poste, il est dans `~/.cargo`, sans toucher aux fichiers de profil.

```bash
tools/cargo-borne.sh build --release -p pacha    # cargo sous plafond de mémoire (3 Gio), une compilation à la fois
natif/target/release/pacha                       # lancé depuis un terminal, il s'en détache et rend la main
natif/target/release/pacha run                   # ou au premier plan, pour voir ses messages (PACHA_TRACE=1 : sa trace)
tools/paquet-deb.sh                                  # le paquet : dist/pacha_<version>_amd64.deb
```

La version du paquet est compilée à part (`natif/target/paquet`), les chemins de ton dossier personnel retirés du programme.

Sans paquet, `pacha install` fait le branchement à la main : il copie le programme dans `~/.local/share/pacha/` et l'ajoute aux réglages de Claude Code (`--dry-run` montre ce qui serait fait, `--autostart` le lance avec la session). `pacha uninstall` défait tout. Si tes réglages de Claude Code sont ailleurs (`CLAUDE_CONFIG_DIR`), lance `install` depuis un terminal qui connaît cette variable : le dossier est retenu pour le chat lancé avec la session.

<details>
<summary><b>Sous Windows et macOS</b></summary>

<br>

Le code est écrit pour les trois systèmes. Hors de Linux, **il n'a jamais été lancé**. `tools/verifie-cibles.sh` lui fait passer la vérification de types du compilateur pour Windows et pour macOS : cela prouve que le code propre à chaque système est bien écrit, pas qu'il se comporte bien.

- La fenêtre : transparente, sans bord, au-dessus des autres, hors de la barre des tâches, contre la barre des tâches (Windows) ou le Dock (macOS). Sous macOS, ni icône dans le Dock, ni barre de menus, sur tous les bureaux.
- Un seul écran, le principal : l'attrape s'y fait, le laser aussi.
- `install` : sous Windows, le script d'événement est écrit sans shell, la barre d'état n'y est pas enveloppée (ni quota ni contexte).
- Lancement automatique : clé « Run » du registre (Windows), `~/Library/LaunchAgents` (macOS).
- Sons : `PlaySound` en mémoire sous Windows, `afplay -v` sous macOS.

Limites attendues : la fenêtre entière du chat reçoit la souris, cliquer sur lui peut lui donner le clavier, un exécutable non signé déclenche un avertissement (SmartScreen, Gatekeeper). `.github/workflows/build.yml` compilera et essaiera le programme sur les trois systèmes le jour où le projet sera sur GitHub.

</details>

<details>
<summary><b>L'extension GNOME (la première version)</b></summary>

<br>

Une tête de chat qui dépasse du bord de l'écran, dans le programme qui dessine le bureau. Elle partage le même cerveau (`core/`), mais garde ses dossiers sous l'ancien nom (`chat-meme`).

```bash
~/Dev/chat-meme/install.sh      # puis fermer et rouvrir la session ; --dry-run pour voir, uninstall.sh pour défaire
```

Elle a en plus ce que le programme n'a pas encore : « Y aller » (mettre devant la fenêtre du terminal de la session), la liste de notifications de GNOME, le « Ne pas déranger », des portraits à toi, et `chat-meme journal`. Elle n'a qu'un écran, ni pelages, ni sons, ni page des réglages.

Si le bureau ne répond plus : console texte (Ctrl+Alt+F3), puis `gsettings set org.gnome.shell disable-user-extensions true`. Ne pas installer les deux à la fois : ils afficheraient deux chats.

</details>

## Comment c'est fait

- **`core/`** décide et orchestre, en ECMAScript pur, sans aucune fonction d'hôte. `engine.js` tient les sessions et les bulles, `conductor.js` le démarrage, la relecture du disque, les réglages et les pannes, `director.js` la pose et les mouvements du chat, le jeu du laser sur un sol en marches, et le transport. Les mêmes fichiers tournent dans GNOME (gjs), sous node, et dans le programme, où QuickJS est embarqué.
- **`natif/lib/`** tient :
  - le pantin (`skin.rs`, `anim.rs`) et son dessin (`paint.rs`) ,
  - le cerveau embarqué (`brain.rs`, `js/host.js`) ,
  - l'accès au système (`desk.rs`), le branchement sur Claude Code (`setup.rs`) et le démarrage (`startup.rs`) ,
  - les libellés de la fenêtre dans la langue du chat (`texts.rs`) et les drapeaux des langues (`flags.rs`) ,
  - le passage de l'ancien nom à Pacha (`passage.rs`).
- **`natif/app/`** tient :
  - la fenêtre (`stage.rs`), les écrans et leur sol (`floor.rs`, `monitors.rs`) ,
  - la forme d'entrée X11 (`shape.rs`), la police japonaise (`fonts.rs`), la voix (`voice.rs`) et les commandes (`cli.rs`, `hook.rs`).

  La fenêtre ne décide de rien, et dort quand rien ne bouge.
- La vérité est sur disque : l'état est reconstruit à chaque démarrage, ce qui s'est passé pendant une absence ne se raconte pas, seules les sessions qui attendent encore ont leur bulle.

### Le dessin du chat

Un pantin de 19 pièces (tête, oreilles, yeux, bouches, corps, pattes, trois tronçons de queue), chacune avec son point d'attache. `tools/dessine.py` est la source du dessin (pièces, motifs, pelages), `skins/poli/moves.json`, écrit à la main, décrit poses et animations. Le programme les rejoue tels quels, et ses essais comparent ses calculs à ceux de la maquette. À l'écran, les couches des pièces sont peintes une fois puis assemblées par la carte graphique (`natif/lib/src/paint.rs`, `Sprites` et `assemble`), un essai vérifie que l'assemblage ressemble au dessin vectoriel, pose par pose.

```bash
python3 tools/dessine.py ecrire                      # après une retouche du dessin
python3 tools/dessine.py planche /tmp/poses.png      # toutes les poses côte à côte
python3 tools/dessine.py film walk /tmp/marche.png   # une animation image par image
python3 tools/dessine.py gifs docs/apercus/readme    # les animations de ce README
python3 tools/dessine.py pelages /tmp/pelages.png    # les 36 combinaisons
python3 tools/dessine.py icone /tmp/icone            # l'icône de l'application
python3 tools/dessine.py reference natif/lib/tests/data/histoire.json   # après un changement de moves.json
```

Puis recompiler : le dessin est embarqué dans le programme.

### Les langues

Un fichier par langue, `data/langues/<code>.json`, aux mêmes clés : `phrases` (ce que dit le cerveau, par tons `poli` et `sobre`), `format` (durées, guillemets, listes), `ui` (les libellés de la fenêtre). Le français est la langue source : une clé absente d'une autre langue se dit en français. Un essai (`tests/core/langues.test.js`) vérifie que chaque langue a toutes les clés du français, avec les mêmes `{variables}`, un autre, que chaque clé demandée par la fenêtre existe. Ajouter une langue : un fichier, son code dans `LANGUAGES` (`core/conductor.js`) et dans `builtin::LANGUAGES` (`natif/lib/src/lib.rs`).

## Les sons

De vrais chats, libres de droit (CC0 ou domaine public), pris sur Freesound et Wikimedia Commons : steffcaffrey, tuberatanka, Mafon2, freemaster2, Adam Cuerden. Liens et licences : [`data/sons/SOURCES.md`](data/sons/SOURCES.md). WAV mono à 22 050 Hz, 253 Ko en tout, embarqués dans le programme et joués par le lecteur du système (`pw-play`, sinon `paplay`, `afplay` sous macOS, `PlaySound` sous Windows). Sans lecteur, il se tait, et `pacha etat` le dit.

```bash
python3 -I tools/sons.py depuis DOSSIER            # découpe depuis les fichiers d'origine (voir SOURCES.md)
python3 -I tools/sons.py verifie                   # format, durées, crêtes, fondus, taille
python3 -I tools/sons.py ecoute /tmp/sons.wav      # tous à la suite : pw-play /tmp/sons.wav
```

## Coût mesuré

Mesures du 01/12/2026, version à distribuer, dans un GNOME Shell de test isolé qui dessine sur la vraie carte graphique (AMD Radeon intégrée), `tests/shell/cout.js` les refait. En pourcentage d'**un** cœur (la machine en a 8) :

| Situation | Pacha | GNOME (compositeur) |
| :-- | --: | --: |
| Endormi | 0,6 % | 0,4 % |
| Repos, éveillé (clignements, queue) | 0,6 à 0,8 % | 0,8 % |
| Une bulle | 2 à 2,5 % | 2 % |
| Une caresse | 4 % | 3 % |
| Partie de laser, un écran | 5,7 % | 6 % |
| Partie de laser, deux écrans | 5,4 % | 9 % |
| Transport | 4,5 % | 5 à 7 % |

- **Comment** : chaque couche de chaque pièce du chat est peinte une fois, à deux fois la taille de l'écran, à chaque image, la carte graphique les assemble (un quadrilatère par couche). Le processeur ne calcule plus que la place des 19 pièces : 0,1 à 0,4 ms par image, contre 3 à 4,4 ms quand il repeignait tout le dessin vectoriel (avant le 01/12 : laser 17 %, caresse 13 %, repos 2 à 3 %). La silhouette du chat (ce qui reçoit les clics) n'est repeinte qu'à la fin d'un mouvement, ou deux fois par seconde pendant un mouvement hors jeu.
- **Plusieurs écrans** : rien de plus pour Pacha, GNOME compose une fenêtre plus grande pendant le laser et le transport.
- **Mémoire** : 27 Mo propres au programme (dont 1 Mo pour les couches), stable après une partie et un transport.
- **Taille** : paquet de 3,2 Mo, 8,4 Mo installé (dont 253 Ko de sons). **Compilation** de la version à distribuer : 1 min 30 et 2,2 Gio la première fois, 40 s à 1 min ensuite.
- `{"life": "calme"}` espace les mouvements de repos, `{"life": "fige"}` les supprime.

## Limites connues

- Pas encore de « Y aller », de liste de notifications ni de « Ne pas déranger » du système dans le programme.
- Plusieurs écrans : Linux seulement, côte à côte, une échelle d'écran de 1 seulement a été essayée.
- Sous Linux, le programme passe par X11 (XWayland dans une session Wayland) : c'est là qu'une fenêtre choisit sa place et reste devant les autres.
- La fin d'une attente de permission se lit dans le registre de Claude Code, qui n'est pas documenté.
- La demande de permission et la notification n'ont pas été observées sur une vraie session, leur lecture suit la documentation. Les sessions de VS Code et de l'application de bureau ne sont pas encore vérifiées sur une vraie session.
- Pas de réponse depuis la bulle, le mode discret se met à la main.

## Essais

```bash
tests/run-all.sh                  # tout, du plus léger au plus lourd (--sans-shell pour s'arrêter avant le Shell de test)

gjs -m tests/core/run.js          # noyau partagé (423 tests, sur gjs puis sur node), langues comprises
node tests/core/run.js
tests/hooks/test.sh               # les scripts bash lancés par Claude Code (20 contrôles)
tests/install/test.sh             # install.sh et uninstall.sh sur un faux dossier personnel (59)

tools/cargo-borne.sh test         # le programme : fenêtre, écrans, sol, police (48), bureau (20), pantin (24), démarrage (10),
                                  #   installateur et branchement (34), passage à Pacha (9), cerveau (24), langues et drapeaux (9),
                                  #   pelages (6), sons (11), et les 423 tests du noyau rejoués dans QuickJS
tests/natif/test.sh               # ses commandes, sans écran, dans un faux dossier personnel (62)
tests/paquet/test.sh [PAQUET]     # le paquet .deb, décompressé, pas installé (30)
tools/verifie-cibles.sh           # vérification de types pour Windows et macOS

tests/shell/run.sh tests/shell/smoke.js                                     # l'extension (19), features.js (34), cli.js (10), lifecycle.js (20)
tests/shell/run.sh tests/shell/natif.js --no-extension --x11=pacha      # le programme, son coût au repos, la police japonaise (26)
tests/shell/run.sh tests/shell/natif-reglages.js --no-extension --x11=pacha       # réglages, page, fermeture auto, langues (39)
tests/shell/run.sh tests/shell/natif-jeu.js --no-extension --x11=pacha            # le laser, l'escalade, son coût (26)
tests/shell/run.sh tests/shell/natif-branchement.js --no-extension --x11=pacha    # la bulle « Brancher » (9)
tests/shell/run.sh tests/shell/natif-ecrans.js --no-extension --x11=pacha --screens=1280x720,1024x768
                                  # deux écrans : la place, le laser d'un écran à l'autre, l'attrape (19)
tests/shell/run.sh tests/shell/natif-ecran-retire.js --no-extension --x11=pacha --screens=1280x720,1024x768
                                  # un écran désactivé puis rendu : le chat le suit (5)
tests/shell/prise-filmee.sh       # la prise, la pose et le laser filmés image par image : aucun chat en double
CHAT_MEME_ANCIEN=…/chat-meme-0.3.1 tests/shell/run.sh tests/shell/natif-passage.js --no-extension --x11=pacha --x11=chat-meme
                                  # le passage de chat-meme à Pacha, l'ancien chat en marche (7 ; une fois, pas dans run-all)
CHAT_MEME_BINARY=natif/target/release/pacha tests/shell/run.sh tests/shell/cout.js --no-extension --x11=pacha
                                  # le coût, situation par situation, fil par fil (une mesure, pas un essai)
```

`tests/shell/run.sh` lance un second GNOME Shell, à part de ta session (bus, réglages, dossiers séparés), plafonné à 900 Mo et en durée, un seul à la fois. `--screens=…` lui donne plusieurs écrans virtuels. Le chat y a un lecteur de sons factice qui note les sons au lieu de les jouer, et ses fichiers de démarrage ne s'écrivent que dans les dossiers temporaires du banc : tes vrais réglages ne sont jamais touchés.

## Depuis chat-meme

**Depuis `chat-meme`** (son nom jusqu'à la 0.3) : le paquet `pacha` le remplace, ensuite, `sudo apt purge chat-meme` efface l'entrée de démarrage que l'ancien paquet laisse derrière lui. À la première commande, Pacha reprend les réglages de `~/.config/chat-meme`, à son lancement, il arrête l'ancien chat s'il tourne encore et rebranche Claude Code sur `/usr/bin/pacha` s'il y était branché (sauvegarde d'abord, comme toujours). D'ici là, `/usr/bin/chat-meme` renvoie à Pacha : les réglages d'avant continuent de marcher.
