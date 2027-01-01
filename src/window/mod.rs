use crate::error::CausonError;
use crate::report::WindowBounds;

#[derive(Debug)]
pub struct WindowIter {
    len: usize,
    window: Option<usize>,
    hop: usize,
    start: usize,
    done: bool,
}

impl WindowIter {
    pub fn new(len: usize, window: Option<usize>, hop: Option<usize>) -> Result<Self, CausonError> {
        if window == Some(0) {
            return Err(CausonError::Data(
                "window must be greater than zero".to_string(),
            ));
        }
        if hop == Some(0) {
            return Err(CausonError::Data(
                "hop must be greater than zero".to_string(),
            ));
        }
        if hop.is_some() && window.is_none() {
            return Err(CausonError::Data(
                "hop requires window to be set".to_string(),
            ));
        }
        Ok(Self {
            len,
            window,
            hop: hop.or(window).unwrap_or(1),
            start: 0,
            done: false,
        })
    }
}

impl Iterator for WindowIter {
    type Item = WindowBounds;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        match self.window {
            None => {
                self.done = true;
                if self.len > 0 {
                    Some(WindowBounds {
                        start: 0,
                        end: self.len,
                    })
                } else {
                    None
                }
            }
            Some(window) => {
                let Some(end) = self.start.checked_add(window) else {
                    self.done = true;
                    return None;
                };
                if end > self.len {
                    self.done = true;
                    return None;
                }
                let bounds = WindowBounds {
                    start: self.start,
                    end,
                };
                match self.start.checked_add(self.hop) {
                    Some(next) => self.start = next,
                    None => self.done = true,
                }
                Some(bounds)
            }
        }
    }
}
