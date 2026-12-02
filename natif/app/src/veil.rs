//! Le voile : pendant que la fenêtre du chat change de taille et de place (prise, pose, début
//! et fin d'une partie, nouvelle taille), elle ne montre rien.
//!
//! Le compositeur ne change pas d'un coup l'image et la géométrie d'une fenêtre : pendant une
//! image ou deux, il montre la dernière image du chat à la nouvelle place, ou étirée à la
//! nouvelle taille (Jonas, 01/12/2026 : « je le vois en doublon une fraction de seconde sur
//! un autre écran »). Une image vide, elle, ne se voit nulle part. D'où l'ordre :
//! 1. l'image où la taille est demandée est déjà vide (la taille part à sa fin) ;
//! 2. la fenêtre change de taille sur place, puis elle est posée à sa nouvelle place (dans cet
//!    ordre : agrandie sur place, elle reste sous le pointeur qui tient le chat) ;
//! 3. la fenêtre est vue à sa taille et à sa place, puis une image vide de plus y est montrée ;
//! 4. le chat revient.
//!
//! La taille part dans l'image même : attendre une image de plus avant de l'envoyer faisait
//! perdre au chat, une fois sur deux dans le Shell de test, le bouton relâché qui le lâche.
//!
//! Si le système ne donne jamais la géométrie demandée, le voile se lève au bout de `LIMIT`.

/// Images vides montrées à la nouvelle place avant que le chat revienne : le temps que le
/// compositeur ait pris la nouvelle géométrie.
pub const SETTLE: u32 = 1;
/// Durée au-delà de laquelle le voile se lève, quoi qu'il arrive (secondes).
pub const LIMIT: f64 = 0.6;

#[derive(Debug, Clone, PartialEq)]
pub struct Veil {
    /// La taille demandée, en points.
    pub size: (f32, f32),
    /// Images vides montrées depuis que la fenêtre est vue en place.
    settled: u32,
    /// Quand le voile est tombé (horloge des mouvements).
    since: f64,
}

/// Ce que dit le voile, à une image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum After {
    /// Le chat reste caché.
    Hidden,
    /// La fenêtre est en place : le chat revient, dès cette image.
    Lifted,
    /// Le système n'a pas donné la géométrie demandée à temps : le chat revient quand même.
    Gave,
}

impl Veil {
    /// Le voile tombe ; la taille est envoyée à la fin de cette image.
    pub fn new(size: (f32, f32), at: f64) -> Veil {
        // L'image où il tombe compte comme vue « hors de place » : elle reste vide.
        Veil { size, settled: 0, since: at }
    }

    /// Une autre taille est demandée sous le voile : vrai s'il faut l'envoyer.
    pub fn retarget(&mut self, size: (f32, f32)) -> bool {
        if size == self.size {
            return false;
        }
        self.size = size;
        self.settled = 0;
        true
    }

    /// À une image, `in_place` disant si la fenêtre est vue à la taille et à la place demandées.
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
        // La taille part à la fin de l'image où le voile tombe : celle-ci ne montre pas le chat,
        // même si l'ancienne géométrie est encore « en place ».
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
