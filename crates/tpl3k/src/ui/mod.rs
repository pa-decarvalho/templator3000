//! The questions of a layer generated for the first time, in one screen (ratatui).

mod draw;
mod state;

use std::io;

use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind,
};
use ratatui::crossterm::execute;
use tpl3k_core::model::TemplateSpec;

use state::{Form, Outcome};

/// Where the screen is: the manifest's layers, the one asked, the template.
pub struct Context<'a> {
    pub layers: Vec<&'a str>,
    pub current: usize,
    /// Its name and version, shown in the header.
    pub template: String,
    /// Why the answers of the screen before were refused (the template's `[[checks]]`).
    pub refused: Option<String>,
}

/// The answers of the questions not in `given`, or `None` when the user cancels. `typed`: the
/// answers of the screen before, when they were refused.
pub fn ask(
    spec: &TemplateSpec,
    given: &toml::Table,
    typed: &toml::Table,
    at: &Context,
) -> io::Result<Option<toml::Table>> {
    let mut form = Form::new(spec, given, typed);
    if form.visible().is_empty() {
        return Ok(Some(toml::Table::new()));
    }
    let mut terminal = ratatui::try_init()?;
    // Without the mouse, the keys still work.
    let _ = execute!(io::stdout(), EnableMouseCapture);
    let outcome = (|| loop {
        terminal.draw(|f| draw::draw(f, at, &mut form))?;
        let outcome = match event::read()? {
            // Windows also sends the key's release.
            Event::Key(key) if key.kind == KeyEventKind::Press => form.key(key),
            Event::Mouse(mouse) => form.mouse(mouse),
            _ => Outcome::Open,
        };
        if outcome != Outcome::Open {
            return Ok::<_, io::Error>(outcome);
        }
    })();
    let _ = execute!(io::stdout(), DisableMouseCapture);
    ratatui::restore();
    Ok((outcome? == Outcome::Generate).then(|| form.answers()))
}
