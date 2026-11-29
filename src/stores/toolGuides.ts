export interface ToolGuide {
  what: string;
  steps: string[];
  tips: string[];
}

export const toolGuides: Record<string, ToolGuide> = {
  'pdf.merge': {
    what: 'Assemble plusieurs fichiers PDF en un seul document dans l’ordre exact affiché dans la liste.',
    steps: [
      'Glissez vos PDF dans la zone ci-dessous ou cliquez pour les sélectionner.',
      'Utilisez les flèches ↑ / ↓ pour ajuster l’ordre des documents.',
      'Vérifiez le nombre total de pages dans l’aperçu estimé puis cliquez sur « Valider et exécuter ».',
    ],
    tips: ['Les fichiers originaux ne sont jamais modifiés lors d’une fusion.'],
  },
  'pdf.split': {
    what: 'Découpe un document PDF page par page ou extrait uniquement les pages qui vous intéressent (ex: 1-3, 7).',
    steps: [
      'Sélectionnez un fichier PDF source.',
      'Choisissez « 1 PDF par page » ou « Extraire la sélection en 1 PDF » et précisez les numéros de pages.',
      'Cliquez sur « Valider et exécuter » puis indiquez le dossier de destination.',
    ],
    tips: ['Exemples de sélection : « all » (toutes les pages), « 1-5 », « 1, 4, 8-10 ».'],
  },
  'pdf.organize': {
    what: 'Permet de supprimer des pages inutiles, changer l’ordre des pages, les pivoter à 90° ou rogner leurs bordures.',
    steps: [
      'Ajoutez votre PDF : les miniatures s’affichent automatiquement.',
      'Réordonnez (↑/↓), pivotez ou supprimez les pages souhaitées directement sur les vignettes.',
      'Activez « Remplacer directement » si vous voulez écraser l’ancien fichier, sinon choisissez un nouveau nom.',
    ],
    tips: ['Le rognage en points (pt) réduit les marges blanches sur toutes les pages conservées (28 pt ≈ 1 cm).'],
  },
  'pdf.compress': {
    what: 'Réduit la taille d’un PDF en compressant les flux internes (FlateDecode) et en supprimant les objets orphelins.',
    steps: [
      'Déposez votre PDF : l’aperçu affiche la quantité d’objets non compressés détectés et le gain estimé.',
      'Cochez « Remplacer directement » si vous ne souhaitez pas garder de doublon.',
      'Cliquez sur « Valider et exécuter ».',
    ],
    tips: ['Aucun contenu visuel n’est supprimé : la compression reste fidèle à l’original.'],
  },
  'pdf.to_images': {
    what: 'Convertit chaque page d’un PDF en image nette (PNG, JPEG ou WebP) grâce au moteur natif Rust.',
    steps: [
      'Choisissez le PDF source.',
      'Sélectionnez le format d’image et la netteté en DPI (150 DPI pour écran, 300 DPI pour impression).',
      'Validez et choisissez le dossier où enregistrer les images générées.',
    ],
    tips: ['Plus le DPI est élevé, plus l’image est grande et nette (mais plus lourde).'],
  },
  'pdf.from_images': {
    what: 'Regroupe une ou plusieurs photos/images dans un seul document PDF mis en page proprement.',
    steps: [
      'Ajoutez vos images dans l’ordre voulu.',
      'Choisissez la mise en page (A4, US Letter ou ajustée exactement à chaque image) et la marge.',
      'Cliquez sur « Valider et exécuter ».',
    ],
    tips: ['L’option « Ajusté à chaque image » évite les bandes blanches sur les documents scannés.'],
  },
  'pdf.metadata': {
    what: 'Lit et modifie les informations du PDF (Titre, Auteur, Sujet), ou permet d’extraire le texte brut/Markdown/HTML et les images intégrées.',
    steps: [
      'Importez votre PDF pour charger automatiquement ses propriétés actuelles.',
      'Modifiez les champs ou cochez « Purger toutes les métadonnées » pour anonymiser le fichier.',
      'Utilisez les boutons dédiés pour enregistrer le PDF ou exporter texte/images.',
    ],
    tips: ['Utile avant d’envoyer un document confidentiel afin d’effacer l’auteur ou le logiciel d’origine.'],
  },
  'pdf.watermark': {
    what: 'Ajoute des numéros de page, un texte filigrane en diagonale (ex: CONFIDENTIEL) ou un logo en tampon.',
    steps: [
      'Sélectionnez votre PDF et activez les éléments souhaités (numéros, filigrane, image).',
      'Consultez l’estimation avant validation.',
      'Exécutez vers un nouveau fichier ou remplacez directement l’original.',
    ],
    tips: ['Laissez le champ filigrane vide si vous voulez uniquement numéroter les pages.'],
  },
  'pdf.security': {
    what: 'Protège un PDF avec chiffrement AES-128 par mot de passe et contrôle d’impression/copie, ou déverrouille un PDF protégé.',
    steps: [
      'Choisissez « Protéger (AES-128) » ou « Déverrouiller ».',
      'Saisissez le mot de passe d’ouverture (et les permissions souhaitées).',
      'Validez : vous pouvez remplacer l’ancien PDF directement ou créer une copie sécurisée.',
    ],
    tips: ['En cas de perte du mot de passe d’un PDF chiffré en AES-128, il est impossible de le récupérer.'],
  },
  'pdf.redact': {
    what: 'Supprime physiquement des mots ou numéros sensibles directement dans le code interne du PDF et purge métadonnées, commentaires et scripts cachés.',
    steps: [
      'Déposez votre PDF et listez un terme sensible par ligne (nom, IBAN, e-mail, référence...).',
      'Laissez coché l’assainissement complet pour effacer aussi auteur, commentaires/annotations et actions JavaScript.',
      'Validez : les termes censurés deviennent irrécupérables même par copier-coller.',
    ],
    tips: ['La censure textuelle agit sur le texte natif du PDF (pour un document scanné en image, passez d’abord par OCR ou Image).'],
  },
  'pdf.sign': {
    what: 'Dessinez votre signature manuscrite à la souris ou au stylet et apposez-la avec date et empreinte d’intégrité SHA-256 sur votre PDF.',
    steps: [
      'Indiquez votre nom (signataire), motif/lieu optionnels et la page cible (dernière page ou toutes).',
      'Dessinez votre signature dans le pavé blanc ci-dessous.',
      'Validez pour incruster la cartouche signée dans le PDF.',
    ],
    tips: ['L’empreinte SHA-256 permet de vérifier ultérieurement que le document n’a subi aucune altération.'],
  },
  'image.transform': {
    what: 'Convertit (WebP, PNG, JPEG, BMP, TIFF), compresse, redimensionne, pivote et applique filtres ou retouches lumineuses.',
    steps: [
      'Déposez une image : les dimensions finales et la fourchette de poids s’affichent en direct.',
      'Réglez le format, la qualité, la taille ou les filtres.',
      'Cochez « Remplacer directement » pour convertir l’image sur place, puis validez.',
    ],
    tips: ['Le format WebP offre souvent un poids 2 à 3 fois inférieur au PNG/JPEG à qualité égale.'],
  },
  'image.collage': {
    what: 'Assemble automatiquement plusieurs photos en une grille régulière (planche contact ou mosaïque).',
    steps: [
      'Ajoutez plusieurs images dans la liste.',
      'Définissez le nombre de colonnes, la largeur d’une vignette et l’espacement en pixels.',
      'Vérifiez la taille finale en pixels dans l’aperçu puis cliquez sur « Valider et exécuter ».',
    ],
    tips: ['Les images sont recadrées proprement au même format carré dans la grille.'],
  },
  'image.ocr': {
    what: 'Extrait le texte contenu dans une image scannée (via Tesseract OCR) ou supprime un fond uni en PNG transparent.',
    steps: [
      'Sélectionnez une image ou capture d’écran.',
      'Cliquez sur « Lancer OCR » pour lire le texte, ou ajustez la tolérance et cliquez sur « Valider et détourer ».',
    ],
    tips: ['Pour l’OCR multilingue, utilisez « fra+eng » (nécessite Tesseract installé sur Windows).'],
  },
  'media.audio': {
    what: 'Convertit, découpe, fusionne, ajuste le volume, normalise (EBU R128) ou extrait la piste audio d’une vidéo sans limite de taille.',
    steps: [
      'Glissez un fichier audio ou vidéo (aucune limite de taille).',
      'Choisissez l’opération (convertir, découper, extraire audio d’une vidéo, normaliser...).',
      'Consultez l’estimation du poids final et cliquez sur « Valider et exécuter ».',
    ],
    tips: ['Le format MP3 à 192 kbps convient à la plupart des usages ; FLAC est sans perte.'],
  },
  'media.video': {
    what: 'Compresse rapidement de très grosses vidéos (GPU matériel ou x264 rapide), convertit, découpe, redimensionne ou crée des GIF.',
    steps: [
      'Glissez votre vidéo (aucune limite de poids, même plusieurs Go).',
      'Choisissez l’opération : pour aller vite en compression, laissez « Auto (GPU / Rapide) » et un CRF entre 24 et 28.',
      'Cochez « Remplacer directement » si vous voulez remplacer la vidéo sans double copie lente, puis validez.',
    ],
    tips: [
      'CRF : plus le chiffre est bas (ex: 20), meilleure est l’image mais plus gros est le fichier ; 26–28 divise fortement la taille tout en restant net.',
      'Le mode « Auto (GPU / Rapide) » utilise NVIDIA/AMD/Intel si présent, sinon libx264 veryfast multi-cœurs + copie audio directe.',
    ],
  },
  'office.convert': {
    what: 'Convertit des tableaux CSV, documents Markdown/Texte ou fichiers bureautiques Word/Excel/PowerPoint ↔ PDF.',
    steps: [
      'Choisissez le type de conversion et le moteur (« Automatique » recommandé).',
      'Sélectionnez le fichier source puis consultez l’aperçu avant validation.',
      'Cliquez sur « Valider et convertir ».',
    ],
    tips: ['CSV ↔ PDF, Markdown → PDF et PDF → Word (mode modifiable/visuel) fonctionnent sans LibreOffice.'],
  },
  'latex.studio': {
    what: 'Éditeur LaTeX avec coloration syntaxique, 12 modèles complets, aperçu structuré instantané et compilation PDF sécurisée.',
    steps: [
      'Choisissez un modèle prêt à l’emploi ou rédigez votre code LaTeX.',
      'Suivez le plan et l’aperçu en direct à droite.',
      'Cliquez sur « Compiler PDF » si Tectonic ou MiKTeX est installé.',
    ],
    tips: ['Chaque projet peut être sauvegardé avec historique des versions dans « Mes Projets ».'],
  },
  'batch.queue': {
    what: 'Applique la même action (compression PDF, conversion d’images, compression vidéo rapide ou audio) à toute une série de fichiers d’un coup.',
    steps: [
      'Choisissez le type de lot (PDF, Images, Vidéos ou Audio) puis glissez 2 à 100+ fichiers.',
      'Réglez les paramètres communs et consultez le gain estimé avant lancement.',
      'Choisissez soit un dossier de sortie, soit « Remplacer chaque fichier d’origine directement », puis lancez le lot.',
    ],
    tips: ['Vous pouvez annuler un lot à tout moment ; les fichiers déjà traités restent intacts.'],
  },
  'projects.workspace': {
    what: 'Organise vos documents LaTeX et pièces jointes en projets locaux avec sauvegardes versionnées et déduplication SHA-256.',
    steps: [
      'Créez un nouveau projet ou ouvrez-en un existant.',
      'Modifiez le contenu, créez un instantané nommé et joignez des fichiers annexes.',
    ],
    tips: ['Tout reste stocké localement dans SQLite sur votre ordinateur.'],
  },
};
