# D'où viennent les sons du chat

Tous sont de vrais enregistrements de chats, libres de droit : CC0 (« No Rights Reserved ») ou domaine public. Rien ne vient d'un autre projet de la machine.

Ils sont découpés, convertis en WAV mono 16 bits à 22 050 Hz et ramenés à la même crête par `tools/sons.py`. Les recettes (morceau, début, fin, fondus) sont dans ce fichier.

| Son | Enregistrement | Auteur | Licence | Morceau |
| :-- | :-- | :-- | :-- | :-- |
| `miaou` | [Cat Meow1.wav](https://freesound.org/people/steffcaffrey/sounds/262312/) (Freesound 262312) | steffcaffrey | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) | 0,00 → 0,56 s |
| `miaouLong` | [cat meow](https://freesound.org/people/tuberatanka/sounds/110011/) (Freesound 110011) | tuberatanka | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) | 0,15 → 1,22 s |
| `miaouDouble` | Cat Meow1.wav (ci-dessus), puis [Cat Meow](https://freesound.org/people/Mafon2/sounds/436541/) (Freesound 436541) | steffcaffrey, Mafon2 | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) | 0,00 → 0,56 s, 0,14 s de silence, 0,03 → 0,52 s |
| `miaouTriste` | [Meow of a Siamese cat - freemaster2.wav](https://commons.wikimedia.org/wiki/File:Meow_of_a_Siamese_cat_-_freemaster2.wav) (Wikimedia Commons ; à l'origine Freesound 66518) | freemaster2 | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) | 0,18 → 1,08 s |
| `mrrp` | Cat Meow (Freesound 436541, ci-dessus) | Mafon2 | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) | 0,03 → 0,38 s |
| `ronron` | [Whiskers' purr edit.ogg](https://commons.wikimedia.org/wiki/File:Whiskers%27_purr_edit.ogg) (Wikimedia Commons) | Adam Cuerden, retouché par X! | Domaine public | 5,75 → 7,55 s : une respiration entière |

Pour Freesound, les fichiers pris sont les écoutes de haute qualité (`…-hq.mp3`) des pages ci-dessus, sous la même licence que le son.

Écartés après écoute de l'analyse : [Meow of a pleading cat.oga](https://commons.wikimedia.org/wiki/File:Meow_of_a_pleading_cat.oga) (domaine public, mais enregistré à 8 kHz, trop étouffé) et [Cat purr.wav](https://freesound.org/people/Trautwein/sounds/260881/) (CC0, ronron continu sans respiration : il se découpe mal en souffles).

## Refaire les sons

Télécharger les fichiers d'origine dans un dossier à part, sous les noms de `SOURCES` dans `tools/sons.py`, puis :

```sh
python3 -I tools/sons.py depuis DOSSIER
python3 -I tools/sons.py verifie
```

Les sons sont embarqués dans le programme à la compilation (`natif/lib/src/lib.rs`) : il faut le recompiler pour les entendre.
