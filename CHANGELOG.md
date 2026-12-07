# Changelog

Toutes les modifications notables de ce projet sont documentées ici.

Le format suit [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/)
et le projet respecte le [Versionnage sémantique](https://semver.org/lang/fr/) :
`MAJEUR.MINEUR.CORRECTIF`, tags Git `vX.Y.Z` identiques à la version de `Cargo.toml`.

## [Non publié]

## [0.2.0] - 2026-12-07

### Ajouté
- Édition directe sur la feuille : glisser un élément le place librement (disposition « Libre ») sur une grille de 8 px visible pendant le geste ; poignées aux coins pour redimensionner ; position et taille affichées près du pointeur. Dans le message, les positions deviennent des lignes et colonnes de tableau (aucun positionnement absolu, ignoré par les clients) ; les éléments superposés sont signalés.
- Déposer une image sur un objet (logo, photo, bannière, forme, page web) l'y place, redimensionnée et recadrée à son cadre ; sur un autre élément ou à un endroit libre, un logo est créé.
- Clic droit sur un élément : couleur, retour à la couleur du thème, opacité (calculée d'avance : mélange au fond pour les couleurs, PNG semi-transparent pour les images), dupliquer, supprimer ; mêmes réglages dans le panneau (« Apparence »).
- Nouveaux blocs : **Forme** (rectangle, arrondi, rond / ellipse, couleur ou image qui la remplit), **Texte** libre (taille, gras, alignement, lien), **Code QR** (produit sur ce poste), **Page web** (capture de la page ou carte titre / description / aperçu, dans un cadre ; mise à jour automatique : l'image publiée par le site est relue à chaque ouverture du message, et la page est relue à l'ouverture du projet).

### Modifié
- Kit Rusty Suite v0.18.0 (composants d'édition directe).

### Corrigé
- Fenêtre des paramètres : le chemin du projet élargissait la fenêtre au-delà de l'écran ; il passe maintenant à la ligne.

## [0.1.0] - 2026-12-07

### Ajouté
- Première version : éditeur de signatures e-mail par blocs (identité, coordonnées, logo, photo, réseaux sociaux, séparateur, bannière, bouton, mention légale), signatures en onglets, thème commun (couleurs, police sûre avec repli), annuler / rétablir.
- HTML de messagerie compatible avec tous les clients : tableaux, styles en ligne, images 2×, photo ronde pré-découpée, liens sûrs, version texte brut.
- Aperçu par client (Outlook classique, nouveau Outlook, Gmail, Apple Mail, Thunderbird, mobile), en clair ou en sombre, et vérificateur de compatibilité.
- Installation : copie en texte riche, copie guidée pour le nouveau Outlook, Gmail et Apple Mail, fichier pour Thunderbird, export en dossier HTML.
- Projet `.rssig` lisible (TOML et images d'origine), interface en 7 langues, mise à jour vérifiée et signée.
