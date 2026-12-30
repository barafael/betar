//! What the screen shows, told in the log as well, for anyone who cannot see
//! it, and with the key for every move: each dialog as it comes up, a briefing
//! each month, what can be done in the place selected, and the chronicle as it
//! grows. Each is logged when it changes.

use crate::keys::{Prompt, dilemma_shown, march_counts};
use crate::session::{Screen, Session};
use betar_rules::{
    Goal, MONTHS, ORDERS, Order, Posture, RegionId, TARGET, dilemma, posture_preview, preview,
};
use bevy::prelude::*;
use std::fmt::Write as _;

pub struct ReportPlugin;

impl Plugin for ReportPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, report.after(crate::keys::hotkeys));
    }
}

#[derive(Default)]
struct Told {
    chronicle: usize,
    dialog: String,
    briefing: String,
    place: String,
    status: String,
}

/// Logs `now` under `what` if it differs from what was last logged there.
fn tell(last: &mut String, now: String) {
    if *last != now {
        if !now.is_empty() {
            info!("\n{now}");
        }
        *last = now;
    }
}

fn report(session: Res<Session>, screen: Res<Screen>, prompt: Res<Prompt>, mut told: Local<Told>) {
    let s = session.state();
    // The chronicle, line by line. A new game starts it again.
    if s.log.len() < told.chronicle {
        told.chronicle = 0;
    }
    for (m, line) in &s.log[told.chronicle..] {
        info!("Chronicle, month {m}: {line}");
    }
    told.chronicle = s.log.len();

    tell(&mut told.dialog, dialog(&session, &screen));
    let planning = s.planning() && s.outcome.is_none() && !screen.show_help;
    tell(
        &mut told.briefing,
        if planning {
            briefing(&session, &screen)
        } else {
            String::new()
        },
    );
    tell(
        &mut told.status,
        if planning {
            format!(
                "Status: month {} of {MONTHS}, legitimacy {}{}, grain {}, arms {}, silver {}, \
                 orders left {} of {ORDERS}.",
                s.month,
                s.legitimacy,
                match s.goal {
                    Goal::War => format!(" of {TARGET}"),
                    Goal::Train { .. } => String::new(),
                },
                s.grain,
                s.arms,
                s.silver,
                s.orders
            )
        } else {
            String::new()
        },
    );
    let place = match screen.selected {
        Some(r) if planning && !dilemma_shown(&session, &screen) => place(&session, r, *prompt),
        _ => String::new(),
    };
    tell(&mut told.place, place);
}

/// The dialog over the map, if any, with its keys.
fn dialog(session: &Session, screen: &Screen) -> String {
    let s = session.state();
    if let Some(o) = s.outcome {
        let mut out = format!(
            "Dialog: the game is over: {o:?}. Legitimacy {}, Roman bands lost {}, rebel bands \
             lost {}.",
            s.legitimacy, s.roman_losses, s.rebel_losses
        );
        if let Some(r) = betar_rules::reckoning::reckon(s) {
            let _ = write!(out, "\n  {}: {} {}", r.title, r.text, r.summary());
            for m in &r.measures {
                let _ = write!(
                    out,
                    "\n  {}: {} ({}). History: {}.",
                    m.name,
                    m.yours,
                    m.verdict.told(),
                    m.history
                );
            }
        }
        out.push_str("\n  Enter: rise again.");
        return out;
    }
    if screen.show_help {
        return match s.goal {
            Goal::War => format!(
                "Dialog: Judea, 132 CE. Reach {TARGET} legitimacy within {MONTHS} months. \
                 Do better than history. Enter: begin the war. B: the Beth Horon puzzle instead. H: watch the war as it went, a film. (F1 brings this back.)"
            ),
            Goal::Train { .. } => "Dialog: The Ascent of Beth Horon. Destroy the supply train \
                 before it reaches Jerusalem. Enter: begin."
                .into(),
        };
    }
    if dilemma_shown(session, screen) {
        let p = s.dilemma.expect("a dilemma is shown");
        let mut out = format!(
            "Dialog: a dilemma at {}: {}. {}",
            p.at.name(),
            p.title(),
            p.text()
        );
        for (k, c) in p.choices().iter().enumerate() {
            let can = if p.affordable(s, c) {
                ""
            } else {
                " (cannot be paid)"
            };
            let _ = write!(
                out,
                "\n  {}: {}: {}{can}",
                k + 1,
                c.label,
                dilemma::describe(&c.deltas)
            );
        }
        out.push_str("\n  Esc: look at the map first (Enter brings it back).");
        return out;
    }
    String::new()
}

/// How things stand everywhere, at the start of the month and as it changes.
fn briefing(session: &Session, screen: &Screen) -> String {
    let s = session.state();
    let mut out = format!("Briefing, month {}:", s.month);
    for (i, r) in RegionId::ALL.into_iter().enumerate() {
        let g = s.region(r);
        let mut what = vec![format!(
            "{} fighters, exposure {}{}, tunnels {}, support {}, garrison {}, wrath {}",
            g.fighters,
            g.exposure,
            if g.hidden() { " (hidden)" } else { "" },
            g.tunnels,
            g.support,
            g.garrison,
            g.wrath
        )];
        if g.fighters > 0 {
            what.push(format!("working: {}", g.posture.name()));
        }
        for (on, f) in [
            (g.free, "banner raised"),
            (g.minted, "coins struck"),
            (g.cut, "supply cut"),
            (g.acted, "order given"),
        ] {
            if on {
                what.push(f.into());
            }
        }
        if let Some(t) = g.trap {
            what.push(format!("lying in wait toward {}", t.name()));
        }
        let _ = write!(out, "\n  Tab {}: {}: {}.", i + 1, r.name(), what.join(", "));
    }
    for c in &s.columns {
        let _ = write!(
            out,
            "\n  Roman {:?} of {} at {}.",
            c.kind,
            c.strength,
            c.at.name()
        );
    }
    for i in session.forecast() {
        let strength = s
            .columns
            .iter()
            .find(|c| c.id == i.column)
            .map_or(0, |c| c.strength);
        let _ = match i.to {
            Some(to) => write!(
                out,
                "\n  Rome means to march {strength} from {} to {} ({:?}).",
                i.from.name(),
                to.name(),
                i.why
            ),
            None => write!(
                out,
                "\n  Rome means to stay at {} with {strength} ({:?}).",
                i.from.name(),
                i.why
            ),
        };
    }
    if s.dilemma.is_some() && !dilemma_shown(session, screen) {
        out.push_str("\n  The month's dilemma is still to be answered: Enter brings it up.");
    }
    out.push_str("\n  Tab: select a place. Space: end the month.");
    out
}

/// What can be done in the place selected, with the keys.
fn place(session: &Session, r: RegionId, prompt: Prompt) -> String {
    let s = session.state();
    let g = s.region(r);
    let mut out = format!("Selected: {}.", r.name());
    match prompt {
        Prompt::Trap => {
            out.push_str(" Lie in wait on which road? (Esc: back)");
            for (k, road) in r.neighbors().enumerate() {
                let o = Order::Trap { road };
                let said = preview(s, r, o).unwrap_or_else(|e| format!("not now: {e}"));
                let foretold = match betar_rules::rome::foretold_on(s, session.forecast(), r, road)
                {
                    Some(c) => format!(" A column of {} is foretold to walk it.", c.strength),
                    None => " No column is foretold on it.".into(),
                };
                let _ = write!(out, "\n  {}: {}: {said}.{foretold}", k + 1, road.name());
            }
            return out;
        }
        Prompt::March => {
            out.push_str(" March where? (Esc: back)");
            for (k, to) in r.paths().enumerate() {
                let said = preview(s, r, Order::March { to, count: 1 })
                    .map_or_else(|e| format!("not now: {e}"), |_| "open".into());
                let _ = write!(out, "\n  {}: {}: {said}", k + 1, to.name());
            }
            return out;
        }
        Prompt::MarchHow(to) => {
            let _ = write!(out, " March to {}: how many? (Esc: back)", to.name());
            for (k, (count, what)) in march_counts(g.fighters)
                .into_iter()
                .zip(["half", "all"])
                .enumerate()
            {
                let said = preview(s, r, Order::March { to, count })
                    .unwrap_or_else(|e| format!("not now: {e}"));
                let _ = write!(out, "\n  {}: {what} ({count}): {said}", k + 1);
            }
            return out;
        }
        Prompt::None => {}
    }
    if g.fighters > 0 {
        let _ = write!(
            out,
            "\n  Work, month after month (now {}):",
            g.posture.name()
        );
        for (k, p) in Posture::ALL.into_iter().enumerate() {
            let _ = write!(
                out,
                "\n    Shift+{}: {}: {}",
                k + 1,
                p.name(),
                posture_preview(s, r, p)
            );
        }
    }
    let _ = write!(out, "\n  Orders ({} left this month):", s.orders);
    for (k, o) in Order::SIMPLE.into_iter().enumerate() {
        let said = preview(s, r, o).unwrap_or_else(|e| format!("not now: {e}"));
        let _ = write!(out, "\n    {}: {}: {said}", k + 1, o.name());
    }
    let trap = r
        .neighbors()
        .any(|road| preview(s, r, Order::Trap { road }).is_ok());
    let march = r
        .paths()
        .any(|to| preview(s, r, Order::March { to, count: 1 }).is_ok());
    if trap {
        out.push_str("\n    T: lie in wait on a road.");
    }
    if march {
        out.push_str("\n    M: march.");
    }
    out.push_str("\n  Esc: let go of it. Tab: the next place.");
    out
}
