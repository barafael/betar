# Betar

A prototype of a 3D strategy game about the Bar Kokhba revolt (132-136 CE), in Rust and Bevy.
You lead the rebels; the Romans march on whatever they can see.

    cargo run -p betar-app
    cargo run -p betar-app -- --scenario beth-horon

On Linux it opens through X11 (XWayland), where presenting frames does not stall as it can under Wayland; `BETAR_WAYLAND=1` keeps the native Wayland window.

The second is a three-month puzzle: destroy a supply train in the pass of Beth Horon. It can also be chosen from the opening dialog.

| | |
|---|---|
| `betar-rules` | the rules, without Bevy: every change is an `Effect` with pre-rolled dice, applied by `apply_effect`; `rome` is the Roman commander |
| `betar-app` | the game: low-poly world, units, camera, egui interface |

Everything visible is generated in code; the only assets are the font (Old Standard, OFL) and the old map around the world (public domain, see `assets/map/SOURCE.txt`).

The balance test plays 300 games with each of three simple bots:

    cargo test -p betar-rules balance -- --nocapture

Two slower tests, run in release mode: `skill` measures a lookahead player that tries every order and plays each out (win rate, winning month, order mix, how often its orders turn a column), and `solve_beth_horon` searches every line of the scenario to check that it can be won cleanly, but not without a feint or a march:

    cargo test --release -p betar-rules -- --ignored --nocapture

For a look without playing: `betar --shot out.png [--months 3] [--select Betar] [--scenario beth-horon] [--trap] [--dilemma]`. `--trap` lies in wait on a road a column is foretold to walk; `--dilemma` leaves the month's dilemma open over the map.
