//! Formule de prix :
//! [(matière + électricité + machine) × (1 + échec) + travail] × (1 + marge), avec un minimum par pièce.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Params {
    pub bobine: f64,
    pub puissance: f64,
    pub kwh: f64,
    pub machine: f64,
    pub vie: f64,
    pub echec: f64,
    pub manut: f64,
    pub taux: f64,
    pub colis: f64,
    pub marge: f64,
    pub mini: f64,
    pub tva: bool,
    pub densite: f64,
    pub debit: f64,
    pub demarrage: f64,
    pub paroi: f64,
}

impl Default for Params {
    fn default() -> Self {
        Params {
            bobine: 20.0, puissance: 120.0, kwh: 0.36, machine: 749.0, vie: 5000.0, echec: 10.0,
            manut: 10.0, taux: 20.0, colis: 0.5, marge: 40.0, mini: 5.0, tva: false,
            densite: 1.24, debit: 20.0, demarrage: 10.0, paroi: 1.2,
        }
    }
}

pub fn cents(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

impl Params {
    fn taxe(&self) -> f64 {
        if self.tva { 1.21 } else { 1.0 }
    }
    /// Coût de revient d'une pièce, hors emballage.
    pub fn cout_piece(&self, poids: f64, minutes: f64) -> f64 {
        let h = minutes / 60.0;
        let matiere = poids * self.bobine / 1000.0;
        let elec = self.puissance / 1000.0 * h * self.kwh;
        let machine = h * self.machine / self.vie.max(1.0);
        (matiere + elec + machine) * (1.0 + self.echec / 100.0) + self.manut / 60.0 * self.taux
    }
    /// Prix de vente d'une ligne (quantité de pièces identiques).
    pub fn prix_ligne(&self, poids: f64, minutes: f64, quantite: u32) -> f64 {
        let q = quantite.max(1) as f64;
        let ht = (self.mini * q).max(self.cout_piece(poids, minutes) * q * (1.0 + self.marge / 100.0));
        cents(ht * self.taxe())
    }
    /// Emballage, compté une fois par commande.
    pub fn prix_colis(&self) -> f64 {
        cents(self.colis * (1.0 + self.marge / 100.0) * self.taxe())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_85g_4h() {
        let p = Params::default();
        assert_eq!(p.prix_ligne(85.0, 240.0, 1), 8.47);
        assert_eq!(p.prix_colis(), 0.7);
    }
    #[test]
    fn minimum_par_piece() {
        let p = Params { manut: 0.0, ..Params::default() };
        assert_eq!(p.prix_ligne(2.0, 5.0, 3), 15.0);
    }
    #[test]
    fn tva_21() {
        let p = Params { tva: true, ..Params::default() };
        assert_eq!(p.prix_ligne(85.0, 240.0, 1), 10.25);
    }
}
