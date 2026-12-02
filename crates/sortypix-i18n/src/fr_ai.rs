//! French texts of Sortypix AI (`sortypix-ui/src/ai`), keyed by the English text of the code.
pub(crate) static TEXTS: &[(&str, &str)] = &[
    // The photo card (card.rs).
    (
        "Tags are guesses from what the photo looks like, the clearest first. Nothing is written in the file.",
        "Les étiquettes devinent ce que montre la photo, les plus nettes d'abord. Rien n'est écrit dans le fichier.",
    ),
    (
        "An estimate from what the photo looks like next to the rest of the folder, not a certainty. Only blur is recognized reliably for now.",
        "Une estimation d'après l'allure de la photo face au reste du dossier, pas une certitude. Seul le flou est bien reconnu pour l'instant.",
    ),
    ("blurry or out of focus", "floue ou mal mise au point"),
    ("too dark", "trop sombre"),
    ("too bright, washed out", "trop claire, délavée"),
    ("noisy or grainy", "bruitée ou granuleuse"),
    (
        "low quality, heavily compressed",
        "basse qualité, très compressée",
    ),
    ("Not analysed yet", "Pas encore analysée"),
    (
        "Bottom {percent}% of this folder for visual appeal",
        "Dans les {percent} % les moins attrayantes du dossier",
    ),
    (
        "Top {percent}% of this folder for visual appeal",
        "Dans les {percent} % les plus attrayantes du dossier",
    ),
    (
        "Aesthetic score {score} (LAION, about 1 to 10)",
        "Note esthétique {score} (LAION, environ de 1 à 10)",
    ),
    ("Likely reason: {reason}", "Raison probable : {reason}"),
    ("No clear reason", "Pas de raison nette"),
    (
        "Off-topic: unlike the rest of the folder",
        "Hors sujet : ne ressemble pas au reste du dossier",
    ),
    (
        "Fits with the rest of the folder",
        "Va avec le reste du dossier",
    ),
    (
        "Burst: one of {count} similar shots taken together, outlined in the grid",
        "Rafale : une des {count} photos semblables prises d'affilée, entourées dans la grille",
    ),
    ("Suggested for rejection", "Suggérée au rejet"),
    ("Esc closes", "Échap ferme"),
    ("{key} or Esc closes", "{key} ou Échap ferme"),
    ("Close", "Fermer"),
    ("Tags", "Étiquettes"),
    ("none clear", "aucune nette"),
    (
        "About {percent}% sure. Click to show the photos tagged {tag}.",
        "Sûr à {percent} % environ. Cliquez pour afficher les photos « {tag} ».",
    ),
    // The legend of the marks, in the shortcuts dialog (card.rs).
    ("Marks", "Marques"),
    (
        "Low visual appeal: its rank in the folder, among the lowest share set by Suggest, outlined in red",
        "Peu attrayante : son rang dans le dossier, parmi la part la plus basse réglée par Suggérer, entourée en rouge",
    ),
    (
        "Off-topic: unlike the rest of the folder, outlined in red",
        "Hors sujet : ne ressemble pas au reste du dossier, entourée en rouge",
    ),
    (
        "Burst: similar shots taken together, only marked",
        "Rafale : photos semblables prises d'affilée, juste signalées",
    ),
    (
        "Click a badge for the photo's details. Suggestions only: nothing moves until you sort.",
        "Cliquez sur une pastille pour le détail de la photo. Simples suggestions : rien ne bouge avant votre tri.",
    ),
    (
        "Click a badge or press {key} for the photo's details. Suggestions only: nothing moves until you sort.",
        "Cliquez sur une pastille ou appuyez sur {key} pour le détail de la photo. Simples suggestions : rien ne bouge avant votre tri.",
    ),
    // Badge toggles and the "Show" filter (filters.rs).
    ("Off-topic", "Hors sujet"),
    ("Burst", "Rafale"),
    ("Low score badge", "Pastille note basse"),
    ("Off-topic badge", "Pastille hors sujet"),
    ("Burst badge", "Pastille rafale"),
    ("All photos", "Toutes les photos"),
    ("Low score only", "Notes basses seulement"),
    ("Off-topic only", "Hors sujet seulement"),
    ("Bursts only", "Rafales seulement"),
    // Badges on the grid (marks.rs) and their hover text (suggest.rs).
    ("Bottom {percent}%", "{percent} % du bas"),
    ("Click for details", "Cliquez pour le détail"),
    (
        "Visual appeal: the LAION aesthetic score (about 1 to 10) rates light, colour and composition as people online rated photos. It does not know what the photo shows or what matters to you.",
        "Attrait visuel : la note esthétique LAION (environ de 1 à 10) juge la lumière, la couleur et la composition comme des internautes ont noté des photos. Elle ignore ce que montre la photo et ce qui compte pour vous.",
    ),
    (
        "Bottom {percent}% of this folder for visual appeal (score {score})",
        "Dans les {percent} % les moins attrayantes du dossier (note {score})",
    ),
    (
        "Burst: another shot of it scores higher",
        "Rafale : une autre photo de la série a une meilleure note",
    ),
    (
        "Burst: one of {count} similar shots taken together",
        "Rafale : une des {count} photos semblables prises d'affilée",
    ),
    // The toolbar (toolbar.rs).
    ("AI off", "IA désactivée"),
    (
        "The AI model could not start, so there are no suggestions and no search.\nSorting works as usual.\n\n{why}",
        "Le modèle d'IA n'a pas pu démarrer : ni suggestions ni recherche.\nLe tri marche comme d'habitude.\n\n{why}",
    ),
    (
        "Reject suggested ({count})",
        "Rejeter les suggestions ({count})",
    ),
    (
        "Move the suggested photos to rejected/ · Ctrl+Z puts them back",
        "Déplacer les photos suggérées dans rejected/ · Ctrl+Z les remet",
    ),
    // "Working…" is in fr.rs (shared with Sortypix).
    (
        "No photo is suggested for now",
        "Aucune photo suggérée pour l'instant",
    ),
    (
        "Share of the analysed photos suggested for rejection, lowest scores first, plus the off-topic ones",
        "Part des photos analysées proposées au rejet, les notes les plus basses d'abord, plus celles hors sujet",
    ),
    ("Suggest", "Suggérer"),
    ("{shown} of {total}", "{shown} sur {total}"),
    ("Search", "Rechercher"),
    ("Search failed: {error}", "Échec de la recherche : {error}"),
    ("Searching…", "Recherche…"),
    (
        "Find photos by what they show. Tags from the list filter exactly; other words search freely, in English only. Separate them with commas (dog, beach, red car). Photos not analysed yet join as they are.",
        "Trouvez des photos par ce qu'elles montrent. Les étiquettes de la liste filtrent exactement ; les autres mots cherchent librement, en anglais seulement. Séparez-les par des virgules (chien, plage, red car). Les photos pas encore analysées arrivent au fil de l'analyse.",
    ),
    ("Clear the search", "Effacer la recherche"),
    (
        "Click, Tab or Enter to filter by this tag. Arrows choose another.",
        "Clic, Tab ou Entrée pour filtrer par cette étiquette. Les flèches en choisissent une autre.",
    ),
    (
        "Click to filter by this tag",
        "Cliquez pour filtrer par cette étiquette",
    ),
    ("Best match", "Pertinence"),
    (
        "{order}, {show} · Change the order or what is shown",
        "{order}, {show} · Changer l'ordre ou ce qui est affiché",
    ),
    (
        "{order} · Change the order or what is shown",
        "{order} · Changer l'ordre ou ce qui est affiché",
    ),
    (
        "Best match (while searching)",
        "Pertinence (pendant une recherche)",
    ),
    ("Show", "Afficher"),
    ("Badges", "Pastilles"),
    (
        "Analyzing {done} / {total} pics",
        "Analyse : {done} / {total} photos",
    ),
    // The AI orders (view.rs).
    ("Lowest score first", "Notes basses d'abord"),
    ("Highest score first", "Notes hautes d'abord"),
    ("Most varied first", "Plus variées d'abord"),
    ("Bursts", "Rafales"),
];
