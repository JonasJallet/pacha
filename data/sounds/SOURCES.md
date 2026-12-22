# Where the cat's sounds come from

All of them are real recordings of cats, free of rights: CC0 ("No Rights Reserved") or public domain. Nothing comes from another project on the machine.

They are cut, converted to 16-bit mono WAV at 22,050 Hz and brought to the same peak by `tools/sounds.py`. The recipes (excerpt, start, end, fades) are in that file.

| Sound | Recording | Author | Licence | Excerpt |
| :-- | :-- | :-- | :-- | :-- |
| `meow` | [Cat Meow1.wav](https://freesound.org/people/steffcaffrey/sounds/262312/) (Freesound 262312) | steffcaffrey | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) | 0.00 → 0.56 s |
| `meowLong` | [cat meow](https://freesound.org/people/tuberatanka/sounds/110011/) (Freesound 110011) | tuberatanka | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) | 0.15 → 1.22 s |
| `meowDouble` | Cat Meow1.wav (above), then [Cat Meow](https://freesound.org/people/Mafon2/sounds/436541/) (Freesound 436541) | steffcaffrey, Mafon2 | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) | 0.00 → 0.56 s, 0.14 s of silence, 0.03 → 0.52 s |
| `meowSad` | [Meow of a Siamese cat - freemaster2.wav](https://commons.wikimedia.org/wiki/File:Meow_of_a_Siamese_cat_-_freemaster2.wav) (Wikimedia Commons, originally Freesound 66518) | freemaster2 | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) | 0.18 → 1.08 s |
| `mrrp` | Cat Meow (Freesound 436541, above) | Mafon2 | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) | 0.03 → 0.38 s |
| `purr` | [Whiskers' purr edit.ogg](https://commons.wikimedia.org/wiki/File:Whiskers%27_purr_edit.ogg) (Wikimedia Commons) | Adam Cuerden, edited by X! | Public domain | 5.75 → 7.55 s: one whole breath |

For Freesound, the files used are the high-quality previews (`…-hq.mp3`) of the pages above, under the same licence as the sound.

Set aside after listening to the analysis: [Meow of a pleading cat.oga](https://commons.wikimedia.org/wiki/File:Meow_of_a_pleading_cat.oga) (public domain, but recorded at 8 kHz, too muffled) and [Cat purr.wav](https://freesound.org/people/Trautwein/sounds/260881/) (CC0, a continuous purr without breaths: it does not cut well into single breaths).

## Making the sounds again

Download the original files into a separate folder, under the names given in `SOURCES` in `tools/sounds.py`, then:

```sh
python3 -I tools/sounds.py from FOLDER
python3 -I tools/sounds.py check
```

The sounds are embedded in the program at build time (`crates/pacha-puppet/src/lib.rs`): it must be rebuilt for them to be heard.
