# Betar

A prototype of a 3D strategy game about the Bar Kokhba revolt (132-136 CE), in Rust and Bevy.
You lead the rebels; the Romans march on whatever they can see, and come back to wherever they bled.
History crushed the revolt, so the war is measured against it at the end (`betar_rules::reckoning`): Betar, Jerusalem, Rome's dead, the villages, Rabbi Akiva and legitimacy, each better than history, as it went, or worse. The marks are set so that the history film comes out as history went on every one.
Some answers to the month's hard choice come back months later (burning Tekoa's houses, taking in the families from the burned villages, hiring strangers, letting the Nasi be called the star).

    cargo run -p betar-app
    cargo run -p betar-app -- --scenario beth-horon
    cargo run -p betar-app -- --history

It also runs in the browser, at https://barafael.github.io/betar/ (WebGL2; built by `.github/workflows/pages.yml` on every push to main). To build it yourself: `cd betar-app && trunk serve --release`.

On Linux it opens through X11 (XWayland), where presenting frames does not stall as it can under Wayland; `BETAR_WAYLAND=1` keeps the native Wayland window.

The second is a three-month puzzle: destroy a supply train in the pass of Beth Horon. It can also be chosen from the opening dialog.

The third is a film: the war as it went, from Hadrian's departure to the siege of Betar, played month by month by the game's own rules (`betar_rules::history`). Each month brings the hard choice the sources record (the flawed blades, Akiva's star, the letters to Ein Gedi and Tekoa, the families in the caves), with what Cassius Dio, the Talmud, Eusebius and the Nahal Hever letters say of it. Space pauses, the right arrow goes on, Esc leaves for a war of one's own; H in the opening dialog starts it too. `cargo test -p betar-rules history` checks that every beat still plays and the war still ends with Betar besieged, as history went on every measure; when the rules change, `plan_history` (ignored, release) has the lookahead player plan the first months again.

| | |
|---|---|
| `betar-rules` | the rules, without Bevy: every change is an `Effect` with pre-rolled dice, applied by `apply_effect`; `rome` is the Roman commander |
| `betar-app` | the game: low-poly world, units, camera, interface in Bevy UI |

Everything visible is generated in code; the only assets are the font (Old Standard, OFL) and the old map around the world (public domain, see `assets/map/SOURCE.txt`).

The balance test plays 300 games with each of three simple bots, and prints how their wars measure against history:

    cargo test -p betar-rules balance -- --nocapture

Two slower tests, run in release mode: `skill` measures a lookahead player that tries every order and plays each out (win rate, winning month, order mix, how often its orders turn a column), and `solve_beth_horon` searches every line of the scenario to check that it can be won cleanly, but not without a feint or a march:

    cargo test --release -p betar-rules -- --ignored --nocapture

For a look without playing: `betar --shot out.png [--months 3] [--select Betar] [--scenario beth-horon] [--trap] [--dilemma]`. `--trap` lies in wait on a road a column is foretold to walk; `--dilemma` leaves the month's dilemma open over the map.
