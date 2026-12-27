//! A small mod to start from: an orb that opens a window, and an effect of the game.

use std::time::Duration;

use skymod::{Context, Loader, Mod, Question, Result, Ui};

struct MyMod {
    context: Context,
    moonlight: bool,
    question: Option<Question>,
}

impl MyMod {
    fn switch_moonlight(&mut self) {
        let script = if self.moonlight {
            r#"sky.hold("CameraSurrealBlueEffect")"#
        } else {
            r#"sky.stop("CameraSurrealBlueEffect")"#
        };
        self.question = Some(self.context.ask_lua(script, Duration::from_secs(10)));
    }

    /// The game answers when it has time for it, so this looks again in every frame.
    fn read_answer(&mut self) {
        let Some(answer) = self.question.as_mut().and_then(Question::poll) else { return };
        self.question = None;
        if let Err(error) = answer {
            if !error.late {
                self.moonlight = false; // otherwise the game may still do it
            }
            self.context.warning(format!("no moonlight: {error}"));
        }
    }
}

impl Mod for MyMod {
    /// Find and hook what you need here. An error refuses to run, and the user sees it.
    fn load(loader: &Loader) -> Result<Self> {
        Ok(Self { context: loader.context(), moonlight: false, question: None })
    }

    /// Every frame, while the mod is on.
    fn draw(&mut self, ui: &Ui) {
        self.read_answer();
        ui.orb(None);
        ui.window("My mod", || {
            ui.disabled(self.question.is_some(), || {
                if ui.toggle("Moonlight", "A deep blue night over everything.", &mut self.moonlight) {
                    self.switch_moonlight();
                }
            });
            if ui.button("Call") {
                self.context.run_lua(r#"sky.start("AvatarDoShout", { color = { 0.2, 0.6, 1 } })"#, |_| {});
            }
        });
    }

    /// The loader ends the effects of a mod that is turned off, so the switch starts over too.
    fn enabled_changed(&mut self, _enabled: bool) {
        self.moonlight = false;
        self.question = None;
    }
}

skymod::export!(MyMod);
