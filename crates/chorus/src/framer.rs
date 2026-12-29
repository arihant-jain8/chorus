pub struct Framer {
    buf: Vec<f32>,
    frame_len: usize, // numbers per frame, e.g. 960 * 2 = 1920
}

impl Framer {
    pub fn new(frame_len: usize) -> Self {
        // start with an empty buf
        Framer {
            buf: Vec::new(),
            frame_len,
        }
    }

    pub fn push(&mut self, samples: &[f32]) {
        // add the samples to the end of buf
        self.buf.extend_from_slice(samples);
    }

    pub fn pop_frame(&mut self) -> Option<Vec<f32>> {
        // 1. fewer than frame_len numbers in buf? return None
        if self.buf.len() < self.frame_len {
            None
        } else {
            // 2. otherwise take the first frame_len numbers out and return them
            Some(self.buf.drain(..self.frame_len).collect())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_leftovers_for_the_next_frame() {
        let mut f = Framer::new(4);

        f.push(&[1.0, 2.0, 3.0]);
        assert_eq!(f.pop_frame(), None); // not enough yet

        f.push(&[4.0, 5.0]);
        assert_eq!(f.pop_frame(), Some(vec![1.0, 2.0, 3.0, 4.0]));
        assert_eq!(f.pop_frame(), None); // only the 5.0 is left
    }
}
