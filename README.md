<div align="center">

<img src="docs/apercus/readme/repos.gif" width="300" alt="Le chat assis, qui cligne des yeux et remue la queue">

# Pacha

**Un chat sur ton bureau, porte-parole de tes sessions Claude Code.**

Il te dit laquelle attend ta permission, laquelle a fini, où en sont le quota et le contexte.<br>
On peut le caresser, jouer au laser avec lui, et l'attraper pour le poser ailleurs, même sur un autre écran.

`Linux` · `Rust + QuickJS` · `paquet .deb` · `vrais miaous libres de droit` · `v0.3.0`

</div>

---

## En un coup d'œil

<table>
<tr>
<td align="center" width="33%"><img src="docs/apercus/readme/appel.gif" width="250" alt="Patte levée, il appelle"><br><b>Il t'appelle</b><br><sub>Une session attend ta permission : patte levée, miaou, bulle.</sub></td>
<td align="center" width="33%"><img src="docs/apercus/readme/joie.gif" width="250" alt="Il saute de joie"><br><b>Il se réjouit</b><br><sub>Une session a fini son tour : il saute, un « mrrp ».</sub></td>
<td align="center" width="33%"><img src="docs/apercus/readme/sommeil.gif" width="250" alt="Il s'endort en pain"><br><b>Il dort</b><br><sub>Rien ne tourne : couché en pain, il respire.</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/apercus/readme/laser.gif" width="250" alt="Il court après le point rouge"><br><b>Il joue au laser</b><br><sub>Clic du milieu : il court, s'aplatit, bondit, sur tous tes écrans.</sub></td>
<td align="center"><img src="docs/apercus/readme/porte.gif" width="250" alt="Attrapé par la nuque, il pend, puis retombe"><br><b>On l'attrape</b><br><sub>Clic maintenu : il pend par la nuque ; lâché, il retombe sur ses pattes.</sub></td>
<td align="center"><img src="docs/apercus/readme/pelages.png" width="250" alt="Les 36 pelages et motifs"><br><b>À ton goût</b><br><sub>6 pelages × 6 motifs, changés à chaud.</sub></td>
</tr>
</table>

<sub>Animations tirées du dessin du chat (`tools/dessine.py gifs`). Usage personnel : Pacha est dessiné d'après un meme qui appartient à son auteur.</sub>

## Installer

Sur Ubuntu ou Debian, un paquet, comme n'importe quelle application :

```bash
sudo apt install ./dist/pacha_0.4.0_amd64.deb   # fabriqué par tools/paquet-deb.sh
```

C'est tout. Pacha est dans le menu des applications, et il démarre avec ta session. Le paquet, la commande et les dossiers s'appellent `pacha`.

**Depuis `chat-meme`** (son nom jusqu'à la 0.3) : le paquet `pacha` le remplace ; ensuite, `sudo apt purge chat-meme` efface l'entrée de démarrage que l'ancien paquet laisse derrière lui. À la première commande, Pacha reprend les réglages de `~/.config/chat-meme` ; à son lancement, il arrête l'ancien chat s'il tourne encore et rebranche Claude Code sur `/usr/bin/pacha` s'il y était branché (sauvegarde d'abord, comme toujours). D'ici là, `/usr/bin/chat-meme` renvoie à Pacha : les réglages d'avant continuent de marcher.

<table>
<tr>
<td align="center" width="33%"><img src="docs/apercus/readme/brancher.png" width="250" alt="La bulle « Me brancher sur Claude Code ? »"><br><sub><b>Au premier lancement</b>, il propose de se brancher sur Claude Code.</sub></td>
<td align="center" width="33%"><img src="docs/apercus/readme/tableau.png" width="250" alt="Le tableau des sessions"><br><sub><b>Un clic sur lui</b> : le tableau des sessions.</sub></td>
<td align="center" width="33%"><img src="docs/apercus/readme/reglages.png" width="250" alt="La page des réglages"><br><sub><b>Réglages</b> : démarrage, pelage, sons, fermeture auto.</sub></td>
</tr>
</table>

- **Brancher** ajoute le chat aux scripts d'événement et à la barre d'état de Claude Code (`~/.claude/settings.json`). Le fichier est sauvegardé avant, l'ordre de tes clés est gardé, et rien n'est écrit si le fichier a une forme inattendue : la bulle dit alors pourquoi. **Plus tard** ne redemande plus ; le bouton reste dans les Réglages tant que ce n'est pas fait, puis une pastille verte dit « Branché sur Claude Code ».
- **Le démarrage avec la session** est posé pour tout le monde par le paquet (`/etc/xdg/autostart`). La case des Réglages le retire pour toi seul (un `~/.config/autostart/pacha.desktop` qui le masque), la recocher remet le défaut.
- **Retirer**, dans cet ordre : d'abord `pacha uninstall`, qui retire le chat des réglages de Claude Code et remet ta barre d'état d'origine ; puis `sudo apt remove pacha`. Dans l'autre ordre, Claude Code appellerait encore un programme disparu, et ta barre d'état resterait vide. Les réglages d'avant le branchement sont aussi gardés à côté d'eux : `~/.claude/settings.json.avant-pacha-*`.

Le paquet pose le programme (`/usr/bin/pacha`, et `/usr/bin/chat-meme`, son ancien nom, qui y renvoie), son entrée de menu, son icône (la tête du chat), l'entrée de démarrage et les crédits des sons (`/usr/share/doc/pacha/copyright`). Aucun script ne tourne à l'installation : rien n'est écrit dans les dossiers personnels. 3,2 Mo, 8,4 Mo une fois installé.

## Ce qu'il montre

| Tu vois | Cela veut dire |
| :-- | :-- |
| Couché en pain, les yeux fermés, il respire | Rien ne tourne. |
| Assis, éveillé : il cligne des yeux, remue la queue | Une session travaille. |
| En alerte, une pastille rouge à côté de lui | Une session t'attend (le chiffre : combien). Un clic dessus ouvre le tableau. |
| Patte levée, il miaule, une bulle | Il te le dit. Il insiste, puis s'agite, si ça dure. |
| Il saute, les yeux rieurs, pastille bleue | Une session a fini son tour. |
| Oreilles basses | Une session s'est arrêtée sur une erreur, ou le chat lui-même ne voit plus rien. |
| Yeux rieurs, il ronronne | Tu le caresses. |
| Debout, il court, s'aplatit, bondit | Vous jouez au laser. |
| Suspendu par la nuque, pattes pendantes | Tu le portes. |

Il ne se recouche pas dès que le travail s'arrête : il attend vingt secondes de calme (`dozeMs`).

Les bulles viennent du moteur commun : permission, question, arrêt sur erreur, fin de tour, quota, contexte (avec le conseil de `/compact` à 95 %), session suspendue, sessions oubliées. Chacune n'est dite qu'une fois : pas de relance, la pastille compte ce qui attend encore. Au retour d'une absence, pas de résumé : chaque session qui attend encore a sa bulle, une fois. Une seule bulle à la fois ; une permission passe devant le reste. Elles restent le temps choisi (« Fermeture auto », 10 s au départ). Quand la dernière session qui t'attendait est vue, il ne dit rien de plus.

**Les sessions portent le titre que Claude Code leur donne** (« Regroupement des deux migrations »), lu à la fin du journal de la session. Sans titre encore, le nom de leur dossier, avec un numéro si deux sessions partagent le dossier. En mode discret, le dossier seul.

## Gestes et commandes

| Geste | Commande | Effet |
| :-- | :-- | :-- |
| Clic sur le chat | | Le tableau : les sessions, leur état, depuis quand, le quota ; « Jouer au laser », « Tout vu », puis « Réglages » et « Quitter ». |
| **Clic maintenu sur le chat** (0,3 s), ou appui puis glisser | | **Il est attrapé** : il pend par la nuque sous une main fermée. On le promène où l'on veut, sur n'importe quel écran ; lâché, il tombe jusqu'au sol, se reçoit aplati, puis s'assoit. Sa place est retenue, écran compris. |
| Frotter le chat avec la souris, ou molette dessus | `pacha caresse` | Il ronronne. |
| Clic du milieu, ou « Jouer au laser » | `pacha jouer` | Un point rouge suit la souris, sur tous les écrans. Ses yeux suivent le point. Le chat court au sol, s'aplatit et bondit (une fois sur trois, plus haut) ; un point plus haut, il saute ; plus haut encore, près d'un bord extérieur, il tente de grimper, monte un peu, s'y tient un instant puis glisse jusqu'au sol, et retente plus tard (un chat ne grimpe pas un mur) ; loin d'un bord, il le regarde et tente de temps en temps un grand saut. D'un écran à l'autre, il saute la marche quand les sols ne sont pas à la même hauteur. Un clic range le jeu ; il se range seul après 30 s sans mouvement ou 2 min de jeu. Il reste où le jeu l'a mené. |
| « Vu » dans une bulle ou dans le tableau | `pacha vu` (tout) | La session sort de la pastille. |
| La croix en haut à droite | | Ferme la bulle, le tableau ou la page des réglages. |
| « Dans son coin » dans le tableau | `pacha coin` | Le renvoie dans son coin, en bas à droite de l'écran principal. |
| | `pacha silence on` / `off` | Plus aucune bulle ; la pastille continue de compter. |
| | `pacha discret on` / `off` | Aucun mot venu d'une session n'apparaît. |
| | `pacha etat` | S'il tourne, s'il est branché sur Claude Code, ce qu'il voit. |
| | `pacha essai` | Un faux événement : le chat doit répondre par une bulle. |
| | `pacha stop` / `start` | L'arrête (et l'empêche de redémarrer) ; le relance. |

Sur le chat et sur sa pastille, le pointeur devient une main : ils se cliquent. Le chat ne prend jamais le clavier, et s'efface derrière une fenêtre en plein écran. Le vide autour de lui laisse passer les clics. Pendant une partie ou un transport, sa fenêtre couvre la zone utile de tous les écrans (pas les barres du système) : la souris y est le point rouge, ou la main qui le porte.

### Plusieurs écrans

Sous Linux, le sol du chat est le bas de tous tes écrans mis côte à côte. La zone utile de chaque écran vient de GNOME (`_GTK_WORKAREAS`, ou `_NET_WORKAREA` coupée écran par écran) : le dock et la barre du haut sont ôtés.

- Il se pose où on l'a laissé, sur l'écran retenu par son nom (`DP-1`, `eDP-1`…).
- Écran débranché ou désactivé (le portable sans ses écrans) : il se pose aussitôt dans son coin de l'écran principal, et revient à sa place quand l'écran revient. Le programme lit lui-même les écrans à X (RandR) et guette leurs changements : la liste de winit pouvait garder un écran désactivé, et le chat restait assis dessus, invisible.
- Des écrans empilés l'un au-dessus de l'autre : seul le plus bas compte.

Sous Windows et macOS, il reste sur l'écran principal.

## Régler

Dans le chat : « Réglages », dans le tableau. Chaque choix s'applique aussitôt et est gardé dans `~/.config/pacha/prefs.json`.

- **Lancer à l'ouverture de session** : la case montre ce que le système fera vraiment.
- **Brancher sur Claude Code** : tant que ce n'est pas fait ; ensuite, la pastille verte, avec le petit personnage de Claude Code (dessiné d'après son logo du terminal ; marque d'Anthropic, pour un usage personnel).
- **Pelage** : taupe (le chat d'origine), noir, gris bleu, roux, crème, chocolat. **Motif** : taches, uni, tigré, siamois, smoking, tricolore.
- **Sons** et **Volume** (activés, 50 % au départ) :

  | Moment | Son |
  | :-- | :-- |
  | Une session t'attend (permission, question) | un miaou ; plus long quand elle insiste, double quand elle crie |
  | Une session s'arrête sur une erreur | un miaou plaintif |
  | Fin de tour, ou `pacha essai` | un « mrrp » |
  | Une caresse | un ronron, respiration après respiration, tant qu'elle dure |

  Un miaou au plus toutes les cinq secondes. En « Silence », plus de miaou (le ronron reste : il répond à ta main).
- **Fermeture auto** (10 s au départ) : 5 s à 3 min, ou Jamais. Bulles, tableau et page des réglages se ferment seuls ; tant que la souris est dessus, le décompte s'arrête.
- **Langue** : trois drapeaux ronds (français, anglais, japonais ; leur nom au survol), l'anglais au départ. `PACHA_LANGUE=fr` (ou `en`, `ja`, `auto` : celle du système) dans l'environnement change la langue de départ, tant que rien n'est choisi dans la page. Bulles, tableau et page changent aussitôt ; une bulle déjà montrée reste telle qu'elle a été dite. Le japonais s'écrit avec une police du système (Noto Sans CJK sous Ubuntu ; Yu Gothic ou Meiryo sous Windows, Hiragino sous macOS), projetée en mémoire : 400 Ko lus sur 19 Mo. Les commandes du terminal (`pacha etat`…) restent en français.
- En bas de la page, discrète, la version du programme.

Par des fichiers relus à chaud :

- `~/.config/pacha/settings.json`, par-dessus `data/settings.json` : `{"height": 160}` (hauteur du chat assis, 130 points par défaut), `{"marginRight": 120}`, `{"marginBottom": 48}`, `{"life": "calme"}` (mouvements de repos plus rares) ou `{"life": "fige"}` (aucun), `{"dozeMs": 60000}`, `{"tone": "sobre"}`.
- `~/.config/pacha/langue-<code>.json` (`fr`, `en`, `ja`), par-dessus `data/langues/<code>.json` : les phrases des bulles et leurs formats (durées, guillemets). Même forme que le fichier livré ; une clé absente garde sa phrase livrée. Les libellés de la fenêtre (`ui`) ne s'y retouchent pas.

### Les langues

Un fichier par langue, `data/langues/<code>.json`, aux mêmes clés : `phrases` (ce que dit le cerveau, par tons `poli` et `sobre`), `format` (durées, guillemets, listes), `ui` (les libellés de la fenêtre). Le français est la langue source : une clé absente d'une autre langue se dit en français. Un essai (`tests/core/langues.test.js`) vérifie que chaque langue a toutes les clés du français, avec les mêmes `{variables}` ; un autre, que chaque clé demandée par la fenêtre existe. Ajouter une langue : un fichier, son code dans `LANGUAGES` (`core/conductor.js`) et dans `builtin::LANGUAGES` (`natif/lib/src/lib.rs`).

## Avec Claude Code

Le chat voit les sessions de trois façons :

```
Claude Code ── événement ───▶ script d'événement ──▶ …/pacha/events/   ┐
Claude Code ── barre d'état ▶ enveloppe ───────────▶ …/pacha/status/   ├─▶ core/ ──▶ le chat
Claude Code ── registre ────▶ ~/.claude/sessions/                           ┘
```

- **Sans branchement**, le registre suffit pour savoir qui travaille et qui attend.
- **Branché**, il a le détail : la commande demandée, la dernière phrase, les fins de tour, les erreurs. Avec la barre d'état, il a aussi le quota et le contexte. Les sessions déjà ouvertes relisent leurs réglages d'elles-mêmes.
- **L'extension Claude Code de VS Code** (et de JetBrains) et **l'onglet Code de l'application de bureau** lisent les mêmes réglages : leurs sessions préviennent le chat comme celles du terminal. La documentation ne dit pas qu'elles exécutent la barre d'état : le quota et le contexte risquent de ne venir que du terminal.
- Les conversations de claude.ai ne laissent aucune trace sur la machine : le chat ne peut pas les voir.

Ce que le chat ne fait jamais : bloquer ou ralentir une session, agir à ta place (il ne répond rien, n'autorise rien, ne ferme rien), tourner en boucle au repos.

## Les sons

De vrais chats, libres de droit (CC0 ou domaine public), pris sur Freesound et Wikimedia Commons : steffcaffrey, tuberatanka, Mafon2, freemaster2, Adam Cuerden. Liens et licences : [`data/sons/SOURCES.md`](data/sons/SOURCES.md). WAV mono à 22 050 Hz, 253 Ko en tout, embarqués dans le programme et joués par le lecteur du système (`pw-play`, sinon `paplay` ; `afplay` sous macOS ; `PlaySound` sous Windows). Sans lecteur, il se tait, et `pacha etat` le dit.

```bash
python3 -I tools/sons.py depuis DOSSIER            # découpe depuis les fichiers d'origine (voir SOURCES.md)
python3 -I tools/sons.py verifie                   # format, durées, crêtes, fondus, taille
python3 -I tools/sons.py ecoute /tmp/sons.wav      # tous à la suite : pw-play /tmp/sons.wav
```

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

- La fenêtre : transparente, sans bord, au-dessus des autres, hors de la barre des tâches ; contre la barre des tâches (Windows) ou le Dock (macOS). Sous macOS, ni icône dans le Dock, ni barre de menus, sur tous les bureaux.
- Un seul écran, le principal : l'attrape s'y fait, le laser aussi.
- `install` : sous Windows, le script d'événement est écrit sans shell ; la barre d'état n'y est pas enveloppée (ni quota ni contexte).
- Lancement automatique : clé « Run » du registre (Windows), `~/Library/LaunchAgents` (macOS).
- Sons : `PlaySound` en mémoire sous Windows, `afplay -v` sous macOS.

Limites attendues : la fenêtre entière du chat reçoit la souris ; cliquer sur lui peut lui donner le clavier ; un exécutable non signé déclenche un avertissement (SmartScreen, Gatekeeper). `.github/workflows/build.yml` compilera et essaiera le programme sur les trois systèmes le jour où le projet sera sur GitHub.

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

- **`core/`** décide et orchestre, en ECMAScript pur, sans aucune fonction d'hôte. `engine.js` tient les sessions et les bulles ; `conductor.js` le démarrage, la relecture du disque, les réglages et les pannes ; `director.js` la pose et les mouvements du chat, le jeu du laser sur un sol en marches, et le transport. Les mêmes fichiers tournent dans GNOME (gjs), sous node, et dans le programme, où QuickJS est embarqué.
- **`natif/lib/`** tient :
  - le pantin (`skin.rs`, `anim.rs`) et son dessin (`paint.rs`) ;
  - le cerveau embarqué (`brain.rs`, `js/host.js`) ;
  - l'accès au système (`desk.rs`), le branchement sur Claude Code (`setup.rs`) et le démarrage (`startup.rs`) ;
  - les libellés de la fenêtre dans la langue du chat (`texts.rs`) et les drapeaux des langues (`flags.rs`) ;
  - le passage de l'ancien nom à Pacha (`passage.rs`).
- **`natif/app/`** tient :
  - la fenêtre (`stage.rs`), les écrans et leur sol (`floor.rs`, `monitors.rs`) ;
  - la forme d'entrée X11 (`shape.rs`), la police japonaise (`fonts.rs`), la voix (`voice.rs`) et les commandes (`cli.rs`, `hook.rs`).

  La fenêtre ne décide de rien, et dort quand rien ne bouge.
- La vérité est sur disque : l'état est reconstruit à chaque démarrage ; ce qui s'est passé pendant une absence ne se raconte pas, seules les sessions qui attendent encore ont leur bulle.

### Le dessin du chat

Un pantin de 19 pièces (tête, oreilles, yeux, bouches, corps, pattes, trois tronçons de queue), chacune avec son point d'attache. `tools/dessine.py` est la source du dessin (pièces, motifs, pelages) ; `skins/poli/moves.json`, écrit à la main, décrit poses et animations. Le programme les rejoue tels quels, et ses essais comparent ses calculs à ceux de la maquette. À l'écran, les couches des pièces sont peintes une fois puis assemblées par la carte graphique (`natif/lib/src/paint.rs`, `Sprites` et `assemble`) ; un essai vérifie que l'assemblage ressemble au dessin vectoriel, pose par pose.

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

## Coût mesuré

Mesures du 01/12/2026, version à distribuer, dans un GNOME Shell de test isolé qui dessine sur la vraie carte graphique (AMD Radeon intégrée) ; `tests/shell/cout.js` les refait. En pourcentage d'**un** cœur (la machine en a 8) :

| Situation | Pacha | GNOME (compositeur) |
| :-- | --: | --: |
| Endormi | 0,6 % | 0,4 % |
| Repos, éveillé (clignements, queue) | 0,6 à 0,8 % | 0,8 % |
| Une bulle | 2 à 2,5 % | 2 % |
| Une caresse | 4 % | 3 % |
| Partie de laser, un écran | 5,7 % | 6 % |
| Partie de laser, deux écrans | 5,4 % | 9 % |
| Transport | 4,5 % | 5 à 7 % |

- **Comment** : chaque couche de chaque pièce du chat est peinte une fois, à deux fois la taille de l'écran ; à chaque image, la carte graphique les assemble (un quadrilatère par couche). Le processeur ne calcule plus que la place des 19 pièces : 0,1 à 0,4 ms par image, contre 3 à 4,4 ms quand il repeignait tout le dessin vectoriel (avant le 01/12 : laser 17 %, caresse 13 %, repos 2 à 3 %). La silhouette du chat (ce qui reçoit les clics) n'est repeinte qu'à la fin d'un mouvement, ou deux fois par seconde pendant un mouvement hors jeu.
- **Plusieurs écrans** : rien de plus pour Pacha ; GNOME compose une fenêtre plus grande pendant le laser et le transport.
- **Mémoire** : 27 Mo propres au programme (dont 1 Mo pour les couches), stable après une partie et un transport.
- **Taille** : paquet de 3,2 Mo, 8,4 Mo installé (dont 253 Ko de sons). **Compilation** de la version à distribuer : 1 min 30 et 2,2 Gio la première fois, 40 s à 1 min ensuite.
- `{"life": "calme"}` espace les mouvements de repos, `{"life": "fige"}` les supprime.

## Limites connues

- Pas encore de « Y aller », de liste de notifications ni de « Ne pas déranger » du système dans le programme.
- Plusieurs écrans : Linux seulement, côte à côte ; une échelle d'écran de 1 seulement a été essayée.
- Sous Linux, le programme passe par X11 (XWayland dans une session Wayland) : c'est là qu'une fenêtre choisit sa place et reste devant les autres.
- La fin d'une attente de permission se lit dans le registre de Claude Code, qui n'est pas documenté.
- La demande de permission et la notification n'ont pas été observées sur une vraie session ; leur lecture suit la documentation. Les sessions de VS Code et de l'application de bureau ne sont pas encore vérifiées sur une vraie session.
- Pas de réponse depuis la bulle ; le mode discret se met à la main.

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
