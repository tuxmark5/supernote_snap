use std::{io::Result, time::Duration};

use supernote_ink::{Pen, Sample};

/**************************************************************************************************/

/// The pen, or what stands in for it in test builds.
pub struct Input {
    pen: Pen,
    #[cfg(all(feature = "replay", target_os = "android"))]
    replay: crate::preview::replay::Replay,
}

impl Input {
    pub fn open() -> Result<Self> {
        Ok(Self {
            pen: Pen::open()?,
            #[cfg(all(feature = "replay", target_os = "android"))]
            replay: crate::preview::replay::Replay::new(),
        })
    }

    /// Waits for samples, but not for longer than the timeout.
    pub fn read(&mut self, timeout: Duration, samples: &mut Vec<Sample>) -> Result<()> {
        #[cfg(all(feature = "replay", target_os = "android"))]
        if self.replay.read(samples) {
            return Ok(());
        }

        self.pen.read(timeout, samples)
    }
}

/**************************************************************************************************/
