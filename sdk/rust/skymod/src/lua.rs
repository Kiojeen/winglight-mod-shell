use std::fmt;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

use crate::{Error, Result};

/// What went wrong in a script, taken apart.
///
/// Also made from the [`Error`] that [`Context::run_lua`](crate::Context::run_lua) hands out:
/// `LuaError::from(error)`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LuaError {
    /// Without the place, such as `attempt to call a nil value`.
    pub message: String,
    /// The line of the script, if it happened there.
    pub line: Option<u32>,
    /// What the script printed before.
    pub printed: String,
    /// Which function called which.
    pub trace: String,
    /// From a [`Question`]: there was no answer in time, and the script may still run.
    pub late: bool,
}

impl LuaError {
    fn new(message: &str) -> Self {
        Self { message: message.to_owned(), ..Self::default() }
    }

    fn parse(text: &str) -> Self {
        let (text, trace) = text.rsplit_once("\nstack traceback:\n").unwrap_or((text, ""));
        // Lua puts the place in front of the message, which can have several lines.
        let starts = || text.rmatch_indices('\n').map(|(at, _)| at + 1).chain([0]);
        let (start, line, message) = starts()
            .find_map(|start| placed(&text[start..]).map(|(line, message)| (start, Some(line), message)))
            .unwrap_or_else(|| {
                let start = starts().next().unwrap_or(0);
                (start, None, &text[start..])
            });
        let printed = &text[..start];
        Self {
            message: message.to_owned(),
            line,
            printed: printed.strip_suffix('\n').unwrap_or(printed).to_owned(),
            trace: trace.to_owned(),
            late: false,
        }
    }
}

/// Splits `script:12: message`.
fn placed(text: &str) -> Option<(u32, &str)> {
    let (line, message) = text.strip_prefix("script:")?.split_once(": ")?;
    Some((line.parse().ok()?, message))
}

impl fmt::Display for LuaError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(line) = self.line {
            write!(formatter, "line {line}: ")?;
        }
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for LuaError {}

impl From<Error> for LuaError {
    fn from(error: Error) -> Self {
        Self::parse(&error.to_string())
    }
}

impl From<LuaError> for Error {
    fn from(error: LuaError) -> Self {
        Self::new(error.to_string())
    }
}

/// A script that was sent to the game, and the answer once there is one. Made by
/// [`Context::ask_lua`](crate::Context::ask_lua). Look at it in every draw.
#[derive(Debug)]
pub struct Question {
    /// Until it is answered.
    answers: Option<Receiver<Result<String>>>,
    asked: Instant,
    timeout: Duration,
}

impl Question {
    pub(crate) fn new(timeout: Duration) -> (Self, Sender<Result<String>>) {
        let (sender, answers) = mpsc::channel();
        (Self { answers: Some(answers), asked: Instant::now(), timeout }, sender)
    }

    /// Once: the answer, or an error that is `late` if there was none in time.
    pub fn poll(&mut self) -> Option<std::result::Result<String, LuaError>> {
        let answer = match self.answers.as_ref()?.try_recv() {
            Ok(answer) => answer.map_err(LuaError::from),
            Err(TryRecvError::Empty) if self.asked.elapsed() < self.timeout => return None,
            Err(TryRecvError::Empty) => Err(LuaError { late: true, ..LuaError::new("the game did not answer in time") }),
            Err(TryRecvError::Disconnected) => Err(LuaError::new("the game does not run Lua any more")),
        };
        self.answers = None;
        Some(answer)
    }

    /// Whether the answer is still to come.
    pub fn waiting(&self) -> bool {
        self.answers.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problem(message: &str, line: Option<u32>, printed: &str, trace: &str) -> LuaError {
        LuaError { message: message.to_owned(), line, printed: printed.to_owned(), trace: trace.to_owned(), late: false }
    }

    #[test]
    fn errors_are_taken_apart() {
        let cases = [
            ("script:1: unexpected symbol near '?'", problem("unexpected symbol near '?'", Some(1), "", "")),
            (
                "one\ntwo\nscript:12: first\nsecond\nstack traceback:\n\tscript:12: in main chunk",
                problem("first\nsecond", Some(12), "one\ntwo", "\tscript:12: in main chunk"),
            ),
            ("one\nstopped, because\nstack traceback:\n\tx", problem("stopped, because", None, "one", "\tx")),
            ("script:x: no", problem("script:x: no", None, "", "")),
            ("", problem("", None, "", "")),
        ];
        for (text, expected) in cases {
            assert_eq!(LuaError::from(Error::new(text)), expected, "{text}");
        }
    }

    #[test]
    fn errors_can_be_read() {
        assert_eq!(problem("no", Some(3), "a", "b").to_string(), "line 3: no");
        assert_eq!(problem("no", None, "", "").to_string(), "no");
    }

    #[test]
    fn an_answer_comes_once() {
        let (mut question, answers) = Question::new(Duration::from_secs(3600));
        assert_eq!(question.poll(), None);
        assert!(question.waiting());
        answers.send(Ok("Dawn".to_owned())).unwrap();
        assert_eq!(question.poll(), Some(Ok("Dawn".to_owned())));
        assert!(!question.waiting());
        assert_eq!(question.poll(), None);
    }

    #[test]
    fn waiting_ends() {
        let (mut late, answers) = Question::new(Duration::ZERO);
        let error = late.poll().unwrap().unwrap_err();
        assert_eq!((error.message.as_str(), error.late), ("the game did not answer in time", true));
        assert!(answers.send(Ok(String::new())).is_err());

        let (mut dropped, answers) = Question::new(Duration::from_secs(3600));
        drop(answers);
        assert!(dropped.poll().unwrap().is_err());
    }

    #[test]
    fn an_answer_that_arrived_counts_even_when_nobody_looked_in_time() {
        let (mut question, answers) = Question::new(Duration::ZERO);
        answers.send(Ok("Dawn".to_owned())).unwrap();
        assert_eq!(question.poll(), Some(Ok("Dawn".to_owned())));
    }
}
