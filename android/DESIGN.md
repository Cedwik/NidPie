# NidPie Android : choix d'interface

LECTURE : utilitaire de consultation de cours pour un particulier, ambiance sombre et sobre de terminal financier, posture « marque unifiée » qui reprend le site NidPie.

Réglages : EXPRESSION 3 · MOUVEMENT 2 · DENSITÉ 6.

- L'appli affiche le site NidPie (WebView). Seuls l'écran de connexion, l'attente, l'écran « serveur injoignable » et le widget sont natifs.
- Couleurs : palette sombre du site, dans `res/values/colors.xml` uniquement. Un seul accent ambre `#F0B429`, hausse `#22C38E`, baisse `#F0505F`.
  Le thème clair et le thème personnalisé du site s'appliquent dans la WebView. Le widget et les écrans natifs restent sombres, comme l'identité de NidPie.
- Rayons : 8 (champs) / 12 (boutons) / 16 (widget). Marges : 16 dp. Zones tactiles d'au moins 48 dp.
- Icônes : Material (actualiser). Aucun émoji en guise d'icône dans les écrans natifs.
- Widget : liste défilante de la liste de suivi (favoris en premier, 40 lignes au plus). Chaque ligne : logo rond, symbole, nom et heure, prix, variation en valeur et en %. En-tête : dernière mise à jour, actualiser, connexion. Mise à jour toutes les 15 minutes (minimum Android), au toucher de l'icône d'actualisation, et en quittant l'appli.
- Langues : anglais par défaut (`values`), français (`values-fr`).
- Signature : clé `vigie.keystore`, dans le dépôt pour que chaque version s'installe par-dessus la précédente.
