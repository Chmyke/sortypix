//! French texts, keyed by the English text of the code. Meaning over words; English stays for
//! names everyone knows. Shorter first, never cut.
pub(crate) static TEXTS: &[(&str, &str)] = &[
    // Welcome screen and folders
    ("Open a photo folder", "Ouvrir un dossier de photos"),
    (
        "Drop a folder of photos here, or open one to start sorting.",
        "Déposez un dossier de photos ici, ou ouvrez-en un pour commencer le tri.",
    ),
    ("Open folder", "Ouvrir un dossier"),
    (
        "Nothing is deleted. Keep and reject move photos into separate folders.",
        "Rien n'est supprimé : garder et rejeter rangent les photos dans deux dossiers.",
    ),
    (
        "Could not save shortcuts: {error}",
        "Raccourcis non enregistrés : {error}",
    ),
    (
        "Could not save the settings: {error}",
        "Réglages non enregistrés : {error}",
    ),
    (
        "{folder} does not exist yet: sort a photo into it first.",
        "{folder} n'existe pas encore : triez d'abord une photo dedans.",
    ),
    (
        "Could not open the folder: {error}",
        "Impossible d'ouvrir le dossier : {error}",
    ),
    (
        "Cannot open {folder}: {error}",
        "Impossible d'ouvrir {folder} : {error}",
    ),
    // Toolbar
    (
        "Sortypix is busy: wait a moment",
        "Sortypix travaille : un instant",
    ),
    ("Open a folder first", "Ouvrez d'abord un dossier"),
    ("No photos left to sort", "Plus aucune photo à trier"),
    ("Nothing to undo yet", "Rien à annuler pour l'instant"),
    (
        "Settings: language, shortcuts, mouse",
        "Réglages : langue, raccourcis, souris",
    ),
    ("Buttons swapped", "Boutons inversés"),
    ("Click to swap buttons", "Clic pour inverser les boutons"),
    ("Checking exact copies…", "Recherche des copies exactes…"),
    ("Working…", "En cours…"),
    ("{n} scene", "{n} scène"),
    ("{n} scenes", "{n} scènes"),
    (
        "On: several shots of one scene are sorted together",
        "Activé : les photos d'une même scène se trient ensemble",
    ),
    (
        "Off: every photo is on its own",
        "Désactivé : chaque photo est seule",
    ),
    // A series side by side
    ("{n} shots of one scene", "{n} photos d'une même scène"),
    ("Kept", "Gardée"),
    ("Sharpest", "La plus nette"),
    ("Blurred", "Floue"),
    (
        "Click the photo to keep, the other {n} are rejected",
        "Clic : garder cette photo, les {n} autres sont rejetées",
    ),
    (
        "Right click the photo to keep, the other {n} are rejected",
        "Clic droit : garder cette photo, les {n} autres sont rejetées",
    ),
    (
        "Shift+click: keep several",
        "Maj+clic : en garder plusieurs",
    ),
    (
        "{keys} or {click}: reject them all",
        "{keys} ou {click} : tout rejeter",
    ),
    (
        "{keys} or {click}: reject the others",
        "{keys} ou {click} : rejeter les autres",
    ),
    ("left click", "clic gauche"),
    ("right click", "clic droit"),
    ("{keys}: magnifier", "{keys} : loupe"),
    ("Photos remaining", "Photos restantes"),
    ("Larger thumbnails", "Vignettes plus grandes"),
    ("Smaller thumbnails", "Vignettes plus petites"),
    (
        "Thumbnail size · Scroll to resize",
        "Taille des vignettes · Molette pour changer",
    ),
    ("Change the order", "Changer l'ordre"),
    ("{n} photo", "{n} photo"),
    ("{n} photos", "{n} photos"),
    // Notices and feedback
    ("Folder refreshed", "Dossier actualisé"),
    ("No new photos", "Aucune nouvelle photo"),
    ("Dismiss", "Fermer"),
    ("{n} new photo", "{n} nouvelle photo"),
    ("{n} new photos", "{n} nouvelles photos"),
    ("{n} photo gone", "{n} photo disparue"),
    ("{n} photos gone", "{n} photos disparues"),
    // Mouse
    ("Left click: keep", "Clic gauche : garder"),
    ("Right click: keep", "Clic droit : garder"),
    ("Left click: reject", "Clic gauche : rejeter"),
    ("Right click: reject", "Clic droit : rejeter"),
    (
        "Middle / Ctrl+click: reject all up to here",
        "Clic milieu / Ctrl+clic : tout rejeter jusqu'ici",
    ),
    // Photos
    ("Shift+click: rotate left", "Maj+clic : tourner à gauche"),
    (
        "The file is turned, without loss",
        "Le fichier est tourné, sans perte",
    ),
    (
        "RAW, HEIC and similar files are never changed: the turn is only shown",
        "Les RAW, HEIC et formats proches ne sont jamais modifiés : la rotation est seulement affichée",
    ),
    ("Preview unavailable", "Aperçu indisponible"),
    ("Loading…", "Chargement…"),
    (
        "Loading full resolution…",
        "Chargement en pleine résolution…",
    ),
    (
        "JPEG preview · RAW native resolution unavailable",
        "Aperçu JPEG · résolution native du RAW indisponible",
    ),
    (
        "Image too large to show",
        "Image trop grande pour l'affichage",
    ),
    (
        "Native resolution unavailable",
        "Résolution native indisponible",
    ),
    (
        "Animation too large to show",
        "Animation trop grande pour l'affichage",
    ),
    // Settings window
    ("Settings", "Réglages"),
    ("Done", "OK"),
    ("Language", "Langue"),
    (
        "Click a shortcut, then press your new combination.",
        "Cliquez sur un raccourci, puis appuyez sur la nouvelle combinaison.",
    ),
    (
        "{action}: press keys · Esc cancels",
        "{action} : appuyez sur les touches · Échap annule",
    ),
    ("Press keys…", "Appuyez…"),
    ("Remove this shortcut", "Retirer ce raccourci"),
    ("Mouse", "Souris"),
    (
        "Drag at 100%: pan · Wheel over the size slider: resize thumbnails",
        "Glisser à 100 % : déplacer · Molette sur le curseur de taille : taille des vignettes",
    ),
    (
        "Swap left and right clicks",
        "Inverser clic gauche et clic droit",
    ),
    ("Restore default shortcuts", "Rétablir les raccourcis"),
    // Shortcut actions
    ("Keep photo", "Garder la photo"),
    ("Reject photo", "Rejeter la photo"),
    ("Undo", "Annuler"),
    ("Open full screen", "Plein écran"),
    ("Back to grid", "Retour à la grille"),
    ("Fit / 100%", "Ajuster / 100 %"),
    ("Rotate right", "Tourner à droite"),
    ("Rotate left", "Tourner à gauche"),
    ("Next photo", "Photo suivante"),
    ("Previous photo", "Photo précédente"),
    ("Next row", "Ligne suivante"),
    ("Previous row", "Ligne précédente"),
    ("Open photo folder", "Ouvrir un dossier de photos"),
    ("Keep all remaining", "Garder toutes les restantes"),
    ("Reject all remaining", "Rejeter toutes les restantes"),
    ("Open kept folder", "Ouvrir les gardées"),
    ("Open rejected folder", "Ouvrir les rejetées"),
    (
        "Show the folder in Explorer",
        "Afficher le dossier dans l'Explorateur",
    ),
    (
        "Show the folder in the file manager",
        "Afficher le dossier dans le gestionnaire de fichiers",
    ),
    ("Refresh folder", "Actualiser le dossier"),
    ("Group similar shots", "Réunir les photos semblables"),
    ("Photo details", "Détails de la photo"),
    ("Not assigned", "Aucun"),
    ("Shift", "Maj"),
    ("Up arrow", "Flèche haut"),
    ("Down arrow", "Flèche bas"),
    ("Left arrow", "Flèche gauche"),
    ("Right arrow", "Flèche droite"),
    ("Esc", "Échap"),
    ("Enter", "Entrée"),
    ("Space", "Espace"),
    ("Backspace", "Retour arrière"),
    ("Delete", "Suppr"),
    ("Unknown key", "Touche inconnue"),
    (
        "{keys} is already used for {action}.",
        "{keys} sert déjà pour « {action} ».",
    ),
    // Orders
    ("Oldest first", "Anciennes d'abord"),
    ("Newest first", "Récentes d'abord"),
    ("By name", "Par nom"),
    ("Largest first", "Plus lourdes d'abord"),
    ("Smallest first", "Plus légères d'abord"),
    // Explorer menu
    ("Open with Sortypix", "Ouvrir avec Sortypix"),
    (
        "Open this photo folder in Sortypix",
        "Ouvrir ce dossier de photos dans Sortypix",
    ),
    // Engine and files
    (
        "This folder is read-only (locked card, disc or protected drive): its photos can be viewed, not sorted.",
        "Ce dossier est en lecture seule (carte verrouillée, disque ou lecteur protégé) : ses photos se regardent mais ne se trient pas.",
    ),
    (
        "Finish the recovery with Undo first.",
        "Terminez d'abord la reprise avec Annuler.",
    ),
    ("No folder is open", "Aucun dossier ouvert"),
    ("Nothing to sort", "Rien à trier"),
    (
        "This photo is no longer available",
        "Cette photo n'est plus disponible",
    ),
    ("This photo is already sorted", "Cette photo est déjà triée"),
    ("Nothing to undo", "Rien à annuler"),
    (
        "Could not turn the photo: {error}",
        "Impossible de tourner la photo : {error}",
    ),
    (
        "Could not turn the photo back: {error}",
        "Impossible de remettre la photo : {error}",
    ),
    (
        "That photo was removed by another program: it has left the grid.",
        "Cette photo a été supprimée par un autre programme : elle a quitté la grille.",
    ),
    (
        "{n} photos were removed by another program: they have left the grid.",
        "{n} photos ont été supprimées par un autre programme : elles ont quitté la grille.",
    ),
    (
        "Files changed during the search for exact copies: nothing was moved",
        "Des fichiers ont changé pendant la recherche de copies exactes : rien n'a été déplacé",
    ),
    (
        "this format is never written",
        "ce format n'est jamais modifié",
    ),
    (
        "its EXIF is too large to hold an orientation",
        "son EXIF est trop grand pour une orientation",
    ),
    (
        "animated PNG files are never written",
        "les PNG animés ne sont jamais modifiés",
    ),
    ("unreadable JPEG", "JPEG illisible"),
    ("truncated JPEG", "JPEG tronqué"),
    ("unreadable EXIF", "EXIF illisible"),
    ("truncated EXIF", "EXIF tronqué"),
    (
        "it did not reach the sorting folder",
        "il n'est pas arrivé dans le dossier de tri",
    ),
    (
        "it is still in the folder after the move",
        "il est encore dans le dossier après le déplacement",
    ),
    (
        "No free name in the sorting folder",
        "Aucun nom libre dans le dossier de tri",
    ),
    (
        "Could not move {file}: {error}",
        "Impossible de déplacer {file} : {error}",
    ),
    (
        ". Recovery pending for {file}: {error}. Use Undo to retry.",
        ". Reprise en attente pour {file} : {error}. Annuler pour réessayer.",
    ),
    (
        "Cannot restore {file}: {error}. Resolve the conflict and retry Undo.",
        "Impossible de remettre {file} : {error}. Réglez le conflit puis réessayez Annuler.",
    ),
    (
        "Cannot decode {file}. Windows may need a compatible image codec: {error}",
        "Impossible de lire {file}. Windows a peut-être besoin d'un codec d'image adapté : {error}",
    ),
    (
        "{file} cannot be shown: HEIC and AVIF photos are not supported on this system yet",
        "{file} ne peut pas s'afficher : les photos HEIC et AVIF ne sont pas encore prises en charge sur ce système",
    ),
    (
        "No folder dialog found: install zenity, or drop a folder on the window.",
        "Aucune fenêtre de choix de dossier : installez zenity, ou déposez un dossier sur la fenêtre.",
    ),
];
