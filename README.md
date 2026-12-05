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

## Ce que fait le site

| Page | Rôle |
| --- | --- |
| `/` | Accueil et catalogue |
| `/produit.html?id=…` | Fiche d'un modèle : couleur, quantité, ajout au panier |
| `/devis.html` | Dépôt d'un STL, estimation du poids et de la durée, prix |
| `/panier.html` | Récapitulatif chiffré par le serveur, enregistrement de la commande |
| `/admin.html` | Commandes (statut, téléchargement des STL) et réglages (prix, couleurs, catalogue) |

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
BOUTIQUE_CODE=mon-code-secret node server/server.js   # http://localhost:8430
node --test                                           # tests du calcul de prix et de la lecture STL
```
