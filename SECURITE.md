# Audit de sécurité de Vigie (5 décembre 2026)

## Périmètre et méthode

Tout le dépôt a été revu : le serveur (Rust, axum), le site (JavaScript), VigieBar (Rust, Windows), l'appli Android (Java), la construction GitHub Actions, les images Docker et le fichier d'application ZimaOS.

La revue du code suit les classes d'attaque de la méthode open source de Cloudflare (*security-audit*). Les corrections ont été vérifiées par des tests locaux : tests unitaires, serveur en mode simulé et navigateur sans interface. Les dépendances Rust ont été passées au crible de la base RustSec avec `cargo audit`.

Limites :
- Rien n'a été testé sur le Zima réel, ni sur un vrai téléphone ou un vrai PC Windows.
- La procédure complète de la méthode (six phases, agents vérificateurs indépendants, registre de couverture) n'a pas été déroulée. Il s'agit d'une revue approfondie faite par une seule personne, pas d'une certification.

Personne à protéger : vous (un seul utilisateur, un seul code d'accès). Attaquants envisagés : un appareil ou une personne sur votre réseau local, une page web malveillante ouverte sur un de vos appareils, une appli Android malveillante sur votre téléphone, et la chaîne de publication (GitHub, actions tierces).

## Failles trouvées et corrigées

| # | Gravité | Problème | Correction |
|---|---|---|---|
| 1 | Moyenne | Aucune limite au nombre d'essais du code d'accès : on pouvait l'essayer en boucle depuis le réseau (ou depuis Internet si le port était ouvert sur la box). | 10 codes faux bloquent l'adresse IP 15 minutes. La comparaison se fait en temps constant. |
| 2 | Moyenne | La valeur d'exemple « change-moi », écrite dans le dépôt public, était acceptée comme vrai code si on oubliait de la changer. | Refusée : un code aléatoire de 10 caractères est alors généré et affiché dans les journaux du conteneur. |
| 3 | Moyenne | CORS ouvert à tous les sites : une page web malveillante ouverte sur un appareil du réseau pouvait interroger le serveur et lire ses réponses (par exemple pour deviner le code). | CORS supprimé : le site appelle son propre serveur, et VigieBar et l'appli Android ne sont pas des navigateurs. |
| 4 | Moyenne | La clé de signature de l'appli Android était publique dans le dépôt : n'importe qui pouvait signer une fausse mise à jour qui se serait installée par-dessus Vigie. | Nouvelle clé, stockée uniquement dans les secrets GitHub (`ANDROID_KEYSTORE_B64`, `ANDROID_KEYSTORE_PASS`) et effacée de la machine de construction après usage. |
| 5 | Moyenne | Chaîne de publication : les actions GitHub étaient désignées par des étiquettes modifiables, avec des droits d'écriture pour toutes les tâches. Une action tierce compromise aurait pu publier une image piégée, que Watchtower installe automatiquement sur le Zima. | Actions épinglées par empreinte de commit, droits minimaux par tâche (écriture seulement pour la publication), jeton GitHub non conservé après le téléchargement du code. |
| 6 | Faible | Route publique des logos : un appareil du réseau pouvait faire créer des fichiers sans fin dans le cache (remplissage du disque). | Symbole contrôlé (24 caractères maximum, caractères attendus) et cache plafonné à 3000 fichiers. |
| 7 | Faible | Caches en mémoire sans limite (historique des graphiques) : la mémoire grossissait avec le temps. | Entrées périmées oubliées, taille plafonnée. |
| 8 | Faible | Aucun en-tête de sécurité : le site pouvait être affiché dans une page piège (clic détourné), et rien ne limitait un éventuel script injecté. | `X-Frame-Options: DENY`, politique de sécurité stricte (aucun script en ligne ni externe), `nosniff`, `no-referrer`. Le script de thème et la gestion des logos ont été adaptés. |
| 9 | Faible | Le serveur acceptait le code dans l'adresse (`?code=`), qui peut se retrouver dans des historiques ou des journaux. | Code accepté uniquement dans l'en-tête `X-Vigie-Code`. |
| 10 | Faible | Le code d'accès s'affichait en clair dans les journaux Docker. | Affiché seulement quand il est généré automatiquement. |
| 11 | Faible | Le serveur tournait en administrateur (root) dans le conteneur. | Utilisateur dédié sans privilèges (`setpriv --no-new-privs`). Le dossier de données est remis à son nom au démarrage. |
| 12 | Faible | Android : données incluses dans les sauvegardes (code d'accès compris), écran de connexion ouvrable par n'importe quelle appli, comparaison d'adresse par simple préfixe, accès aux fichiers depuis la WebView. | Sauvegarde désactivée, écran de connexion privé (le raccourci passe par l'appli), comparaison exacte schéma + hôte + port, accès fichiers et contenus coupés. |
| 13 | Faible | VigieBar ouvrait le site via `cmd.exe`, qui interprète certains caractères spéciaux d'une adresse. | Ouverture via `rundll32` (aucun interpréteur de commandes) et adresse vérifiée (http/https, sans caractères spéciaux). |
| 14 | Faible | Messages Telegram : un nom comme « Procter & Gamble » cassait le format HTML, et l'alerte n'était jamais envoyée. | Texte échappé avant l'envoi. |
| 15 | Info | La détection de la conversation Telegram pouvait retenir un groupe. | Seules les conversations privées sont retenues. |

Vérifications sans problème :
- Pas d'injection de code dans le site : tous les textes venant du serveur ou de Yahoo sont échappés.
- Pas de traversée de dossiers : les fichiers sont servis par `tower-http`.
- Pas de requête vers un hôte arbitraire : les adresses de Binance et Yahoo sont fixes et les symboles sont encodés.
- Les intentions en attente du widget Android sont immuables.
- Le déclenchement de la construction est sûr : uniquement `push` sur `main` et lancement manuel, jamais par une demande de fusion extérieure.
- `cargo audit` : **aucune vulnérabilité connue** dans les dépendances. Seulement des avertissements « non maintenue » (chrono ; et pour VigieBar ttf-parser et zbus, utilisés uniquement sous Linux), sans faille associée.

## Risques restants (choix assumés ou à votre charge)

1. **HTTP en clair sur le réseau local** : le code d'accès circule en clair sur votre Wi-Fi. Hors de chez vous, utilisez l'adresse HTTPS de Tailscale (`tailscale serve`). **N'ouvrez jamais le port 8420 sur votre box.**
2. **Watchtower** a accès à Docker, ce qui équivaut à un accès administrateur du Zima, et installe automatiquement ce qui est publié depuis GitHub. **Protégez votre compte GitHub par la double authentification.**
3. **Un seul code pour tout** (pas de comptes séparés). Choisissez un code d'au moins 8 caractères.
4. **VigieBar** garde le code en clair dans `%APPDATA%\VigieBar\config.json`, lisible uniquement par votre session Windows.
5. L'**ancienne clé Android** reste lisible dans l'historique Git : désinstallez toute version de Vigie.apk antérieure à cet audit.
6. Les images Docker de base (`rust`, `debian`) ne sont pas épinglées par empreinte. Elles viennent des images officielles et sont mises à jour à chaque construction.
