# Contributing to LINUX-9009

Thank you for helping. LINUX-9009 is free software under the GNU GPL, version 3 or later. Anything you contribute is
shared under the same licence.

## Reporting a problem

Open an issue at https://github.com/cp1975-byte/linux-9009/issues and include:

- your distribution and DAW (or "stand-alone"), and whether you use the VST3 or the CLAP plug-in
- what you did, what you expected and what happened instead
- for sound problems, a short recording or the pattern (OPTION ▸ Export Bank TSV) helps a lot

## Changing the code

```sh
cargo test                       # the checks
cargo run                        # the stand-alone app
./bundle.sh                      # VST3 + CLAP plug-ins in dist/
cargo build --no-default-features   # GPL code only (synthesised hi-hats and cymbals)
```

Where things are:

| File | What it does |
| --- | --- |
| `src/synth.rs` | the 11 voices (MEASURED and PLUG-IN models, hats and cymbals) |
| `src/circuit.rs` | the CIRCUIT model: the analogue voices simulated part by part from the circuit diagram (`tools/score_circuit.py` scores it against recordings, `tools/calibrate_circuit.py` and `tools/fit_circuit.py` fit the values the diagram does not give) |
| `src/engine.rs` | sequencer, kits, patterns, banks (FACTORY and CLASSICS), DAW sync, mixing |
| `src/ui.rs` | the panel and its windows |
| `src/lib.rs` | the VST3 / CLAP plug-in |
| `src/main.rs`, `audio.rs`, `midi.rs` | the stand-alone app (PulseAudio / ALSA sound, ALSA MIDI) |
| `src/tools.rs` | MIDI / WAV export and bank files |
| `package.sh`, `package-windows.sh`, `packaging/` | .deb, .rpm, Arch and .tar.gz packages; the Windows .zip |

Please keep pull requests small and focused, run `cargo test` first, and add a line about the change to the release
notes in your pull request. New patterns and kits for the CLASSICS bank are welcome. Write them yourself; don't copy
them from commercial products.

Don't add audio recordings, graphics or presets taken from other products, or anything else you don't have the right to share. The only recordings are the hi-hats and cymbals in assets/tr909-samples, from AudioRealism's free TR-909 pack (see its AUDIOREALISM-README.txt).
