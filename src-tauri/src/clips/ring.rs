//! Ringpuffer für eine Tonspur: 48 kHz, Stereo, 16 Bit.
//!
//! Jede Stelle im Puffer hat eine feste "Sample-Nummer" auf der gemeinsamen Zeitachse
//! (Sample 0 = Start der Aufnahme, gemessen mit dem Windows-Hochleistungszähler QPC).
//! Die Aufnahme schreibt jedes Audiopaket an die Stelle, die zu seinem QPC-Zeitstempel
//! passt. Dadurch bleiben alle Spuren synchron, auch wenn eine Spur zwischendurch
//! nichts liefert (z. B. Stille bei Loopback): Lücken bleiben einfach Stille.

pub const RATE: u64 = 48_000;
pub const CHANNELS: usize = 2;

pub struct Ring {
    data: Vec<i16>,
    /// Kapazität in Frames (1 Frame = 1 Sample pro Kanal)
    cap: u64,
    /// Erste Frame-Nummer, die noch nie geschrieben wurde (alles darüber ist Zukunft)
    newest: u64,
}

impl Ring {
    pub fn new(seconds: u64) -> Self {
        let cap = seconds * RATE;
        Self { data: vec![0; cap as usize * CHANNELS], cap, newest: 0 }
    }

    /// Frames ab `start` schreiben (interleaved Stereo).
    pub fn write(&mut self, start: u64, samples: &[i16]) {
        let frames = (samples.len() / CHANNELS) as u64;
        if frames == 0 {
            return;
        }
        // Zu alt, liegt schon außerhalb des Puffers
        if start + frames + self.cap <= self.newest {
            return;
        }
        // Lücke zwischen dem bisher Neuesten und `start` mit Stille füllen,
        // damit dort keine alten Daten aus der letzten Runde stehen bleiben.
        if start > self.newest {
            let gap = (start - self.newest).min(self.cap);
            self.fill_zero(start - gap, gap);
        }
        // Falls das Paket größer als der ganze Puffer ist, nur das Ende behalten
        let (start, samples) = if frames > self.cap {
            let skip = frames - self.cap;
            (start + skip, &samples[(skip as usize) * CHANNELS..])
        } else {
            (start, samples)
        };
        let frames = (samples.len() / CHANNELS) as u64;
        let mut written = 0u64;
        while written < frames {
            let pos = (start + written) % self.cap;
            let n = (self.cap - pos).min(frames - written);
            let dst = pos as usize * CHANNELS;
            let src = written as usize * CHANNELS;
            self.data[dst..dst + n as usize * CHANNELS].copy_from_slice(&samples[src..src + n as usize * CHANNELS]);
            written += n;
        }
        self.newest = self.newest.max(start + frames);
    }

    fn fill_zero(&mut self, start: u64, frames: u64) {
        let mut done = 0u64;
        while done < frames {
            let pos = (start + done) % self.cap;
            let n = (self.cap - pos).min(frames - done);
            let dst = pos as usize * CHANNELS;
            self.data[dst..dst + n as usize * CHANNELS].fill(0);
            done += n;
        }
    }

    /// `frames` Frames ab `start` lesen. Zu alte oder noch nicht aufgenommene Stellen sind Stille.
    pub fn read(&self, start: u64, frames: u64) -> Vec<i16> {
        let mut out = vec![0i16; frames as usize * CHANNELS];
        let oldest = self.newest.saturating_sub(self.cap);
        for i in 0..frames {
            let f = start + i;
            if f < oldest || f >= self.newest {
                continue;
            }
            let src = (f % self.cap) as usize * CHANNELS;
            let dst = i as usize * CHANNELS;
            out[dst..dst + CHANNELS].copy_from_slice(&self.data[src..src + CHANNELS]);
        }
        out
    }
}

/// Wandelt eine Zeit (QPC in 100-ns-Einheiten) in eine Frame-Nummer relativ zum Start um.
pub fn frame_at(qpc_100ns: u64, start_100ns: u64) -> u64 {
    if qpc_100ns <= start_100ns {
        return 0;
    }
    ((qpc_100ns - start_100ns) as u128 * RATE as u128 / 10_000_000) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frames(v: i16, n: usize) -> Vec<i16> {
        vec![v; n * CHANNELS]
    }

    #[test]
    fn write_and_read_back() {
        let mut r = Ring::new(1);
        r.write(100, &frames(5, 10));
        let out = r.read(95, 20);
        assert_eq!(&out[..10], &[0; 10]); // 95..100 noch nie geschrieben
        assert_eq!(&out[10..30], &[5; 20]); // 100..110
        assert_eq!(&out[30..], &[0; 10]); // 110..115 Zukunft
    }

    #[test]
    fn wraps_and_clears_gaps() {
        let mut r = Ring::new(1); // 48000 Frames
        r.write(0, &frames(1, 48_000)); // voll mit 1
        // Paket deutlich später: dazwischen muss Stille stehen, nicht die alten Einsen
        r.write(60_000, &frames(2, 100));
        let out = r.read(59_000, 1000);
        assert!(out.iter().all(|&s| s == 0));
        let out = r.read(60_000, 100);
        assert!(out.iter().all(|&s| s == 2));
        // Alte Daten (vor newest - cap) gelten als weg
        let out = r.read(0, 10);
        assert!(out.iter().all(|&s| s == 0));
    }

    #[test]
    fn frame_conversion() {
        assert_eq!(frame_at(10_000_000, 0), 48_000); // 1 s
        assert_eq!(frame_at(5, 10), 0);
    }
}
