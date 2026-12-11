# Betar: from a click-and-accumulate game to a trap-setting puzzle

A design review with research notes, a concrete redesign, and one hand-built map.
Written against the code in this repo (December 2026, `betar-rules` + `betar-app`).

> **TL;DR** — Betar's rules are sound but shaped like an income race. Show the
> player what Rome will do next month, make noise a resource you spend on feints,
> and make prepared ground the thing that turns an ambush into a trap. Then use
> that to build "The Pass of Beth Horon": a feint at Ein Gedi pulls the escort
> away, and the supply train dies alone in the pass. Sections 4 and 5 are the
> design; section 7 maps it onto the existing files.

---

## 1. Thesis

Betar already has the ingredients of a great ambush game — hidden bands, tunnels,
roads, an occupying army that only reacts to what it can see. But the *loop* is
wrong: the player spends most orders on income and upkeep, ambushes are one
button among eight, and the Romans are a single homing blob. The result is a game
that is careful rather than tense: you slowly accumulate legitimacy, and the most
likely outcome is that you run out of months, not that you are crushed.

The fix is not "more combat". It is to make **the ambush the unit of play**:
every month should be a small trap to set, with a telegraphed enemy, a piece of
ground you prepared last month, and a decision about what to sacrifice to make
the trap close. The economic verbs survive, but as *consequences* of the trap
(loot, recruits, cover) rather than as chores that compete with it.

The second half of this document designs one specific map as a puzzle with
exactly that shape: one clean solution, two costly near-solutions, and several
attractive dead ends. None of the dead ends are marked as such.

---

## 2. What the game is today

### 2.1 The loop

- 18 months, 3 orders/month, 54 orders total (`state.rs: MONTHS`, `ORDERS`).
- Win at 34 legitimacy (`TARGET`), lose if all fighters die, otherwise
  "Unfinished" when the calendar runs out.
- Eight orders (`effect.rs: Order`): Hide, Dig, Recruit, Requisition, Ambush,
  Storm, Proclaim, March.
- Hidden = `exposure <= 1`; attacks from hiding deal 1.5x and take 0.6x return
  damage (`state.rs: Region::hidden`, `GameState::odds`).
- Each Roman column marches toward the region with the highest
  `alarm*2 - distance*3`, and Rome only "sees" exposure, free banners, and
  empty garrisons (`rome.rs`, `state.rs: alarm`).
- Reinforcements land at Caesarea every third month, growing over time
  (`effect.rs: reinforcements`).

### 2.2 What the balance bots say

From `cargo test -p betar-rules balance` (300 seeded games per archetype):

| Bot | Wins | Notes |
| --- | --- | --- |
| Passive (never attacks) | 0 / 300 | Correct — no free win. |
| Reckless (attacks constantly) | 33 / 300 | Punished, but not humiliated. |
| Careful (hide/ambush/income) | 121 / 300 | Wins most often; **179 unfinished, 0 crushed**. |

The interesting number is the last one. The careful player is *never* crushed.
The game's failure mode is not defeat, it is the clock. That means the tension
curve is flat: there is no moment where a good player can lose, and no moment
where a bad decision compounds into a disaster. It also means the win/loss
binary is doing less work than it should — most sessions end in a shrug.

### 2.3 Why it feels like click-action rather than a puzzle

1. **Orders are an economy, not a plan.** Five of eight verbs (Dig, Recruit,
   Requisition, Proclaim, Hide) are housekeeping. Ambush competes with them for
   the same three slots, so the optimal play is usually "do income, ambush when
   convenient".
2. **Exposure is a tax, not a decision.** Ambush gives +2 exposure, you Hide to
   reset it. The dominant sequence is ambush → hide → ambush, which is two
   clicks to repeat one action. There is no reason to ever sit at exposure 3.
3. **The Romans have no shape.** Every column is the same object; there are no
   patrols, escorts, supply trains, commanders, or schedules. A column is a
   number that walks at your loudest region. You cannot *set up* against a
   number; you can only out-damage it.
4. **No telegraph.** `alarm` is a formula, not a promise. The player cannot see
   next month's march, so planning is guessing, and the Roman phase reads as
   weather.
5. **The map has no ground.** Six regions and eight roads (`map.rs`): every
   region is one step from three or four others, and even the far corners are
   only three steps apart. There are no chokepoints, no route choices, and no
   place where the terrain itself is part of the plan.
6. **Dice, not position, decide fights.** `odds()` returns a range; the roll
   picks inside it. Two players who set up identical ambushes get different
   results, and a clever setup is worth less than a good roll. That is the
   opposite of a puzzle.
7. **Feedback is administrative.** The log says "Ambush near Jerusalem: 3 Roman
   and 1 rebel bands lost." The view kicks up dust (`units.rs`), but nothing
   tells you *why* it worked, what the enemy intended, or what almost happened.
8. **The clock rewards patience.** Because legitimacy accrues from held regions
   every month, the safest line is to hold ground and wait. Waiting is the
   correct answer often enough that the game teaches passivity.

None of this is a code-quality problem; the rules are clean, deterministic, and
testable. It is a *shape* problem: the systems are there, but they are arranged
as a race rather than a trap.

---

## 3. What makes games like this fun

Research notes, with the design lesson each one offers Betar. These are the
sources the recommendations below are built on.

### 3.1 Into the Breach — the enemy telegraphs, so the fight is a puzzle

Subset Games built the whole game around visible enemy intent: every attack is
shown before it happens, so each turn is a solvable puzzle rather than a
probability check. The designers describe the appeal as "a kind of puzzle that
needs to be studied and completed", with collateral damage as the twist that
makes the obvious solution wrong. ([Road to the IGF: Into the Breach](https://www.gamedeveloper.com/game-platforms/road-to-the-igf-subset-games-i-into-the-breach-i-))

**Lesson:** if the player can see what Rome will do next month, then movement
and baiting become the puzzle. Betar has the raw material (`alarm`, column
targeting) but hides it behind a formula.

### 3.2 Invisible, Inc. — the clock is the difficulty curve

Invisible, Inc. replaces a binary fail state with a rising security level: the
heist gets harder the longer you stay, and the player chooses when to leave.
That gives the designers exact control over tension, and it makes "one more
room" a real gamble. ([The Problems of Modern Stealth Design, and How Invisible Inc. Solves Them](https://www.gamedeveloper.com/design/lesson-the-problems-of-modern-stealth-design-and-how-invisible-inc-solves-them))

**Lesson:** Betar's 18-month clock is a timer, not a difficulty curve. A rising
Roman pressure track (more patrols, better search, escorts) that responds to
*what the player did* would make each month feel like a wager.

### 3.3 Shadow Tactics / Desperados III — planning and simultaneous execution

These games separate planning from execution: you pause, queue several
characters' actions, then unpause and watch them resolve together. Desperados
III's "Showdown Mode" exists precisely so the player can synchronize a trap.
([Designing the real-time stealth and combat of Desperados III](https://www.gamedeveloper.com/design/designing-the-real-time-stealth-and-combat-of-i-desperados-iii-i-))

**Lesson:** Betar is turn-based, but it can borrow the *feeling*: let the player
queue a whole month's trap (feint here, ambush there, withdraw) and then resolve
it in one dramatic Roman phase. The payoff is watching the plan fire, not
clicking each piece.

### 3.4 XCOM — two layers, and choices that are genuinely ambiguous

XCOM's strategy layer carries the only loss condition and the tactical layer the
only win condition, so the player is constantly choosing between "not losing" and
"winning". The designers quote Keith Burgun: a choice is not a choice unless its
effect is ambiguous. ([XCOM: Clear Choices, Tough Decisions](https://www.gamedeveloper.com/design/xcom-clear-choices-tough-decisions))

**Lesson:** Betar's economy and its war should pull in opposite directions, and
the player should not be able to compute the right answer. Right now grain,
arms and legitimacy are all "more is better", so there is no ambiguity.

### 3.5 Sid Meier — a game is a series of interesting decisions

Meier's test: if the player always picks the first of three options, or picks at
random, it is not an interesting decision. Interesting decisions are
situational, have visible trade-offs, and express a strategy. ([GDC 2012: Sid Meier on how to see games as sets of interesting decisions](https://www.gamedeveloper.com/design/gdc-2012-sid-meier-on-how-to-see-games-as-sets-of-interesting-decisions))

**Lesson:** "Ambush or Requisition?" is only interesting if the ambush changes
what next month looks like. Tie every order to a positional consequence.

### 3.6 Bad North — small numbers, commitment, and emergent chaos

Bad North gives you four units and a tiny island. Its tension comes from
commitment: pikemen are invincible once set, useless while repositioning. The
designers lean on "a mass of tiny calculations" that occasionally beat the broad
rules, which is what makes it replayable. ([Why every strategy fan should try Bad North](https://www.pcgamesn.com/bad-north/strategy))

**Lesson:** Betar should have few pieces and make their *state* matter — set vs
moving, hidden vs exposed, tunnel depth. The fun is in the commitment, not the
unit count.

### 3.7 Fire Emblem / Advance Wars — maps with a "directed purpose"

Nintendo's map designers talk about a good map having a crisis point the player
must fight through, and about testing maps on graph paper before art. ([Fire Emblem Awakening developer interview](https://tanasmanor.net/sites/fe13/developer-interview/page3.html))

**Lesson:** design the map around one dramatic moment ("the column must cross
the pass") rather than around six symmetric regions. The map should be an
argument, not a board.

### 3.8 FTL — the hunger clock and emergent situations

FTL's tension comes from a limited number of jumps, brutal mistakes, and
situations that are novel even after hundreds of hours. ([Road to the IGF: FTL](https://www.gamedeveloper.com/design/road-to-the-igf-subset-games-i-ftl-i-))

**Lesson:** a hard, legible clock plus systemic interactions beats a long
campaign. A 10–15 minute trap scenario can be more memorable than 18 months of
income.

### 3.9 The Level Design Book — give the player a foothold and let them ambush

On encounter design: let the player survey the arena before the fight, predict
where enemies will come from, and form an escape plan. "The door problem of
combat design" is that players will fight unimaginatively from the entrance
unless the space invites them in. ([Encounter — The Level Design Book](https://book.leveldesignbook.com/process/combat/encounter))

**Lesson:** Betar's ambush should begin with *reconnaissance and preparation* —
a month of digging, a visible patrol schedule, a marked kill zone — not with a
button that says "Ambush".

### 3.10 Puzzle design — one solution vs many, and honest misdirection

Single-solution puzzles are tight but brittle; multi-solution puzzles are
forgiving but harder to teach. Unintended solutions are inevitable in systemic
games, and the mature stance is to decide per puzzle whether an alternate path
is a bug or a gift. ([Puzzle Game Design: Engineering the Aha Moment](https://gamedesign.gg/articles/puzzle-game-design/))

**Lesson:** the map below is deliberately a *single-solution* puzzle for its
first scenario, but its solutions are graded (clean / costly / fatal) rather than
pass/fail, so near-misses still teach.

### 3.11 History — the hiding complexes were the weapon

The Bar Kokhba revolt was fought with hiding complexes, refuge caves, tunnels,
and hit-and-run attacks on Roman columns and supply lines; the archaeological
record is full of underground systems built specifically to appear and vanish.
([Judean Hiding Complexes — BAS Library](https://library.biblicalarchaeology.org/book/the-new-encyclopedia-of-archaeological-excavations-in-the-holy-land/judean-hiding-complexes/))

**Lesson:** the fantasy is not "rebel army beats legion". It is "the ground
itself is the ambush". Tunnels should be the star mechanic, not a stat.

### 3.12 Juice — medium, not maximum

A 3,018-player study of juiciness found that *none* and *extreme* both reduced
play time, enjoyment, and performance, while medium and high were best.
([The effects of juiciness in an action RPG](https://doi.org/10.1016/j.entcom.2020.100359))

**Lesson:** Betar does not need particle spam. It needs a few high-signal
moments: the column entering the kill zone, the trap closing, the escape.

---

## 4. The redesign in one page

Three pillars, in priority order.

### Pillar 1 — Telegraph: Rome announces its intent

At the start of each rebel phase, show every column's next move as an arrow on
the map ("X Fretensis → Herodium"), plus a one-line reason in the log ("they are
following the smoke at Ein Gedi"). This turns the Roman phase from weather into
a puzzle input. It also makes the AI's existing logic legible without changing
it: `rome::target` already computes the destination; the UI just never shows it.

Design rule: **the player should be able to lose on purpose.** If you can see the
sweep coming and choose to be elsewhere, hiding is a plan rather than a tax.

### Pillar 2 — Feint: noise is a resource you spend

Add a **noise** track per region (visible, 0–3). Loud acts (Proclaim, Storm,
Requisition, a big Recruit) raise noise; quiet acts (Hide, Dig, March at night)
lower it. Rome investigates the loudest thing it can see. Crucially, **noise
decays slower than exposure**, so a feint set this month still pulls the column
next month.

This creates the two-beat trap the game is missing:
1. **This month:** make noise where you are *not* (feint), prepare ground where
   you *are* (dig, hide, stock arms).
2. **Next month:** the column walks to the noise; your hidden bands ambush the
   thing that was left behind (the escort, the supply train, the emptied depot).

The current `alarm` formula already does most of this — noise just makes it a
deliberate lever instead of a side effect of exposure.

### Pillar 3 — Ground: prepared ambush sites

An ambush is only as good as the ground. Replace the flat `Ambush` button with
**ambush sites**: a region with `tunnels >= 2` or a scenario-marked narrow pass
becomes a site. Ambushing from a site:
- keeps the 1.5x hidden multiplier even at exposure 2 (the tunnels hide the
  muzzle flash), and
- lets the bands **withdraw** after the hit (no counter-sweep this phase), at the
  cost of 1 tunnel level or 1 support.

Ambushing from unprepared ground still works, but you take the counter-sweep and
lose the bonus. That single change converts "ambush then hide" into "prepare,
feint, strike, vanish", which is the fantasy.

### What to cut or merge

- **Requisition** becomes a *consequence* of ambush (loot the supply train: +grain
  +arms), not a separate order. Keep a small "forage" fallback for emergencies.
- **Recruit** stays, but its exposure cost is paid in *noise*, not exposure — so
  recruiting is a feint you can use on purpose.
- **Proclaim** stays as the loudest possible feint (it is already +2 exposure and
  +3 legitimacy; make it +3 noise too). Now it has a second, tactical use.
- **Storm** stays as the "loud, costly, last resort" option. It should be the
  thing that *works badly* in the puzzle.
- **March** becomes the setup verb: night marches are quiet, day marches are
  noisy, and marching into a prepared site is how you staff a trap.

The economy does not disappear; it becomes the *cost* of the trap. Grain pays
for the months you spend preparing; arms are what you captured; legitimacy is
what the traps buy.

---

## 5. The map as a puzzle: "The Pass of Beth Horon"

### 5.1 Design brief

One scenario, one sitting (10–15 minutes), perfect information, fixed dice.
The player commands the bands around Betar in the spring of the revolt. A Roman
supply column must cross from Jerusalem to Caesarea. The player must destroy it
before it leaves the hills.

The puzzle is **not** "can you win the fight". It is "can you make the fight
happen where and when you want it". The intended solution is a two-month feint:
pull the escort east, then hit the stripped column in the pass.

Grading:
- **Clean (the one solution):** column destroyed, ≤2 bands lost, Betar still
  hidden. This is the "aha".
- **Costly (two near-solutions):** column destroyed but 4+ bands lost, or the
  banner falls, or the Shephelah is burned. Winning badly still advances the
  story but costs the campaign.
- **Dead ends (several):** ambush the escort (it survives, the column escapes),
  storm the depot (you win a battle and lose the war), wait it out (the column
  reaches Caesarea and the scenario fails), recruit openly (you are found and
  swept before the trap is ready).

### 5.2 The board

Six places, seven roads. The numbers in brackets are the scenario's starting
values; the campaign map can keep its current graph.

```
                        CAESAREA [garrison 8]
                         /            \
                        /              \
   JERUSALEM [garrison 12, depot] ---- HERODIUM [garrison 6]
        |                  \                |
        |                   \               |
      BETAR                 SHEPHELAH       EIN GEDI
   [6 bands, 2 tunnels]  [4 bands, 1 tunnel] [2 bands, dates]
        \                    /
         \                  /
          \________________/        (the pass: Shephelah - Caesarea)
```

Roads:
- Jerusalem — Caesarea (the fast road; watched, exposure floor 4)
- Jerusalem — Herodium (the column's start)
- Jerusalem — Betar (the direct road to the rebel hills)
- Herodium — Ein Gedi (the eastern branch; the feint target)
- Herodium — Shephelah (the long way around)
- Shephelah — Betar (the rebel road; tunnels)
- Shephelah — Caesarea (the pass exit; the kill zone approach)

Note: no region starts with the banner raised (`free = false`). That is both the
story ("the banner is not yet raised") and a rules necessity: `end_month` forces
free regions to exposure ≥2, which makes a hidden ambush from them impossible.
It also removes `Proclaim` from the opening, which is good — the loud early move
has to be something else, namely `Requisition`.

The column's route is **Jerusalem → Herodium → Shephelah → Caesarea**. It is the
only route with a stretch the player can prepare (Shephelah has tunnels). The
direct road (Jerusalem → Caesarea) is faster but permanently watched: exposure
there starts at 4 and cannot be reduced below 2 while the depot stands. That is
the "obvious" route, and it is a trap for the player, not the Romans: ambushing
there is suicide.

### 5.3 The pieces

Rebel side (start):
- Betar: 6 bands, 2 tunnels, support 4, exposure 0.
- Shephelah: 4 bands, 1 tunnel, support 4, exposure 0.
- Ein Gedi: 2 bands, 0 tunnels, support 3, exposure 0.
- Grain 8, arms 5.
- 3 orders/month, 4 months.

Roman side (scripted, but reactive):
- **The supply column:** 4 supply bands — the prize. It is a separate column
  token and it is *not* the strongest thing on the road.
- **The escort:** 6 bands, a second column token that starts stacked with the
  supply column. At the end of each month it detaches toward the loudest region
  with noise ≥ 2 (nearest on ties). This is the key: the prize is weak, the
  thing that protects it is strong, and `ambush_target` always picks the
  strongest token in range. Hit the road without dealing with the escort and
  the dice will make you attack the escort.
- **The depot:** Jerusalem garrison 12. It never moves. It is the biggest red
  number on the board and the worst target.
- **Reinforcements:** none. The puzzle is closed; the only clock is the column.

The column's route, month by month (telegraphed at the start of each rebel
phase):

| Month | Supply column | Escort | What the player sees |
| --- | --- | --- | --- |
| 1 | Jerusalem → Herodium | with column | "The grain train forms up at the fortress." |
| 2 | Herodium → **Shephelah** (the pass) | **detaches toward the loudest region (noise ≥ 2)** — Ein Gedi in the intended line | The fork in the road: an arrow to the pass, a second arrow to the oasis. |
| 3 | At Shephelah, then Shephelah → Caesarea at month end | at Ein Gedi, or with the column | "If it reaches the coast, it is gone." |
| 4 | At Caesarea — scenario over | — | The epilogue, win or lose. |

The player has four months and twelve orders, but only the first three matter.
That is enough to prepare the ground and spring one trap, with one order of
slack. It is not enough to do everything.

### 5.4 The intended solution (the "aha")

**Month 1 — prepare, don't strike.**
- Betar: **Dig** (tunnels 3 → prepared site for the reserve).
- Shephelah: **Dig** (tunnels 2 → the ambush site).
- Ein Gedi: **Requisition** — the feint. Seizing the date harvest is loud
  (+3 noise, +1 exposure), it pays grain, and it is the one order a new player
  will read as pure economy. It is actually the bait.

**Month 2 — the escort takes the bait.**
The telegraph shows the column marching to the pass, and a second arrow: the
escort turning east toward the smoke at Ein Gedi (noise 2 after decay, threshold
≥2). The player should use **two** orders this month:
- Ein Gedi: **Hide** (exposure 0 before the escort arrives; the 2 bands vanish,
  and the noise stays high through the Roman phase).
- Betar: **March 4 bands to Shephelah** (Betar 2, Shephelah 8; a night march,
  no noise, no exposure).
- *Leave the third order unspent.* Any loud order here (Recruit, Requisition)
  competes with the bait and can pull the escort back. The puzzle punishes the
  instinct to fill all three slots.

**Month 3 — the trap closes.**
The column is alone in the pass. The player:
- Shephelah: **Ambush** with 8 bands, hidden, from the prepared site. The only
  column in range is the 4-band supply train (the escort is at Ein Gedi, two
  roads away, so `ambush_target` cannot see it).
  Attack = 8 × 1.5 = 12; kills 3.6–6.6 → **4–6, capped at 4** — the train is
  always destroyed. Return bite = 4 × 0.6 = 2.4; losses 0.36–0.96 → **0–1 band**.
  The site lets the bands withdraw instead of eating the counter-sweep.
- Betar: **Recruit** — the captured arms pay for it (loot resolves with the
  ambush), Betar is far from the action, and its noise is harmless now.
- Ein Gedi: **Hide** again, or nothing. The escort is sitting on the oasis; do
  not poke it.

**Result:** supply train destroyed, 0–1 bands lost, Betar hidden, +2 legitimacy
for the wiped column, plus grain and arms. That is the clean line.

The non-obvious part is month 1: the Requisition at Ein Gedi looks like an
economic play (and it is a good one), and the player has no reason to connect it
to the escort's movement two months later. The second non-obvious part is month
2: the player must *not* ambush the column at Herodium in month 1 or 2, even
though it is sitting there and the odds look fine. Doing so hits the escort and
lets the prize walk.

### 5.5 The near-solutions (win badly)

**A. Ambush the column at Herodium in month 2.**
The column is sitting on the road with its escort, and it looks like the obvious
moment. From Shephelah, 8 hidden bands ambush: the target is the **6-band
escort**, not the 4-band prize (strongest first). Attack = 8 × 1.5 = 12; kills
3.6–6.6 → 3–6 of the escort; return bite = 6 × 0.6 = 3.6 → 1–2 bands lost. If
you are lucky you wipe the escort, get +2 legitimacy, and feel like you won.
Result: the pass is now exposed, the feint is spent, and the best you can do is
a second, bloody ambush at 0.9x power; 1–3 bands lost either way, and a poor
follow-up lets the 4 supply bands walk to Caesarea. *The player has learned the
wrong lesson: "ambush the biggest number."*

**B. Storm the depot at Jerusalem.**
12 garrison, walls, 8 bands → attack 7.2, kills 2–4; return bite = 12 × 1.25 =
15, losses 2–6. You cannot take the depot in one month, and the attempt costs
half your army, +3 exposure, and the column gets a free month. It *looks* like
the decisive move (it is the biggest red number on the board), which is exactly
why it is a good dead end.

**C. Skip the feint and ambush from unprepared ground.**
Dig the pass, mass 8 bands, but spend the early orders on digging and marching
instead of making noise at Ein Gedi, so the escort never leaves the train. The
ambush targets the escort again; if you wait until the two tokens are stacked,
the target is the same 6-band escort. The alternative — ambush the train while
the escort is present but out of range — cannot happen: columns can share a
region, and the ambush picks the strongest one, which is always the escort.
Result: you win a skirmish, lose 1–3 bands, and the train reaches the coast.
*This is the line the current game teaches, because it is the current dominant
strategy.*

### 5.6 The dead ends (don't work)

1. **Wait for the column at Caesarea.** It arrives month 4 and the scenario
   ends. No amount of legitimacy saves you. (Teaches: the clock is the column,
   not the calendar.)
2. **Ambush the escort at Ein Gedi.** It is the strongest token, it is sitting
   on your 2 bands, and `ambush_target` picks it. 2 bands against 6 escort:
   attack 3, kills 1–2, return bite 3.6, losses 1–2 — the bands die and the
   train is untouched. The scenario checks *supply destroyed*, not
   *Romans killed*.
3. **Recruit openly at Betar.** +1 exposure and +2 noise; the escort
   investigates Betar instead of Ein Gedi, and you are swept in month 3 before
   the trap is ready. (Teaches: noise is a liability unless it is somewhere
   else.)
4. **Hide everywhere and do nothing.** Exposure decays to 0, the column passes,
   and the scenario ends with a full army and no victory. (The current game's
   "careful" bot, in miniature.)
5. **Take Caesarea first, to close the door.** 8 bands against an 8-band
   garrison behind walls: attack 7.2, kills 2–4; return bite 10, losses 2–4.
   You cannot break the port in one month, and while you try, the column walks
   into it. The "obvious strategic goal" is a distraction from the operational
   one.
6. **Requisition at Betar.** The loudest thing on the board, adjacent to the
   column's route. The escort comes to Betar, the train goes to the coast, and
   you have traded the scenario for four grain.

### 5.7 Why the answer isn't obvious

- The winning first move is an *economic* order (Requisition) in the region that
  looks least relevant (Ein Gedi). It reads as a decoy only in retrospect.
- The winning second move is **not attacking** a vulnerable-looking column, and
  is to leave orders unspent.
- The map's most attractive target (Jerusalem's 12-band depot) is the worst.
- The map's most attractive tactic (ambush the strongest column) targets the
  escort, not the prize.
- The scenario's win check is on the *supply train*, not on Roman losses, so the
  scoreboard does not reveal the goal until you read the brief.

That is the shape requested: one line that works, two that work badly, several
that fail, and no signposts.

---

## 6. Making the trap legible: feedback and UX

The rules change is half the work; the other half is making the plan feel good.

1. **Intent arrows.** At the start of the rebel phase, draw each column's next
   march as a dashed arrow, with the reason in a tooltip ("following noise at
   Ein Gedi"). Reuse `rome::target` — it already returns the destination.
2. **A planning overlay.** When an ambush order is selected, shade the regions
   the target column can reach next month and show the odds band on the map.
   This is the "foothold" from the level-design notes: let the player survey
   before committing.
3. **Resolve the month as one sequence.** Queue the orders, then play the Roman
   phase as a short scripted sequence: arrows move, the column enters the pass,
   the ambush fires, the dust rises, the survivors scatter. Even 2–3 seconds of
   choreography beats instant state changes.
4. **Name the beats.** Log lines should explain causality, not just outcomes:
   "The escort turns east, toward the smoke at Ein Gedi." "The column is alone in
   the pass." "The trap closes." "The survivors scatter into the caves."
5. **One big number.** The ambush preview should show a single "balance" number
   (expected Roman losses minus expected rebel losses) in addition to the range,
   so a good setup reads as clearly better than a bad one.
6. **Juice budget: medium.** Screen shake on the trap, a low drum sting, dust and
   a few fleeing figures. No confetti. The juiciness study above is explicit that
   extreme feedback hurts.
7. **A replay of the trap.** A small "what just happened" strip at the end of the
   month: the orders you gave, in order, with the result. This is the "showdown"
   moment from Desperados, in miniature, and it is where the story lives.
8. **Failure should be interesting.** When a column escapes, show the
   consequence (the supply train reaches Caesarea, the garrison grows) rather
   than a "you lose" dialogue. The player should want to try again immediately.

---

## 7. Implementation map

Everything below fits the existing architecture: `betar-rules` stays
rendering-free, all state changes still go through `apply_effect`.

### 7.1 Rules crate

| Change | File | Notes |
| --- | --- | --- |
| Scenario data (map, start state, script, win check) | new `betar-rules/src/scenario.rs` | `Scenario { regions, roads, columns, goal, months }`. `Map` becomes data, not `const ROADS`. |
| Noise track | `state.rs` (`Region::noise`), `effect.rs` (loud/quiet orders), `end_month` decay | Start simple: +3 requisition, +3 proclaim, +2 ambush, +2 recruit, −1/month, −3 hide. |
| Telegraph | `rome.rs` add `intent(s, column) -> RegionId`; expose in `state.rs` | Pure function; no new state. |
| Escort / supply split | `state.rs` `Column::kind`, `effect.rs` targeting | Or simpler: two columns with a `linked: Option<ColumnId>`. |
| Prepared ambush sites | `effect.rs` `Order::Ambush` branch | `reg.tunnels >= 2` → keep 1.5x at exposure 2, allow withdraw. |
| Withdraw | `effect.rs` | After ambush, no counter-sweep this phase; consume a tunnel/support. |
| Scenario win check | `effect.rs: check_end` | `Outcome::Established` for the scenario goal, or a separate `ScenarioOutcome`. |
| Deterministic mode | `dice.rs` | A fixed `Dice` implementation (same roll every game) behind a flag. `rome::next_effect` already takes `&mut Dice`, so nothing else changes. |
| Loot from supply | `effect.rs` | Ambush on a supply column → +grain +arms. |

### 7.2 App crate

| Change | File | Notes |
| --- | --- | --- |
| Intent arrows | `units.rs` / `terrain.rs` | Draw dashed arrows from `intent()`. |
| Planning overlay | `ui.rs` | Show reachable regions + odds when an order is selected. |
| Month replay strip | `ui.rs` / `session.rs` | Reuse the effect log; render the queued orders. |
| Scenario select | `session.rs` / `dev.rs` | A `--scenario` flag, and a menu entry. |
| Trap choreography | `session.rs` | Small timed sequence on the Roman phase; skip on input. |

### 7.3 Tests

- Add a `scenario` test module that replays the intended line and asserts the
  clean outcome, and the near-solutions and asserts the costly outcomes.
- Add a **solver** test that enumerates all order sequences for the puzzle
  (6 regions × 8 orders × 4 months is large, so restrict to legal moves and
  prune by state hash) and asserts: exactly one sequence achieves the clean
  result, and the dead ends do not. This is the only honest way to claim "one
  solution"; if the solver finds more, the map is not finished.
- Keep the existing balance bots; re-run them after the economy changes and
  retune `TARGET`, `MONTHS`, and income so careful is no longer 0-crushed.

---

## 8. Rollout: three slices

**Slice 1 — legibility (1–2 days).**
Telegraph arrows, intent log lines, ambush preview with a single balance number.
No rules changes. This alone will make the current game feel like a puzzle,
because the player can finally plan against the AI instead of guessing.

**Slice 2 — the trap verbs (3–5 days).**
Noise track, prepared ambush sites, withdraw, loot. Retune exposure/noise decay.
Add the scenario data structure and load the Beth Horon map behind a flag.

**Slice 3 — the puzzle (3–5 days).**
Deterministic rolls, win check, replay strip, solver test. Ship the scenario as
the game's opening act; keep the 18-month campaign as the "full war" mode.

---

## 9. Summary of recommendations

1. **Make Rome telegraph.** Show next month's march. The AI already knows.
2. **Make noise a resource.** Feints are the setup; ambushes are the payoff.
3. **Make ground matter.** Prepared sites keep the hidden bonus and let you
   withdraw; unprepared ambushes are a trap for the player.
4. **Make the column the puzzle.** Escort + supply train, separable by noise.
5. **Cut the chores.** Loot replaces Requisition; recruiting is a feint.
6. **Design one map around a crisis point,** not six symmetric regions.
7. **Grade the outcomes.** Clean / costly / fatal teaches better than pass/fail.
8. **Spend the juice on three moments:** the march, the trap, the escape.
9. **Prove the puzzle with a solver,** then let the balance bots guard the
   campaign.

The one-line version: *Betar should not ask "which button do I press this
month?" It should ask "what do I want to be true next month, and what will I
make loud enough that Rome believes it?"*
