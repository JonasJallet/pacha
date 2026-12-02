pub const SETTLE: u32 = 1;
pub const LIMIT: f64 = 0.6;

#[derive(Debug, Clone, PartialEq)]
pub struct Veil {
    pub size: (f32, f32),
    settled: u32,
    since: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum After {
    Hidden,
    Lifted,
    Gave,
}

impl Veil {
    pub fn new(size: (f32, f32), at: f64) -> Veil {
        Veil { size, settled: 0, since: at }
    }

    pub fn retarget(&mut self, size: (f32, f32)) -> bool {
        if size == self.size {
            return false;
        }
        self.size = size;
        self.settled = 0;
        true
    }

    pub fn after(&mut self, in_place: bool, at: f64) -> After {
        if in_place && at > self.since {
            if self.settled >= SETTLE {
                return After::Lifted;
            }
            self.settled += 1;
        } else {
            self.settled = 0;
        }
        if at - self.since >= LIMIT {
            return After::Gave;
        }
        After::Hidden
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BIG: (f32, f32) = (2304.0, 768.0);
    const SMALL: (f32, f32) = (167.0, 173.0);

    #[test]
    fn le_chat_revient_une_image_apres_que_la_fenetre_est_en_place() {
        let mut veil = Veil::new(BIG, 0.0);
        assert_eq!(veil.after(false, 0.016), After::Hidden, "pas encore en place");
        assert_eq!(veil.after(true, 0.033), After::Hidden, "en place : encore une image vide");
        assert_eq!(veil.after(true, 0.050), After::Lifted);
    }

    #[test]
    fn l_image_ou_tombe_le_voile_est_deja_vide() {
        let mut veil = Veil::new(BIG, 0.0);
        assert_eq!(veil.after(true, 0.0), After::Hidden);
    }

    #[test]
    fn une_fenetre_qui_bouge_encore_recommence_l_attente() {
        let mut veil = Veil::new(BIG, 0.0);
        veil.after(false, 0.0);
        assert_eq!(veil.after(true, 0.016), After::Hidden);
        assert_eq!(veil.after(false, 0.033), After::Hidden, "elle a rebougé");
        assert_eq!(veil.after(true, 0.050), After::Hidden);
        assert_eq!(veil.after(true, 0.066), After::Lifted);
    }

    #[test]
    fn une_autre_taille_sous_le_voile_recommence_l_attente() {
        let mut veil = Veil::new(BIG, 0.0);
        veil.after(false, 0.0);
        veil.after(true, 0.016);
        assert!(veil.retarget(SMALL), "une autre taille : à envoyer");
        assert_eq!(veil.after(true, 0.033), After::Hidden, "en place : de nouveau une image vide");
        assert_eq!(veil.after(true, 0.050), After::Lifted);
        assert_eq!(veil.size, SMALL);
    }

    #[test]
    fn la_meme_taille_redemandee_ne_change_rien() {
        let mut veil = Veil::new(BIG, 0.0);
        veil.after(false, 0.0);
        assert!(!veil.retarget(BIG));
    }

    #[test]
    fn le_voile_se_leve_au_bout_du_delai_si_le_systeme_ne_suit_pas() {
        let mut veil = Veil::new(BIG, 0.0);
        assert_eq!(veil.after(false, LIMIT - 0.01), After::Hidden);
        assert_eq!(veil.after(false, LIMIT), After::Gave);
    }
}
