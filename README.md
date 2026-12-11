# Betar

A prototype of a 3D strategy game about the Bar Kokhba revolt (132-136 CE), in Rust and Bevy.
You lead the rebels; the Romans march on whatever they can see.

    cargo run -p betar-app

| | |
|---|---|
| `betar-rules` | the rules, without Bevy: every change is an `Effect` with pre-rolled dice, applied by `apply_effect`; `rome` is the Roman commander |
| `betar-app` | the game: low-poly world, units, camera, egui interface |

Everything visible is generated in code; the only assets are the font (Old Standard, OFL) and the old map around the world (public domain, see `assets/map/SOURCE.txt`).

The balance test plays 300 games with each of three simple bots:

    cargo test -p betar-rules balance -- --nocapture

For a look without playing: `betar --shot out.png [--months 3] [--select Betar]`.
