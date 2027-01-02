# LINUX-9009

A drum machine for Linux and Windows: a VST3 + CLAP plug-in and a stand-alone app, in the style of the classic mid-80s analogue
drum machines. It has 11 voices: bass drum, snare, three toms, rim shot, hand clap, two hi-hats, crash and ride.
The step sequencer has variations A–H, accent, weak beats, flam, sub steps, a last step for each instrument,
shuffle and four scales. There are also per-instrument sub outputs, MIDI in and MIDI learn, MIDI/WAV export,
and 128 patterns and 128 kits per bank. It comes with **CLASSICS**, a bank of well-known dance-music grooves.

The analogue voices are simulated part by part (capacitors, oscillators, transistor VCAs, resonators). The
hi-hats and cymbals play built-in recordings of a real machine (on the original they are digital recordings too), so
the downloaded app and plug-in have every sound (see "The hi-hat and cymbal samples" below). There is no code, graphics or presets
from any manufacturer.

LINUX-9009 was called LINUX-909 until version 1.4. It is independent software, not affiliated with, authorised or
endorsed by Roland Corporation.

![LINUX-9009](docs/screenshot.png)

<details><summary>Edit window</summary>

![LINUX-9009 edit window](docs/screenshot-edit.png)

</details>

## What's new

### 2.8.0

- **Stand-alone app for Windows.** LINUX-9009 now runs without a DAW on Windows too, as it did on Linux. It plays through
  the default sound device, follows it when you change it, and listens to your MIDI devices. The installer puts it in the
  Start menu; in the `.zip` it is `LINUX-9009.exe`.
- **MEMORY SELECT is easier to leave.** It has a proper close button, a click outside closes it, and it goes back to the
  panel by itself once a pattern or kit is loaded (READ, Enter or double-click).

### 2.7.0

- **The snare is rebuilt.** Its drum part now follows the real machine's waveform (98 % match over the first 60 ms at
  five TUNE settings). The second oscillator was out of tune with the first, each oscillator's envelope lacked its
  second stage, and the transistors that shape the sound were wired backwards. The snappy noise and the accent are
  fitted again too.
- **The toms** had the same transistors backwards; they ring truer now.

  Average difference from the real machine, over the same hits (weighted rms, dB):

  | Voice | 2.6.0 | 2.7.0 |
  |---|---|---|
  | Snare | 3.2 | 2.2 |
  | Low / mid / high tom | 3.1 / 2.9 / 2.9 | 2.8 / 2.6 / 2.5 |

### 2.6.0

- **Every sound is much closer to a real TR-909.** Each circuit was checked again against Roland's service manual and
  fitted to the waveforms of 96 kHz recordings, attack included. Average difference from the real machine, over the
  same hits (weighted rms, dB):

  | Voice | 2.5.0 | 2.6.0 |
  |---|---|---|
  | Bass drum | 3.9 | 2.4 |
  | Snare | 5.9 | 3.2 |
  | Low / mid / high tom | 5.1 / 5.5 / 5.7 | 3.1 / 2.9 / 2.9 |
  | Rim shot | 4.1 | 1.4 |
  | Hand clap | 10.5 | 3.7 |
  | Closed / open hat | 6.8 / 4.1 | 1.2 / 0.1 |
  | Crash / ride | 2.8 / 4.8 | 0.1 / 0.2 |

- **Bass drum:** the click is the resonant filter of the schematic (about 5 kHz) instead of a burst of noise. As on the
  machine, the sound starts when the 2 ms trigger pulse ends.
- **Snare:** the two noise paths were swapped; the second oscillator now fades in as its VCA opens.
- **Toms:** both DECAY capacitors, the harder first cycles, and the noise through the third oscillator's VCA.
- **Rim shot:** the resonators are driven by the trigger's real pulse.
- **Hand clap:** its coupling capacitor (C58) takes out the rumble between the claps; the reverb has its own filter.
- **VCAs:** the transistors' high reverse gain, which shapes how every drum bends when it is loud.
- **Hi-hats, crash and ride** play new recordings of a real machine, with eleven TUNE positions for the cymbals. The
  ride rings to its end instead of stopping after half a second. They replace the 1995 Rob Roy set.
- **Stereo** in new kits follows the hardware's mixing resistors.
- **Good to know:** existing projects will sound different. The PLUG-IN voice model keeps its drums but plays the new
  hats and cymbals.

### 2.5.0

- **Position Lock to DAW can be switched off.** It is a new choice in the OPTION menu, on by default. Switch it off and
  START, STOP and TEMPO on the panel run the pattern, whatever the DAW does. The choice is saved in the project.
- The sounds are the same as in 2.4.0.

### 2.4.0

- **Now for Windows too.** The VST3 and CLAP plug-ins are available for 64-bit Windows, with the same sounds, panel,
  banks and outputs as on Linux. See [Install on Windows](#install-on-windows). The stand-alone app is still only for
  Linux.
- On Linux nothing changes in the sound or the controls.

### 2.3.0

- **A sleeker, smoother panel.**
  - Knobs glide to their new position instead of jumping. A thin teal arc around each knob shows its value; the PAN
    arcs grow from the centre.
  - The knobs have a softer shadow and a smoother, top-lit cap, and they brighten a little under the pointer.
  - Buttons, step keys, START / STOP, the displays and the section labels have rounded corners and soft shadows.
    Each one lights up gently under the pointer.
  - The step LEDs fade in and out like small lamps instead of switching hard.
- **Cleaner type.** The labels and the name use a real bold typeface, Liberation Sans Bold, instead of text drawn
  several times over. LINUX and 9009 now sit together on one line.
- The typeface is bundled under the SIL Open Font License 1.1. Its licence text ships with every package and is in
  `assets/fonts/`.

### 2.2.2

- **Accent tuned on the rim shot and toms.** Every voice's accent now matches the real unit within 0.35 dB:
  - rim shot: +4.3 dB (was +1.9). Its clipping is in the transistor VCA, so how far the VCA can swing follows the
    base current, and the accent raises it;
  - toms: +6.8 dB (was +5.9, real +7.1). Their envelope capacitors were refitted together with the accent.
- The rim shot's tone and envelope stayed about the same. The toms' envelopes are a little less close than in 2.2.1
  (low tom 2.97 dB, mid 3.36 dB, high 3.91 dB average difference), in exchange for the right accent.

### 2.2.1

- **New checks for the CIRCUIT model.** Each voice's accent is now tested against the real unit: snare +6.2 dB
  (real +6.1), toms +5.9 dB (real +7.1), clap +4.9 dB (real +5.0), rim shot +1.9 dB (real +4.3). Every circuit voice
  is also tested at both ends of every knob, with and without accent, at 44.1 and 96 kHz: no voice blows up, goes
  past full scale or keeps ringing.
- `--screenshot` no longer waits for the screen to refresh, so the picture is saved even when the screen is locked
  or the window is covered.

### 2.2.0

- **The CIRCUIT model is now simulated from the original circuit diagram.** The bass drum, snare, toms, rim shot
  and clap follow the voicing board's schematic part by part, with its resistor and capacitor values:
  - each envelope capacitor charges through a diode and discharges through the resistors and pots around it, and
    through the base of the transistor it drives;
  - each VCA is the original's transistor VCA, solved with the Ebers-Moll transistor equations, so a hit fades
    out softly near 0.6 V and the uneven bend of the transistor gives the natural 2nd harmonic;
  - each oscillator's triangle goes through two silicon diodes, solved with the diode equation, which makes the
    "sine" of the schematic;
  - the rim shot's three bridged-T resonators and the clap's band-pass filter take their frequency and Q from
    their parts;
  - the toms now have all three oscillators of the schematic. The third one, 1.83 × higher, is only heard in the
    first 30 ms;
  - the bass drum's envelope stays flat for about 60 ms (a gate pulse) before it decays. With that, its DECAY
    circuit comes out at the schematic's 47k and 1M.
- Values the scan doesn't show clearly, or that this machine's parts move off their nominal value, are fitted to
  recordings of a real unit. `tools/score_circuit.py` measures how close each voice is, and
  `tools/calibrate_circuit.py` does the fitting.
- **Closer to the real unit than 2.1.0** (average difference from the recordings):

  | Voice | Envelope (dB) | Spectrum (dB) |
  | --- | --- | --- |
  | Bass drum | 2.45 → 2.30 | 2.23 → 1.42 |
  | Snare | 2.62 → 1.68 | 7.76 → 4.29 |
  | Low tom | 3.41 → 2.90 | 4.80 → 4.78 |
  | Rim shot | 3.30 → 1.85 | 19.4 → 3.03 |
  | Hand clap | 3.52 → 2.91 | 8.10 → 5.27 |

  The mid and high toms are about the same as before: a little better in tone, a little worse in envelope.
- **Accent** matches the real unit within 0.3 dB on the bass drum, snare and clap, and within about 1 dB on the
  toms. On the rim shot it is +2 dB, where the real unit gives +4 dB.

### 2.1.0

- **The hi-hat and cymbal samples are built in again.** The closed and open hats, crash and ride play the free
  1995 sample set by Rob Roy Recordings, which its author lets anyone copy and share free of charge. The complete
  set is included unchanged with its text file, as he asks. Your own recordings in
  `~/.local/share/linux9009/hat-samples/` still take their place, sound by sound.

### 2.0.1

- **Your own hi-hat and cymbal recordings are found more easily.** File names in any case (`hhcd0.wav` or
  `HHCD0.WAV`) are read, and so are files in subfolders, so a sample set unpacked as it comes just works. Checked
  with the 1995 set unpacked into a subfolder, together with the extra files a Mac adds to archives.

### 2.0.0

- **New name: LINUX-9009** (it was LINUX-909), with a new look: a blue-grey panel with teal and navy, and the
  title reads "LINUX 9009 · DRUM MACHINE".
  - Installing 2.0 replaces LINUX-909: the packages remove the old one.
  - Your banks (`~/LINUX-909 Banks`) and saved state are still found.
  - DAW projects made with LINUX-909 still open, because the plug-in keeps its old internal ID.
- **No recordings are included any more.** The hi-hat and cymbal samples (a 1995 sample set) are gone from the
  program, the packages and the source. They were recordings of another manufacturer's sounds, and their terms
  don't allow commercial use, which the GPL does. The hi-hats and cymbals are now synthesised.
- **You can add your own hat and cymbal recordings.** If you have recordings you may use, put them in
  `~/.local/share/linux9009/hat-samples/` and they are played instead (see "Your own hi-hat and cymbal recordings"
  below).
- The measuring tools (`tools/measure_hardware.py`, `tools/fit_circuit.py`) still read recordings you supply
  yourself. They write only numbers (pitch, envelope and part values), never audio.

### 1.4.0

- **New CIRCUIT voice model, now the default.** The bass drum, snare, toms, rim shot and hand clap are now built
  from their parts and worked out sample by sample, instead of playing measured curves back:
  - the trigger charges the envelope capacitors;
  - each oscillator is an integrator that ramps up and down between two comparator levels;
  - each VCA is a transistor that opens above a threshold;
  - the rim shot rings three resonators;
  - the clap's envelope is retriggered by a small oscillator.

  The part values were fitted to recordings of a real 909.
- **Accent now works through the circuits.** The accent sets how high the trigger charges the capacitors, so an
  accented hit is louder and also lasts longer. On the bass drum it is +5.9 dB and 0.1 s longer; the real unit
  measures +6.3 dB and about 0.1 s.
- **What got closer to the real unit:**
  - The bass drum's pitch sweep is within about 20 cents of the real one (the measured model was about 40 cents off).
  - The snare's first 15 ms now has the real fast pitch drop: 186 / 225 / 268 Hz against 184 / 225 / 273 Hz on the
    real unit. The measured model gave 134 / 198 / 251 Hz.
  - The toms now have the second oscillator the real ones have. It sits at 0.676 × the pitch, 4 to 7 dB lower, and
    lasts longer. Their pitch follows the real unit within 9 to 14 cents.
  - The level balance between the voices is the same as on the real unit.
  - The envelopes stay within 1 to 2 dB of the real unit on average, about the same as the measured model (which is
    a little closer on the bass drum's decay).
- **SETUP ▸ VOICE MODEL** now switches between three sounds: CIRCUIT, MEASURED (the 1.2 to 1.3.2 sound) and PLUG-IN
  (the 1.0 to 1.1 sound). The hi-hats and cymbals are recordings of the real machine's memory chips in every mode.
- `tools/fit_circuit.py` works out every part value from a recording pack and prints how far each fit is off.
- **Not modelled yet:** the circuit diagram's real resistor and capacitor values. The parts follow the circuit's
  layout, but their values come from fitting the sound, not from the schematic.

### 1.3.2

- **The open hi-hat rings like an open hi-hat again.** In 1.3.1 both hats played the same recording and the open
  one was cut almost as short as the closed one at the default DECAY. Now each hat plays its own recording, as the
  real machine plays two different sounds from its memory chips, and the open hat's DECAY knob follows six
  positions measured on a real 909: at the default setting it rings about four times longer than the closed hat.

### 1.3.1

- **The hi-hats sound natural again.** The recordings they played from had been cut short by the sampler that made
  them. So the closed hat stayed loud and then stopped dead, and blending two recordings made it sound phasey.
  Both hats now play from one recording, the longest, and follow the decay envelopes measured on a real 909: they
  fade out smoothly at every DECAY setting. Their brightness and level against the drums now match that unit.

### 1.3.0

- **Tested in a real DAW.** REAPER loads the VST3 plug-in with all 24 outputs and opens its window. It plays along with
  the timeline, renders, and reopens the saved project with exactly the same sound.
- **Much smaller DAW projects.** The plug-in's saved state went from about 31 MB to 0.4 MB, because patterns are now
  stored as short step rows. Songs and projects saved by earlier versions still open.
- **Shuffle like the real 909** (measured voice model): 7 positions, each one 2 of the machine's 24 clocks per 16th
  later, measured on a real unit at 112 BPM.
- **Flams like the real 909:** the gaps (20–47 ms) were checked against a real unit, and the first, softer hit is
  6 dB down.
- **Closer to the real unit:**
  - the bass drum's ATTACK click is stronger when ATTACK is at half
  - the snare's noise attack is softer and brighter (SNAPPY)
  - the rim shot rings a little longer
  - the snare and rim-shot levels are slightly retuned

### 1.2.0

- **The drums are now measured on real 909s.** The bass drum, snare, toms, rim shot and hand clap were compared
  with recordings of two real TR-909s. Their sound now follows those measurements, knob position by knob position:
  - the bass drum's and toms' pitch curves, including the toms' long, slow downward slide
  - the envelopes for every DECAY setting
  - the snare's second oscillator (×1.5 above the first, not ×1.9)
  - the TONE and SNAPPY behaviour
  - the 1 ms ATTACK click
  - the rim shot's three resonators (224, 479 and 1011 Hz)
  - the clap's four bursts
- **Accent like the real one:** up to about +6 dB (each instrument by its own amount), without changing pitch or
  decay. This replaces 1.1.0's accent-driven pitch sweep, which the measurements didn't confirm. The voice
  amplifiers still saturate slightly on loud accented hits.
- **Level balance of a real 909** between the 11 instruments (the hi-hats are louder than before).
- **SETUP ▸ VOICE MODEL** switches between the measured hardware sound (the default) and the earlier sound, which
  was tuned to Roland's plug-in.
- The measurements come from `tools/measure_hardware.py`. They are pitch and envelope curves only; no audio from the
  recordings is in the program.

### 1.1.0

- **The voices now interact the way the hardware's do.** As on the machine, one noise generator feeds the snare,
  the clap, the bass drum's attack and the toms. So noise played together adds up as it does on the real unit.
- **Accent works on the circuits, not only on the volume.** On the hardware the accent voltage drives the envelope
  circuits. Accented hits now get a deeper pitch sweep on the bass drum, snare and toms, more attack click, more snappy
  noise, and a little saturation in the voice amplifiers. Normal hits sound the same as in 1.0.0.
- **Open source, stated clearly.** Every source file carries the GPL licence notice, and there is a
  [CONTRIBUTING.md](CONTRIBUTING.md) guide. `cargo build --no-default-features` builds a version made only of GPL code,
  with synthesised hi-hats and cymbals.

### 1.0.0

- First release: a VST3 + CLAP plug-in and a stand-alone app.
- 11 voices; variations A–H; accent, flam, sub steps and shuffle.
- Follows the DAW's tempo and bars, with 11 stereo sub outputs, MIDI learn and MIDI/WAV export.
- The panel-style OPTION, HELP, ABOUT, SUB OUTPUT and SETUP windows.
- The CLASSICS bank of 24 well-known 909 grooves.

## Install on Windows

1. Download `LINUX-9009-*-windows-x86_64-setup.exe` from the [latest release](https://github.com/cp1975-byte/linux-9009/releases/latest).
2. Run it. It installs the stand-alone app, the VST3 and CLAP plug-ins, and an uninstaller. The installer isn't
   signed, so Windows may say "Windows protected your PC": click *More info*, then *Run anyway*.
3. Open LINUX-9009 from the Start menu, or rescan plug-ins in your DAW.

To install by hand, use the `.zip` instead. `LINUX-9009.exe` is the stand-alone app and runs from any folder. For the plug-in, copy the one
your DAW uses:

- **VST3**: the whole `LINUX-9009.vst3` folder to `C:\Program Files\Common Files\VST3\`
- **CLAP**: the file `LINUX-9009.clap` to `C:\Program Files\Common Files\CLAP\`

Needs 64-bit Windows 10 or 11 and a graphics driver with OpenGL 3.2 or newer. Your banks and exports are kept in
`LINUX-9009 Banks` and `LINUX-9009 Exports` inside your user folder.

## Install on Linux

Download a package from the [latest release](https://github.com/cp1975-byte/linux-9009/releases/latest):

| Distribution | Package | Install with |
| --- | --- | --- |
| Debian, Ubuntu, Mint, Pop!_OS… | `linux9009_*_amd64.deb` | `sudo apt install ./linux9009_*_amd64.deb` |
| Fedora, openSUSE, RHEL… | `linux9009-*.x86_64.rpm` | `sudo dnf install ./linux9009-*.x86_64.rpm` (or `zypper install`) |
| Arch, Manjaro, EndeavourOS… | `linux9009-*-x86_64.pkg.tar.zst` | `sudo pacman -U linux9009-*-x86_64.pkg.tar.zst` |
| Any other | `LINUX-9009-*-linux-x86_64.tar.gz` | unpack, then `./install.sh` (just for you) or `sudo ./install.sh` (everyone) |

The packages install:

- the **VST3** plug-in in `/usr/lib/vst3/LINUX-9009.vst3`
- the **CLAP** plug-in in `/usr/lib/clap/LINUX-9009.clap`
- the **stand-alone app** `linux9009`, with a menu entry

Then rescan plug-ins in your DAW (Bitwig, REAPER, Ardour, Qtractor, Carla, LMMS…).

## In a DAW

- The pattern starts and stops with the DAW and stays locked to its tempo and bars, also after loops and jumps. To run
  it on its own, switch off OPTION > Position Lock to DAW.
- MIDI notes play the instruments and control the machine: 24–31 select variation A–H, 32 starts, 33 stops,
  35/36 BD, 37 RS, 38/40 SD, 39 CP, 41/43 LT, 42/44 CH, 45/47 MT, 46 OH, 48/50 HT, 49 crash, 51 ride.
- MIDI CC moves the knobs (default map, or right-click a knob for MIDI learn).
- **Multi-out**: besides the main mix there are 11 stereo outputs (Sub 1–11). An instrument set to SUB in
  OPTION ▸ Sub Output… leaves the main mix and plays on its own output.
- The banks, the pattern and the kit are saved inside the DAW project.

## CLASSICS bank

In MEMORY SELECT (the LIST button) use the arrows next to BANK to switch to CLASSICS. Each pattern comes with its usual
tempo and swing:

Chicago Jack · Acid Trax · Detroit Techno · Deep House · Garage 2-Step · Speed Garage · Hard Techno · Minimal ·
Trance 138 · Gabber 180 · Hip House · New Jack Swing · Electro · Big Beat Breaks · Jungle 170 · Eurodance ·
French House · Italo Disco · Tribal Techno · Afro House · Dub Techno · UK Hardcore · Snare Roll Build · Tom Fill

It also has kits made for them: Classic, House, Techno Punch, Gabber Kick, Garage Tight, Trance Big, Acid Dry and
Deep & Soft.

## Build from source

You need Rust (stable). The build uses the X11 and OpenGL libraries already installed, so no `-dev` packages are needed.

```sh
./bundle.sh      # plug-ins and app in dist/
./package.sh     # .deb, .rpm, Arch and .tar.gz packages in dist/packages/
./package-windows.sh   # the Windows installer and .zip, built on Linux (needs MinGW-w64, NSIS and
                       # rustup target add x86_64-pc-windows-gnu)
cargo test
```

## Open source

LINUX-9009 is open source: all of its code is free software under the GNU General Public License, version 3 or later
(see [LICENSE](LICENSE)). You may use it for anything, study and change the code, and share it, changed or not, as
long as what you share stays under the same licence with its source. The bundled bold typeface, Liberation Sans Bold,
is under the SIL Open Font License 1.1 ([assets/fonts/LICENSE-LiberationSans.txt](assets/fonts/LICENSE-LiberationSans.txt)). Bug reports, ideas and pull requests are
welcome; see [CONTRIBUTING.md](CONTRIBUTING.md).

### The hi-hat and cymbal samples

The hi-hats and cymbals come from AudioRealism's TR-909 sample pack ([audiorealism.se](https://www.audiorealism.se)),
recorded from a real machine's separate outputs at 96 kHz. Its readme says: "You can use this sample pack in any way
you desire". The recordings used here are in [assets/tr909-samples](assets/tr909-samples), trimmed and stored as
16 bit, with that readme. They are not covered by the GPL. `cargo build --no-default-features` builds without them
(GPL code only); the hats and cymbals are then synthesised.

### Your own hi-hat and cymbal recordings

To use other hi-hat and cymbal recordings you are allowed to use, put them in
`~/.local/share/linux9009/hat-samples/` (on Windows `%LOCALAPPDATA%\linux9009\hat-samples`), six WAV files per sound, for knob positions 0, 20, 40, 60, 80 and 100 %:

- `ch-0.wav` … `ch-5.wav`: closed hat (DECAY)
- `oh-0.wav` … `oh-5.wav`: open hat (DECAY)
- `crash-0.wav` … `crash-5.wav`: crash (TUNE)
- `ride-0.wav` … `ride-5.wav`: ride (TUNE)

The names `hhcd0` … `hhcda`, `hhod…`, `cshd…` and `rided…` work too. Upper or lower case, and files in subfolders,
are fine. Any sound you provide replaces the built-in one; the others stay. They are read when the app or plug-in
starts. Whether you may use a given recording is up to its terms.
