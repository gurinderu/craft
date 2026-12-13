//! Drawing the tree and spelling an event as a plain line.

use ratatui::Frame;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

use crate::model::{Progress, ProgressEvent, Status};

/// `1234` → `1.2k`, `12` → `12`; integer arithmetic only.
fn tokens(n: u64) -> String {
    if n < 1000 {
        n.to_string()
    } else {
        format!("{}.{}k", n / 1000, (n % 1000) / 100)
    }
}

fn spend(n: u64, usd: f64) -> String {
    format!("{} tok ${usd:.4}", tokens(n))
}

/// One event as a line of text, for a pipe or CI log: one line whatever a host said, every control
/// in it spelled ([`craft_store::plain::escaped_line`], realm @nick/craft, node #884).
#[must_use]
pub fn plain_line(event: &ProgressEvent) -> String {
    craft_store::plain::escaped_line(&said(event))
}

fn said(event: &ProgressEvent) -> String {
    match event {
        ProgressEvent::Phase { name } => format!("phase {name}"),
        ProgressEvent::Agent { phase, agent } => format!("queued {phase}/{agent}"),
        ProgressEvent::Started { agent } => format!("start {agent}"),
        ProgressEvent::Finished {
            agent,
            tokens: n,
            cost_usd,
        } => {
            format!("done {agent} {}", spend(*n, *cost_usd))
        }
        ProgressEvent::Failed { agent, reason } => format!("fail {agent}: {reason}"),
    }
}

fn status(status: &Status) -> Span<'static> {
    match status {
        Status::Queued => Span::styled("queued ", Style::new().fg(Color::DarkGray)),
        Status::Running => Span::styled("running", Style::new().fg(Color::Yellow)),
        Status::Done => Span::styled("done   ", Style::new().fg(Color::Green)),
        Status::Failed(_) => Span::styled("failed ", Style::new().fg(Color::Red)),
    }
}

/// The phases → agents tree with a totals line, in one bordered block.
pub fn render(frame: &mut Frame<'_>, progress: &Progress) {
    let mut lines = Vec::new();
    for phase in &progress.phases {
        lines.push(Line::from(Span::styled(
            craft_store::plain::visible(&phase.name),
            Style::new().add_modifier(Modifier::BOLD),
        )));
        for row in &phase.agents {
            let mut spans = vec![
                Span::raw("  "),
                status(&row.status),
                Span::raw(format!(
                    " {:<24} {}",
                    craft_store::plain::visible(&row.id),
                    spend(row.tokens, row.cost_usd)
                )),
            ];
            if let Status::Failed(reason) = &row.status {
                spans.push(Span::styled(
                    format!("  {}", craft_store::plain::escaped_line(reason)),
                    Style::new().fg(Color::Red),
                ));
            }
            lines.push(Line::from(spans));
        }
    }
    let (total_tokens, total_cost) = progress.totals();
    let block = Block::bordered()
        .title(" craft review ")
        .title_bottom(format!(" total {} ", spend(total_tokens, total_cost)));
    frame.render_widget(Paragraph::new(lines).block(block), frame.area());
}

#[cfg(test)]
mod tests {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::*;

    #[test]
    fn tokens_read_short() {
        assert_eq!(tokens(999), "999");
        assert_eq!(tokens(18_093), "18.0k");
        assert_eq!(tokens(1_550), "1.5k");
    }

    #[test]
    fn the_tree_shows_phase_agent_status_spend_and_total() {
        let mut p = Progress::default();
        p.apply(ProgressEvent::Agent {
            phase: "scan".into(),
            agent: "probe".into(),
        });
        p.apply(ProgressEvent::Finished {
            agent: "probe".into(),
            tokens: 2_000,
            cost_usd: 0.01,
        });
        let mut terminal = Terminal::new(TestBackend::new(60, 6)).unwrap();
        terminal.draw(|f| render(f, &p)).unwrap();
        let screen: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(ratatui::buffer::Cell::symbol)
            .collect();
        for want in [
            "craft review",
            "scan",
            "done",
            "probe",
            "2.0k tok $0.0100",
            "total 2.0k tok $0.0100",
        ] {
            assert!(screen.contains(want), "{want} missing from {screen:?}");
        }
    }

    /// A phase, an agent and a failure's reason can carry what a reviewed repository chose: the
    /// screen shows each with every control spelled, a reason's line break folded to a space
    /// (realm @nick/craft, node #884).
    #[test]
    fn the_tree_spells_a_phase_an_agent_and_a_reason() {
        let mut p = Progress::default();
        p.apply(ProgressEvent::Agent {
            phase: "s\u{1b}]0;t\u{7}".into(),
            agent: "a\u{9b}2J".into(),
        });
        p.apply(ProgressEvent::Failed {
            agent: "a\u{9b}2J".into(),
            reason: "x\u{1b}[2J\r\nforged".into(),
        });
        let mut terminal = Terminal::new(TestBackend::new(100, 5)).unwrap();
        terminal.draw(|f| render(f, &p)).unwrap();
        let screen: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(ratatui::buffer::Cell::symbol)
            .collect();
        for want in [
            r"s\u001b]0;t\u0007",
            r"a\u009b2J",
            r"x\u001b[2J\u000d forged",
        ] {
            assert!(screen.contains(want), "{want} missing from {screen:?}");
        }
    }
}
