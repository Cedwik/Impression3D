//! Données de la boutique, gardées en fichiers JSON dans le dossier de données.
use crate::prix::Params;
use crate::stl::{self, Geo};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const STATUTS: [&str; 5] = ["Nouvelle", "En impression", "Prête", "Expédiée", "Annulée"];

#[derive(Clone, Serialize, Deserialize)]
pub struct Boutique {
    pub nom: String,
    pub delai: f64,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Couleur {
    pub id: String,
    pub nom: String,
    pub hex: String,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Produit {
    pub id: String,
    pub nom: String,
    pub categorie: String,
    pub description: String,
    pub poids: f64,
    pub minutes: f64,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Reglages {
    pub boutique: Boutique,
    #[serde(default)]
    pub params: Params,
    pub plateau: [f64; 3],
    pub couleurs: Vec<Couleur>,
    pub produits: Vec<Produit>,
}

impl Default for Reglages {
    fn default() -> Self {
        let c = |id: &str, nom: &str, hex: &str| Couleur { id: id.into(), nom: nom.into(), hex: hex.into() };
        let p = |id: &str, nom: &str, cat: &str, desc: &str, poids: f64, minutes: f64| Produit {
            id: id.into(), nom: nom.into(), categorie: cat.into(), description: format!("{desc} Modèle d'exemple."), poids, minutes,
        };
        Reglages {
            boutique: Boutique { nom: "Atelier 3D".into(), delai: 5.0 },
            params: Params::default(),
            plateau: [256.0; 3],
            couleurs: vec![c("noir", "Noir mat", "#1d2321"), c("blanc", "Blanc", "#f4f4f0"), c("gris", "Gris pierre", "#8d9692"), c("orange", "Orange", "#e06a2c")],
            produits: vec![
                p("support-casque", "Support de casque", "Bureau", "Se fixe sous un bureau ou une étagère.", 85.0, 240.0),
                p("pot-crayons", "Pot à crayons hexagonal", "Bureau", "Pot à crayons à six faces.", 120.0, 360.0),
                p("crochet-mural", "Crochet mural", "Maison", "Crochet à visser pour vestes et sacs.", 18.0, 50.0),
                p("boite-vis", "Boîte à vis 6 cases", "Atelier", "Boîte de rangement à six compartiments.", 140.0, 420.0),
            ],
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Devis {
    pub nom: String,
    pub date: i64,
    pub geo: Geo,
    pub imprimable: bool,
    #[serde(default)]
    pub raison: String,
}

/// Un article du panier, tel qu'il est gardé dans le cookie du visiteur.
#[derive(Clone, Serialize, Deserialize)]
pub struct Article {
    /// "c" = modèle du catalogue, "f" = fichier du client
    pub t: String,
    /// identifiant du modèle ou du devis
    pub i: String,
    pub c: String,
    #[serde(default)]
    pub s: bool,
    pub q: u32,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Ligne {
    #[serde(rename = "type")]
    pub genre: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(rename = "devisId", default, skip_serializing_if = "Option::is_none")]
    pub devis_id: Option<String>,
    pub libelle: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub solidite: Option<String>,
    pub couleur: String,
    #[serde(rename = "couleurNom")]
    pub couleur_nom: String,
    pub quantite: u32,
    pub poids: f64,
    pub minutes: f64,
    pub prix: f64,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Client {
    pub nom: String,
    pub email: String,
    pub adresse: String,
    pub remarque: String,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Commande {
    pub numero: u64,
    pub date: String,
    pub statut: String,
    pub client: Client,
    pub lignes: Vec<Ligne>,
    pub colis: f64,
    pub total: f64,
    #[serde(default)]
    pub tva: bool,
}

pub struct Chiffrage {
    pub lignes: Vec<Ligne>,
    pub erreurs: Vec<String>,
    pub colis: f64,
    pub total: f64,
}

pub struct Store {
    pub dossier: PathBuf,
}

impl Store {
    pub fn fichiers(&self) -> PathBuf {
        self.dossier.join("fichiers")
    }
    fn lire<T: DeserializeOwned>(&self, nom: &str) -> Option<T> {
        serde_json::from_slice(&std::fs::read(self.dossier.join(nom)).ok()?).ok()
    }
    fn ecrire<T: Serialize>(&self, nom: &str, valeur: &T) -> std::io::Result<()> {
        let cible = self.dossier.join(nom);
        let tmp = self.dossier.join(format!("{nom}.tmp"));
        std::fs::write(&tmp, serde_json::to_vec_pretty(valeur)?)?;
        std::fs::rename(tmp, cible)
    }
    pub fn reglages(&self) -> Reglages {
        self.lire("reglages.json").unwrap_or_default()
    }
    pub fn enregistrer_reglages(&self, r: &Reglages) -> std::io::Result<()> {
        self.ecrire("reglages.json", r)
    }
    pub fn commandes(&self) -> Vec<Commande> {
        self.lire("commandes.json").unwrap_or_default()
    }
    pub fn enregistrer_commandes(&self, c: &[Commande]) -> std::io::Result<()> {
        self.ecrire("commandes.json", &c)
    }
    pub fn devis(&self) -> BTreeMap<String, Devis> {
        self.lire("devis.json").unwrap_or_default()
    }
    pub fn enregistrer_devis(&self, d: &BTreeMap<String, Devis>) -> std::io::Result<()> {
        self.ecrire("devis.json", d)
    }
    pub fn chemin_stl(&self, id: &str) -> PathBuf {
        self.fichiers().join(format!("{id}.stl"))
    }

    /// Efface les devis de plus de sept jours qui ne sont liés à aucune commande.
    pub fn purger_devis(&self, maintenant_ms: i64) {
        let mut devis = self.devis();
        let gardes: Vec<String> = self.commandes().iter().flat_map(|c| c.lignes.iter().filter_map(|l| l.devis_id.clone())).collect();
        let limite = maintenant_ms - 7 * 24 * 3600 * 1000;
        let perimes: Vec<String> = devis.iter().filter(|(id, d)| d.date < limite && !gardes.contains(id)).map(|(id, _)| id.clone()).collect();
        if perimes.is_empty() {
            return;
        }
        for id in &perimes {
            devis.remove(id);
            let _ = std::fs::remove_file(self.chemin_stl(id));
        }
        let _ = self.enregistrer_devis(&devis);
    }

    /// Calcule le prix de chaque article du panier à partir des réglages actuels.
    pub fn chiffrer(&self, articles: &[Article]) -> Chiffrage {
        let r = self.reglages();
        let devis = self.devis();
        let (mut lignes, mut erreurs) = (Vec::new(), Vec::new());
        for a in articles.iter().take(50) {
            let q = a.q.clamp(1, 500);
            let Some(c) = r.couleurs.iter().find(|c| c.id == a.c).or(r.couleurs.first()) else { continue };
            if a.t == "c" {
                let Some(x) = r.produits.iter().find(|x| x.id == a.i) else {
                    erreurs.push("Un article du panier n'existe plus dans le catalogue.".to_string());
                    continue;
                };
                lignes.push(Ligne {
                    genre: "catalogue".into(), id: Some(x.id.clone()), devis_id: None, libelle: x.nom.clone(), solidite: None,
                    couleur: c.id.clone(), couleur_nom: c.nom.clone(), quantite: q, poids: x.poids, minutes: x.minutes,
                    prix: r.params.prix_ligne(x.poids, x.minutes, q),
                });
            } else {
                let Some(d) = devis.get(&a.i).filter(|d| d.imprimable) else {
                    erreurs.push("Un devis du panier a expiré : déposez le fichier à nouveau.".to_string());
                    continue;
                };
                let (poids, minutes) = stl::estimer(&r.params, &d.geo, a.s);
                lignes.push(Ligne {
                    genre: "fichier".into(), id: None, devis_id: Some(a.i.clone()), libelle: d.nom.clone(),
                    solidite: Some(if a.s { "renforcee" } else { "standard" }.into()),
                    couleur: c.id.clone(), couleur_nom: c.nom.clone(), quantite: q, poids, minutes,
                    prix: r.params.prix_ligne(poids, minutes, q),
                });
            }
        }
        let colis = if lignes.is_empty() { 0.0 } else { r.params.prix_colis() };
        let total = crate::prix::cents(lignes.iter().map(|l| l.prix).sum::<f64>() + colis);
        Chiffrage { lignes, erreurs, colis, total }
    }
}

pub fn creer_dossiers(dossier: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dossier.join("fichiers"))
}
