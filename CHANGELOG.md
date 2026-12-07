# Changelog

Toutes les modifications notables de ce projet sont documentées ici.

Le format suit [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/)
et le projet respecte le [Versionnage sémantique](https://semver.org/lang/fr/) :
`MAJEUR.MINEUR.CORRECTIF`, tags Git `vX.Y.Z` identiques à la version de `Cargo.toml`.

## [Non publié]

## [0.1.0] - 2026-12-07

### Ajouté
- Première version : éditeur de signatures e-mail par blocs (identité, coordonnées, logo, photo, réseaux sociaux, séparateur, bannière, bouton, mention légale), signatures en onglets, thème commun (couleurs, police sûre avec repli), annuler / rétablir.
- HTML de messagerie compatible avec tous les clients : tableaux, styles en ligne, images 2×, photo ronde pré-découpée, liens sûrs, version texte brut.
- Aperçu par client (Outlook classique, nouveau Outlook, Gmail, Apple Mail, Thunderbird, mobile), en clair ou en sombre, et vérificateur de compatibilité.
- Installation : copie en texte riche, copie guidée pour le nouveau Outlook, Gmail et Apple Mail, fichier pour Thunderbird, export en dossier HTML.
- Projet `.rssig` lisible (TOML et images d'origine), interface en 7 langues, mise à jour vérifiée et signée.
