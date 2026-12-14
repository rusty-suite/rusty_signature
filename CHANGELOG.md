# Changelog

Toutes les modifications notables de ce projet sont documentées ici.

Le format suit [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/)
et le projet respecte le [Versionnage sémantique](https://semver.org/lang/fr/) :
`MAJEUR.MINEUR.CORRECTIF`, tags Git `vX.Y.Z` identiques à la version de `Cargo.toml`.

## [Non publié]

## [0.6.1] - 2026-12-14

### Modifié
- Outlook ouvert : détecté par l'API de Windows (kit) au lieu de lancer `tasklist`, qui faisait réagir les antivirus.
- Kit Rusty Suite v0.26.0.

## [0.6.0] - 2026-12-08

### Ajouté
- **Code HTML** (bouton `</>` de la rangée d'outils) : le code de la signature bien structuré (une balise par ligne, indenté) ou compact, à copier ; les images intégrées sont raccourcies à l'affichage, le code copié reste complet.
- **Coller du code HTML** : une signature faite ailleurs ou un morceau de code, « Mettre en forme » pour le ranger, « Ajouter à la signature » pour en faire un bloc **Code HTML** (modifiable, avec « Mettre en forme »).

### Sécurité
- Tout code collé passe par une liste blanche (crate `ammonia`) à l'entrée et à la génération du message : scripts, styles globaux, cadres, formulaires, SVG, attributs `on…`, adresses autres que http(s) / mailto / tel et styles dangereux (`url(`, `expression`, `position`…) sont retirés ; un avertissement le signale.

## [0.5.0] - 2026-12-07

### Modifié
- Page web, rendu « Capture du site » (anciennement « Complète ») : le site est chargé à la largeur du cadre puis capturé ; l'image reproduit la page et remplit toute la case (coins compris). L'image d'aperçu du site reste celle du rendu Carte.
- Kit Rusty Suite v0.19.0.

### Ajouté
- Pastille « ? » à côté de « Instantané de la page » : explique que la signature contient une capture, comment la reprendre pour les prochains messages (« Actualiser ») et comment faire suivre le site même aux messages déjà envoyés (URL de capture publiée par le site + mise à jour automatique).

### Corrigé
- Page web : « Page illisible — fichier introuvable (os error 2) » quand deux captures se suivaient de près (adresse saisie puis rendu changé) : chaque capture a maintenant son propre dossier temporaire ; message clair si le navigateur ne produit pas d'image.

## [0.4.0] - 2026-12-07

### Ajouté
- **Installer dans Outlook classique** (Windows) : la signature est écrite dans le dossier des signatures d'Outlook (`.htm`, `.rtf`, `.txt` et dossier d'images), après vérification qu'Outlook est fermé ; destination masquée sous Linux.

## [0.3.0] - 2026-12-07

### Ajouté
- **Modèles de signature** : Classique, Minimal, Entreprise, Carte de visite, Moderne, Promotion — bouton « + » des onglets et Bibliothèque (aperçu, « Créer cette signature ») ; chacun se termine par la mention discrète « Créée avec Rusty Suite » (lien vers rusty-suite.com), que l'on peut retirer comme tout élément.
- **Marges** : autour de la signature et entre les éléments, réglables, et « Retirer les marges ».
- **Fond de la signature** : transparent (celui du message), couleur, ou image avec couleur de repli (Outlook classique) ; le vérificateur le signale.
- **Raccourcis** : Ctrl+Z / Ctrl+Y (et Ctrl+Maj+Z) partout, y compris depuis un champ ; Ctrl+N nouvelle signature, Ctrl+O ouvrir, Ctrl+Tab / Ctrl+Maj+Tab signature suivante / précédente, Ctrl+C / Ctrl+X / Ctrl+V copier, couper, coller un élément (aussi d'une fenêtre à l'autre), Retour arrière pour supprimer, Échap pour ne plus rien choisir, flèches pour déplacer l'élément en disposition libre (Maj : 1 px). Liste complète avec F1.
- **Page web, rendu « Complète »** : l'image d'aperçu de la page remplit tout le cadre (sinon une capture), légende facultative dessous.
- Page web : l'adresse est lue toute seule quand la saisie s'arrête, les redirections sont suivies et le champ reçoit l'adresse finale.

### Modifié
- Textes d'exemple et noms par défaut traduits dans les 7 langues (plus de texte français écrit dans le programme) ; description du programme en anglais.

### Sécurité
- Page web : protection contre l'injection de code — textes lus sur la page débarrassés des balises, caractères de contrôle et d'inversion d'écriture, puis échappés ; adresses d'images limitées à http(s), sans identifiants ni caractères pouvant sortir d'un attribut ; adresses de liens refusées si elles contiennent ces caractères ; capture faite sans extensions, synchronisation ni réseau d'arrière-plan du navigateur.

### Corrigé
- Ctrl+Z ne faisait rien quand un champ de texte avait le focus ; Ctrl+Maj+Z était lu comme Ctrl+Z.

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
