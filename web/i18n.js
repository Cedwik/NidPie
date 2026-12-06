/* NidPie : traduction de l'interface (français -> anglais).
 * Le site est écrit en français ; en anglais, les textes affichés sont remplacés à la volée
 * (texte exact, puis modèles avec chiffres). t() sert pour les textes construits dans le code. */
const LANG = (() => { try { const v = localStorage.getItem('vigie_lang'); if (v) return JSON.parse(v); } catch (e) {} return (navigator.language || 'fr').slice(0, 2) === 'fr' ? 'fr' : 'en'; })();
const LOC = LANG === 'fr' ? 'fr-FR' : 'en-US';

const EN = {
  // connexion
  "Entrez votre code d'accès": 'Enter your access code', 'Code': 'Code', 'Entrer': 'Sign in', 'Code incorrect.': 'Wrong code.',
  // barre du haut
  'Rechercher un symbole': 'Search a symbol', 'Comparer': 'Compare', 'Comparer avec un autre symbole (évolution en %)': 'Compare with another symbol (% change)',
  'Indicateurs': 'Indicators', 'Disposition des graphiques': 'Chart layout', 'Notes sur ce symbole': 'Notes on this symbol',
  'Alarme': 'Alert', 'Nouvelle alarme': 'New alert', 'Réglages': 'Settings',
  // outils
  'Sélection (Échap)': 'Select (Esc)', 'Ligne de tendance': 'Trend line', 'Demi-droite': 'Ray', 'Ligne horizontale (support / résistance)': 'Horizontal line (support / resistance)',
  'Rectangle (zone)': 'Rectangle (zone)', 'Retracement de Fibonacci': 'Fibonacci retracement', 'Alarme : cliquez un prix sur le graphique': 'Alert: click a price on the chart',
  'Couleur': 'Color', 'Supprimer le dessin sélectionné (Suppr)': 'Delete selected drawing (Del)', 'Effacer tous les dessins de ce graphique': 'Clear all drawings on this chart',
  'Cliquez le second point': 'Click the second point', 'Cliquez le premier point de la ligne': 'Click the first point of the line', 'Cliquez le point de départ': 'Click the starting point',
  'Cliquez le niveau de prix': 'Click the price level', 'Cliquez un premier coin': 'Click a first corner', 'Cliquez le point haut ou bas de départ': 'Click the starting high or low',
  "Cliquez le prix de l'alarme sur le graphique": 'Click the alert price on the chart', 'Chargement…': 'Loading…', "Chargement de l'historique…": 'Loading history…',
  // panneau latéral
  'Liste de suivi': 'Watchlist', 'Alarmes': 'Alerts', 'Portefeuille': 'Portfolio', 'Notes': 'Notes', 'Liste': 'List', 'Graphique': 'Chart', 'Portef.': 'Portfolio',
  '＋ Symbole': '＋ Symbol', '＋ Groupe': '＋ Group', 'Ajouter un symbole': 'Add a symbol', 'Nouveau groupe': 'New group', 'Trier la liste': 'Sort the list',
  'Prix': 'Price', 'Var.': 'Chg.', 'Symbole': 'Symbol', 'Glisser pour déplacer': 'Drag to move', 'Options': 'Options', 'Options du groupe': 'Group options',
  'Ajouter aux favoris': 'Add to favorites', 'Retirer des favoris': 'Remove from favorites', 'Glissez des symboles ici': 'Drag symbols here',
  'Votre liste est vide.': 'Your list is empty.', 'Appuyez sur ＋ pour ajouter une crypto, une action ou un indice.': 'Tap ＋ to add a crypto, a stock or an index.',
  // menus
  '☆ Ajouter aux favoris': '☆ Add to favorites', '★ Retirer des favoris': '★ Remove from favorites', 'Drapeau': 'Flag', 'Aucun': 'None', 'Groupe': 'Group', 'Sans groupe': 'No group',
  '＋ Nouveau groupe…': '＋ New group…', '🔔 Créer une alarme': '🔔 Create an alert', '✕ Retirer de la liste': '✕ Remove from list',
  '✎ Renommer': '✎ Rename', '↑ Monter le groupe': '↑ Move group up', '↓ Descendre le groupe': '↓ Move group down', 'Supprimer le groupe': 'Delete group',
  'Nom du nouveau groupe :': 'Name of the new group:', 'Nouveau nom :': 'New name:',
  '⇅ Trier la liste': '⇅ Sort the list', 'Ordre manuel': 'Manual order', "Variation ↓ (meilleures d'abord)": 'Change ↓ (best first)', "Variation ↑ (pires d'abord)": 'Change ↑ (worst first)',
  'Nom (A → Z)': 'Name (A → Z)', 'Prix ↓': 'Price ↓', "Le tri s'applique dans chaque groupe. Pour réorganiser à la main, choisissez « Ordre manuel ».": 'Sorting applies within each group. To reorder by hand, choose "Manual order".',
  '⊞ Disposition': '⊞ Layout', '▣ Un graphique': '▣ One chart', '◫ Deux côte à côte': '◫ Two side by side', '⊟ Trois (1 grand + 2)': '⊟ Three (1 large + 2)', '⊞ Quatre': '⊞ Four',
  "Cliquez le nom d'un petit graphique pour changer de symbole, ⤢ pour l'agrandir.": 'Click the name of a small chart to change symbol, ⤢ to enlarge it.',
  'Changer de symbole': 'Change symbol', 'Afficher dans le grand graphique': 'Show in the main chart',
  // alarmes
  'Actives': 'Active', 'Déclenchées': 'Triggered', '＋ Nouvelle alarme': '＋ New alert', 'Aucune alarme.': 'No alerts.', 'Réactiver': 'Re-arm', 'Supprimer': 'Delete',
  "Utilisez 🔔 en haut, ou l'outil 🔔 puis cliquez un prix sur le graphique.": 'Use 🔔 at the top, or the 🔔 tool then click a price on the chart.',
  '▲ monte au-dessus de': '▲ rises above', '▼ descend sous': '▼ falls below', '▲ hausse ≥': '▲ rise ≥', '▼ baisse ≥': '▼ drop ≥', '⇅ variation ≥ ±': '⇅ move ≥ ±',
  'Prix cible': 'Target price', 'Variation %': 'Change %', 'Variation (sur 24 h pour les cryptos, sur la journée pour les actions)': 'Change (over 24 h for crypto, over the day for stocks)',
  "dans un sens ou l'autre": 'either way', 'à la hausse': 'up', 'à la baisse': 'down', 'Note (facultatif)': 'Note (optional)', 'ex : cassure de la résistance': 'e.g. resistance breakout',
  "Le sens (hausse ou baisse) est déduit du prix actuel. L'alarme sonne une fois puis se désactive.": 'The direction (up or down) is deduced from the current price. The alert fires once, then turns off.',
  "Exemple : 5 % → vous êtes prévenu si le symbole gagne ou perd 5 % ou plus. L'alarme sonne une fois puis se désactive.": 'Example: 5% → you are notified if the symbol gains or loses 5% or more. The alert fires once, then turns off.',
  'Annuler': 'Cancel', "Créer l'alarme": 'Create alert', 'Prix invalide': 'Invalid price', 'Pourcentage invalide': 'Invalid percentage', 'Alarme NidPie': 'NidPie alert',
  // portefeuille
  'Valeur totale': 'Total value', '＋ Ajouter une position': '＋ Add a position', 'Aucune position.': 'No positions.',
  'Ajoutez ce que vous détenez (BTC, actions, USDC…) pour suivre sa valeur et vos gains en direct.': 'Add what you hold (BTC, stocks, USDC…) to track its value and your gains live.',
  'Nouvelle position': 'New position', 'Modifier la position': 'Edit position', 'Quantité détenue': 'Quantity held', 'ex : 0,25': 'e.g. 0.25',
  "Prix moyen d'achat (facultatif, pour calculer le gain)": 'Average buy price (optional, to compute the gain)', 'ex : 62 000': 'e.g. 62,000', 'ex : sur le Ledger': 'e.g. on the Ledger',
  'Enregistrer': 'Save', 'Quantité invalide': 'Invalid quantity', 'Supprimer cette position ?': 'Delete this position?', "sur les positions avec prix d'achat": 'on positions with a buy price',
  '(+ positions sans cours)': '(+ positions without a price)', '(en attente)': '(pending)',
  'BPA attendu {0}': 'expected EPS {0}', 'dans {0} j': 'in {0} d', 'Sur la période : {0} €': 'Over the period: {0} €',
  'Réel': 'Actual', 'Simulation': 'Simulation', 'Tout': 'All', '1A': '1Y', 'Calcul…': 'Computing…', 'Simulation avec vos quantités actuelles.': 'Simulated with your current quantities.',
  "L'historique réel se remplit d'un point par jour. En attendant, la simulation montre ce qu'aurait valu votre portefeuille actuel.": 'The actual history fills in one point per day. Meanwhile, the simulation shows what your current portfolio would have been worth.',
  'Agenda des actions suivies': 'Calendar of followed stocks', 'Résultats': 'Earnings', 'Détachement du dividende': 'Ex-dividend date', 'Versement du dividende': 'Dividend payment',
  "aujourd'hui": 'today', 'demain': 'tomorrow', 'Dividendes annuels': 'Annual dividends', '/ an': '/ year', 'rendement': 'yield',
  'Aucun évènement à venir pour les actions de votre liste.': 'No upcoming events for the stocks in your list.', "Les cryptos et les indices n'ont ni résultats ni dividendes.": 'Crypto and indices have no earnings or dividends.',
  'Accueil': 'Home', "Vue d'ensemble": 'Overview', 'Favoris': 'Favorites', '30 jours': '30 days', "Aujourd'hui": 'Today', 'Plus fortes hausses': 'Top gainers', 'Plus fortes baisses': 'Top losers',
  'Aucune hausse pour le moment.': 'No gainers right now.', 'Aucune baisse pour le moment.': 'No losers right now.', 'Ouvrir': 'Open', 'Alarmes actives': 'Active alerts', 'Agenda': 'Calendar',
  'Affichage': 'Display', "Si une mise à jour ne s'affiche pas (ancien logo, bouton sans effet), rechargez tout le site :": 'If an update does not show (old logo, button not working), reload the whole site:', 'Recharger complètement': 'Full reload',
  'Cette semaine': 'This week', 'Actualité': 'News', 'Hier': 'Yesterday', 'Toutes les langues': 'All languages', 'Ma langue': 'My language', 'En bref': 'In brief',
  "Pas encore d'actualités : le serveur lit les sources toutes les 30 minutes.": 'No news yet: the server reads the sources every 30 minutes.', 'Essayez « Toutes les langues ».': 'Try "All languages".',
  "Sélection automatique : un sujet repris par plusieurs sources passe devant. Aucun texte n'est réécrit.": 'Automatic selection: a story covered by several sources comes first. No text is rewritten.',
  '{0} articles lus, les sujets les plus repris :': '{0} articles read, the most covered stories:', '{0} sources': '{0} sources', 'Sources : {0} sur {1} accessibles': 'Sources: {0} of {1} reachable',
  'Détails': 'Details', "Le marché aujourd'hui": 'The market today', 'Votre liste de suivi, variation sur 24 h (cryptos) ou sur la séance (actions)': 'Your watchlist, change over 24 h (crypto) or the session (stocks)',
  'Tous': 'All', 'Hausses': 'Gainers', 'Baisses': 'Losers', 'En hausse': 'Up', 'En baisse': 'Down', 'Variation moyenne': 'Average change', 'Meilleur': 'Best', 'Moins bon': 'Worst',
  'Aucun symbole dans cette catégorie.': 'No symbol in this category.', 'Valeurs converties en euros': 'Values converted to euros', "Gain depuis l'achat": 'Gain since purchase', 'Positions': 'Positions',
  'Quantité': 'Quantity', 'Valeur': 'Value', 'Gain': 'Gain', 'Part': 'Weight', "prix d'achat ?": 'buy price?', 'Gérer les positions': 'Manage positions', 'Variation actuelle': 'Current change', 'seuil': 'threshold',
  '{0} actives, {1} déclenchées': '{0} active, {1} triggered', 'encore {0}': '{0} to go', 'Déclenchée le {0} à {1}': 'Triggered on {0} at {1}', 'Supprimer cette alarme ?': 'Delete this alert?',
  'Actions de votre liste et de votre portefeuille': 'Stocks in your list and portfolio', 'À venir': 'Upcoming', 'Dividendes': 'Dividends', 'Derniers versements': 'Last payments',
  'Aucune action de votre liste ne verse de dividende.': 'No stock in your list pays a dividend.',
  'Modifier': 'Edit', 'Supprimer la position {0} ?': 'Delete the {0} position?',
  'Rechercher : bitcoin, NVDA, apple…': 'Search: bitcoin, NVDA, apple…',
  'Colonnes': 'Columns', 'Prix unitaire': 'Unit price', "Prix d'achat": 'Buy price', 'Var. %': 'Chg. %', 'Monter': 'Move up', 'Descendre': 'Move down', 'Par défaut': 'Default', 'Terminé': 'Done', 'Choisir et ranger les colonnes': 'Choose and order columns', 'Gardez au moins une colonne': 'Keep at least one column',
  'Cochez, puis montez ou descendez. Sur ordinateur, vous pouvez aussi glisser les titres.': 'Tick, then move up or down. On a computer you can also drag the headers.',
  'Sur téléphone, les 2 premières colonnes cochées sont affichées.': 'On a phone, the first 2 ticked columns are shown.',
  'Trier': 'Sort', 'Cliquer pour trier, glisser pour déplacer': 'Click to sort, drag to move', 'Total': 'Total', 'Ordre manuel': 'Manual order', 'Glissez les lignes pour les ranger': 'Drag rows to reorder', 'Investi': 'Invested', 'Gain %': 'Gain %',
  'Plateforme': 'Platform', 'Plateforme (facultatif)': 'Platform (optional)', 'ex : Ledger, Coinbase, Trade Republic': 'e.g. Ledger, Coinbase, Trade Republic', 'Par plateforme': 'By platform', 'Non précisée': 'Not set', 'Tout afficher': 'Show all',
  'Liens': 'Links',
  'Jour': 'Day', 'Nom': 'Name', 'Toutes': 'All',
  "Historique des achats (DCA)": "Purchase history (DCA)",
  "＋ Achat ou vente": "＋ Buy or sell",
  "Achat": "Buy",
  "Vente": "Sell",
  "Date": "Date",
  "Montant total": "Total amount",
  "Frais": "Fees",
  "frais": "fees",
  "Remplissez deux des trois : quantité, prix unitaire, montant total. Le troisième se calcule.": "Fill in two of the three: quantity, unit price, total amount. The third is calculated.",
  "Ajouter à l'historique": "Add to history",
  "Calculés à partir de l'historique des achats ci-dessous.": "Calculated from the purchase history below.",
  "Avant le suivi": "Before tracking",
  "Indiquez la quantité, ou le montant et le prix unitaire.": "Enter the quantity, or the amount and the unit price.",
  "Sans prix, le prix moyen d'achat ne pourra pas être calculé. Ajouter quand même ?": "Without a price, the average buy price cannot be calculated. Add anyway?",
  "Vous vendez plus que la quantité détenue.": "You are selling more than you hold.",
  "Nouvel achat": "New purchase",
  "Ajouté à votre position {0}": "Added to your {0} position",
  "＋ Position": "＋ Position",
  "Position": "Position",
  "＋ Achat (DCA)": "＋ Buy (DCA)",
  "Achat (DCA)": "Buy (DCA)",
  "Mes plateformes": "My platforms",
  "à vérifier": "to check",
  "Indiquez la plateforme de vos positions, ou ouvrez cette page pour noter votre marche à suivre.": "Set the platform of your positions, or open this page to write down your procedures.",
  "Votre marche à suivre et vos rappels, plateforme par plateforme": "Your procedures and reminders, platform by platform",
  "Ma marche à suivre": "My procedure",
  "ex : stacking ETH depuis mars, déblocage 7 jours, retrait vers le Ledger par le réseau Ethereum…": "e.g. staking ETH since March, 7-day unbonding, withdraw to the Ledger on the Ethereum network…",
  "Rappel": "Reminder",
  "aucun": "none",
  "chaque semaine": "every week",
  "chaque mois": "every month",
  "tous les 3 mois": "every 3 months",
  "tous les 6 mois": "every 6 months",
  "Vérifié le {0}": "Checked on {0}",
  "Vérifié aujourd'hui": "Checked today",
  "N'écrivez jamais ici votre phrase de récupération, vos mots de passe ou vos codes : ces mémos sont enregistrés sur votre serveur.": "Never write your recovery phrase, passwords or codes here: these notes are stored on your server.",
  "Ajouter une plateforme": "Add a platform",
  "Guide : les bons réflexes": "Guide: good habits",
  "Le staking en bref": "Staking in short",
  "Staker, c'est immobiliser des cryptos pour aider un réseau à fonctionner, en échange de récompenses.": "Staking means locking crypto to help a network run, in exchange for rewards.",
  "Pour récupérer des cryptos stakées, il faut souvent une période de déblocage : de quelques jours à plusieurs semaines selon le réseau. Pendant ce temps, elles ne rapportent plus et ne peuvent pas être vendues.": "Getting staked crypto back often takes an unbonding period: from a few days to several weeks depending on the network. Meanwhile it earns nothing and cannot be sold.",
  "Sur une plateforme (Coinbase, Kraken…), la plateforme stake pour vous et garde une commission. Sur un Ledger, vous choisissez vous-même le validateur dans l'application officielle.": "On a platform (Coinbase, Kraken…), the platform stakes for you and keeps a fee. On a Ledger, you choose the validator yourself in the official app.",
  "Notez dans le mémo de la plateforme : quoi, combien, depuis quand, et comment l'arrêter.": "Write in the platform's note: what, how much, since when, and how to stop it.",
  "Avant chaque envoi": "Before every transfer",
  "Le réseau doit être le même des deux côtés (par exemple Ethereum vers Ethereum). Un mauvais réseau peut faire perdre les fonds.": "The network must be the same on both sides (for example Ethereum to Ethereum). A wrong network can lose the funds.",
  "Pour un premier envoi vers une nouvelle adresse, faites d'abord un petit envoi de test.": "For a first transfer to a new address, send a small test amount first.",
  "Vérifiez les premiers et les derniers caractères de l'adresse après l'avoir collée.": "Check the first and last characters of the address after pasting it.",
  "Certaines plateformes demandent un mémo ou un tag en plus de l'adresse : sans lui, les fonds peuvent ne pas arriver.": "Some platforms require a memo or tag in addition to the address: without it, the funds may not arrive.",
  "Phrase de récupération": "Recovery phrase",
  "Ne la tapez jamais sur un site, un ordinateur ou un téléphone, et ne la prenez jamais en photo.": "Never type it on a website, computer or phone, and never take a photo of it.",
  "Personne n'a de raison légitime de vous la demander : ni Ledger, ni une plateforme, ni un support technique.": "Nobody has a legitimate reason to ask for it: not Ledger, not a platform, not tech support.",
  "Ne l'écrivez pas non plus dans les mémos de NidPie : ils sont enregistrés sur votre serveur, pas sur papier.": "Don't write it in NidPie's notes either: they are stored on your server, not on paper.",
  "Garder une trace": "Keep records",
  "Ajoutez chaque achat ou vente avec sa date, son prix et ses frais : NidPie en déduit votre quantité et votre prix moyen.": "Add each buy or sell with its date, price and fees: NidPie works out your quantity and average price.",
  "Cet historique aide aussi à préparer ses obligations fiscales. Renseignez-vous auprès d'un conseiller ou du SPF Finances pour votre situation.": "This history also helps with tax obligations. Ask an adviser or your tax office about your situation.",
  "À vérifier de temps en temps": "Check from time to time",
  "Les récompenses de staking arrivent-elles toujours ?": "Are staking rewards still arriving?",
  "La plateforme a-t-elle changé ses conditions, ses frais ou la liste des cryptos proposées ?": "Has the platform changed its terms, fees or list of supported crypto?",
  "Le Ledger est-il à jour ? Faites les mises à jour uniquement depuis l'application officielle.": "Is the Ledger up to date? Only update from the official app.",
  "Retirez les anciennes autorisations données à des applications ou des sites que vous n'utilisez plus.": "Revoke old permissions given to apps or sites you no longer use.",
  "Annulé": "Undone",
  "Position {0} supprimée": "Position {0} deleted",
  "Position {0} modifiée": "Position {0} updated",
  "Position {0} ajoutée": "Position {0} added",
  "Alarme {0} supprimée": "Alert {0} deleted",
  "{0} retiré de la liste": "{0} removed from the list",
  "Masquer mes montants": "Hide my amounts",
  "Afficher mes montants": "Show my amounts",
  "Mode discret : montants masqués": "Privacy mode: amounts hidden",
  "Montants affichés": "Amounts shown",
  "Sur la période": "Over the period",
  "Se connecter": "Sign in",
  "Créer un compte": "Create an account",
  "Code d'accès": "Access code",
  "Identifiant": "Username",
  "Mot de passe": "Password",
  "Confirmer le mot de passe": "Confirm password",
  "Identifiant : 3 à 32 caractères (lettres, chiffres, . _ -). Mot de passe : au moins 8 caractères.": "Username: 3 to 32 characters (letters, digits, . _ -). Password: at least 8 characters.",
  "Le code d'accès du serveur ouvre le compte du propriétaire.": "The server's access code opens the owner's account.",
  "Créer mon compte": "Create my account",
  "Indiquez votre identifiant et votre mot de passe.": "Enter your username and password.",
  "Les deux mots de passe ne sont pas identiques.": "The two passwords do not match.",
  "identifiant ou mot de passe incorrect": "wrong username or password",
  "trop d'essais : réessayez plus tard": "too many attempts: try again later",
  "identifiant : 3 à 32 caractères (lettres, chiffres, . _ -)": "username: 3 to 32 characters (letters, digits, . _ -)",
  "mot de passe : au moins 8 caractères": "password: at least 8 characters",
  "les inscriptions sont fermées sur ce serveur": "sign-ups are closed on this server",
  "nombre maximal de comptes atteint": "maximum number of accounts reached",
  "trop d'inscriptions depuis cette adresse : réessayez plus tard": "too many sign-ups from this address: try again later",
  "cet identifiant est déjà pris": "this username is already taken",
  "mot de passe actuel incorrect": "current password is wrong",
  "choisissez un identifiant": "choose a username",
  "mot de passe incorrect": "wrong password",
  "Mon compte": "My account",
  "Connecté en tant que {0}": "Signed in as {0}",
  "Propriétaire du serveur (code d'accès)": "Server owner (access code)",
  "propriétaire": "owner",
  "Choisissez un identifiant et un mot de passe pour vous connecter sans le code, sur le site comme dans les applis.": "Choose a username and password to sign in without the code, on the site and in the apps.",
  "Mot de passe actuel": "Current password",
  "Nouveau mot de passe": "New password",
  "Mot de passe (8 caractères ou plus)": "Password (8 characters or more)",
  "Créer mon identifiant": "Create my username",
  "Changer le mot de passe": "Change password",
  "Inscriptions ouvertes": "Sign-ups open",
  "{0} comptes sur ce serveur": "{0} accounts on this server",
  "Supprimer mon compte": "Delete my account",
  "Pour supprimer définitivement votre compte et toutes ses données, entrez votre mot de passe :": "To permanently delete your account and all its data, enter your password:",
  "Sauvegarde": "Backup",
  "Toutes les données de votre compte : liste, alarmes, portefeuille et achats, notes, plateformes, dessins. Le serveur en garde aussi une copie automatique chaque jour pendant 30 jours.": "All your account data: list, alerts, portfolio and purchases, notes, platforms, drawings. The server also keeps an automatic copy every day for 30 days.",
  "⬇ Télécharger une sauvegarde": "⬇ Download a backup",
  "⬆ Restaurer un fichier": "⬆ Restore a file",
  "Sauvegardes automatiques du serveur": "Server's automatic backups",
  "Remplacer toutes les données de votre compte par celles de « {0} » ? L'état actuel est gardé dans les sauvegardes automatiques.": "Replace all your account data with \"{0}\"? The current state is kept in the automatic backups.",
  "Sauvegarde restaurée ✓": "Backup restored ✓",
  "ce fichier n'est pas une sauvegarde NidPie valide": "this file is not a valid NidPie backup",
  "Avant restauration": "Before restore",
  "Restaurer": "Restore",
  "Aucune pour l'instant : la première est faite dans les heures qui suivent.": "None yet: the first one is made within a few hours.",
  "Revenir à cette sauvegarde ? L'état actuel est gardé juste avant, au cas où.": "Go back to this backup? The current state is kept just before, just in case.",
  "Déconnecter tous mes appareils": "Sign out of all my devices",
  "Déconnecter tous vos appareils ? Il faudra vous reconnecter partout, y compris ici.": "Sign out of all your devices? You will need to sign in again everywhere, including here.",
  "Choisissez une image.": "Choose an image.",
  "Photo enregistrée ✓": "Photo saved ✓",
  "Image illisible.": "Unreadable image.",
  "Changer la photo": "Change photo",
  "Ajouter une photo": "Add a photo",
  "image refusée (PNG, JPEG ou WebP de moins de 200 ko)": "image refused (PNG, JPEG or WebP under 200 KB)",
  "Compte": "Account",
  "Alertes": "Alerts",
  "Applis": "Apps",
  "Données": "Data",
  "Cet appareil": "This device",
  "Zone sensible": "Sensitive zone",
  "Téléphone, ordinateur, appli Windows : il faudra se reconnecter partout.": "Phone, computer, Windows app: you will need to sign in again everywhere.",
  "Tout déconnecter": "Sign out everywhere",
  "Efface définitivement le compte et toutes ses données.": "Permanently erases the account and all its data.",
  "Thème": "Theme",
  "Mode discret": "Privacy mode",
  "Masquer mes montants sur cet appareil": "Hide my amounts on this device",
  "Même effet que le bouton en forme d'œil en haut de l'écran : montants et quantités floutés, prix et pourcentages visibles.": "Same as the eye button at the top of the screen: amounts and quantities blurred, prices and percentages visible.",
  "Recevez vos alarmes de prix sur votre téléphone, même quand NidPie est fermé.": "Get your price alerts on your phone, even when NidPie is closed.",
  "Créer votre bot": "Create your bot",
  "Coller le jeton": "Paste the token",
  "Relier votre conversation": "Link your conversation",
  "Le bandeau de prix et l'icône près de l'horloge, avec vos alarmes.": "The price bar and the icon near the clock, with your alerts.",
  "L'appli avec son widget de favoris pour l'écran d'accueil.": "The app with its favorites widget for the home screen.",
  "Ouvrez ce site dans Safari, puis « Partager » et « Sur l'écran d'accueil ».": "Open this site in Safari, then \"Share\" and \"Add to Home Screen\".",
  "Pour se connecter": "To sign in",
  "Puis votre identifiant et votre mot de passe (ou le code d'accès du serveur pour le propriétaire).": "Then your username and password (or the server access code for the owner).",
  "Toutes les versions des applis": "All app versions",
  "Dépannage": "Troubleshooting",
  "Serveur (propriétaire)": "Server (owner)",
  "Fermez les inscriptions si personne d'autre ne doit créer de compte.": "Close sign-ups if nobody else should create an account.",
  'Ma liste': 'My list', 'Tapez un nom ou un symbole': 'Type a name or a symbol', 'Choisissez un symbole dans la liste': 'Pick a symbol from the list',
  // notes
  "Vos notes et analyses sur ce symbole : niveaux clés, scénario, raisons d'achat…\n\nEnregistrement automatique.": 'Your notes and analysis on this symbol: key levels, scenario, reasons to buy…\n\nSaved automatically.',
  'Enregistré ✓': 'Saved ✓', '⚠ non enregistré': '⚠ not saved',
  // indicateurs
  'Superposés au graphique': 'Overlaid on the chart', 'Moyenne mobile': 'Moving average', 'Bandes de Bollinger': 'Bollinger Bands', 'Volume': 'Volume',
  'Dans un panneau séparé': 'In a separate pane', 'Réinitialiser': 'Reset',
  // comparaison
  'Comparaison en % :': 'Comparison in %:', 'Retirer': 'Remove', 'Comparer avec : bitcoin, NVDA, or, S&P 500…': 'Compare with: bitcoin, NVDA, gold, S&P 500…',
  "C'est déjà le symbole affiché": 'That is already the displayed symbol', '3 comparaisons maximum': '3 comparisons maximum',
  '3 comparaisons maximum : retirez-en une dans la légende du graphique': '3 comparisons maximum: remove one in the chart legend',
  // recherche
  'Rechercher : bitcoin, NVDA, apple, S&P 500…': 'Search: bitcoin, NVDA, apple, S&P 500…', 'Recherche…': 'Searching…', 'Aucun résultat': 'No results',
  'Cryptos via Binance · actions, indices et ETF via Yahoo Finance': 'Crypto via Binance · stocks, indices and ETFs via Yahoo Finance', '· dans la liste': '· in the list',
  'Crypto': 'Crypto', 'Action': 'Stock', 'ETF': 'ETF', 'Indice': 'Index', 'Devise': 'Currency', 'Future': 'Future', 'Fonds': 'Fund',
  // réglages
  'Apparence': 'Appearance', 'Sombre': 'Dark', 'Clair': 'Light', 'Personnalisé': 'Custom', 'Repartir du sombre': 'Start from dark', 'Repartir du clair': 'Start from light',
  'Le thème est enregistré sur cet appareil.': 'The theme is saved on this device.', 'Fond': 'Background', 'Panneaux': 'Panels', 'Texte': 'Text', 'Accent': 'Accent', 'Hausse': 'Up', 'Baisse': 'Down',
  'Langue': 'Language', 'Alertes Telegram': 'Telegram alerts', 'Dans Telegram, ouvrez': 'In Telegram, open', ', envoyez': ', send', 'et suivez les étapes. Il vous donne un': 'and follow the steps. It gives you a',
  'Ouvrez votre nouveau bot dans Telegram, envoyez-lui': 'Open your new bot in Telegram, send it', 'Adresse du serveur :': 'Server address:',
  'jeton': 'token', 'Collez le jeton ici puis enregistrez :': 'Paste the token here, then save:', 'Ouvrez votre nouveau bot dans Telegram et envoyez-lui': 'Open your new bot in Telegram and send it',
  ', puis :': ', then:', 'Détecter ma conversation': 'Detect my chat', 'Envoyer un test': 'Send a test', "Telegram n'est pas encore configuré.": 'Telegram is not set up yet.',
  "Collez d'abord le jeton": 'Paste the token first', 'Jeton enregistré': 'Token saved', 'Message de test envoyé 📨': 'Test message sent 📨',
  'Application Windows': 'Windows app', "Le bandeau de prix et l'icône près de l'horloge, reliés à ce serveur.": 'The price bar and the tray icon, linked to this server.',
  '⬇ Télécharger NidPieBar.exe': '⬇ Download NidPieBar.exe', 'Toutes les versions': 'All versions', 'Au premier lancement, indiquez :': 'On first launch, enter:',
  'Adresse du serveur :': 'Server address:', "Code d'accès : celui que vous utilisez ici.": 'Access code: the one you use here.',
  'Application Android': 'Android app', "L'appli NidPie avec son": 'The NidPie app with its', 'widget': 'widget',
  "de favoris pour l'écran d'accueil, déjà connectée, qui choisit seule entre l'adresse de la maison et celle de l'extérieur.": 'of favorites for the home screen, already signed in, which picks the home or away address on its own.',
  '⬇ Télécharger NidPie.apk': '⬇ Download NidPie.apk', "Sur iPhone : ouvrez ce site dans Safari, puis « Ajouter à l'écran d'accueil ».": 'On iPhone: open this site in Safari, then "Add to Home Screen".',
  'Version': 'Version', 'Installée': 'Installed', 'Dernière publiée': 'Latest published', 'Mises à jour automatiques depuis': 'Automatic updates from', 'voir les changements': 'see the changes',
  'recherche…': 'checking…', 'indisponible': 'unavailable', 'version de développement': 'development version', '✅ Vous avez la dernière version': '✅ You have the latest version',
  "⏳ Une nouvelle version est disponible : elle s'installera automatiquement d'ici quelques minutes (Watchtower). Rechargez ensuite la page.": '⏳ A new version is available: it will install automatically within a few minutes (Watchtower). Then reload the page.',
  'Session': 'Session', 'Se déconnecter de cet appareil': 'Sign out on this device', 'Serveur injoignable': 'Server unreachable',
};

// textes avec des valeurs : [modèle, remplacement]
const EN_PATTERNS = [
  [/^Actives \((\d+)\)$/, 'Active ($1)'],
  [/^Créée le (.+)$/, 'Created on $1'],
  [/^Déclenchée le (.+) à (.+)$/, 'Triggered on $1 at $2'],
  [/^Prix actuel : (.+)$/, 'Current price: $1'],
  [/^actuel : (.+)$/, 'current: $1'],
  [/^(.+) × (.+)$/, '$1 × $2'],
  [/^([\d.,]+) % du total$/, '$1% of total'],
  [/^Dollars convertis en euros au cours EUR\/USD (.+)\.$/, 'Dollars converted to euros at EUR/USD $1.'],
  [/^Dollars convertis en euros au cours \(en attente\)\.$/, 'Dollars converted to euros at the EUR/USD rate (pending).'],
  [/^n° (.+)$/, 'no. $1'],
  [/^publiée le (.+)$/, 'published on $1'],
  [/^Effacer les (\d+) dessin\(s\) de (.+) \?$/, 'Clear the $1 drawing(s) of $2?'],
  [/^Supprimer le groupe « (.+) » \? Ses symboles restent dans la liste, sans groupe\.$/, 'Delete the group "$1"? Its symbols stay in the list, without a group.'],
  [/^★ (.+) ajouté aux favoris$/, '★ $1 added to favorites'],
  [/^(.+) retiré des favoris$/, '$1 removed from favorites'],
  [/^(.+) retiré de la liste$/, '$1 removed from the list'],
  [/^🔔 Alarme créée : (.+?) — (.+)$/, '🔔 Alert created: $1 · $2'],
  [/^(.+) a dépassé (.+) \(prix : (.+)\)$/, '$1 went above $2 (price: $3)'],
  [/^(.+) est passé sous (.+) \(prix : (.+)\)$/, '$1 fell below $2 (price: $3)'],
  [/^(.+) a bougé de plus de (.+) % \(prix : (.+)\)$/, '$1 moved more than $2% (price: $3)'],
  [/^Conversation trouvée(.*) ✅$/, 'Chat found$1 ✅'],
  [/^✅ Telegram configuré \(bot (.+), conversation (.+)\)$/, '✅ Telegram set up (bot $1, chat $2)'],
  [/^Jeton enregistré \((.+)\)\. Il reste à détecter la conversation\.$/, 'Token saved ($1). You still need to detect the chat.'],
  [/^Màj (.+)$/, 'Updated $1'],
  [/^Sur la période : (.+) €$/, 'Over the period: $1 €'],
  [/^BPA attendu (.+)$/, 'expected EPS $1'],
  [/^dans (\d+) j$/, 'in $1 d'],
];

function tr(fr) {
  if (LANG === 'fr' || !fr) return fr;
  if (Object.prototype.hasOwnProperty.call(EN, fr)) return EN[fr];
  for (const [re, rep] of EN_PATTERNS) if (re.test(fr)) return fr.replace(re, rep);
  return fr;
}
// t('Texte {0}', valeur) pour les textes construits dans le code
function t(fr, ...args) { return tr(fr).replace(/\{(\d)\}/g, (m, i) => args[i] ?? ''); }

// traduction d'un morceau de page (texte + attributs)
function translateTree(root) {
  if (LANG === 'fr') return;
  const walk = (node) => {
    if (node.nodeType === 3) {
      const raw = node.nodeValue, txt = raw.trim();
      if (txt && /[A-Za-zÀ-ÿ]/.test(txt)) { const tt = tr(txt); if (tt !== txt) node.nodeValue = raw.replace(txt, tt); }
      return;
    }
    if (node.nodeType !== 1 || node.tagName === 'SCRIPT' || node.tagName === 'STYLE') return;
    for (const a of ['placeholder', 'title', 'aria-label']) {
      const v = node.getAttribute && node.getAttribute(a);
      if (v) { const tt = tr(v.trim()); if (tt !== v.trim()) node.setAttribute(a, tt); }
    }
    if (node.tagName === 'TEXTAREA' && node.placeholder) node.placeholder = tr(node.placeholder);
    node.childNodes.forEach(walk);
  };
  walk(root);
}
if (LANG !== 'fr') {
  document.documentElement.lang = LANG;
  document.title = 'NidPie';
  translateTree(document.body);
  new MutationObserver((muts) => {
    for (const m of muts) {
      if (m.type === 'characterData') { const n = m.target, txt = n.nodeValue.trim(), tt = tr(txt); if (tt !== txt) n.nodeValue = n.nodeValue.replace(txt, tt); }
      else if (m.type === 'attributes') { const v = m.target.getAttribute(m.attributeName); if (v) { const tt = tr(v.trim()); if (tt !== v.trim()) m.target.setAttribute(m.attributeName, tt); } }
      else m.addedNodes.forEach(translateTree);
    }
  }).observe(document.body, { childList: true, subtree: true, characterData: true, attributes: true, attributeFilter: ['placeholder', 'title'] });
  // boîtes de dialogue natives du navigateur
  const _c = window.confirm, _p = window.prompt;
  window.confirm = (m) => _c(tr(m));
  window.prompt = (m, d) => _p(tr(m), d);
}
