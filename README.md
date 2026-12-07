# Rusty Signature

Créez vos signatures e-mail en **HTML simple, compatible avec tous les clients** (Outlook
classique et nouveau, Gmail, Thunderbird, Apple Mail, webmails, mobiles) : composez-les avec
des blocs, vérifiez-les dans un aperçu par client, puis copiez-les ou exportez-les.

Programme de la suite **Rusty Suite** (interface commune, 7 langues, mise à jour vérifiée et
signée, portable).

## Fonctionnement

| Section | Rôle |
|---|---|
| **Bibliothèque** | Blocs prêts à l'emploi ; ouvrir ou créer un projet |
| **Signature** | L'éditeur : signatures en onglets, plan, feuille, propriétés du bloc choisi, palette d'insertion, thème (couleurs, police), annuler / rétablir |
| **Aperçu** | La signature dans un faux message, par client, en clair ou en sombre (mobile : colonnes empilées), et la liste des vérifications |
| **Installer** | Copier (texte riche), nouveau Outlook, Gmail, Apple Mail (copie guidée), Thunderbird (fichier), export en dossier HTML |

Blocs : identité, coordonnées, texte, logo, photo, réseaux sociaux, séparateur, bannière,
bouton, mention légale, forme, code QR, page web.

Modèles : Classique, Minimal, Entreprise, Carte de visite, Moderne, Promotion (bouton « + »
des onglets ou Bibliothèque). Réglages de la signature : marges, espacement, fond
(transparent, couleur ou image). Raccourcis : F1.

Sur la feuille : glisser un élément pour le placer librement (grille de 8 px), tirer ses
coins pour le redimensionner, clic droit pour sa couleur et sa transparence, déposer une
image sur un objet pour l'y mettre.

**Page web** : les clients e-mail n'acceptent pas les pages vivantes ; le bloc montre une
capture de la page (faite sur ce poste par Edge, Chrome ou Chromium) ou une carte (titre,
description, image d'aperçu). Avec la **mise à jour automatique**, l'image vient du site à
chaque ouverture du message : quand le site la change, les messages déjà envoyés aussi.

## HTML produit

- Mise en page en **tableaux**, **styles en ligne** uniquement ; pas de script, de SVG ni de
  formulaire.
- Images en **2×** pour les écrans haute définition ; photo ronde **pré-découpée** (elle reste
  ronde dans Outlook classique) ; PNG si transparence, JPEG sinon.
- Images **liées** (`https://`, pour Gmail et les webmails) ou **intégrées** (fichier autonome),
  ou dans un **dossier** à côté du HTML.
- Liens limités à `https:`, `mailto:` et `tel:` (numéros normalisés) ; tout texte est échappé.
- Une version **texte brut** accompagne toujours la version HTML.

Le **vérificateur** signale : largeur au-delà de 600 px, taille proche ou au-delà de la limite
de Gmail (10 000 caractères), images lourdes ou sans adresse en ligne, texte alternatif
manquant, liens refusés, numéros non reconnus, police sans repli, texte trop petit, logo peu
visible en mode sombre.

## Projet `.rssig`

Un dossier lisible et versionnable :

```
signatures.rssig/
├── projet.toml           # thème, ordre des signatures
├── signatures/<id>.toml  # blocs d'une signature
└── images/originaux/     # images d'origine, jamais modifiées
```

Les rendus (images 2×, HTML) sont recalculés à chaque export. Par défaut, le projet est dans
le dossier de données du programme (`rusty_signature-data`, à côté de l'exécutable).

## Prochaines versions

Selon les maquettes : mode **Image** (rendre une couleur transparente, bords adoucis,
gomme), mode **Texte** (polices importées et repli), bibliothèque de blocs
personnels et variables, installation directe dans Outlook classique, génération d'équipe
depuis un tableau CSV.

## Compilation

```
cargo build --release
```

Licence : GPL-3.0-or-later.
