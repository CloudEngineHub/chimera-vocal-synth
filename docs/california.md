# California English

Open **Speak**, choose **EN** and type “We could grab coffee on the way home.”
Press **Speak**. Choose **California** in the **Voice** menu, beside Male / Female / Child, and
play it again. It is an accent on the voice you have, a preset included.
Keep the body, pitch and rate the same for a fair comparison. To open straight
on that example, add `?voice=california` to the app URL. The shortcut starts
with the female body and waits for a click to make sound.

This is one conversational Southern California reading. Speakers within
California vary, and much of this sound is shared with other Western US
speakers. Both choices use CHIMERA's physical lungs, folds, mouth and nose.
The samples used for comparison never enter the synthesizer.

## What to listen for

| Try saying | Listen for |
| --- | --- |
| I put the blue bag in the back of the van. | A low, retracted vowel in *bag* and *back*, a higher one before the N in *van*. |
| I left my new blue shoes by the pool. | In *new* the tongue starts well forward with rounded lips. In *pool* the dark L keeps the vowel back. |
| We got coffee at the little place by the water. | A short tongue tap in *little* and *water*. |
| Hey, I thought you were coming over after work. Do you still want to go? | A short link at *thought you*, a reduced *want to* and a bigger rise on *go*. |
| The store's still open. I think it's still open. It's still open? | A fall, a small late rise, then a longer, larger question rise. |
| We've been here half an hour. Can we go? | The lips have to meet for B after V. Watch the side view at a slower rate. |

The browser and [plugin](plugin.md) start without the accent, and the CLI
with `--dialect original`, the same reading. Older plugin
projects load that way too. The shortcut opens one English preview without
changing a saved song's language. IPA, lyrics and other languages keep their
own pronunciation and timing, and on the website English text with Chinese characters in it is read
by the mixed reader, as with CHIMERA's voice (the plugin and CLI read it as English). Two fixes to the physical model apply only while
a California line is spoken (a score with the `fauces` control): the tongue's
side passage for L respects a lip seal, and the engine updates the tract at
least every 2 ms at low sample rates. CHIMERA's voice and Sing render as before.

From the repository root, these commands make two dry 48 kHz mono WAVs.

```sh
cargo build --release -p chimera-cli
mkdir -p out
line="I left my new blue shoes by the pool."
target/release/chimera render text out/original "$line" female --dialect original
target/release/chimera render text out/california "$line" female --dialect california
```

Try `male` or `child` in place of `female`. The browser supports blends too.
The CLI's stock male pitch is 112 Hz. The live instrument can start at a
different pitch and can be retuned while speaking.

## How the score is made

[`california::read`](../crates/chimera/src/phonetics/california.rs) takes
an English dictionary, text and speech options (`body`, `t0`, `rate`, `f0`).
It returns the phrases **and** their plan. Use the returned pronunciations
for highlighting. For example, *did you* can share a release and *want to*
can lose both Ts while each word still has a time span. The web API is
`EnglishG2P.readCalifornia`. The browser and plugin use the same Rust rules.

1. **Before timing**, [words](../crates/chimera/src/phonetics/california/words.rs)
   joins sounds across boundaries, picks light forms and preserves lexical stress.
   [Rhythm](../crates/chimera/src/phonetics/california/rhythm.rs) reserves time
   for closures and releases. The [accent](../crates/chimera/src/phonetics/california/accent.rs)
   pass chooses a prominent syllable. A diphthong still counts as one.
2. **On the planned clock**, the shared planner returns the range of gestures
   owned by each segment. Their ramps overlap. Looking them up by time alone
   can move a neighbour's gesture. The [vowel](../crates/chimera/src/phonetics/california/vowels.rs)
   and [consonant](../crates/chimera/src/phonetics/california/consonants.rs)
   passes coordinate the tongue, lips, velum and glottis. Vowels interpolate
   existing calibrated postures of the selected body.
3. **For the whole phrase**, [prosody](../crates/chimera/src/phonetics/california/prosody.rs)
   fits pitch accents around a boundary tone. A yes/no question rises earlier
   than an invitation to agree. Information questions generally fall. An
   opening like “you know,” runs into the next group. The accent can peak in
   a voiced onset or spill into the following syllable.
4. **At the source**, three optional [score controls](rust-engine.md) vary
   progressive vocal fold contact, irregularity at a creaky ending and the
   spread of a breath jet above the glottis. The model updates the shape of
   a speaking stroke at the start of a cycle to avoid cutting an open pulse
   short. Airflow and pressure still change sample by sample. A score with
   none of the three targets retains the original source. In the studio's
   **Gestural score**, follow the glottis and pitch rows together to see
   how the source changes at the end of a sentence.
5. **At the back of the mouth**, the `fauces` target brings the side walls
   inward during speech. The back of the tongue flattens as it lowers,
   rounder in *see* than in *bag* in “I see the bag” (the face views
   draw the tongue from the articulators alone, so they don't show this
   flattening; the sound has it). The stretch eases when the tip or body rises to make a
   seal. Air pressure behind the seal pushes the walls back out. In “a
   good day” this leaves more room for air from the lungs during the D.
   Look at the cross sections in **Tube** to see the width change.
   The passage to the nose stays closed in that line. The original score
   leaves this control at rest.
6. **Across a nasal**, the soft palate opens with the oral closure and
   starts returning before the mouth opens again. Compare the M in
   “Monday” with the following vowel. Closing the nose throughout would
   also lose the M. In the short adult tract the folds travel less on a
   short cycle, so a pitch rise needn't turn into a loud, pressed accent.

## What guided the sound

- [Havenhill, figure 4](https://doi.org/10.1121/10.0025461) informed how
  the tongue and lips move during the vowel in *coat*. To check the timing
  of tongue movement through lip closures we also compared trajectories
  from the [Wisconsin X-Ray Microbeam Speech Production Database](https://ubeam.engr.wisc.edu/pdf/ubdbman.pdf#page=44).[^xrmb]

- Tongue outlines from nine speakers in the [USC 75-Speaker Annot-16
  dataset](https://sail.usc.edu/span/75speakers_annot/) guided the change
  in curvature between high and low vowels. The model approximates this
  motion by stretching the central arc along its slope and shortening it
  across the slope. It leaves the tip and the base of the root in place.
- [Kennedy and Grama](https://www.jamesgrama.com/_files/ugd/40bacc_6ecc57d07f3b4b8290416a49e044734a.pdf)
  and [Podesva and colleagues](https://web.stanford.edu/class/linguist159/restricted/readings/Podesva_etal_2014.pdf)
  informed the split between nasal and oral TRAP, the low back merger and
  the movement of the short front vowels. [Hall-Lew](https://www.pure.ed.ac.uk/ws/portalfiles/portal/3352616/Hall_Lew_2011_ICPhS.pdf)
  informed the different onsets and offglides in *new*, *blue* and *pool*.
- The timing of the two rising endings follows the distinction in
  [Ritchart and Arvaniti](https://www.isca-archive.org/speechprosody_2014/ritchart14_speechprosody.html).
  Wording and punctuation can only suggest what a speaker intends.
  “I think” can be quite definite in actual conversation.
- [Bird and Garellek](https://pages.ucsd.edu/~mgarellek/files/Bird_Garellek_2019_ICPhS.pdf)
  informed how contact varies across the phrase. [Krug and colleagues](https://www.vocaltractlab.de/publications/krug-2021-jasa.pdf)
  informed local pitch movements around consonants. [Titze](https://pubmed.ncbi.nlm.nih.gov/2926005/)
  informed the small pitch change with driving pressure. The numeric settings
  are fitted to this instrument.
- Listening references included three [Speech Accent Archive](https://accent.gmu.edu/)
  readings (english106, english244, english257) and Los Angeles conversations
  SBC006 and SBC015 from the [Santa Barbara Corpus of Spoken American English](https://www.linguistics.ucsb.edu/research/santa-barbara-corpus-spoken-american-english).
  These informed the pitch range, placement of accents and relative timing of
  short words. No recording or speaker identity is bundled with the model.

For regression tests, run `cargo test -p chimera --test english california`
and `cargo test -p chimera --test phonation`. See the
[experiment log](hill-climb/log.md#california-english) for comparisons.
The [TSP benchmark](speech-comparison.md) scores timing, sound levels and
sibilants. Neither its score nor automatic transcription establishes the
geographic identity or naturalness of a voice.

[^xrmb]: Database acknowledgment from its README. “Supported (in part) by
    research grant number R01 DC 00820 from the National Institue of Deafness
    and Other Communicative Disorders, U.S. National Institutes of Health.”
