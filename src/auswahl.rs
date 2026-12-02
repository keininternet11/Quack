//! Welche Variante bzw. welcher Sound als Nächstes drankommt.

use crate::einstellungen::Modus;

/// Kleiner Zufallsgenerator (xorshift) – reicht völlig, um Sounds auszuwürfeln.
pub struct Zufall(u64);

impl Zufall {
    pub fn neu() -> Zufall {
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        Zufall(t | 1)
    }

    /// Kommazahl von -1.0 bis 1.0
    pub fn plus_minus_eins(&mut self) -> f32 {
        self.bis(20_001) as f32 / 10_000.0 - 1.0
    }

    /// Zahl von 0 bis n-1 (n >= 1)
    pub fn bis(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

/// Merkt sich pro Sound, was zuletzt gespielt wurde.
#[derive(Clone, Default)]
pub struct Auswahl {
    naechste_pos: usize,
    beutel: Vec<usize>,
    zuletzt: Option<usize>,
}

impl Auswahl {
    /// Wählt aus `n` Möglichkeiten die nächste aus. `None`, wenn es keine gibt.
    pub fn naechste(&mut self, n: usize, modus: Modus, z: &mut Zufall) -> Option<usize> {
        if n == 0 {
            return None;
        }
        let v = match modus {
            Modus::Reihe => {
                let v = self.naechste_pos % n;
                self.naechste_pos = (v + 1) % n;
                v
            }
            Modus::Zufall => {
                let mut v = z.bis(n);
                // nie zweimal hintereinander dasselbe
                if n > 1 && Some(v) == self.zuletzt {
                    v = (v + 1 + z.bis(n - 1)) % n;
                }
                v
            }
            Modus::Mischen => {
                self.beutel.retain(|&i| i < n);
                if self.beutel.is_empty() {
                    // neu mischen (Fisher-Yates) – jeder kommt einmal dran
                    let mut b: Vec<usize> = (0..n).collect();
                    for i in (1..n).rev() {
                        let j = z.bis(i + 1);
                        b.swap(i, j);
                    }
                    // nach dem Neumischen nicht direkt wieder den letzten
                    if n > 1 && b.last().copied() == self.zuletzt {
                        b.swap(0, n - 1);
                    }
                    self.beutel = b;
                }
                self.beutel.pop().unwrap_or(0)
            }
        };
        self.zuletzt = Some(v);
        Some(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reihe_geht_der_reihe_nach() {
        let mut a = Auswahl::default();
        let mut z = Zufall::neu();
        let v: Vec<_> = (0..5).map(|_| a.naechste(3, Modus::Reihe, &mut z).unwrap()).collect();
        assert_eq!(v, vec![0, 1, 2, 0, 1]);
    }

    #[test]
    fn mischen_spielt_jeden_einmal() {
        let mut a = Auswahl::default();
        let mut z = Zufall::neu();
        for _ in 0..20 {
            let mut runde: Vec<_> = (0..4).map(|_| a.naechste(4, Modus::Mischen, &mut z).unwrap()).collect();
            runde.sort();
            assert_eq!(runde, vec![0, 1, 2, 3]);
        }
    }

    #[test]
    fn zufall_nie_zweimal_hintereinander() {
        let mut a = Auswahl::default();
        let mut z = Zufall::neu();
        let mut vorher = None;
        for _ in 0..200 {
            let v = a.naechste(3, Modus::Zufall, &mut z);
            assert_ne!(v, vorher);
            vorher = v;
        }
    }
}
