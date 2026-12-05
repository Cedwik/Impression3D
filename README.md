# Impression 3D — boutique à la commande (version de test)

Site de vente d'impressions 3D en PLA : catalogue, devis immédiat sur fichier STL, panier, liste de commandes et page d'administration.

Cette version sert à tester le parcours. **Elle ne prend aucun paiement et ne pilote aucune imprimante.** Elle est prévue pour le réseau local, pas pour être ouverte sur Internet.

## Installation sur ZimaOS

1. Attendre que la construction GitHub soit terminée (onglet *Actions* du dépôt, coche verte).
2. Dans ZimaOS : App Store → *Installer une application personnalisée* → *Importer* → coller le contenu de [`zimaos-app.yaml`](zimaos-app.yaml).
3. Avant d'installer, remplacer `change-moi` par votre code d'administration (8 caractères ou plus).
4. Ouvrir `http://<adresse-du-zima>:8430`.

Les mises à jour arrivent toutes seules : chaque modification du dépôt reconstruit l'image, et Watchtower la récupère dans les dix minutes.

Si l'image ne se télécharge pas (« unauthorized »), le paquet est encore privé : sur GitHub, profil → *Packages* → `impression3d` → *Package settings* → *Change visibility* → *Public*.

## Technique

Tout est écrit en Rust (axum) : le serveur calcule les prix, lit les STL, génère les pages HTML et garde les données. Le site n'utilise **aucun JavaScript** : chaque action est un formulaire, le panier tient dans un cookie. La feuille de style est embarquée dans le programme, l'image ne contient qu'un seul exécutable.

## Ce que fait le site

| Page | Rôle |
| --- | --- |
| `/` | Accueil et catalogue |
| `/produit/…` | Fiche d'un modèle : couleur, quantité, ajout au panier |
| `/devis` | Dépôt d'un STL, estimation du poids et de la durée, prix |
| `/panier` | Récapitulatif chiffré par le serveur, enregistrement de la commande |
| `/admin` | Commandes (statut, téléchargement des STL) et réglages (prix, couleurs, catalogue) |

## Prix

```
prix d'une ligne = max( minimum × quantité,
                        [(matière + électricité + machine) × (1 + échec) + travail] × quantité × (1 + marge) )
```

L'emballage est compté une fois par commande. Tous les paramètres se règlent dans l'administration ; les valeurs de départ sont des hypothèses à remplacer par vos chiffres.

Pour un fichier client, le poids est **estimé** sans trancheur : une coque d'épaisseur fixe plus un remplissage partiel du volume, puis une durée déduite d'un débit moyen en g/h. C'est une approximation ; le branchement d'un vrai trancheur est l'étape suivante.

## Données

Tout est dans `/DATA/AppData/impression3d/data` : `reglages.json`, `commandes.json`, `devis.json` et le dossier `fichiers/` (STL déposés). Les devis non commandés sont effacés après sept jours.

## Lancer en local

```
cd server
BOUTIQUE_CODE=mon-code-secret cargo run --release   # http://localhost:8430
cargo test                                          # tests du calcul de prix, de la lecture STL et des formulaires
```
